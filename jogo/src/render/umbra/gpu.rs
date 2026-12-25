use super::Instance;
use super::*;
use wgpu::{util::DeviceExt, *};
struct Geometry {
    vertices: Buffer,
    indices: Buffer,
    spans: Vec<std::ops::Range<u32>>,
}
pub(in crate::render) struct Renderer {
    geometry: [Geometry; 3],
    pipeline: RenderPipeline,
    instances: Buffer,
    packed: Vec<Instance>,
    ranges: [std::ops::Range<u32>; DUST + 1],
}
impl Renderer {
    pub(in crate::render) fn new(
        device: &Device,
        format: TextureFormat,
        layout: &PipelineLayout,
    ) -> Self {
        let geometry = std::array::from_fn(|i| {
            let mut mesh = sculpt::Mesh::build(i);
            if i == 2 {
                let a = mesh.indices.len() as u32;
                mesh.block(Vec3::ZERO, V(16., 16., 16.), 11);
                mesh.spans.push(a..mesh.indices.len() as u32);
            }
            mesh.compact_vertices();
            let create = |contents: &[u8], usage| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Umbra mesh"),
                    contents,
                    usage,
                })
            };
            Geometry {
                vertices: create(bytemuck::cast_slice(&mesh.vertices), BufferUsages::VERTEX),
                indices: create(bytemuck::cast_slice(&mesh.indices), BufferUsages::INDEX),
                spans: mesh.spans,
            }
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Umbra"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Umbra instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<sculpt::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = CAP * DUST + MAX_DUST;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Umbra transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            packed: Vec::with_capacity(cap),
            ranges: std::array::from_fn(|_| 0..0),
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, frame: &Frame) -> usize {
        self.packed.clear();
        let mut n = 0;
        for (i, g) in frame.groups.iter().enumerate() {
            let a = self.packed.len() as u32;
            self.packed.extend_from_slice(g);
            self.ranges[i] = a..self.packed.len() as u32;
            if !g.is_empty() {
                let (l, b) = if i == DUST {
                    (2, PARTS)
                } else {
                    (i / PARTS, i % PARTS)
                };
                n += self.geometry[l].spans[b].len() * g.len();
            }
        }
        if !self.packed.is_empty() {
            q.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.packed));
        }
        n
    }
    pub(in crate::render) fn draw<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        if self.packed.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for (l, g) in self.geometry.iter().enumerate() {
            if self.ranges[l * PARTS].is_empty() && (l != 2 || self.ranges[DUST].is_empty()) {
                continue;
            }
            pass.set_vertex_buffer(0, g.vertices.slice(..));
            pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
            for (i, r) in g.spans.iter().enumerate() {
                let range = self.ranges[l * PARTS + i].clone();
                if !range.is_empty() {
                    pass.draw_indexed(r.clone(), 0, range);
                }
            }
        }
    }
}
