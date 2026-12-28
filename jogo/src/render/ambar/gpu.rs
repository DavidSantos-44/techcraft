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
    translucent: RenderPipeline,
    order: Vec<(f32, usize, usize, u32)>,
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
        let tex = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Ambar scales"),
                size: Extent3d {
                    width: 256,
                    height: 256,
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
            &atlas(),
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
                    label: Some("Ambar mesh"),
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
            label: Some("Ambar"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let make = |fin: bool| {
            device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Ambar instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:fin.then_some(BlendState::ALPHA_BLENDING),write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:(!fin).then_some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:!fin,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None})
        };
        let cap = N * CAP * 3;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Ambar transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline: make(false),
            translucent: make(true),
            order: Vec::with_capacity(12 * CAP),
            instances,
            counts: [[0; N]; 3],

            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        self.counts = f.counts;
        self.order.clone_from(&f.order);
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));

        let mut stats = 0;
        for (l, &count) in f.counts.iter().enumerate() {
            if count.iter().all(|n| *n == 0) {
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
            if count.iter().all(|n| *n == 0) {
                continue;
            }
            let g = &self.geometry[l];
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.set_bind_group(1, &self.atlas, &[]);
            pass.set_vertex_buffer(0, g.vertices.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
            for (k, r) in g.spans.iter().take(12).enumerate() {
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
    pub(in crate::render) fn wings<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        if self.order.is_empty() {
            return;
        }
        pass.set_pipeline(&self.translucent);
        pass.set_bind_group(0, bind, &[]);
        pass.set_bind_group(1, &self.atlas, &[]);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        let mut current = 3;
        for &(_, l, k, idx) in &self.order {
            let g = &self.geometry[l];
            if current != l {
                pass.set_vertex_buffer(0, g.vertices.slice(..));
                pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
                current = l;
            }
            pass.draw_indexed(g.spans[k].clone(), 0, idx..idx + 1);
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
