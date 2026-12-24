use super::*;
use crate::{magic_combat_qa::{self,SEED,WITCH_ID},endgame::ProjectileOrigin,alchemy::{EffectKind,PotionSpec,PotionKind,PotionVariant,potion_item}};
struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn arena()->App{
 let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(SEED);a.base_seed=SEED;a.screen=ShellScreen::Playing;a.eco=None;
 a.survival=SurvivalState::new();a.player=Player::new(Vec3::new(12.5,150.,5.5));magic_combat_qa::mark(&mut a.world);
 for x in 1..=15{for z in 1..=12{a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);for y in 150..=156{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
 a.mobs=vec![Mob::new(MobKind::Witch,Vec3::new(4.5,150.,5.5),WITCH_ID)];a.magic_qa=Some(Default::default());a
}
fn hit(a:&mut App,player:bool,strong:bool,origin:ProjectileOrigin){
 let pos=if player{a.player.pos+Vec3::new(-0.45,1.,0.)}else{a.mobs[0].pos+Vec3::new(0.45,1.,0.)};
 let velocity=if player{Vec3::new(10.,0.,0.)}else{Vec3::new(-10.,0.,0.)};
 let item=potion_item(PotionSpec{kind:PotionKind::Effect(EffectKind::Harming),variant:if strong{PotionVariant::Strong}else{PotionVariant::Base},splash:true});
 a.endgame.projectiles.push(Projectile::splash(pos,velocity,item).with_origin(origin));
 a.tick_projectiles(0.05,true);assert!(a.endgame.projectiles.is_empty(),"real collision didn't consume projectile");
}
fn close(a:f32,b:f32){assert!((a-b).abs()<0.0001,"actual {a} expected {b}");}
#[test]
fn magic_real_window_resistance_and_save(){
 let mut a=arena();a.survival.effects.apply(EffectKind::Resistance,0,30.);
 let mut armor=ItemStack::new(&a.items,crate::item::ITEM_IRON_CHESTPLATE,1);
 armor.enchants.set(crate::enchant::Enchantment::Protection,2);a.survival.armor[1]=Some(armor);
 hit(&mut a,true,false,ProjectileOrigin::Unknown);close(a.survival.health,20.-4.8*0.92);
 let old=a.survival.health;hit(&mut a,true,false,ProjectileOrigin::Unknown);close(a.survival.health,old);
 hit(&mut a,true,true,ProjectileOrigin::Unknown);close(a.survival.health,old-4.8*0.92);
 assert_eq!(a.survival.armor[1],Some(armor));
 while a.magic_qa.unwrap().player.remaining()>11{a.tick_projectiles(0.05,true);}
 let old=a.survival.health;hit(&mut a,true,false,ProjectileOrigin::Unknown);close(a.survival.health,old-4.8*0.92);
 assert_eq!(a.magic_qa.unwrap().player.remaining(),20);
 hit(&mut a,false,true,ProjectileOrigin::Player);close(a.mobs[0].health,24.2);
 let old=a.mobs[0].health;hit(&mut a,false,false,ProjectileOrigin::Player);close(a.mobs[0].health,old);
 let dir=std::env::temp_dir().join(format!("tc-magic-qa-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 std::fs::create_dir(&dir).unwrap();let _cleanup=Scratch(dir.clone());
 let room=dir.join("mundos").join(magic_combat_qa::WORLD_SLUG);std::fs::create_dir_all(&room).unwrap();
 let path=room.join("mundo.dvxl");
 a.current_world=Some(WorldEntry{name:"QA dano magico".into(),slug:magic_combat_qa::WORLD_SLUG.into(),dir:room,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
 assert!(a.save_game(),"{}",a.error_message);
 magic_combat_qa::sign_new(&dir,&path).unwrap();
 let mut control=App::build(AudioEngine::silent_for_test);control.load_save_in_preview_scope(&path,None).unwrap();
 assert!(control.magic_qa.is_none(),"same seed and markers outside authenticated T must not activate");
 let mut b=App::build(AudioEngine::silent_for_test);b.magic_test_root=Some(dir.clone());b.load_save_in_preview_scope(&path,None).unwrap();b.eco=None;
 assert_eq!(b.magic_qa.unwrap().player.remaining(),0);close(b.mobs.iter().find(|m|m.id==WITCH_ID).unwrap().health,24.2);
 let old=b.survival.health;hit(&mut b,true,false,ProjectileOrigin::Unknown);close(b.survival.health,old-4.8*0.92);
 b.mobs.retain(|m|m.id==WITCH_ID);b.mobs[0].health=0.5;
 hit(&mut b,false,false,ProjectileOrigin::Unknown);assert!(b.mobs.is_empty());assert!(b.orbs.is_empty(),"reopen must not resurrect player attribution");
 let mut c=arena();c.mobs[0].health=0.5;hit(&mut c,false,false,ProjectileOrigin::Player);assert!(c.mobs.is_empty());assert_eq!(c.orbs.iter().map(|o|o.amount).sum::<u32>(),5);
 println!("MAGIC_QA_APP_OK real_projectiles=1 resistance=1 protection=1 armor_wear=0 difference=1 at10=1 witch=1 reopen_reset=1 unknown_xp=0 player_xp=5 signed_root=1 ordinary_off=1");
}

#[test]
#[ignore="requires signed magic scene from assembled General25 copy"]
fn magic_prepared_package_scene_opens_signed_room(){
    use crate::magic_combat_qa::{ROOT_MARKER,WORLD_MARKER,WORLD_SLUG};
    let source=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL25_ROOT").unwrap());
    let src_room=source.join("mundos").join(WORLD_SLUG);
    let src_save=src_room.join(crate::shell::WORLD_SAVE_FILE);
    let original=std::fs::read(&src_save).unwrap();
    let dir=std::env::temp_dir().join(format!("tc-magic-general-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();let _cleanup=Scratch(dir.clone());
    let room=dir.join("mundos").join(WORLD_SLUG);std::fs::create_dir_all(&room).unwrap();
    let path=room.join(crate::shell::WORLD_SAVE_FILE);
    std::fs::write(&path,&original).unwrap();
    std::fs::copy(source.join(ROOT_MARKER),dir.join(ROOT_MARKER)).unwrap();
    std::fs::copy(src_room.join(WORLD_MARKER),room.join(WORLD_MARKER)).unwrap();
    std::fs::copy(src_room.join("meta.cfg"),room.join("meta.cfg")).unwrap();
    let mut a=App::build(AudioEngine::silent_for_test);a.magic_test_root=Some(dir.clone());
    a.load_save_in_preview_scope(&path,None).unwrap();
    assert!(a.magic_qa.is_some());assert_eq!(a.world.seed,SEED);
    assert!(a.mobs.iter().any(|m|m.id==WITCH_ID&&m.kind==MobKind::Witch&&m.health>0.));
    let potions=a.survival.inventory.slots.iter().flatten().filter(|s|potion_spec(s.item).is_some_and(|p|p.splash))
        .map(|s|u32::from(s.count)).sum::<u32>();
    assert_eq!(potions,8);assert!(a.survival.armor.iter().flatten().any(|s|s.item==crate::item::ITEM_IRON_CHESTPLATE));
    let mut normal=App::build(AudioEngine::silent_for_test);normal.load_save_in_preview_scope(&path,None).unwrap();
    assert!(normal.magic_qa.is_none());
    assert_eq!(std::fs::read(&src_save).unwrap(),original);assert_eq!(std::fs::read(&path).unwrap(),original);
    println!("GENERAL25_MAGIC_PACKAGE_APP_OK source_unchanged=1 signed=1 ordinary_off=1 witch=1 potions=8 armor=1");
}
