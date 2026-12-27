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
            0 | 12 | 14 => ([-16, -32, -16], [16, 28, 20]),
            1 => ([-12, -12, -12], [12, 20, 28]),
            2 | 13 | 15 => ([-12, -8, -12], [12, 24, 20]),
            3 => ([-8, -20, -40], [8, 8, 8]),
            _ => ([-8, -12, -20], [8, 12, 12]),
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
                    if sd(p) < ((hash >> 24) as f32 / 255. - 0.5) * if id >= 8 { 0. } else { 0.003 }
                    {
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
    fn part(&mut self, i: usize, l: usize) {
        let o = Vec3::ZERO;
        match i {
            0 => {
                self.brick(V(0., -0.055, 0.052), V(0.295, 0.756, 0.286), 0.153, 1);
                self.oval(V(0., -0.55, 0.105), V(0.307, 0.33, 0.332), 1);
                self.oval(V(0., 0.475, 0.087), V(0.282, 0.293, 0.34), 1);
                self.rod(V(0., -0.65, 0.318), V(0., -0.801, 0.412), 0.091, 0.081, 2);
            }
            1 => {
                self.rod(V(0., -0.06, -0.065), V(0., 0.25, 0.49), 0.224, 0.153, 1);
                self.rod(V(0., -0.067, 0.063), V(0., 0.213, 0.558), 0.174, 0.131, 1);
                self.rod(V(0., -0.21, 0.09), V(0., 0.133, 0.638), 0.067, 0.045, 2);
                if l < 2 {
                    for j in 0..6 {
                        let a = j as f32;
                        self.brick(
                            V(0., -0.215 + a * 0.061, 0.142 + a * 0.092),
                            V(0.049, 0.061, 0.062),
                            0.013,
                            2,
                        );
                    }
                }
            }
            2 => {
                self.brick(V(0., 0.107, 0.069), V(0.146, 0.206, 0.159), 0.09, 1);
                self.rod(V(0., 0.19, 0.081), V(0., 0.505, -0.105), 0.128, 0.093, 1);
                self.brick(V(0., 0.512, -0.12), V(0.117, 0.122, 0.103), 0.063, 3);
                for s in [-1., 1.] {
                    self.rod(
                        V(0.081 * s, 0.001, 0.18),
                        V(0.109 * s, -0.038, 0.397),
                        0.051,
                        0.033,
                        6,
                    );
                    self.brick(V(0.145 * s, 0.204, 0.115), V(0.019, 0.046, 0.039), 0.008, 5);
                    if l < 2 {
                        self.brick(V(0.169 * s, 0.232, 0.139), V(0.017, 0.015, 0.015), 0.003, 7);
                        self.oval(V(0.093 * s, 0.58, -0.11), V(0.027, 0.033, 0.027), 5);
                    }
                }
            }
            3 => {
                self.rod(o, V(0., -0.213, -0.413), 0.075, 0.089, 2);
                self.rod(V(0., -0.213, -0.41), V(0., -0.27, -1.055), 0.086, 0.046, 2);
                if l < 2 {
                    self.rod(
                        V(0.035, -0.18, -0.33),
                        V(0.047, -0.19, -0.91),
                        0.05,
                        0.037,
                        2,
                    );
                }
            }
            4 | 6 | 8 | 10 => {
                let rear = i >= 8;
                let y = if rear { 0.03 } else { 0. };
                self.rod(
                    V(0., 0., 0.105),
                    V(0., y, -0.508),
                    if rear { 0.123 } else { 0.096 },
                    0.06,
                    1,
                );
                if rear {
                    self.oval(V(0., -0.06, -0.066), V(0.121, 0.15, 0.24), 1);
                }
            }
            5 | 7 | 9 | 11 => {
                self.rod(o, V(0., 0., -0.409), 0.066, 0.057, 1);
                self.brick(V(0., 0.016, -0.468), V(0.086, 0.108, 0.063), 0.021, 4);
            }
            12 => {
                self.brick(V(0., -0.026, 0.337), V(0.316, 0.344, 0.042), 0.027, 8);
                self.brick(V(0., -0.027, 0.405), V(0.221, 0.256, 0.051), 0.018, 9);
                self.brick(V(0., -0.257, 0.453), V(0.231, 0.049, 0.06), 0.036, 9);
                for s in [-1., 1.] {
                    self.brick(
                        V(0.301 * s, -0.019, 0.208),
                        V(0.035, 0.326, 0.146),
                        0.024,
                        8,
                    );
                    self.brick(V(0.32 * s, 0.063, 0.023), V(0.022, 0.05, 0.263), 0.009, 9);
                    self.brick(
                        V(0.352 * s, -0.112, 0.105),
                        V(0.021, 0.023, 0.225),
                        0.008,
                        9,
                    );
                    self.brick(
                        V(0.352 * s, -0.112, -0.115),
                        V(0.032, 0.085, 0.026),
                        0.008,
                        10,
                    );
                }
                self.brick(V(0., 0.063, -0.237), V(0.325, 0.05, 0.024), 0.01, 9);
            }
            13 => {
                for s in [-1., 1.] {
                    self.rod(
                        V(s * 0.163, 0.035, 0.213),
                        V(s * 0.161, 0.076, -0.06),
                        0.022,
                        0.023,
                        9,
                    );
                    self.rod(
                        V(s * 0.161, 0.076, -0.06),
                        V(s * 0.131, 0.462, -0.166),
                        0.024,
                        0.021,
                        9,
                    );
                    self.oval(V(s * 0.142, 0.459, -0.155), V(0.031, 0.054, 0.05), 10);
                    self.rod(
                        V(s * 0.13, 0.463, -0.155),
                        V(s * 0.121, 0.527, 0.005),
                        0.026,
                        0.023,
                        9,
                    );
                }
                self.brick(V(0., 0.525, 0.006), V(0.138, 0.033, 0.018), 0.009, 9);
                self.brick(V(0., 0.06, 0.237), V(0.17, 0.038, 0.021), 0.009, 9);
            }
            14 => {
                for s in [-1., 1.] {
                    for y in [-0.53, 0.51] {
                        self.brick(V(0.297 * s, y, 0.087), V(0.039, 0.195, 0.257), 0.034, 11);
                        self.brick(V(0.325 * s, y, -0.14), V(0.025, 0.187, 0.023), 0.011, 10);
                    }
                }
                self.brick(V(0., 0.736, 0.086), V(0.259, 0.042, 0.222), 0.041, 11);
                self.brick(V(0., -0.546, 0.376), V(0.29, 0.195, 0.043), 0.033, 11);
            }
            15 => {
                self.brick(V(0., 0.159, 0.211), V(0.158, 0.146, 0.041), 0.039, 11);
                self.rod(V(0., 0.268, 0.179), V(0., 0.45, 0.05), 0.064, 0.052, 11);
                for s in [-1., 1.] {
                    self.brick(
                        V(0.145 * s, 0.001, 0.061),
                        V(0.027, 0.081, 0.139),
                        0.021,
                        11,
                    );
                }
            }
            _ => unreachable!(),
        }
        // Keep marking boundaries in the greedy merge key even with plain coats.
        let g = &mut self.g;
        for k in 0..g.dim[2] {
            for j in 0..g.dim[1] {
                for x in 0..g.dim[0] {
                    let idx = g.index([x, j, k]);
                    let mat = g.vox[idx];
                    if mat != 1 && mat != 3 {
                        continue;
                    }
                    let [a, b, c] = g.point([x, j, k]).map(|v| v / 32. + self.step * 0.5);
                    let mut zone = 0;
                    if i == 2 && b > 0.12 {
                        if a.abs() < 0.055f32.max(self.step * 0.51) {
                            zone |= 16;
                        }
                        if a.abs() < 0.075 && c > 0.16 {
                            zone |= 32;
                        }
                    }
                    if matches!(i, 5 | 7 | 9 | 11) && c < -0.30 {
                        zone |= 64;
                    }
                    g.vox[idx] = mat | zone;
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
        let old = mesh.vertices.len();
        f.g.greedy(&mut mesh);
        if matches!(i, 5 | 7 | 9 | 11) {
            let sole = mesh.vertices[old..]
                .iter()
                .map(|v| v.pos[2])
                .fold(0., f32::min);
            for v in &mut mesh.vertices[old..] {
                if v.pos[1] < 0. {
                    v.pos[1] *= [1., 1.5, 0.75][l];
                }
                v.pos[2] *= -0.53 / sole;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
