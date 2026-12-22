// The rim light of glass: IPR's key and fill lights over a shape field, brightening what the window
// already shows. One draw instead of a pass for the light and one for its colour matrix.

@group(0) @binding(4) var<storage, read> light: SDFDiffuseKeyFillHighlightUniforms;
@group(0) @binding(5) var field_texture: texture_2d<f32>;

@fragment
fn highlight_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = window_pixel(position);
    let clipped = clip_coverage(pixel, surface.first_clip, surface.clip_count);
    let field = effectTexel(light.field, field_texture, linear_sampler, pixel);
    let coverage = sdfDiffuseKeyFillHighlightColor(field, light).a;
    let backdrop = texel(source, pixel, surface.origin, surface.limits);
    return vibrant(backdrop, coverage) * surface.color * clipped;
}

/// The same light by itself, for layers that lay it over what is there.
@fragment
fn light_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = window_pixel(position);
    let clipped = clip_coverage(pixel, surface.first_clip, surface.clip_count);
    let field = effectTexel(light.field, field_texture, linear_sampler, pixel);
    return sdfDiffuseKeyFillHighlightColor(field, light) * surface.color * clipped;
}
