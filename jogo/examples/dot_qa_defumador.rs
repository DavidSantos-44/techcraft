use std::{collections::HashMap, path::PathBuf};
use jogo_voxel::{
    block::{AIR, CRAFTING_TABLE, FURNACE, SMOKER, STONE}, chunk::ChunkPos,
    furnace::{FurnaceKind,FurnaceState}, generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_FURNACE,ITEM_LOG,ITEM_RAW_BEEF,ITEM_RAW_IRON,ITEM_SMOKER},
    math::{IVec3,Vec3}, save::{load_game,save_game,PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, world::World,
};
fn main() -> Result<(),Box<dyn std::error::Error>>{
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_defumador <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,chunk));
    let floor=(4..=12).flat_map(|x|(4..=12).map(move |z|(x,z))).map(|(x,z)|world.surface_height(x,z)).max().unwrap()+3;
    for x in 4..=12 {for z in 4..=12 {for y in floor..=floor+4 {
        world.set_block_quiet(IVec3::new(x,y,z),if y==floor {STONE}else{AIR});
    }}}
    let stove=IVec3::new(9,floor+1,7);
    let smoker=IVec3::new(7,floor+1,7);
    world.set_block(stove,FURNACE);
    world.set_block(IVec3::new(8,floor+1,6),CRAFTING_TABLE);
    world.relight_positions(&[chunk]);
    let r=ItemRegistry::new();
    let stock=FurnaceState {
        input:Some(ItemStack::new(&r,ITEM_RAW_BEEF,16)),
        fuel:Some(ItemStack::new(&r,ITEM_COAL,2)),
        ..FurnaceState::new()
    };
    let pos=Vec3::new(8.5,(floor+1) as f32,9.5);
    let mut kit=SurvivalState::new();
    for (i,id,count) in [(0,ITEM_LOG,4),(1,ITEM_FURNACE,1),(2,ITEM_RAW_BEEF,16),(3,ITEM_RAW_IRON,3),(4,ITEM_COAL,2)] {
        kit.inventory.slots[i]=Some(ItemStack::new(&r,id,count));
    }
    let mut with_item=kit.clone();
    with_item.inventory.slots[7]=Some(ItemStack::new(&r,ITEM_SMOKER,1));
    let player=|s|PlayerSave::new(pos,0.,-0.15,pos,s);
    let regular=HashMap::from([(stove,stock)]);
    save_game(&world,&player(kit.clone()),&regular,&out.join("legacy-control.dvxl"))?;
    save_game(&world,&player(with_item),&regular,&out.join("item-only-for-old-reader.dvxl"))?;

    world.set_block(smoker,SMOKER);
    world.relight_positions(&[chunk]);
    let mut partial=stock;
    assert_eq!(partial.tick_for(FurnaceKind::Smoker,7.5,&r),1);
    let furnaces=HashMap::from([(stove,stock),(smoker,partial)]);
    let entry=create_world_entry(&out.join("mundos"),"QA defumador e forno comum",seed,GameMode::Survival.name())?;
    save_game(&world,&player(kit),&furnaces,&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.furnaces[&smoker],partial);
    assert_eq!(reopened.world.get_block(smoker),SMOKER);
    assert_eq!(reopened.versao,27);
    let mut resumed=reopened.furnaces[&smoker];
    assert_eq!(resumed.tick_for(FurnaceKind::Smoker,2.5,&r),1);
    let mut original=reopened.furnaces[&stove];
    assert_eq!(original.tick(5.,&r),0);
    assert_eq!(original.tick(5.,&r),1);
    println!("QA reabriu defumador {smoker:?}: 15 crus, carvão reserva 1, 1 pronto e 50% do próximo; terminou após 2,5 s simulados; forno comum 10 s.");
    Ok(())
}
