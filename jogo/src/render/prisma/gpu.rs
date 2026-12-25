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
        #[cfg(all(test,feature="qa-prisma-palette"))]
        let palette=std::env::var_os("ASTRA_PRISMA_ORIGINAL_PALETTE").is_none();
        #[cfg(all(not(test),feature="qa-prisma-palette"))]
        let palette=true;
        #[cfg(not(feature="qa-prisma-palette"))]
        let palette=false;
        Self::new_palette(device,queue,format,scene,palette)
    }
    pub(super) fn new_palette(device:&Device,queue:&Queue,format:TextureFormat,scene:&BindGroupLayout,palette:bool)->Self{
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
        let geometry = std::array::from_fn(|i| {
            let mesh = sculpt::build(i);
            let create = |contents: &[u8], usage| {
                device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("Prisma mesh"),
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
        let original=include_str!("skin.wgsl");
        #[cfg(feature="qa-prisma-palette")]
        let source=if palette{std::borrow::Cow::Owned(palette_shader(original).unwrap_or_else(||original.to_owned()))}
            else{std::borrow::Cow::Borrowed(original)};
        #[cfg(not(feature="qa-prisma-palette"))]
        let source={let _=palette;std::borrow::Cow::Borrowed(original)};
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Prisma"),
            source: ShaderSource::Wgsl(source),
        });
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
 label:Some("Prisma instances"),layout:Some(layout),
 vertex:VertexState{module:&shader,entry_point:"body",compilation_options:Default::default(),buffers:&[
 VertexBufferLayout{array_stride:std::mem::size_of::<super::super::carving::Vertex>()as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32]},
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

#[cfg(feature="qa-prisma-palette")]
fn palette_shader(original:&str)->Option<String>{
    // Preserve each original palette value and every dynamic material,
    // glow and grain decision. WGSL const-folding uses the same numerical
    // expression (not a hand-tuned RGB approximation); pixel equivalence
    // across all approved poses is required before any adoption.
    const COLORS:[&str;12]=["232329","9aa0a8","7e858e","8a8f96","c026ff","8e24aa","241a30","7b1fa2","eee3db","100d17","68284b","63288a"];
    if !original.contains("var c=0x232329u;")||!original.contains("var rgb=dye(c)*"){return None;}
    let mut out=original.to_owned();
    let mut decl=String::new();
    for c in COLORS{
        let value=u32::from_str_radix(c,16).ok()?;
        let key=format!("0x{c}u");
        if out.matches(&key).count()!=1{return None;}
        let name=format!("DYE_{c}");
        let r=(value>>16)&255;let g=(value>>8)&255;let b=value&255;
        decl+=&format!("const {name}:vec3f=pow(vec3f({r}.,{g}.,{b}.)/255.,vec3f(2.2));\n");
        out=out.replace(&key,&name);
    }
    out=out.replace("var rgb=dye(c)*","var rgb=c*");
    Some(decl+&out)
}
#[cfg(all(test,feature="qa-prisma-palette"))]
#[test]
fn prisma_palette_exact_dynamic_shape(){
    let original=include_str!("skin.wgsl");let changed=palette_shader(original).unwrap();
    assert_eq!(changed.matches("const DYE_").count(),12);assert_eq!(changed.matches("pow(").count(),13);
    assert!(changed.contains("default:{if h%113u==0u{c=DYE_63288a;}}"));
    assert!(changed.contains("var rgb=c*(light*(grain+relief)+glow*grain);"));
    assert!(!changed.contains("var rgb=dye(c)*"));
    assert!(palette_shader(&original.replace("0x232329u","0x123456u")).is_none());
    let m=wgpu::naga::front::wgsl::parse_str(&changed).expect("WGSL palette constants parse");
    wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::empty()).validate(&m).expect("WGSL palette constants validate");
    println!("PRISMA_PALETTE_EXACT_STRUCTURE colors=12 dynamic_hash_glow=preserved fallback=1 wgsl_valid=1 gpu_pixels_pending=1");
}
