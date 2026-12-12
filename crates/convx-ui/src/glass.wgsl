struct Uniforms {
    source: vec4<f32>,
    rect: vec4<f32>,
    optics: vec4<f32>,
    tint: vec4<f32>,
    radii: vec4<f32>,
    lighting: vec4<f32>,
    extra: vec4<f32>,
    highlight_rgb: vec4<f32>,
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

fn tap_size() -> vec2<f32> {
    return vec2<f32>(u.lighting.x) / vec2<f32>(textureDimensions(scene));
}

@fragment
fn down(v: VertexOut) -> @location(0) vec4<f32> {
    let h = tap_size();
    let p = v.uv;
    let c = 4.0 * rgb(p)
        + rgb(p + h) + rgb(p - h)
        + rgb(p + h * vec2<f32>(1.0, -1.0))
        + rgb(p + h * vec2<f32>(-1.0, 1.0));
    return vec4<f32>(c * 0.125, 1.0);
}

@fragment
fn up(v: VertexOut) -> @location(0) vec4<f32> {
    let h = tap_size();
    let p = v.uv;
    let x = vec2<f32>(2.0 * h.x, 0.0);
    let y = vec2<f32>(0.0, 2.0 * h.y);
    let m = h * vec2<f32>(1.0, -1.0);
    let c = rgb(p + x) + rgb(p - x) + rgb(p + y) + rgb(p - y)
        + 2.0 * (rgb(p + h) + rgb(p - h) + rgb(p + m) + rgb(p - m));
    return vec4<f32>(c / 12.0, 1.0);
}

fn sdf(p: vec2<f32>) -> f32 {
    let top = select(u.radii.x, u.radii.y, p.x >= 0.0);
    let bottom = select(u.radii.w, u.radii.z, p.x >= 0.0);
    let r = select(top, bottom, p.y >= 0.0);
    let q = abs(p) - u.rect.zw + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

@fragment
fn glass(v: VertexOut) -> @location(0) vec4<f32> {
    let p = v.position.xy - u.rect.xy;
    let d = sdf(p);
    let aa = max(fwidth(d), 0.75);
    let coverage = 1.0 - smoothstep(-aa, aa, d);
    if (coverage <= 0.001) {
        discard;
    }
    let dx = sdf(p + vec2<f32>(1.0, 0.0)) - sdf(p - vec2<f32>(1.0, 0.0));
    let dy = sdf(p + vec2<f32>(0.0, 1.0)) - sdf(p - vec2<f32>(0.0, 1.0));
    let grad = vec2<f32>(dx, dy);
    let normal = grad * inverseSqrt(max(dot(grad, grad), 1e-6));

    let bevel = max(u.optics.x, 4.0);
    let t = clamp(-d / bevel, 0.0, 1.0);
    let slope = sqrt(max(0.0, 1.0 - t * t));
    let edge = 1.0 - t;

    let center = (v.position.xy - u.source.xy) / u.source.zw;
    let p_norm = p / max(u.rect.zw, vec2<f32>(1.0));
    let refract_edge = -normal * u.optics.y * slope * (0.35 + 0.65 * edge) / u.source.zw;
    let refract_mag = -p_norm * (u.optics.y * 0.12 * u.extra.w) / u.source.zw;
    let shift = refract_edge + refract_mag;

    let spread = clamp(u.optics.w * (0.35 + 0.65 * slope), 0.0, 0.28);
    let blur_mix = clamp(u.extra.x * (0.30 + 0.70 * t), 0.0, 1.0);

    let cr = rgb_optical(center + shift * (1.0 + spread), blur_mix).r;
    let cg = rgb_optical(center + shift, blur_mix).g;
    let cb = rgb_optical(center + shift * (1.0 - spread), blur_mix).b;
    let c = vec3<f32>(cr, cg, cb);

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
    let linear = mix(saturated, u.tint.rgb, u.tint.a) + highlight + vec3<f32>(dither);
    let alpha = coverage * u.highlight_rgb.a;
    return vec4<f32>(clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0)) * alpha, alpha);
}

@fragment
fn edge_blur(v: VertexOut) -> @location(0) vec4<f32> {
    let uv = clamp((v.position.xy - u.source.xy) / u.source.zw, vec2<f32>(0.001), vec2<f32>(0.999));
    let local_y = clamp((v.position.y - u.rect.y) / max(u.rect.w, 1.0), 0.0, 1.0);
    var fade = 1.0;
    if (u.extra.w > 0.5) {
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
    var tinted = mix(saturated, u.tint.rgb, u.tint.a);
    if (abs(u.extra.w) <= 0.5) {
        let centered = (uv - vec2<f32>(0.5)) * vec2<f32>(1.15, 1.05);
        let vig = smoothstep(0.32, 0.92, length(centered));
        tinted = tinted * (1.0 - vig * 0.58);
    }
    return vec4<f32>(clamp(tinted, vec3<f32>(0.0), vec3<f32>(1.0)) * alpha, alpha);
}
