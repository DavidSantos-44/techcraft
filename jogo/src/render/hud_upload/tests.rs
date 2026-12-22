
use super::{State,UploadStats,full,hud_bytes,VERTEX_BYTES,BLOCK_BYTES,BROAD_LIMIT,COOLDOWN,enabled};
use super::super::*;
use crate::{item::{ITEM_STONE,ITEM_IRON_SWORD,ITEM_DIAMOND,ITEM_WHEAT,ITEM_COMPASS},
            weather::WeatherKind};
use std::hint::black_box;

const SEED:u64=10972397103727567392;
fn fixture()->App {
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(SEED);app.base_seed=SEED;
    app.player=Player::new(Vec3::new(336.4,142.4,-247.6));
    app.screen=ShellScreen::Playing;app.debug_open=true;
    app.survival.mode=GameMode::Survival;
    app.survival.health=17.;app.survival.hunger=19.;
    for (i,id) in [ITEM_STONE,ITEM_IRON_SWORD,ITEM_DIAMOND,ITEM_WHEAT,ITEM_COMPASS,
        ITEM_STONE,ITEM_WHEAT,ITEM_STONE,ITEM_DIAMOND].into_iter().enumerate(){
        app.survival.inventory.slots[i]=Some(ItemStack::new(&app.items,id,if i==1||i==4{1}else{32}));
    }
    app.last_draw.chunks_drawn=66;app.last_draw.sections_drawn=391;
    app.last_draw.sections_total=2704;app.last_draw.quads_drawn=166309;
    app.last_draw.hud_vertices=54006;app.last_draw.entity_vertices=2952;
    app
}
fn advance(app:&mut App,i:usize,x:f32,z:f32){
    app.player.pos.x=x;app.player.pos.z=z;
    app.survival.inventory.selected=(i/11)%9;
    app.survival.hunger=if i%15<7{18.}else{19.};
    app.survival.health=if i%24<12{17.}else{18.};
    app.weather.kind=match i/32%3{0=>WeatherKind::Clear,1=>WeatherKind::Rain,_=>WeatherKind::Thunder};
    app.fps_meter.update(0.0055+(i%7) as f32*0.00017);
    app.cpu_stages.hud_ms=0.15+(i%51) as f32*0.01;
    app.cpu_stages.draw_ms=2.8+(i%19) as f32*0.01;
    app.day.time_of_day=0.17+i as f32*0.0001;
    app.last_draw.hud_vertices=54006+i%40;
    app.last_draw.quads_drawn=166309+i%31;
    app.compass_frame.set(None);
}

fn frame(app:&mut App,i:usize,f3:bool)->Vec<HudVertex>{
    // Mesmo builder e debug_info do App, sem recursos de terceiros.
    // O fallback selecionado pulsa; as demais células são estáveis.
    if f3{
        advance(app,i,336.4+i as f32*0.018,-247.6);
    }else{
        app.survival.inventory.selected=0;
        app.compass_frame.set(None);
    }
    let hotbar=std::array::from_fn(|i|app.slot_view(app.survival.inventory.slots[i]));
    let mut split=false;
    let mut v=app.survival_hud_cache.build(16./9.,app.survival.inventory.selected,hotbar,
        app.survival.health,app.survival.hunger,None,false,app.survival.experience.fraction(),
        app.survival.experience.level,i as f32*0.025,false,app.survival.absorption(),
        app.survival.armor_points(&app.items),crate::hud::HeartStyle::for_effects(&app.survival.effects),
        Some(&mut split));
    if f3{let info=app.debug_info();app.debug_overlay.append(&mut v,16./9.,&info.lines());}
    v
}
fn fake(state:&mut State,gpu:&mut [u8],src:&[u8])->UploadStats{
    let stats=state.write(src,|offset,bytes|{
        assert_eq!(offset%4,0);assert_eq!(bytes.len()%4,0);
        gpu[offset..offset+bytes.len()].copy_from_slice(bytes);
    });
    assert_eq!(&gpu[..src.len()],src);
    assert!(state.snapshot.capacity()<=HUD_CAPACITY*VERTEX_BYTES);
    stats
}

