//! Bancada descartável: bloco/inventário e circuito, sem áudio ou arte
//! da Mojang no mundo preparado. Catálogo, tex e som vêm do Java local.
use jogo_voxel::{block::{AIR,STONE,CRAFTING_TABLE,REDSTONE_LAMP_OFF,FINAL_FRAME,FINAL_FRAME_EYE,comparator_block},
    chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},
    item::{ItemRegistry,ItemStack,ITEM_PLANKS,ITEM_DIAMOND,ITEM_WOODEN_AXE,ITEM_EYE_OF_ENDER},
    jukebox::{JUKEBOX_BLOCK,disc_id},save::{PlayerSave,SaveExtras,save_game_with_discoveries,load_game},
    shell::create_world_entry,survival::{GameMode,SurvivalState},weather::Weather,world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_jukebox <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=67101;let cp=ChunkPos::new(0,0);
    let mut world=World::new(seed);world.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=148{
        world.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    let box_pos=IVec3::new(6,141,7);let cmp=box_pos+IVec3::new(1,0,0);
    world.set_block_quiet(box_pos,JUKEBOX_BLOCK);
    world.set_block_quiet(cmp,comparator_block(2,false,0));
    world.set_block_quiet(cmp+IVec3::new(1,0,0),REDSTONE_LAMP_OFF);
    world.set_block_quiet(IVec3::new(4,141,7),CRAFTING_TABLE);
    // Dois estados lado a lado, no MESMO mundo descartável. O jogador
    // compara a moldura vazia com a preenchida e pode inserir seu olho.
    let frame_empty=IVec3::new(10,141,7);let frame_eye=IVec3::new(12,141,7);
    world.set_block_quiet(frame_empty,FINAL_FRAME);
    world.set_block_quiet(frame_eye,FINAL_FRAME_EYE);
    world.relight_chunk(cp);
    let items=ItemRegistry::new();let mut s=SurvivalState::new();
    for (i,(item,count)) in [(disc_id("cat").unwrap(),1),(disc_id("13").unwrap(),1),
        (ITEM_PLANKS,16),(ITEM_DIAMOND,1),(ITEM_WOODEN_AXE,1),(ITEM_EYE_OF_ENDER,2)].into_iter().enumerate(){
        s.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let pos=Vec3::new(6.5,141.,10.5);
    let entry=create_world_entry(&out.join("mundos"),"QA toca-discos e molduras",seed,GameMode::Survival.name())?;
    let (furnaces,chests,timers,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,
        anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    save_game_with_discoveries(seed,&world,&PlayerSave::new(pos,0.,-0.1,pos,s),&extras,&[],
        &Weather::new(seed),None,&Default::default(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;assert_eq!(back.versao,67);
    assert_eq!(back.world.get_block(box_pos),JUKEBOX_BLOCK);
    assert_eq!(back.world.get_block(cmp),comparator_block(2,false,0));
    assert_eq!(back.world.get_block(cmp+IVec3::new(1,0,0)),REDSTONE_LAMP_OFF);
    assert!(back.world.jukebox_record(box_pos).is_none());
    assert_eq!(back.world.get_block(frame_empty),FINAL_FRAME);
    assert_eq!(back.world.get_block(frame_eye),FINAL_FRAME_EYE);
    let s=back.player.unwrap().survival;
    assert_eq!(s.inventory.slots[0].unwrap().item,disc_id("cat").unwrap());
    assert_eq!(s.inventory.slots[1].unwrap().item,disc_id("13").unwrap());
    assert_eq!(s.inventory.slots[2].unwrap().count,16);
    assert_eq!(s.inventory.slots[5],Some(ItemStack::new(&items,ITEM_EYE_OF_ENDER,2)));
    println!("JUKEBOX_QA_PREPARE_OK boxes=1 comparator=1 lamp=1 discs=2 recipe=1 resources=runtime reopens=1 frames_empty=1 frames_eye=1");
    Ok(())
}
