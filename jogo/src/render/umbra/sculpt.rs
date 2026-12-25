//! Sculpt in units of 1/32 block. Positive Y faces the player, positive Z is up.
use super::*;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub material: u32,
}
#[derive(Default)]
pub(super) struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub spans: Vec<std::ops::Range<u32>>,
    pub cells: usize,
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(73856093)
        ^ (y as u32).wrapping_mul(19349663)
        ^ (z as u32).wrapping_mul(83492791);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h ^ (h >> 15)
}
fn rock(x: i32, y: i32, z: i32) -> u8 {
    let h = hash(x, y, z);
    let coarse = hash(x >> 2, y >> 2, z >> 2);
    let mid = hash(x >> 1, y >> 1, z >> 1);
    1 + (((h & 7) + 2 * (mid & 7) + 2 * (coarse & 7)) / 5) as u8
}
const EYE: u8 = 9;
const CORE: u8 = 10;
const VEIN: u8 = 11;
const MOUTH: u8 = 12;
const TOOTH: u8 = 13;
struct Grid {
    lo: [i32; 3],
    dim: [usize; 3],
    step: i32,
    vox: Vec<u8>,
}
impl Grid {
    fn new(i: usize, step: i32) -> Self {
        let (mut lo, mut hi) = match i {
            0 => ([-20, -9, 47], [20, 9, 96]),
            1 | 2 => ([-12, -11, 87], [12, 13, 115]),
            3 | 4 => ([10, -6, 52], [24, 6, 87]),
            5 | 6 => ([13, -7, 27], [26, 7, 61]),
            7 | 8 => ([10, -9, 0], [30, 12, 36]),
            9 | 10 => ([0, -6, 27], [10, 7, 60]),
            _ => ([0, -6, 0], [10, 16, 37]),
        };
        if i >= 3 && i % 2 == 1 {
            (lo[0], hi[0]) = (-hi[0], -lo[0]);
        }
        let dim = std::array::from_fn(|k| ((hi[k] - lo[k] + step - 1) / step) as usize);
        Self {
            lo,
            dim,
            step,
            vox: vec![0; dim.iter().product()],
        }
    }
    fn index(&self, p: [usize; 3]) -> usize {
        (p[2] * self.dim[1] + p[1]) * self.dim[0] + p[0]
    }
    fn point(&self, p: [usize; 3]) -> [f32; 3] {
        std::array::from_fn(|k| (self.lo[k] + p[k] as i32 * self.step) as f32)
    }
    fn fill(&mut self, i: usize) {
        for z in 0..self.dim[2] {
            for y in 0..self.dim[1] {
                for x in 0..self.dim[0] {
                    let p = [x, y, z];
                    let [a, b, c] = self.point(p).map(|q| q + self.step as f32 * 0.5);
                    let grain = hash(a as i32, b as i32, c as i32);
                    let jitter = ((grain >> 12 & 255) as f32 / 255. - 0.5) * 0.54;
                    let mat = shape(i, a.abs(), b, c, jitter, self.step as f32);
                    let idx = self.index(p);
                    self.vox[idx] = if mat == 1 {
                        rock(a.floor() as i32, b.floor() as i32, c as i32)
                    } else {
                        mat
                    };
                }
            }
        }
    }
    fn greedy(&self, m: &mut Mesh) {
        m.cells += self.vox.iter().filter(|v| **v != 0).count();
        for axis in 0..3 {
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            let w = self.dim[u];
            let h = self.dim[v];
            let mut mask = vec![0i16; w * h];
            for plane in 0..=self.dim[axis] {
                for j in 0..h {
                    for k in 0..w {
                        let mut p = [0; 3];
                        p[u] = k;
                        p[v] = j;
                        let mut sample = |d| {
                            p[axis] = d;
                            self.vox[self.index(p)] as i16
                        };
                        let l = if plane > 0 { sample(plane - 1) } else { 0 };
                        let r = if plane < self.dim[axis] {
                            sample(plane)
                        } else {
                            0
                        };
                        mask[j * w + k] = if l == 0 {
                            -r
                        } else if r == 0 {
                            l
                        } else {
                            0
                        };
                    }
                }
                for j in 0..h {
                    for k in 0..w {
                        let pos = j * w + k;
                        let id = mask[pos];
                        if id == 0 {
                            continue;
                        }
                        let mut dx = 1;
                        while k + dx < w && mask[pos + dx] == id {
                            dx += 1
                        }
                        let mut dy = 1;
                        while j + dy < h
                            && mask[pos + w * dy..pos + w * dy + dx]
                                .iter()
                                .all(|c| *c == id)
                        {
                            dy += 1
                        }
                        for row in 0..dy {
                            mask[pos + row * w..pos + row * w + dx].fill(0);
                        }
                        let mut base = [0; 3];
                        base[axis] = plane;
                        base[u] = k;
                        base[v] = j;
                        let mut size = [0.; 3];
                        size[u] = (dx as i32 * self.step) as f32;
                        size[v] = (dy as i32 * self.step) as f32;
                        m.face(self.point(base), size, axis, id);
                    }
                }
            }
        }
    }
}
fn shape(i: usize, x: f32, y: f32, z: f32, j: f32, step: f32) -> u8 {
    let p = V(x, y, z);
    let egg = |a, b, c, r: f32, s: f32, t: f32| {
        let d = V((x - a) / (r + j), (y - b) / (s + j), (z - c) / (t + j));
        d.dot(d) <= 1.
    };
    let bone = |a: Vec3, b: Vec3, r: f32, s: f32| {
        let d = b - a;
        let f = ((p - a).dot(d) / d.dot(d)).clamp(0., 1.);
        let q = p - a - d * f;
        q.dot(q) < (r + (s - r) * f + j).powi(2)
    };
    let seam =
        |at: f32| y > 0. && ((x - at) - ((z * 0.83).sin() * 1.3).round()).abs() <= step * 0.51;
    let (solid, crack) = match i {
        0 => {
            let taper = ((z - 65.) / 15.).clamp(0., 1.);
            let chest = ((x / (4.4 + 8.4 * taper + j)).powi(2)
                + (y / (3.2 + 2.1 * taper + j)).powi(2)
                <= 1.)
                && (55. ..=81.).contains(&z);
            (
                chest
                    || egg(0., 0., 55., 7., 4., 4.)
                    || egg(5., 0., 56., 3., 4., 4.5)
                    || egg(0., 0., 79., 13., 5., 4.)
                    || bone(V(6., 0., 80.), V(14.5, 0., 82.), 3.4, 2.8)
                    || bone(V(0., 0., 81.), V(0., 0.5, 93.), 2.9, 2.25),
                seam(if z > 82. {
                    0.7
                } else {
                    1. + (z - 65.).max(0.) * 0.27
                }) && z > 60.,
            )
        }
        1 => {
            if (z - 102.5).abs() <= 3.1 && (x - 4.3).abs() <= 2.8 && y >= 6. && y < 9.6 {
                return if (x - 4.).abs() < 1.2 && (z - 102.5).abs() < 1.25 {
                    CORE
                } else {
                    EYE
                };
            }
            if y > 4. && z < 99. && x < 5. && y < 7.5 && z >= 96. {
                return if x.floor() as i32 % 3 == 0 && z < 97.5 {
                    TOOTH
                } else {
                    MOUTH
                };
            }
            (
                egg(0., 0., 104., 9.6, 7.9, 8.3)
                    || egg(0., 0., 99., 8.2, 6., 5.5)
                    || egg(0., -2., 96., 5., 4., 5.),
                false,
            )
        }
        2 => {
            if z >= 95. && z < 97. && x < 5. && y > 6. && y < 8.5 {
                return if x.floor() as i32 % 3 == 1 {
                    TOOTH
                } else {
                    MOUTH
                };
            }
            (
                bone(V(0., 3., 95.), V(0., 6., 90.8), 4., 1.35)
                    || bone(V(5., 0., 97.), V(2., 6., 94.), 2., 2.2),
                false,
            )
        }
        3 | 4 => (
            bone(V(15.4, 0., 81.), V(18.2, 0., 56.), 2.45, 1.5) || egg(18., 0., 56., 2.5, 2.5, 3.),
            seam(17.) && z > 64. && z < 78.,
        ),
        5 | 6 => (
            bone(V(18.3, 0., 56.), V(20., 0.3, 32.), 2., 1.45) || egg(19., -0.4, 51., 2.4, 2.2, 5.),
            seam(19.) && z > 38. && z < 52.,
        ),
        7 | 8 => {
            let mut hand = egg(20., 0., 27., 5.4, 2.6, 7.)
                || bone(V(16., 0., 29.), V(13., 3., 22.), 1.6, 1.2)
                || bone(V(13., 3., 22.), V(15., 6., 17.), 1.2, 0.8);
            for k in 0..4 {
                let f = k as f32 - 1.5;
                let a = V(20. + f * 2.65, 0., 24.);
                let b = V(20. + f * 3.5, -2., 12. + f.abs());
                let c = V(b.x, 1., 3. + f.abs() * 2.);
                hand |= bone(a, b, 1.45, 1.19)
                    || bone(b, c, 1.19, 0.95)
                    || bone(c, V(c.x - f * 0.5, 5., 0.7 + f.abs() * 1.8), 0.99, 0.68);
            }
            (hand, false)
        }
        9 | 10 => (
            bone(V(4.2, 0., 55.), V(4.8, 0., 33.), 3.1, 1.7) || egg(4.8, 1., 33., 2.9, 3.3, 3.5),
            seam(4.) && z > 39. && z < 51.,
        ),
        _ => {
            let mut leg = bone(V(4.8, 0., 33.), V(5., 0., 3.), 2.15, 1.6)
                || egg(5., -0.3, 25., 2.4, 2.5, 6.)
                || egg(5., 2., 2., 3.2, 5., 2.5);
            for k in -1..=1 {
                let d = k as f32;
                leg |= bone(
                    V(5. + d * 1.5, 4., 2.),
                    V(5. + d * 2.8, 13. - d.abs() * 3., 0.9),
                    1.65,
                    0.9,
                );
            }
            (leg, seam(5.) && z > 12. && z < 28.)
        }
    };
    if !solid {
        0
    } else if crack {
        VEIN
    } else {
        1
    }
}
impl Mesh {
    /// Lossless vertex interning by position, normal and material.
    /// Keeps every triangle and draw span in source order; no change to
    /// the approved silhouette, pixel materials, LOD or articulation.
    pub(super) fn compact_vertices(&mut self){
        use std::collections::HashMap;
        let old=std::mem::take(&mut self.vertices);
        let mut seen=HashMap::<([u32;3],[u32;3],u32),u32>::with_capacity(old.len());
        let mut map=Vec::with_capacity(old.len());
        for v in old{
            let key=(v.pos.map(f32::to_bits),v.normal.map(f32::to_bits),v.material);
            let n=*seen.entry(key).or_insert_with(||{let n=self.vertices.len()as u32;self.vertices.push(v);n});
            map.push(n);
        }
        for index in &mut self.indices{*index=map[*index as usize];}
    }
    fn face(&mut self, base: [f32; 3], size: [f32; 3], axis: usize, id: i16) {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let start = self.vertices.len() as u32;
        let mut normal = [0.; 3];
        normal[axis] = id.signum() as f32;
        for (a, b) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
            let mut pos = base;
            pos[u] += a * size[u];
            pos[v] += b * size[v];
            self.vertices.push(Vertex {
                pos: pos.map(|x| x / 32.),
                normal,
                material: id.unsigned_abs() as u32,
            });
        }
        for k in if id > 0 {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        } {
            self.indices.push(start + k)
        }
    }
    pub(super) fn block(&mut self, c: Vec3, d: Vec3, id: i16) {
        let mut p = [c.x - d.x, c.y - d.y, c.z - d.z];
        let size = [2. * d.x, 2. * d.y, 2. * d.z];
        for a in 0..3 {
            self.face(p, size, a, -id);
            p[a] += size[a];
            self.face(p, size, a, id);
            p[a] -= size[a];
        }
    }
    pub fn build(lod: usize) -> Self {
        let mut m = Mesh::default();
        for i in 0..13 {
            let start = m.indices.len() as u32;
            if lod < 2 {
                let mut grid = Grid::new(i, 1 << lod);
                grid.fill(i);
                grid.greedy(&mut m);
            } else {
                let s = side(i);
                let (c, d) = match i {
                    0 => (V(0., 0., 71.), V(10., 4., 19.)),
                    1 => (V(0., 0., 102.), V(9., 7., 10.)),
                    2 => (V(0., 4., 94.), V(5., 4., 3.)),
                    3 | 4 => (V(s * 17., 0., 69.), V(2., 2., 13.)),
                    5 | 6 => (V(s * 19., 0., 44.), V(2., 2., 12.)),
                    7 | 8 => (V(s * 20., 0., 17.), V(4., 2., 15.)),
                    9 | 10 => (V(s * 4., 0., 44.), V(2., 2., 12.)),
                    _ => (V(s * 5., 1., 17.), V(2., 2., 17.)),
                };
                m.block(c, d, 4);
                if i == 1 {
                    for x in [-4., 4.] {
                        m.block(V(x, 7., 102.), V(2.7, 1., 3.), 9);
                    }
                }
            }
            m.spans.push(start..m.indices.len() as u32);
        }
        m
    }
}
