struct Quad {
    bounds: vec4<f32>,
    color: vec4<f32>,
    uv: vec4<f32>,
    style: vec4<f32>,
    uv_clip: vec4<f32>,
}

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) size: vec2<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,
    @location(4) @interpolate(flat) style: vec4<f32>,
    @location(5) @interpolate(flat) uv_clip: vec4<f32>,
}

@group(0) @binding(0) var<uniform> screen: vec4<f32>;
@group(0) @binding(1) var glyphs: texture_2d_array<f32>;
@group(0) @binding(2) var artwork: texture_2d<f32>;
@group(0) @binding(3) var linear: sampler;
@group(0) @binding(4) var background: texture_2d<f32>;
@group(0) @binding(5) var thumbs: texture_2d_array<f32>;
@group(0) @binding(6) var wallpaper: texture_2d<f32>;
@group(0) @binding(7) var logo: texture_2d<f32>;

fn sd_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

fn sd_triangle(p: vec2<f32>, p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>) -> f32 {
    let e0 = p1 - p0;
    let e1 = p2 - p1;
    let e2 = p0 - p2;
    let v0 = p - p0;
    let v1 = p - p1;
    let v2 = p - p2;
    let pq0 = v0 - e0 * clamp(dot(v0, e0) / max(dot(e0, e0), 1e-6), 0.0, 1.0);
    let pq1 = v1 - e1 * clamp(dot(v1, e1) / max(dot(e1, e1), 1e-6), 0.0, 1.0);
    let pq2 = v2 - e2 * clamp(dot(v2, e2) / max(dot(e2, e2), 1e-6), 0.0, 1.0);
    let s = sign(e0.x * e2.y - e0.y * e2.x);
    let d0 = vec2<f32>(dot(pq0, pq0), s * (v0.x * e0.y - v0.y * e0.x));
    let d1 = vec2<f32>(dot(pq1, pq1), s * (v1.x * e1.y - v1.y * e1.x));
    let d2 = vec2<f32>(dot(pq2, pq2), s * (v2.x * e2.y - v2.y * e2.x));
    let d = min(min(d0, d1), d2);
    return -sqrt(d.x) * sign(d.y);
}

fn sd_ring(p: vec2<f32>, r: f32, thick: f32) -> f32 {
    return abs(length(p) - r) - thick;
}

fn sd_star5(p_in: vec2<f32>, r: f32, rf: f32) -> f32 {
    let k1 = vec2<f32>(0.80901699, -0.58778525);
    let k2 = vec2<f32>(-k1.x, k1.y);
    var p = vec2<f32>(abs(p_in.x), -p_in.y);
    p = p - 2.0 * max(dot(k1, p), 0.0) * k1;
    p = p - 2.0 * max(dot(k2, p), 0.0) * k2;
    p.x = abs(p.x);
    p.y = p.y - r;
    let ba = rf * vec2<f32>(-k1.y, k1.x) - vec2<f32>(0.0, 1.0);
    let h = clamp(dot(p, ba) / dot(ba, ba), 0.0, r);
    return length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y);
}

fn sd_heart(p_in: vec2<f32>) -> f32 {
    var p = vec2<f32>(abs(p_in.x), 0.52 - p_in.y);
    if (p.y + p.x > 1.0) {
        return sqrt(dot(p - vec2<f32>(0.25, 0.75), p - vec2<f32>(0.25, 0.75))) - sqrt(2.0) / 4.0;
    }
    let a = dot(p - vec2<f32>(0.0, 1.0), p - vec2<f32>(0.0, 1.0));
    let t = 0.5 * max(p.x + p.y, 0.0);
    let b = dot(p - vec2<f32>(t, t), p - vec2<f32>(t, t));
    return sqrt(min(a, b)) * sign(p.x - p.y);
}

// One of the two arrows of the repeat icon. The other one is the same, turned around.
fn half_loop(p: vec2<f32>) -> f32 {
    let ring = abs(sd_box(p, vec2<f32>(0.74, 0.46), 0.30)) - 0.075;
    let line = max(ring, max(p.y - 0.02, p.x - 0.42));
    let head = sd_triangle(p, vec2<f32>(0.34, -0.78), vec2<f32>(0.76, -0.46), vec2<f32>(0.34, -0.14));
    return min(line, head);
}

