// Everything a layer draws itself: fills, shadows, glyphs, images and gradients, one instance each.

const KIND_FILL: u32 = 0u;
const KIND_SHADOW: u32 = 1u;
const KIND_MASK: u32 = 2u;
const KIND_IMAGE: u32 = 3u;
const KIND_GRADIENT: u32 = 4u;
const KIND_TEMPLATE: u32 = 5u;
const KIND_EMOJI: u32 = 6u;

struct Shape {
    /// The shape in its own points: left, top, right, bottom.
    @location(0) rect: vec4f,
    /// Its points to window pixels.
    @location(1) matrix: vec4f,
    /// The rest of that transform, then how far the drawn quad reaches past `rect`.
    @location(2) offset_outset: vec4f,
    @location(3) radii: vec4f,
    @location(4) blend_x: vec4f,
    @location(5) blend_y: vec4f,
    /// Premultiplied, with the layer's opacity in it.
    @location(6) color: vec4f,
    /// A gradient's end colour, premultiplied.
    @location(7) end_color: vec4f,
    /// Masks and images: rectangle in texels. Gradients: start and end point.
    @location(8) source: vec4f,
    /// Shadows: blur sigma, then 1 to leave the shape itself out.
    @location(9) parameters: vec4f,
    /// Kind, continuous corners, first clip, clip count.
    @location(10) flags: vec4u,
}

struct ShapeOut {
    @builtin(position) position: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) rect: vec4f,
    @location(2) @interpolate(flat) radii: vec4f,
    @location(3) @interpolate(flat) blend_x: vec4f,
    @location(4) @interpolate(flat) blend_y: vec4f,
    @location(5) @interpolate(flat) color: vec4f,
    @location(6) @interpolate(flat) end_color: vec4f,
    @location(7) @interpolate(flat) source: vec4f,
    @location(8) @interpolate(flat) parameters: vec4f,
    @location(9) @interpolate(flat) flags: vec4u,
}

/// How GPUI draws its own text (`apply_contrast_and_gamma_correction` in its shaders).
struct TextRendering {
    gamma_ratios: vec4f,
    contrast: f32,
}

@group(0) @binding(4) var<storage, read> text_rendering: TextRendering;
@group(0) @binding(0) var shape_texture: texture_2d<f32>;
@group(0) @binding(2) var shape_sampler: sampler;

@vertex
fn shape_vertex(@builtin(vertex_index) index: u32, in: Shape) -> ShapeOut {
    let corner = vec2f(f32(index & 1u), f32((index >> 1u) & 1u));
    let outset = in.offset_outset.zw;
    let local = mix(in.rect.xy - outset, in.rect.zw + outset, corner);
    let pixel = vec2f(dot(in.matrix.xz, local), dot(in.matrix.yw, local)) + in.offset_outset.xy;
    return ShapeOut(
        target_position(pixel), local, in.rect, in.radii, in.blend_x, in.blend_y, in.color, in.end_color,
        in.source, in.parameters, in.flags
    );
}

fn error_function(x: vec2f) -> vec2f {
    let s = sign(x);
    let a = abs(x);
    let r = 1.0 + (0.278393 + (0.230389 + (0.000972 + 0.078108 * a) * a) * a) * a;
    let r2 = r * r;
    return s - s / (r2 * r2);
}

/// The Gaussian blur of a rounded rectangle: exact along x, summed over rows along y.
fn blurred_box(q: vec2f, half_size: vec2f, radii: vec4f, sigma: f32) -> f32 {
    let side_radii = select(radii.xy, radii.wz, q.x > 0.0);
    let radius = select(side_radii.x, side_radii.y, q.y > 0.0);
    let low = clamp(-3.0 * sigma, q.y - half_size.y, q.y + half_size.y);
    let high = clamp(3.0 * sigma, q.y - half_size.y, q.y + half_size.y);
    let step = (high - low) / 8.0;
    var y = low + 0.5 * step;
    var sum = 0.0;
    for (var index = 0; index < 8; index += 1) {
        let row = q.y - y;
        let delta = min(half_size.y - radius - abs(row), 0.0);
        let half_width = half_size.x - radius + sqrt(max(0.0, radius * radius - delta * delta));
        let edges = 0.5 + 0.5 * error_function((q.x + vec2f(-half_width, half_width)) * (0.70710678 / sigma));
        sum += (edges.y - edges.x) * exp(-(y * y) / (2.0 * sigma * sigma)) * step;
        y += step;
    }
    return saturate(sum / (2.50662827 * sigma));
}

/// The coverage of a glyph, adjusted so light and dark text look equally heavy.
fn glyph_coverage(raw: f32, color: vec4f) -> f32 {
    let straight = color.rgb / max(color.a, 1e-4);
    let brightness = dot(straight, vec3f(0.30, 0.59, 0.11));
    let contrast = text_rendering.contrast * saturate(4.0 * (0.75 - brightness));
    let coverage = raw * (contrast + 1.0) / (raw * contrast + 1.0);
    let g = text_rendering.gamma_ratios;
    let correction = (g.x * brightness + g.y) * coverage + (g.z * brightness + g.w);
    return coverage + coverage * (1.0 - coverage) * correction;
}

@fragment
fn shape_fragment(in: ShapeOut) -> @location(0) vec4f {
    let half_size = 0.5 * (in.rect.zw - in.rect.xy);
    let q = in.local - 0.5 * (in.rect.xy + in.rect.zw);
    let footprint = fwidth(in.local);
    let kind = in.flags.x;
    let coverage = rounded_coverage(
        q, footprint, half_size, in.radii, in.blend_x, in.blend_y, in.flags.y != 0u
    );
    let clipped = clip_coverage(window_pixel(in.position), in.flags.z, in.flags.w);
    let t = (in.local - in.rect.xy) / (in.rect.zw - in.rect.xy);
    // Never reads past the outermost texels, where another glyph may lie.
    let texel = clamp(mix(in.source.xy, in.source.zw, t), in.source.xy + 0.5, in.source.zw - 0.5);
    let uv = texel / vec2f(textureDimensions(shape_texture));
    let sampled = textureSampleLevel(shape_texture, shape_sampler, uv, 0.0);
    switch (kind) {
        case KIND_SHADOW: {
            let kept = 1.0 - coverage * in.parameters.y;
            return in.color * (blurred_box(q, half_size, in.radii, in.parameters.x) * kept * clipped);
        }
        case KIND_MASK: {
            return in.color * (glyph_coverage(sampled.r, in.color) * clipped);
        }
        case KIND_EMOJI: {
            return vec4f(sampled.rgb * sampled.a, sampled.a) * (in.color.a * clipped);
        }
        case KIND_IMAGE: {
            return sampled * in.color * (coverage * clipped);
        }
        case KIND_TEMPLATE: {
            return in.color * (sampled.a * coverage * clipped);
        }
        case KIND_GRADIENT: {
            let axis = in.source.zw - in.source.xy;
            let along = saturate(dot(in.local - in.source.xy, axis) / max(dot(axis, axis), 1e-12));
            return mix(in.color, in.end_color, along) * (coverage * clipped);
        }
        default: {
            return in.color * (coverage * clipped);
        }
    }
}
