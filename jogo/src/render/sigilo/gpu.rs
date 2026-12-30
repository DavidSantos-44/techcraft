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
    alpha: RenderPipeline,
    through: RenderPipeline,
    parts: Vec<Part>,
    staging: Vec<Instance>,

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
                label: Some("Sigilo scales"),
                size: Extent3d {
                    width: 256,
                    height: 1,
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
                    label: Some("Sigilo mesh"),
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
            label: Some("Sigilo"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let make = |depth_write_enabled, depth_compare, entry_point| {
            device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Sigilo instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point,compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:Some(BlendState::ALPHA_BLENDING),write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled,depth_compare,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None})
        };
        Self {
            geometry,
            pipeline: make(true, CompareFunction::Less, "skin"),
            alpha: make(false, CompareFunction::Less, "skin"),
            through: make(false, CompareFunction::Greater, "trace"),
            instances: device.create_buffer(&BufferDescriptor {
                label: Some("Sigilo"),
                size: 8192 * std::mem::size_of::<Instance>() as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            parts: vec![],
            staging: vec![],
            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        self.parts.clear();
        self.parts.extend(f.parts.iter().take(8192).copied());
        self.parts.sort_unstable_by(order);
        self.staging.clear();
        self.staging.extend(self.parts.iter().map(|p| p.data));
        if !self.staging.is_empty() {
            q.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.staging));
        }
        self.parts
            .iter()
            .map(|p| self.geometry[p.l].spans[p.k].len())
            .sum()
    }
    pub(in crate::render) fn draw<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        self.run(pass, bind, false)
    }
    pub(in crate::render) fn ghosts<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        self.run(pass, bind, true)
    }
    fn run<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup, ghost: bool) {
        let split = self.parts.partition_point(|p| p.k < 11);
        let (mut i, end) = if ghost {
            (split, self.parts.len())
        } else {
            (0, split)
        };
        if i == end {
            return;
        }
        pass.set_bind_group(0, bind, &[]);
        pass.set_bind_group(1, &self.atlas, &[]);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        let pipe = if ghost { &self.alpha } else { &self.pipeline };
        pass.set_pipeline(pipe);
        let mut level = 3;
        while i < end {
            let p = self.parts[i];
            let g = &self.geometry[p.l];
            if level != p.l {
                level = p.l;
                pass.set_vertex_buffer(0, g.vertices.slice(..));
                pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
            }
            let first = i;
            i += 1;
            while i < end
                && self.parts[i].k == p.k
                && self.parts[i].l == p.l
                && self.parts[i].data.style[3] == p.data.style[3]
            {
                i += 1;
            }
            if ghost && p.data.style[3] > 0. {
                pass.set_pipeline(&self.through);
                pass.draw_indexed(g.spans[p.k].clone(), 0, first as u32..i as u32);
                pass.set_pipeline(pipe);
            }
            pass.draw_indexed(g.spans[p.k].clone(), 0, first as u32..i as u32);
        }
    }
}
fn atlas() -> Vec<u8> {
    let mut colors = vec![0; 256 * 4];
    for (bytes, side, start, n) in [
        (include_bytes!("atlas-evoker.png").as_slice(), 10, 0, 87),
        (include_bytes!("atlas-vex.png").as_slice(), 8, 100, 55),
    ] {
        let p = crate::texpack::decode_png(bytes)
            .ok()
            .expect("atlas Sigilo");
        for i in 0..n {
            let x = (2 * (i % side) + 1) * 256 / side;
            let y = (2 * (i / side) + 1) * 256 / side;
            let src = (y * 512 + x) * 4;
            let dst = 4 * (start + i);
            colors[dst..dst + 4].copy_from_slice(&p.rgba[src..src + 4]);
        }
    }
    colors
}
