//! Independent local fields. Coordinates in blocks, grid in thirty-seconds.
use super::super::carving::{Grid, Mesh};
use super::{Vec3, N, V};
struct Field {
    g: Grid,
    step: f32,
}
impl Field {
    fn new(i: usize, l: usize) -> Self {
        let (lo, hi) = match i {
            0 => ([-48, -28, -12], [48, 28, 56]),
            1 => ([-16, -8, -16], [16, 8, 16]),
            2 => ([-52, -28, -56], [52, 28, 8]),
            3 => ([-48, -16, -12], [48, 20, 56]),
            _ => ([-24, -20, -44], [24, 28, 16]),
        };
        let step = 1 << l;
        let dim = std::array::from_fn(|k| ((hi[k] - lo[k]) / step) as usize);
        Self {
            g: Grid {
                lo,
                step,
                dim,
                vox: vec![0; dim.iter().product()],
            },
            step: step as f32 / 32.,
        }
    }
    // Only sample the bounding interval of each primitive.
    fn paint(&mut self, a: Vec3, b: Vec3, r: Vec3, id: u8, sd: impl Fn(Vec3) -> f32) {
        let g = &mut self.g;
        let origin =
            V(g.lo[0] as f32, g.lo[1] as f32, g.lo[2] as f32) * (self.step / g.step as f32);
        let span = |x: f32, y: f32, w: f32, k: usize| {
            let start = ((x.min(y) - w) / self.step).floor() as usize;
            let end = (((x.max(y) + w) / self.step).ceil() as usize).min(g.dim[k]);
            start..end
        };
        let x = a - origin;
        let y = b - origin;
        let xs = span(x.x, y.x, r.x, 0);
        let ys = span(x.y, y.y, r.y, 1);
        for k in span(x.z, y.z, r.z, 2) {
            for j in ys.clone() {
                for i in xs.clone() {
                    let p = origin + V(i as f32 + 0.5, j as f32 + 0.5, k as f32 + 0.5) * self.step;
                    let at = g.index([i, j, k]);
                    let hash = (at as u32).wrapping_mul(2654435761);
                    if sd(p) < ((hash >> 24) as f32 / 255. - 0.5) * 0.005 {
                        let patch = ((i / 3) * 1973 + (j / 3) * 9277 + (k / 3) * 26699) as u32;
                        let tone = (patch.wrapping_mul(2246822519) >> 16) % 6;
                        g.vox[at] = id | ((tone as u8) << 4);
                    }
                }
            }
        }
    }
    fn rod(&mut self, a: Vec3, b: Vec3, r: f32, end: f32, id: u8) {
        let d = b - a;
        let inv = 1. / d.dot(d).max(0.0001);
        let min = self.step * 0.72;
        let w = r.max(end).max(min) + 0.01;
        self.paint(a, b, V(w, w, w), id, |p| {
            let t = ((p - a).dot(d) * inv).clamp(0., 1.);
            (p - a - d * t).length() - (r + (end - r) * t).max(min)
        });
    }
    fn oval(&mut self, c: Vec3, r: Vec3, id: u8) {
        self.paint(c, c, r, id, |p| {
            let q = p - c;
            (V(q.x / r.x, q.y / r.y, q.z / r.z).length() - 1.) * r.x.min(r.y).min(r.z)
        });
    }
    fn brick(&mut self, c: Vec3, h: Vec3, r: f32, id: u8) {
        self.paint(c, c, h, id, |p| {
            let d = p - c;
            let q = V(d.x.abs(), d.y.abs(), d.z.abs()) - h + V(r, r, r);
            V(q.x.max(0.), q.y.max(0.), q.z.max(0.)).length() + q.x.max(q.y).max(q.z).min(0.) - r
        });
    }
    fn bloom(&mut self, c: Vec3) {
        for k in -2..=2 {
            let i = k as f32;
            let p = c + V(i * 0.09, (i * 3.).cos() * 0.09, 0.19 - i.abs() * 0.05);
            self.rod(c + V(i * 0.07, 0., -0.07), p, 0.12, 0.055, 9);
            self.oval(p, V(0.048, 0.045, 0.05), 10);
        }
    }
    fn part(&mut self, i: usize) {
        let s = if i % 2 == 0 { -1. } else { 1. };
        match i {
            0 => {
                self.brick(V(0., 0., 0.46), V(0.56, 0.36, 0.66), 0.23, 1);
                self.oval(V(0., -0.15, 0.91), V(0.99, 0.49, 0.62), 1);
                self.brick(V(0., 0.32, 0.81), V(0.63, 0.20, 0.57), 0.19, 11);
                for x in [-1., 1.] {
                    self.oval(V(x * 0.88, 0., 1.10), V(0.48, 0.45, 0.40), 1);
                    self.bloom(V(x * 0.90, 0., 1.47));
                    self.bloom(V(x * 0.49, -0.52, 1.16));
                    for k in 0..4 {
                        let z = 0.38 + k as f32 * 0.245;
                        let a = V(x * (0.59 + 0.055 * k as f32), 0.14, z + 0.07);
                        let b = V(x * 0.49, 0.56, z);
                        let c = V(
                            x * (if k == 1 || k == 2 { 0.24 } else { 0.16 }),
                            0.75,
                            z + 0.035,
                        );
                        self.rod(a, b, 0.102, 0.079, 2);
                        self.rod(b, c, 0.079, 0.051, 2);
                    }
                }
            }
            1 => {
                self.oval(V(0., 0., 0.), V(0.40, 0.2, 0.42), 7);
                self.oval(V(0., 0.133, 0.02), V(0.145, 0.09, 0.235), 8);
                for x in [-1., 1.] {
                    self.rod(
                        V(0.24 * x, 0.14, -0.06),
                        V(0.23 * x, 0.12, 0.16 * x),
                        0.058,
                        0.02,
                        8,
                    );
                }
            }
            2 => {
                for x in [-1., 1.] {
                    for j in 0..5 {
                        let y = j as f32;
                        let p = V(x * (0.72 + 0.12 * y), if j < 2 { -0.42 } else { 0.32 }, 0.1);
                        let q = p + V(0.10 * x, 0.06, -0.39 - y * 0.073);
                        let tip = q + V(-0.12 * x, 0.12, -0.26 - 0.19 * y.sin());
                        self.rod(p, q, 0.053, 0.032, 9);
                        self.rod(q, tip, 0.032, 0.015, 9);
                        self.oval(tip, V(0.04, 0.04, 0.06), 10);
                    }
                }
            }
            3 => {
                self.brick(V(0., 0.03, 0.07), V(0.38, 0.36, 0.32), 0.083, 3);
                self.brick(V(0., 0.394, -0.076), V(0.305, 0.026, 0.057), 0.019, 11);
                for x in [-1., 1.] {
                    let p = |a: f32, z: f32| V(x * a, -0.06, z);
                    let mut last = p(0.29, 0.16);
                    for (a, z, r, w) in [
                        (0.62, 0.46, 0.148, 0.122),
                        (0.84, 0.97, 0.122, 0.093),
                        (1.15, 1.24, 0.093, 0.06),
                        (1.24, 1.57, 0.06, 0.033),
                    ] {
                        let next = p(a, z);
                        self.rod(last, next, r, w, 4);
                        last = next;
                    }
                    for (a, z, b, t, c, h) in [
                        (0.61, 0.46, 1.16, 0.66, 1.31, 0.95),
                        (0.84, 0.94, 0.73, 1.23, 0.83, 1.58),
                        (1.1, 1.2, 1.31, 1.28, 1.38, 1.42),
                        (0.71, 0.72, 0.50, 0.94, 0.47, 1.18),
                    ] {
                        self.rod(p(a, z), p(b, t), 0.09, 0.062, 4);
                        self.rod(p(b, t), p(c, h), 0.062, 0.027, 4);
                        self.rod(p(c, h), p(c, h + 0.065), 0.045, 0.023, 10);
                    }
                    self.rod(last, p(1.25, 1.65), 0.046, 0.02, 10);
                }
            }
            4 | 5 => {
                self.rod(V(0., 0., 0.), V(s * 0.20, 0., -0.98), 0.361, 0.25, 1);
                self.bloom(V(0.27 * s, -0.10, -0.29));
            }
            6 | 7 => {
                self.brick(V(0.07 * s, 0.046, -0.44), V(0.363, 0.369, 0.55), 0.166, 1);
                self.bloom(V(0.36 * s, -0.09, -0.47));
                self.brick(V(0.072 * s, 0.132, -0.92), V(0.383, 0.355, 0.25), 0.12, 1);
                for k in 0..4 {
                    let x = s * (k as f32 * 0.174 - 0.19);
                    let tip = V(x, 0.388, -1.254);
                    self.rod(V(x, 0.42, -0.91), tip, 0.10, 0.08, 3);
                    self.rod(tip, V(x, 0.235, -1.27), 0.08, 0.059, 3);
                }
                self.rod(
                    V(-0.24 * s, 0.27, -0.81),
                    V(-0.327 * s, 0.34, -1.08),
                    0.133,
                    0.087,
                    3,
                );
            }
            _ => {
                self.rod(V(0., 0., -0.04), V(s * 0.076, 0., -0.97), 0.287, 0.236, 1);
                self.brick(
                    V(0.075 * s, 0.079, -1.082),
                    V(0.302, 0.374, 0.176),
                    0.075,
                    3,
                );
                for x in [-0.198, 0., 0.198] {
                    self.brick(
                        V(0.075 * s + x, 0.43, -1.15),
                        V(0.09, 0.155, 0.102),
                        0.051,
                        2,
                    );
                }
            }
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    for i in 0..N {
        let start = mesh.indices.len() as u32;
        if l == 2 && i == 1 {
            mesh.face([-13., 0., -14.], [26., 0., 28.], 1, 7);
        } else if l != 2 || i != 2 {
            let mut f = Field::new(i, l);
            f.part(i);
            f.g.greedy(&mut mesh);
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
