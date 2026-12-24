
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
fn hud(app:&mut App,reuse:bool,aspect:f32,time:f32)->(Vec<String>,Vec<HudVertex>,bool){
    let mut split=false;
    let mut verts=app.playing_hotbar_hud(aspect,Some(time),&mut split);
    let lines=app.debug_info_mode(reuse).lines();
    app.debug_overlay.append(&mut verts,aspect,&lines);
    (lines,verts,split)
}
fn exact(a:&mut App,b:&mut App,i:usize,aspect:f32){
    let time=i as f32*0.025;
    let (x,v,split)=hud(a,false,aspect,time);
    let (y,w,split_b)=hud(b,true,aspect,time);
    assert_eq!(x,y);assert_eq!(split,split_b);
    assert_eq!(bytemuck::cast_slice::<_,u8>(&v),bytemuck::cast_slice::<_,u8>(&w));
    assert!(!x.is_empty()&&v.len()>10000);
}
#[test]
fn f3_region_real_app_same_metrics_and_vertices(){
    let mut a=fixture();let mut b=fixture();
    // 319/320 é a fronteira simultânea das duas grades.
    for (i,x) in [319.85,320.15,319.85].into_iter().enumerate(){
        advance(&mut a,i,x,-247.6);advance(&mut b,i,x,-247.6);
        exact(&mut a,&mut b,i,16./9.);
    }
    assert_eq!(a.f3_locations.borrow().work_calls,[294,243]);
    assert_eq!(b.f3_locations.borrow().work_calls,[112,90]);
    let (s,v)=b.f3_locations.borrow().entry_counts();
    assert_eq!((s,v),(56,90));
    // Atravessar mais bordas negativas, alternar dimensões e seed.
    for (i, (seed,dim,x,z)) in [
        (SEED,Dimension::Overworld,-0.1,-0.1),(SEED,Dimension::Overworld,0.1,0.1),
        (SEED,Dimension::Overworld,-320.1,160.1),(SEED,Dimension::Infernal,-320.1,160.1),
        (SEED,Dimension::Final,320.1,160.1),(SEED,Dimension::Overworld,320.1,160.1),
        (21,Dimension::Overworld,320.1,160.1),(SEED,Dimension::Overworld,320.1,160.1),
    ].into_iter().enumerate(){
        for app in [&mut a,&mut b]{
            app.base_seed=seed;
            app.world=World::new_dimension(seed,dim);
            advance(app,i+3,x,z);
        }
        exact(&mut a,&mut b,i+3,if i%2==0{4./3.}else{16./9.});
        let (s,v)=b.f3_locations.borrow().entry_counts();assert!(s<=81&&v<=121);
    }
    // Coluna do mundo muda enquanto o cache regional fica quente.
    let at=IVec3::new(320,145,160);
    for app in [&mut a,&mut b]{
        app.player.pos=Vec3::new(320.1,140.2,160.1);
        app.world.set_block_quiet(at,crate::block::STONE);
        app.world.relight_positions(&[ChunkPos::from_world(320,160)]);
    }
    exact(&mut a,&mut b,20,16./9.);
    for app in [&mut a,&mut b]{
        app.world.set_block_quiet(at,crate::block::AIR);
        app.world.relight_positions(&[ChunkPos::from_world(320,160)]);
    }
    exact(&mut a,&mut b,21,16./9.);
    println!("F3_REGION_APP_OK original_calls=294,243 cached_calls=112,90 bounds=81,121 frames=13 bytes_equal=1 seed_dimension_edit=1");
}

#[test]
#[ignore="benchmark CPU hotbar e F3 do App; não mede FPS"]
fn f3_region_hud_cpu_ab(){
    // Cada App tem os próprios caches de F3/hotbar. A mesma posição,
    // métricas, seed, aspect e tempo são aplicados antes da medição.
    const REPEATS:usize=240;
    for label in ["still","walk","border","cold_lists"]{
        let mut apps=[fixture(),fixture()];
        let warm=|a:&mut App,reuse| {
            advance(a,0,319.8,-247.6);let _=hud(a,reuse,16./9.,0.);
            advance(a,1,320.2,-247.6);let _=hud(a,reuse,16./9.,0.01);
        };
        warm(&mut apps[0],false);warm(&mut apps[1],true);
        // cold_lists invalida apenas a lista do painel em ambos;
        // geografia/tiles comuns já aquecidos, não é world cold.
        let samples=if label=="cold_lists"{40}else{REPEATS};
        let mut total:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut hotbar:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut info:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut geometry:[Vec<u128>;2]=std::array::from_fn(|_|Vec::new());
        let mut last_bytes=[0usize;2];
        for i in 0..samples+16 {
            let (x,z)=match label{
                "walk"=>(319.0+i as f32*0.055,-247.6+i as f32*0.03),
                "border"=>(if i%2==0{319.8}else{320.2},-247.6),
                _=>(336.4,-247.6),
            };
            for mode in [i&1,1-(i&1)]{
                let app=&mut apps[mode];
                if label=="cold_lists" {*app.f3_locations.borrow_mut()=Default::default();}
                advance(app,i,x,z);
                let start=Instant::now();
                let mut split=false;
                let mut v=app.playing_hotbar_hud(16./9.,Some(i as f32*0.025),&mut split);
                let t_hot=Instant::now();
                let data=app.debug_info_mode(mode==1);
                let t_info=Instant::now();
                app.debug_overlay.append(&mut v,16./9.,&data.lines());
                let end=Instant::now();
                last_bytes[mode]=black_box(v.len())*std::mem::size_of::<HudVertex>();
                if i>=16{
                    total[mode].push(end.duration_since(start).as_nanos());
                    hotbar[mode].push(t_hot.duration_since(start).as_nanos());
                    info[mode].push(t_info.duration_since(t_hot).as_nanos());
                    geometry[mode].push(end.duration_since(t_info).as_nanos());
                }
            }
        }
        assert_eq!(last_bytes[0],last_bytes[1]);
        let stats=|v:&mut [Vec<u128>;2]|{
            for a in v.iter_mut(){a.sort_unstable();}
            [v[0][samples/2],v[1][samples/2],v[0][samples*95/100],v[1][samples*95/100]]
        };
        let t=stats(&mut total);let h=stats(&mut hotbar);let d=stats(&mut info);let g=stats(&mut geometry);
        println!("F3_REGION_CPU label={label} samples={samples} bytes={} total_p50ns={},{} total_p95ns={},{} hotbar_p50ns={},{} info_p50ns={},{} info_p95ns={},{} geometry_p50ns={},{}",
            last_bytes[0],t[0],t[1],t[2],t[3],h[0],h[1],d[0],d[1],d[2],d[3],g[0],g[1]);
    }
}
