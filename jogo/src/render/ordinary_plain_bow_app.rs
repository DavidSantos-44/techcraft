//! Process-only proof from a separately copied, authenticated ordinary room.
//! Same visible rows, actual input release/push and ordinary App updates.
use super::*;
use crate::{ordinary_plain_bow_scope as scope,item::{ITEM_ARROW,ITEM_BOW,ITEM_STONE,ItemStack},endgame::ProjectileOrigin};
fn open()->App{
    let mut app=App::new();
    assert_eq!(app.screen,ShellScreen::Title);assert!(app.current_world.is_none());
    assert_eq!(app.worlds.len(),1);assert!(scope::owns_entry(&app.worlds[0]));
    app.shell_key(KeyCode::Enter);assert_eq!(app.screen,ShellScreen::Worlds);
    app.shell_key(KeyCode::KeyN);assert_eq!(app.screen,ShellScreen::Worlds);
    app.shell_key(KeyCode::Delete);assert_eq!(app.screen,ShellScreen::Worlds);assert!(!app.confirm_delete);
    app.shell_key(KeyCode::Enter);assert_eq!(app.screen,ShellScreen::Loading);
    for _ in 0..6{app.shell_after_draw();}
    assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_message);
    assert!(app.ordinary_plain_bow_active());assert!(app.grabbed);
    app
}
fn ticks(a:&App)->u64{a.native_clock.expect("native room clock").simulated_ticks()}
fn tick(a:&mut App){
    let t=ticks(a);assert!(a.update_world_if_playing(0.05));assert_eq!(ticks(a),t+1,"actual completed world tick");
}
// Exact ordinary Redraw stream stage, after completed simulation. The
// process proof has no Gfx surface; actual scheduler/worker operations
// still run in their native order with the same bounded FrameBudget.
fn cached_stream_frame(a:&mut App)->usize{
    a.plan_streaming();
    a.collect_mesh_results();
    let eligible=[
        a.generation.in_flight()>0,
        !a.mesh_ready.is_empty(),
        !a.mesh_queue.is_empty()&&a.meshing.in_flight()<a.config.settings().mesh_in_flight,
    ];
    let order=a.stream_scheduler.begin_frame(eligible);
    let mut budget=FrameBudget::new(eligible,a.stream_scheduler.est_ms());
    let mut served=[false;3];
    for queue in order{
        let done=match queue{
            StreamQueue::Insert=>a.insert_ready(&mut budget),
            StreamQueue::Upload=>a.upload_ready(&mut budget),
            StreamQueue::Snapshot=>a.submit_snapshots(&mut budget),
        };
        served[queue as usize]=done>0;
    }
    a.stream_scheduler.end_frame(eligible,served,&budget);
    let pending=a.generation.in_flight();
    if pending>0{std::thread::sleep(std::time::Duration::from_millis(2));}
    pending
}
fn pause(a:&mut App){
    // Exact native Escape action, followed by actual pause menu key handlers.
    a.set_grab(false);a.goto(ShellScreen::Paused);
}
fn save_title(a:&mut App){
    if a.screen==ShellScreen::Playing{pause(a)}
    assert_eq!(a.screen,ShellScreen::Paused);
    assert_eq!(a.menu_nav.selected,0);a.shell_key(KeyCode::ArrowDown);a.shell_key(KeyCode::ArrowDown);
    let path=scope::world_path().unwrap();let prior=std::fs::read(&path).unwrap();
    a.shell_key(KeyCode::Enter);
    if a.screen!=ShellScreen::Title{assert_eq!(std::fs::read(&path).unwrap(),prior,"failed save must preserve exact prior");}
    assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);
}
fn ordinary_profiles(a:&App)->(u32,bool){
    let t=&a.world.aldeia;let m=&a.world.masmorra;
    assert!(t.espera.is_finite()&&(0.0..=1.0).contains(&t.espera)&&t.espera!=0.5&&t.rodada==0&&t.visita.is_none()&&t.lider.is_none()&&t.lhamas.is_empty());
    assert!(m.perfil&&m.geradores.is_empty()&&m.peixes.is_empty()&&m.registros.is_empty());
    (t.espera.to_bits(),m.perfil)
}
fn cold_profiles(g:&save::SaveGame,expect:(u32,bool)){
    assert_eq!((g.world.aldeia.espera.to_bits(),g.world.masmorra.perfil),expect);
    assert!(g.world.aldeia.rodada==0&&g.world.aldeia.visita.is_none()&&g.world.aldeia.lider.is_none()&&g.world.aldeia.lhamas.is_empty());
    assert!(g.world.masmorra.geradores.is_empty()&&g.world.masmorra.peixes.is_empty()&&g.world.masmorra.registros.is_empty());
}
fn shot(a:&mut App)->Projectile{
    a.ordinary_plain_right_press();assert!(a.bow_draw.is_drawing());
    for _ in 0..20{tick(a)}
    assert!(a.bow_draw.progress()>=0.999);
    assert!(a.ordinary_plain_right_release());
    let p=*a.endgame.projectiles.last().expect("real release pushed");
    assert!(p.ordinary_plain_arrow.is_some()&&p.player_gear_arrow.is_none()&&p.player_gear_ground.is_none());
    p
}
fn owned(a:&App)->Projectile{
    let rows:Vec<_>=a.endgame.projectiles.iter().filter(|p|p.ordinary_plain_arrow.is_some()).collect();
    assert_eq!(rows.len(),1,"private owner count");*rows[0]
}
fn ground(a:&App)->crate::horse::embedded_arrow::EmbeddedArrow{owned(a).ordinary_plain_arrow.unwrap().ground.expect("grounded")}
fn arrive_ground(a:&mut App){
    for _ in 0..12{
        if owned(a).ordinary_plain_arrow.unwrap().ground.is_some(){break}
        tick(a);
    }
    assert_eq!(ground(a).life,0);assert_eq!(ground(a).shake,7);
}
fn reset(path:&Path,bytes:&[u8])->App{scope::persist(path,bytes).unwrap();open()}
fn named_count(a:&App,ammo:ItemStack)->u32{
    a.survival.inventory.slots.iter().flatten().filter(|s|s.item==ammo.item&&s.name==ammo.name).map(|s|u32::from(s.count)).sum()
}
fn named_drops(a:&App,ammo:ItemStack)->u32{
    a.drops.iter().filter(|d|d.stack.item==ammo.item&&d.stack.name==ammo.name).map(|d|u32::from(d.stack.count)).sum()
}
fn walk(a:&mut App,n:usize){
    a.keys.insert(KeyCode::KeyW);for _ in 0..n{tick(a);}a.keys.remove(&KeyCode::KeyW);
}
fn aim(a:&mut App,target:Vec3){
    let d=(target-a.player.eye()).normalized();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.asin();
}
fn compare_legacy(a:&mut App,initial:SurvivalState){
    a.survival=initial;
    let mut old=crate::bow::BowDraw::default();
    let mut inv=a.survival.inventory.clone();let mut off=a.survival.offhand();let mode=a.survival.mode;
    assert!(old.begin_with_offhand(&inv,mode,off));
    a.ordinary_plain_right_press();assert!(a.bow_draw.is_drawing());
    for _ in 0..20{tick(a);old.advance(0.05,&inv,mode);}
    let expected=old.release_with_offhand(&mut inv,&mut off,mode,a.player.eye(),a.player.look_dir(),a.player.vel,a.player.on_ground).expect("legacy source");
    assert!(a.ordinary_plain_right_release());
    let actual=a.endgame.projectiles.pop().unwrap();
    assert_eq!(actual,expected);assert!(actual.ordinary_plain_arrow.is_none());assert_eq!(a.survival.inventory,inv);assert_eq!(a.survival.offhand(),off);
}
pub fn ordinary_plain_bow_process_proof()->Result<(),String>{
    let path=scope::world_path().ok_or("not bound")?;
    let initial=scope::read_game(&path)?;
    let initial_player=initial.player.as_ref().unwrap();
    let off=initial_player.survival.offhand().expect("offhand");
    let bow=initial_player.survival.inventory.slots[0].expect("bow");
    // GUI post-reopen verification is read only. The full process proof
    // starts only from the pristine zero+eight stock scratch copy.
    if !initial.endgame.projectiles.is_empty(){
        assert_eq!(initial.endgame.projectiles.len(),1);
        let p=initial.endgame.projectiles[0];let m=p.ordinary_plain_arrow.expect("GUI native body");
        assert!(m.ground.is_some()&&p.player_gear_arrow.is_none()&&p.player_gear_ground.is_none());
        assert_eq!(off.count,7);assert_eq!(bow.durability,Some(crate::item::BOW_MAX_DURABILITY-1));
        assert_eq!(m.flight.ammo.name,off.name);assert_eq!(m.flight.ammo.count,1);assert_eq!(m.flight.ammo.item,ITEM_ARROW);
        println!("ORDINARY_PLAIN_BOW_GUI_COLD_READ_OK native_ground=1 exact_stock=1 exact_wear=1");return Ok(())
    }
    assert_eq!(off.count,8);assert_eq!(bow.item,ITEM_BOW);assert_eq!(bow.durability,Some(crate::item::BOW_MAX_DURABILITY));
    let pristine=std::fs::read(&path).map_err(|e|e.to_string())?;
    let mut a=open();
    let original_inventory=a.survival.inventory.clone();let original_off=a.survival.offhand().unwrap();
    // Foreign path and portal are refused without touching the open world.
    assert!(a.load_save_from(Path::new("mundos/foreign/mundo.dvxl")).is_err());a.swap_to_dimension(Dimension::Infernal);
    assert!(a.ordinary_plain_bow_active());assert_eq!(a.world.dimension,Dimension::Overworld);
    let p=shot(&mut a);let ammo=p.ordinary_plain_arrow.unwrap().flight.ammo;
    assert_eq!(ammo,ItemStack{count:1,..original_off});
    assert_eq!(a.survival.offhand(),Some(ItemStack{count:7,..original_off}));
    let mut expected=original_inventory;expected.slots[0]=Some(ItemStack{durability:Some(crate::item::BOW_MAX_DURABILITY-1),..bow});
    assert_eq!(a.survival.inventory,expected);
    tick(&mut a);let flight=owned(&a);assert!(flight.age>0.&&flight.ordinary_plain_arrow.unwrap().ground.is_none());
    let prof=ordinary_profiles(&a);save_title(&mut a);let saved=scope::read_game(&path)?;assert_eq!(saved.endgame.projectiles,vec![flight]);cold_profiles(&saved,prof);drop(a);
    let mut a=open();assert_eq!(owned(&a),flight);
    arrive_ground(&mut a);let landed=owned(&a);let g=ground(&a);
    assert!(a.world.is_resident(g.block)&&a.streamer.is_active(ChunkPos::from_world(g.block.x,g.block.z)));
    pause(&mut a);let paused=ticks(&a);for _ in 0..5{assert!(!a.update_world_if_playing(0.05));}
    assert_eq!(owned(&a),landed);assert_eq!(ticks(&a),paused);
    let prof=ordinary_profiles(&a);save_title(&mut a);let grounded_save=std::fs::read(&path).map_err(|e|e.to_string())?;
    let saved=scope::read_game(&path)?;assert_eq!(saved.endgame.projectiles,vec![landed]);cold_profiles(&saved,prof);drop(a);
    println!("ORDINARY_PLAIN_BOW_ACTUAL_ORDINARY_PROFILES_OK flight_timer_bits=1 embedded_timer_bits=1 MSR1_empty_cold=2");

    // Copied grounded proof fixture only: full bag is staged before walking
    // into the actual pickup AABB. No fake pickup or fabricated ground row.
    let mut a=open();assert_eq!(owned(&a),landed);
    for slot in &mut a.survival.inventory.slots{*slot=Some(ItemStack::new(&a.items,ITEM_STONE,64));}
    let full=a.survival.inventory.clone();
    for _ in 0..7{tick(&mut a)}assert_eq!(ground(&a).shake,0);assert_eq!(ground(&a).life,7);
    walk(&mut a,60);
    let p=owned(&a);let b=a.player.aabb();let r=Vec3::new(0.25,0.25,0.25);let lo=p.pos-r;let hi=p.pos+r;
    assert!(b.max.x>lo.x&&b.min.x<hi.x&&b.max.y>lo.y&&b.min.y<hi.y&&b.max.z>lo.z&&b.min.z<hi.z,"fullbag real contact player={:?} arrow={:?}",a.player.pos,p.pos);
    assert_eq!(a.survival.inventory,full);assert_eq!(a.survival.inventory.room_for(&ammo,&a.items),0);
    a.survival.inventory.slots[10]=None;tick(&mut a);
    assert!(!a.endgame.projectiles.iter().any(|p|p.ordinary_plain_arrow.is_some()));assert_eq!(named_count(&a,ammo),1);
    for _ in 0..3{tick(&mut a)}assert_eq!(named_count(&a,ammo),1);assert_eq!(named_drops(&a,ammo),0);
    save_title(&mut a);drop(a);
    let a=open();assert_eq!(named_count(&a,ammo),1);assert!(!a.endgame.projectiles.iter().any(|p|p.ordinary_plain_arrow.is_some()));drop(a);
    println!("ORDINARY_PLAIN_BOW_APP_PICKUP_OK offhand_first=1 wear=1 real_flight_cold=1 embedded_cold=1 shake7=1 pause=1 fullbag_actual_contact=1 exact_named_pickup=1 cold_zero=1 no_replay=1");

    // Separate copied grounded fixture, actual ordinary player movement and
    // actual survival left-hold support break. Projectiles update BEFORE mining.
    let mut a=reset(&path,&grounded_save);let support=ground(&a).block;
    walk(&mut a,24);a.survival.inventory.set_selected(1);
    aim(&mut a,Vec3::new(support.x as f32+0.5,support.y as f32+0.5,support.z as f32+0.5));
    assert_eq!(raycast_selection(&a.world,a.player.eye(),a.player.look_dir(),6.).unwrap().block,support);
    let pick=a.survival.inventory.held().unwrap();a.mouse_left=true;
    for _ in 0..160{tick(&mut a);if a.world.get_block(support)==crate::block::AIR{break}}
    a.mouse_left=false;a.breaking.reset();assert_eq!(a.world.get_block(support),crate::block::AIR);
    assert_eq!(a.survival.inventory.held().unwrap().durability,pick.durability.map(|d|d-1));assert_eq!(ground(&a).block,support);
    let prior=owned(&a);tick(&mut a);let detached=owned(&a);assert!(detached.ordinary_plain_arrow.unwrap().ground.is_none());
    assert_ne!(detached.ordinary_plain_arrow.unwrap().flight.rng,prior.ordinary_plain_arrow.unwrap().flight.rng);
    assert_eq!(named_drops(&a,ammo),0);drop(a);
    println!("ORDINARY_PLAIN_BOW_SUPPORT_OK actual_left_hold=1 tool_wear=1 support_removed=1 next_completed_tick_detach=1 exact_owner=1");

    // Separate boundary fixture from the ACTUAL persisted body. Only
    // player location and a remote ordinary stone walking platform are
    // authored for this scratch case; no arrow position/phase/life edit.
    let mut a=reset(&path,&grounded_save);let before=owned(&a);let cp=ChunkPos::from_world(g.block.x,g.block.z);
    let radius=a.effective_stream_radius();let start_x=(radius+2)*16+1;
    for x in (radius-1)*16..=start_x+3{for z in 6..=10{
        a.world.set_block_quiet(IVec3::new(x,230,z),crate::block::STONE);
        for y in 231..=234{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    a.player.pos=Vec3::new(start_x as f32+0.5,231.,8.5);a.player.vel=Vec3::ZERO;
    a.player.yaw=std::f32::consts::FRAC_PI_2;a.player.pitch=0.;a.reset_streaming_around_player();
    assert!(a.world.is_resident(g.block)&&!a.streamer.is_active(cp)&&!a.streamer.is_loading(cp));
    let mut gen_peak=0;
    for _ in 0..6{
        tick(&mut a);assert_eq!(owned(&a),before);
        gen_peak=gen_peak.max(cached_stream_frame(&mut a));
        assert_eq!(owned(&a),before);assert!(a.world.is_resident(g.block));
        assert!(!a.streamer.is_loading(cp)&&!a.streamer.is_active(cp));
    }
    let start=a.player.pos.x;a.keys.insert(KeyCode::KeyW);
    let mut walked=0;
    for _ in 0..180{
        assert!(!a.streamer.is_active(cp));
        tick(&mut a);walked+=1;assert_eq!(owned(&a),before);
        gen_peak=gen_peak.max(cached_stream_frame(&mut a));
        assert!(!a.streamer.is_loading(cp));assert!(a.world.is_resident(g.block));
        assert_eq!(owned(&a),before);
        if a.streamer.is_active(cp){break}
    }
    a.keys.remove(&KeyCode::KeyW);
    let mut waited=0;
    // Preserve the actual platform: wait for the native pending queue
    // after real walking, rather than extending the course/forcing active.
    while !a.streamer.is_active(cp)&&waited<600{
        tick(&mut a);waited+=1;assert_eq!(owned(&a),before);
        gen_peak=gen_peak.max(cached_stream_frame(&mut a));
        assert!(!a.streamer.is_loading(cp));assert!(a.world.is_resident(g.block));
        assert_eq!(owned(&a),before);
    }
    assert!(a.player.pos.x<start-1.&&a.streamer.is_active(cp),"actual reactivation x={} radius={radius} walked={walked} waited={waited} gen_peak={gen_peak}",a.player.pos.x);
    let life=ground(&a).life;assert_eq!(life,before.ordinary_plain_arrow.unwrap().ground.unwrap().life);
    tick(&mut a);assert_eq!(ground(&a).life,life+1);drop(a);
    println!("ORDINARY_PLAIN_BOW_CACHED_OK real_resident_inactive=1 no_target_load=1 frozen6=1 actual_walk_reactivated={walked} ordinary_wait_frames={waited} unrelated_generation_peak={gen_peak} next_active_tick=1");

    // Full lifespan from the actual life-zero cold body, no seeded timer.
    let mut a=reset(&path,&grounded_save);assert_eq!(ground(&a).life,0);let clock=ticks(&a);
    for _ in 0..1199{tick(&mut a)}
    assert_eq!(ground(&a).life,1199);assert_eq!(ticks(&a),clock+1199);
    tick(&mut a);assert_eq!(ticks(&a),clock+1200);assert!(!a.endgame.projectiles.iter().any(|p|p.ordinary_plain_arrow.is_some()));
    assert_eq!(named_drops(&a,ammo),0);assert_eq!(named_count(&a,ammo),0);
    save_title(&mut a);drop(a);let a=open();assert!(!a.endgame.projectiles.iter().any(|p|p.ordinary_plain_arrow.is_some()));assert_eq!(named_count(&a,ammo),0);drop(a);
    println!("ORDINARY_PLAIN_BOW_EXPIRY_OK actual_completed1199=1 actual_completed1200=1 no_drop=1 cold_zero=1 no_replay=1");

    // Separate pristine copy controls. Exact old route comparison uses
    // same current ray, eye and completed charge, not a new model.
    let mut a=reset(&path,&pristine);let survival=a.survival.clone();
    let mut creative=survival.clone();creative.mode=GameMode::Creative;compare_legacy(&mut a,creative);
    let mut enchanted=survival.clone();enchanted.inventory.slots[0].as_mut().unwrap().enchants.set(crate::enchant::Enchantment::Unbreaking,1);compare_legacy(&mut a,enchanted);
    let mut unsupported=survival.clone();unsupported.set_offhand(Some(ItemStack::new(&a.items,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,3)),&a.items).unwrap();compare_legacy(&mut a,unsupported);
    a.survival=survival.clone();a.survival.set_offhand(None,&a.items).unwrap();
    let q=shot(&mut a);assert_eq!(q.ordinary_plain_arrow.unwrap().flight.ammo,ItemStack{count:1,..survival.inventory.slots[2].unwrap()});
    assert_eq!(a.survival.inventory.slots[2].unwrap().count,7);a.endgame.projectiles.clear();
    a.survival=survival.clone();a.survival.inventory.slots[2]=None;let q=shot(&mut a);assert_eq!(q.ordinary_plain_arrow.unwrap().flight.ammo,ammo);a.endgame.projectiles.clear();

    a.survival=survival;let inv=a.survival.inventory.clone();let off=a.survival.offhand();
    a.ordinary_plain_right_press();for _ in 0..20{tick(&mut a)}
    let rng=a.bow_draw.ordinary_plain_rng();
    let legacy=Projectile::new(ProjectileKind::PlayerArrow,a.player.eye(),Vec3::new(0.,0.,2.),1.).with_origin(ProjectileOrigin::Player);
    a.endgame.projectiles=vec![legacy;64];let rows=a.endgame.projectiles.clone();
    assert!(!a.ordinary_plain_right_release());assert_eq!(a.survival.inventory,inv);assert_eq!(a.survival.offhand(),off);
    assert_eq!(a.bow_draw.ordinary_plain_rng(),rng);assert_eq!(a.endgame.projectiles,rows);
    a.endgame.projectiles.clear();shot(&mut a);a.endgame.projectiles.splice(0..0,std::iter::repeat_n(legacy,64));
    tick(&mut a);assert_eq!(a.endgame.projectiles.iter().filter(|p|p.ordinary_plain_arrow.is_some()).count(),1);assert!(a.endgame.projectiles.len()<=64);drop(a);
    println!("ORDINARY_PLAIN_BOW_CONTROL_OK creative_legacy=1 enchanted_legacy=1 unsupported_offhand_legacy=1 main_ammo=1 offhand_only=1 cap_atomic_rng=1 overflow_native_kept=1");

    // Non-full contact: exact own named ammunition follows the old terminal
    // drop route, no claim of source parity for partial block embedding.
    let mut a=reset(&path,&pristine);
    for x in g.block.x-1..=g.block.x+1{a.world.set_block_quiet(IVec3::new(x,g.block.y,g.block.z),crate::block::STONE_SLAB_BOTTOM);}
    shot(&mut a);
    for _ in 0..15{if !a.endgame.projectiles.iter().any(|p|p.ordinary_plain_arrow.is_some()){break}tick(&mut a);}
    assert!(!a.endgame.projectiles.iter().any(|p|p.ordinary_plain_arrow.is_some()));assert_eq!(named_drops(&a,ammo),1);
    println!("ORDINARY_PLAIN_BOW_PARTIAL_FALLBACK_OK terminal_old_drop=1 exact_named=1 no_partial_parity_claim=1");
    Ok(())
}
