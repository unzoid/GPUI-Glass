//! Runs the commands of a [`Frame`] on the Direct3D 11 device GPUI draws its window with.

use crate::frame::{
    Area, Blend, Command, Format, Frame, Quad, SLOT_WORDS, Slot, Surface, SurfaceId, TEXT_SLOT, Texture, WINDOW,
};
use crate::layer::{CompositingMode, ImageData};
use anyhow::{Context as _, Result};
use gpui_renderer_d3d11::D3D11RenderPassContext;
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::size_of;
use std::rc::{Rc, Weak};
use uiui_shaders::{self as shaders, Program};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::{
    D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, D3D11_SRV_DIMENSION_BUFFEREX, D3D11_SRV_DIMENSION_TEXTURE2D,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

thread_local! {
    static BACKEND: RefCell<Option<Backend>> = const { RefCell::new(None) };
}

/// Draws `frame` into the window. Pixels outside of `visible` keep what they show.
pub(crate) fn run(context: &D3D11RenderPassContext, frame: &Frame, visible: Area) -> Result<()> {
    BACKEND.with_borrow_mut(|slot| {
        // A lost device is replaced by a new one, which knows none of the old objects.
        if !slot.as_ref().is_some_and(|backend| backend.device == context.device) {
            *slot = Some(Backend::new(&context.device, &context.device_context)?);
        }
        slot.as_mut().context("the backend was just made")?.run(context, frame, visible)
    })
}

struct Backend {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    vertex_shaders: HashMap<&'static str, ID3D11VertexShader>,
    pixel_shaders: HashMap<&'static str, ID3D11PixelShader>,
    compute_shaders: HashMap<&'static str, ID3D11ComputeShader>,
    shape_layout: ID3D11InputLayout,
    blends: HashMap<Blend, ID3D11BlendState>,
    sampler: ID3D11SamplerState,
    raster: ID3D11RasterizerState,
    /// naga's constants for vertex indices, which start at zero here.
    zeros: ID3D11Buffer,
    slots: Table,
    slot_views: Vec<ID3D11ShaderResourceView>,
    clips: Table,
    elements: Table,
    shapes: Option<(ID3D11Buffer, usize)>,
    surfaces: Vec<Pooled>,
    images: Vec<(Weak<ImageData>, ID3D11ShaderResourceView)>,
}

/// A buffer the shaders read as raw words. It grows and is filled anew for every frame.
#[derive(Default)]
struct Table {
    buffer: Option<ID3D11Buffer>,
    view: Option<ID3D11ShaderResourceView>,
    bytes: usize,
}

struct Pooled {
    format: Format,
    size: [u32; 2],
    levels: u32,
    texture: ID3D11Texture2D,
    all: ID3D11ShaderResourceView,
    /// Only for colours and fields.
    target: Option<ID3D11RenderTargetView>,
    /// Only for chains, one per level.
    level_views: Vec<ID3D11ShaderResourceView>,
    level_writes: Vec<ID3D11UnorderedAccessView>,
    used: bool,
    /// Frames since it was last needed.
    idle: u32,
}

fn bytes<T: Copy>(values: &[T]) -> &[u8] {
    // SAFETY: only called with `repr(C)` structs of 32-bit numbers, which have no padding.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), std::mem::size_of_val(values)) }
}

/// Unwraps what a `Create...` call hands back through a pointer.
fn made<T>(value: Option<T>) -> Result<T> {
    value.context("Direct3D returned nothing")
}

fn dynamic_buffer(device: &ID3D11Device, size: usize, bind: D3D11_BIND_FLAG, raw: bool) -> Result<ID3D11Buffer> {
    let description = D3D11_BUFFER_DESC {
        ByteWidth: size as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: bind.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: if raw { D3D11_RESOURCE_MISC_BUFFER_ALLOW_RAW_VIEWS.0 as u32 } else { 0 },
        StructureByteStride: 0,
    };
    let mut buffer = None;
    // SAFETY: the description lives through the call.
    unsafe { device.CreateBuffer(&description, None, Some(&mut buffer))? };
    made(buffer)
}

fn raw_view(
    device: &ID3D11Device,
    buffer: &ID3D11Buffer,
    first: usize,
    words: usize,
) -> Result<ID3D11ShaderResourceView> {
    let description = D3D11_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D11_SRV_DIMENSION_BUFFEREX,
        Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
            BufferEx: D3D11_BUFFEREX_SRV {
                FirstElement: first as u32,
                NumElements: words as u32,
                Flags: D3D11_BUFFEREX_SRV_FLAG_RAW.0 as u32,
            },
        },
    };
    let mut view = None;
    // SAFETY: the description lives through the call.
    unsafe { device.CreateShaderResourceView(buffer, Some(&description), Some(&mut view))? };
    made(view)
}

