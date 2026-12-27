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
    #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
    packet: Vec<Instance>,
    #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
    packet_starts: [[u32;N];3],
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
                label: Some("Alazao scales"),
                size: Extent3d {
                    width: 512,
                    height: 512,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 10,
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
                    label: Some("Alazao mesh"),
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
            label: Some("Alazao"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Alazao instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = N * CAP * 3;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Alazao transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
            packet: Vec::new(),
            #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
            packet_starts:[[0;N];3],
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
    #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
    pub(in crate::render) fn upload_packet(&mut self, q: &Queue, f: &Frame) -> usize {
        self.counts = f.counts;

        self.packet.clear();
        self.packet_starts=[[0;N];3];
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
                self.packet_starts[l][k]=self.packet.len() as u32;
                self.packet.extend_from_slice(&f.items[start..start+count]);
            }
        }
        if !self.packet.is_empty(){q.write_buffer(&self.instances,0,bytemuck::cast_slice(&self.packet));}
        stats
    }
    #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
    pub(in crate::render) fn draw_packet<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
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
                let first = self.packet_starts[l][k];
                pass.draw_indexed(r.clone(), 0, first..first + count as u32);
            }
        }
    }
    #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
    pub(in crate::render) fn packet_validate(&self,f:&Frame)->(usize,usize,usize){
        let mut total=0;let mut writes=0;
        for (l,&count) in f.counts.iter().enumerate(){
            if count[0]==0{continue;}
            for k in 0..N{
                let count=count[k];
                if count==0{continue;}
                let start=(l*N+k)*CAP;
                assert_eq!(self.packet_starts[l][k] as usize,total);
                assert_eq!(bytemuck::cast_slice::<Instance,u8>(&self.packet[total..total+count]),bytemuck::cast_slice::<Instance,u8>(&f.items[start..start+count]));
                total+=count;writes+=1;
            }
        }
        assert_eq!(self.packet.len(),total);
        (writes,usize::from(total!=0),total*std::mem::size_of::<Instance>())
    }

}
fn atlas() -> Vec<u8> {
    let mut pixels = crate::texpack::decode_png(include_bytes!("atlas.png"))
        .ok()
        .filter(|p| p.width == 512 && p.height == 512)
        .map(|p| p.rgba)
        .unwrap_or_else(|| vec![255; 512 * 512 * 4]);
    // Build the full chain once so the hair pattern stays stable in motion.
    let mut base = 0;
    for level in 0..9 {
        let w = 512 >> level;
        for y in (0..w).step_by(2) {
            for x in (0..w).step_by(2) {
                for c in 0..4 {
                    let a = base + (y * w + x) * 4 + c;
                    let sum = [0, 4, w * 4, w * 4 + 4]
                        .iter()
                        .map(|&d| u16::from(pixels[a + d]))
                        .sum::<u16>();
                    pixels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        base += w * w * 4;
    }
    pixels
}
