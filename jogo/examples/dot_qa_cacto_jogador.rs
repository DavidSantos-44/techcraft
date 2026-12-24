use jogo_voxel::{
    block::{AIR,CACTUS,GLOWSTONE,SAND,STONE}, chunk::ChunkPos, generation::generate_chunk,
    item::ItemRegistry, math::{IVec3,Vec3}, physics::Player, save::{load_game,save_game,PlayerSave},
    shell::create_world_entry, survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("informe uma pasta nova")?);
    if args.next().is_some() {return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    for x in 1..=14 {for z in 3..=14 {for y in 146..=156 {
        let id=if x==1 || x==14 || z==3 || z==14 || y<=148 || y==156 {STONE}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    let cactus=IVec3::new(7,149,7);
    w.set_block_quiet(IVec3::new(7,148,7),SAND);
    w.set_block_quiet(cactus,CACTUS);
    // Degrau de salto a 2 blocos, sem parede encostada no cacto.
    w.set_block_quiet(IVec3::new(9,149,7),STONE);
    w.set_block_quiet(IVec3::new(6,155,9),GLOWSTONE);
    w.relight_positions(&[chunk]);
    let start=Vec3::new(7.5,149.,10.5);
    let mut state=SurvivalState::new(); state.hunger=16.;
    let e=create_world_entry(&out.join("mundos"),"QA toque no cacto",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(start,0.,0.,start,state),&HashMap::new(),&e.save_path)?;
    let b=load_game(&e.save_path)?;
    let state=b.player.ok_or("sem jogador")?;
    assert_eq!(b.world.get_block(cactus),CACTUS);
    assert_eq!(state.pos,start);
    let mut p=Player::new(state.pos);
    let mut s=state.survival;
    let r=ItemRegistry::new();
    let mut first=None;
    let mut hp_first=None;
    for n in 0..25 {
        p.update(&b.world,Vec3::new(0.,0.,-1.),false,false,0.05);
        let touch=p.touches_cactus(&b.world);
        s.tick_environment_rain(0.05,false,false,false,false,touch,&r);
        if touch && first.is_none(){first=Some(n);hp_first=Some(s.health);}
    }
    assert_eq!(hp_first,Some(19.));
    assert_ne!(p.pos.block_pos(),cactus);
    let before=s.health;
    for _ in 0..16 {
        p.update(&b.world,Vec3::new(0.,0.,1.),false,false,0.05);
        s.tick_environment_rain(0.05,false,false,false,false,p.touches_cactus(&b.world),&r);
    }
    assert_eq!(s.health,before);
    assert_eq!(s.fire_timer,0.);
    println!("QA reabriu cacto: 20→19 no primeiro contato lateral; ao afastar não perde vida.");
    Ok(())
}