fn fill(context: &ID3D11DeviceContext, buffer: &ID3D11Buffer, parts: &[(usize, &[u8])]) -> Result<()> {
    // SAFETY: the callers made the buffer at least as large as the parts, and nothing else maps it.
    unsafe {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
        for (offset, data) in parts {
            std::ptr::copy_nonoverlapping(data.as_ptr(), mapped.pData.cast::<u8>().add(*offset), data.len());
        }
        context.Unmap(buffer, 0);
    }
    Ok(())
}

impl Table {
    /// Makes room for `needed` bytes. Returns whether the buffer is a new one.
    fn reserve(&mut self, device: &ID3D11Device, needed: usize) -> Result<bool> {
        if self.buffer.is_some() && self.bytes >= needed {
            return Ok(false);
        }
        let size = needed.max(64 * size_of::<Slot>()).next_power_of_two();
        let buffer = dynamic_buffer(device, size, D3D11_BIND_SHADER_RESOURCE, true)?;
        self.view = Some(raw_view(device, &buffer, 0, size / 4)?);
        self.buffer = Some(buffer);
        self.bytes = size;
        Ok(true)
    }

    fn fill(&mut self, device: &ID3D11Device, context: &ID3D11DeviceContext, data: &[u8]) -> Result<()> {
        self.reserve(device, data.len())?;
        fill(context, self.buffer.as_ref().context("the table was reserved")?, &[(0, data)])
    }
}

fn blend_state(device: &ID3D11Device, blend: Blend) -> Result<ID3D11BlendState> {
    let mut target = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D11_BLEND_ONE,
        DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    match blend {
        Blend::Replace => target.BlendEnable = false.into(),
        Blend::Mode(CompositingMode::SourceOver) => {}
        Blend::Mode(CompositingMode::DestinationOut) => {
            target.SrcBlend = D3D11_BLEND_ZERO;
            target.SrcBlendAlpha = D3D11_BLEND_ZERO;
        }
        Blend::Mode(CompositingMode::DestinationIn) => {
            target.SrcBlend = D3D11_BLEND_ZERO;
            target.SrcBlendAlpha = D3D11_BLEND_ZERO;
            target.DestBlend = D3D11_BLEND_SRC_ALPHA;
            target.DestBlendAlpha = D3D11_BLEND_SRC_ALPHA;
        }
    }
    let mut description = D3D11_BLEND_DESC::default();
    description.RenderTarget[0] = target;
    let mut state = None;
    // SAFETY: the description lives through the call.
    unsafe { device.CreateBlendState(&description, Some(&mut state))? };
    made(state)
}