fn crossing_arrow(p: vec2<f32>) -> f32 {
    let start = sd_segment(p, vec2<f32>(-0.78, -0.42), vec2<f32>(-0.44, -0.42));
    let slope = sd_segment(p, vec2<f32>(-0.44, -0.42), vec2<f32>(0.18, 0.42));
    let end = sd_segment(p, vec2<f32>(0.18, 0.42), vec2<f32>(0.42, 0.42));
    let head = sd_triangle(p, vec2<f32>(0.40, 0.12), vec2<f32>(0.82, 0.42), vec2<f32>(0.40, 0.72));
    return min(min(start, min(slope, end)) - 0.075, head);
}

fn icon_sdf(id: u32, p: vec2<f32>) -> f32 {
    let st = 0.075;
    switch id {
    case 1u: {
        let roof = sd_triangle(p, vec2<f32>(0.0, -0.76), vec2<f32>(0.78, -0.02), vec2<f32>(-0.78, -0.02));
        let body = sd_box(p - vec2<f32>(0.0, 0.30), vec2<f32>(0.54, 0.44), 0.08);
        let door = sd_box(p - vec2<f32>(0.0, 0.48), vec2<f32>(0.18, 0.28), 0.04);
        return max(min(roof, body), -door);
    }
    case 2u: {
        let dot_c = length(p) - 0.14;
        let r1 = sd_ring(p, 0.38, 0.065);
        let r2 = sd_ring(p, 0.66, 0.065);
        let arc_mask = abs(p.y) - abs(p.x) * 1.15;
        let arcs = max(min(r1, r2), arc_mask);
        return min(dot_c, arcs);
    }
    case 3u: {
        let top = sd_box(p - vec2<f32>(0.0, -0.58), vec2<f32>(0.42, 0.055), 0.055);
        let mid = sd_box(p - vec2<f32>(0.0, -0.36), vec2<f32>(0.56, 0.055), 0.055);
        let card = sd_box(p - vec2<f32>(0.0, 0.22), vec2<f32>(0.68, 0.48), 0.12);
        let note_head = length(p - vec2<f32>(-0.08, 0.38)) - 0.13;
        let note_stem = sd_segment(p, vec2<f32>(0.04, 0.36), vec2<f32>(0.04, -0.06)) - 0.05;
        let note_flag = sd_segment(p, vec2<f32>(0.04, -0.06), vec2<f32>(0.24, 0.04)) - 0.05;
        let note = min(note_head, min(note_stem, note_flag));
        return min(min(top, mid), max(card, -note));
    }
    case 4u: {
        let b1 = sd_box(p - vec2<f32>(-0.34, -0.34), vec2<f32>(0.26, 0.26), 0.10);
        let b2 = sd_box(p - vec2<f32>(0.34, -0.34), vec2<f32>(0.26, 0.26), 0.10);
        let b3 = sd_box(p - vec2<f32>(-0.34, 0.34), vec2<f32>(0.26, 0.26), 0.10);
        let b4 = sd_box(p - vec2<f32>(0.34, 0.34), vec2<f32>(0.26, 0.26), 0.10);
        return min(min(b1, b2), min(b3, b4));
    }
    case 5u: {
        let c = sd_ring(p - vec2<f32>(-0.12, -0.12), 0.44, 0.085);
        let h = sd_segment(p, vec2<f32>(0.20, 0.20), vec2<f32>(0.68, 0.68)) - 0.095;
        return min(c, h);
    }
    case 6u: {
        return sd_triangle(p, vec2<f32>(-0.42, -0.60), vec2<f32>(0.62, 0.0), vec2<f32>(-0.42, 0.60)) - 0.08;
    }
    case 7u: {
        let l = sd_box(p - vec2<f32>(-0.28, 0.0), vec2<f32>(0.16, 0.58), 0.10);
        let r = sd_box(p - vec2<f32>(0.28, 0.0), vec2<f32>(0.16, 0.58), 0.10);
        return min(l, r);
    }
    case 8u: {
        let t1 = sd_triangle(p, vec2<f32>(0.02, -0.46), vec2<f32>(0.02, 0.46), vec2<f32>(-0.68, 0.0)) - 0.06;
        let t2 = sd_triangle(p, vec2<f32>(0.68, -0.46), vec2<f32>(0.68, 0.46), vec2<f32>(-0.02, 0.0)) - 0.06;
        return min(t1, t2);
    }
    case 9u: {
        let t1 = sd_triangle(p, vec2<f32>(-0.68, -0.46), vec2<f32>(0.02, 0.0), vec2<f32>(-0.68, 0.46)) - 0.06;
        let t2 = sd_triangle(p, vec2<f32>(-0.02, -0.46), vec2<f32>(0.68, 0.0), vec2<f32>(-0.02, 0.46)) - 0.06;
        return min(t1, t2);
    }
    case 10u: {
        let h = sd_heart(p * 0.92);
        return abs(h) - 0.065;
    }
    case 11u: {
        return sd_heart(p * 0.92);
    }
    case 12u: {
        return abs(sd_star5(p, 0.72, 0.44)) - 0.065;
    }
    case 13u: {
        return sd_star5(p, 0.72, 0.44);
    }
    case 14u: {
        let d1 = length(p - vec2<f32>(-0.48, 0.0)) - 0.13;
        let d2 = length(p) - 0.13;
        let d3 = length(p - vec2<f32>(0.48, 0.0)) - 0.13;
        return min(d1, min(d2, d3));
    }
    case 15u: {
        let s1 = sd_segment(p, vec2<f32>(0.24, -0.52), vec2<f32>(-0.28, 0.0)) - 0.10;
        let s2 = sd_segment(p, vec2<f32>(-0.28, 0.0), vec2<f32>(0.24, 0.52)) - 0.10;
        return min(s1, s2);
    }
    case 16u: {
        let s1 = sd_segment(p, vec2<f32>(-0.24, -0.52), vec2<f32>(0.28, 0.0)) - 0.10;
        let s2 = sd_segment(p, vec2<f32>(0.28, 0.0), vec2<f32>(-0.24, 0.52)) - 0.10;
        return min(s1, s2);
    }
    case 17u: {
        let box_s = abs(sd_box(p - vec2<f32>(0.0, 0.24), vec2<f32>(0.48, 0.44), 0.10)) - st;
        let cut = sd_box(p - vec2<f32>(0.0, -0.22), vec2<f32>(0.28, 0.24), 0.0);
        let stem = sd_segment(p, vec2<f32>(0.0, 0.20), vec2<f32>(0.0, -0.64)) - st;
        let a1 = sd_segment(p, vec2<f32>(0.0, -0.64), vec2<f32>(-0.26, -0.36)) - st;
        let a2 = sd_segment(p, vec2<f32>(0.0, -0.64), vec2<f32>(0.26, -0.36)) - st;
        return min(max(box_s, -cut), min(stem, min(a1, a2)));
    }
    case 18u: {
        let dot_top = length(p - vec2<f32>(0.0, -0.46)) - 0.11;
        let stem = sd_box(p - vec2<f32>(0.0, 0.16), vec2<f32>(0.09, 0.36), 0.06);
        return min(dot_top, stem);
    }
    case 19u, 20u, 21u: {
        let spk = sd_box(p - vec2<f32>(-0.48, 0.0), vec2<f32>(0.18, 0.22), 0.05);
        let cone = sd_triangle(p, vec2<f32>(-0.42, 0.0), vec2<f32>(0.02, -0.48), vec2<f32>(0.02, 0.48)) - 0.04;
        var d = min(spk, cone);
        if (id == 19u) {
            let x1 = sd_segment(p, vec2<f32>(0.26, -0.22), vec2<f32>(0.68, 0.22)) - 0.07;
            let x2 = sd_segment(p, vec2<f32>(0.68, -0.22), vec2<f32>(0.26, 0.22)) - 0.07;
            d = min(d, min(x1, x2));
        } else {
            let w1 = max(sd_ring(p - vec2<f32>(0.06, 0.0), 0.30, 0.06), -(p.x - 0.14));
            d = min(d, w1);
            if (id == 21u) {
                let w2 = max(sd_ring(p - vec2<f32>(0.06, 0.0), 0.56, 0.06), -(p.x - 0.18));
                d = min(d, w2);
            }
        }
        return d;
    }
    case 22u: {
        let bubble = abs(sd_box(p - vec2<f32>(0.0, -0.08), vec2<f32>(0.60, 0.48), 0.18)) - st;
        let tail = sd_segment(p, vec2<f32>(-0.24, 0.40), vec2<f32>(-0.44, 0.66)) - st;
        let q1 = length(p - vec2<f32>(-0.18, -0.10)) - 0.11;
        let q2 = length(p - vec2<f32>(0.18, -0.10)) - 0.11;
        return min(min(bubble, tail), min(q1, q2));
    }
    case 23u: {
        let l1 = sd_box(p - vec2<f32>(0.0, -0.44), vec2<f32>(0.62, 0.075), 0.075);
        let l2 = sd_box(p - vec2<f32>(0.0, 0.0), vec2<f32>(0.62, 0.075), 0.075);
        let l3 = sd_box(p - vec2<f32>(-0.12, 0.44), vec2<f32>(0.50, 0.075), 0.075);
        return min(l1, min(l2, l3));
    }
    case 24u: {
        let r1 = max(sd_ring(p - vec2<f32>(0.0, 0.06), 0.58, 0.065), p.y - 0.34);
        let r2 = max(sd_ring(p - vec2<f32>(0.0, 0.06), 0.34, 0.065), p.y - 0.24);
        let tri = sd_triangle(p, vec2<f32>(0.0, 0.14), vec2<f32>(0.34, 0.64), vec2<f32>(-0.34, 0.64)) - 0.03;
        return min(min(r1, r2), tri);
    }
    case 25u: {
        let ring = sd_ring(p, 0.62, 0.075);
        let h1 = sd_segment(p, vec2<f32>(0.0, 0.0), vec2<f32>(0.0, -0.36)) - 0.07;
        let h2 = sd_segment(p, vec2<f32>(0.0, 0.0), vec2<f32>(0.28, 0.18)) - 0.07;
        return min(ring, min(h1, h2));
    }
    case 26u, 27u: {
        let loop_d = min(half_loop(p), half_loop(-p));
        let one = min(
            sd_segment(p, vec2<f32>(0.04, -0.17), vec2<f32>(0.04, 0.19)),
            sd_segment(p, vec2<f32>(0.04, -0.17), vec2<f32>(-0.09, -0.08))
        ) - 0.06;
        return min(loop_d, select(1.0, one, id == 27u));
    }
    case 28u: {
        let b1 = sd_box(p - vec2<f32>(-0.46, 0.14), vec2<f32>(0.11, 0.48), 0.08);
        let b2 = sd_box(p - vec2<f32>(0.0, -0.06), vec2<f32>(0.11, 0.66), 0.08);
        let b3 = sd_box(p - vec2<f32>(0.46, 0.22), vec2<f32>(0.11, 0.40), 0.08);
        return min(b1, min(b2, b3));
    }
    case 29u: {
        let head = length(p - vec2<f32>(-0.22, 0.40)) - 0.22;
        let stem = sd_segment(p, vec2<f32>(-0.04, 0.38), vec2<f32>(-0.04, -0.54)) - 0.08;
        let flag = sd_segment(p, vec2<f32>(-0.04, -0.54), vec2<f32>(0.42, -0.32)) - 0.09;
        return min(head, min(stem, flag));
    }
    case 30u: {
        let s1 = sd_segment(p, vec2<f32>(-0.46, -0.46), vec2<f32>(0.46, 0.46)) - 0.09;
        let s2 = sd_segment(p, vec2<f32>(0.46, -0.46), vec2<f32>(-0.46, 0.46)) - 0.09;
        return min(s1, s2);
    }
    case 31u: {
        let body = sd_box(p - vec2<f32>(0.0, 0.12), vec2<f32>(0.68, 0.46), 0.12);
        let tab = sd_box(p - vec2<f32>(-0.26, -0.34), vec2<f32>(0.34, 0.16), 0.08);
        return min(body, tab);
    }
    case 32u: {
        let h = sd_box(p, vec2<f32>(0.54, 0.09), 0.07);
        let v = sd_box(p, vec2<f32>(0.09, 0.54), 0.07);
        return min(h, v);
    }
    case 33u: {
        let frame = abs(sd_box(p, vec2<f32>(0.68, 0.54), 0.14)) - 0.065;
        let div = sd_box(p - vec2<f32>(-0.22, 0.0), vec2<f32>(0.055, 0.50), 0.03);
        return min(frame, div);
    }
    case 34u: {
        let down = crossing_arrow(p);
        let up = crossing_arrow(vec2<f32>(p.x, -p.y));
        return min(down, max(up, 0.10 - down));
    }
    case 35u: {
        let cap = sd_box(p - vec2<f32>(0.0, -0.20), vec2<f32>(0.24, 0.38), 0.24);
        let arc = max(sd_ring(p - vec2<f32>(0.0, -0.04), 0.44, 0.065), -p.y);
        let stem = sd_segment(p, vec2<f32>(0.0, 0.40), vec2<f32>(0.0, 0.70)) - 0.065;
        let base = sd_segment(p, vec2<f32>(-0.26, 0.70), vec2<f32>(0.26, 0.70)) - 0.065;
        return min(min(cap, arc), min(stem, base));
    }
    case 36u: {
        let ring = max(sd_ring(p, 0.52, 0.08), -(p.x - p.y * 0.3));
        let ring2 = max(sd_ring(p, 0.52, 0.08), (p.x - 0.12));
        let tip = sd_triangle(p, vec2<f32>(0.28, -0.74), vec2<f32>(0.64, -0.38), vec2<f32>(0.18, -0.34));
        return min(min(ring, ring2), tip);
    }
    case 37u: {
        let h1 = length(p - vec2<f32>(-0.22, -0.26)) - 0.22;
        let b1 = sd_box(p - vec2<f32>(-0.22, 0.34), vec2<f32>(0.34, 0.24), 0.18);
        let h2 = length(p - vec2<f32>(0.32, -0.20)) - 0.17;
        let b2 = sd_box(p - vec2<f32>(0.34, 0.34), vec2<f32>(0.26, 0.20), 0.14);
        return min(min(h1, b1), min(h2, b2));
    }
    case 38u: {
        let outer = sd_ring(p, 0.46, 0.14);
        let hole = length(p) - 0.22;
        let c1 = sd_box(p, vec2<f32>(0.14, 0.72), 0.06);
        let c2 = sd_box(p, vec2<f32>(0.72, 0.14), 0.06);
        return max(min(outer, min(c1, c2)), -hole);
    }
    case 39u: {
        let ring = sd_ring(p, 0.68, 0.07);
        let stem = sd_segment(p, vec2<f32>(0.0, -0.36), vec2<f32>(0.0, 0.30)) - 0.075;
        let l1 = sd_segment(p, vec2<f32>(0.0, 0.34), vec2<f32>(-0.26, 0.08)) - 0.075;
        let l2 = sd_segment(p, vec2<f32>(0.0, 0.34), vec2<f32>(0.26, 0.08)) - 0.075;
        return min(ring, min(stem, min(l1, l2)));
    }
    case 40u: {
        let h = sd_box(p, vec2<f32>(0.58, 0.08), 0.08);
        let v = sd_box(p, vec2<f32>(0.08, 0.58), 0.08);
        let c = length(p) - 0.24;
        return min(c, min(h, v));
    }
    case 41u: {
        let b = sd_box(p - vec2<f32>(0.0, 0.18), vec2<f32>(0.58, 0.28), 0.24);
        let c1 = length(p - vec2<f32>(-0.18, -0.06)) - 0.30;
        let c2 = length(p - vec2<f32>(0.22, 0.0)) - 0.24;
        return min(b, min(c1, c2));
    }
    case 42u: {
        let lid = sd_box(p - vec2<f32>(0.0, -0.48), vec2<f32>(0.58, 0.07), 0.04);
        let body = abs(sd_box(p - vec2<f32>(0.0, 0.14), vec2<f32>(0.44, 0.48), 0.08)) - 0.07;
        return min(lid, body);
    }
    case 43u: {
        let box_s = abs(sd_box(p, vec2<f32>(0.62, 0.52), 0.12)) - 0.07;
        let bar = sd_box(p - vec2<f32>(0.24, 0.0), vec2<f32>(0.055, 0.46), 0.03);
        return min(box_s, bar);
    }
    case 44u: {
        let head = length(p - vec2<f32>(0.0, -0.26)) - 0.26;
        let body = sd_box(p - vec2<f32>(0.0, 0.38), vec2<f32>(0.44, 0.26), 0.20);
        return min(head, body);
    }
    case 45u: {
        let cuff = sd_box(p - vec2<f32>(-0.60, -0.22), vec2<f32>(0.13, 0.40), 0.06);
        let hand = sd_box(p - vec2<f32>(0.18, -0.22), vec2<f32>(0.52, 0.40), 0.16);
        let thumb = sd_segment(p, vec2<f32>(0.0, 0.10), vec2<f32>(0.16, 0.60)) - 0.17;
        return min(cuff, min(hand, thumb));
    }
    case 46u: {
        let frame = abs(sd_box(p, vec2<f32>(0.70, 0.54), 0.16)) - 0.065;
        let art = sd_box(p - vec2<f32>(-0.28, 0.0), vec2<f32>(0.22, 0.24), 0.06);
        let line1 = sd_box(p - vec2<f32>(0.30, -0.12), vec2<f32>(0.20, 0.055), 0.04);
        let line2 = sd_box(p - vec2<f32>(0.24, 0.12), vec2<f32>(0.14, 0.055), 0.04);
        return min(min(frame, art), min(line1, line2));
    }
    case 47u: {
        let lens = max(length(p - vec2<f32>(0.0, 0.52)) - 0.92, length(p + vec2<f32>(0.0, 0.52)) - 0.92);
        let eye = min(abs(lens) - 0.065, length(p) - 0.19);
        let gap = sd_segment(p, vec2<f32>(-0.58, -0.62), vec2<f32>(0.58, 0.62));
        return min(max(eye, 0.15 - gap), gap - 0.065);
    }
    case 48u: {
        let l1 = sd_segment(p, vec2<f32>(-0.60, -0.42), vec2<f32>(0.60, -0.42));
        let l2 = sd_segment(p, vec2<f32>(-0.60, 0.0), vec2<f32>(0.60, 0.0));
        let l3 = sd_segment(p, vec2<f32>(-0.60, 0.42), vec2<f32>(0.60, 0.42));
        return min(l1, min(l2, l3)) - 0.08;
    }
    case 49u: {
        let bubble = sd_box(p - vec2<f32>(0.0, -0.10), vec2<f32>(0.72, 0.52), 0.22);
        let tail = sd_triangle(p, vec2<f32>(-0.44, 0.34), vec2<f32>(0.02, 0.34), vec2<f32>(-0.44, 0.78));
        let q = vec2<f32>(abs(p.x), p.y + 0.10);
        let dots = min(length(q) - 0.10, length(q - vec2<f32>(0.34, 0.0)) - 0.10);
        return max(min(bubble, tail), -dots);
    }
    case 50u: {
        let q = vec2<f32>(p.x, -p.y);
        let cuff = sd_box(q - vec2<f32>(-0.60, -0.22), vec2<f32>(0.13, 0.40), 0.06);
        let hand = sd_box(q - vec2<f32>(0.18, -0.22), vec2<f32>(0.52, 0.40), 0.16);
        let thumb = sd_segment(q, vec2<f32>(0.0, 0.10), vec2<f32>(0.16, 0.60)) - 0.17;
        return min(cuff, min(hand, thumb));
    }
    case 51u: {
        let q = abs(p);
        let diagonal = sd_segment(q, vec2<f32>(0.24, 0.24), vec2<f32>(0.60, 0.60));
        let a = sd_segment(q, vec2<f32>(0.60, 0.60), vec2<f32>(0.60, 0.26));
        let b = sd_segment(q, vec2<f32>(0.60, 0.60), vec2<f32>(0.26, 0.60));
        return min(diagonal, min(a, b)) - 0.08;
    }
    case 52u: {
        let q = vec2<f32>(p.x + p.y, p.y - p.x) * 0.7071;
        let half_link = vec2<f32>(abs(q.x) - 0.38, q.y);
        let ring = abs(sd_box(half_link, vec2<f32>(0.32, 0.24), 0.24)) - st;
        let gap = abs(q.x) - 0.12;
        let bridge = sd_segment(q, vec2<f32>(-0.26, 0.0), vec2<f32>(0.26, 0.0)) - st;
        return min(max(ring, -gap), bridge);
    }
    case 53u: {
        let s1 = sd_segment(p, vec2<f32>(-0.52, -0.24), vec2<f32>(0.0, 0.28));
        let s2 = sd_segment(p, vec2<f32>(0.0, 0.28), vec2<f32>(0.52, -0.24));
        return min(s1, s2) - 0.10;
    }
    case 54u: {
        let s1 = sd_segment(p, vec2<f32>(-0.52, 0.24), vec2<f32>(0.0, -0.28));
        let s2 = sd_segment(p, vec2<f32>(0.0, -0.28), vec2<f32>(0.52, 0.24));
        return min(s1, s2) - 0.10;
    }
    case 55u: {
        let s1 = sd_segment(p, vec2<f32>(-0.54, 0.02), vec2<f32>(-0.16, 0.42));
        let s2 = sd_segment(p, vec2<f32>(-0.16, 0.42), vec2<f32>(0.56, -0.40));
        return min(s1, s2) - 0.10;
    }
    case 56u: {
        let frame = abs(sd_box(p, vec2<f32>(0.74, 0.46), 0.14)) - 0.065;
        let q = vec2<f32>(abs(p.x), p.y + 0.14);
        let keys = min(length(q) - 0.075, length(q - vec2<f32>(0.34, 0.0)) - 0.075);
        let bar = sd_segment(p, vec2<f32>(-0.26, 0.20), vec2<f32>(0.26, 0.20)) - 0.065;
        return min(frame, min(keys, bar));
    }
    default: {
        return 1.0;
    }
    }
}

