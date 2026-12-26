//! Independent local fields. Coordinates in blocks, grid in thirty-seconds.
use super::super::carving::{Grid, Mesh};
use super::{Vec3, N, V};
const BONE: u8 = 1;
const RIB: u8 = 2;
const EDGE: u8 = 3;
const WORN: u8 = 4;
const TOOTH: u8 = 5;
const EYE: u8 = 6;
const SOUL: u8 = 7;
const LIGHT: u8 = 8;
const SHADE: u8 = 9;
const SHARD: u8 = 10;
const VOID: u8 = 11;
struct Field {
    g: Grid,
    step: f32,
}
impl Field {
    fn new(i: usize, l: usize) -> Self {
        let (lo, hi) = match i {
            0 => ([-40, -20, -28], [40, 20, 44]),
            1 => ([-12, -12, -16], [12, 12, 16]),
            2 | 3 => ([-16, -8, -32], [16, 8, 8]),
            4 => ([-48, -48, -52], [48, 48, 48]),
            5 | 7 | 9 => ([-16, -16, -16], [16, 20, 16]),
            _ => ([-16, -4, -8], [16, 24, 12]),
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
            step: step as f32 / 32. * if i >= 7 { 1.25 } else { 1. },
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
                        g.vox[at] = id;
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
    fn trunk(&mut self) {
        self.rod(V(-1.04, 0., 0.66), V(1.04, 0., 0.66), 0.143, 0.143, BONE);
        self.rod(V(0., -0.28, -0.66), V(0., -0.10, 0.79), 0.136, 0.183, BONE);
        for k in 0..4 {
            self.brick(
                V(0., -0.07, 0.72 + k as f32 * 0.128),
                V(0.187, 0.159, 0.057),
                0.042,
                EDGE,
            );
        }
        for side in [-1.0f32, 1.] {
            self.rod(
                V(side * 0.3, -0.24, 0.33),
                V(side * 0.91, -0.05, 0.66),
                0.192,
                0.102,
                RIB,
            );
            self.oval(V(side * 1.04, 0., 0.74), V(0.195, 0.195, 0.225), BONE);
            for k in 0..5 {
                let h = 0.47 - k as f32 * 0.218;
                let w = 0.81 - k as f32 * 0.084;
                let mut last = V(0., -0.27, h);
                for j in 1..=11 {
                    let u = j as f32 * 0.235;
                    let p = V(
                        side * (w * u.sin()),
                        0.07 - 0.37 * u.cos(),
                        h - 0.068 * u.sin() - 0.056 * u,
                    );
                    let r = 0.077 - j as f32 * 0.0023;
                    self.rod(
                        last,
                        p,
                        r,
                        r - 0.003,
                        if j >= 10 {
                            WORN
                        } else if j >= 7 {
                            EDGE
                        } else {
                            RIB
                        },
                    );
                    last = p;
                }
            }
        }
    }
    fn core(&mut self) {
        self.oval(Vec3::ZERO, V(0.218, 0.155, 0.327), SOUL);
        self.oval(V(0., 0.113, 0.), V(0.115, 0.077, 0.197), LIGHT);
        for i in 0..9 {
            let a = i as f32 * 2.4;
            let p = V(a.sin() * 0.26, a.cos() * 0.11, (a * 1.62).cos() * 0.32);
            self.rod(p, p + V(0.013, 0., 0.084), 0.041, 0.012, SOUL);
        }
    }
    fn spine(&mut self, tip: bool) {
        let n = if tip { 7 } else { 6 };
        self.rod(
            Vec3::ZERO,
            V(0., -0.02, -0.8),
            if tip { 0.078 } else { 0.111 },
            if tip { 0.025 } else { 0.082 },
            BONE,
        );
        for j in 0..n {
            let u = (j as f32 + 0.5) / n as f32;
            let z = -0.8 * u;
            let r = if tip {
                0.12 - 0.081 * u
            } else {
                0.18 - 0.06 * u
            };
            self.brick(V(0., -0.02 * u, z), V(r, r * 0.8, 0.053), 0.035, EDGE);
            for s in [-1., 1.] {
                self.rod(
                    V(0., 0., z),
                    V(s * r * 1.97, -0.075, z + 0.072),
                    r * 0.36,
                    0.018,
                    RIB,
                );
            }
        }
    }
    fn aura(&mut self) {
        for k in 0..3 {
            let point = |j: usize| {
                let u = j as f32 / 52.;
                let a = u * 4.86 + k as f32 * 2.094;
                let r = 0.44 + u * 0.79;
                V(r * a.cos(), r * a.sin(), -1.36 + u * 1.93)
            };
            for j in 0..52 {
                if j % 17 < 14 {
                    self.rod(point(j), point(j + 1), 0.023, 0.016, SHADE);
                }
                if j % 9 == 3 {
                    let p = point(j) * 1.12;
                    self.rod(
                        p,
                        p + V(0.037, 0., 0.107),
                        0.046,
                        0.014,
                        if j % 2 == 0 { SHARD } else { SHADE },
                    );
                }
            }
        }
    }
    fn skull(&mut self, jaw: bool) {
        if jaw {
            self.brick(V(0., 0.32, -0.051), V(0.348, 0.318, 0.086), 0.071, BONE);
            self.brick(V(0., 0.36, 0.027), V(0.298, 0.202, 0.047), 0.03, VOID);
        } else {
            self.brick(V(0., -0.042, 0.091), V(0.46, 0.411, 0.372), 0.147, BONE);
            self.brick(V(0., 0.207, -0.163), V(0.374, 0.215, 0.123), 0.06, RIB);
            self.brick(V(0., 0.27, -0.295), V(0.318, 0.104, 0.104), 0.035, VOID);
            for s in [-1., 1.] {
                let x = s * 0.218;
                self.brick(V(x, 0.357, 0.045), V(0.172, 0.056, 0.12), 0.043, VOID);
                self.rod(
                    V(s * 0.071, 0.397, 0.135),
                    V(s * 0.385, 0.38, 0.226),
                    0.08,
                    0.071,
                    EDGE,
                );
                self.oval(V(s * 0.337, 0.285, -0.104), V(0.102, 0.119, 0.109), RIB);
                self.rod(
                    V(s * 0.023, 0.421, -0.053),
                    V(s * 0.068, 0.424, -0.142),
                    0.029,
                    0.043,
                    VOID,
                );
                // Keep emissive cells visible even when the brow shares a coarse voxel.
                self.brick(
                    V(x, 0.407, 0.038),
                    V(
                        0.116,
                        0.036f32.max(self.step * 0.54),
                        0.055f32.max(self.step * 0.56),
                    ),
                    0.017,
                    EYE,
                );
            }
        }
        for k in -3i32..=3 {
            let x = k as f32 * 0.091;
            let fang = k.abs() == 3;
            let z = if jaw { 0.071 } else { -0.29 };
            self.brick(
                V(x, if jaw { 0.51 } else { 0.409 }, z),
                V(0.034, 0.056, if fang { 0.107 } else { 0.074 }),
                0.016,
                TOOTH,
            );
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    for i in 0..N {
        let start = mesh.indices.len() as u32;
        if l == 2 && i == 1 {
            mesh.face([-8., 0., -12.], [16., 0., 24.], 1, SOUL as i16);
        } else if l != 2 || i != 4 {
            let mut f = Field::new(i, l);
            match i {
                0 => f.trunk(),
                1 => f.core(),
                2 | 3 => f.spine(i == 3),
                4 => f.aura(),
                _ => f.skull(i % 2 == 0),
            }
            let start_vertex = mesh.vertices.len();
            f.g.greedy(&mut mesh);
            // Resample smaller heads at world grid resolution, preserving local jaw axes.
            if i >= 7 {
                for vertex in &mut mesh.vertices[start_vertex..] {
                    for c in &mut vertex.pos {
                        *c *= 1.25;
                    }
                }
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