impl Pooled {
    fn new(device: &ID3D11Device, surface: &Surface) -> Result<Self> {
        let Surface { format, size, levels, .. } = *surface;
        let pixels = match format {
            Format::Color => DXGI_FORMAT_B8G8R8A8_UNORM,
            Format::Chain => DXGI_FORMAT_R8G8B8A8_UNORM,
            Format::Field => DXGI_FORMAT_R16G16B16A16_FLOAT,
        };
        let writes = if format == Format::Chain { D3D11_BIND_UNORDERED_ACCESS } else { D3D11_BIND_RENDER_TARGET };
        let description = D3D11_TEXTURE2D_DESC {
            Width: size[0],
            Height: size[1],
            MipLevels: levels,
            ArraySize: 1,
            Format: pixels,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | writes.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let (mut texture, mut all, mut target) = (None, None, None);
        let mut level_views = Vec::new();
        let mut level_writes = Vec::new();
        // SAFETY: every description lives through its call.
        unsafe {
            device
                .CreateTexture2D(&description, None, Some(&mut texture))
                .with_context(|| format!("a {format:?} surface of {size:?}"))?;
            let texture: ID3D11Texture2D = made(texture)?;
            device.CreateShaderResourceView(&texture, None, Some(&mut all))?;
            if format == Format::Chain {
                for level in 0..levels {
                    let read = D3D11_SHADER_RESOURCE_VIEW_DESC {
                        Format: pixels,
                        ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: level, MipLevels: 1 },
                        },
                    };
                    let write = D3D11_UNORDERED_ACCESS_VIEW_DESC {
                        Format: pixels,
                        ViewDimension: D3D11_UAV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_UNORDERED_ACCESS_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_UAV { MipSlice: level },
                        },
                    };
                    let (mut view, mut access) = (None, None);
                    device.CreateShaderResourceView(&texture, Some(&read), Some(&mut view))?;
                    device.CreateUnorderedAccessView(&texture, Some(&write), Some(&mut access))?;
                    level_views.push(made(view)?);
                    level_writes.push(made(access)?);
                }
            } else {
                device.CreateRenderTargetView(&texture, None, Some(&mut target))?;
            }
            Ok(Self {
                format,
                size,
                levels,
                texture,
                all: made(all)?,
                target,
                level_views,
                level_writes,
                used: false,
                idle: 0,
            })
        }
    }
}

/// Which surfaces a command needs.
fn surfaces_of(command: &Command, mut each: impl FnMut(SurfaceId)) {
    match command {
        Command::Clear(surface) | Command::Copy { to: surface, .. } | Command::Shapes { target: surface, .. } => {
            each(*surface);
        }
        Command::Quad(quad) => {
            each(quad.target);
            for (_, surface) in &quad.textures {
                each(*surface);
            }
        }
        Command::Chain { source, output, .. } => {
            each(*source);
            each(*output);
        }
    }
}

