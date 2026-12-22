
use super::*;
use super::super::{collect_world_draw_lists,Aabb};
use crate::math::Mat4;
use std::{hint::black_box,time::Instant};
use wgpu::util::DeviceExt;

fn mvp(p:Vec3,yaw:f32)->Mat4{
    let mut player=super::super::Player::new(p);
    player.yaw=yaw;
    super::super::mat_mul(super::super::perspective(70f32.to_radians(),16./9.,0.1,192.),
        super::super::view_matrix(p,player.look_dir()))
}
#[test]
fn draw_bundle_key_exact_visibility_and_mutation(){
    let mut state=State::default();
    let p=Vec3::new(8.5,80.,8.5);
    let matrix=mvp(p,0.);
    let visible=Rc::new(HashSet::from([SectionPos::new(ChunkPos::new(0,0),3)]));
    let key=||Key::new(matrix,p,1,Some(&visible));
    assert_eq!(state.observe(key()),Decision::Direct);
    assert_eq!(state.observe(key()),Decision::Direct);
    assert_eq!(state.observe(key()),Decision::Build);
    state.avoid_small();
    assert_eq!(state.observe(key()),Decision::Direct);
    // Mesmos membros em outro Rc ainda são miss (seguro).
    let copy=Rc::new((*visible).clone());
    assert_eq!(state.observe(Key::new(matrix,p,1,Some(&copy))),Decision::Direct);
    assert_eq!(state.observe(Key::new(matrix,p,2,Some(&copy))),Decision::Direct);
    assert_eq!(state.observe(Key::new(matrix,p,2,None)),Decision::Direct);
    let changed=mvp(p,0.0001);
    assert_eq!(state.observe(Key::new(changed,p,2,None)),Decision::Direct);
    assert_eq!(state.observe(Key::new(changed,p+Vec3::new(0.001,0.,0.),2,None)),Decision::Direct);
    state.invalidate();assert_eq!(state.observe(key()),Decision::Direct);
    println!("DRAW_BUNDLE_KEY_OK repeats=3 moved=1 mvp=1 rc_identity=1 version=1 no_visibility=1 invalidate=1");
}
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct Point{pos:[f32;3],color:[f32;4]}
fn device()->(wgpu::Device,wgpu::Queue){
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{
        backends:wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()
    });
    let a=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
    let info=a.get_info();println!("DRAW_BUNDLE_ADAPTER backend={:?} type={:?}",info.backend,info.device_type);
    pollster::block_on(a.request_device(&wgpu::DeviceDescriptor{
        label:Some("QA world bundle"),required_features:wgpu::Features::empty(),
        required_limits:wgpu::Limits::downlevel_defaults().using_resolution(a.limits()),
        memory_hints:wgpu::MemoryHints::default(),
    },None)).unwrap()
}
fn quad(device:&wgpu::Device,r:[f32;4],z:f32,color:[f32;4])->BufferPair{
    let [x0,y0,x1,y1]=r;
    let vertices=[[x0,y0,z],[x1,y0,z],[x1,y1,z],[x0,y1,z]].map(|pos|Point{pos,color});
    let indices=[0u32,1,2,0,2,3];
    (device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("QA v"),contents:bytemuck::cast_slice(&vertices),usage:wgpu::BufferUsages::VERTEX}),
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("QA i"),contents:bytemuck::cast_slice(&indices),usage:wgpu::BufferUsages::INDEX}),6)
}
struct Fixture{
    device:wgpu::Device,queue:wgpu::Queue,
    opaque:wgpu::RenderPipeline,transparent:wgpu::RenderPipeline,sky:wgpu::RenderPipeline,
    bind:wgpu::BindGroup,color:wgpu::Texture,depth:wgpu::Texture,
    entity:BufferPair,sky_geo:BufferPair,
}
const FORMAT:wgpu::TextureFormat=wgpu::TextureFormat::Rgba8Unorm;
const SIZE:u32=64;
impl Fixture{
    fn new()->Self{
        use wgpu::*;
        let (device,queue)=device();
        let shader=device.create_shader_module(ShaderModuleDescriptor{
            label:Some("QA draw order shader"),source:ShaderSource::Wgsl(r#"
@group(0) @binding(0) var<uniform> tint:vec4<f32>;
struct V{@builtin(position) p:vec4<f32>,@location(0) c:vec4<f32>};
@vertex fn vs(@location(0)p:vec3<f32>,@location(1)c:vec4<f32>)->V{
    var v:V;v.p=vec4<f32>(p,1.);v.c=c*tint;return v;
}
@fragment fn fs(v:V)->@location(0) vec4<f32>{return v.c;}
"#.into())
        });
        let bgl=device.create_bind_group_layout(&BindGroupLayoutDescriptor{
            label:Some("QA world bind"),entries:&[BindGroupLayoutEntry{binding:0,visibility:ShaderStages::VERTEX,
            ty:BindingType::Buffer{ty:BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]
        });
        let uniform=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:None,contents:bytemuck::cast_slice(&[1f32;4]),usage:BufferUsages::UNIFORM});
        let bind=device.create_bind_group(&BindGroupDescriptor{label:None,layout:&bgl,entries:&[BindGroupEntry{binding:0,resource:uniform.as_entire_binding()}]});
        let layout=device.create_pipeline_layout(&PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&bgl],push_constant_ranges:&[]});
        let pipe=|write,blend,cmp|device.create_render_pipeline(&RenderPipelineDescriptor{
            label:Some("QA world/pass order"),layout:Some(&layout),
            vertex:VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),
                buffers:&[VertexBufferLayout{array_stride:std::mem::size_of::<Point>() as u64,step_mode:VertexStepMode::Vertex,
                    attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x4]}]},
            fragment:Some(FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),
                targets:&[Some(ColorTargetState{format:FORMAT,blend:Some(blend),write_mask:ColorWrites::ALL})]}),
            primitive:PrimitiveState{cull_mode:None,..Default::default()},
            depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:write,depth_compare:cmp,
                stencil:Default::default(),bias:Default::default()}),
            multisample:Default::default(),multiview:None,cache:None
        });
        let opaque=pipe(true,BlendState::REPLACE,CompareFunction::Less);
        let transparent=pipe(false,BlendState::ALPHA_BLENDING,CompareFunction::Less);
        let sky=pipe(false,BlendState::REPLACE,CompareFunction::LessEqual);
        let extent=Extent3d{width:SIZE,height:SIZE,depth_or_array_layers:1};
        let target=|format,usage|device.create_texture(&TextureDescriptor{label:None,size:extent,mip_level_count:1,sample_count:1,
            dimension:TextureDimension::D2,format,usage,view_formats:&[]});
        let color=target(FORMAT,TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC);
        let depth=target(TextureFormat::Depth32Float,TextureUsages::RENDER_ATTACHMENT);
        let entity=quad(&device,[-0.2,-0.25,0.3,0.3],0.25,[0.9,0.9,0.1,1.]);
        let sky_geo=quad(&device,[-1.,-1.,1.,1.],0.99,[0.05,0.15,0.45,1.]);
        Self{device,queue,opaque,transparent,sky,bind,color,depth,entity,sky_geo}
    }
    fn encode(&self,lists:&WorldDrawLists<'_,BufferPair>,bundle:Option<&Bundles>,readback:bool)->(wgpu::CommandBuffer,Option<wgpu::Buffer>){
        use wgpu::*;
        let cv=self.color.create_view(&Default::default());let dv=self.depth.create_view(&Default::default());
        let mut enc=self.device.create_command_encoder(&Default::default());
        {
            let mut pass=enc.begin_render_pass(&RenderPassDescriptor{
                label:Some("QA real draw order"),color_attachments:&[Some(RenderPassColorAttachment{
                    view:&cv,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],
                depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&dv,
                    depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),
                timestamp_writes:None,occlusion_query_set:None,
            });
            let draw=|p:&mut RenderPass<'_>,pair:&BufferPair|{
                p.set_vertex_buffer(0,pair.0.slice(..));p.set_index_buffer(pair.1.slice(..),IndexFormat::Uint32);p.draw_indexed(0..pair.2,0,0..1);
            };
            pass.set_bind_group(0,&self.bind,&[]);pass.set_pipeline(&self.opaque);
            if let Some(bundle)=bundle {execute_opaque(&mut pass,bundle,&self.opaque,&self.bind);}
            else{for (_,_,pair) in &lists.0{draw(&mut pass,pair);}}
            // Entidade entre opacos e céu: depende do estado restaurado
            // por execute_opaque. Céu troca pipeline antes da água.
            draw(&mut pass,&self.entity);
            pass.set_pipeline(&self.sky);pass.set_bind_group(0,&self.bind,&[]);draw(&mut pass,&self.sky_geo);
            if let Some(bundle)=bundle{execute_transparent(&mut pass,bundle);}
            else{pass.set_pipeline(&self.transparent);for (_,pair) in &lists.1{draw(&mut pass,pair);}}
        }
        let dst=readback.then(||{
            let b=self.device.create_buffer(&BufferDescriptor{label:Some("QA pixel readback"),size:u64::from(SIZE*SIZE*4),
                usage:BufferUsages::COPY_DST|BufferUsages::MAP_READ,mapped_at_creation:false});
            enc.copy_texture_to_buffer(ImageCopyTexture{texture:&self.color,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
                ImageCopyBuffer{buffer:&b,layout:ImageDataLayout{offset:0,bytes_per_row:Some(SIZE*4),rows_per_image:Some(SIZE)}},
                Extent3d{width:SIZE,height:SIZE,depth_or_array_layers:1});b
        });
        (enc.finish(),dst)
    }
    fn pixels(&self,lists:&WorldDrawLists<'_,BufferPair>,bundle:Option<&Bundles>)->Vec<u8>{
        let (cmd,dst)=self.encode(lists,bundle,true);
        self.queue.submit([cmd]);let dst=dst.unwrap();
        let (tx,rx)=std::sync::mpsc::sync_channel(1);let view=dst.slice(..);
        view.map_async(wgpu::MapMode::Read,move|r|{let _=tx.send(r);});
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap().unwrap();
        let v=view.get_mapped_range().to_vec();dst.unmap();v
    }
    fn bundles(&self,lists:&WorldDrawLists<'_,BufferPair>)->Bundles{
        build(&self.device,FORMAT,&self.opaque,&self.transparent,&self.bind,&lists.0,&lists.1)
    }
}
#[test]
#[ignore="wgpu offscreen: ordem, blend, depth e rebind reais"]
fn draw_bundle_pixels_direct_order_rebind(){
    let f=Fixture::new();
    let a=quad(&f.device,[-0.8,-0.75,0.65,0.65],0.6,[0.9,0.1,0.15,1.]);
    let b=quad(&f.device,[-0.55,-0.5,0.5,0.5],0.45,[0.1,0.8,0.2,1.]);
    let c=quad(&f.device,[-0.95,-0.2,0.85,0.85],0.35,[0.2,0.8,0.95,0.4]);
    let d=quad(&f.device,[-0.5,-0.85,0.5,0.7],0.3,[0.8,0.1,0.8,0.45]);
    let pos=ChunkPos::new(0,0);
    let mut outputs=vec![];
    for reverse in [false,true]{
        let lists=(vec![(1.,pos,&b),(2.,pos,&a)],if reverse{vec![(2.,&d),(2.,&c)]}else{vec![(2.,&c),(2.,&d)]});
        let bundle=f.bundles(&lists);
        assert_eq!((bundle.sections,bundle.chunks,bundle.opaque_quads,bundle.transparent_quads),(2,1,2,2));
        let direct=f.pixels(&lists,None);let cached=f.pixels(&lists,Some(&bundle));
        assert_eq!(direct,cached);outputs.push(direct);
    }
    // A ordem dos dois translúcidos empatados é observável; o teste
    // não é trivialmente igual por bandas de cor que nunca se cruzam.
    assert_ne!(outputs[0],outputs[1]);
    println!("DRAW_BUNDLE_GPU_OK pairs=2 order_observable=1 entity_rebind=1 sky=1 counters=1 pixels_equal=1");
}