#[test]
fn hud_upload_planner_exact_cap_resize_empty_and_cooldown(){
    let mut state=State::default();
    let mut gpu=vec![0u8;HUD_CAPACITY*VERTEX_BYTES];
    let mut bytes=vec![5u8;BLOCK_BYTES*8];
    assert!(fake(&mut state,&mut gpu,&bytes).full);
    assert!(fake(&mut state,&mut gpu,&bytes).skipped);
    bytes[BLOCK_BYTES+12]=6;bytes[5*BLOCK_BYTES+7]=7;
    let partial=fake(&mut state,&mut gpu,&bytes);
    assert_eq!((partial.calls,partial.bytes,partial.full),(2,2*BLOCK_BYTES,false));
    let short=bytes.len()-BLOCK_BYTES;
    assert!(fake(&mut state,&mut gpu,&bytes[..short]).skipped);
    let expanded=fake(&mut state,&mut gpu,&bytes);
    assert_eq!((expanded.calls,expanded.bytes),(1,BLOCK_BYTES));
    for n in 0..BROAD_LIMIT{
        bytes.fill(100+n);assert!(fake(&mut state,&mut gpu,&bytes).full);
    }
    assert_eq!(state.cooldown,COOLDOWN);assert!(state.snapshot.is_empty());
    for _ in 0..COOLDOWN{assert!(fake(&mut state,&mut gpu,&bytes).cooldown);}
    assert!(fake(&mut state,&mut gpu,&bytes).full);
    assert!(fake(&mut state,&mut gpu,&bytes).skipped);
    // Buffer antigo não é fonte de confiança depois de reset.
    state.invalidate();gpu.fill(0);
    assert!(fake(&mut state,&mut gpu,&bytes).full);
    fake(&mut state,&mut gpu,&[]);
    assert_eq!(state.snapshot.capacity(),0);
    let mut hud=vec![HudVertex{position:[0.,0.],color:[1.,0.,0.,1.]};HUD_CAPACITY+9];
    assert_eq!(hud_bytes(&hud).len(),HUD_CAPACITY*VERTEX_BYTES);
    assert!(fake(&mut state,&mut gpu,hud_bytes(&hud)).full);
    hud[HUD_CAPACITY].color=[0.,1.,0.,1.];
    assert!(fake(&mut state,&mut gpu,hud_bytes(&hud)).skipped);
    println!("HUD_UPLOAD_PLAN_OK partial_calls=2 cooldown=12 cap=262144 shrink=1 grow=1 empty=1 reset=1 exact=1");
}

#[test]
fn hud_upload_app_frames_exact(){
    let mut app=fixture();let mut state=State::default();
    let mut gpu=vec![0u8;HUD_CAPACITY*VERTEX_BYTES];
    let mut old_bytes=0usize;let mut new_bytes=0usize;
    let mut skip=0;let mut partial=0;let mut full=0;
    for i in 0..96 {
        let v=frame(&mut app,i,i>=32);
        let src=hud_bytes(&v);
        let r=fake(&mut state,&mut gpu,src);
        old_bytes+=src.len();new_bytes+=r.bytes;
        if r.skipped{skip+=1;}else if r.full{full+=1;}else if r.calls>0{partial+=1;}
        // Envio duplicado, como frame sem alteração: não pode escrever.
        let r=fake(&mut state,&mut gpu,src);
        old_bytes+=src.len();new_bytes+=r.bytes;
        if r.skipped{skip+=1;}else if r.full{full+=1;}else if r.calls>0{partial+=1;}
    }
    assert!(new_bytes<old_bytes&&skip>0&&partial>0&&full>0);
    println!("HUD_UPLOAD_APP_OK frames=192 old_bytes={old_bytes} new_bytes={new_bytes} skipped={skip} partial={partial} full={full} exact=1");
}

fn device()->(wgpu::Device,wgpu::Queue){
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{
        backends:wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()
    });
    let adapter=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
    let info=adapter.get_info();
    println!("HUD_UPLOAD_ADAPTER backend={:?} type={:?}",info.backend,info.device_type);
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor{
        label:Some("HUD upload QA"),required_features:wgpu::Features::empty(),
        required_limits:wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
        memory_hints:wgpu::MemoryHints::default()
    },None)).unwrap()
}
fn buffer(device:&wgpu::Device)->wgpu::Buffer{
    device.create_buffer(&wgpu::BufferDescriptor{
        label:Some("real HUD upload"),size:(HUD_CAPACITY*VERTEX_BYTES) as u64,
        usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false
    })
}
fn map_bytes(device:&wgpu::Device,dst:&wgpu::Buffer)->Vec<u8>{
    let (tx,rx)=std::sync::mpsc::sync_channel(1);
    let view=dst.slice(..);
    view.map_async(wgpu::MapMode::Read,move|r|{let _=tx.send(r);});
    device.poll(wgpu::Maintain::Wait);
    rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap().unwrap();
    let bytes=view.get_mapped_range().to_vec();dst.unmap();bytes
}
fn readback(device:&wgpu::Device,queue:&wgpu::Queue,source:&wgpu::Buffer,len:usize)->Vec<u8>{
    if len==0{return Vec::new();}
    let dst=device.create_buffer(&wgpu::BufferDescriptor{
        label:Some("HUD buffer readback"),size:len as u64,
        usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false
    });
    let mut enc=device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(source,0,&dst,0,len as u64);
    queue.submit([enc.finish()]);map_bytes(device,&dst)
}

