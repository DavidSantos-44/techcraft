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

// The approved geometry, material, range order and topology do not change.
// Narrow indices only if every actual index fits; large LODs stay u32.
pub(super) fn rig_index_buffer(device:&wgpu::Device,indices:&[u32],label:&str)->(wgpu::Buffer,wgpu::IndexFormat){
    use wgpu::{util::{BufferInitDescriptor,DeviceExt},BufferUsages,IndexFormat};
    let enable=cfg!(feature="qa-rig-u16-index");
    #[cfg(test)]
    let enable=enable&&std::env::var_os("TECHCRAFT_RIG_U32_REFERENCE").is_none();
    if enable&&indices.iter().all(|&i|i<=u16::MAX as u32){
        let narrowed=indices.iter().map(|&i|i as u16).collect::<Vec<_>>();
        let buffer=device.create_buffer_init(&BufferInitDescriptor{label:Some(label),contents:bytemuck::cast_slice(&narrowed),usage:BufferUsages::INDEX});
        #[cfg(test)]println!("RIG_INDEX_STORAGE {label} indices={} bytes={} reference_bytes={} type=u16",indices.len(),narrowed.len()*2,indices.len()*4);
        return (buffer,IndexFormat::Uint16);
    }
    let buffer=device.create_buffer_init(&BufferInitDescriptor{label:Some(label),contents:bytemuck::cast_slice(indices),usage:BufferUsages::INDEX});
    #[cfg(test)]println!("RIG_INDEX_STORAGE {label} indices={} bytes={} reference_bytes={} type=u32",indices.len(),indices.len()*4,indices.len()*4);
    (buffer,IndexFormat::Uint32)
}

// Exact alternative vertex layout: keep all position bits, encode the
// six axial unit normals and material in one u32. Reject any unsupported
// vertex before choosing the packed GPU pipeline for a rig.
#[repr(C)]
#[derive(Clone,Copy,Pod,Zeroable)]
pub(super) struct PackedVertex {pub pos:[f32;3],pub mat_normal:u32}
const AXIAL:[[f32;3];6]=[[1.,0.,0.],[-1.,0.,0.],[0.,1.,0.],[0.,-1.,0.],[0.,0.,1.],[0.,0.,-1.]];
pub(super) fn pack_rig_vertices(vertices:&[Vertex])->Option<Vec<PackedVertex>>{
    vertices.iter().map(|v|{
        let normal=AXIAL.iter().position(|n|n.map(f32::to_bits)==v.normal.map(f32::to_bits))?;
        if v.material>=1<<29{return None;}
        Some(PackedVertex{pos:v.pos,mat_normal:v.material|((normal as u32)<<29)})
    }).collect()
}
pub(super) fn rig_packed_enabled()->bool{
    let enabled=cfg!(feature="qa-rig-packed-vertices");
    #[cfg(test)]let enabled=enabled&&std::env::var_os("TECHCRAFT_RIG_PACK_REFERENCE").is_none();
    enabled
}
#[cfg(test)]
pub(super) fn assert_packed_rig_exact(vertices:&[Vertex],packed:&[PackedVertex]){
    assert_eq!(vertices.len(),packed.len());
    for (original,new) in vertices.iter().zip(packed){
        assert_eq!(original.pos.map(f32::to_bits),new.pos.map(f32::to_bits));
        assert_eq!(original.normal.map(f32::to_bits),AXIAL[(new.mat_normal>>29)as usize].map(f32::to_bits));
        assert_eq!(original.material,new.mat_normal&((1<<29)-1));
    }
}

