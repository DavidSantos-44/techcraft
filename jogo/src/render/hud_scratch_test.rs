
use super::*;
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

fn draw(app:&mut App,reuse:bool,aspect:f32,time:f32)->(Vec<String>,Vec<HudVertex>,bool){
    let mut split=false;
    let mut v=app.playing_hotbar_hud_mode(aspect,Some(time),&mut split,reuse);
    let lines=if app.debug_open&&app.screen==ShellScreen::Playing{
        let lines=app.debug_info().lines();
        app.debug_overlay.append(&mut v,aspect,&lines);
        lines
    }else{
        app.debug_overlay.clear();
        Vec::new()
    };
    (lines,v,split)
}
#[test]
fn hud_scratch_app_exact_reuses_and_releases(){
    let mut a=fixture();let mut b=fixture();
    let mut old_ptr=0usize;
    let mut reused=0usize;
    let mut byte_frames=0;
    let mut largest=0usize;
    // O HUD F3 permanece ao vivo; métricas, seleção, clima, posição,
    // tamanho e vida/fome variam. Layout e texto comparados cada frame.
    for i in 0..80{
        let aspect=if i<64{16./9.}else{4./3.};
        for app in [&mut a,&mut b]{
            advance(app,i,336.4+i as f32*0.02,-247.6);
            app.debug_open=i<72;
            app.survival.mode=if i%17<11{GameMode::Survival}else{GameMode::Creative};
            app.player.in_water=i%19<4;
            app.survival.air_timer=10.;
        }
        let (x,v,split)=draw(&mut a,false,aspect,i as f32*0.025);
        let (y,w,split_b)=draw(&mut b,true,aspect,i as f32*0.025);
        assert_eq!(x,y);assert_eq!(split,split_b);
        assert_eq!(bytemuck::cast_slice::<_,u8>(&v),bytemuck::cast_slice::<_,u8>(&w));
        if i<72{
            assert!(w.len()>10_000);
            if w.as_ptr() as usize==old_ptr{reused+=1;}
            old_ptr=w.as_ptr() as usize;
        }
        largest=largest.max(w.capacity());
        drop(v);
        b.recycle_hud_frame(w,true);
        assert!(b.hud_frame_scratch.capacity()<=HUD_CAPACITY);
        if !b.debug_open{assert!(b.hud_frame_scratch.capacity()<=32768);}
        byte_frames+=1;
    }
    assert!(reused>=48);assert!(largest>32768);
    // Menu não deixa buffer de gameplay e picos acima do teto saem.
    b.debug_open=true;
    let (_,w,_)=draw(&mut b,true,16./9.,1.);
    b.recycle_hud_frame(w,false);assert_eq!(b.hud_frame_scratch.capacity(),0);
    b.recycle_hud_frame(Vec::with_capacity(HUD_CAPACITY+1),true);
    assert_eq!(b.hud_frame_scratch.capacity(),0);
    let (_,w,_)=draw(&mut b,true,16./9.,1.);
    b.recycle_hud_frame(w,true);
    assert!(b.hud_frame_scratch.capacity()>0);
    b.reset_streaming_around_player();
    assert_eq!(b.hud_frame_scratch.capacity(),0);
    println!("HUD_SCRATCH_APP_OK frames={byte_frames} reused={reused} largest={largest} cap={} close=1 menu=1 overflow=1 world_reset=1 bytes_equal=1",HUD_CAPACITY);
}

#[test]
#[ignore="benchmark CPU de geometria hotbar/F3 e reciclagem; não é FPS"]
fn hud_scratch_app_cpu_ab(){
    const REPEATS:usize=360;
    for (label,debug) in [("f3",true),("hotbar",false)]{
        let mut apps=[fixture(),fixture()];
        let mut series:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut geometry:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut last_bytes=[0usize;2];let mut peak=0;
        for i in 0..REPEATS+24{
            for mode in [i&1,1-(i&1)]{
                let app=&mut apps[mode];
                advance(app,i,336.4+i as f32*0.018,-247.6);
                app.debug_open=debug;
                let start=Instant::now();
                let mut split=false;
                let mut v=app.playing_hotbar_hud_mode(16./9.,Some(i as f32*0.025),&mut split,mode==1);
                if debug{
                    let lines=app.debug_info().lines();
                    app.debug_overlay.append(&mut v,16./9.,&lines);
                }else{app.debug_overlay.clear();}
                let prepared=Instant::now();
                last_bytes[mode]=black_box(v.len())*std::mem::size_of::<HudVertex>();
                if mode==1{
                    peak=peak.max(v.capacity());
                    app.recycle_hud_frame(v,true);
                }else{drop(v);}
                let end=Instant::now();
                if i>=24{
                    series[mode].push(end.duration_since(start).as_nanos());
                    geometry[mode].push(prepared.duration_since(start).as_nanos());
                }
            }
        }
        assert_eq!(last_bytes[0],last_bytes[1]);assert!(peak<=HUD_CAPACITY);
        for v in &mut series{v.sort_unstable();}
        for v in &mut geometry{v.sort_unstable();}
        println!("HUD_SCRATCH_CPU label={label} samples={REPEATS} bytes={} p50ns={},{} p95ns={},{} prep_p50ns={},{} peak={peak}",
            last_bytes[0],series[0][REPEATS/2],series[1][REPEATS/2],
            series[0][REPEATS*95/100],series[1][REPEATS*95/100],
            geometry[0][REPEATS/2],geometry[1][REPEATS/2]);
    }
}