// Positive amounts dissolve the right side of a picture, negative ones the bottom.
fn picture_fade(v: Vertex) -> f32 {
    let amount = v.style.w;
    if (amount == 0.0) {
        return 1.0;
    }
    let at = v.local / max(v.size, vec2<f32>(1.0));
    let along = select(at.y, at.x, amount > 0.0);
    return 1.0 - smoothstep(1.0 - abs(amount), 1.0, along);
}

@vertex
fn rectangle(
    @builtin(vertex_index) id: u32,
    @location(0) bounds: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) style: vec4<f32>,
    @location(4) uv_clip: vec4<f32>,
    @location(5) clip: vec4<f32>
) -> Vertex {
    var k = array(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0)
    )[id];
    var part = k;
    if (u32(round(style.y)) == 7u) {
        part = mix(uv_clip.xy, uv_clip.zw, k);
    }
    var local = part * bounds.zw;
    var px = local + bounds.xy;
    let inside = clamp(px, clip.xy, clip.zw);
    if (any(inside != px)) {
        px = inside;
        local = px - bounds.xy;
        k = local / max(bounds.zw, vec2<f32>(0.0001));
    }
    let ndc = px / screen.xy * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    var at = k;
    if (u32(round(style.y)) == 2u && style.z != 0.0) {
        let c = cos(style.z);
        let s = sin(style.z);
        let p = k - vec2<f32>(0.5);
        at = vec2<f32>(p.x * c + p.y * s, p.y * c - p.x * s) + vec2<f32>(0.5);
    }
    return Vertex(vec4<f32>(ndc, 0.0, 1.0), at * uv.zw + uv.xy, local, bounds.zw, color, style, uv_clip);
}

