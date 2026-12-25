//! Opt-in entity-only pipeline. No new render pass/draw or vertex sorting.
//! Shared world shader semantics, same atlas sampler and shadow bindings.
use super::*;
use crate::texpack::Image;

pub(super) struct EntityAtlasPipeline{
    pub(super) pipeline:wgpu::RenderPipeline,
    pub(super) bind_group:wgpu::BindGroup,
    layout:wgpu::BindGroupLayout,
    view:wgpu::TextureView,
}
impl EntityAtlasPipeline{
    pub(super) fn new(device:&wgpu::Device,queue:&wgpu::Queue,format:wgpu::TextureFormat,images:&[Image],
        uniforms:&wgpu::Buffer,atlas:&wgpu::TextureView,sampler:&wgpu::Sampler,
        shadow:&wgpu::TextureView,shadow_sampler:&wgpu::Sampler)->Result<Self,String>{
        let limits=device.limits();
        if images.len()!=162||images.iter().any(|i|i.width!=64||i.height!=64||i.rgba.len()!=64*64*4){
            return Err("catálogo local de 162 folhas de lobo incompleto".into());
        }
        if limits.max_texture_array_layers<162||limits.max_sampled_textures_per_shader_stage<3||limits.max_bindings_per_bind_group<6{
            return Err("limite da GPU insuficiente para atlas separado de lobos".into());
        }
        let texture=device.create_texture(&wgpu::TextureDescriptor{
            label:Some("QA wolf entity atlas"),size:wgpu::Extent3d{width:64,height:64,depth_or_array_layers:162},
            mip_level_count:crate::texture::MIP_LEVELS,sample_count:1,dimension:wgpu::TextureDimension::D2,
            format:wgpu::TextureFormat::Rgba8UnormSrgb,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[],
        });
        let data=images.iter().flat_map(|i|i.rgba.iter().copied()).collect::<Vec<_>>();
        let mut scratch=crate::texture::MipScratch::new();
        for tile in 0..162u16{
            scratch.visit(&data,tile,|level,side,pixels|{
                queue.write_texture(wgpu::ImageCopyTexture{texture:&texture,mip_level:level,
                    origin:wgpu::Origin3d{x:0,y:0,z:tile as u32},aspect:wgpu::TextureAspect::All},
                    pixels,wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(side*4),rows_per_image:Some(side)},
                    wgpu::Extent3d{width:side,height:side,depth_or_array_layers:1});
            });
        }
        let view=texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),..Default::default()});
        let entries=[
            wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
            wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,
                ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:2,visibility:wgpu::ShaderStages::FRAGMENT,
                ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
            wgpu::BindGroupLayoutEntry{binding:3,visibility:wgpu::ShaderStages::FRAGMENT,
                ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Depth,view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:4,visibility:wgpu::ShaderStages::FRAGMENT,
                ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),count:None},
            wgpu::BindGroupLayoutEntry{binding:5,visibility:wgpu::ShaderStages::FRAGMENT,
                ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},count:None},
        ];
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("QA entity only"),entries:&entries});
        let bind_group=bind(device,&layout,uniforms,atlas,sampler,shadow,shadow_sampler,&view);
        let pipeline_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("QA entity-only shader"),
            source:wgpu::ShaderSource::Wgsl(crate::shaders::entity_atlas_shader().into())});
        let pipeline=make_pipeline(device,format,&pipeline_layout,&module,wgpu::BlendState::REPLACE,true,Some(wgpu::Face::Back));
        Ok(Self{pipeline,bind_group,layout,view})
    }
    pub(super) fn rebind(&mut self,device:&wgpu::Device,uniforms:&wgpu::Buffer,atlas:&wgpu::TextureView,sampler:&wgpu::Sampler,
        shadow:&wgpu::TextureView,shadow_sampler:&wgpu::Sampler){
        self.bind_group=bind(device,&self.layout,uniforms,atlas,sampler,shadow,shadow_sampler,&self.view);
    }
}
fn bind(device:&wgpu::Device,layout:&wgpu::BindGroupLayout,uniforms:&wgpu::Buffer,atlas:&wgpu::TextureView,
    sampler:&wgpu::Sampler,shadow:&wgpu::TextureView,shadow_sampler:&wgpu::Sampler,entity:&wgpu::TextureView)->wgpu::BindGroup{
    device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("QA entity-only bind"),layout,entries:&[
        wgpu::BindGroupEntry{binding:0,resource:uniforms.as_entire_binding()},
        wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(atlas)},
        wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::Sampler(sampler)},
        wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::TextureView(shadow)},
        wgpu::BindGroupEntry{binding:4,resource:wgpu::BindingResource::Sampler(shadow_sampler)},
        wgpu::BindGroupEntry{binding:5,resource:wgpu::BindingResource::TextureView(entity)},
    ]})
}
/// Same state as world opaque pipeline (existing App draw of entities).
fn make_pipeline(device:&wgpu::Device,format:wgpu::TextureFormat,layout:&wgpu::PipelineLayout,
    module:&wgpu::ShaderModule,blend:wgpu::BlendState,depth_write:bool,cull:Option<wgpu::Face>)->wgpu::RenderPipeline{
    let vertex_layout=wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<GpuVertex>()as u64,
        step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![
            0=>Float32x3,1=>Float32x3,2=>Float32x4,3=>Float32x2,4=>Uint32,5=>Float32x2]};
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
        label:Some("QA entity-only variation"),layout:Some(layout),
        vertex:wgpu::VertexState{module,entry_point:"vs_main",compilation_options:Default::default(),buffers:&[vertex_layout]},
        fragment:Some(wgpu::FragmentState{module,entry_point:"fs_main",compilation_options:Default::default(),
            targets:&[Some(wgpu::ColorTargetState{format,blend:Some(blend),write_mask:wgpu::ColorWrites::ALL})]}),
        primitive:wgpu::PrimitiveState{topology:wgpu::PrimitiveTopology::TriangleList,front_face:wgpu::FrontFace::Ccw,cull_mode:cull,..Default::default()},
        depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:depth_write,
            depth_compare:wgpu::CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
        multisample:Default::default(),multiview:None,cache:None,
    })
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{dye_palette::DyeColor,wolf_variant::{WolfSkin,WolfVariant}};
    use std::time::{Instant,Duration};
    use wgpu::util::{DeviceExt,BufferInitDescriptor};

    #[test]
    fn actual_app_wolf_variant_vertices_tag_layers_without_static_growth(){
        let app=App::build(AudioEngine::silent_for_test);
        assert_eq!(crate::texture::TILE_ARMADILLO_SCUTE,crate::texture::TILE_WOLF_COLLAR_FIRST);
        assert_eq!(crate::texture::TILE_PUFFERFISH_BUCKET,crate::texture::TILE_GLOW_BERRIES+1);
        assert_eq!(crate::texture::atlas_layers(),crate::texture::TILE_LINGERING_PARTICLE_FIRST as u32+8+2+92+40+11+10+12+6+15+20+46+9+45+28+16+5+11+4+38+5+8+6+3+13+12+3+2+2+u32::from(crate::texture::SPECIES_LOG_END_LAYERS)+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // exactly +2 species-log cap layers when enabled; +13 panda/bambu +12 fauna infernal +3 urso +6 raposa +8 Cidade Ancestral QA // redstone QA + teia + Câmaras QA + cavernas + bastião + monumento + estruturas menores + mansão + restantes + mobs novos + arqueologia + mobs restantes + ferraria + vela/corda + jardim pálido + fortalezas
        // Cerco appended exactly three layers after infernal fauna; no wolf growth.
        assert_eq!(crate::texture::TILE_SINO,crate::texture::TILE_FAUNA_INFERNAL_LAST+1);
        assert_eq!(crate::texture::TILE_CERCO_LAST,crate::texture::TILE_FAUNA_INFERNAL_LAST+3);
        if cfg!(feature="qa-local-log-ends"){
            assert_eq!(crate::texture::SPECIES_LOG_END_LAYERS,2);
            assert_eq!(crate::texture::TILE_JUNGLE_LOG_TOP,crate::texture::TILE_CONDUTOR_LAST+1);
            assert_eq!(crate::texture::TILE_ACACIA_LOG_TOP,crate::texture::TILE_CONDUTOR_LAST+2);
        }else{
            assert_eq!(crate::texture::SPECIES_LOG_END_LAYERS,0);
            assert_eq!(crate::texture::TILE_JUNGLE_LOG_TOP,crate::texture::TILE_LOG_TOP);
            assert_eq!(crate::texture::TILE_ACACIA_LOG_TOP,crate::texture::TILE_LOG_TOP);
        }
        for variant in WolfVariant::ALL{
            let pos=Vec3::new(8.5,150.,8.5);
            let mut wolf=Mob::new_wolf_variant(pos,9,variant);
            let mut wild=vec![];app.mob_vertices(&mut wild,&wolf);
            let expected=crate::texture::entity_atlas_tile(crate::texture::TILE_WOLF_SHEET,variant.entity_layer(WolfSkin::Wild,DyeColor::Red));
            assert!(!wild.is_empty()&&wild.iter().all(|v|v.tile==expected));
            assert_eq!(wolf.wolf_attempt_tame(),crate::wolf::WolfUse::Failed);
            assert_eq!(wolf.wolf_attempt_tame(),crate::wolf::WolfUse::Tamed);
            for color in DyeColor::ALL{
                wolf.set_wolf_collar(color);let mut v=vec![];app.mob_vertices(&mut v,&wolf);
                let expected=crate::texture::entity_atlas_tile(crate::texture::TILE_WOLF_SHEET+1,variant.entity_layer(WolfSkin::Tame,color));
                assert!(!v.is_empty()&&v.iter().all(|v|v.tile==expected));
            }
        }
        assert!(!crate::shaders::world_shader().contains("var entity_atlas:"));
        assert!(crate::shaders::entity_atlas_shader().contains("var entity_atlas:"));
        println!("ENTITY_ATLAS_APP_VERTICES_OK variants=9 colors=16 static_removed=16 terrain_shader_unchanged=1");
    }

    fn images()->Vec<Image>{
        (0..162).map(|i|{
            let mut rgba=vec![];
            for y in 0..64u32{for x in 0..64u32{
                rgba.extend_from_slice(&[(i*3+x*5+y)as u8,(i*11+y*7)as u8,(i*5+x*9)as u8,if (x+y+i)%21==0{0}else{255}]);
            }}
            Image{width:64,height:64,rgba}
        }).collect()
    }
    fn quad(lo:[f32;2],hi:[f32;2],z:f32,tile:u16,alpha:f32)->Vec<GpuVertex>{
        let corners=[[lo[0],lo[1],z],[hi[0],lo[1],z],[hi[0],hi[1],z],[lo[0],hi[1],z]];
        let uv=[[0.,0.],[1.,0.],[1.,1.],[0.,1.]];
        [0usize,1,2,0,2,3].into_iter().map(|i|GpuVertex{position:corners[i],normal:[0.,0.,1.],
            color:[1.,1.,1.,alpha],uv:uv[i],tile:tile as u32,light:[1.,0.]}).collect()
    }
    #[test]
    #[ignore="actual GPU render offscreen; Linux software Vulkan gate"]
    fn entity_atlas_actual_world_pipeline_pixel_exact(){
        use wgpu::*;
        let instance=Instance::new(InstanceDescriptor{backends:util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),..Default::default()});
        let adapter=pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).unwrap();
        let caps=adapter.limits();let info=adapter.get_info();
        let static_layers=crate::texture::atlas_layers();
        let integrated_layers=static_layers+162;
        assert!(caps.max_texture_array_layers>=integrated_layers);
        let mut limits=Limits::downlevel_defaults().using_resolution(caps.clone());limits.max_texture_array_layers=integrated_layers;
        let(device,queue)=pollster::block_on(adapter.request_device(&DeviceDescriptor{
            label:Some("QA entity actual render"),required_features:Features::empty(),required_limits:limits,memory_hints:MemoryHints::default()},None)).unwrap();
        let images=images();let main=crate::texture::generate_atlas();
        let mut combined=main.clone();
        for im in &images{combined.extend_from_slice(&im.rgba);}
        let make_atlas=|name:&str,n:u32,bytes:&[u8]|{
            let tex=device.create_texture(&TextureDescriptor{label:Some(name),size:Extent3d{width:64,height:64,depth_or_array_layers:n},
                mip_level_count:7,sample_count:1,dimension:TextureDimension::D2,format:TextureFormat::Rgba8UnormSrgb,
                usage:TextureUsages::TEXTURE_BINDING|TextureUsages::COPY_DST,view_formats:&[]});
            let mut scratch=crate::texture::MipScratch::new();
            for tile in 0..n as u16{scratch.visit(bytes,tile,|level,side,pixels|{
                queue.write_texture(ImageCopyTexture{texture:&tex,mip_level:level,origin:Origin3d{x:0,y:0,z:tile as u32},aspect:TextureAspect::All},
                    pixels,ImageDataLayout{offset:0,bytes_per_row:Some(side*4),rows_per_image:Some(side)},
                    Extent3d{width:side,height:side,depth_or_array_layers:1});
            });}
            tex.create_view(&TextureViewDescriptor{dimension:Some(TextureViewDimension::D2Array),..Default::default()})
        };
        let iv=make_atlas("oracle integrated",integrated_layers,&combined);
        let wv=make_atlas("terrain unchanged",static_layers,&main);
        let sampler=Gfx::make_atlas_sampler(&device,GraphicsPreset::default().settings());
        let shadow=Gfx::make_shadow_view(&device,32);let shadow_sampler=Gfx::make_shadow_sampler(&device,GraphicsPreset::default().settings());
        let mut u=Uniforms::zeroed();
        u.mvp=[[1.,0.,0.,0.],[0.,1.,0.,0.],[0.,0.,1.,0.],[0.,0.,0.,1.]];u.light_mvp=u.mvp;
        u.camera_pos=[0.,0.,2.,100.];u.fog_color=[0.15,0.2,0.3,200.];u.light_color=[1.,1.,1.,1.];
        u.sun_dir=[0.,1.,0.,0.];u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
        let ub=device.create_buffer_init(&BufferInitDescriptor{label:None,contents:bytemuck::bytes_of(&u),usage:BufferUsages::UNIFORM|BufferUsages::COPY_DST});
        let format=TextureFormat::Rgba8UnormSrgb;
        let separate=EntityAtlasPipeline::new(&device,&queue,format,&images,&ub,&wv,&sampler,&shadow,&shadow_sampler).unwrap();
        let original_layout=device.create_bind_group_layout(&BindGroupLayoutDescriptor{label:None,entries:&[
            BindGroupLayoutEntry{binding:0,visibility:ShaderStages::VERTEX_FRAGMENT,ty:BindingType::Buffer{ty:BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
            BindGroupLayoutEntry{binding:1,visibility:ShaderStages::FRAGMENT,ty:BindingType::Texture{sample_type:TextureSampleType::Float{filterable:true},view_dimension:TextureViewDimension::D2Array,multisampled:false},count:None},
            BindGroupLayoutEntry{binding:2,visibility:ShaderStages::FRAGMENT,ty:BindingType::Sampler(SamplerBindingType::Filtering),count:None},
            BindGroupLayoutEntry{binding:3,visibility:ShaderStages::FRAGMENT,ty:BindingType::Texture{sample_type:TextureSampleType::Depth,view_dimension:TextureViewDimension::D2,multisampled:false},count:None},
            BindGroupLayoutEntry{binding:4,visibility:ShaderStages::FRAGMENT,ty:BindingType::Sampler(SamplerBindingType::Comparison),count:None},
        ]});
        let world_bind=|atlas:&TextureView|device.create_bind_group(&BindGroupDescriptor{label:None,layout:&original_layout,entries:&[
            BindGroupEntry{binding:0,resource:ub.as_entire_binding()},BindGroupEntry{binding:1,resource:BindingResource::TextureView(atlas)},
            BindGroupEntry{binding:2,resource:BindingResource::Sampler(&sampler)},BindGroupEntry{binding:3,resource:BindingResource::TextureView(&shadow)},
            BindGroupEntry{binding:4,resource:BindingResource::Sampler(&shadow_sampler)},
        ]});
        let ib=world_bind(&iv);let wb=world_bind(&wv);
        let pl=device.create_pipeline_layout(&PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&original_layout],push_constant_ranges:&[]});
        let module=device.create_shader_module(ShaderModuleDescriptor{label:None,source:ShaderSource::Wgsl(crate::shaders::world_shader().into())});
        let opaque=make_pipeline(&device,format,&pl,&module,BlendState::REPLACE,true,Some(Face::Back));
        let transparent=make_pipeline(&device,format,&pl,&module,BlendState::ALPHA_BLENDING,false,None);
        let app=App::build(AudioEngine::silent_for_test);let mut variants=vec![];
        for v in WolfVariant::ALL{
            let p=Vec3::new(8.5,150.,8.5);let mut mob=Mob::new_wolf_variant(p,9,v);
            if v as u8%3==0{mob.wolf_attempt_tame();mob.wolf_attempt_tame();mob.set_wolf_collar(DyeColor::ALL[v as usize]);}
            else if v as u8%3==1{mob.hurt(1.,Vec3::ZERO);}
            let mut vertices=vec![];app.mob_vertices(&mut vertices,&mob);
            // Actual mob vertices/UV/normals, positioned on a fixed clip grid.
            let cx=-0.68+(v as usize%3)as f32*0.68;let cy=-0.68+(v as usize/3)as f32*0.68;
            for vert in &mut vertices{
                vert.position=[cx+(vert.position[0]-p.x)*0.65,cy+(vert.position[1]-p.y-0.25)*0.65,0.35+(vert.position[2]-p.z)*0.22];
                vert.light=[1.,0.];
            }
            variants.extend(vertices);
        }
        variants.extend(quad([0.85,-0.15],[0.99,0.15],0.2,crate::texture::TILE_PLANKS,1.));
        let oracle=variants.iter().copied().map(|mut v|{
            if v.tile&crate::texture::ENTITY_ATLAS_FLAG!=0{v.tile=static_layers+(v.tile>>24);}v
        }).collect::<Vec<_>>();
        let ground=quad([-1.,-1.],[1.,1.],0.9,crate::texture::TILE_STONE,1.);
        let glass=quad([-0.44,-0.44],[0.44,0.44],0.1,crate::texture::TILE_GLASS,0.99);
        let vertex=|data:&[GpuVertex]|device.create_buffer_init(&BufferInitDescriptor{
            label:None,contents:bytemuck::cast_slice(data),usage:BufferUsages::VERTEX});
        let ground_v=vertex(&ground);let glass_v=vertex(&glass);let av=vertex(&oracle);let bv=vertex(&variants);
        const SIDE:u32=128;
        let draw=|split:bool|{
            let tex=device.create_texture(&TextureDescriptor{
                label:None,size:Extent3d{width:SIDE,height:SIDE,depth_or_array_layers:1},mip_level_count:1,sample_count:1,
                dimension:TextureDimension::D2,format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
            let view=tex.create_view(&TextureViewDescriptor::default());let depth=Gfx::make_depth(&device,SIDE,SIDE);
            let read=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(SIDE*SIDE*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
            let mut e=device.create_command_encoder(&Default::default());
            {
                let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{
                    view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],
                    depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),
                    timestamp_writes:None,occlusion_query_set:None});
                let world_group=if split{&wb}else{&ib};
                pass.set_pipeline(&opaque);pass.set_bind_group(0,world_group,&[]);pass.set_vertex_buffer(0,ground_v.slice(..));pass.draw(0..ground.len()as u32,0..1);
                if split{pass.set_pipeline(&separate.pipeline);pass.set_bind_group(0,&separate.bind_group,&[]);pass.set_vertex_buffer(0,bv.slice(..));}
                else{pass.set_vertex_buffer(0,av.slice(..));}
                pass.draw(0..variants.len()as u32,0..1);
                pass.set_pipeline(&transparent);pass.set_bind_group(0,world_group,&[]);pass.set_vertex_buffer(0,glass_v.slice(..));pass.draw(0..glass.len()as u32,0..1);
            }
            e.copy_texture_to_buffer(ImageCopyTexture{texture:&tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
                ImageCopyBuffer{buffer:&read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(SIDE*4),rows_per_image:Some(SIDE)}},
                Extent3d{width:SIDE,height:SIDE,depth_or_array_layers:1});
            let start=Instant::now();queue.submit([e.finish()]);device.poll(Maintain::Wait);let ns=start.elapsed().as_nanos();
            let (tx,rx)=std::sync::mpsc::channel();read.slice(..).map_async(MapMode::Read,move|r|{let _=tx.send(r);});
            device.poll(Maintain::Wait);rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
            let data=read.slice(..).get_mapped_range().to_vec();read.unmap();(data,ns)
        };
        let (a,_)=draw(false);let (b,_)=draw(true);assert_eq!(a,b,"actual render pixel bytes must match");
        let distinct=a.chunks_exact(4).map(|p|[p[0],p[1],p[2],p[3]]).collect::<std::collections::HashSet<_>>().len();
        assert!(distinct>20,"useful rendered scene only {distinct} colors");
        let mut old=vec![];let mut new=vec![];
        for i in 0..11{for split in if i%2==0{[false,true]}else{[true,false]}{
            let (px,ns)=draw(split);assert_eq!(px,a);if i>0{if split{new.push(ns)}else{old.push(ns)}}
        }}
        #[cfg(feature="qa-end-small-islands")]
        {
            // Same vertices/pipeline/eye: the old spherical fog nearly
            // obscures terrain at this elevated vantage; the actual End
            // shader should exactly equal a no-fog render inside radius 6.
            let (start,end)=crate::perf::end_clear_fog(6);
            let mut fog=u;
            fog.camera_pos=[60.,50.,0.,100.];
            fog.fog_color[3]=200.;
            queue.write_buffer(&ub,0,bytemuck::bytes_of(&fog));
            let (clear,_)=draw(false);
            fog.camera_pos[3]=96.*0.72*0.45;fog.fog_color[3]=96.*0.99*0.82;
            queue.write_buffer(&ub,0,bytemuck::bytes_of(&fog));
            let (legacy,_)=draw(false);
            fog.camera_pos[3]=start;fog.fog_color[3]=end;fog.anim_params[2]=-1.;
            queue.write_buffer(&ub,0,bytemuck::bytes_of(&fog));
            let (end_view,_)=draw(false);let (end_split,_)=draw(true);
            assert_eq!(clear,end_view,"clear End matches the actual unoccluded shader pixels");
            assert_eq!(end_view,end_split,"world and separate entity pipelines agree");
            let changed=legacy.chunks_exact(4).zip(end_view.chunks_exact(4)).filter(|(a,b)|a!=b).count();
            assert!(changed>1000,"visible scene must significantly change {changed}");
            println!("END_CLEAR_FOG_GPU_OK pixels={} old_fog_changed={changed} clear_exact=1 split_exact=1 same_geometry=1",SIDE*SIDE);
        }
        old.sort_unstable();new.sort_unstable();
        let ms=|v:u128|v as f64/1_000_000.;
        println!("ENTITY_ATLAS_RENDER_OK pixels={} colors={} wolves=9 entity_vertices={} draws_each=3 terrain_same=1 transparent_same=1 bytes_exact=1 device={:?} mono_p50_ms={:.3} split_p50_ms={:.3} mono_p95_ms={:.3} split_p95_ms={:.3}",
            SIDE*SIDE,distinct,variants.len(),info.device_type,ms(old[5]),ms(new[5]),ms(old[9]),ms(new[9]));
    }
}

