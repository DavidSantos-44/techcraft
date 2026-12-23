use jogo_voxel::{world::World,math::{IVec3,Vec3},block::{AIR,STONE},magic_combat_qa::{self,SEED,WITCH_ID},mobs::{Mob,MobKind},alchemy::{EffectKind,PotionSpec,PotionKind,PotionVariant,potion_item},item::{ItemRegistry,ItemStack,ITEM_IRON_CHESTPLATE},survival::{GameMode,SurvivalState},save::{save_game,load_game,PlayerSave},shell::create_world_entry};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_magic_combat <pasta-nova>")?);
 if args.next().is_some(){return Err("somente pasta nova".into());}std::fs::create_dir(&dir)?;
 let mut w=World::new(SEED);magic_combat_qa::mark(&mut w);
 for x in 1..=15{for z in 1..=12{w.set_block_quiet(IVec3::new(x,149,z),STONE);for y in 150..=156{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
 let witch=Mob::new(MobKind::Witch,Vec3::new(4.5,150.,5.5),WITCH_ID);assert!(w.set_qa_witches(&[witch]));
 let mut s=SurvivalState::new();s.mode=GameMode::Survival;let r=ItemRegistry::new();
 for i in 0..8{
  let item=potion_item(PotionSpec{kind:PotionKind::Effect(EffectKind::Harming),variant:if i<4{PotionVariant::Base}else{PotionVariant::Strong},splash:true});
  s.inventory.slots[i]=Some(ItemStack::new(&r,item,1));
 }
 let mut armor=ItemStack::new(&r,ITEM_IRON_CHESTPLATE,1);armor.enchants.set(jogo_voxel::enchant::Enchantment::Protection,2);s.armor[1]=Some(armor);
 let feet=Vec3::new(12.5,150.,5.5);let p=PlayerSave::new(feet,std::f32::consts::FRAC_PI_2,0.,feet,s);
 let e=create_world_entry(&dir.join("mundos"),"QA janela de dano magico",SEED,GameMode::Survival.name())?;
 save_game(&w,&p,&HashMap::new(),&e.save_path)?;
 magic_combat_qa::sign_new(&dir,&e.save_path)?;let g=load_game(&e.save_path)?;
 assert!(magic_combat_qa::open_for_root(&dir,&e.save_path,&g.world).is_some());assert_eq!(g.world.qa_witch_count(),1);
 println!("MAGIC_QA_PREPARE_OK signature=1 witch=1 potions=8 armor=1 reopens=1 signed_root=1 signed_world=1");Ok(())
}
