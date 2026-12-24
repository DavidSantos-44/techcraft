use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{repeater_block,LEVER_OFF,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,REDSTONE_TORCH_OFF,REDSTONE_TORCH_ON,STONE},
    chunk::{Chunk,ChunkPos},item::{ItemRegistry,ItemStack,ITEM_IRON_PICKAXE},
    math::{IVec3,Vec3},redstone::Redstone,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=131;
fn p(x:i32,y:i32,z:i32)->IVec3 { IVec3::new(x,Y+y,z) }
fn main()->Result<(),Box<dyn std::error::Error>>{
    let dir=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_tocha_redstone <pasta-nova>")?);
    std::fs::create_dir(&dir)?;
    let seed=20261215;
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    let mut w=World::new(seed);
    for cp in chunks {w.insert_chunk(Chunk::new(cp));}
    for x in 10..23 { for z in 4..15 {w.set_block_quiet(p(x,-1,z),STONE);} }
    let (support,torch,rep,lever,lamp)=(p(15,0,8),p(15,1,8),p(16,0,8),p(17,0,8),p(14,1,8));
    for (cell,id) in [(support,STONE),(torch,REDSTONE_TORCH_ON),(rep,repeater_block(3,1,false)),(lever,LEVER_OFF),(lamp,REDSTONE_LAMP_ON)] {
        w.set_block_quiet(cell,id);
    }
    for cp in chunks {w.relight_chunk(cp);}
    let feet=Vec3::new(16.3,Y as f32,11.6);
    let reg=ItemRegistry::new();
    let mut state=SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_IRON_PICKAXE,1));
    let player=PlayerSave::new(feet,0.,-0.2,feet,state);
    let entry=create_world_entry(&dir.join("mundos"),"QA Tocha de redstone de chao",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.versao,16);
    let mut w=reopened.world;
    let mut r=Redstone::new();
    r.revalidate_loaded_powered_rails(&w);r.tick(&mut w,0.05);
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
    for (on, expected) in [(true,REDSTONE_TORCH_OFF),(false,REDSTONE_TORCH_ON)] {
        assert_eq!(r.toggle_lever(&mut w,lever),Some(on));
        for _ in 0..5 {r.tick(&mut w,0.05);}
        assert_eq!(w.get_block(torch),expected);
        assert_eq!(w.get_block(lamp),if on {REDSTONE_LAMP_OFF} else {REDSTONE_LAMP_ON});
    }
    println!("Mundo v16 reaberto; repetidor na costura inverte tocha de chão e lâmpada nos dois sentidos.");
    Ok(())
}
