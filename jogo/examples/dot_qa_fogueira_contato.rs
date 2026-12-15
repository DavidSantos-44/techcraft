use jogo_voxel::{
    block::{AIR,CAMPFIRE_LIT,CAMPFIRE_UNLIT,GLOWSTONE,STONE}, campfire::CONTACT_TOP,
    chunk::ChunkPos, generation::generate_chunk, item::ItemRegistry, math::{IVec3,Vec3},
    physics::Player, save::{load_game,save_game,PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_fogueira_contato <pasta-nova>")?);
    if args.next().is_some() {return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let c=ChunkPos::new(0,0);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,c));
    for x in 1..=14 { for z in 3..=14 { for y in 146..=156 {
        let border=x==1||x==14||z==3||z==14;
        let id=if border || y<=148||y==156 {STONE}else{AIR};
        world.set_block_quiet(IVec3::new(x,y,z),id);
    } } }
    let lit=IVec3::new(5,149,7);
    let unlit=IVec3::new(11,149,7);
    world.set_block_quiet(lit,CAMPFIRE_LIT);
    world.set_block_quiet(unlit,CAMPFIRE_UNLIT);
    for x in [4,11] {
        world.set_block_quiet(IVec3::new(x,155,7),GLOWSTONE);
        world.set_block_quiet(IVec3::new(x,155,12),GLOWSTONE);
    }
    world.relight_positions(&[c]);
    let mut state=SurvivalState::new();state.hunger=16.0;
    let start=Vec3::new(8.5,149.,11.5);
    let entry=create_world_entry(&out.join("mundos"),"QA contato da fogueira",seed,GameMode::Survival.name())?;
    save_game(&world,&PlayerSave::new(start,0.,0.,start,state),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let registry=ItemRegistry::new();
    for (pos,wanted) in [(lit,14.),(unlit,20.)] {
        let mut s=back.player.as_ref().ok_or("sem jogador")?.survival.clone();
        let mut p=Player::new(Vec3::new(pos.x as f32+0.5,pos.y as f32+1.4,pos.z as f32+0.5));
        for _ in 0..60 {
            p.update(&back.world,Vec3::ZERO,false,false,0.05);
            s.tick_campfire_contact(&back.world,p.aabb(),0.05,&registry);
        }
        assert!(p.on_ground && (p.pos.y-(pos.y as f32+CONTACT_TOP)).abs()<0.001);
        assert_eq!(s.health,wanted);
        assert_eq!(s.fire_timer,0.);
    }
    println!("PASSOU contato após reabrir: acesa 20→14 em 3 s (queda incluída); apagada 20→20; sem pegar fogo.");
    Ok(())
}
