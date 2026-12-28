struct Uniforms {
    source: vec4<f32>,
    rect: vec4<f32>,
    optics: vec4<f32>,
    tint: vec4<f32>,
    radii: vec4<f32>,
    lighting: vec4<f32>,
    extra: vec4<f32>,
    highlight_rgb: vec4<f32>,
    legibility: vec4<f32>,
}

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;
@group(0) @binding(2) var<uniform> u: Uniforms;
@group(0) @binding(3) var sharp_scene: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) idx: u32) -> VertexOut {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    return VertexOut(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv);
}

fn rgb(uv: vec2<f32>) -> vec3<f32> {
    let clamped = clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999));
    return textureSampleLevel(scene, bilinear, clamped, 0.0).rgb;
}

fn rgb_optical(uv: vec2<f32>, blur_mix: f32) -> vec3<f32> {
    let clamped = clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999));
    let sharp = textureSampleLevel(sharp_scene, bilinear, clamped, 0.0).rgb;
    let soft = textureSampleLevel(scene, bilinear, clamped, 0.0).rgb;
    return mix(sharp, soft, blur_mix);
}

fn gaussian_axis(uv: vec2<f32>, axis: vec2<f32>) -> vec4<f32> {
    let sigma = max(u.lighting.y, 0.1);
    let radius = i32(ceil(sigma * 3.0));
    let step_uv = axis / vec2<f32>(textureDimensions(scene));
    let k = -0.5 / (sigma * sigma);
    var result = textureSampleLevel(scene, bilinear, uv, 0.0);
    var total = 1.0;
    for (var i = 1; i <= radius; i += 2) {
        let x = f32(i);
        let a = exp(k * x * x);
        let b = exp(k * (x + 1.0) * (x + 1.0));
        let weight = a + b;
        let delta = step_uv * (x + b / max(weight, 1e-20));
        result += weight * (textureSampleLevel(scene, bilinear, uv - delta, 0.0)
            + textureSampleLevel(scene, bilinear, uv + delta, 0.0));
        total += 2.0 * weight;
    }
    return result / total;
}

@fragment
fn wall_horizontal(v: VertexOut) -> @location(0) vec4<f32> {
    return gaussian_axis(v.uv, vec2<f32>(1.0, 0.0));
}

@fragment
fn wall_vertical(v: VertexOut) -> @location(0) vec4<f32> {
    return gaussian_axis(v.uv, vec2<f32>(0.0, 1.0));
}

fn smooth_level(p: vec2<f32>, radius: f32) -> vec4<f32> {
    let h = vec2<f32>(radius) / vec2<f32>(textureDimensions(scene));
    let x = vec2<f32>(h.x, 0.0);
    let y = vec2<f32>(0.0, h.y);
    let axial = rgb(p + x) + rgb(p - x) + rgb(p + y) + rgb(p - y);
    let corners = rgb(p + x + y) + rgb(p - x - y) + rgb(p + x - y) + rgb(p - x + y);
    return vec4<f32>((4.0 * rgb(p) + 2.0 * axial + corners) / 16.0, 1.0);
}

@fragment
fn down(v: VertexOut) -> @location(0) vec4<f32> {
    return smooth_level(v.uv, u.lighting.x);
}

@fragment
fn up(v: VertexOut) -> @location(0) vec4<f32> {
    return smooth_level(v.uv, u.lighting.x * 0.7);
}

@fragment
fn wipe() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

