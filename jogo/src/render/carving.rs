//! Grids in 1/32-block units shared by the articulated voxel models.
use super::Vec3;
use bytemuck::{Pod, Zeroable};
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

pub(super) struct Grid {
    pub lo: [i32; 3],
    pub dim: [usize; 3],
    pub step: i32,
    pub vox: Vec<u8>,
}
impl Grid {
    pub(super) fn index(&self, p: [usize; 3]) -> usize {
        (p[2] * self.dim[1] + p[1]) * self.dim[0] + p[0]
    }
    pub(super) fn point(&self, p: [usize; 3]) -> [f32; 3] {
        std::array::from_fn(|k| (self.lo[k] + p[k] as i32 * self.step) as f32)
    }
    pub(super) fn greedy(&self, m: &mut Mesh) {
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
impl Mesh {
    /// Lossless vertex interning by position, normal and material.
    /// Keeps every triangle and draw span in source order; no change to
    /// the approved silhouette, pixel materials, LOD or articulation.
    pub(super) fn compact_vertices(&mut self) {
        use std::collections::HashMap;
        let old = std::mem::take(&mut self.vertices);
        let mut seen = HashMap::<([u32; 3], [u32; 3], u32), u32>::with_capacity(old.len());
        let mut map = Vec::with_capacity(old.len());
        for v in old {
            let key = (
                v.pos.map(f32::to_bits),
                v.normal.map(f32::to_bits),
                v.material,
            );
            let n = *seen.entry(key).or_insert_with(|| {
                let n = self.vertices.len() as u32;
                self.vertices.push(v);
                n
            });
            map.push(n);
        }
        for index in &mut self.indices {
            *index = map[*index as usize];
        }
    }
    pub(super) fn face(&mut self, base: [f32; 3], size: [f32; 3], axis: usize, id: i16) {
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
}


// Bit-exact optional representation for the two newest rigs. Axial
// normals have only six valid values; positions and material retain
// their original bits. This is not lower-detail geometry.
#[repr(C)]
#[derive(Clone,Copy,Pod,Zeroable)]
pub(super) struct PackedVertex{pub pos:[f32;3],pub mat_normal:u32}
const AXIAL:[[f32;3];6]=[[1.,0.,0.],[-1.,0.,0.],[0.,1.,0.],[0.,-1.,0.],[0.,0.,1.],[0.,0.,-1.]];
pub(super) fn pack_rig_vertices(vertices:&[Vertex])->Option<Vec<PackedVertex>>{
    vertices.iter().map(|v|{
        let n=AXIAL.iter().position(|n|n.map(f32::to_bits)==v.normal.map(f32::to_bits))?;
        if v.material>=1<<29{return None;}
        Some(PackedVertex{pos:v.pos,mat_normal:v.material|((n as u32)<<29)})
    }).collect()
}
#[cfg(test)]
pub(super) fn assert_packed_rig_exact(vertices:&[Vertex],packed:&[PackedVertex]){
    assert_eq!(vertices.len(),packed.len());
    for(v,p)in vertices.iter().zip(packed){
        assert_eq!(v.pos.map(f32::to_bits),p.pos.map(f32::to_bits));
        assert_eq!(v.normal.map(f32::to_bits),AXIAL[(p.mat_normal>>29)as usize].map(f32::to_bits));
        assert_eq!(v.material,p.mat_normal&0x1fff_ffff);
    }
}
