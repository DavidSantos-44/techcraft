use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{repeater_block,wire_block,wire_power,AIR,GLASS,GLOWSTONE,LEVER_OFF,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,STONE},
    chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},physics::Player,redstone::Redstone,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=152;
fn p(x:i32,z:i32)->IVec3{IVec3::new(x,Y,z)}
fn settle(rs:&mut Redstone,w:&mut World){
    for _ in 0..40 {
        rs.tick(w,0.05);
        if rs.pending()==0 {return;}
    }
    panic!("fila da cena não convergiu");
}
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_fio_sem_relight <pasta-nova>")?);
    if args.next().is_some(){ return Err("informe só uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..14 {for z in 1..15 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for y in Y..Y+8 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    for z in [3,6,9,12] {w.set_block_quiet(p(4,z),LEVER_OFF);}
    for z in [3,9,12] {w.set_block_quiet(p(5,z),repeater_block(2,2,false));}
    w.set_block_quiet(p(5,6),wire_block(0));
    for z in [3,6,12] {w.set_block_quiet(p(6,z),STONE);}
    w.set_block_quiet(p(6,9),GLASS);
    w.set_block_quiet(p(7,12),STONE);
    for pos in [p(7,3),p(6,7),p(7,9),p(8,12)] {w.set_block_quiet(pos,wire_block(0));}
    for pos in [p(8,3),p(7,6),p(8,9),p(9,12)] {w.set_block_quiet(pos,REDSTONE_LAMP_OFF);}
    // Mesmo chunk da linha forte: luz real removida durante o recuo.
    let glow=p(7,2);
    w.set_block_quiet(glow,GLOWSTONE);
    w.relight_chunk(cp);
    let feet=Vec3::new(4.5,Y as f32,14.2);
    let mut view=Player::new(feet);
    view.pitch=-0.57;
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,SurvivalState::new());
    let entry=create_world_entry(&out.join("mundos"),"QA Fio sem relight",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?.world;
    let mut rs=Redstone::new();
    for z in [3,6,9,12] {rs.toggle_lever(&mut back,p(4,z));}
    settle(&mut rs,&mut back);
    let assert_active=|world:&World| {
        assert_eq!(wire_power(world.get_block(p(7,3))),Some(15));
        for pos in [p(8,3),p(7,6)] {assert_eq!(world.get_block(pos),REDSTONE_LAMP_ON);}
        for pos in [p(6,7),p(7,9),p(8,12)] {assert_eq!(wire_power(world.get_block(pos)),Some(0));}
        for pos in [p(8,9),p(9,12)] {assert_eq!(world.get_block(pos),REDSTONE_LAMP_OFF);}
    };
    assert_active(&back);
    let scratch=out.join("teste-reabertura.dvxl");
    save_game(&back,&player,&HashMap::new(),&scratch)?;
    let mut restored=load_game(&scratch)?.world;
    assert_active(&restored);
    let mut fresh=Redstone::new();
    fresh.revalidate_loaded_powered_rails(&restored);
    settle(&mut fresh,&mut restored);
    assert_active(&restored);
    for z in [3,6,9,12] {fresh.toggle_lever(&mut restored,p(4,z));}
    fresh.tick(&mut restored,0.05);
    assert_eq!(restored.get_light(glow).1,15);
    restored.set_block(glow,AIR);
    settle(&mut fresh,&mut restored);
    assert_eq!(restored.get_block(glow),AIR);
    assert_eq!(restored.get_light(glow).1,0);
    for pos in [p(8,3),p(7,6)] {assert_eq!(restored.get_block(pos),REDSTONE_LAMP_OFF);}
    std::fs::remove_file(scratch)?;
    println!("QA Fio sem relight: 4 estações, forte 15 e lâmpada, fraco só lâmpada, vidro e pedra dupla 0; ativo reaberto, revalidado e desligado; glowstone retirada no recuo do sinal 15→0 sem reaparecer.");
    Ok(())
}