#[test]
#[ignore="requer wgpu Vulkan/GL offscreen; prova bytes e pixels"]
fn hud_upload_real_gpu_bytes_and_pixels(){
    use wgpu::{util::DeviceExt,*};
    let (device,queue)=device();
    let baseline=buffer(&device);let mut candidate=buffer(&device);
    let mut cache=State::default();
    let shader=device.create_shader_module(ShaderModuleDescriptor{
        label:Some("HUD_SHADER real"),source:ShaderSource::Wgsl(crate::shaders::HUD_SHADER.into())
    });
    let ul=device.create_bind_group_layout(&BindGroupLayoutDescriptor{
        label:Some("HUD uniforms"),entries:&[BindGroupLayoutEntry{
            binding:0,visibility:ShaderStages::VERTEX,ty:BindingType::Buffer{
                ty:BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]
    });
    let layout=device.create_pipeline_layout(&PipelineLayoutDescriptor{
        label:Some("HUD layout"),bind_group_layouts:&[&ul],push_constant_ranges:&[]
    });
    let mut uniforms=Uniforms::zeroed();uniforms.camera_pos[3]=1.;
    let ub=device.create_buffer_init(&util::BufferInitDescriptor{
        label:Some("HUD uniform"),contents:bytemuck::bytes_of(&uniforms),usage:BufferUsages::UNIFORM
    });
    let bind=device.create_bind_group(&BindGroupDescriptor{
        label:Some("HUD bind"),layout:&ul,entries:&[BindGroupEntry{binding:0,resource:ub.as_entire_binding()}]
    });
    let pipe=device.create_render_pipeline(&RenderPipelineDescriptor{
        label:Some("real HUD pipeline"),layout:Some(&layout),
        vertex:VertexState{module:&shader,entry_point:"vs_hud",compilation_options:Default::default(),
            buffers:&[VertexBufferLayout{array_stride:VERTEX_BYTES as u64,step_mode:VertexStepMode::Vertex,attributes:&vertex_attr_array![0=>Float32x2,1=>Float32x4]}]},
        fragment:Some(FragmentState{module:&shader,entry_point:"fs_hud",compilation_options:Default::default(),
            targets:&[Some(ColorTargetState{format:TextureFormat::Rgba8Unorm,blend:Some(BlendState::ALPHA_BLENDING),write_mask:ColorWrites::ALL})]}),
        primitive:PrimitiveState{cull_mode:None,..Default::default()},
        depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:false,
            depth_compare:CompareFunction::Always,stencil:Default::default(),bias:Default::default()}),
        multisample:Default::default(),multiview:None,cache:None
    });
    const W:u32=192;const H:u32=128;
    let extent=Extent3d{width:W,height:H,depth_or_array_layers:1};
    let target=|format,usage|device.create_texture(&TextureDescriptor{
        label:Some("HUD pixel target"),size:extent,mip_level_count:1,sample_count:1,
        dimension:TextureDimension::D2,format,usage,view_formats:&[]
    });
    let color=target(TextureFormat::Rgba8Unorm,TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC);
    let depth=target(TextureFormat::Depth32Float,TextureUsages::RENDER_ATTACHMENT);
    let cv=color.create_view(&Default::default());let dv=depth.create_view(&Default::default());
    let pixels=|vertex:&Buffer,n:usize| {
        let dst=device.create_buffer(&BufferDescriptor{label:Some("HUD pixel readback"),size:u64::from(W*H*4),
            usage:BufferUsages::COPY_DST|BufferUsages::MAP_READ,mapped_at_creation:false});
        let mut enc=device.create_command_encoder(&Default::default());
        {
            let mut pass=enc.begin_render_pass(&RenderPassDescriptor{
                label:Some("HUD"),color_attachments:&[Some(RenderPassColorAttachment{
                    view:&cv,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color{r:0.11,g:0.22,b:0.31,a:1.}),store:StoreOp::Store}})],
                depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&dv,
                    depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Discard}),stencil_ops:None}),
                timestamp_writes:None,occlusion_query_set:None
            });
            pass.set_pipeline(&pipe);pass.set_bind_group(0,&bind,&[]);pass.set_vertex_buffer(0,vertex.slice(..));
            pass.draw(0..n as u32,0..1);
        }
        enc.copy_texture_to_buffer(ImageCopyTexture{texture:&color,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
            ImageCopyBuffer{buffer:&dst,layout:ImageDataLayout{offset:0,bytes_per_row:Some(W*4),rows_per_image:Some(H)}},extent);
        queue.submit([enc.finish()]);map_bytes(&device,&dst)
    };
    let mut app=fixture();
    let mut cases=vec![frame(&mut app,0,false)];
    cases.push(cases[0].clone());cases.push(frame(&mut app,1,false));
    for i in 0..7{cases.push(frame(&mut app,i,true));}
    cases.push(Vec::new());cases.push(frame(&mut app,1,true));
    let mut uploaded=0usize;let mut full_bytes=0usize;let mut covered=0usize;
    for (i,v) in cases.iter().enumerate(){
        if i==8{candidate=buffer(&device);cache.invalidate();}
        let a=full(&queue,&baseline,v);
        let b=cache.upload(&queue,&candidate,v);
        full_bytes+=a.bytes;uploaded+=b.bytes;
        let src=hud_bytes(v);
        assert_eq!(readback(&device,&queue,&candidate,src.len()),src);
        assert_eq!(readback(&device,&queue,&baseline,src.len()),src);
        let x=pixels(&baseline,src.len()/VERTEX_BYTES);
        let y=pixels(&candidate,src.len()/VERTEX_BYTES);
        assert_eq!(x,y,"frame {i}");
        if !src.is_empty(){covered+=x.chunks_exact(4).filter(|p|p!=&&x[..4]).count();}
    }
    assert!(uploaded<full_bytes&&covered>0);
    println!("HUD_UPLOAD_GPU_OK frames={} old_bytes={full_bytes} new_bytes={uploaded} covered={covered} recreate=1 bytes_equal=1 pixels_equal=1",cases.len());
}

