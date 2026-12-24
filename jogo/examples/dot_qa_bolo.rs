//! Cozinha original de QA: gera apenas um mundo próprio da prévia.
use jogo_voxel::{
    block::{AIR,CRAFTING_TABLE,PLANKS},
    cake::{eat,place},
    chunk::ChunkPos,
    crafting::{recipes,CraftingGrid},
    generation::generate_chunk,
    item::{ItemId,ItemRegistry,ItemStack,ITEM_BUCKET,ITEM_CAKE,ITEM_EGG,ITEM_MILK_BUCKET,ITEM_SUGAR,ITEM_WHEAT},
    math::{IVec3,Vec3},
    save::{game_from_bytes,save_game,world_to_bytes,PlayerSave},
    shell::create_world_entry,
    survival::{GameMode,SurvivalState},
    world::World,
};
use std::{collections::HashMap,path::PathBuf};

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut a=std::env::args_os().skip(1);
    let target=PathBuf::from(a.next().ok_or("use dot_qa_bolo <pasta-nova>")?);
    if a.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&target)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,cp));
    let y=(5..=11).flat_map(|z|(5..=11).map(move|x|(x,z)))
        .map(|(x,z)|world.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 5..=11 {for x in 5..=11 {
        world.set_block_quiet(IVec3::new(x,y,z),PLANKS);
        world.set_block_quiet(IVec3::new(x,y+1,z),AIR);
        world.set_block_quiet(IVec3::new(x,y+2,z),AIR);
    }}
    world.set_block_quiet(IVec3::new(8,y+1,6),CRAFTING_TABLE);
    world.relight_positions(&[cp]);
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    p.hunger=6.;
    p.saturation=0.;
    for (i,(item,count)) in [(ITEM_MILK_BUCKET,1),(ITEM_MILK_BUCKET,1),(ITEM_MILK_BUCKET,1),
        (ITEM_SUGAR,2),(ITEM_EGG,1),(ITEM_WHEAT,3)].into_iter().enumerate(){
        p.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let pos=Vec3::new(8.5,(y+1) as f32,8.95);
    let slot=PlayerSave::new(pos,0.,-0.39,pos,p.clone());
    let entry=create_world_entry(&target.join("mundos"),"QA bolo na bancada",seed,GameMode::Survival.name())?;
    save_game(&world,&slot,&HashMap::new(),&entry.save_path)?;

    let mut grid=CraftingGrid::new(3,3);
    let recipe:[ItemId;9]=[ITEM_MILK_BUCKET,ITEM_MILK_BUCKET,ITEM_MILK_BUCKET,ITEM_SUGAR,ITEM_EGG,ITEM_SUGAR,ITEM_WHEAT,ITEM_WHEAT,ITEM_WHEAT];
    for (i,item) in recipe.into_iter().enumerate(){grid.cells[i]=Some(ItemStack::new(&items,item,1));}
    let output=grid.craft_once_with_remainders(&recipes(),&items).ok_or("receita não produziu bolo")?;
    assert_eq!(output.output.item,ITEM_CAKE);
    assert!(output.overflow.is_empty());
    assert_eq!(grid.cells.iter().flatten().filter(|s|s.item==ITEM_BUCKET).map(|s|s.count).sum::<u8>(),3);
    let tile=IVec3::new(8,y+1,8);
    assert!(place(&mut world,tile));
    assert!(eat(&mut world,&mut p,tile));
    assert!(eat(&mut world,&mut p,tile));
    assert!(eat(&mut world,&mut p,tile));
    assert_eq!(p.hunger,12.);
    let persisted=game_from_bytes(&world_to_bytes(&world))?;
    world=persisted.world;
    assert_eq!(jogo_voxel::block::cake_bites(world.get_block(tile)),Some(3));
    for _ in 3..7 { assert!(eat(&mut world,&mut p,tile)); }
    assert_eq!(p.hunger,20.);
    assert_eq!(world.get_block(tile),AIR);
    println!("QA bolo na bancada: 1 bolo, 3 baldes devolvidos, 3 fatias persistidas, 7 fatias no total, fome 6→20.");
    Ok(())
}
