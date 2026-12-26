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
            12 | 14 => ([-8, -12, -28], [8, 12, 28]),
            13 => ([-8, -20, -4], [8, 20, 4]),
            15 => ([-8, -8, -16], [8, 8, 20]),
            4..=11 | 20 | 21 => ([-8, -8, -16], [8, 12, 4]),
            _ => ([-16, -16, -20], [16, 16, 24]),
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
        let sides = [-1., 1.];
        match i {
            0 => {
                self.brick(o, V(0.183, 0.078, 0.065), 0.037, 2);
                for s in sides {
                    self.rod(
                        V(s * 0.115, 0., -0.043),
                        V(s * 0.206, -0.025, 0.062),
                        0.057,
                        0.071,
                        1,
                    );
                    self.rod(
                        V(s * 0.18, 0.026, 0.025),
                        V(s * 0.087, 0.072, -0.048),
                        0.042,
                        0.031,
                        3,
                    );
                }
            }
            1 => {
                self.rod(V(0., -0.038, -0.08), V(0., -0.038, 0.53), 0.044, 0.043, 2);
                self.rod(V(-0.31, 0., 0.414), V(0.31, 0., 0.414), 0.038, 0.038, 1);
                if l == 2 {
                    self.brick(V(0., 0., 0.255), V(0.228, 0.133, 0.166), 0.06, 2);
                } else {
                    for j in 0..7 {
                        self.brick(
                            V(0., -0.06, j as f32 * 0.075),
                            V(0.054, 0.044, 0.022),
                            0.012,
                            3,
                        );
                    }
                    self.rod(V(0., 0.13, 0.112), V(0., 0.128, 0.413), 0.027, 0.027, 2);
                    for j in 0..if l == 0 { 5 } else { 3 } {
                        let z = if l == 0 {
                            (4.5 + 2. * j as f32) / 32.
                        } else {
                            (2.5 + 2. * j as f32) / 16.
                        };
                        let w = 0.196 + 0.03 * (j as f32 * 0.8).sin();
                        for s in sides {
                            let path = [
                                V(0., -0.042, z),
                                V(0.66 * w * s, -0.113, z),
                                V(w * s, -0.045, z),
                                V(0.96 * w * s, 0.067, z),
                                V(0.5 * w * s, 0.132, z),
                                V(0., 0.132, z),
                            ];
                            for pair in path.windows(2) {
                                self.rod(pair[0], pair[1], 0.021, 0.021, 1);
                            }
                        }
                    }
                }
            }
            2 => {
                self.brick(V(0., 0., 0.291), V(0.256, 0.217, 0.24), 0.061, 1);
                self.brick(V(0., -0.028, 0.29), V(0.184, 0.13, 0.176), 0.043, 0);
                for s in sides {
                    let x = s * 0.112;
                    self.brick(V(x, 0.205, 0.234), V(0.081, 0.107, 0.096), 0.014, 0);
                    self.brick(V(x, 0.111, 0.234), V(0.084, 0.019, 0.10), 0.01, 6);
                    self.brick(V(s * 0.215, 0.136, 0.104), V(0.051, 0.077, 0.043), 0.021, 2);
                }
                if l < 2 {
                    self.brick(V(0., 0.21, 0.096), V(0.03, 0.055, 0.046), 0.005, 0);
                    self.brick(V(0., 0.146, 0.096), V(0.032, 0.021, 0.046), 0.006, 6);
                    for j in -2..=2 {
                        self.brick(
                            V(j as f32 * 0.061, 0.186, 0.041),
                            V(0.02, 0.033, 0.033),
                            0.008,
                            2,
                        );
                    }
                }
            }
            3 => {
                self.brick(V(0., 0.205, -0.025), V(0.186, 0.039, 0.027), 0.011, 2);
                for s in sides {
                    self.rod(
                        V(0.188 * s, 0., 0.108),
                        V(0.168 * s, 0.207, -0.021),
                        0.036,
                        0.027,
                        1,
                    );
                }
                if l == 0 {
                    for j in -2..=2 {
                        self.brick(
                            V(j as f32 * 0.062, 0.209, 0.013),
                            V(0.017, 0.023, 0.029),
                            0.009,
                            1,
                        );
                    }
                }
            }
            4..=11 => {
                let arm = i < 8;
                let lower = i % 2 == 1;
                let end = if arm {
                    if lower {
                        0.299
                    } else {
                        0.34
                    }
                } else {
                    if lower {
                        0.402
                    } else {
                        0.44
                    }
                };
                let radius = if arm { 0.029 } else { 0.04 };
                self.rod(o, V(0., 0., -end), radius, radius, 1);
                for z in [0., -end] {
                    self.brick(V(0., 0., z), V(0.058, 0.055, 0.047), 0.026, 2);
                }
                if lower {
                    if arm {
                        self.brick(V(0., 0., -0.337), V(0.056, 0.048, 0.052), 0.018, 1);
                        if l == 0 {
                            for j in -1..=1 {
                                self.rod(
                                    V(j as f32 * 0.039, 0.018, -0.34),
                                    V(j as f32 * 0.039, 0.053, -0.409),
                                    0.016,
                                    0.013,
                                    2,
                                );
                            }
                        }
                    } else {
                        self.brick(V(0., 0.034, -0.426), V(0.07, 0.104, 0.036), 0.018, 1);
                        if l == 0 {
                            for j in -1..=1 {
                                self.brick(
                                    V(j as f32 * 0.048, 0.148, -0.438),
                                    V(0.019, 0.048, 0.02),
                                    0.008,
                                    2,
                                );
                            }
                        }
                    }
                }
            }
            12 => {
                for s in sides {
                    let a = V(0., 0., 0.);
                    let b = V(0., -0.063, 0.328 * s);
                    let c = V(0., -0.203, 0.615 * s);
                    self.rod(a, b, 0.039, 0.035, 7);
                    self.rod(b, c, 0.034, 0.022, 7);
                    self.rod(c, V(0., -0.203, 0.), 0.013, 0.013, 8);
                }
                self.brick(o, V(0.042, 0.043, 0.081), 0.015, 9);
            }
            13 => {
                self.rod(V(0., -0.44, 0.), V(0., 0.44, 0.), 0.014, 0.014, 7);
                self.rod(V(0., 0.416, 0.), V(0., 0.5, 0.), 0.043, 0.01, 10);
                self.brick(V(0., -0.38, 0.), V(0.017, 0.069, 0.038), 0.009, 8);
            }
            14 => {
                self.brick(o, V(0.042, 0.04, 0.17), 0.014, 7);
                self.brick(V(0., 0., 0.13), V(0.151, 0.047, 0.034), 0.01, 9);
                self.brick(V(0., 0., 0.431), V(0.084, 0.038, 0.297), 0.019, 10);
                self.rod(V(0., 0., 0.7), V(0., 0., 0.81), 0.065, 0.016, 10);
            }
            15 => {
                self.brick(V(0., 0.056, -0.013), V(0.109, 0.084, 0.321), 0.054, 9);
                self.brick(V(0., 0.06, 0.264), V(0.121, 0.097, 0.036), 0.017, 7);
                self.brick(V(0., 0.158, -0.04), V(0.068, 0.063, 0.117), 0.021, 7);
                for j in -1..=1 {
                    self.rod(
                        V(0.061 * j as f32, 0.055, 0.262),
                        V(0.069 * j as f32, 0.055, 0.448),
                        0.014,
                        0.014,
                        7,
                    );
                    self.brick(
                        V(0.069 * j as f32, 0.055, 0.432),
                        V(0.026, 0.023, 0.046),
                        0.01,
                        8,
                    );
                }
            }
            16 if l < 2 => {
                self.brick(V(0., -0.146, 0.243), V(0.292, 0.046, 0.229), 0.029, 11);
                for j in -5..=5 {
                    let x = j as f32 * 0.052;
                    let h = 0.18 + 0.021 * ((j * 7 + 41) % 9) as f32;
                    self.brick(V(x, -0.159, 0.12 - h), V(0.03, 0.03, h), 0.015, 12);
                }
                for s in sides {
                    self.brick(V(0.258 * s, 0., 0.39), V(0.087, 0.174, 0.082), 0.046, 11);
                    self.brick(V(0.216 * s, 0.136, 0.16), V(0.047, 0.054, 0.289), 0.016, 12);
                    self.brick(V(0.24 * s, 0.15, -0.11), V(0.038, 0.038, 0.179), 0.018, 11);
                }
            }
            17 if l < 2 => {
                for j in 0..15 {
                    let a = j as f32 * 2.4;
                    let p = V(
                        0.212 * a.cos(),
                        0.136 * a.sin(),
                        0.104 + (j % 5) as f32 * 0.083,
                    );
                    self.oval(p, V(0.079, 0.059, 0.055), 13);
                    self.rod(
                        p,
                        p + V(0.032, 0., -0.06 - (j % 3) as f32 * 0.048),
                        0.031,
                        0.016,
                        14,
                    );
                }
                for s in sides {
                    self.oval(V(s * 0.277, 0., 0.408), V(0.102, 0.117, 0.093), 13);
                }
            }
            18 | 22 if i == 18 || l < 2 => {
                let hat = i == 18;
                let color = if hat { 16 } else { 11 };
                let w = if hat { 0.305 } else { 0.276 };
                self.brick(
                    V(0., 0., if hat { 0.613 } else { 0.557 }),
                    V(w, 0.25, 0.037),
                    0.025,
                    color,
                );
                self.brick(V(0., -0.219, 0.32), V(w, 0.035, 0.248), 0.017, color);
                for s in sides {
                    self.brick(V(s * w, 0., 0.32), V(0.032, 0.248, 0.265), 0.018, color);
                    self.brick(
                        V(0.236 * s, 0.218, 0.395),
                        V(0.052, 0.041, 0.16),
                        0.017,
                        color,
                    );
                }
                self.brick(V(0., 0.23, 0.49), V(w, 0.046, 0.074), 0.021, color);
            }
            19 => {
                self.brick(V(0., 0., 0.247), V(0.266, 0.178, 0.217), 0.057, 16);
                self.brick(V(0., 0., 0.247), V(0.211, 0.131, 0.221), 0.039, 0);
                for s in sides {
                    self.brick(V(s * 0.286, 0., 0.389), V(0.123, 0.174, 0.11), 0.048, 17);
                }
                self.brick(V(0., 0.173, 0.325), V(0.164, 0.032, 0.089), 0.018, 17);
            }
            20 | 21 => self.brick(V(0., 0., -0.206), V(0.081, 0.079, 0.198), 0.021, 16),
            23 if l < 2 => {
                for j in 0..14 {
                    let a = j as f32 * 2.398;
                    let p = V(0.239 * a.cos(), 0.187 * a.sin(), 0.508);
                    self.oval(p, V(0.073, 0.06, 0.047), 13);
                    if j % 3 == 0 {
                        self.rod(p, p + V(0., 0.027, -0.21), 0.041, 0.017, 14);
                    }
                }
            }
            24 if l < 2 => {
                for s in sides {
                    let p = V(s * 0.151, 0., 0.527);
                    self.rod(p, p + V(0., 0., 0.103), 0.019, 0.021, 2);
                    self.brick(p + V(0., 0., 0.115), V(0.078, 0.063, 0.034), 0.022, 15);
                }
            }
            _ => {}
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {build_mode(l,false)}
const RECONSTRUCT_SHADE:u32=0x80000000;
pub(super) fn build_mode(l:usize,shade_merge:bool)->Mesh{
    let mut mesh = Mesh::default();
    for i in 0..N {
        let start = mesh.indices.len() as u32;
        let mut f = Field::new(i, l);
        f.part(i, l);
        // Split at the nock so greedy faces retain vertices for string flexion.
        if i == 12 {
            let half = f.g.vox.len() / 2;
            for id in &mut f.g.vox[half..] {
                if *id == 8 {
                    *id = 40;
                }
            }
        }
        // Static, unscaled body joints only. Feet and all weapon/cloth/
        // armor and deformation groups retain their approved mesh.
        let reconstruct=shade_merge&&l==0&&i<12&&i!=9&&i!=11;
        if l == 0&&!reconstruct {
            for (k, mat) in f.g.vox.iter_mut().enumerate() {
                if *mat == 0 || *mat % 32 == 8 {
                    continue;
                }
                let h = (k as u32).wrapping_mul(2246822519);
                let roll = ((h ^ (h >> 13)).wrapping_mul(3266489917) >> 24) as u8;
                let threshold = if i < 12 { 42 } else { 75 };
                if roll < threshold {
                    *mat += 32 * (1 + roll % 4);
                }
            }
        }
        let first = mesh.vertices.len();
        f.g.greedy(&mut mesh);
        if reconstruct{for v in &mut mesh.vertices[first..]{v.material|=RECONSTRUCT_SHADE;}}
        if i == 9 || i == 11 {
            let sole = mesh.vertices[first..]
                .iter()
                .map(|v| v.pos[2])
                .fold(0., f32::min);
            for v in &mut mesh.vertices[first..] {
                v.pos[2] *= -0.46 / sole;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}

#[cfg(test)]
#[test]
fn marfim_shade_merge_exact_voxel_face_coverage(){
    use std::collections::BTreeMap;
    fn canonical(mesh:&Mesh,part:usize,reconstruct:bool)->BTreeMap<[i32;6],u32>{
        let mut out=BTreeMap::new();let f=Field::new(part,0);
        let span=mesh.spans[part].clone();
        for face in mesh.indices[span.start as usize..span.end as usize].chunks_exact(6){
            let verts:Vec<_>=face.iter().map(|&i|mesh.vertices[i as usize]).collect();
            let n=verts[0].normal;let axis=n.iter().position(|x|x.abs()>0.5).unwrap();
            let sign=if n[axis]>0.{1}else{-1};
            let u=(axis+1)%3;let v=(axis+2)%3;
            let mut lo=[i32::MAX;3];let mut hi=[i32::MIN;3];
            for vertex in &verts{
                assert_eq!(vertex.normal,n);assert_eq!(vertex.material,verts[0].material);
                for i in 0..3{let t=(vertex.pos[i]*32.).round() as i32;
                    lo[i]=lo[i].min(t);hi[i]=hi[i].max(t);}
            }
            let plane=lo[axis];assert_eq!(plane,hi[axis]);
            for a in lo[u]..hi[u]{for b in lo[v]..hi[v]{
                let mut mat=verts[0].material;
                if reconstruct{
                    assert_ne!(mat&RECONSTRUCT_SHADE,0);
                    mat&=!RECONSTRUCT_SHADE;
                    let mut c=[0;3];c[axis]=plane-if sign>0{1}else{0};c[u]=a;c[v]=b;
                    let local: [usize;3]=std::array::from_fn(|k|usize::try_from(c[k]-f.g.lo[k]).unwrap());
                    assert!(local.iter().enumerate().all(|(k,&x)|x<f.g.dim[k]));
                    let k=f.g.index(local) as u32;let h=k.wrapping_mul(2246822519);
                    let roll=((h^(h>>13)).wrapping_mul(3266489917)>>24) as u32;
                    if mat%32!=8&&roll<42{mat+=32*(1+roll%4);}
                }
                assert!(out.insert([part as i32,axis as i32,sign,plane,a,b],mat).is_none());
            }}
        }
        out
    }
    let old=build_mode(0,false);let new=build_mode(0,true);
    let mut cells=0usize;
    for i in 0..N{
        let reconstruct=i<12&&i!=9&&i!=11;
        if reconstruct{
            let a=canonical(&old,i,false);let b=canonical(&new,i,true);
            assert!(a==b,"body face material mismatch group {i}: {} / {}",a.len(),b.len());cells+=a.len();
        }else{
            let expand=|m:&Mesh|m.indices[m.spans[i].start as usize..m.spans[i].end as usize].iter().map(|&id|{
                let v=m.vertices[id as usize];(v.pos.map(f32::to_bits),v.normal.map(f32::to_bits),v.material)
            }).collect::<Vec<_>>();
            assert_eq!(expand(&old),expand(&new),"unchanged group {i}");
        }
    }
    assert!(new.indices.len()<old.indices.len());
    println!("MARFIM_SHADE_MERGE_COVERAGE_OK unit_faces={cells} old_triangles={} merged_triangles={} unchanged_deformations=1 material_match=1",old.indices.len()/3,new.indices.len()/3);
}
