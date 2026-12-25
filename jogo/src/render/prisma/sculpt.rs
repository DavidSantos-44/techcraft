//! Independent local fields. Coordinates in blocks, grid in twentieths.
use super::super::carving::{Grid, Mesh};
use super::{Vec3, N, V};
const SCALE: u8 = 1;
const PLATE: u8 = 2;
const BONE: u8 = 4;
const EYE: u8 = 5;
const GEM: u8 = 6;
const WEB: u8 = 7;
const VEIN: u8 = 8;
const TOOTH: u8 = 9;
struct Field {
    g: Grid,
    step: f32,
}
impl Field {
    fn new(i: usize, l: usize) -> Self {
        let (lo, hi) = match i {
            0 => ([-24, -40, -20], [24, 40, 44]),
            1 | 2 => ([-16, -12, -16], [16, 40, 36]),
            3 | 4 => ([-24, -28, -20], [24, 52, 36]),
            5..=8 => ([-16, -40, -24], [16, 12, 32]),
            9 | 11 => ([-68, -60, -12], [68, 32, 16]),
            10 | 12 => ([-88, -96, -12], [88, 12, 16]),
            _ => ([-16, -24, -44], [16, 28, 12]),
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
            step: step as f32 / 20.,
        }
    }
    // Only sample the bounding interval of each primitive.
    fn paint(&mut self, a: Vec3, b: Vec3, r: Vec3, id: u8, sd: impl Fn(Vec3) -> f32) {
        let g = &mut self.g;
        let origin = V(g.lo[0] as f32, g.lo[1] as f32, g.lo[2] as f32) * (1. / 20.);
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
                    if sd(p) < ((hash >> 24) as f32 / 255. - 0.5) * 0.007 {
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
    fn spike(&mut self, y: f32, z: f32, h: f32) {
        self.rod(
            V(0., y, z),
            V(0., y - h * 0.45, z + h),
            h * 0.245,
            0.022,
            GEM,
        );
    }
    fn wing(&mut self, s: f32, outer: bool) {
        let len = if outer { 4.2 } else { 3. };
        let lead = if outer { -1.72 } else { 0.85 };
        let thick = (self.step * 0.56).max(0.055);
        let depth = |u: f32| {
            if outer {
                (3.45 * (1. - u) + 1.48 * (u * std::f32::consts::PI).sin()).max(0.)
            } else {
                2.24 + 1.21 * u
            }
        };
        self.paint(Vec3::ZERO, V(s * len, 0., 0.), V(0., 4.7, 0.45), WEB, |p| {
            let u = p.x * s / len;
            let d = lead * u - p.y;
            let scallop = (u * 3.).fract();
            let edge = depth(u) - 0.34 * 4. * scallop * (1. - scallop);
            (p.z + 0.045 * d).abs().max(thick + (d - edge).max(-d)) - thick
        });
        self.rod(
            Vec3::ZERO,
            V(s * len, lead, 0.),
            if outer { 0.18 } else { 0.24 },
            if outer { 0.045 } else { 0.18 },
            SCALE,
        );
        if !outer {
            self.rod(
                V(s * len, lead, 0.),
                V(s * (len + 0.15), lead + 0.55, 0.35),
                0.14,
                0.02,
                BONE,
            );
        }
        for k in 0..3 {
            let u = k as f32 / 3.;
            let d = depth(u);
            let start = if outer {
                Vec3::ZERO
            } else {
                V(s * len, lead, 0.)
            };
            let end = V(s * len * u, lead * u - d, -0.045 * d);
            self.rod(start, end, 0.107, 0.043, BONE);
            let a = start + (end - start) * 0.24;
            self.rod(
                a + V(0., 0., 0.075),
                end + V(s * 0.24, 0.28, 0.055),
                0.04,
                0.021,
                VEIN,
            );
        }
    }
    fn carve(&mut self, i: usize) {
        let s = if matches!(i, 9 | 10 | 13 | 14 | 17 | 18) {
            -1.
        } else {
            1.
        };
        match i {
            0 => {
                self.oval(Vec3::ZERO, V(0.91, 1.95, 0.88), SCALE);
                self.oval(V(0., 0.83, 0.08), V(1.02, 1.03, 0.88), SCALE);
                for k in 0..8 {
                    let y = k as f32 * 0.39 - 1.38;
                    let r = (1. - (y * 0.5).powi(2)).sqrt();
                    self.brick(
                        V(0., y, -0.78 * r),
                        V(0.61 * r, 0.18, 0.17),
                        0.11,
                        PLATE + k % 2,
                    );
                    self.spike(y, 0.71 * r, 0.67 + 0.39 * r);
                }
            }
            1 | 2 => {
                let r = if i == 1 { 0.575 } else { 0.475 };
                self.rod(Vec3::ZERO, V(0., 1.48, 0.), r, r - 0.10, SCALE);
                for k in 0..4 {
                    let y = 0.19 + k as f32 * 0.37;
                    self.brick(
                        V(0., y, -r + 0.1 + y * 0.06),
                        V(r * 0.63, 0.16, 0.14),
                        0.095,
                        PLATE + k % 2,
                    );
                }
                for y in [0.32, 1.03] {
                    self.spike(y, r - 0.1, r * 1.35);
                }
            }
            3 => {
                self.brick(V(0., 0.43, 0.13), V(0.67, 0.75, 0.52), 0.28, SCALE);
                self.brick(V(0., 1.47, 0.018), V(0.52, 0.78, 0.31), 0.15, SCALE);
                for side in [-1.0f32, 1.] {
                    let pt = |x: f32, y, z| V(side * x, y, z);
                    self.rod(
                        pt(0.39, 0.32, 0.47),
                        pt(0.72, -1.13, 1.21),
                        0.22,
                        0.035,
                        BONE,
                    );
                    self.rod(
                        pt(0.53, 0.45, -0.04),
                        pt(1., -0.44, 0.02),
                        0.178,
                        0.028,
                        BONE,
                    );
                    self.rod(
                        pt(0.62, 0.68, 0.36),
                        pt(0.46, 1.23, 0.32),
                        0.154,
                        0.126,
                        EYE,
                    );
                    self.rod(
                        pt(0.62, 0.54, 0.54),
                        pt(0.47, 1.24, 0.47),
                        0.14,
                        0.08,
                        SCALE,
                    );
                    self.oval(pt(0.29, 2.08, 0.288), V(0.10, 0.16, 0.068), 10);
                    for k in 0..5 {
                        let y = 0.98 + k as f32 * 0.27;
                        self.rod(
                            pt(0.41, y, -0.24),
                            pt(0.43, y, -0.45 - if k == 3 { 0.16 } else { 0. }),
                            0.101,
                            0.018,
                            TOOTH,
                        );
                    }
                }
                self.spike(0.35, 0.61, 0.52);
            }
            4 => {
                self.brick(V(0., 0.81, -0.12), V(0.465, 0.94, 0.145), 0.105, SCALE);
                self.brick(V(0., 0.93, 0.014), V(0.34, 0.76, 0.042), 0.035, 11);
                for side in [-1.0f32, 1.] {
                    for k in 0..5 {
                        let y = 0.42 + 0.27 * k as f32;
                        self.rod(
                            V(side * 0.33, y, 0.),
                            V(side * 0.35, y, 0.19),
                            0.076,
                            0.02,
                            TOOTH,
                        );
                    }
                }
            }
            5..=8 => {
                let r = 0.586 - (i - 5) as f32 * 0.124;
                self.rod(Vec3::ZERO, V(0., -1.57, 0.), r, r - 0.124, SCALE);
                for y in [-0.33, -1.12] {
                    self.spike(y, r - 0.12, r + 0.19);
                }
                if i == 8 {
                    for side in [-1.0f32, 1.] {
                        let w = self.step.max(0.09);
                        self.paint(Vec3::ZERO, V(0., -1.7, 0.), V(w, 0., 0.75), WEB, |p| {
                            (p.x.abs() - w * 0.55)
                                .max(side * p.z - 0.47 * (-p.y))
                                .max(-p.z * side)
                        });
                        self.rod(
                            V(0., -0.1, 0.),
                            V(0., -1.66, 0.72 * side),
                            0.073,
                            0.034,
                            VEIN,
                        );
                    }
                }
            }
            9..=12 => self.wing(s, i % 2 == 0),
            13 | 15 | 17 | 19 => {
                self.rod(
                    Vec3::ZERO,
                    V(s * 0.37, -0.38, -1.55),
                    if i >= 17 { 0.49 } else { 0.41 },
                    0.28,
                    SCALE,
                );
                self.rod(
                    V(s * 0.31, -0.31, -1.22),
                    V(s * 0.5, -0.92, -1.14),
                    0.13,
                    0.021,
                    BONE,
                );
            }
            _ => {
                self.rod(Vec3::ZERO, V(0., 0.32, -1.62), 0.283, 0.18, SCALE);
                self.brick(V(0., 0.48, -1.66), V(0.36, 0.42, 0.179), 0.128, SCALE);
                for k in 0..4 {
                    let x = (k as f32 - 1.5) * 0.174;
                    self.rod(
                        V(x, 0.69, -1.68),
                        V(x * 1.29, 1.13, -1.79),
                        0.101,
                        0.031,
                        BONE,
                    );
                }
            }
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut m = Mesh::default();
    for i in 0..N {
        let mut f = Field::new(i, l);
        f.carve(i);
        let base = m.vertices.len();
        let first = m.indices.len() as u32;
        f.g.greedy(&mut m);
        // Fit each shin to the same sole plane after quantization.
        if i >= 14 && i % 2 == 0 {
            let bottom = m.vertices[base..]
                .iter()
                .map(|v| v.pos[2])
                .fold(0f32, f32::min);
            for v in &mut m.vertices[base..] {
                v.pos[2] *= (-1.85 * 20. / 32.) / bottom;
            }
        }
        m.spans.push(first..m.indices.len() as u32);
    }
    // Grid::face packs positions in units of 1/32 for the existing rigs.
    for v in &mut m.vertices {
        for c in &mut v.pos {
            *c *= 32. / 20.;
        }
    }
    m.compact_vertices();
    m
}

#[cfg(test)]
#[test]
fn prisma_index_width_probe(){
    use std::collections::HashSet;
    for lod in 0..3{
        let m=build(lod);let mut sum_unique=0usize;let mut max_relative=0u32;let mut max_unique=0usize;
        for r in &m.spans{
            let ix=&m.indices[r.start as usize..r.end as usize];
            let lo=*ix.iter().min().unwrap();let hi=*ix.iter().max().unwrap();
            let unique=ix.iter().copied().collect::<HashSet<_>>().len();
            sum_unique+=unique;max_unique=max_unique.max(unique);max_relative=max_relative.max(hi-lo);
        }
        let global=*m.indices.iter().max().unwrap();
        let vertex_size=std::mem::size_of::<super::super::carving::Vertex>();
        let old=m.vertices.len()*vertex_size+m.indices.len()*4;
        let relative=if max_relative<=65535{m.vertices.len()*vertex_size+m.indices.len()*2}else{old};
        let remap=sum_unique*vertex_size+m.indices.len()*2;
        println!("PRISMA_INDEX_PROBE lod={lod} vertices={} indices={} global_max={global} span_range_max={max_relative} span_unique_max={max_unique} duplicated_vertices={} old_bytes={old} relative_bytes={relative} remap_bytes={remap}",m.vertices.len(),m.indices.len(),sum_unique-m.vertices.len());
        assert!(m.indices.iter().all(|i|(*i as usize)<m.vertices.len()));
    }
}
