use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{comparator_block,comparator_state,wire_block,wire_power,AIR,FURNACE,
        REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,STONE},
    chunk::ChunkPos,furnace::FurnaceState,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_IRON_INGOT,ITEM_RAW_IRON},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,redstone::Redstone,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=152;
fn p(x:i32,z:i32)->IVec3{IVec3::new(x,Y,z)}
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_comparador_forno <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 4..14 {for z in 4..14 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for y in Y..Y+7{w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    for z in [7,10] {
        w.set_block_quiet(p(8,z),FURNACE);
        w.set_block_quiet(p(9,z),comparator_block(2,false,0));
        w.set_block_quiet(p(10,z),wire_block(0));
        w.set_block_quiet(p(11,z),REDSTONE_LAMP_OFF);
    }
    w.relight_chunk(cp);
    let feet=Vec3::new(8.5,Y as f32,9.2);
    let mut view=Player::new(feet);
    view.pitch=-0.46;
    let items=ItemRegistry::new();
    let raw=ItemStack::new(&items,ITEM_RAW_IRON,64);
    let coal=ItemStack::new(&items,ITEM_COAL,64);
    let result=ItemStack::new(&items,ITEM_IRON_INGOT,64);
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(raw);
    state.inventory.slots[1]=Some(coal);
    let full=FurnaceState{input:Some(raw),fuel:Some(coal),output:Some(result),..FurnaceState::new()};
    let stock=HashMap::from([(p(8,7),FurnaceState::new()),(p(8,10),full)]);
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Comparador de fornalha",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&stock,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let mut w=back.world;let mut f=back.furnaces;
    assert_eq!(raycast(&w,view.eye(),view.look_dir(),5.).unwrap().block,p(8,7));
    let mut red=Redstone::new();
    red.revalidate_loaded_powered_rails(&w);
    let settle=|r:&mut Redstone,w:&mut World,f:&HashMap<IVec3,FurnaceState>|{
        for _ in 0..20 {r.tick_for_furnaces(w,0.05,f,&items);}
        assert_eq!(r.pending(),0);
    };
    settle(&mut red,&mut w,&f);
    assert_eq!(comparator_state(w.get_block(p(9,7))).unwrap().output,0);
    assert_eq!(comparator_state(w.get_block(p(9,10))).unwrap().output,15);
    f.get_mut(&p(8,7)).unwrap().input=Some(raw);
    red.notify_furnace_inventory(&w,p(8,7));
    settle(&mut red,&mut w,&f);
    assert_eq!(wire_power(w.get_block(p(10,7))),Some(5));
    assert_eq!(w.get_block(p(11,7)),REDSTONE_LAMP_ON);
    f.get_mut(&p(8,7)).unwrap().input=None;
    red.notify_furnace_inventory(&w,p(8,7));
    settle(&mut red,&mut w,&f);
    assert_eq!(w.get_block(p(11,7)),REDSTONE_LAMP_OFF);
    println!("QA Comparador de fornalha: mira no forno, outro forno cheio reabre em 15; parcial 5 e retirada 0 no fio real.");
    Ok(())
}
