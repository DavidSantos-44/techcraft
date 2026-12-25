//! Local coordinates in blocks. Y points forward and Z points up.
use super::super::carving::{Grid, Mesh};
use super::{Vec3, PARTS, V};

fn rounded(p: Vec3, h: Vec3, r: f32) -> f32 {
    let q = V(p.x.abs(), p.y.abs(), p.z.abs()) - h + V(r, r, r);
    V(q.x.max(0.), q.y.max(0.), q.z.max(0.)).length() + q.x.max(q.y).max(q.z).min(0.) - r
}
fn capsule(p: Vec3, a: Vec3, b: Vec3, r: f32, end: f32) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.dot(d)).clamp(0., 1.);
    let w = r + (end - r) * t;
    rounded(p - a - d * t, V(w, w, w), w * 0.26)
}
fn material(i: usize, p: Vec3, eps: f32) -> u8 {
    let (x, y, z) = (p.x, p.y, p.z);
    let a = x.abs();
    let box_at = |cx, cy, cz, w, h, d| rounded(p - V(cx, cy, cz), V(w, h, d), 0.009) < eps;
    let oval = |cx, cy, cz, w: f32, h: f32, d: f32| {
        let q = p - V(cx, cy, cz);
        (q.x / (w + eps)).powi(2) + (q.y / (h + eps)).powi(2) + (q.z / (d + eps)).powi(2) < 1.
    };
    let disk = |cz: f32, r: f32, h: f32| x.hypot(y) < r + eps && (z - cz).abs() < h + eps;
    let ring = |cz: f32, r: f32, w: f32| (x.hypot(y * 1.21) - r).hypot(z - cz) < w + eps;
    let tube = |a, b, w| capsule(p, a, b, w, w) < eps;
    let edge = |v: f32| v < eps;
    let mut mat = 0;
    match i {
        0 => {
            let skirt = 0.34 - 0.045 * ((z - 0.36) / 0.59).clamp(0., 1.);
            let chest = 0.30 + 0.025 * ((z - 0.92) / 0.42).clamp(0., 1.);
            if box_at(0., 0., 0.655, skirt, 0.215, 0.295)
                || box_at(0., 0., 1.13, chest, 0.214, 0.21)
                || oval(x.signum() * 0.28, 0., 1.29, 0.14, 0.196, 0.101)
            {
                mat = 1;
            }
            if box_at(0., 0., 1.312, 0.266, 0.232, 0.068) && z > 1.215 + a * 0.45 {
                mat = 8;
            }
        }
        1 => {
            if edge(rounded(p - V(0., 0., 1.63), V(0.285, 0.24, 0.32), 0.045))
                || oval(x.signum() * 0.292, 0., 1.52, 0.054, 0.072, 0.098)
            {
                mat = 2;
            }
        }
        2 => {
            if box_at(0., 0.26, 1.475, 0.068, 0.08, 0.158)
                || oval(0., 0.302, 1.36, 0.076, 0.078, 0.068)
            {
                mat = 3;
            }
        }
        3 | 4 => {
            let s = if i == 3 { -1. } else { 1. };
            if edge(capsule(
                p,
                V(s * 0.34, 0.02, 1.30),
                V(s * 0.44, 0.18, 1.005),
                0.152,
                0.135,
            )) {
                mat = 1;
            }
        }
        5 | 6 => {
            let (a, b) = if i == 5 {
                (V(-0.44, 0.18, 1.005), V(0.19, 0.27, 1.06))
            } else {
                (V(0.44, 0.18, 1.005), V(-0.19, 0.25, 0.995))
            };
            if edge(capsule(p, a, b, 0.132, 0.12)) {
                mat = if (p - b).x.abs() < 0.032 { 8 } else { 1 };
            }
        }
        7 => {
            if box_at(0., 0.222, 0.615, 0.238, 0.03, 0.248) {
                mat = 4;
            }
            if box_at(-0.125, 0.256, 0.635, 0.11, 0.02, 0.12) {
                mat = 5;
            }
            if box_at(-0.125, 0.282, 0.726, 0.115, 0.023, 0.036) {
                mat = 6;
            }
        }
        8 => {
            if box_at(0., 0., 0.916, 0.321 - (z - 0.91) * 0.06, 0.245, 0.044) {
                mat = 7;
            }
        }
        9 | 10 => {
            let c = if i == 9 { -0.135 } else { 0.135 };
            if box_at(c, 0., 0.321, 0.114, 0.128, 0.13) {
                mat = 9;
            }
            if box_at(c, 0., 0.174, 0.114, 0.14, 0.079)
                || box_at(c, 0.04, 0.069, 0.116, 0.195, 0.069)
            {
                mat = if z < 0.04 { 11 } else { 10 };
            }
        }
        11 => {
            if oval(0., 0.278, 0.899, 0.065, 0.05, 0.06)
                || tube(
                    V(0., 0.29, 0.89),
                    V(x.signum() * 0.067, 0.323, 0.714),
                    0.023,
                )
            {
                mat = 12;
            }
        }
        12 => {
            let shell = rounded(p - V(0., -0.012, 1.65), V(0.342, 0.295, 0.363), 0.07);
            let opening = rounded(p - V(0., 0.28, 1.57), V(0.256, 0.24, 0.25), 0.064);
            let inner = rounded(p - V(0., 0., 1.63), V(0.279, 0.235, 0.31), 0.04);
            if edge(shell.max(-opening).max(-inner)) {
                mat = if opening < 0.046 && y > 0.20 { 13 } else { 1 };
            }
        }
        13 => {
            if oval(0., -0.012, 1.935, 0.337, 0.291, 0.161)
                || box_at(0., -0.25, 1.62, 0.309, 0.065, 0.31)
                || box_at(x.signum() * 0.303, -0.04, 1.65, 0.045, 0.20, 0.26)
            {
                mat = 14;
            }
            if ring(1.852 + 0.11 * x, 0.295, 0.064) {
                mat = if z < 1.84 + 0.11 * x { 15 } else { 14 };
            }
        }
        14 => {
            if ring(1.352, 0.327, 0.081) {
                mat = 13;
            }
        }
        15 => {
            let d = (x + 0.235).hypot(z - 1.252);
            if y > 0.211
                && y < 0.283
                && d < 0.075 + 0.014 * ((z - 1.252).atan2(x + 0.235) * 5.).cos()
            {
                mat = if d < 0.026 { 15 } else { 16 };
            }
        }
        16 => {
            if disk(1.846, 0.449, 0.032) || oval(0., 0., 1.918, 0.329, 0.314, 0.159) {
                mat = 17;
            }
            if disk(1.917, 0.33, 0.035) {
                mat = 18;
            }
        }
        17 | 20 => {
            let r = (a - 0.129).hypot(z - 1.59);
            if (i == 17 || x > 0.) && (r - 0.096).hypot(y - 0.267) < 0.023 + eps {
                mat = if i == 17 { 11 } else { 15 };
            }
            if i == 17
                && (box_at(0., 0.272, 1.614, 0.056, 0.024, 0.02)
                    || box_at(x.signum() * 0.255, 0.153, 1.615, 0.022, 0.135, 0.019))
            {
                mat = 11;
            }
            if i == 20 && tube(V(0.207, 0.27, 1.54), V(0.261, 0.271, 1.29), 0.015) {
                mat = 15;
            }
        }
        18 => {
            if box_at(0., 0., 1.833, 0.303, 0.267, 0.062)
                || oval(0.286, -0.165, 1.825, 0.08, 0.09, 0.071)
                || tube(V(0.324, -0.16, 1.83), V(0.367, -0.17, 1.624), 0.036)
            {
                mat = 18;
            }
        }
        19 => {
            if oval(0., 0., 1.917, 0.333, 0.313, 0.12)
                || box_at(0., 0.269, 1.837, 0.269, 0.146, 0.025)
            {
                mat = 19;
            }
        }
        21 => {
            for k in -1..=1 {
                let dx = k as f32 * 0.049;
                if tube(V(0.231, 0.303, 0.55), V(0.244 + dx, 0.325, 0.856), 0.019) {
                    mat = 17;
                }
            }
            if box_at(0.243, 0.321, 0.705, 0.071, 0.031, 0.021) {
                mat = 7;
            }
        }
        22 => {
            if box_at(0., 0.252, 1.25, 0.15, 0.04, 0.096) {
                mat = 18;
            }
            if box_at(0., 0.273, 1.26, 0.135, 0.038, 0.066) {
                mat = 14;
            }
            if box_at(0., 0.31, 1.26, 0.017, 0.024, 0.09) {
                mat = 15;
            }
        }
        23 => {
            if tube(V(0.255, 0.294, 0.91), V(0.196, 0.303, 0.51), 0.031) {
                mat = 7;
            }
            if box_at(0.20, 0.306, 0.575, 0.117, 0.061, 0.066) {
                mat = 20;
            }
        }
        30 => {
            if box_at(-0.248, 0.278, 0.82, 0.093, 0.043, 0.046) {
                mat = 21;
            }
        }
        24 => {
            if oval(0.295, 0.202, 0.693, 0.142, 0.112, 0.154) {
                mat = 7;
            }
            if box_at(0.298, 0.215, 0.803, 0.123, 0.089, 0.043) {
                mat = 15;
            }
        }
        25 => {
            if box_at(0.231, 0.288, 0.826, 0.029, 0.038, 0.096) {
                mat = 7;
            }
            if box_at(0.181, 0.293, 0.641, 0.079, 0.034, 0.123) {
                mat = if x < 0.13 { 14 } else { 21 };
            }
        }
        26 => {
            if tube(V(-0.231, 0.281, 0.87), V(-0.216, 0.303, 0.615), 0.02) {
                mat = 12;
            }
            if oval(-0.216, 0.303, 0.603, 0.066, 0.063, 0.114) {
                mat = if z < 0.61 { 18 } else { 14 };
            }
        }
        27 => {
            for cx in [0.19, 0.279] {
                if (x - cx).hypot(y - 0.295) < 0.048 && (z - 0.725).abs() < 0.135 {
                    mat = if (z - 0.72).abs() < 0.022 { 7 } else { 14 };
                }
            }
            let r = (x + 0.205).hypot(z - 0.704);
            if r < 0.094 && y > 0.278 && y < 0.346 {
                mat = if r > 0.065 {
                    15
                } else if (x + 0.205).abs() < 0.019 {
                    18
                } else {
                    11
                };
            }
        }
        28 => {
            if box_at(-0.117, 0.226, 0.593, 0.105, 0.024, 0.092)
                || box_at(0.207, 0.221, 0.774, 0.064, 0.023, 0.055)
            {
                mat = 22;
            }
        }
        _ => {}
    }
    mat
}
// Bounds share an even origin so the coarse sampler uses the same model space.
fn bounds(i: usize) -> ([i32; 3], [i32; 3]) {
    match i {
        0 => ([-16, -8, 10], [16, 8, 46]),
        1 => ([-12, -10, 40], [12, 10, 64]),
        2 => ([-4, 4, 40], [4, 14, 54]),
        3..=6 => ([-20, -6, 26], [20, 14, 48]),
        7 | 11 | 21..=28 | 30 => ([-16, 0, 10], [16, 14, 46]),
        8 => ([-12, -10, 26], [12, 10, 32]),
        9 | 10 => ([-10, -6, 0], [10, 10, 16]),
        15 => ([-12, 6, 36], [0, 10, 44]),
        _ => ([-16, -16, 38], [16, 16, 68]),
    }
}
fn far(m: &mut Mesh, i: usize) {
    let s = if [3, 5, 9].contains(&i) { -1. } else { 1. };
    let (p, d, mat) = match i {
        0 => (V(0., 0., 27.), V(10., 7., 16.), 1),
        1 => (V(0., 0., 52.), V(9., 8., 10.), 2),
        2 => (V(0., 9., 47.), V(2., 3., 5.), 3),
        3 | 4 => (V(13. * s, 3., 37.), V(5., 6., 7.), 1),
        5 | 6 => (
            V(4. * s, 8., if i == 5 { 34. } else { 32. }),
            V(12., 4., 4.),
            1,
        ),
        7 => (V(0., 7.5, 20.), V(8., 1., 8.), 4),
        8 => (V(0., 0., 29.), V(10.5, 8., 1.5), 7),
        9 | 10 => (V(4.5 * s, 1., 7.), V(4., 5., 7.), 10),
        11 => (V(0., 9., 26.), V(1., 1., 3.), 12),
        12 | 13 | 16 | 18 | 19 => (
            V(0., 0., 60.),
            V(if i == 16 { 14. } else { 10. }, 10., 3.),
            if i == 16 {
                17
            } else if i == 18 {
                18
            } else {
                1
            },
        ),
        14 => (V(0., 0., 43.), V(13., 8., 2.), 13),
        15 => (V(-8., 8., 40.), V(2., 1., 2.), 16),
        30 => (V(-8., 9., 26.), V(3., 1., 1.), 21),
        17 | 20 => (V(5., 9., 51.), V(3., 0.5, 0.6), 15),
        _ => (V(7., 9., 22.), V(2., 1., 3.), if i == 23 { 20 } else { 15 }),
    };
    m.block(p, d, mat);
}
pub(super) fn build(l: usize) -> Mesh {
    let mut m = Mesh::default();
    for i in 0..PARTS {
        let first = m.indices.len() as u32;
        if i == 29 {
            m.block(Vec3::ZERO, V(16., 16., 16.), 15);
        } else if l == 2 {
            far(&mut m, i);
        } else {
            let (lo, hi) = bounds(i);
            let step = 1 << l;
            let dim = std::array::from_fn(|k| ((hi[k] - lo[k]) / step) as usize);
            let mut g = Grid {
                lo,
                step,
                dim,
                vox: vec![0; dim.iter().product()],
            };
            for k in 0..g.vox.len() {
                let xyz = [k % dim[0], k / dim[0] % dim[1], k / dim[0] / dim[1]];
                let q = g.point(xyz).map(|c| c + step as f32 * 0.5);
                let p = V(q[0], q[1], q[2]) * (1. / 32.);
                let h = (k as u32).wrapping_mul(2654435761);
                let eps = ((h >> 24) as f32 / 255. - 0.5) * 0.004;
                let mat = material(i, p, eps);
                g.vox[k] = mat;
            }
            g.greedy(&mut m);
        }
        m.spans.push(first..m.indices.len() as u32);
    }
    m.compact_vertices();
    m
}
