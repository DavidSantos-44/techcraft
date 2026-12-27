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
    pipeline: [RenderPipeline; 3],
    instances: Buffer,
    cores: [std::ops::Range<u32>; 3],
    layers: Vec<Layer>,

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
                label: Some("Gel scales"),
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
                    label: Some("Gel mesh"),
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
            label: Some("Gel"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let pipeline = std::array::from_fn(|idx| {
            device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Gel instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:(idx!=0).then_some(BlendState::ALPHA_BLENDING),write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(if idx==1{Face::Front}else{Face::Back}),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:idx==0,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None})
        });
        let cap = SLOTS;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Gel transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            cores: std::array::from_fn(|_| 0..0),
            layers: Vec::with_capacity(CAP * 2),

            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        let mut offset = f.items.len();
        for (range, list) in self.cores.iter_mut().zip(&f.cores) {
            *range = offset as u32..(offset + list.len()) as u32;
            if !list.is_empty() {
                q.write_buffer(
                    &self.instances,
                    (offset * std::mem::size_of::<Instance>()) as u64,
                    bytemuck::cast_slice(list),
                );
            }
            offset += list.len();
        }
        self.layers.clear();
        self.layers.extend_from_slice(&f.layers);
        self.layers
            .sort_unstable_by(|a, b| b.dist.total_cmp(&a.dist).then(a.first.cmp(&b.first)));
        if !f.items.is_empty() {
            q.write_buffer(&self.instances, 0, bytemuck::cast_slice(&f.items));
        }
        self.layers
            .iter()
            .map(|d| {
                let r = &self.geometry[d.l].spans;
                let skin = if d.burst {
                    0
                } else {
                    r[0].len() + 2 * (r[1].len() + r[2].len())
                };
                skin + r[3].len() * d.n as usize
            })
            .sum()
    }
    fn bind<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup, l: usize) {
        let g = &self.geometry[l];
        pass.set_bind_group(0, bind, &[]);
        pass.set_bind_group(1, &self.atlas, &[]);
        pass.set_vertex_buffer(0, g.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
    }
    pub(in crate::render) fn opaque<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        if self.layers.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline[0]);
        for l in 0..3 {
            if self.cores[l].is_empty() {
                continue;
            }
            self.bind(pass, bind, l);
            pass.draw_indexed(self.geometry[l].spans[0].clone(), 0, self.cores[l].clone());
        }
    }
    pub(in crate::render) fn transparent<'a>(
        &'a self,
        pass: &mut RenderPass<'a>,
        bind: &'a BindGroup,
    ) {
        for d in &self.layers {
            let r = &self.geometry[d.l].spans;
            let i = d.first;
            self.bind(pass, bind, d.l);
            if d.burst {
                pass.set_pipeline(&self.pipeline[2]);
                pass.draw_indexed(r[3].clone(), 0, d.first..d.first + d.n);
                continue;
            }
            // Outside back, cavity back, bubbles, cavity front, outside front.
            pass.set_pipeline(&self.pipeline[1]);
            pass.draw_indexed(r[1].clone(), 0, i..i + 1);
            if d.l != 2 {
                pass.draw_indexed(r[2].clone(), 0, i..i + 1);
            }
            pass.set_pipeline(&self.pipeline[2]);
            if d.n > 0 {
                pass.draw_indexed(r[3].clone(), 0, i + 1..i + 1 + d.n);
            }
            if d.l != 2 {
                pass.draw_indexed(r[2].clone(), 0, i..i + 1);
            }
            pass.draw_indexed(r[1].clone(), 0, i..i + 1);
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
