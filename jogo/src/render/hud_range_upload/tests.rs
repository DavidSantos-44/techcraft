
use super::{State,Stats,full,bytes,VERTEX_BYTES};
use crate::hud::range_ids::{Map,enabled};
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


fn frame(app:&mut App,i:usize,f3:bool,aspect:f32,mut map:Option<&mut Map>)->Vec<HudVertex>{
    if let Some(map)=map.as_deref_mut(){map.clear();}
    if f3{advance(app,i,336.4+i as f32*0.018,-247.6);}
    else{app.survival.inventory.selected=0;app.compass_frame.set(None);}
    let hotbar=std::array::from_fn(|i|app.slot_view(app.survival.inventory.slots[i]));
    let mut split=false;
    let mut v=app.survival_hud_cache.build_inner(aspect,app.survival.inventory.selected,hotbar,
        app.survival.health,app.survival.hunger,None,false,app.survival.experience.fraction(),
        app.survival.experience.level,i as f32*0.025,false,app.survival.absorption(),
        app.survival.armor_points(&app.items),crate::hud::HeartStyle::for_effects(&app.survival.effects),
        Some(&mut split),map.as_deref_mut());
    if let Ok(expect)=std::env::var("TC_EXPECT_HUD_PACK"){
        assert_eq!(split,expect=="1","a fixture deve usar o layout Java solicitado");
    }
    if f3{
        let info=app.debug_info();
        app.debug_overlay.append_with_ranges(&mut v,aspect,&info.lines(),map);
    }else{app.debug_overlay.clear();}
    v
}
fn tracked(app:&mut App,i:usize,f3:bool)->(Vec<HudVertex>,Map){
    let mut map=Map::default();let v=frame(app,i,f3,16./9.,Some(&mut map));(v,map)
}
fn fake(state:&mut State,gpu:&mut [u8],src:&[u8],map:Option<&Map>)->Stats{
    let r=state.write(src,map,|offset,data|{
        assert_eq!(offset%4,0);assert_eq!(data.len()%4,0);
        gpu[offset..offset+data.len()].copy_from_slice(data);
    });
    assert_eq!(&gpu[..src.len()],src);assert!(r.calls<=4);r
}
#[test]
fn hud_range_ids_planner_exact_cap_offsets_reset(){
    let mut state=State::default();let mut gpu=vec![0u8;HUD_CAPACITY*VERTEX_BYTES];
    let mut data=vec![7u8;1000*VERTEX_BYTES];
    let mut m=Map::default();m.record(0,400,1);m.record(600,400,2);
    assert!(fake(&mut state,&mut gpu,&data,Some(&m)).full);
    data[450*VERTEX_BYTES]=8;
    let r=fake(&mut state,&mut gpu,&data,Some(&m));
    assert_eq!((r.calls,r.bytes),(1,200*VERTEX_BYTES));
    // Mesmo ID com deslocamento não certifica bytes na nova posição.
    let mut shifted=Map::default();shifted.record(10,400,1);shifted.record(600,400,2);
    data[..600*VERTEX_BYTES].fill(9);
    assert_eq!(fake(&mut state,&mut gpu,&data,Some(&shifted)).bytes,600*VERTEX_BYTES);
    // Invalidar mapa, recriar dispositivo e mudar comprimento.
    let mut invalid=Map::default();invalid.record(10,2,3);invalid.record(11,2,4);
    assert!(!invalid.valid);
    assert!(fake(&mut state,&mut gpu,&data,Some(&invalid)).full);
    state.invalidate();gpu.fill(0);
    assert!(fake(&mut state,&mut gpu,&data,Some(&shifted)).full);
    let mut all=Map::default();all.record(0,1000,5);
    assert!(fake(&mut state,&mut gpu,&data,Some(&all)).full);
    assert!(fake(&mut state,&mut gpu,&data[..900*VERTEX_BYTES],Some(&all)).skipped);
    let r=fake(&mut state,&mut gpu,&data,Some(&all));
    // O intervalo crescido não foi certificado como totalmente residente.
    assert!(r.full);
    fake(&mut state,&mut gpu,&[],None);
    assert!(!state.resident);
    let mut huge=vec![HudVertex{position:[0.,0.],color:[1.;4]};HUD_CAPACITY+3];
    let mut cap_map=Map::default();cap_map.record(0,HUD_CAPACITY+3,6);
    assert!(fake(&mut state,&mut gpu,bytes(&huge),Some(&cap_map)).full);
    huge[HUD_CAPACITY].color=[0.;4];
    assert!(fake(&mut state,&mut gpu,bytes(&huge),Some(&cap_map)).skipped);
    println!("HUD_RANGE_PLAN_OK partial=1 shifted_dirty=1 invalid_full=1 recreate=1 shrink=1 grow=1 empty=1 cap=262144 exact=1");
}
#[test]
fn hud_range_ids_app_cached_content_and_shift_exact(){
    let mut a=fixture();let mut b=fixture();let mut state=State::default();
    let mut gpu=vec![0u8;HUD_CAPACITY*VERTEX_BYTES];
    let mut map=Map::default();
    let mut prior=Map::default();
    let mut retained=0usize;let mut old_bytes=0usize;let mut new_bytes=0usize;
    for i in 0..96{
        let f3=i>=24&&i<88;let aspect=if i<64{16./9.}else{4./3.};
        for app in [&mut a,&mut b]{
            app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_STONE,if i%13<8{32}else{7}));
            if i%23==0{app.survival.health=14.;}
        }
        let v=frame(&mut a,i,f3,aspect,None);
        // Rebuild sem rastreador em um quadro; no próximo quadro, não
        // aceitar revisão antiga do slot/linha quando a chave mudou.
        let tracked_now=i%17!=8;
        let w=frame(&mut b,i,f3,aspect,if tracked_now{Some(&mut map)}else{None});
        assert_eq!(bytemuck::cast_slice::<_,u8>(&v),bytemuck::cast_slice::<_,u8>(&w));
        let src=bytes(&w);
        if tracked_now{
            retained+=map.spans().iter().filter(|s|prior.spans().contains(s)).count();
            prior=map.clone();
        }
        let r=fake(&mut state,&mut gpu,src,if tracked_now{Some(&map)}else{None});
        old_bytes+=src.len();new_bytes+=r.bytes;
    }
    assert!(retained>0&&new_bytes<old_bytes);
    println!("HUD_RANGE_APP_OK frames=96 retained={retained} old_bytes={old_bytes} new_bytes={new_bytes} exact=1 resize=1 untracked=1");
}
fn device()->(wgpu::Device,wgpu::Queue){
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{
        backends:wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()
    });
    let adapter=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
    let info=adapter.get_info();
    println!("HUD_RANGE_ADAPTER backend={:?} type={:?}",info.backend,info.device_type);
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
fn hud_range_real_gpu_bytes_and_pixels(){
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
    let mut cases=vec![tracked(&mut app,0,false)];
    cases.push(cases[0].clone());cases.push(tracked(&mut app,1,false));
    for i in 0..7{cases.push(tracked(&mut app,i,true));}
    cases.push((Vec::new(),Map::default()));cases.push(tracked(&mut app,1,true));
    let mut uploaded=0usize;let mut full_bytes=0usize;let mut covered=0usize;
    for (i,(v,map)) in cases.iter().enumerate(){
        if i==8{candidate=buffer(&device);cache.invalidate();}
        let a=full(&queue,&baseline,v);
        let b=cache.upload(&queue,&candidate,v,Some(map));
        full_bytes+=a.bytes;uploaded+=b.bytes;
        let src=bytes(v);
        assert_eq!(readback(&device,&queue,&candidate,src.len()),src);
        assert_eq!(readback(&device,&queue,&baseline,src.len()),src);
        let x=pixels(&baseline,src.len()/VERTEX_BYTES);
        let y=pixels(&candidate,src.len()/VERTEX_BYTES);
        assert_eq!(x,y,"frame {i}");
        if !src.is_empty(){covered+=x.chunks_exact(4).filter(|p|p!=&&x[..4]).count();}
    }
    assert!(uploaded<full_bytes&&covered>0);
    println!("HUD_RANGE_GPU_OK frames={} old_bytes={full_bytes} new_bytes={uploaded} covered={covered} recreate=1 bytes_equal=1 pixels_equal=1",cases.len());
}

