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
    counts: [usize; 3],
    drops: [usize; 3],
    atlas: BindGroup,
}
impl Renderer {
    pub(in crate::render) fn new(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        scene: &BindGroupLayout,
    ) -> Self {
        Self::new_with_packing(device,queue,format,scene,cfg!(feature="qa-rig-brasa-trama-packed"))
    }
    pub(in crate::render) fn new_with_packing(device:&Device,queue:&Queue,format:TextureFormat,scene:&BindGroupLayout,request_packed:bool)->Self{
        let tex = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Trama scales"),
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
        let packed=request_packed.then(||meshes.iter().map(|m|super::super::carving::pack_rig_vertices(&m.vertices)).collect::<Option<Vec<_>>>()).flatten();
        let use_packed=packed.is_some();
        #[cfg(test)]if let Some(p)=&packed{for(m,v)in meshes.iter().zip(p){super::super::carving::assert_packed_rig_exact(&m.vertices,v);}}
        #[cfg(test)]assert_eq!(request_packed,use_packed,"packed representation unavailable");
        let mut meshes=meshes.into_iter();
        let geometry = std::array::from_fn(|i| {
            let mesh=meshes.next().unwrap();
            let create = |contents: &[u8], usage| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Trama mesh"),
                    contents,
                    usage,
                })
            };
            let vertices=if let Some(p)=&packed{create(bytemuck::cast_slice(&p[i]),BufferUsages::VERTEX)}else{create(bytemuck::cast_slice(&mesh.vertices),BufferUsages::VERTEX)};
            #[cfg(test)]println!("PACKED_BODY_STORAGE trama lod={i} vertices={} bytes={} packed={use_packed}",mesh.vertices.len(),mesh.vertices.len()*if use_packed{16}else{28});
            Geometry {
                vertices,
                indices: create(bytemuck::cast_slice(&mesh.indices), BufferUsages::INDEX),
                spans: mesh.spans,
            }
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Trama"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let packed_attrs=vertex_attr_array![0=>Float32x3,2=>Uint32];
        let wide_attrs=vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32];
        let vertex_layout=if use_packed{VertexBufferLayout{array_stride:16,step_mode:VertexStepMode::Vertex,attributes:&packed_attrs}}
           else{VertexBufferLayout{array_stride:28,step_mode:VertexStepMode::Vertex,attributes:&wide_attrs}};
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Trama instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:if use_packed{"body_packed"}else{"body"},compilation_options:Default::default(),buffers:&[
 vertex_layout,
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = N * CAP * 3;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Trama transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            counts: [0; 3],
            drops: [0; 3],
            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        self.counts = f.counts;
        self.drops = f.drops;
        let mut stats = 0;
        for (l, &count) in f.counts.iter().enumerate() {
            if count == 0 {
                continue;
            }
            for k in 0..N {
                let count = if k == 21 { f.drops[l] } else { count };
                if count == 0 {
                    continue;
                }
                stats += self.geometry[l].spans[k].len() * count;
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
            pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
            for (k, r) in g.spans.iter().enumerate() {
                let count = if k == 21 { self.drops[l] } else { count };
                if count == 0 {
                    continue;
                }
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
    let mut tile = Vec::with_capacity(512 * 512 * 4);
    for y in 0..512u32 {
        for x in 0..512u32 {
            let hash = |n: u32| {
                let h = (x / n + 521 * (y / n)).wrapping_mul(2654435761);
                ((h ^ (h >> 17)).wrapping_mul(2246822519) >> 24) as u8
            };
            let c = 147 + hash(16) / 5 + hash(4) / 7 + hash(1) / 13;
            tile.extend([c, c.saturating_add(6), c, 255]);
        }
    }
    tile
}