fn lists<'a>(geometry:&'a [BufferPair],camera:Vec3)->WorldDrawLists<'a,BufferPair>{
    let mut l=collect_world_draw_lists(geometry.chunks_exact(2).enumerate().map(|(i,p)|{
        let cp=ChunkPos::new((i%13) as i32-6,(i/13%13) as i32-6);
        let section=i/169;
        (cp,section,1,Some(&p[0]),(i%4==0).then_some(&p[1]))
    }),camera,|_,_:Aabb|true);
    l.0.sort_by(|a,b|a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    l.1.sort_by(|a,b|b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    l
}
#[test]
#[ignore="benchmark CPU de listas + encoder + submit (wgpu software, não FPS)"]
fn draw_bundle_cpu_encoding_ab(){
    let f=Fixture::new();
    // 400 seções opacas+100 translúcidas; a GPU desenha triângulos
    // pequenos para não confundir custo CPU de comandos com raster.
    let geo:Vec<_>=(0..800).map(|i|{
        let dx=(i%8) as f32*0.002;
        quad(&f.device,[-0.95+dx,-0.95,-0.94+dx,-0.94],0.5+(i%5) as f32*0.01,[0.4,0.5,0.6,0.6])
    }).collect();
    const N:usize=240;
    for label in ["still","moving","mixed"]{
        let mut state=State::default();
        let mut series:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut hits=0usize;let mut builds=0usize;
        for i in 0..N+24{
            let x=match label{"still"=>8.5,"moving"=>8.5+i as f32*0.02,_=>8.5+(i/24) as f32*0.3};
            let camera=Vec3::new(x,80.,8.5);let matrix=mvp(camera,0.);
            for mode in [i&1,1-(i&1)]{
                let start=Instant::now();
                let action=if mode==1{state.observe(Key::new(matrix,camera,1,None))}else{Decision::Direct};
                let empty=(Vec::new(),Vec::new());
                let (cmd,_)=if action==Decision::Hit{
                    if i>=24{hits+=1;}
                    f.encode(&empty,state.bundles(),false)
                }else{
                    let l=lists(&geo,black_box(camera));
                    if action==Decision::Build{
                        state.install(f.bundles(&l));
                        if i>=24{builds+=1;}
                    }
                    f.encode(&l,if mode==1{state.bundles()}else{None},false)
                };
                f.queue.submit([cmd]);
                let ns=start.elapsed().as_nanos();
                if i>=24{series[mode].push(ns);}
            }
            f.device.poll(wgpu::Maintain::Wait);
        }
        if label=="still"{assert_eq!(hits,N);assert_eq!(builds,0);}
        if label=="moving"{assert_eq!((hits,builds),(0,0));}
        if label=="mixed"{assert!(hits>N/2&&builds>0);}
        for v in &mut series{v.sort_unstable();}
        println!("DRAW_BUNDLE_CPU label={label} samples={N} opaque=400 transparent=100 hits={hits} builds={builds} p50ns={},{} p95ns={},{}",
            series[0][N/2],series[1][N/2],series[0][N*95/100],series[1][N*95/100]);
    }
}
