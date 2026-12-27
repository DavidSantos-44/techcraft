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
            0 => ([-24, -24, -16], [24, 24, 16]),
            1 | 2 | 21 => ([-16, -16, -20], [16, 16, 16]),
            3 | 4 => ([-8, -8, -12], [8, 8, 8]),
            _ => ([-8, -8, -8], [8, 36, 8]),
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
                        let patch = ((i / 2) * 1973 + (j / 2) * 9277 + (k / 2) * 26699) as u32;
                        let tone = (patch.wrapping_mul(2246822519) >> 16) % 6;
                        g.vox[at] = if id == 0 { 0 } else { id + (tone as u8) * 16 };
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
    fn part(&mut self, i: usize, l: usize) {
        let o = Vec3::ZERO;
        match i {
            0 => {
                self.oval(o, V(0.51, 0.6, 0.415), 1);
                for s in [-1., 1.] {
                    if l < 2 {
                        for j in 0..4 {
                            let y = -0.31 + j as f32 * 0.18;
                            let z = |x: f32, y: f32| {
                                0.408 * (1. - (x / 0.51).powi(2) - (y / 0.6).powi(2)).sqrt()
                            };
                            let x = 0.32 - j as f32 * 0.024;
                            self.rod(
                                V(0.035 * s, y, z(0.035, y)),
                                V(x * s, y + 0.123, z(x, y + 0.123)),
                                0.038,
                                0.058,
                                3,
                            );
                        }
                    }
                    if l == 0 {
                        for j in 0..21 {
                            let a = j as f32 * 0.29;
                            let p = V(0.48 * s * a.cos(), 0.56 * a.sin(), 0.1);
                            self.rod(p, p * 1.125 + V(0., -0.065, 0.067), 0.031, 0.009, 4);
                        }
                    }
                }
            }
            1 => self.brick(o, V(0.314, 0.344, 0.26), 0.165, 2),
            2 => {
                self.brick(o, V(0.39, 0.244, 0.266), 0.115, 1);
                for s in [-1., 1.] {
                    for (x, y, z, r) in [
                        (0.101, 0.246, -0.018, 0.072),
                        (0.277, 0.234, 0.014, 0.056),
                        (0.127, 0.235, 0.166, 0.048),
                        (0.316, 0.221, 0.174, 0.038),
                    ] {
                        let p = V(s * x, y, z);
                        if l < 2 {
                            self.oval(p, V(r + 0.029, r + 0.01, r + 0.027), 5);
                        }
                        let r = if l == 2 { 0.082 } else { r };
                        self.oval(p + V(0., 0.035, 0.), V(r, r * 0.89, r), 6);
                    }
                    self.rod(
                        V(s * 0.29, 0.123, -0.109),
                        V(s * 0.346, 0.29, -0.219),
                        0.069,
                        0.05,
                        8,
                    );
                    if l == 0 {
                        for j in 0..10 {
                            let p = V(s * 0.35, j as f32 * 0.032 - 0.14, 0.133);
                            self.rod(p, p + V(s * 0.078, -0.07, 0.08), 0.034, 0.015, 4);
                        }
                    }
                }
            }
            3 | 4 => {
                self.oval(o, V(0.085, 0.09, 0.089), 5);
                self.rod(o, V(0., 0.124, -0.127), 0.065, 0.052, 7);
                self.rod(V(0., 0.124, -0.127), V(0., 0.063, -0.25), 0.052, 0.01, 7);
            }
            21 => {
                for s in [-1., 1.] {
                    let p = V(s * 0.134, 0.264, -0.363);
                    if l < 2 {
                        self.rod(p, p + V(0., 0., -0.077), 0.018, 0.014, 9);
                    }
                    self.oval(
                        p + V(0., 0., -0.09),
                        V(0.034, 0.034, 0.045) * if l == 2 { 3. } else { 1. },
                        10,
                    );
                }
            }
            _ => {
                let upper = i % 2 == 1;
                let end = if upper { 0.74 } else { 0.95 };
                self.rod(
                    o,
                    V(0., end * 0.82, 0.),
                    0.095,
                    if upper { 0.088 } else { 0.064 },
                    2,
                );
                self.rod(
                    V(0., end * 0.77, 0.),
                    V(0., end, 0.),
                    0.079,
                    if upper { 0.098 } else { 0.012 },
                    if upper { 1 } else { 5 },
                );
                if upper {
                    self.oval(V(0., end, 0.), V(0.115, 0.115, 0.115), 4);
                }
                if l == 0 {
                    for j in 1..6 {
                        let p = V(0.068, j as f32 * 0.107, 0.);
                        self.rod(p, p + V(0.084, -0.059, 0.026), 0.028, 0.009, 4);
                    }
                }
            }
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    for i in 0..N {
        let start = mesh.indices.len() as u32;
        let mut f = Field::new(i, l);
        f.part(i, l);
        f.g.greedy(&mut mesh);
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
