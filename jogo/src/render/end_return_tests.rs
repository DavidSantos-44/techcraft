use super::*;
use crate::block::{AIR, DRAGON_EGG, FINAL_FRAME_EYE, FINAL_PORTAL, STONE};
use crate::endgame::{final_frame_positions, final_portal_cells, stronghold_centers};
use crate::item::ITEM_IRON_INGOT;

const SEED: u64 = 91;
#[derive(Clone, Copy, Debug)]
enum Bed { Valid, Missing, Blocked, None }

fn enter(app: &mut App, c: IVec3) {
    let pos = Vec3::new(c.x as f32+0.5, c.y as f32+2.8125, c.z as f32-1.5);
    assert!(!player_in_final_portal(&app.world,pos));
    app.goto(ShellScreen::Playing);
    app.player=Player::new(pos);
    app.player.yaw=std::f32::consts::PI;
    app.fall_peak_y=pos.y;
    app.keys.insert(KeyCode::KeyW);
    for _ in 0..20 {
        app.update(0.05);
        if app.world.dimension==Dimension::Final {break;}
    }
    app.keys.clear();
    assert_eq!(app.world.dimension,Dimension::Final);
    assert_eq!(app.player.pos,FINAL_ARRIVAL);
    for _ in 0..5 {app.shell_after_draw();}
    assert_eq!(app.screen,ShellScreen::Playing);
}

fn scene(case: Bed) -> (App, Vec3, IVec3) {
    let mut app=App::build(AudioEngine::silent_for_test);
    app.base_seed=SEED;
    app.inactive.clear();
    app.world=World::new(SEED);
    app.survival=SurvivalState::new();
    let (x,y,z)=crate::generation::find_dry_spawn(SEED).unwrap();
    app.world_spawn=Vec3::new(x as f32+0.5,y as f32,z as f32+0.5);
    app.spawn=app.world_spawn;
    app.world.generate_area(ChunkPos::from_world(x,z),1);
    assert!(app.world.is_solid(app.world_spawn.block_pos()+IVec3::new(0,-1,0)));
    let center=stronghold_centers(SEED)[0];
    app.world.generate_area(ChunkPos::from_world(center.x,center.z),1);
    for p in final_frame_positions(center) {
        if app.world.get_block(p)!=FINAL_FRAME_EYE {
            assert!(crate::endgame::insert_eye(&mut app.world,p).is_some());
        }
    }
    assert!(final_portal_cells(center).into_iter().all(|p|app.world.get_block(p)==FINAL_PORTAL));
    let bed=IVec3::new(x+5,y+4,z+4);
    let head=bed+IVec3::new(0,0,1);
    if !matches!(case,Bed::None) {
        for p in [bed,head] {
            app.world.set_block(p+IVec3::new(0,-1,0),STONE);
            for dy in 0..=2 { app.world.set_block(p+IVec3::new(0,dy,0),AIR); }
        }
        assert!(crate::building::place_bed(&mut app.world,bed,1));
        app.player=Player::new(Vec3::new(bed.x as f32+0.5,bed.y as f32,bed.z as f32+1.5));
        app.try_sleep_in_bed(bed);
        assert_eq!(crate::building::registered_bed_foot(app.spawn),Some(bed));
    }
    let registered=app.spawn;
    match case {
        Bed::Missing=>{
            app.world.set_block(head,AIR);
            app.world.set_block(bed,AIR);
            assert_eq!(probe_bed_respawn(&app.world,registered),BedRespawnProbe::Missing);
        }
        Bed::Blocked=>{
            for x in -2..=2 { for z in -2..=2 {
                app.world.set_block(bed+IVec3::new(x,1,z),STONE);
                app.world.set_block(bed+IVec3::new(x,-1,z),STONE);
            }}
            assert_eq!(probe_bed_respawn(&app.world,registered),BedRespawnProbe::Obstructed);
        }
        Bed::Valid=>assert_eq!(probe_bed_respawn(&app.world,registered),BedRespawnProbe::Ready(registered)),
        Bed::None=>assert_eq!(probe_bed_respawn(&app.world,registered),BedRespawnProbe::NotBed),
    }
    app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_IRON_INGOT,7));
    app.survival.experience.add(127);
    app.survival.health=17.0;
    enter(&mut app,center);
    assert!(app.endgame.boss.is_some());
    // Checkpoint controlado de derrota, não luta completa.
    app.on_dragon_death(Vec3::new(0.,178.,0.));
    assert!(app.endgame.boss_defeated && app.endgame.exit_portal_built);
    (app,registered,center)
}

