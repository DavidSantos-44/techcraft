use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{door_info,door_powered,AIR,LEVER_OFF,LEVER_ON,STONE},
    building::{place_door,toggle_door},chunk::{Chunk,ChunkPos},item::{ItemRegistry,ItemStack,ITEM_IRON_AXE},
    math::{IVec3,Vec3},redstone::Redstone,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let dir=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_porta_redstone <pasta-nova>")?);
    std::fs::create_dir(&dir)?;
    let seed=20261215;
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    let mut w=World::new(seed);
    for cp in chunks {w.insert_chunk(Chunk::new(cp));}
    let y=131;
    let floor=|x,z|IVec3::new(x,y-1,z);
    let lower=IVec3::new(15,y,8);
    let lever=IVec3::new(16,y+1,8);
    let control=IVec3::new(12,y,8);
    for x in 9..22 { for z in 4..15 {w.set_block_quiet(floor(x,z),STONE);} }
    w.set_block_quiet(lever,LEVER_ON);
    assert!(place_door(&mut w,lower,1)); // abre ao instalar no circuito.
    assert_eq!(toggle_door(&mut w,lower),Some(false)); // salva manualmente fechada com sinal.
    assert!(place_door(&mut w,control,1));
    assert_eq!(toggle_door(&mut w,control),Some(true));
    let above=lower+IVec3::new(0,1,0);
    assert_eq!(w.get_block(lever+IVec3::new(1,0,0)),AIR);
    for cp in chunks {w.relight_chunk(cp);}
    let feet=Vec3::new(15.7,y as f32,11.5);
    let reg=ItemRegistry::new();
    let mut state=SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_IRON_AXE,1));
    let player=PlayerSave::new(feet,0.,-0.10,feet,state);
    let entry=create_world_entry(&dir.join("mundos"),"QA Porta de madeira e redstone",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.versao,29);
    let mut w=reopened.world;
    let mut r=Redstone::new();
    r.revalidate_loaded_powered_rails(&w);
    r.tick(&mut w,0.05);
    assert!(door_powered(w.get_block(lower)) && door_powered(w.get_block(above)));
    assert_eq!(door_info(w.get_block(lower)),Some((false,false,1)));
    assert_eq!(door_info(w.get_block(control)),Some((false,true,1)));
    for (id,open) in [(LEVER_OFF,false),(LEVER_ON,true),(LEVER_OFF,false)] {
        w.set_block(lever,id);
        r.notify(lever);r.tick(&mut w,0.05);
        assert_eq!(door_info(w.get_block(lower)),Some((false,open,1)));
        assert_eq!(door_info(w.get_block(above)),Some((true,open,1)));
        assert_eq!(door_info(w.get_block(control)),Some((false,true,1)));
    }
    println!("Mundo v29 reaberto: porta manual fechada mantém estado sob sinal; duas metades seguem nova borda, controle manual não muda.");
    Ok(())
}