// Optional submission optimization only: same approved vertices, index
// ranges, base vertex, instance intervals, shaders and draw order.
fn indirect_requirements()->wgpu::Features{
    wgpu::Features::MULTI_DRAW_INDIRECT|wgpu::Features::INDIRECT_FIRST_INSTANCE
}
pub(super) fn rig_indirect_features(adapter:&wgpu::Adapter)->wgpu::Features{
    let req=indirect_requirements();
    if (cfg!(feature="qa-rig-indirect")||cfg!(feature="qa-rig-prisma-indirect"))&&adapter.features().contains(req){req}else{wgpu::Features::empty()}
}
fn rig_indirect_enabled(device:&wgpu::Device,label:&str)->bool{
    let enable=(cfg!(feature="qa-rig-indirect")||(cfg!(feature="qa-rig-prisma-indirect")&&label=="prisma"))&&device.features().contains(indirect_requirements());
    #[cfg(test)]let enable=enable&&std::env::var_os("TECHCRAFT_RIG_INDIRECT_REFERENCE").is_none();
    enable
}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,bytemuck::Pod,bytemuck::Zeroable)]
struct IndirectArgs{index_count:u32,instance_count:u32,first_index:u32,base_vertex:i32,first_instance:u32}
const _:()=assert!(std::mem::size_of::<IndirectArgs>()==20);
fn indirect_args(spans:&[std::ops::Range<u32>],first:impl Fn(usize)->u32,count:u32)->Vec<IndirectArgs>{
    spans.iter().enumerate().filter(|(_,r)|!r.is_empty()).map(|(k,r)|IndirectArgs{
        index_count:r.end-r.start,instance_count:count,first_index:r.start,base_vertex:0,first_instance:first(k)
    }).collect()
}
pub(super) struct RigIndirect{buffer:wgpu::Buffer,args:Vec<IndirectArgs>,last_count:u32,
    #[cfg(test)] used:std::sync::atomic::AtomicBool}
impl RigIndirect{
    pub(super) fn new(device:&wgpu::Device,spans:&[std::ops::Range<u32>],first:impl Fn(usize)->u32,count:u32,dynamic:bool,label:&str)->Option<Self>{
        use wgpu::{util::{DeviceExt,BufferInitDescriptor},BufferUsages};
        if !rig_indirect_enabled(device,label){return None;}
        let args=indirect_args(spans,first,count);
        if args.is_empty(){return None;}
        let usage=BufferUsages::INDIRECT|if dynamic{BufferUsages::COPY_DST}else{BufferUsages::empty()};
        let buffer=device.create_buffer_init(&BufferInitDescriptor{label:Some(label),contents:bytemuck::cast_slice(&args),usage});
        #[cfg(test)]println!("RIG_INDIRECT_ACTIVE {label} commands={} bytes={} dynamic={}",args.len(),args.len()*20,dynamic);
        Some(Self{buffer,args,last_count:count,#[cfg(test)] used:std::sync::atomic::AtomicBool::new(false)})
    }
    /// Forja's LOD populations may change; only the instance-count word
    /// varies. Equal counts need zero command-buffer uploads, while pose
    /// data still follows the existing upload every frame.
    pub(super) fn update_count(&mut self,queue:&wgpu::Queue,count:u32){
        if self.last_count==count{return;}
        for a in &mut self.args{a.instance_count=count;}
        queue.write_buffer(&self.buffer,0,bytemuck::cast_slice(&self.args));self.last_count=count;
    }
    pub(super) fn draw<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>){
        #[cfg(test)] if !self.used.swap(true,std::sync::atomic::Ordering::Relaxed){println!("RIG_INDIRECT_DRAW count={}",self.args.len());}
        pass.multi_draw_indexed_indirect(&self.buffer,0,self.args.len()as u32);
    }
}
#[test]
fn rig_indirect_exact_ranges_base_and_empty(){
    let spans=[0..5,5..5,5..14,14..16];let a=indirect_args(&spans,|k|k as u32*256,10);
    assert_eq!(a.len(),3);
    assert_eq!(a[0],IndirectArgs{index_count:5,instance_count:10,first_index:0,base_vertex:0,first_instance:0});
    assert_eq!(a[1],IndirectArgs{index_count:9,instance_count:10,first_index:5,base_vertex:0,first_instance:512});
    assert_eq!(a[2],IndirectArgs{index_count:2,instance_count:10,first_index:14,base_vertex:0,first_instance:768});
    assert_eq!(bytemuck::cast_slice::<_,u8>(&a).len(),60);
    println!("RIG_INDIRECT_ARGUMENTS_OK exact_order=1 empty_skip=1 stride20=1 first_instance=1");
}