impl Backend {
    fn new(device: &ID3D11Device, context: &ID3D11DeviceContext) -> Result<Self> {
        let (mut layout, mut sampler, mut raster, mut zeros) = (None, None, None, None);
        let attributes: Vec<_> = (0..11u32)
            .map(|index| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("LOC"),
                SemanticIndex: index,
                Format: if index == 10 { DXGI_FORMAT_R32G32B32A32_UINT } else { DXGI_FORMAT_R32G32B32A32_FLOAT },
                InputSlot: 0,
                AlignedByteOffset: 16 * index,
                InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
                InstanceDataStepRate: 1,
            })
            .collect();
        // SAFETY: every description lives through its call.
        unsafe {
            device.CreateInputLayout(&attributes, shaders::SHAPE_VS.dxbc, Some(&mut layout))?;
            let clamped = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: D3D11_FLOAT32_MAX,
                ..Default::default()
            };
            device.CreateSamplerState(&clamped, Some(&mut sampler))?;
            let solid = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                ScissorEnable: true.into(),
                ..Default::default()
            };
            device.CreateRasterizerState(&solid, Some(&mut raster))?;
            let data = [0u32; 4];
            let constants = D3D11_BUFFER_DESC {
                ByteWidth: 16,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            let initial = D3D11_SUBRESOURCE_DATA { pSysMem: data.as_ptr().cast(), ..Default::default() };
            device.CreateBuffer(&constants, Some(&initial), Some(&mut zeros))?;
        }
        Ok(Self {
            device: device.clone(),
            context: context.clone(),
            vertex_shaders: HashMap::new(),
            pixel_shaders: HashMap::new(),
            compute_shaders: HashMap::new(),
            shape_layout: made(layout)?,
            blends: HashMap::new(),
            sampler: made(sampler)?,
            raster: made(raster)?,
            zeros: made(zeros)?,
            slots: Table::default(),
            slot_views: Vec::new(),
            clips: Table::default(),
            elements: Table::default(),
            shapes: None,
            surfaces: Vec::new(),
            images: Vec::new(),
        })
    }

    fn run(&mut self, window: &D3D11RenderPassContext, frame: &Frame, visible: Area) -> Result<()> {
        if frame.commands.is_empty() {
            return Ok(());
        }
        self.upload(window, frame)?;
        // SAFETY: plain state changes with objects that outlive them.
        unsafe {
            let samplers: [_; 11] = std::array::from_fn(|_| Some(self.sampler.clone()));
            self.context.PSSetSamplers(0, Some(&samplers));
            self.context.CSSetSamplers(0, Some(&samplers));
            let zeros = [Some(self.zeros.clone())];
            self.context.VSSetConstantBuffers(0, Some(&zeros));
            self.context.PSSetConstantBuffers(0, Some(&zeros));
            self.context.CSSetConstantBuffers(0, Some(&zeros));
            self.context.RSSetState(&self.raster);
            self.context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            self.context.OMSetDepthStencilState(None, 0);
            let tables = [self.clips.view.clone(), self.elements.view.clone()];
            self.context.PSSetShaderResources(21, Some(&tables));
        }

        let mut last_use = vec![0; frame.surfaces.len()];
        for (index, command) in frame.commands.iter().enumerate() {
            surfaces_of(command, |surface| last_use[surface] = index);
        }
        let mut places: Vec<Option<usize>> = vec![None; frame.surfaces.len()];
        let mut pass = Pass { window, frame, visible, bound: None };
        for (index, command) in frame.commands.iter().enumerate() {
            let mut needed = Vec::new();
            surfaces_of(command, |surface| needed.push(surface));
            for &surface in needed.iter().filter(|&&surface| surface != WINDOW) {
                if places[surface].is_none() {
                    places[surface] = Some(self.take(&frame.surfaces[surface])?);
                }
            }
            self.command(&mut pass, command, &places)?;
            for surface in needed.into_iter().filter(|&surface| surface != WINDOW) {
                if last_use[surface] == index
                    && let Some(place) = places[surface]
                {
                    self.surfaces[place].used = false;
                }
            }
        }
        self.tidy();
        Ok(())
    }

    fn upload(&mut self, window: &D3D11RenderPassContext, frame: &Frame) -> Result<()> {
        let needed = size_of::<Slot>() * frame.slots.len();
        if self.slots.reserve(&self.device, needed)? {
            self.slot_views.clear();
        }
        let buffer = self.slots.buffer.as_ref().context("the slots were reserved")?;
        while self.slot_views.len() < frame.slots.len() {
            let first = self.slot_views.len() * SLOT_WORDS;
            self.slot_views.push(raw_view(&self.device, buffer, first, SLOT_WORDS)?);
        }
        let font = &window.font_rendering_params;
        let [a, b, c, d] = font.gamma_ratios;
        let text = [a, b, c, d, font.grayscale_enhanced_contrast, 0.0, 0.0, 0.0];
        let target = [0.0, 0.0, window.size.width.0 as f32, window.size.height.0 as f32];
        fill(
            &self.context,
            buffer,
            &[
                (0, bytes(&frame.slots)),
                (TEXT_SLOT as usize * size_of::<Slot>(), bytes(&text)),
                (frame.surfaces[WINDOW].target as usize * size_of::<Slot>(), bytes(&target)),
            ],
        )?;
        self.clips.fill(&self.device, &self.context, bytes(&frame.clips))?;
        self.elements.fill(&self.device, &self.context, bytes(&frame.elements))?;

        let data = bytes(&frame.shapes);
        if !data.is_empty() {
            if !self.shapes.as_ref().is_some_and(|(_, size)| *size >= data.len()) {
                let size = data.len().max(16 * 1024).next_power_of_two();
                self.shapes = Some((dynamic_buffer(&self.device, size, D3D11_BIND_VERTEX_BUFFER, false)?, size));
            }
            if let Some((buffer, _)) = &self.shapes {
                fill(&self.context, buffer, &[(0, data)])?;
            }
        }
        Ok(())
    }

    /// Finds a free surface or makes one.
    fn take(&mut self, wanted: &Surface) -> Result<usize> {
        let found = self.surfaces.iter().position(|pooled| {
            !pooled.used
                && pooled.format == wanted.format
                && pooled.size == wanted.size
                && pooled.levels == wanted.levels
        });
        let index = match found {
            Some(index) => index,
            None => {
                self.surfaces.push(Pooled::new(&self.device, wanted)?);
                self.surfaces.len() - 1
            }
        };
        self.surfaces[index].used = true;
        self.surfaces[index].idle = 0;
        Ok(index)
    }

    /// Lets go of what has not been needed for a while.
    fn tidy(&mut self) {
        const KEPT_FRAMES: u32 = 240;
        for surface in &mut self.surfaces {
            surface.used = false;
            surface.idle += 1;
        }
        self.surfaces.retain(|surface| surface.idle <= KEPT_FRAMES);
        self.images.retain(|(image, _)| image.strong_count() > 0);
    }

    fn command(&mut self, pass: &mut Pass, command: &Command, places: &[Option<usize>]) -> Result<()> {
        match command {
            Command::Clear(surface) => {
                let pooled = self.pooled(places, *surface)?;
                let target = pooled.target.as_ref().context("a chain is never cleared")?;
                // SAFETY: the view belongs to this device.
                unsafe { self.context.ClearRenderTargetView(target, &[0.0; 4]) };
            }
            Command::Copy { from, to } => self.copy(pass, *from, self.pooled(places, *to)?)?,
            Command::Shapes { target, first, count, texture, blend } => {
                self.bind_target(pass, *target, places)?;
                let view = match texture {
                    Texture::None => None,
                    Texture::Atlas(id) => pass.window.atlas_texture(*id),
                    Texture::Image(image) => Some(self.image(image)?),
                };
                self.bind_blend(*blend)?;
                let (vertex, pixel) = (self.vertex(&shaders::SHAPE_VS)?, self.pixel(&shaders::SHAPE_PS)?);
                let buffer = self.shapes.as_ref().map(|(buffer, _)| buffer.clone());
                let stride = size_of::<crate::frame::ShapeInstance>() as u32;
                // SAFETY: the instances lie inside of the buffer filled for this frame.
                unsafe {
                    self.context.IASetInputLayout(&self.shape_layout);
                    self.context.IASetVertexBuffers(0, 1, Some(&buffer), Some(&stride), Some(&0));
                    self.context.VSSetShader(&vertex, None);
                    self.context.PSSetShader(&pixel, None);
                    self.context.PSSetShaderResources(0, Some(&[view]));
                    let text = Some(self.slot_views[TEXT_SLOT as usize].clone());
                    self.context.PSSetShaderResources(4, Some(&[text]));
                    self.context.DrawInstanced(4, *count, 0, *first);
                }
            }
            Command::Quad(quad) => self.quad(pass, quad, places)?,
            Command::Chain { source, output, mirror, size, levels } => {
                pass.bound = None;
                let source = self.pooled(places, *source)?.all.clone();
                let output = self.pooled(places, *output)?;
                let (writes, views) = (output.level_writes.clone(), output.level_views.clone());
                let (first, next) =
                    (self.compute(&shaders::CHAIN_MIRROR_CS)?, self.compute(&shaders::CHAIN_DOWNSAMPLE_CS)?);
                let dispatch = |shader: &ID3D11ComputeShader, read, write, register, slot: u32, size: [u32; 2]| {
                    // SAFETY: the level that is written is bound before the one that is read, so no
                    // level is ever bound as both.
                    unsafe {
                        self.context.CSSetShader(shader, None);
                        self.context.CSSetUnorderedAccessViews(1, 1, Some(&Some(write)), None);
                        self.context.CSSetShaderResources(0, Some(&[Some(read)]));
                        let slot = Some(self.slot_views[slot as usize].clone());
                        self.context.CSSetShaderResources(register, Some(&[slot]));
                        self.context.Dispatch(size[0].div_ceil(16), size[1].div_ceil(16), 1);
                    }
                };
                // SAFETY: unbinds the surface that is read next.
                unsafe { self.context.OMSetRenderTargets(None, None) };
                dispatch(&first, source, writes[0].clone(), 4, *mirror, *size);
                for (index, (slot, size)) in levels.iter().enumerate() {
                    dispatch(&next, views[index].clone(), writes[index + 1].clone(), 5, *slot, *size);
                }
                // SAFETY: the chain is read by pixel shaders from here on.
                unsafe {
                    self.context.CSSetUnorderedAccessViews(1, 1, Some(&None), None);
                    self.context.CSSetShaderResources(0, Some(&[None]));
                }
            }
        }
        Ok(())
    }

    fn pooled(&self, places: &[Option<usize>], surface: SurfaceId) -> Result<&Pooled> {
        let place = places[surface].context("the window can't be read directly")?;
        Ok(&self.surfaces[place])
    }

    fn copy(&self, pass: &Pass, from: Area, to: &Pooled) -> Result<()> {
        let size = pass.window.size;
        let whole = Area { left: 0, top: 0, right: size.width.0, bottom: size.height.0 };
        let held = from.intersection(whole);
        if held != from
            && let Some(target) = &to.target
        {
            // The window became smaller after the frame was made.
            // SAFETY: the view belongs to this device.
            unsafe { self.context.ClearRenderTargetView(target, &[0.0; 4]) };
        }
        if held.is_empty() {
            return Ok(());
        }
        let source = D3D11_BOX {
            left: held.left as u32,
            top: held.top as u32,
            front: 0,
            right: held.right as u32,
            bottom: held.bottom as u32,
            back: 1,
        };
        let (x, y) = ((held.left - from.left) as u32, (held.top - from.top) as u32);
        // SAFETY: the box lies inside of the window and the surface is at least as large.
        unsafe {
            self.context.CopySubresourceRegion(&to.texture, 0, x, y, 0, &pass.window.render_target, 0, Some(&source));
        }
        Ok(())
    }

    fn quad(&mut self, pass: &mut Pass, quad: &Quad, places: &[Option<usize>]) -> Result<()> {
        self.bind_target(pass, quad.target, places)?;
        self.bind_blend(quad.blend)?;
        let (vertex, pixel) = (self.vertex(&shaders::SURFACE_VS)?, self.pixel(quad.program)?);
        // SAFETY: the target was bound first, so what is read is not bound for writing any more.
        unsafe {
            self.context.IASetInputLayout(None);
            self.context.VSSetShader(&vertex, None);
            self.context.PSSetShader(&pixel, None);
            self.context.VSSetShaderResources(3, Some(&[Some(self.slot_views[quad.place as usize].clone())]));
            for (register, surface) in &quad.textures {
                let view = self.pooled(places, *surface)?.all.clone();
                self.context.PSSetShaderResources(*register, Some(&[Some(view)]));
            }
            for (register, slot) in &quad.slots {
                let view = self.slot_views[*slot as usize].clone();
                self.context.PSSetShaderResources(*register, Some(&[Some(view)]));
            }
            self.context.Draw(4, 0);
        }
        Ok(())
    }

    fn bind_target(&self, pass: &mut Pass, target: SurfaceId, places: &[Option<usize>]) -> Result<()> {
        if pass.bound == Some(target) {
            return Ok(());
        }
        pass.bound = Some(target);
        let surface = &pass.frame.surfaces[target];
        let (view, [width, height], seen) = if target == WINDOW {
            let size = pass.window.size;
            (pass.window.render_target_view.clone(), [size.width.0 as u32, size.height.0 as u32], pass.visible)
        } else {
            let [width, height] = surface.size;
            let whole = Area { left: 0, top: 0, right: width as i32, bottom: height as i32 };
            let view = self.pooled(places, target)?.target.clone().context("chains are written by compute")?;
            (view, [width, height], whole)
        };
        let viewport =
            D3D11_VIEWPORT { Width: width as f32, Height: height as f32, MaxDepth: 1.0, ..Default::default() };
        let scissor = RECT { left: seen.left, top: seen.top, right: seen.right, bottom: seen.bottom };
        let bound = [Some(self.slot_views[surface.target as usize].clone())];
        // SAFETY: plain state changes with objects that outlive them.
        unsafe {
            self.context.OMSetRenderTargets(Some(&[Some(view)]), None);
            self.context.RSSetViewports(Some(&[viewport]));
            self.context.RSSetScissorRects(Some(&[scissor]));
            self.context.VSSetShaderResources(20, Some(&bound));
            self.context.PSSetShaderResources(20, Some(&bound));
        }
        Ok(())
    }

    fn bind_blend(&mut self, blend: Blend) -> Result<()> {
        if !self.blends.contains_key(&blend) {
            self.blends.insert(blend, blend_state(&self.device, blend)?);
        }
        // SAFETY: the state belongs to this device.
        unsafe { self.context.OMSetBlendState(&self.blends[&blend], None, u32::MAX) };
        Ok(())
    }

    fn vertex(&mut self, program: &'static Program) -> Result<ID3D11VertexShader> {
        if let Some(shader) = self.vertex_shaders.get(program.name) {
            return Ok(shader.clone());
        }
        let mut shader = None;
        // SAFETY: the code was compiled for this stage.
        unsafe { self.device.CreateVertexShader(program.dxbc, None, Some(&mut shader)).context(program.name)? };
        let shader = made(shader)?;
        self.vertex_shaders.insert(program.name, shader.clone());
        Ok(shader)
    }

    fn pixel(&mut self, program: &'static Program) -> Result<ID3D11PixelShader> {
        if let Some(shader) = self.pixel_shaders.get(program.name) {
            return Ok(shader.clone());
        }
        let mut shader = None;
        // SAFETY: the code was compiled for this stage.
        unsafe { self.device.CreatePixelShader(program.dxbc, None, Some(&mut shader)).context(program.name)? };
        let shader = made(shader)?;
        self.pixel_shaders.insert(program.name, shader.clone());
        Ok(shader)
    }

    fn compute(&mut self, program: &'static Program) -> Result<ID3D11ComputeShader> {
        if let Some(shader) = self.compute_shaders.get(program.name) {
            return Ok(shader.clone());
        }
        let mut shader = None;
        // SAFETY: the code was compiled for this stage.
        unsafe { self.device.CreateComputeShader(program.dxbc, None, Some(&mut shader)).context(program.name)? };
        let shader = made(shader)?;
        self.compute_shaders.insert(program.name, shader.clone());
        Ok(shader)
    }

    fn image(&mut self, image: &Rc<ImageData>) -> Result<ID3D11ShaderResourceView> {
        let known = self
            .images
            .iter()
            .find(|(known, _)| known.strong_count() > 0 && std::ptr::eq(known.as_ptr(), Rc::as_ptr(image)));
        if let Some((_, view)) = known {
            return Ok(view.clone());
        }
        let (width, height) = (image.width, image.height);
        anyhow::ensure!(
            image.pixels.len() == 4 * width as usize * height as usize && width > 0 && height > 0,
            "an image of {width}x{height} has {} bytes",
            image.pixels.len()
        );
        let description = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let data = D3D11_SUBRESOURCE_DATA {
            pSysMem: image.pixels.as_ptr().cast(),
            SysMemPitch: 4 * width,
            SysMemSlicePitch: 0,
        };
        let (mut texture, mut view) = (None, None);
        // SAFETY: the pixels were counted above and outlive the call.
        unsafe {
            self.device.CreateTexture2D(&description, Some(&data), Some(&mut texture))?;
            self.device.CreateShaderResourceView(&made(texture)?, None, Some(&mut view))?;
        }
        let view: ID3D11ShaderResourceView = made(view)?;
        self.images.push((Rc::downgrade(image), view.clone()));
        Ok(view)
    }
}

/// The frame being drawn and the target that is bound.
struct Pass<'a> {
    window: &'a D3D11RenderPassContext,
    frame: &'a Frame,
    visible: Area,
    bound: Option<SurfaceId>,
}
