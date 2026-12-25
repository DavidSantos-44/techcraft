use super::Instance;
use super::*;
use wgpu::{util::DeviceExt, *};
struct Geometry {
    vertices: Buffer,
    indices: Buffer,
    index_format: IndexFormat,
    spans: Vec<std::ops::Range<u32>>,
}
pub(in crate::render) struct Renderer {
    #[cfg(test)]
    pub(super) reverse: bool,
    geometry: [Geometry; 3],
    pipeline: RenderPipeline,
    instances: Buffer,
    packed: Vec<Instance>,
    ranges: [std::ops::Range<u32>; PARTS * 3],
}
#[cfg(feature="qa-linho-index16")]
fn narrow_indices(indices: &[u32]) -> Option<Vec<u16>> {
    if indices.iter().any(|&i| i > u16::MAX as u32) { return None; }
    Some(indices.iter().map(|&i| i as u16).collect())
}
impl Renderer {
    pub(in crate::render) fn new(
        device: &Device,
        format: TextureFormat,
        layout: &PipelineLayout,
    ) -> Self {
        #[cfg(feature="qa-linho-index16")]
        {
            #[cfg(test)]
            if std::env::var_os("ASTRA_INDEX32").is_some() {
                return Self::new_indexed(device,format,layout,false);
            }
            return Self::new_indexed(device,format,layout,true);
        }
        #[cfg(not(feature="qa-linho-index16"))]
        Self::new_indexed(device,format,layout,false)
    }
    pub(super) fn new_indexed(device:&Device,format:TextureFormat,layout:&PipelineLayout,_narrow:bool)->Self{
        let geometry = std::array::from_fn(|i| {
            let mesh = sculpt::build(i);
            let create = |contents: &[u8], usage| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Linho mesh"),
                    contents,
                    usage,
                })
            };
            #[cfg(feature="qa-linho-index16")]
            let packed = _narrow.then(||narrow_indices(&mesh.indices)).flatten();
            #[cfg(feature="qa-linho-index16")]
            let (indices,index_format) = packed.as_ref().map_or_else(
                || (create(bytemuck::cast_slice(&mesh.indices), BufferUsages::INDEX),IndexFormat::Uint32),
                |p| (create(bytemuck::cast_slice(p), BufferUsages::INDEX),IndexFormat::Uint16));
            #[cfg(not(feature="qa-linho-index16"))]
            let (indices,index_format) = (create(bytemuck::cast_slice(&mesh.indices),BufferUsages::INDEX),IndexFormat::Uint32);
            Geometry {
                vertices: create(bytemuck::cast_slice(&mesh.vertices), BufferUsages::VERTEX),
                indices,
                index_format,
                spans: mesh.spans,
            }
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Linho"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Linho instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = CAP * (PARTS + 5);
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Linho transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            #[cfg(test)]
            reverse: false,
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
                let (l, b) = (i / PARTS, i % PARTS);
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
            if self.ranges[l * PARTS].is_empty() {
                continue;
            }
            pass.set_vertex_buffer(0, g.vertices.slice(..));
            pass.set_index_buffer(g.indices.slice(..), g.index_format);
            for i in 0..g.spans.len() {
                #[cfg(test)]
                let i = if self.reverse {
                    g.spans.len() - 1 - i
                } else {
                    i
                };
                let r = &g.spans[i];
                let range = self.ranges[l * PARTS + i].clone();
                if !range.is_empty() {
                    pass.draw_indexed(r.clone(), 0, range);
                }
            }
        }
    }
}


#[cfg(all(test,feature="qa-linho-index16"))]
#[test]
fn linho_index_width_exact_triangles_and_spans() {
    assert_eq!(narrow_indices(&[0,65535]),Some(vec![0,65535]));
    assert!(narrow_indices(&[0,65536]).is_none());
    for lod in 0..3 {
        let mesh=sculpt::build(lod);
        let p=narrow_indices(&mesh.indices).expect("approved mesh index fits");
        assert!(p.iter().copied().map(u32::from).eq(mesh.indices.iter().copied()));
        assert!(mesh.indices.iter().all(|&x| (x as usize)<mesh.vertices.len()));
        assert_eq!(mesh.spans.first().unwrap().start,0);
        assert_eq!(mesh.spans.last().unwrap().end as usize,p.len());
        for span in &mesh.spans {
            assert_eq!(span.len()%3,0);
            assert!(p[span.start as usize..span.end as usize].iter().copied().map(u32::from)
                .eq(mesh.indices[span.start as usize..span.end as usize].iter().copied()));
        }
        println!("LINHO_INDEX_EXACT lod={} vertices={} indices={} bytes32={} bytes16={}",lod,mesh.vertices.len(),p.len(),p.len()*4,p.len()*2);
    }
}