#[cfg(test)]
#[test]
#[ignore="requires disposable nine-wolf world prepared by dot_qa_lobos_variantes"]
fn wolf_variants_prepared_app_exact_layers_and_reload(){
    use crate::wolf_variant::{WolfVariant,WolfSkin};use crate::dye_palette::DyeColor;
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_WOLF_VARIANTS_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-nove-lobos-e-coleiras").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let mut layers=std::collections::HashSet::new();
    for v in WolfVariant::ALL{
        let m=app.mobs.iter().find(|m|m.wolf_variant()==v).unwrap();assert!(m.wolf_tamed()&&m.wolf_sitting());
        let mut vertices=vec![];app.mob_vertices(&mut vertices,m);
        let expected=crate::texture::entity_atlas_tile(crate::texture::TILE_WOLF_SHEET+1,v.entity_layer(WolfSkin::Tame,m.wolf_collar()));
        assert!(!vertices.is_empty()&&vertices.iter().all(|x|x.tile==expected));assert!(layers.insert(expected));
    }
    assert_eq!(layers.len(),9);
    let id=(1u64<<63)|615;let i=|a:&App|a.mobs.iter().position(|m|m.id==id).unwrap();
    assert_eq!(app.mobs[i(&app)].wolf_variant(),WolfVariant::Striped);
    app.use_right(true);assert_eq!(app.mobs[i(&app)].wolf_collar(),DyeColor::Blue);
    assert_eq!(app.held_stack().unwrap().count,8);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);assert!(app.save_game());
    app.load_save_from(&entry.save_path).unwrap();
    assert_eq!(app.mobs[i(&app)].wolf_variant(),WolfVariant::Striped);assert_eq!(app.mobs[i(&app)].wolf_collar(),DyeColor::Blue);
    assert_eq!(app.held_stack().unwrap().count,8);
    println!("GENERAL_WOLF_VARIANTS_PREPARED_APP_OK layers=9 dye=1 reopened=1 source_before_save_unchanged=1");
}
