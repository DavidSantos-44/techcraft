use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{stairs_block,AIR,STONE},building::{place_ladder,prune_ladders_at_support},
    chunk::ChunkPos,generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_IRON_PICKAXE,ITEM_LADDER},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
const SEED:u64=20261215;
const Y:i32=152;
const WEST:IVec3=IVec3::new(-1,0,0);
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_escada_face_firme <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let mut w=World::new(SEED);
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    for cp in chunks { w.insert_chunk(generate_chunk(SEED,cp)); }
    for x in 11..22 {for z in 4..15 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for dy in 0..8 { w.set_block_quiet(IVec3::new(x,Y+dy,z),AIR); }
    }}
    for y in Y..Y+5 {
        let support=IVec3::new(16,y,8);
        w.set_block_quiet(support,stairs_block(true,3));
        if y>Y { assert_eq!(place_ladder(&mut w,support,WEST),Some(support+WEST)); }
    }
    let wrong=IVec3::new(16,Y,10);
    w.set_block_quiet(wrong,stairs_block(true,2));
    for cp in chunks {w.relight_chunk(cp);}
    let pos=Vec3::new(13.5,Y as f32,8.5);
    let mut view=Player::new(pos);
    view.yaw=-std::f32::consts::FRAC_PI_2; view.pitch=-0.45;
    let reg=ItemRegistry::new();
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_LADDER,4));
    state.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_IRON_PICKAXE,1));
    let player=PlayerSave::new(pos,view.yaw,view.pitch,pos,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Escada de mao na face alta",SEED,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,16);
    let mut w=back.world;
    let hit=raycast(&w,view.eye(),view.look_dir(),5.).unwrap();
    assert_eq!(hit.block,IVec3::new(16,Y,8));
    assert_eq!(hit.normal,WEST);
    assert_eq!(place_ladder(&mut w,hit.block,hit.normal),Some(hit.block+WEST));
    assert!(place_ladder(&mut w,wrong,WEST).is_none());
    for _ in 0..60 { view.update(&w,Vec3::new(1.,0.,0.),false,false,0.02); }
    assert!(view.on_ladder && view.pos.y>Y as f32+1.5);
    w.set_block_quiet(hit.block,AIR);
    assert_eq!(prune_ladders_at_support(&mut w,hit.block),vec![hit.block+WEST]);
    assert!(prune_ladders_at_support(&mut w,hit.block).is_empty());
    println!("Save v16 reaberto: mira correta, colocou face alta, rejeitou face baixa, subiu e removeu só a peça sem apoio.");
    Ok(())
}
