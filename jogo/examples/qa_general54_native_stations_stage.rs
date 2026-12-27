//! One ordinary, disposable Survival world, no signed QA scopes or assets.
use jogo_voxel::{block::{AIR,STONE,GRINDSTONE,CRAFTING_TABLE,BlockId},chunk::ChunkPos,
    generation::{find_dry_spawn,terrain_height},item::{ItemRegistry,ItemStack,ITEM_IRON_PICKAXE,ITEM_ENCHANTED_BOOK,ITEM_PURPUR_BLOCK,ITEM_IRON_INGOT,ITEM_STONE,ITEM_WOODEN_PICKAXE},
    enchant::Enchantment,math::{IVec3,Vec3},native_world_clock::{self,Clock},save::{self,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::BTreeSet,io::Write,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=PathBuf::from(std::env::args_os().nth(1).ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||std::env::args_os().count()!=2{return Err("raiz nova absoluta".into());}
    std::fs::create_dir(&root)?;
    let seed=193;let(x,_,z)=find_dry_spawn(seed).ok_or("spawn")?;
    let mut world=World::new(seed);world.generate_area(ChunkPos::from_world(x,z),2);
    let mut high=0;for dx in -5..=5{for dz in -5..=5{high=high.max(terrain_height(seed,x+dx,z+dz));}}
    let floor=high+2;
    let at=|dx,y,dz|IVec3::new(x+dx,floor+y,z+dz);
    let mut touched=BTreeSet::new();for dx in -5..=5{for dz in -5..=5{
        let p=at(dx,0,dz);touched.insert(ChunkPos::from_world(p.x,p.z));
        for y in 0..=6{world.set_block_quiet(at(dx,y,dz),if y==0{STONE}else{AIR});}
    }}
    let grindstone=at(-2,1,-2);let stonecutter=at(2,1,-2);let craft=at(0,1,-2);
    world.set_block_quiet(grindstone,GRINDSTONE);world.set_block_quiet(stonecutter,BlockId(4194));world.set_block_quiet(craft,CRAFTING_TABLE);
    for p in touched{world.relight_chunk(p);}
    assert!(native_world_clock::prepare_ordinary_preview(&mut world,Clock::fresh()));
    let items=ItemRegistry::new();let mut sv=SurvivalState::new();sv.mode=GameMode::Survival;
    let mut tool1=ItemStack::new(&items,ITEM_IRON_PICKAXE,1);tool1.durability=Some(30);tool1.enchants.set(Enchantment::Efficiency,3);tool1.enchants.set(Enchantment::Unbreaking,2);
    let mut tool2=ItemStack::new(&items,ITEM_IRON_PICKAXE,1);tool2.durability=Some(40);tool2.enchants.set(Enchantment::Efficiency,2);
    let mut book=ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1);book.enchants.set(Enchantment::SilkTouch,1);
    for (i,stack) in [tool1,tool2,book,ItemStack::new(&items,ITEM_PURPUR_BLOCK,8),ItemStack::new(&items,ITEM_IRON_INGOT,4),ItemStack::new(&items,ITEM_STONE,12),ItemStack::new(&items,ITEM_WOODEN_PICKAXE,1)].into_iter().enumerate(){sv.inventory.slots[i]=Some(stack);}
    let feet=Vec3::new(x as f32+0.5,(floor+1)as f32,z as f32+2.5);
    let entry=create_world_entry(&root.join("mundos"),"Estacoes de pedra",seed,GameMode::Survival.name())?;
    let player=PlayerSave::new(feet,0.,0.,feet,sv);
    let raw=save::game_to_bytes(&world,Some(&player),&Default::default());assert!(!raw.starts_with(b"STC1"));
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path)?;f.write_all(&raw)?;f.sync_all()?;
    let loaded=save::load_game(&entry.save_path)?;assert_eq!(loaded.world.get_block(grindstone),GRINDSTONE);assert_eq!(loaded.world.get_block(stonecutter),BlockId(4194));
    assert_eq!(native_world_clock::archived(&loaded.world),Some(Clock::fresh()));
    std::fs::write(root.join("COORDENADAS.txt"),format!("Rebolo: x={} z={}\nCortador: x={} z={}\nBancada: x={} z={}\n",grindstone.x,grindstone.z,stonecutter.x,stonecutter.z,craft.x,craft.z))?;
    println!("GENERAL54_STAGE_OK ordinary=1 grindstone=1 stonecutter=1 stations=2 save_reopen=1 no_private_envelope=1");
    Ok(())
}