fn sdf(p: vec2<f32>) -> f32 {
    let top = select(u.radii.x, u.radii.y, p.x >= 0.0);
    let bottom = select(u.radii.w, u.radii.z, p.x >= 0.0);
    let r = select(top, bottom, p.y >= 0.0);
    let q = abs(p) - u.rect.zw + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

fn lens_normal(p: vec2<f32>) -> vec2<f32> {
    let dx = sdf(p + vec2<f32>(1.0, 0.0)) - sdf(p - vec2<f32>(1.0, 0.0));
    let dy = sdf(p + vec2<f32>(0.0, 1.0)) - sdf(p - vec2<f32>(0.0, 1.0));
    let grad = vec2<f32>(dx, dy);
    let normal = grad * inverseSqrt(max(dot(grad, grad), 1e-6));

    return normal;
}

fn bevel_width() -> f32 {
    let half_short_side = min(u.rect.z, u.rect.w);
    return clamp(u.optics.x, 0.5, max(0.5, half_short_side * 0.85));
}

// Holds bright backdrops down so white text on top keeps its contrast.
fn legible(c: vec3<f32>, weight: f32) -> vec3<f32> {
    let cap = u.legibility.x;
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let knee = cap * 0.3;
    if (cap <= 0.0 || lum <= knee) {
        return c;
    }
    // Bright areas bend towards the limit instead of being cut flat at it.
    let room = cap - knee;
    let held = knee + room * (1.0 - exp((knee - lum) / room));
    return c * mix(1.0, held / lum, weight);
}

fn lens_color(position: vec2<f32>, p: vec2<f32>, d: f32, normal: vec2<f32>) -> vec3<f32> {
    let bevel = bevel_width();
    let t = clamp(-d / bevel, 0.0, 1.0);
    let slope = 1.0 - smoothstep(0.0, 1.0, t);
    let edge = 1.0 - t;

    let center = (position - u.source.xy) / u.source.zw;
    let p_norm = p / max(u.rect.zw, vec2<f32>(1.0));
    let refract_edge = -normal * u.optics.y * slope * (0.35 + 0.65 * edge) / u.source.zw;
    let refract_mag = -p_norm * (u.optics.y * 0.12 * u.extra.w) / u.source.zw;
    let shift = refract_edge + refract_mag;

    let spread = clamp(u.optics.w * (0.35 + 0.65 * slope), 0.0, 0.28);
    // The rim bends a sharp picture. The middle, where text and icons sit, stays calm.
    let calm = u.legibility.y * smoothstep(0.15, 0.70, t);
    let blur_mix = max(clamp(u.extra.x * (0.30 + 0.70 * t), 0.0, 1.0), calm);

    let cr = rgb_optical(center + shift * (1.0 + spread), blur_mix).r;
    let cg = rgb_optical(center + shift, blur_mix).g;
    let cb = rgb_optical(center + shift * (1.0 - spread), blur_mix).b;
    return vec3<f32>(cr, cg, cb);

}

@fragment
fn glass(v: VertexOut) -> @location(0) vec4<f32> {
    let position = v.uv * u.source.zw + u.source.xy;
    let p = position - u.rect.xy;
    let pixel = vec2<f32>(abs(dpdx(position.x)), abs(dpdy(position.y)));
    let d = sdf(p);
    let aa = max(fwidth(d), 0.75);
    let coverage = 1.0 - smoothstep(-aa, aa, d);
    if (coverage <= 0.001) {
        discard;
    }
    let d_in = min(d, -0.001);
    let bevel = bevel_width();
    let t = clamp(-d_in / bevel, 0.0, 1.0);
    let slope = 1.0 - smoothstep(0.0, 1.0, t);
    var normal = vec2<f32>(0.0);
    if (t < 1.0 || -d < 1.5 * max(u.extra.y, 0.65)) {
        normal = lens_normal(p);
    }
    let samples = select(1u, u32(u.lighting.x), d_in > -bevel - 1.0);
    var c = vec3<f32>(0.0);
    if (samples <= 1u) {
        c = lens_color(position, p, d_in, normal);
    } else {
        var weight = 0.0;
        for (var i = 0u; i < samples; i++) {
            var row = (i * select(3u, 5u, samples == 16u) + samples / 2u) % samples;
            if (samples == 4u) {
                row = array<u32, 4>(1u, 3u, 0u, 2u)[i];
            }
            let offset = ((vec2<f32>(f32(i), f32(row)) + 0.5) / f32(samples) - 0.5) * pixel;
            let sub_d = min(sdf(p + offset), -0.001);
            c += lens_color(position + offset, p + offset, sub_d, lens_normal(p + offset));
            weight += 1.0;
        }
        c /= max(weight, 1e-5);
    }

    let n3 = normalize(vec3<f32>(normal * slope, sqrt(max(1.0 - slope * slope, 0.05))));
    let fresnel = pow(1.0 - n3.z, 3.4);
    let l1 = normalize(vec3<f32>(u.lighting.z, u.lighting.w, 0.45));
    let l2 = normalize(vec3<f32>(-u.lighting.z, -u.lighting.w, 0.52));
    let spec1 = pow(max(dot(n3, l1), 0.0), 14.0);
    let spec2 = pow(max(dot(n3, l2), 0.0), 18.0) * 0.45;
    let rim_w = max(u.extra.y, 0.65);
    let rim_line = 1.0 - smoothstep(0.0, rim_w, abs(d + rim_w * 0.45));
    let rim_dir = 0.16
        + 0.68 * max(dot(normal, u.lighting.zw), 0.0)
        + 0.36 * max(dot(normal, -u.lighting.zw), 0.0);
    let spec_weight = (fresnel * 0.18 + spec1 * 0.46 + spec2 * 0.28 + rim_line * rim_dir * 0.55)
        * u.lighting.y;
    let highlight = u.highlight_rgb.rgb * spec_weight;

    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let saturated = max(mix(vec3<f32>(lum), c, u.optics.z), vec3<f32>(0.0));
    let grain = fract(52.9829189 * fract(dot(floor(v.position.xy), vec2<f32>(0.06711056, 0.00583715))));
    let dither = (grain - 0.5) * (1.0 + u.extra.z * 2.5) / 255.0;
    let body = legible(mix(saturated, u.tint.rgb, u.tint.a), 0.70 + 0.30 * smoothstep(0.0, 0.45, t));
    let linear = body + highlight + vec3<f32>(dither);
    let alpha = coverage * u.highlight_rgb.a;
    return vec4<f32>(clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0)) * alpha, alpha);
}

