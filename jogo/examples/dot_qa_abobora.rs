//! Horta isolada de Sobrevivência sem leitura de mundos do jogador.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,FARMLAND,GRASS,PUMPKIN,PUMPKIN_STEM_0,CRAFTING_TABLE},
    chunk::ChunkPos,generation::generate_chunk,farming::plant_crop,crafting::{recipes,CraftingGrid},
    item::{ItemRegistry,ItemStack,ITEM_SHEARS,ITEM_PUMPKIN_SEEDS,ITEM_BONE_MEAL,
        ITEM_TORCH,ITEM_CARVED_PUMPKIN,ITEM_JACK_O_LANTERN},math::{IVec3,Vec3},
    physics::Player,pumpkin::{block_for_face,carve},raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::{create_world_entry,list_worlds},
    survival::{GameMode,SurvivalState},world::World};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_abobora <pasta-nova>")?);
    if args.next().is_some(){return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 4..13 {for z in 4..13 {
        w.set_block_quiet(IVec3::new(x,151,z),GRASS);
        for y in 152..=158 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    let pumpkin=IVec3::new(8,152,7);
    let table=IVec3::new(9,152,8);
    let plant=IVec3::new(6,152,8);
    let land=IVec3::new(7,151,8);
    w.set_block_quiet(pumpkin,PUMPKIN);
    w.set_block_quiet(table,CRAFTING_TABLE);
    w.set_block_quiet(land,FARMLAND);
    w.set_block_quiet(plant+IVec3::new(0,-1,0),FARMLAND);
    w.set_block_quiet(plant,jogo_voxel::block::crop_block(PUMPKIN_STEM_0,3));
    w.relight_chunk(cp);
    let r=ItemRegistry::new();
    let mut state=SurvivalState::new();
    for (i,item,count) in [(0,ITEM_SHEARS,1),(1,ITEM_PUMPKIN_SEEDS,4),(2,ITEM_BONE_MEAL,6),(3,ITEM_TORCH,4)] {
        state.inventory.slots[i]=Some(ItemStack::new(&r,item,count));
    }
    let feet=Vec3::new(8.5,152.,10.);
    let mut camera=Player::new(feet);
    camera.pitch=-0.39;
    let player=PlayerSave::new(feet,camera.yaw,camera.pitch,feet,state.clone());
    let worlds=out.join("mundos");
    let entry=create_world_entry(&worlds,"QA Horta de abóbora",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.player.as_ref(),Some(&player));
    let mut a=back.world;
    let hit=raycast(&a,camera.eye(),camera.look_dir(),5.).unwrap();
    assert_eq!(hit.block,pumpkin);
    assert_eq!(carve(&mut a,hit.block,hit.normal,camera.look_dir(),&mut state,&r).unwrap().count,4);
    assert_eq!(state.inventory.held().unwrap().durability,Some(237));
    assert!(carve(&mut a,hit.block,hit.normal,camera.look_dir(),&mut state,&r).is_none());
    assert!(plant_crop(&mut a,land+IVec3::new(0,1,0),ITEM_PUMPKIN_SEEDS));
    let mut g=CraftingGrid::new(2,2);
    g.cells[0]=Some(ItemStack::new(&r,ITEM_CARVED_PUMPKIN,1));
    g.cells[2]=Some(ItemStack::new(&r,ITEM_TORCH,1));
    assert_eq!(g.craft_once(&recipes(),&r).unwrap().item,ITEM_JACK_O_LANTERN);
    a.set_block(table+IVec3::new(1,0,0),block_for_face(true,0));
    assert_eq!(a.get_light(table+IVec3::new(1,0,0)).1,15);
    assert_eq!(list_worlds(&worlds).into_iter().map(|w|w.name).collect::<Vec<_>>(),vec!["QA Horta de abóbora"]);
    println!("QA Horta de abóbora: Sobrevivência; na mira, corte uma vez (4 sementes, 238→237), terra arada aceita semente, lanterna emite 15.");
    Ok(())
}
