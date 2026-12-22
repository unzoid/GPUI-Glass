//! UiUi's layers, drawn on the GPU inside a GPUI frame.
//!
//! A [`layer::Layer`] tree describes the picture, [`paint`] puts it into the frame GPUI is painting.

pub mod color;
pub mod filter;
pub mod geometry;
pub mod glass;
pub mod layer;

#[cfg(target_os = "windows")]
mod d3d11;
mod field;
mod frame;

use crate::frame::{Area, Frame};
use crate::geometry::{Affine, Rect};
use crate::layer::{Glyph, Layer};
use gpui::{Bounds, Pixels, Window};
use std::any::Any;
use std::rc::Rc;

/// Draws `root` above everything `window` painted so far. The origin of `bounds` is that of the
/// superlayer's points, and nothing outside of `bounds` is drawn or read.
pub fn paint(root: &Layer, bounds: Bounds<Pixels>, window: &mut Window) {
    let scale = window.scale_factor();
    let to_pixels = |bounds: Bounds<Pixels>| {
        Rect::from_edges(
            f64::from(f32::from(bounds.left()) * scale),
            f64::from(f32::from(bounds.top()) * scale),
            f64::from(f32::from(bounds.right()) * scale),
            f64::from(f32::from(bounds.bottom()) * scale),
        )
    };
    let visible = Area::around(to_pixels(bounds).intersection(to_pixels(window.content_mask().bounds)));
    if visible.is_empty() {
        return;
    }
    let origin = to_pixels(bounds).origin;
    let size = window.viewport_size();
    let window_size = [size.width, size.height].map(|side| (f32::from(side) * scale).round() as u32);
    let placement =
        Affine::translation(origin.x.round(), origin.y.round()).after(Affine::scale(scale.into(), scale.into()));
    let mut glyphs = |glyph: &Glyph, variant: u8| {
        let size = gpui::px(glyph.size as f32);
        let variant = gpui::point(variant, 0);
        window.glyph_tile(glyph.font, glyph.id, size, variant, scale, glyph.is_emoji).ok().flatten()
    };
    let frame = frame::build(root, placement, window_size, visible, scale.into(), &mut glyphs);
    if !frame.commands.is_empty() {
        window.paint_render_pass(bounds, Rc::new(LayerPass { frame, visible }));
    }
}

struct LayerPass {
    frame: Frame,
    visible: Area,
}

impl gpui::RenderPass for LayerPass {
    #[cfg(target_os = "windows")]
    fn draw(&self, context: &mut dyn Any) -> anyhow::Result<()> {
        match context.downcast_ref::<gpui_renderer_d3d11::D3D11RenderPassContext>() {
            Some(context) => d3d11::run(context, &self.frame, self.visible),
            None => Ok(()),
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn draw(&self, _: &mut dyn Any) -> anyhow::Result<()> {
        Ok(())
    }
}
