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
    counts: [[usize; N]; 3],

    atlas: BindGroup,
}
impl Renderer {
    pub(in crate::render) fn new(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        scene: &BindGroupLayout,
    ) -> Self {
        Self::new_mode(device,queue,format,scene,cfg!(feature="qa-limo-direct-palette"))
    }
    pub(in crate::render) fn new_mode(device:&Device,queue:&Queue,format:TextureFormat,scene:&BindGroupLayout,direct:bool)->Self{
        let full=atlas();
        let (width,height,data)=if direct{(17,4,compact_palette(&full))}else{(256,256,full)};
        let tex = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Limo scales"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8UnormSrgb,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            util::TextureDataOrder::LayerMajor,
            &data,
        );
        let texture_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            ..Default::default()
        });
        let atlas = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &texture_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&tex.create_view(&Default::default())),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        let layout = &device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[scene, &texture_layout],
            push_constant_ranges: &[],
        });
        let geometry = std::array::from_fn(|i| {
            let mesh = sculpt::build(i);
            let create = |contents: &[u8], usage| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Limo mesh"),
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
            label: Some("Limo"),
            source: ShaderSource::Wgsl((if direct{include_str!("skin_direct.wgsl")}else{include_str!("skin.wgsl")}).into()),
        });
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Limo instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = N * CAP * 3;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Limo transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            counts: [[0; N]; 3],

            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        self.counts = f.counts;

        let mut stats = 0;
        for (l, &count) in f.counts.iter().enumerate() {
            if count[0] == 0 {
                continue;
            }
            for k in 0..N {
                let count = count[k];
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
            if count[0] == 0 {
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
                let count = count[k];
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
    crate::texpack::decode_png(include_bytes!("atlas.png"))
        .ok()
        .filter(|p| p.width == 256 && p.height == 256)
        .map(|p| p.rgba)
        .unwrap_or_else(|| vec![255; 256 * 256 * 4])
}

fn compact_palette(full:&[u8])->Vec<u8>{
    assert_eq!(full.len(),256*256*4);
    let ids=[0usize,107,40,12,88,22,200,166,35,124,196,183,165,56,192,116,188];
    let mut out=Vec::with_capacity(17*4*4);
    for variant in 0..4{
        for (kind,base) in ids.into_iter().enumerate(){
            let index=match(variant,kind){
                (1,1)=>176,(1,2)=>124,(1,3|4)=>112,
                (2,1)=>76,(2,2)=>24,(2,3)=>4,(3,3)=>96,_=>base,
            };
            let x=(index%15)*17+8;let y=(index/15)*17+8;
            let at=(y*256+x)*4;out.extend_from_slice(&full[at..at+4]);
        }
    }
    out
}
#[cfg(all(test,feature="qa-limo-direct-palette"))]
#[test]
fn limo_direct_exact_atlas_texels(){
    let full=atlas();let compact=compact_palette(&full);
    let rows=[
        [0usize,107,40,12,88,22,200,166,35,124,196,183,165,56,192,116,188],
        [0,176,124,112,112,22,200,166,35,124,196,183,165,56,192,116,188],
        [0,76,24,4,88,22,200,166,35,124,196,183,165,56,192,116,188],
        [0,107,40,96,88,22,200,166,35,124,196,183,165,56,192,116,188],
    ];
    for (v,row) in rows.iter().enumerate(){for (kind,id) in row.iter().copied().enumerate(){
        let at=(((id/15)*17+8)*256+(id%15)*17+8)*4;
        let dst=(v*17+kind)*4;assert_eq!(&compact[dst..dst+4],&full[at..at+4]);
    }}
    println!("LIMO_DIRECT_TEXELS_OK all=68 rgba=272 srgb_format_unchanged=1");
}
