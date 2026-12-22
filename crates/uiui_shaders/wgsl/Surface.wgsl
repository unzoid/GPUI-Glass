// Drawing one surface into another, and the passes that prepare a surface.

@fragment
fn surface_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = window_pixel(position);
    var color = texel(source, pixel, surface.origin, surface.limits) * surface.color;
    if (surface.masking != 0u) {
        let mask = texel(second, pixel, surface.second_origin, surface.second_limits).a;
        color *= select(mask, 1.0 - mask, surface.masking == 2u);
    }
    return color * clip_coverage(pixel, surface.first_clip, surface.clip_count);
}

/// `source` is what the window already shows, `second` decides where and how strongly its colours
/// are changed.
@fragment
fn backdrop_matrix_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = window_pixel(position);
    let backdrop = texel(source, pixel, surface.origin, surface.limits);
    let coverage = texel(second, pixel, surface.second_origin, surface.second_limits).a;
    return vibrant(backdrop, coverage) * surface.color *
        clip_coverage(pixel, surface.first_clip, surface.clip_count);
}

struct Downsample {
    /// Texel of the source under a target pixel: `position * scale + offset`.
    scale: vec2f,
    offset: vec2f,
    /// Source texels that may be read: left, top, right, bottom.
    limits: vec4f,
    taps: array<vec4f, 4>,
    /// 1, 4 or 16.
    count: u32,
}

@group(0) @binding(4) var<storage, read> downsample: Downsample;

/// IPR's backdrop capture (BackdropCopy.wgsl, MIT, Copyright (c) 2026 ktiays).
@fragment
fn downsample_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let center = position.xy * downsample.scale + downsample.offset;
    let texel_size = 1.0 / vec2f(textureDimensions(source));
    let low = downsample.limits.xy + 0.5;
    let high = downsample.limits.zw - 0.5;
    if (downsample.count == 1u) {
        return textureSampleLevel(source, linear_sampler, clamp(center, low, high) * texel_size, 0.0);
    }
    var sum = vec4f(0.0);
    if (downsample.count == 4u) {
        for (var index = 0u; index < 4u; index += 1u) {
            let at = clamp(center + downsample.taps[index].xy, low, high);
            sum += textureSampleLevel(source, linear_sampler, at * texel_size, 0.0);
        }
        return 0.25 * sum;
    }
    for (var index = 0u; index < 16u; index += 1u) {
        let side = vec2f(select(1.0, -1.0, (index & 8u) != 0u), select(1.0, -1.0, (index & 4u) != 0u));
        let at = clamp(center + side * downsample.taps[index & 3u].xy, low, high);
        sum += textureSampleLevel(source, linear_sampler, at * texel_size, 0.0);
    }
    return sum / 16.0;
}

struct FieldBlur {
    /// One texel along the pass, in normalized units.
    step: vec2f,
    sigma: f32,
    /// Taps on each side.
    radius: i32,
}

@group(0) @binding(5) var<storage, read> field_blur: FieldBlur;

/// One axis of the Gaussian that melts a shape field: distance and gradient weighted by coverage.
@fragment
fn field_blur_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(source));
    let center = position.xy / size;
    let scale = -0.5 / (field_blur.sigma * field_blur.sigma);
    var sum = textureSampleLevel(source, linear_sampler, center, 0.0);
    var total = 1.0;
    // Two texels per tap, read between them where their weights balance.
    for (var index = 1; index <= field_blur.radius; index += 2) {
        let near = exp(f32(index * index) * scale);
        let far = exp(f32((index + 1) * (index + 1)) * scale);
        let weight = near + far;
        let at = (f32(index) + far / weight) * field_blur.step;
        sum += weight * (textureSampleLevel(source, linear_sampler, center + at, 0.0) +
            textureSampleLevel(source, linear_sampler, center - at, 0.0));
        total += 2.0 * weight;
    }
    return sum / total;
}

/// Turns a blurred field back into one: distances over coverage, gradients to unit length.
@fragment
fn field_resolve_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let value = textureLoad(source, vec2i(position.xy), 0);
    if (value.a < 0.5) {
        discard;
    }
    return vec4f(value.r / value.a, normalize(value.gb), 1.0);
}
