// Work in byte-domain RGB as the reference compositor does.
struct Viewport { size: vec2<f32>, zoom: f32, filtered: f32 }
@group(0) @binding(0) var<uniform> viewport: Viewport;
@group(0) @binding(1) var<storage, read> columns: array<u32>;
@group(1) @binding(0) var sprite: texture_2d<f32>;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) shade: vec4<u32>,
    @location(2) nodes_a: vec4<u32>,
    @location(3) nodes_b: vec4<u32>,
    @location(4) clip: vec4<f32>,
}
struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) origin: vec2<f32>,
    @location(1) @interpolate(flat) shade: vec4<u32>,
    @location(2) @interpolate(flat) nodes_a: vec4<u32>,
    @location(3) @interpolate(flat) nodes_b: vec4<u32>,
    @location(4) @interpolate(flat) scale: f32,
    @location(5) @interpolate(flat) overlay_extent: vec2<f32>,
    @location(6) @interpolate(flat) object_scale: f32,
    @location(7) @interpolate(flat) tile: vec2<i32>,
}

@vertex
fn vs(instance: Instance, @builtin(vertex_index) vertex: u32) -> Output {
    let corners = array(vec2(0., 0.), vec2(1., 0.), vec2(0., 1.),
                        vec2(0., 1.), vec2(1., 0.), vec2(1., 1.));
    let scale = select(viewport.zoom, 1., instance.rect.w < 0.);
    let extent = vec2(instance.rect.z, abs(instance.rect.w));
    let overlay = instance.rect.w < 0.;
    var pixel = instance.rect.xy + corners[vertex] * extent;
    if overlay { pixel = clamp(pixel, instance.clip.xy, instance.clip.zw); }
    let relative = pixel * scale / viewport.size;
    var out: Output;
    out.position = vec4(relative * vec2(2., -2.) + vec2(-1., 1.), 0., 1.);
    out.origin = instance.rect.xy;
    out.scale = scale;
    out.overlay_extent = select(vec2(0.), extent, overlay);
    out.object_scale = select(instance.clip.x, 100., overlay);
    out.tile = select(vec2<i32>(instance.clip.zw), vec2(0), overlay);
    out.shade = instance.shade;
    out.nodes_a = instance.nodes_a;
    out.nodes_b = instance.nodes_b;
    return out;
}

fn rgb(word: u32) -> vec3<u32> {
    return vec3(word & 255u, (word >> 8u) & 255u, (word >> 16u) & 255u);
}

fn node(input: Output, index: u32) -> vec3<u32> {
    if index < 4u { return rgb(input.nodes_a[index]); }
    if index < 8u { return rgb(input.nodes_b[index - 4u]); }
    return rgb(input.shade.z);
}

// Accumulate premultiplied samples, then return to the compositor's
// straight-alpha blend. Transparent palette entries must not tint edges.
fn tap(p: vec2<i32>) -> vec4<f32> {
    let c = textureLoad(sprite, p, 0);
    let valid = all(vec2<u32>(p) < textureDimensions(sprite));
    return vec4(c.rgb, 1.) * select(0., c.a, valid);
}

fn quad(p: vec2<i32>, w: vec2<f32>) -> vec4<f32> {
    return mix(mix(tap(p), tap(p + vec2(1, 0)), w.x),
               mix(tap(p + vec2(0, 1)), tap(p + vec2(1, 1)), w.x), w.y);
}

fn sample_area(local: vec2<f32>, scale: f32, center: vec4<f32>, tile: vec2<i32>) -> vec4<f32> {
    let base = vec2<i32>(floor(local - vec2(0.5))) + tile;
    var sum: vec4<f32>;
    if scale == 0.25 {
        let half = vec2(0.5);
        sum = (quad(base - vec2(1, 1), half) + quad(base + vec2(1, -1), half)
             + quad(base + vec2(-1, 1), half) + quad(base + vec2(1, 1), half)) * 0.25;
    } else {
        sum = quad(base, select(fract(local - vec2(0.5)), vec2(0.5), scale == 0.5));
    }
    // The interlocking 78x40 floor masks partition the ground. Blending
    // fractional alpha on both sides of each diagonal would expose the clear.
    let alpha = select(sum.a, center.a, tile.x != 0 || all(textureDimensions(sprite) == vec2(78u, 40u)));
    return vec4(sum.rgb / max(sum.a, 0.000001), alpha);
}

@fragment
fn fs(input: Output) -> @location(0) vec4<f32> {
    var local = input.position.xy / input.scale - input.origin;
    if input.overlay_extent.x > 0. {
        // Multiply before dividing so fractional HUD scales do not round a
        // destination pixel center to the wrong side of a source texel edge.
        local = (local * vec2<f32>(textureDimensions(sprite))) / input.overlay_extent;
    } else if input.object_scale > 0. && input.object_scale != 100. {
        local = floor(local) * 100. / input.object_scale;
    }
    let p = vec2<u32>(local);
    var sample = textureLoad(sprite, vec2<i32>(p) + input.tile, 0);
    if input.tile.x != 0 && sample.a == 0. { discard; }
    let minify = input.scale < 1. && viewport.filtered != 0.;
    if minify {
        sample = sample_area(local, input.scale, sample, input.tile);
    }
    let texel = vec4<u32>(round(sample * 255.));
    if texel.a == 0u { discard; }
    var color = texel.rgb;
    var alpha = texel.a;
    switch input.shade.x {
        case 1u: { color = color * rgb(input.shade.y) / 255u; }
        case 6u: {
            color = color * rgb(input.shade.y) / 255u;
            if minify { color = color * alpha / 255u; }
        }
        case 2u: {
            let start = p.y / 20u * 3u + p.x / 39u;
            let x = p.x % 39u;
            let y = p.y % 20u;
            let tint = (node(input, start) * ((39u - x) * (20u - y))
                      + node(input, start + 1u) * (x * (20u - y))
                      + node(input, start + 3u) * ((39u - x) * y)
                      + node(input, start + 4u) * (x * y)) / 780u;
            color = color * tint / 255u;
        }
        case 3u: { color = color * rgb(columns[input.shade.y + p.x]) / 255u; }
        case 4u: {
            var tint = input.shade.y;
            if input.shade.w != 0u { tint = columns[tint + p.x]; }
            color = color * rgb(tint) / 255u;
            let size = textureDimensions(sprite);
            let c = input.shade.z;
            let left = (c & 255u) * (size.y - p.y) + (c >> 24u) * p.y;
            let right = ((c >> 8u) & 255u) * (size.y - p.y) + ((c >> 16u) & 255u) * p.y;
            let opacity = (left * (size.x - p.x) + right * p.x) / (size.x * size.y);
            alpha = alpha * opacity / 255u;
        }
        case 5u: {
            color = color * rgb(input.shade.y) / 255u;
            let submerged = p.y + input.shade.z >= textureDimensions(sprite).y;
            alpha = alpha * input.shade.w * select(255u, 92u, submerged) / 65025u;
        }
        default: {}
    }
    return vec4<f32>(vec4(color, alpha)) / 255.;
}
