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
            0 => ([-32, -16, -12], [32, 20, 48]),
            1 => ([-12, -12, -8], [12, 20, 24]),
            8 => ([-8, -8, -8], [8, 8, 24]),
            _ => ([-16, -16, -44], [16, 20, 16]),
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
                        g.vox[at] = id + (tone as u8) * 10;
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
    fn vine(&mut self, c: Vec3, h: f32, s: f32) {
        let mid = c + V(s * 0.066, 0., -h * 0.53);
        self.rod(c, mid, 0.037, 0.031, 4);
        self.rod(mid, c + V(-0.02 * s, 0., -h), 0.031, 0.019, 4);
        for k in 0..3 {
            let side = if k == 1 { -1. } else { 1. };
            self.oval(
                mid + V(0.049 * side, 0.02, (k as f32 - 1.) * h * 0.21),
                V(0.068, 0.036, 0.052),
                5,
            );
        }
    }
    fn flower(&mut self, c: Vec3) {
        for x in [-1., 1.] {
            for z in [-1., 1.] {
                self.oval(c + V(x * 0.04, 0., z * 0.04), V(0.059, 0.038, 0.055), 6);
            }
        }
        self.oval(c + V(0., 0.03, 0.), V(0.033, 0.026, 0.034), 7);
    }
    fn part(&mut self, i: usize, l: usize) {
        let s = if i < 5 { -1. } else { 1. };
        match i {
            0 => {
                self.brick(V(0., 0.051, 0.65), V(0.55, 0.309, 0.522), 0.085, 1);
                self.brick(V(0., 0., 0.), V(0.46, 0.301, 0.154), 0.07, 2);
                for x in [-1., 1.] {
                    self.brick(V(x * 0.62, 0., 1.02), V(0.25, 0.34, 0.19), 0.069, 1);
                    for z in [0.23, 0.98] {
                        self.oval(V(x * 0.45, 0.36, z), V(0.048, 0.04, 0.048), 3);
                    }
                    if l < 2 {
                        self.oval(V(x * 0.65, 0., 1.19), V(0.236, 0.31, 0.06), 5);
                        self.vine(V(x * 0.47, 0.36, 1.16), if x < 0. { 0.72 } else { 0.36 }, x);
                        self.vine(V(x * 0.32, -0.26, 1.11), 0.6, x);
                        self.flower(V(x * 0.59, 0.30, 1.22));
                    }
                }
            }
            1 => {
                self.brick(V(0., 0., 0.292), V(0.26, 0.27, 0.293), 0.05, 1);
                self.brick(V(0., 0.271, 0.37), V(0.274, 0.061, 0.071), 0.024, 2);
                for x in [-1., 1.] {
                    self.brick(V(x * 0.139, 0.27, 0.257), V(0.084, 0.03, 0.06), 0.012, 3);
                    if l == 2 {
                        // Snap to the nearest cell so the eye survives coarse resampling.
                        self.brick(
                            V(x * 0.1875, 0.3125, 0.3125),
                            V(0.0625, 0.0625, 0.0625),
                            0.009,
                            9,
                        );
                    } else {
                        self.brick(V(x * 0.139, 0.296, 0.257), V(0.047, 0.032, 0.037), 0.009, 9);
                    }
                }
                self.brick(V(0., 0.335, 0.125), V(0.072, 0.081, 0.187), 0.022, 2);
            }
            2 | 5 => {
                self.brick(V(s * 0.03, 0., -0.35), V(0.289, 0.30, 0.58), 0.065, 1);
                self.brick(V(s * 0.03, 0., -0.03), V(0.311, 0.31, 0.07), 0.024, 2);
                self.oval(V(s * 0.33, 0., -0.03), V(0.046, 0.084, 0.084), 3);
                if l < 2 {
                    self.oval(V(s * 0.03, 0., 0.225), V(0.29, 0.27, 0.056), 5);
                    self.vine(V(s * 0.15, 0.29, 0.185), 0.81, s);
                    self.vine(V(s * 0.318, 0.1, 0.15), 0.45, s);
                    self.flower(V(s * 0.12, 0.236, 0.24));
                }
            }
            3 | 6 => {
                self.brick(V(0., 0., -0.545), V(0.278, 0.32, 0.616), 0.064, 1);
                self.brick(V(0., 0., -0.87), V(0.299, 0.333, 0.065), 0.027, 2);
                self.brick(
                    V(-s * 0.282, 0.163, -0.978),
                    V(0.067, 0.14, 0.156),
                    0.032,
                    2,
                );
                if l < 2 {
                    self.vine(V(s * 0.132, 0.316, -0.075), 0.53, s);
                }
            }
            4 | 7 => {
                self.brick(V(0., 0., -0.51), V(0.232, 0.30, 0.544), 0.051, 1);
                self.brick(V(0., 0.072, -1.044), V(0.26, 0.382, 0.117), 0.038, 2);
                self.oval(V(s * 0.23, 0., -0.385), V(0.043, 0.061, 0.061), 3);
            }
            _ => {
                self.rod(V(0., 0., 0.), V(0.036, 0., 0.427), 0.026, 0.023, 4);
                self.oval(V(0.077, 0., 0.25), V(0.074, 0.026, 0.044), 5);
                self.flower(V(0.036, 0., 0.435));
            }
        }
    }
    fn cracks(&mut self, i: usize) {
        for &(a, b, min) in LINES[i] {
            let v = |p: [f32; 3]| V(p[0], p[1], p[2]);
            let a = v(a);
            let b = v(b);
            let d = b - a;
            let g = &mut self.g;
            for k in 0..g.dim[2] {
                for j in 0..g.dim[1] {
                    for x in 0..g.dim[0] {
                        let at = g.index([x, j, k]);
                        let id = g.vox[at];
                        if !matches!((id & 63) % 10, 1 | 2) {
                            continue;
                        }
                        let [u, y, z] = g.point([x, j, k]);
                        let mut p = V(u, y, z) * (1. / 32.) + V(1., 1., 1.) * (self.step * 0.5) - a;
                        if d.x == 0. {
                            if p.x.abs() > 0.088 {
                                continue;
                            }
                            p.x = 0.;
                        } else {
                            if p.y.abs() > 0.114 {
                                continue;
                            }
                            p.y = 0.;
                        }
                        let dist = (p - d * (p.dot(d) / d.dot(d)).clamp(0., 1.)).length();
                        for stage in min..=3 {
                            if dist <= self.step * 0.50 + stage as f32 * 0.011 {
                                let old = id >> 6;
                                if old == 0 || stage < old {
                                    g.vox[at] = (id & 63) | (stage << 6);
                                }
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}
include!("fractures.rs");
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    for i in 0..N {
        let start = mesh.indices.len() as u32;
        if i != 8 || l < 2 {
            let mut f = Field::new(i, l);
            f.part(i, l);
            if l < 2 {
                f.cracks(i);
            }
            f.g.greedy(&mut mesh);
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