@fragment
fn glass_composite(v: VertexOut) -> @location(0) vec4<f32> {
    let position = v.uv * u.source.zw + u.source.xy;
    let p = position - u.rect.xy;
    let d = sdf(p);
    let aa = max(fwidth(d), 0.75);
    let coverage = 1.0 - smoothstep(-aa, aa, d);
    if (coverage <= 0.001) {
        discard;
    }
    let sampled = textureSampleLevel(scene, bilinear, clamp(v.uv, vec2<f32>(0.001), vec2<f32>(0.999)), 0.0);
    let base_rgb = sampled.rgb / max(sampled.a, 0.001);
    let rim_w = max(u.extra.y, 0.65);
    if (-d > max(1.5 * rim_w, aa)) {
        return vec4<f32>(clamp(base_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0) * u.highlight_rgb.a;
    }
    let normal = lens_normal(p);
    let rim_line = 1.0 - smoothstep(0.0, rim_w, abs(d + rim_w * 0.45));
    let rim_dir = 0.16
        + 0.68 * max(dot(normal, u.lighting.zw), 0.0)
        + 0.36 * max(dot(normal, -u.lighting.zw), 0.0);
    let rim_highlight = u.highlight_rgb.rgb * (rim_line * rim_dir * 0.35 * u.lighting.y);
    let final_rgb = clamp(base_rgb + rim_highlight, vec3<f32>(0.0), vec3<f32>(1.0));
    let alpha = coverage * u.highlight_rgb.a;
    return vec4<f32>(final_rgb * alpha, alpha);
}

@fragment
fn edge_blur(v: VertexOut) -> @location(0) vec4<f32> {
    let uv = clamp((v.position.xy - u.source.xy) / u.source.zw, vec2<f32>(0.001), vec2<f32>(0.999));
    let local_y = clamp((v.position.y - u.rect.y) / max(u.rect.w, 1.0), 0.0, 1.0);
    var fade = 1.0;
    if (u.extra.w > 1.5) {
        let local_x = clamp((v.position.x - u.rect.x) / max(u.rect.z * u.extra.y, 1.0), 0.0, 1.0);
        fade = smoothstep(0.0, 1.0, local_x);
    } else if (u.extra.w > 0.5) {
        fade = 1.0 - smoothstep(0.0, 1.0, local_y);
    } else if (u.extra.w < -0.5) {
        fade = smoothstep(0.0, 1.0, local_y);
    }
    let smooth_fade = fade * fade * (3.0 - 2.0 * fade);
    let alpha = clamp(smooth_fade * u.extra.x, 0.0, 1.0);
    if (alpha <= 0.001) {
        discard;
    }
    let soft = textureSampleLevel(scene, bilinear, uv, 0.0).rgb;
    let lum = dot(soft, vec3<f32>(0.2126, 0.7152, 0.0722));
    let saturated = max(mix(vec3<f32>(lum), soft, u.optics.z), vec3<f32>(0.0));
    var tinted = legible(mix(saturated, u.tint.rgb, u.tint.a), 1.0);
    if (abs(u.extra.w) <= 0.5) {
        let centered = (uv - vec2<f32>(0.5)) * vec2<f32>(1.15, 1.05);
        let vig = smoothstep(0.32, 0.92, length(centered));
        tinted = tinted * (1.0 - vig * 0.58);
    }
    return vec4<f32>(clamp(tinted, vec3<f32>(0.0), vec3<f32>(1.0)) * alpha, alpha);
}