#[test]
#[ignore="mede CPU do staging/write_buffer/submit offscreen; não FPS nem tempo GPU"]
fn hud_range_cpu_submission_ab(){
    println!("HUD_RANGE_JAVA_FIXTURE pack={}",usize::from(crate::hud::build_java_hotbar_backdrop(16./9.,0).is_some()));
    let (device,queue)=device();
    let a=buffer(&device);let b=buffer(&device);
    for label in ["stable","hotbar","f3"]{
        let mut app=fixture();
        let frames:Vec<_>=if label=="stable"{vec![tracked(&mut app,0,false)]}
            else{(0..32).map(|i|tracked(&mut app,i,label=="f3")).collect()};
        let mut state=State::default();
        let mut cpu:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut bytes=[0usize;2];let mut calls=[0usize;2];let mut skips=0usize;
        const N:usize=240;
        for i in 0..N+24 {
            let (v,map)=&frames[i%frames.len()];
            for mode in [i&1,1-(i&1)]{
                let start=Instant::now();
                let r=if mode==0{full(&queue,&a,black_box(v))}else{state.upload(&queue,&b,black_box(v),Some(black_box(map)))};
                queue.submit([]);
                let ns=start.elapsed().as_nanos();
                if i>=24{
                    cpu[mode].push(ns);bytes[mode]+=r.bytes;calls[mode]+=r.calls;
                    if mode==1{skips+=usize::from(r.skipped);}
                }
            }
            // Evita acumular staging/VRAM; a espera de execução da GPU
            // fica fora das amostras de CPU e é igual para A e B.
            device.poll(wgpu::Maintain::Wait);
        }
        for samples in &mut cpu{samples.sort_unstable();}
        assert!(bytes[1]<=bytes[0]);
        println!("HUD_RANGE_CPU label={label} samples={N} bytes={},{} calls={},{} skips={skips} p50ns={},{} p95ns={},{}",
            bytes[0],bytes[1],calls[0],calls[1],cpu[0][N/2],cpu[1][N/2],cpu[0][N*95/100],cpu[1][N*95/100]);
    }
}


