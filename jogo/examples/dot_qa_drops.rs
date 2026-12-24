//! Mundo original: itens no chão, 36 slots cheios e uma bancada.
use jogo_voxel::{
    block::{AIR,CRAFTING_TABLE,PLANKS},
    chunk::ChunkPos,
    drops::{update_drops,DroppedItem},
    generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BUCKET,ITEM_DIAMOND,ITEM_DIRT},
    math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,
    survival::{GameMode,SurvivalState},
    world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut a=std::env::args_os().skip(1);
    let target=PathBuf::from(a.next().ok_or("use dot_qa_drops <pasta-nova>")?);
    if a.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&target)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,cp));
    let y=(4..=12).flat_map(|z|(4..=12).map(move|x|(x,z)))
        .map(|(x,z)|world.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 4..=12 {for x in 4..=12 {
        world.set_block_quiet(IVec3::new(x,y,z),PLANKS);
        world.set_block_quiet(IVec3::new(x,y+1,z),AIR);
        world.set_block_quiet(IVec3::new(x,y+2,z),AIR);
    }}
    world.set_block_quiet(IVec3::new(6,y+1,7),CRAFTING_TABLE);
    world.relight_positions(&[cp]);
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    p.inventory.slots.fill(Some(ItemStack::new(&items,ITEM_DIRT,64)));
    let pos=Vec3::new(8.5,(y+1) as f32,8.55);
    let primary=DroppedItem::new(ItemStack::new(&items,ITEM_DIAMOND,4),Vec3::new(8.5,pos.y+0.15,7.55),Vec3::ZERO);
    let secondary=DroppedItem::new(ItemStack::new(&items,ITEM_BUCKET,3),Vec3::new(9.1,pos.y+0.15,7.55),Vec3::ZERO);
    world.set_drop_records(&[primary,secondary],&items).map_err(|e|format!("{e:?}"))?;
    let entry=create_world_entry(&target.join("mundos"),"QA itens no chão",seed,GameMode::Survival.name())?;
    save_game(&world,&PlayerSave::new(pos,0.,-0.60,pos,p),&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    let mut bag=back.player.ok_or("sem jogador")?.survival.inventory;
    let mut floor=back.world.take_drop_records();
    assert_eq!(floor.len(),2);
    assert!(back.world.take_drop_records().is_empty(),"restauração só uma vez");
    for _ in 0..22 { assert_eq!(update_drops(&mut floor,&back.world,pos,&mut bag,&items,0.05),0); }
    assert_eq!(floor.iter().map(|d|d.stack.count).sum::<u8>(),7);
    bag.slots[0]=None;bag.slots[1]=None;
    let picked=update_drops(&mut floor,&back.world,Vec3::new(8.8,pos.y,7.7),&mut bag,&items,0.05);
    assert_eq!(picked,7);
    assert!(floor.is_empty());
    assert_eq!(update_drops(&mut floor,&back.world,pos,&mut bag,&items,0.05),0);
    let count=|item|bag.slots.iter().flatten().filter(|s|s.item==item).map(|s|s.count).sum::<u8>();
    assert_eq!(count(ITEM_DIAMOND),4);
    assert_eq!(count(ITEM_BUCKET),3);
    println!("QA itens no chão: 36 slots cheios; 4 diamantes + 3 baldes reabertos; 7 recolhidos após liberar espaço, 0 duplicados.");
    Ok(())
}
