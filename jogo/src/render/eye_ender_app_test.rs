use super::*;
use crate::eye_ender;
struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
#[test]
fn eye_real_click_two_reopens_drop_break_and_no_duplicate(){
    let seed=91;let mut a=App::build(AudioEngine::silent_for_test);
    a.base_seed=seed;a.world=World::new(seed);a.inactive.clear();a.eco=None;a.screen=ShellScreen::Playing;
    a.player=Player::new(Vec3::new(5.5,150.,5.5));a.player.pitch=1.35;
    for x in 0..=31{for z in 0..=31{a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);for y in 150..=156{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    let mut held=ItemStack::new(&a.items,ITEM_EYE_OF_ENDER,32);held.name=crate::item::ItemName::new("Meu olho");
    a.survival=SurvivalState::new();a.survival.inventory.slots[0]=Some(held);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_EYE_OF_ENDER),31);
    assert_eq!(a.endgame.projectiles.len(),1);let f=a.endgame.projectiles[0].eye_flight.unwrap();
    for _ in 0..20{a.tick_projectiles(0.05,false);}
    let dir=std::env::temp_dir().join(format!("tc-eye-qa-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());let path=dir.join("mundo.dvxl");
    a.current_world=Some(WorldEntry{name:"QA olhos".into(),slug:"qa-eye".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);assert_eq!(crate::save::save_version_of(&std::fs::read(&path).unwrap()),Some(116));
    let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();b.eco=None;
    assert_eq!(b.endgame.projectiles,a.endgame.projectiles);assert_eq!(b.endgame.eye_counter,a.endgame.eye_counter);
    for _ in 0..20{b.tick_projectiles(0.05,false);}
    b.current_world=a.current_world.clone();assert!(b.save_game(),"{}",b.error_message);
    let mut c=App::build(AudioEngine::silent_for_test);c.load_save_in_preview_scope(&path,None).unwrap();c.eco=None;
    assert_eq!(c.endgame.projectiles,b.endgame.projectiles);assert_eq!(c.endgame.eye_counter,b.endgame.eye_counter);
    assert_eq!(c.endgame.projectiles[0].eye_flight.unwrap().ordinal,f.ordinal);
    assert_eq!(c.endgame.projectiles[0].eye_flight.unwrap().survives,f.survives);
    for _ in 0..41{c.tick_projectiles(0.05,false);}
    assert!(c.endgame.projectiles.is_empty());
    let mut dropped=usize::from(f.survives);let mut broken=usize::from(!f.survives);assert_eq!(c.drops.len(),dropped);
    c.player.pitch=1.35;
    for _ in 0..24{
        if dropped>0&&broken>0{break;}
        let before=c.survival.inventory.count_item(ITEM_EYE_OF_ENDER);
        let ordinal=c.endgame.eye_counter;c.use_right(true);
        assert_eq!(c.survival.inventory.count_item(ITEM_EYE_OF_ENDER),before-1);
        let f=c.endgame.projectiles[0].eye_flight.unwrap();assert!(f.ordinal>ordinal);
        for _ in 0..81{c.tick_projectiles(0.05,false);}
        assert!(c.endgame.projectiles.is_empty());
        dropped+=usize::from(f.survives);broken+=usize::from(!f.survives);
        assert_eq!(c.drops.len(),dropped);
    }
    assert!(dropped>0&&broken>0);
    for d in &c.drops{assert_eq!(d.stack.item,ITEM_EYE_OF_ENDER);assert_eq!(d.stack.count,1);assert_eq!(d.stack.name.unwrap().as_str(),"Meu olho");}
    let before=c.drops.len();for _ in 0..100{c.tick_projectiles(0.05,false);}assert_eq!(before,c.drops.len());
    assert_eq!(c.survival.inventory.count_item(ITEM_EYE_OF_ENDER),32-(dropped+broken) as u32);
    println!("EYE_APP_OK clicks={} dropped={dropped} broken={broken} named=1 two_reopens=1 duplicate=0",dropped+broken);
}