#[test]
fn hud_range_runtime_selection(){
    let on=enabled();
    let requested=std::env::var_os("TECHCRAFT_PERF_HUD_IDS").as_deref()==Some(std::ffi::OsStr::new("1"));
    assert_eq!(on,requested);
    let app=fixture();
    assert_eq!(app.hud_stable_ranges.is_some(),on);
    println!("HUD_RANGE_RUNTIME_OK enabled={} map={} cache_heap_a=0",usize::from(on),usize::from(app.hud_stable_ranges.is_some()));
}

#[test]
#[ignore="CPU de preparação e staging real juntas; não FPS/GPU"]
fn hud_range_cpu_full_app_ab(){
    println!("HUD_RANGE_JAVA_FIXTURE pack={}",usize::from(crate::hud::build_java_hotbar_backdrop(16./9.,0).is_some()));
    let (device,queue)=device();let buffers=[buffer(&device),buffer(&device)];
    for (label,f3) in [("hotbar",false),("f3",true)]{
        let mut apps=[fixture(),fixture()];let mut state=State::default();let mut map=Map::default();
        let mut samples:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut staging:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut bytes=[0usize;2];
        const N:usize=240;
        for i in 0..N+24{
            for mode in [i&1,1-(i&1)]{
                let start=Instant::now();
                let v=frame(&mut apps[mode],i,f3,16./9.,if mode==1{Some(&mut map)}else{None});
                let prep=Instant::now();
                let r=if mode==0{full(&queue,&buffers[0],&v)}else{state.upload(&queue,&buffers[1],&v,Some(&map))};
                queue.submit([]);
                let finish=Instant::now();drop(v);
                if i>=24{
                    bytes[mode]+=r.bytes;
                    samples[mode].push(finish.duration_since(start).as_nanos());
                    staging[mode].push(finish.duration_since(prep).as_nanos());
                }
            }
            device.poll(wgpu::Maintain::Wait);
        }
        for v in &mut samples{v.sort_unstable();}
        for v in &mut staging{v.sort_unstable();}
        println!("HUD_RANGE_FULL_CPU label={label} samples={N} bytes={},{} p50ns={},{} p95ns={},{} staging_p50ns={},{}",
            bytes[0],bytes[1],samples[0][N/2],samples[1][N/2],samples[0][N*95/100],samples[1][N*95/100],staging[0][N/2],staging[1][N/2]);
    }
}