#[test]
#[ignore="mede CPU do staging/write_buffer/submit offscreen; não FPS nem tempo GPU"]
fn hud_upload_cpu_submission_ab(){
    let (device,queue)=device();
    let a=buffer(&device);let b=buffer(&device);
    for label in ["stable","hotbar","f3"]{
        let mut app=fixture();
        let frames:Vec<_>=if label=="stable"{vec![frame(&mut app,0,false)]}
            else{(0..32).map(|i|frame(&mut app,i,label=="f3")).collect()};
        let mut state=State::default();
        let mut cpu:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut bytes=[0usize;2];let mut calls=[0usize;2];let mut skips=0usize;let mut cooldown=0usize;
        const N:usize=240;
        for i in 0..N+24 {
            let v=&frames[i%frames.len()];
            for mode in [i&1,1-(i&1)]{
                let start=Instant::now();
                let r=if mode==0{full(&queue,&a,black_box(v))}else{state.upload(&queue,&b,black_box(v))};
                queue.submit([]);
                let ns=start.elapsed().as_nanos();
                if i>=24{
                    cpu[mode].push(ns);bytes[mode]+=r.bytes;calls[mode]+=r.calls;
                    if mode==1{skips+=usize::from(r.skipped);cooldown+=usize::from(r.cooldown);}
                }
            }
            // Evita acumular staging/VRAM; a espera de execução da GPU
            // fica fora das amostras de CPU e é igual para A e B.
            device.poll(wgpu::Maintain::Wait);
        }
        for samples in &mut cpu{samples.sort_unstable();}
        assert!(bytes[1]<=bytes[0]);
        println!("HUD_UPLOAD_CPU label={label} samples={N} bytes={},{} calls={},{} skips={skips} cooldown={cooldown} p50ns={},{} p95ns={},{}",
            bytes[0],bytes[1],calls[0],calls[1],cpu[0][N/2],cpu[1][N/2],cpu[0][N*95/100],cpu[1][N*95/100]);
    }
}

#[test]
fn hud_upload_runtime_selection(){
    let on=enabled();
    let requested=std::env::var_os("TECHCRAFT_PERF_HUD_UPLOAD").as_deref()==Some(std::ffi::OsStr::new("1"));
    assert_eq!(on,requested);
    let cache=on.then(State::default);
    assert_eq!(cache.is_some(),on);
    if let Some(cache)=cache.as_ref(){assert_eq!(cache.snapshot.capacity(),0);}
    println!("HUD_UPLOAD_RUNTIME_OK enabled={} cache={} extra_initial_bytes=0",usize::from(on),usize::from(cache.is_some()));
}