fn before_exit(app:&mut App) {
    let pos=Vec3::new(1.5,161.,-1.08);
    app.player=Player::new(pos);
    app.player.yaw=std::f32::consts::PI;
    app.fall_peak_y=pos.y;
}
fn walk_exit(app:&mut App) {
    app.update(0.05);
    assert_eq!(app.world.dimension,Dimension::Final);
    assert!(!app.portal_travel.needs_exit && !player_in_final_portal(&app.world,app.player.pos));
    app.keys.insert(KeyCode::KeyW);
    app.update(0.05);
    app.keys.clear();
    assert_eq!(app.world.dimension,Dimension::Overworld);
    for _ in 0..5 {app.shell_after_draw();}
    assert_eq!(app.screen,ShellScreen::Playing);
}
fn state(app:&App) {
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),7);
    assert_eq!(app.survival.experience.total,127);
    assert_eq!(app.survival.health,17.0);
}
fn rewards(orbs:&[XpOrb])->(usize,u32) {(orbs.len(),orbs.iter().map(|o|o.amount).sum())}

#[test]
fn retorno_end_cama_removida_bloqueada_valida_e_sem_cama() {
    for case in [Bed::Missing,Bed::Blocked,Bed::Valid,Bed::None] {
        let (mut app,registered,_)=scene(case);
        before_exit(&mut app);
        walk_exit(&mut app);
        eprintln!("{case:?} retorno={:?} antigo={registered:?} inicial={:?}",app.player.pos,app.world_spawn);
        let expected=if matches!(case,Bed::Valid) {registered} else {app.world_spawn};
        assert_eq!(app.player.pos,expected);
        if !matches!(case,Bed::Valid) {
            assert!(app.world.is_solid(expected.block_pos()+IVec3::new(0,-1,0)));
        }
        assert_eq!(app.spawn,if matches!(case,Bed::Missing) {app.world_spawn} else {registered});
        assert_eq!(app.player.vel,Vec3::ZERO);
        state(&app);
    }
}

#[test]
fn retorno_end_reabre_e_reentra_sem_repetir_recompensas() {
    let (mut app,registered,center)=scene(Bed::Valid);
    let original=rewards(&app.orbs);
    assert!(original.0>0 && original.1>0);
    before_exit(&mut app);
    walk_exit(&mut app);
    let tmp=std::env::temp_dir().join(format!("techcraft-retorno-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&tmp).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup { fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);} }
    let _clean=Cleanup(tmp.clone());
    let entry=crate::shell::create_world_entry(&tmp,"retorno",SEED,"Sobrevivência").unwrap();
    app.current_world=Some(entry.clone());
    assert!(app.save_game());
    let mut reopened=App::build(AudioEngine::silent_for_test);
    reopened.load_save_from(&entry.save_path).unwrap();
    assert_eq!(reopened.world.dimension,Dimension::Overworld);
    assert_eq!(reopened.player.pos,registered);
    state(&reopened);
    let end=reopened.inactive.iter().find(|d|d.dimension==Dimension::Final).unwrap();
    assert!(end.endgame.boss_defeated && end.endgame.exit_portal_built && end.endgame.boss.is_none());
    assert_eq!(rewards(&end.orbs),original);
    entra_reaberto(&mut reopened,center,original);
    before_exit(&mut reopened);
    walk_exit(&mut reopened);
    assert_eq!(reopened.player.pos,registered);
    state(&reopened);
    eprintln!("7 ferros, 127 XP carregado e 17 HP; {} orbes preservados ({} XP), 1 ovo + 8 células da saída.",original.0,original.1);
}
fn entra_reaberto(app:&mut App,center:IVec3,original:(usize,u32)) {
    enter(app,center);
    assert!(app.endgame.boss_defeated && app.endgame.exit_portal_built && app.endgame.boss.is_none());
    assert_eq!(rewards(&app.orbs),original);
    let y=crate::endgame::FINAL_ISLAND_TOP_Y;
    assert_eq!(app.world.get_block(IVec3::new(0,y+5,0)),DRAGON_EGG);
    assert_eq!((-1..=1).flat_map(|z|(-1..=1).map(move|x| IVec3::new(x,y+1,z)))
        .filter(|&p|app.world.get_block(p)==FINAL_PORTAL).count(),8);
}

#[test]
#[ignore="cria mundos de QA somente em pasta nova indicada pelo operador"]
fn gera_qa_retorno_end() {
    let path=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_QA_RETORNO_END").expect("indique pasta nova de QA"));
    std::fs::create_dir(&path).expect("nunca sobrescrever um save");
    for (name,case) in [("QA retorno cama removida",Bed::Missing),("QA retorno cama valida",Bed::Valid),("QA retorno cama bloqueada",Bed::Blocked)] {
        let (mut app,registered,_)=scene(case);
        before_exit(&mut app);
        let entry=crate::shell::create_world_entry(&path,name,SEED,"Sobrevivência").unwrap();
        app.current_world=Some(entry.clone());
        assert!(app.save_game());
        let mut reopen=App::build(AudioEngine::silent_for_test);
        reopen.load_save_from(&entry.save_path).unwrap();
        reopen.goto(ShellScreen::Playing);
        assert_eq!(reopen.world.dimension,Dimension::Final);
        walk_exit(&mut reopen);
        assert_eq!(reopen.player.pos,if matches!(case,Bed::Valid) {registered} else {reopen.world_spawn});
        state(&reopen);
        eprintln!("{name}: {:?} ({}, {} bytes)",reopen.player.pos,entry.slug,std::fs::metadata(&entry.save_path).unwrap().len());
    }
}
