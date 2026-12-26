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
    level: Option<usize>,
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
                label: Some("Ocaso scales"),
                size: Extent3d {
                    width: 512,
                    height: 512,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::R8Unorm,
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
                    label: Some("Ocaso mesh"),
                    contents,
                    usage,
                })
            };
            let (indices,index_format)=super::super::carving::rig_index_buffer(device,&mesh.indices,"ocaso mesh");
            let vertices=if let Some(all)=&mut packed{create(bytemuck::cast_slice(&all[i]),BufferUsages::VERTEX)}else{create(bytemuck::cast_slice(&mesh.vertices),BufferUsages::VERTEX)};
            #[cfg(test)]println!("RIG_VERTEX_STORAGE ocaso lod={i} vertices={} bytes={} reference_bytes={} mode={}",mesh.vertices.len(),mesh.vertices.len()*if use_packed{16}else{28},mesh.vertices.len()*28,if use_packed{"packed"}else{"reference"});
            let indirect=super::super::carving::RigIndirect::new(device,&mesh.spans,|k|k as u32,1,false,"ocaso");
            Geometry {
                vertices,
                indices,index_format,
                spans: mesh.spans,
                indirect,
            }
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Ocaso"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let packed_attrs=vertex_attr_array![0=>Float32x3,2=>Uint32];
        let reference_attrs=vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32];
        let vertex_layout=if use_packed{VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::PackedVertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&packed_attrs}}
            else{VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&reference_attrs}};
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Ocaso instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:if use_packed{"body_packed"}else{"body"},compilation_options:Default::default(),buffers:&[
 vertex_layout,
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = N;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Ocaso transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            level: None,
            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        self.level = f.active.then_some(f.level);
        if !f.active {
            return 0;
        }
        q.write_buffer(&self.instances, 0, bytemuck::cast_slice(&f.instances));
        self.geometry[f.level].spans.last().unwrap().end as usize
    }
    pub(in crate::render) fn draw<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        let Some(l) = self.level else { return };
        let g = &self.geometry[l];
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.set_bind_group(1, &self.atlas, &[]);
        pass.set_vertex_buffer(0, g.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(g.indices.slice(..), g.index_format);
        if let Some(cmd)=&g.indirect{cmd.draw(pass);return;}
        for (k, r) in g.spans.iter().enumerate() {
            let i = k as u32;
            pass.draw_indexed(r.clone(), 0, i..i + 1);
        }
    }
}
// Optional local grayscale tile. Invalid data always falls back to seeded charcoal.
fn local_tile(path: &std::path::Path) -> Option<Vec<u8>> {
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > 2097152 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    if data.get(16..24)? != [0, 0, 2, 0, 0, 0, 2, 0] {
        return None;
    }
    let image = crate::texpack::decode_png(&data).ok()?;
    if (image.width, image.height) != (512, 512) {
        return None;
    }
    Some(image.rgba.chunks_exact(4).map(|p| p[0]).collect())
}
fn atlas() -> Vec<u8> {
    if let Some(tile) = std::env::current_exe()
        .ok()
        .and_then(|p| local_tile(&p.with_file_name("atlas-wither.png")))
    {
        return tile;
    }
    charcoal()
}
fn charcoal() -> Vec<u8> {
    let mut seed = 0xe186a921u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut image: Vec<u8> = (0..512 * 512)
        .map(|i| {
            let x = i % 512;
            let y = i / 512;
            let patch = if x % 16 < 5 && y % 16 < 5 { 35 } else { 0 };
            (196 + next() % 57 - patch) as u8
        })
        .collect();
    for _ in 0..74 {
        let (mut x, mut y) = (next() as f32 % 512., next() as f32 % 512.);
        let mut a = next() as f32 % 6.28;
        for _ in 0..24 + next() % 85 {
            let idx = ((y as i32 & 511) * 512 + (x as i32 & 511)) as usize;
            image[idx] = (50 + next() % 89) as u8;
            a += (next() % 100) as f32 * 0.009 - 0.45;
            x += a.sin();
            y += a.cos();
        }
    }
    image
}
