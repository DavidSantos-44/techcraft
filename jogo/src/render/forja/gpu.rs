use super::Instance;
use super::*;
use wgpu::{util::DeviceExt, *};
struct Geometry {
    vertices: Buffer,
    indices: Buffer,
    index_format: IndexFormat,
    spans: Vec<std::ops::Range<u32>>,
    indirect: Option<super::super::carving::RigIndirect>,
}
pub(in crate::render) struct Renderer {
    geometry: [Geometry; 3],
    pipeline: RenderPipeline,
    instances: Buffer,
    counts: [usize; 3],
    atlas: BindGroup,
}
impl Renderer {
    pub(in crate::render) fn new(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        scene: &BindGroupLayout,
    ) -> Self {
        let tex = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Forja scales"),
                size: Extent3d {
                    width: 512,
                    height: 512,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            util::TextureDataOrder::LayerMajor,
            &atlas(),
        );
        let texture_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: false },
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let atlas = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &texture_layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&tex.create_view(&Default::default())),
            }],
        });
        let layout = &device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[scene, &texture_layout],
            push_constant_ranges: &[],
        });
        let meshes:[super::super::carving::Mesh;3]=std::array::from_fn(sculpt::build);
        let mut packed=super::super::carving::rig_packed_enabled().then(||{
            meshes.iter().map(|m|super::super::carving::pack_rig_vertices(&m.vertices)).collect::<Option<Vec<_>>>()
        }).flatten();
        let use_packed=packed.is_some();
        #[cfg(test)]if let Some(p)=&packed{for (m,v) in meshes.iter().zip(p){super::super::carving::assert_packed_rig_exact(&m.vertices,v);}}
        let mut meshes=meshes.into_iter();
        let geometry = std::array::from_fn(|i| {
            let mesh=meshes.next().unwrap();
            let create = |contents: &[u8], usage| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Forja mesh"),
                    contents,
                    usage,
                })
            };
            let (indices,index_format)=super::super::carving::rig_index_buffer(device,&mesh.indices,"forja mesh");
            let vertices=if let Some(all)=&mut packed{create(bytemuck::cast_slice(&all[i]),BufferUsages::VERTEX)}else{create(bytemuck::cast_slice(&mesh.vertices),BufferUsages::VERTEX)};
            #[cfg(test)]println!("RIG_VERTEX_STORAGE forja lod={i} vertices={} bytes={} reference_bytes={} mode={}",mesh.vertices.len(),mesh.vertices.len()*if use_packed{16}else{28},mesh.vertices.len()*28,if use_packed{"packed"}else{"reference"});
            let indirect=super::super::carving::RigIndirect::new(device,&mesh.spans,|k|((i*N+k)*CAP)as u32,0,true,"forja");
            Geometry {
                vertices,
                indices,index_format,
                spans: mesh.spans,
                indirect,
            }
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Forja"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let packed_attrs=vertex_attr_array![0=>Float32x3,2=>Uint32];
        let reference_attrs=vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32];
        let vertex_layout=if use_packed{VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::PackedVertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&packed_attrs}}
            else{VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&reference_attrs}};
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Forja instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:if use_packed{"body_packed"}else{"body"},compilation_options:Default::default(),buffers:&[
 vertex_layout,
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = N * CAP * 3;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Forja transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            counts: [0; 3],
            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        self.counts = f.counts;
        let mut stats = 0;
        for (l, &count) in f.counts.iter().enumerate() {
            if count == 0 {
                continue;
            }
            stats += self.geometry[l].spans.last().unwrap().end as usize * count;
            if let Some(cmd)=self.geometry[l].indirect.as_mut(){cmd.update_count(q,count as u32);}
            for k in 0..N {
                let start = (l * N + k) * CAP;
                q.write_buffer(
                    &self.instances,
                    (start * std::mem::size_of::<Instance>()) as u64,
                    bytemuck::cast_slice(&f.items[start..start + count]),
                );
            }
        }
        stats
    }
    pub(in crate::render) fn draw<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        for (l, &count) in self.counts.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let g = &self.geometry[l];
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.set_bind_group(1, &self.atlas, &[]);
            pass.set_vertex_buffer(0, g.vertices.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.set_index_buffer(g.indices.slice(..), g.index_format);
            if let Some(cmd)=&g.indirect{cmd.draw(pass);continue;}
            for (k, r) in g.spans.iter().enumerate() {
                if r.is_empty() {
                    continue;
                }
                let first = ((l * N + k) * CAP) as u32;
                pass.draw_indexed(r.clone(), 0, first..first + count as u32);
            }
        }
    }
}
fn atlas() -> Vec<u8> {
    let image =
        crate::texpack::decode_png(include_bytes!("atlas-golem-ferro.png")).expect("atlas Forja");
    assert_eq!((image.width, image.height), (512, 512));
    image.rgba
}