@fragment
fn ink(v: Vertex) -> @location(0) vec4<f32> {
    let kind = u32(round(v.style.y));
    let radius = min(v.style.x, min(v.size.x, v.size.y) * 0.5);
    let q = abs(v.local - v.size * 0.5) - v.size * 0.5 + vec2<f32>(radius);
    let edge = min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - radius;
    let coverage = 1.0 - smoothstep(-0.75, 0.75, edge);
    let glyph_size = vec2<f32>(textureDimensions(glyphs));
    let uv_scale = vec2<f32>(4096.0) / glyph_size;
    let page = i32(floor(v.uv_clip.y * 2.0));
    let origin = vec2<f32>(0.0, f32(page) * 0.5);
    let glyph_uv = (v.uv - origin) * uv_scale;
    var rgb = v.color.rgb;
    var alpha = v.color.a * coverage;
    if (kind == 1u) {
        var mask = textureSampleLevel(glyphs, linear, glyph_uv, page, 0.0).r;
        if (v.style.w > 0.0) {
            let low = glyph_uv + vec2<f32>((v.uv_clip.z - v.uv_clip.x) * uv_scale.x, 0.0);
            mask += textureSampleLevel(glyphs, linear, low, page, 0.0).r / 256.0;
        }
        alpha = v.color.a * mask;
    } else if (kind == 2u) {
        let photo = textureSampleLevel(artwork, linear, v.uv, 0.0);
        rgb = photo.rgb;
        alpha = photo.a * coverage * v.color.a * picture_fade(v);
    } else if (kind == 3u) {
        let logical = vec2<f32>(4096.0, screen.z);
        let grid = logical / vec2<f32>(textureDimensions(thumbs));
        let tile = floor(v.uv_clip.xy * grid);
        let layer = i32(tile.y * grid.x + tile.x);
        var t: vec4<f32>;
        if (v.style.z > 0.0) {
            // Gaussian blur in atlas UV space, clamped to this thumbnail's cell.
            let sigma = v.style.z;
            let lo = v.uv_clip.xy + vec2<f32>(0.5) / logical;
            let hi = v.uv_clip.zw - vec2<f32>(0.5) / logical;
            var acc = vec4<f32>(0.0);
            var wsum = 0.0;
            for (var iy = -4; iy <= 4; iy += 1) {
                for (var ix = -4; ix <= 4; ix += 1) {
                    let o = vec2<f32>(f32(ix), f32(iy)) * 0.5;
                    let w = exp(-dot(o, o) * 0.5);
                    let p = clamp(v.uv + o * sigma, lo, hi);
                    acc += textureSampleLevel(thumbs, linear, p * grid - tile, layer, 0.0) * w;
                    wsum += w;
                }
            }
            t = acc / wsum;
        } else {
            t = textureSampleLevel(thumbs, linear, v.uv * grid - tile, layer, 0.0);
        }
        rgb = t.rgb;
        alpha = t.a * coverage * v.color.a * picture_fade(v);
    } else if (kind == 4u) {
        let cutoff = v.style.z * v.size.x;
        alpha = v.color.a * textureSampleLevel(glyphs, linear, glyph_uv, page, 0.0).r * (1.0 - smoothstep(cutoff - 0.8, cutoff + 0.8, v.local.x));
    } else if (kind == 5u) {
        let thick = max(v.style.z, 1.0);
        let ring = (1.0 - smoothstep(-0.75, 0.75, edge)) * smoothstep(-thick - 0.75, -thick + 0.75, edge);
        alpha = v.color.a * ring;
    } else if (kind == 6u) {
        let p = (v.local / max(v.size, vec2<f32>(1.0)) - vec2<f32>(0.5)) * 2.0;
        let d = icon_sdf(u32(round(v.style.z)), p);
        let aa = max(fwidth(d), 0.04);
        alpha = v.color.a * (1.0 - smoothstep(-aa, aa, d));
    } else if (kind == 7u) {
        let blur = max(v.style.z, 1.0);
        let inner = v.size * 0.5 - vec2<f32>(blur);
        let r = min(radius, min(inner.x, inner.y));
        let sq = abs(v.local - v.size * 0.5) - inner + vec2<f32>(r);
        let sd = min(max(sq.x, sq.y), 0.0) + length(max(sq, vec2<f32>(0.0))) - r;
        let falloff = 1.0 - smoothstep(-blur * 0.35, blur, sd);
        rgb = vec3<f32>(0.0);
        alpha = v.color.a * falloff * falloff;
    } else if (kind == 8u) {
        let mid_y = v.size.y * 0.5;
        let amp = max(v.size.y * 0.26, 1.5);
        let wave_y = mid_y + sin(v.local.x * 0.16 + v.style.z) * amp;
        let dist = abs(v.local.y - wave_y);
        let thick = max(v.style.w, 2.0);
        let wave_cov = 1.0 - smoothstep(thick * 0.5 - 0.75, thick * 0.5 + 0.75, dist);
        let end_fade = smoothstep(0.0, 2.0, v.local.x) * (1.0 - smoothstep(v.size.x - 2.0, v.size.x, v.local.x));
        alpha = v.color.a * wave_cov * end_fade;
    } else if (kind == 9u) {
        let wall = textureSampleLevel(wallpaper, linear, v.uv, 0.0);
        let luma = dot(wall.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        let saturation = max(max(wall.r, wall.g), wall.b) - min(min(wall.r, wall.g), wall.b);
        let boosted = wall.rgb + (wall.rgb - vec3<f32>(luma)) * v.color.r * (1.0 - saturation);
        let pos = v.local / max(v.size, vec2<f32>(1.0)) * 2.0 - 1.0;
        let edge = smoothstep(0.15, 1.85, dot(pos, pos));
        rgb = saturate(boosted) * (1.0 - edge * v.color.g);
        alpha = wall.a * coverage * v.color.a;
    } else if (kind == 10u) {
        let icon = textureSampleLevel(logo, linear, v.uv, 0.0);
        rgb = icon.rgb;
        alpha = icon.a * coverage * v.color.a;
    } else if (kind == 11u) {
        let line = sd_segment(v.local, v.uv_clip.xy, v.uv_clip.zw) - v.style.x;
        alpha = v.color.a * (1.0 - smoothstep(-0.75, 0.75, line));
    }
    return vec4<f32>(rgb * alpha, alpha);
}

struct ScreenVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn fullscreen(@builtin(vertex_index) idx: u32) -> ScreenVertex {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    return ScreenVertex(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment
fn present_scene(v: ScreenVertex) -> @location(0) vec4<f32> {
    return textureSampleLevel(background, linear, v.uv, 0.0);
}
