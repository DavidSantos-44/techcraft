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
            0 => ([-20, -20, -8], [20, 20, 40]),
            1 => ([-20, -20, -4], [20, 20, 36]),
            6 => ([-28, -28, -4], [28, 28, 76]),
            _ => ([-8, -8, -16], [8, 8, 4]),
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
    fn fissure(&mut self, points: &[Vec3], far: bool) {
        for &(mat, width) in &[(5, 0.052), (6, 0.023)] {
            if far && mat == 5 {
                continue;
            }
            for pair in points.windows(2) {
                let normal = if pair[0].y > 0.2 {
                    V(0., 1., 0.)
                } else {
                    V(pair[0].x.signum(), 0., 0.)
                };
                let shift = if mat == 6 && !far {
                    normal * 0.036
                } else {
                    Vec3::ZERO
                };
                self.rod(pair[0] + shift, pair[1] + shift, width, width, mat);
            }
        }
    }
    fn vine(&mut self, p: Vec3, s: f32) {
        let q = p + V(s * 0.052, 0., -0.31);
        self.rod(p, q, 0.023, 0.015, 4);
        for i in 0..3 {
            let t = i as f32 / 3.;
            let a = q + (p - q) * t;
            self.rod(
                a,
                a + V(if i == 1 { -0.07 } else { 0.07 }, 0.02, -0.057),
                0.046,
                0.016,
                3,
            );
        }
    }
    fn part(&mut self, i: usize, l: usize) {
        match i {
            0 => {
                self.brick(V(0., 0., 0.43), V(0.308, 0.236, 0.51), 0.081, 1);
                for s in [-1., 1.] {
                    self.oval(V(0.23 * s, 0., 0.84), V(0.157, 0.25, 0.125), 2);
                    if l < 2 {
                        self.vine(V(s * 0.258, 0.23, 0.87), s);
                        self.vine(V(s * 0.163, -0.233, 0.77), -s);
                    }
                    self.fissure(
                        &[
                            V(0.3 * s, -0.09, 0.16),
                            V(0.3 * s, 0.04, 0.36),
                            V(0.3 * s, -0.055, 0.55),
                        ],
                        l == 2,
                    );
                }
                self.fissure(
                    &[
                        V(-0.11, 0.234, 0.05),
                        V(0.026, 0.234, 0.36),
                        V(-0.093, 0.234, 0.52),
                        V(0.09, 0.234, 0.78),
                    ],
                    l == 2,
                );
                if l < 2 {
                    self.fissure(
                        &[
                            V(0.026, 0.234, 0.36),
                            V(0.15, 0.234, 0.48),
                            V(0.188, 0.234, 0.64),
                        ],
                        false,
                    );
                }
                if l == 0 {
                    for k in 0..12 {
                        let a = k as f32 * 2.4;
                        self.oval(
                            V(
                                0.44 * a.cos(),
                                0.43 * a.sin(),
                                0.12 + (a * 0.148).fract() * 0.63,
                            ),
                            V(0.023, 0.023, 0.023),
                            10,
                        );
                    }
                }
            }
            1 => {
                self.brick(V(0., 0., 0.34), V(0.445, 0.365, 0.34), 0.087, 1);
                for s in [-1., 1.] {
                    self.oval(V(0.24 * s, -0.05, 0.638), V(0.241, 0.33, 0.064), 2);
                    if l < 2 {
                        self.vine(V(0.422 * s, 0.14, 0.615), s * 0.56);
                        let tip = V(0.205 * s, -0.05, 0.912);
                        self.rod(V(0.132 * s, -0.05, 0.66), tip, 0.031, 0.017, 4);
                        self.rod(
                            tip - V(0., 0., 0.07),
                            tip + V(0.158 * s, 0., 0.055),
                            0.065,
                            0.017,
                            3,
                        );
                        self.rod(
                            tip - V(0., 0., 0.12),
                            tip + V(-0.096 * s, 0.05, -0.023),
                            0.055,
                            0.015,
                            2,
                        );
                    }
                    let a = V(0.114 * s, 0.315, 0.452);
                    let b = V(0.262 * s, 0.315, 0.388);
                    self.rod(a, b, 0.075, 0.062, 7);
                    if l < 2 {
                        self.rod(a + V(0., 0.08, 0.), b + V(0., 0.08, 0.), 0.063, 0.061, 0);
                    }
                    if l == 1 {
                        self.oval(V(0.15625 * s, 0.34375, 0.40625), V(0.03, 0.03, 0.03), 8);
                    } else {
                        self.oval(V(0.169 * s, 0.315, 0.432), V(0.026, 0.029, 0.024), 8);
                    }
                    self.rod(
                        V(0., 0.316, 0.236),
                        V(0.15 * s, 0.316, 0.141),
                        0.037,
                        0.043,
                        7,
                    );
                    if l < 2 {
                        self.rod(
                            V(0., 0.376, 0.236),
                            V(0.15 * s, 0.376, 0.141),
                            0.037,
                            0.04,
                            0,
                        );
                    }
                }
                self.fissure(
                    &[
                        V(-0.44, -0.12, 0.54),
                        V(-0.44, -0.03, 0.31),
                        V(-0.44, -0.13, 0.18),
                    ],
                    l == 2,
                );
            }
            6 => {
                for s in [-1., 1.] {
                    let mut prev = V(s * 0.55, 0., 0.09);
                    for k in 1..=27 {
                        let n = k as f32;
                        let a = n * 0.323;
                        let r = 0.537 + 0.082 * (n * 2.36).sin();
                        let p = V(s * r * a.cos(), s * r * a.sin(), 0.09 + n * 0.074);
                        if l == 0 {
                            self.rod(prev, p, 0.023, 0.023, 9);
                        }
                        if k % 3 == 1 {
                            self.oval(
                                p + V(0.085 * s, 0., 0.),
                                V(0.035, 0.035, 0.035)
                                    * if l == 2 {
                                        2.65
                                    } else if l == 1 {
                                        1.6
                                    } else {
                                        1.
                                    },
                                11,
                            );
                        }
                        prev = p;
                    }
                }
            }
            _ => {
                self.brick(V(0., 0., -0.189), V(0.163, 0.177, 0.218), 0.043, 1);
                self.brick(V(0., 0.018, -0.31), V(0.188, 0.204, 0.095), 0.04, 2);
                if l < 2 {
                    for s in [-1., 1.] {
                        self.oval(V(0.116 * s, 0.17, -0.272), V(0.062, 0.05, 0.079), 3);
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
        let start_vertex = mesh.vertices.len();
        f.g.greedy(&mut mesh);
        // Keep soles at the same height across sampling grids.
        if (2..6).contains(&i) {
            let sole = mesh.vertices[start_vertex..]
                .iter()
                .map(|v| v.pos[2])
                .fold(0., f32::min);
            for v in &mut mesh.vertices[start_vertex..] {
                v.pos[2] *= -0.40625 / sole;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
