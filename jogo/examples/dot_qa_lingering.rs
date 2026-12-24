// Arena descartável, sem sobrescrever saves.
use jogo_voxel::{world::World,block::{AIR,STONE,BREWING_STAND,CRAFTING_TABLE},math::{IVec3,Vec3},
 item::{ItemRegistry,ItemStack,ITEM_ARROW,ITEM_DRAGON_BREATH,ITEM_BLAZE_POWDER},survival::{GameMode,SurvivalState},
 save::{load_game,save_game_extras,PlayerSave,SaveExtras},shell::create_world_entry,
 endgame::EndgameState,lingering};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_lingering <pasta-nova>")?);
 if args.next().is_some(){return Err("somente uma pasta nova".into());}std::fs::create_dir(&dir)?;
 let mut world=World::new(908);let worlds=dir.join("mundos");
 for x in 1..=15{for z in 1..=15{world.set_block_quiet(IVec3::new(x,149,z),STONE);
 for y in 150..=157{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
 for x in 2..=9{for y in 150..=154{world.set_block_quiet(IVec3::new(x,y,2),STONE);}}
 world.set_block_quiet(IVec3::new(4,150,7),BREWING_STAND);
 world.set_block_quiet(IVec3::new(6,150,7),CRAFTING_TABLE);
 let feet=Vec3::new(5.5,150.,5.5);let mut state=SurvivalState::new();state.mode=GameMode::Survival;
 let registry=ItemRegistry::new();let poison=lingering::ids().find(|&i|lingering::definition(i).unwrap().key=="poison").unwrap();
 for i in 0..3{state.inventory.slots[i]=Some(ItemStack::new(&registry,poison,1));}
 state.inventory.slots[3]=Some(ItemStack::new(&registry,ITEM_ARROW,16));
 state.inventory.slots[4]=Some(ItemStack::new(&registry,ITEM_DRAGON_BREATH,2));
 state.inventory.slots[5]=Some(ItemStack::new(&registry,lingering::splash_equivalent(poison).unwrap(),1));
 state.inventory.slots[6]=Some(ItemStack::new(&registry,ITEM_BLAZE_POWDER,2));
 let mut end=EndgameState::default();assert!(end.lingering.emit(Vec3::new(12.,150.,12.),poison));
 let player=PlayerSave::new(feet,0.,0.,feet,state);
 let entry=create_world_entry(&worlds,"QA pocoes persistentes e flechas",908,GameMode::Survival.name())?;
 let furnaces=HashMap::new();let chests=HashMap::new();let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
 let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:Some(&end),structures:None,brewing:None,wither:None,beacons:None};
 save_game_extras(&world,&player,&extras,&entry.save_path)?;
 let got=load_game(&entry.save_path)?;assert_eq!(got.versao,108);assert_eq!(got.endgame.lingering.clouds.len(),1);assert_eq!(got.player.as_ref().unwrap().survival.inventory.count_item(ITEM_BLAZE_POWDER),2);
 println!("LINGERING_PREPARE_OK bottles=3 arrows=16 fuel=2 cloud=1 save=108 reopens=1");Ok(())
}
