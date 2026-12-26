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
    geometry: [Geometry; 3],
    pipeline: RenderPipeline,
    instances: Buffer,
    counts: [[usize; N]; 3],
    packed: bool,
    packed_items: Vec<Instance>,
    offsets: [[u32; N]; 3],

    atlas: BindGroup,
}
impl Renderer {
    pub(in crate::render) fn new(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        scene: &BindGroupLayout,
    ) -> Self {
        Self::new_mode(device,queue,format,scene,cfg!(feature="qa-marfim-packed-gpu"))
    }
    pub(in crate::render) fn new_mode(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        scene: &BindGroupLayout,
        packed: bool,
    ) -> Self {
        let tex = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Marfim scales"),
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
                    label: Some("Marfim mesh"),
                    contents,
                    usage,
                })
            };
            let (indices,index_format)=if packed&&mesh.indices.iter().all(|&i|i<=u16::MAX as u32){
                let narrow:Vec<u16>=mesh.indices.iter().map(|&i|i as u16).collect();
                (create(bytemuck::cast_slice(&narrow),BufferUsages::INDEX),IndexFormat::Uint16)
            }else{
                (create(bytemuck::cast_slice(&mesh.indices),BufferUsages::INDEX),IndexFormat::Uint32)
            };
            Geometry {
                vertices: create(bytemuck::cast_slice(&mesh.vertices), BufferUsages::VERTEX),
                indices,index_format,
                spans: mesh.spans,
            }
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Marfim"),
            source: ShaderSource::Wgsl(include_str!("skin.wgsl").into()),
        });
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Marfim instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = N * CAP * 3;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Marfim transforms"),
            size: (cap * std::mem::size_of::<Instance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            geometry,
            pipeline,
            instances,
            counts: [[0; N]; 3],
            packed,
            packed_items: if packed{Vec::with_capacity(cap)}else{Vec::new()},
            offsets:[[0;N];3],

            atlas,
        }
    }
    pub(in crate::render) fn upload(&mut self, q: &Queue, f: &Frame) -> usize {
        self.counts = f.counts;
        if self.packed{
            pack_frame(f,&mut self.packed_items,&mut self.offsets);
            if !self.packed_items.is_empty(){q.write_buffer(&self.instances,0,bytemuck::cast_slice(&self.packed_items));}
            let mut stats=0;
            for (l,counts) in f.counts.iter().enumerate(){
                if counts[0]==0{continue;}
                for k in 0..N{stats+=self.geometry[l].spans[k].len()*counts[k];}
            }
            return stats;
        }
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
            pass.set_index_buffer(g.indices.slice(..), g.index_format);
            for (k, r) in g.spans.iter().enumerate() {
                let count = count[k];
                if count == 0 {
                    continue;
                }
                if r.is_empty() {
                    continue;
                }
                let first = if self.packed{self.offsets[l][k]}else{((l * N + k) * CAP) as u32};
                pass.draw_indexed(r.clone(), 0, first..first + count as u32);
            }
        }
    }
}
/// Compact only active ranges, retaining part/LOD and per-part order.
/// No pose, visibility, LOD, shader or geometry changes.
fn pack_frame(f:&Frame,items:&mut Vec<Instance>,offsets:&mut [[u32;N];3]){
    items.clear();*offsets=[[0;N];3];
    for (l,counts) in f.counts.iter().enumerate(){
        if counts[0]==0{continue;}
        for k in 0..N{
            let n=counts[k];if n==0{continue;}
            let start=(l*N+k)*CAP;
            offsets[l][k]=items.len() as u32;
            items.extend_from_slice(&f.items[start..start+n]);
        }
    }
}
#[cfg(test)]
#[test]
fn marfim_compact_exact_bytes_and_u16_witness(){
    let mut f=Frame::default();
    for l in 0..3{
        for v in 0..4{
            for i in 0..(v+1){
                assert!(f.pack(l,Vec3::new(i as f32,l as f32,v as f32),0.3,
                    Motion{v,armor:if v==2{[2;4]}else{[0;4]},shorn:v==3,time:i as f32,aim:0.8,draw:0.7,..Default::default()},[1.,0.]));
            }
        }
    }
    let mut items=Vec::with_capacity(3*N*CAP);let mut offsets=[[0;N];3];
    pack_frame(&f,&mut items,&mut offsets);
    let mut next=0;
    for l in 0..3{
        let mesh=sculpt::build(l);
        let max=mesh.indices.iter().copied().max().unwrap();
        assert!(max<=u16::MAX as u32&&(max as usize)<mesh.vertices.len());
        let narrow:Vec<u16>=mesh.indices.iter().map(|&i|i as u16).collect();
        assert!(narrow.iter().zip(&mesh.indices).all(|(&i,&j)|u32::from(i)==j));
        for k in 0..N{
            let n=f.counts[l][k];if n==0{continue;}
            assert_eq!(offsets[l][k] as usize,next);
            let start=(l*N+k)*CAP;
            assert_eq!(bytemuck::cast_slice::<_,u8>(&items[next..next+n]),bytemuck::cast_slice::<_,u8>(&f.items[start..start+n]));
            next+=n;
        }
    }
    assert_eq!(items.len(),next);
    f.clear();pack_frame(&f,&mut items,&mut offsets);assert!(items.is_empty());assert_eq!(offsets,[[0;N];3]);
    println!("MARFIM_PACKED_BYTES_OK exact_indices3=1 exact_active_transform_bytes=1 order_unchanged=1 empty_clear=1");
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
