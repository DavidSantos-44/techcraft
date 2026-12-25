use super::Instance;
use super::*;
use wgpu::{util::DeviceExt, *};
#[cfg(feature="qa-prisma-packed-normal")]
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct PackedVertex { pos:[f32;3],normal:[i8;4],material:u32 }
#[cfg(feature="qa-prisma-packed-normal")]
fn pack_vertices(vertices:&[super::super::carving::Vertex])->Option<Vec<PackedVertex>>{
    vertices.iter().map(|v|{
        if v.normal.iter().any(|n| !matches!(n.to_bits(),0|0x3f800000|0xbf800000)){return None;}
        Some(PackedVertex{pos:v.pos,normal:[(v.normal[0]*127.)as i8,(v.normal[1]*127.)as i8,(v.normal[2]*127.)as i8,0],material:v.material})
    }).collect()
}
struct Geometry {
    vertices: Buffer,
    indices: Buffer,
    spans: Vec<std::ops::Range<u32>>,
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
        #[cfg(all(test,feature="qa-prisma-packed-normal"))]
        let packed=std::env::var_os("ASTRA_PRISMA_VERTEX32").is_none();
        #[cfg(all(not(test),feature="qa-prisma-packed-normal"))]
        let packed=true;
        #[cfg(not(feature="qa-prisma-packed-normal"))]
        let packed=false;
        Self::new_packed(device,queue,format,scene,packed)
    }
    pub(super) fn new_packed(device:&Device,queue:&Queue,format:TextureFormat,scene:&BindGroupLayout,_packed:bool)->Self{
        let tex = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("Prisma scales"),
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
            &scales(),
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
        #[cfg(feature="qa-prisma-packed-normal")]
        let meshes:[super::super::carving::Mesh;3]=std::array::from_fn(sculpt::build);
        #[cfg(feature="qa-prisma-packed-normal")]
        let packed:Option<Vec<Vec<PackedVertex>>> = if _packed{meshes.iter().map(|m|pack_vertices(&m.vertices)).collect()}else{None};
        #[cfg(feature="qa-prisma-packed-normal")]
        let compact=packed.is_some();
        #[cfg(not(feature="qa-prisma-packed-normal"))]
        let compact=false;
        let geometry = std::array::from_fn(|i| {
            #[cfg(feature="qa-prisma-packed-normal")]
            let mesh=&meshes[i];
            #[cfg(not(feature="qa-prisma-packed-normal"))]
            let mesh = sculpt::build(i);
            let create = |contents: &[u8], usage| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Prisma mesh"),
                    contents,
                    usage,
                })
            };
            #[cfg(feature="qa-prisma-packed-normal")]
            let vertices=packed.as_ref().map_or_else(||create(bytemuck::cast_slice(&mesh.vertices),BufferUsages::VERTEX),
                |v|create(bytemuck::cast_slice(&v[i]),BufferUsages::VERTEX));
            #[cfg(not(feature="qa-prisma-packed-normal"))]
            let vertices=create(bytemuck::cast_slice(&mesh.vertices),BufferUsages::VERTEX);
            Geometry {
                vertices,
                indices: create(bytemuck::cast_slice(&mesh.indices), BufferUsages::INDEX),
                spans: mesh.spans.clone(),
            }
        });
        let original=include_str!("skin.wgsl");
        let shader_source=if compact{
            std::borrow::Cow::Owned(original.replace("@location(1) n:vec3f","@location(1) n4:vec4f").replace(" let basis=mat3x3f"," let n=n4.xyz;\n let basis=mat3x3f"))
        }else{std::borrow::Cow::Borrowed(original)};
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Prisma"),
            source: ShaderSource::Wgsl(shader_source),
        });
        const WIDE:[VertexAttribute;3]=vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32];
        const PACKED:[VertexAttribute;3]=vertex_attr_array![0=>Float32x3,1=>Snorm8x4,2=>Uint32];
        let vertex_layout=if compact{VertexBufferLayout{array_stride:20,step_mode:VertexStepMode::Vertex,attributes:&PACKED}}
            else{VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&WIDE}};
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Prisma instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 vertex_layout,
 VertexBufferLayout{array_stride:std::mem::size_of::<Instance>()as u64,step_mode:VertexStepMode::Instance,attributes:&vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]}]},
 fragment:Some(FragmentState{module:&shader,entry_point:"skin",compilation_options:Default::default(),targets:&[Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL})]}),
 primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
 depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
 multisample:Default::default(),multiview:None,cache:None});
        let cap = N;
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("Prisma transforms"),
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
        pass.set_index_buffer(g.indices.slice(..), IndexFormat::Uint32);
        for (k, r) in g.spans.iter().enumerate() {
            let i = k as u32;
            pass.draw_indexed(r.clone(), 0, i..i + 1);
        }
    }
}
// Staggered rows with a bright lip and recessed seams. Both periods divide 512.
fn scales() -> Vec<u8> {
    (0..512 * 512)
        .map(|i| {
            let y = i / 512;
            let x = (i % 512 + 16 * ((y / 16) % 2)) % 32;
            let curve = (x as f32 - 15.5).powi(2) * 0.026;
            let v = (y as f32 - curve).rem_euclid(16.);
            if v < 1.5 {
                50
            } else if v < 3. {
                238
            } else {
                (182. - v * 4.) as u8
            }
        })
        .collect()
}

#[cfg(all(test,feature="qa-prisma-packed-normal"))]
#[test]
fn prisma_packed_normal_exact_payload(){
    assert_eq!(std::mem::size_of::<PackedVertex>(),20);
    let mut v=sculpt::build(2).vertices[0];
    for invalid in [0.5,-0.0,f32::NAN,f32::INFINITY]{
        v.normal[0]=invalid;
        assert!(pack_vertices(&[v]).is_none());
    }
    assert!(include_str!("skin.wgsl").contains("@location(1) n:vec3f"));
    assert!(include_str!("skin.wgsl").contains(" let basis=mat3x3f"));
    for lod in 0..3{
        let m=sculpt::build(lod);let packed=pack_vertices(&m.vertices).unwrap();
        for (a,b) in m.vertices.iter().zip(&packed){
            assert_eq!(a.pos.map(f32::to_bits),b.pos.map(f32::to_bits));assert_eq!(a.material,b.material);
            assert_eq!(a.normal.map(f32::to_bits),std::array::from_fn(|k|((b.normal[k] as f32)/127.).to_bits()));
        }
        println!("PRISMA_PACKED_NORMAL_EXACT lod={lod} vertices={} bytes_before={} bytes_after={}",packed.len(),packed.len()*28,packed.len()*20);
    }
}
