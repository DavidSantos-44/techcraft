use super::Instance;
use super::*;
use wgpu::{util::DeviceExt, *};
struct Geometry {
    vertices: Buffer,
    indices: Buffer,
    spans: Vec<std::ops::Range<u32>>,
    #[cfg(feature="qa-rig-part-clip")]
    clip_bounds:Vec<Option<super::super::rig_part_clip::Bounds>>,
}
pub(in crate::render) struct Renderer {
    geometry: [Geometry; 3],
    pipeline: RenderPipeline,
    instances: Buffer,
    #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
    packet: Vec<Instance>,
    #[cfg(any(all(test,feature="qa-rig-packet-upload"),feature="qa-rig-packet-runtime"))]
    packet_starts: [[u32;N];3],
    #[cfg(feature="qa-rig-part-clip")]
    clip_counts:[[usize;N];3],
    #[cfg(feature="qa-rig-part-clip")]
    clip_report:super::super::rig_part_clip::Report,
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
            #[cfg(feature="qa-rig-part-clip")]
            {let mut at=0u32;for span in &mesh.spans{assert_eq!(span.start,at);at=span.end;}assert_eq!(at as usize,mesh.indices.len());assert_eq!(mesh.spans.len(),N);}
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
                #[cfg(feature="qa-rig-part-clip")]
                clip_bounds:super::super::rig_part_clip::Bounds::from_mesh(&mesh,super::super::rig_part_clip::Rig::Alazao),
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
            #[cfg(feature="qa-rig-part-clip")]
            clip_counts:[[0;N];3],
            #[cfg(feature="qa-rig-part-clip")]
            clip_report:Default::default(),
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
    #[cfg(feature="qa-rig-part-clip")]
    pub(in crate::render) fn upload_clip(&mut self,q:&Queue,f:&Frame,m:&crate::math::Mat4,proof:bool)->usize{
        use super::super::rig_part_clip::{Instance as ClipInstance,Report};
        self.clip_report=Report::default();
        // Original cap and all optional part counts already finalized.
        // Sample from active GPU groups, not from mobs/tracks.
        let mut groups=[(0usize,0usize,0usize,0usize);N*3];let mut ng=0usize;let mut all=0usize;
        let mut original_indices=0usize;
        for(l,&count)in f.counts.iter().enumerate(){
            if count[0]==0{continue;}
            for k in 0..N{
                let count=count[k];
                if count==0{continue;}
                let start=(l*N+k)*CAP;groups[ng]=(l,k,start,count);ng+=1;
                all+=count;original_indices+=count*self.geometry[l].spans[k].len();
            }
        }
        let instance=|v:&Instance|ClipInstance{basis:v.basis,origin:v.origin,style:v.style};
        // Clipping is only an optimization, no penalty for missing a
        // useful scene. Keep sparse workloads on exact packed path.
        let mut sample_out=0;
        if all>=24{
            for i in 0..12{
                let mut at=all*(2*i+1)/24;
                for &(l,k,start,count) in &groups[..ng]{
                    if at<count{
                        if self.geometry[l].clip_bounds[k].as_ref().and_then(|b|b.reject(instance(&f.items[start+at]),m)).is_some(){sample_out+=1;}
                        break;
                    }
                    at-=count;
                }
            }
        }
        self.clip_report.source_instances=all;
        self.clip_report.source_indices=original_indices;
        if sample_out<3{
            let n=self.upload_packet(q,f);
            assert_eq!(n,original_indices,"original draw stats changed");
            if proof{let _=self.packet_validate(f);}
            self.clip_report.kept_instances=all;self.clip_report.kept_indices=n;return n;
        }
        self.clip_report.used_clip=true;
        self.counts=f.counts;
        self.packet.clear();self.packet_starts=[[0;N];3];self.clip_counts=[[0;N];3];
        for &(l,k,start,count)in &groups[..ng]{
            let first=self.packet.len();self.packet_starts[l][k]=first as u32;
            let bound=self.geometry[l].clip_bounds[k].as_ref();
            let mut expected=Vec::new(); // proof only; no allocations unless proof
            for idx in start..start+count{
                let v=&f.items[idx];let x=instance(v);
                let rejected=bound.and_then(|b|b.reject(x,m));
                if let Some(side)=rejected{
                    if proof{
                        assert!(bound.unwrap().prove_rejected(x,m,side),"outside-part independent oracle failed");
                        self.clip_report.checked_rejections+=1;
                    }
                    self.clip_report.rejected_instances+=1;continue;
                }
                if proof{expected.extend_from_slice(bytemuck::bytes_of(v));}
                self.packet.push(*v);
            }
            let kept=self.packet.len()-first;
            if proof{assert_eq!(expected,bytemuck::cast_slice::<Instance,u8>(&self.packet[first..first+kept]));}
            self.clip_counts[l][k]=kept;
            self.clip_report.kept_instances+=kept;
            self.clip_report.kept_indices+=kept*self.geometry[l].spans[k].len();
        }
        assert_eq!(self.clip_report.kept_instances+self.clip_report.rejected_instances,all);
        if !self.packet.is_empty(){q.write_buffer(&self.instances,0,bytemuck::cast_slice(&self.packet));}
        self.clip_report.kept_indices
    }
    #[cfg(feature="qa-rig-part-clip")]
    pub(in crate::render) fn clip_report(&self)->super::super::rig_part_clip::Report{self.clip_report}
    #[cfg(feature="qa-rig-part-clip")]
    pub(in crate::render) fn draw_clip<'a>(&'a self, pass: &mut RenderPass<'a>, bind: &'a BindGroup) {
        if !self.clip_report.used_clip{self.draw_packet(pass,bind);return;}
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
                let count=self.clip_counts[l][k];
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