#[cfg(feature="qa-f3-region-cache")]
#[test]
fn hud_exact_runtime_flag_real_app(){
    let enabled=crate::perf::hud_exact_runtime_enabled();
    if let Ok(expect)=std::env::var("TC_EXPECT_HUD_EXACT"){
        assert_eq!(enabled,expect=="1");
    }
    let mut app=fixture();
    for (i,x) in [319.8,320.2,319.8].into_iter().enumerate(){
        advance(&mut app,i,x,-247.6);
        let mut split=false;
        // Mesmas entradas do RedrawRequested, incluindo a decisão
        // runtime compartilhada entre F3, hotbar e pós-draw.
        let mut v=app.playing_hotbar_hud(16./9.,Some(i as f32*0.025),&mut split);
        let info=app.debug_info();
        app.debug_overlay.append(&mut v,16./9.,&info.lines());
        if enabled{app.recycle_hud_frame(v,true);}else{drop(v);}
    }
    let calls=app.f3_locations.borrow().work_calls;
    let retained=usize::from(app.hud_frame_scratch.capacity()>0);
    assert_eq!(retained,usize::from(enabled));
    assert_eq!(calls,if enabled{[112,90]}else{[294,243]});
    println!("HUD_EXACT_RUNTIME_OK enabled={} retained={} structure_calls={} village_calls={}",
        usize::from(enabled),retained,calls[0],calls[1]);
}

#[cfg(feature="qa-f3-region-cache")]
fn combined_hud(app:&mut App,mode:bool,i:usize)->(Vec<String>,Vec<HudVertex>,bool){
    let mut split=false;
    let mut v=app.playing_hotbar_hud_mode(16./9.,Some(i as f32*0.025),&mut split,mode);
    let lines=app.debug_info_mode(mode).lines();
    app.debug_overlay.append(&mut v,16./9.,&lines);
    (lines,v,split)
}
#[cfg(feature="qa-f3-region-cache")]
#[test]
fn hud_exact_convergence_modes_same_visible(){
    let mut apps=[fixture(),fixture()];
    for i in 0..64{
        let x=if i%2==0{319.8}else{320.2};
        advance(&mut apps[0],i,x,-247.6);advance(&mut apps[1],i,x,-247.6);
        let (a,v,s)=combined_hud(&mut apps[0],false,i);
        let (b,w,t)=combined_hud(&mut apps[1],true,i);
        assert_eq!(a,b);assert_eq!(s,t);
        assert_eq!(bytemuck::cast_slice::<_,u8>(&v),bytemuck::cast_slice::<_,u8>(&w));
        drop(v);apps[1].recycle_hud_frame(w,true);
    }
    assert_eq!(apps[0].hud_frame_scratch.capacity(),0);
    assert_eq!(apps[0].f3_locations.borrow().work_calls,[98*64,81*64]);
    assert_eq!(apps[1].f3_locations.borrow().work_calls,[112,90]);
    println!("HUD_EXACT_CONVERGENCE_OK frames=64 region=1 scratch=1 bytes_equal=1 control_memory=0");
}
#[cfg(feature="qa-f3-region-cache")]
#[test]
#[ignore="benchmark CPU combinado A/B do App; não mede GPU/FPS"]
fn hud_exact_convergence_cpu_ab(){
    const N:usize=240;
    for label in ["still","border"]{
        let mut apps=[fixture(),fixture()];
        let mut samples:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut last=[0usize;2];
        for i in 0..N+24{
            let x=if label=="still"{336.4}else if i%2==0{319.8}else{320.2};
            for mode in [i&1,1-(i&1)]{
                let app=&mut apps[mode];
                advance(app,i,x,-247.6);
                let start=Instant::now();
                let mut split=false;
                let mut v=app.playing_hotbar_hud_mode(16./9.,Some(i as f32*0.025),&mut split,mode==1);
                let lines=app.debug_info_mode(mode==1).lines();
                app.debug_overlay.append(&mut v,16./9.,&lines);
                last[mode]=black_box(v.len())*std::mem::size_of::<HudVertex>();
                if mode==1{app.recycle_hud_frame(v,true);}else{drop(v);}
                let ns=start.elapsed().as_nanos();
                if i>=24{samples[mode].push(ns);}
            }
        }
        assert_eq!(last[0],last[1]);
        for v in &mut samples{v.sort_unstable();}
        println!("HUD_EXACT_CONVERGENCE_CPU label={label} samples={N} bytes={} p50ns={},{} p95ns={},{}",
            last[0],samples[0][N/2],samples[1][N/2],samples[0][N*95/100],samples[1][N*95/100]);
    }
}
