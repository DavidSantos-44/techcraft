use jogo_voxel::{block::{AIR,STONE,REDSTONE_LAMP_OFF,LEVER_OFF},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_OBSERVER,ITEM_STONE,ITEM_WOODEN_PICKAXE,ITEM_WATER_BOTTLE,ITEM_BLAZE_POWDER,ITEM_NETHER_WART},
    observer as o,save::{save_game,load_game,PlayerSave,SAVE_VERSION_OBSERVER},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_observador <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let seed=59101;
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=147{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    // O botão/alavanca na face é instalado ANTES do observador; nenhum
    // pulso inicial artificial. A lâmpada está na face oposta.
    let h=IVec3::new(6,141,7);
    w.set_block_quiet(h+o::offset(1),LEVER_OFF);
    w.set_block_quiet(h+o::offset(0),REDSTONE_LAMP_OFF);
    w.set_block_quiet(h,o::block(1,false));
    // Vertical: colocar/quebrar bloco junto à face superior. O condutor
    // embaixo entrega ao lado; o observador não é um emissor omnidirecional.
    let v=IVec3::new(11,143,7);
    w.set_block_quiet(v+o::offset(5),STONE);
    w.set_block_quiet(v+o::offset(5)+o::offset(3),REDSTONE_LAMP_OFF);
    w.set_block_quiet(v,o::block(4,false));
    // Suporte de poções na mesma cena, ao lado esquerdo da entrada.
    let b=IVec3::new(4,141,9);
    w.set_block_quiet(b+o::offset(1),jogo_voxel::block::BREWING_STAND);
    w.set_block_quiet(b+o::offset(0),REDSTONE_LAMP_OFF);
    w.set_block_quiet(b,o::block(1,false));
    w.relight_chunk(cp);
    let p=Vec3::new(6.5,141.,11.5);
    let mut s=SurvivalState::new();let items=ItemRegistry::new();
    for (i,(item,count)) in [(ITEM_OBSERVER,8),(ITEM_STONE,16),(ITEM_WOODEN_PICKAXE,1),(ITEM_WATER_BOTTLE,1),(ITEM_BLAZE_POWDER,2),(ITEM_NETHER_WART,2)].into_iter().enumerate(){
        s.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let entry=create_world_entry(&out.join("mundos"),"QA observador",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(p,0.,-0.1,p,s),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,SAVE_VERSION_OBSERVER);
    assert_eq!(back.world.get_block(h),o::block(1,false));
    assert_eq!(back.world.get_block(v),o::block(4,false));
    assert_eq!(back.world.get_block(b),o::block(1,false));
    assert_eq!(back.world.get_block(b+o::offset(1)),jogo_voxel::block::BREWING_STAND);
    println!("OBSERVER_PREPARE_OK horizontal=1 vertical=1 brewing=1 unloaded=0 reopened=1");
    Ok(())
}
