use super::*;
use crate::lingering;
use std::path::PathBuf;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn arena()->App{
    let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(908);a.base_seed=908;a.screen=ShellScreen::Playing;a.eco=None;
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    for x in 1..=15{for z in 1..=15{a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=158{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    a
}
#[test]
fn lingering_app_throw_real_cloud_save_and_reopen(){
    let mut a=arena();
    let splash=crate::alchemy::potion_item(crate::alchemy::PotionSpec{kind:crate::alchemy::PotionKind::Effect(EffectKind::Slowness),variant:crate::alchemy::PotionVariant::Base,splash:true});
    let item=lingering::from_splash(splash).unwrap();
    a.player=Player::new(Vec3::new(7.5,150.,7.5));a.player.yaw=0.;a.player.pitch=0.;
    for x in 5..=9{for y in 150..=157{a.world.set_block_quiet(IVec3::new(x,y,3),crate::block::STONE);}}
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,item,1));
    assert!(a.use_potion());assert!(a.survival.inventory.slots[0].is_none());
    assert_eq!(a.endgame.projectiles.len(),1);assert_eq!(a.endgame.projectiles[0].item,Some(item));
    let mut steps=0;
    for _ in 0..80{a.tick_projectiles(0.05,true);steps+=1;if !a.endgame.lingering.clouds.is_empty(){break;}}
    assert!(steps<80);assert!(a.endgame.projectiles.is_empty());
    let pos=a.endgame.lingering.clouds[0].pos;
    assert!((pos.z-4.).abs()<0.1,"impact={pos:?}");
    a.player=Player::new(pos+Vec3::new(0.,0.,0.5));
    for _ in 0..9{a.tick_lingering_clouds(0.05);assert!(!a.survival.effects.has(EffectKind::Slowness));}
    a.tick_lingering_clouds(0.05);
    assert_eq!(a.survival.effects.get(EffectKind::Slowness).unwrap().remaining,22.5);
    let cloud=&a.endgame.lingering.clouds[0];assert_eq!(cloud.age,10);assert!((cloud.radius-2.495).abs()<1e-5);
    let radius=cloud.radius;
    let dir=std::env::temp_dir().join(format!("tc-lingering-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());let path=dir.join("mundo.dvxl");
    a.current_world=Some(WorldEntry{name:"QA lingering".into(),slug:"qa-lingering".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);let bytes=std::fs::read(&path).unwrap();assert_eq!(crate::save::save_version_of(&bytes),Some(108));
    let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();
    let c=&b.endgame.lingering.clouds[0];assert_eq!(c.age,10);assert_eq!(c.radius,radius);assert_eq!(c.pos,pos);
    // Java NBT resets victim map, so next five-tick application after reopen
    // is eligible again; continuous session would still have cooldown.
    for _ in 0..5{b.tick_lingering_clouds(0.05);}
    assert!((b.endgame.lingering.clouds[0].radius-(radius-0.025-0.5)).abs()<1e-4);
    println!("LINGERING_APP_OK real_throw=1 hit_wall=1 wait10=1 effect450=1 save108=1 reopens=1 nbt_cooldown_reset=1");
}

#[test]
fn lingering_recipe_actual_app_craft_and_no_duplicate(){
    let mut a=arena();a.open_ui(3,3);a.keys.clear();a.keys.insert(KeyCode::ShiftLeft);
    let rect=inventory_layout(16./9.,3,3).output;a.mouse_ndc=((rect.0+rect.2)/2.,(rect.1+rect.3)/2.);
    let id=lingering::ids().find(|&x|lingering::effect(x).is_some_and(|(k,_,t)|k==EffectKind::Slowness&&t==450)).unwrap();
    let output=lingering::tipped(id).unwrap();
    a.craft_grid.cells.fill(Some(ItemStack::new(&a.items,crate::item::ITEM_ARROW,1)));
    a.craft_grid.cells[4]=Some(ItemStack::new(&a.items,id,1));
    a.survival.inventory.slots.fill(Some(ItemStack::new(&a.items,crate::item::ITEM_STONE,64)));
    let before=a.craft_grid.clone();a.ui_click(false);assert_eq!(a.craft_grid,before);assert!(a.drops.is_empty());
    a.survival.inventory.slots[35]=None;a.ui_click(false);
    assert_eq!(a.survival.inventory.count_item(output),8);
    assert!(a.craft_grid.cells.iter().all(Option::is_none));assert!(!a.drops.iter().any(|d|d.stack.item==crate::item::ITEM_GLASS_BOTTLE));
    a.ui_click(false);assert_eq!(a.survival.inventory.count_item(output),8);
    println!("LINGERING_CRAFT_APP_OK arrows=8 full_refused=1 no_remainder=1 duplicate=0");
}
