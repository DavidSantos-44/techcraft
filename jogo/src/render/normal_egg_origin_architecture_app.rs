//! Read-only architecture diagnostic over the exact current App guards.
//! The injected item exists only in an isolated test, never in a real world.
use super::*;
use std::path::PathBuf;
use crate::horse::HorseFleet;
#[test]
fn normal_egg_architecture_actual_ordinary_app_refuses(){
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-normal-egg-audit-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Cleanup(PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));
    let eggs=[spawn_egg::CHICKEN,spawn_egg::COW,spawn_egg::PIG,spawn_egg::RABBIT,spawn_egg::SHEEP,spawn_egg::SKELETON_HORSE];
    let mut refusals=0;
    // Same seeds as the two QA rooms are intentionally used, but ordinary
    // paths have no room marker/binding. Seed/name must not grant access.
    for (seed,name) in [(SEED,"Ordinary farm seed"),(crate::save::equine_egg_profile::SEED,"Ordinary horse seed")]{
        a.world=World::new(seed);a.base_seed=seed;a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        let at=IVec3::new(8,219,8);a.world.set_block_quiet(at,crate::block::STONE);
        a.survival=SurvivalState::new();a.survival.mode=GameMode::Creative;
        let feet=Vec3::new(8.5,220.,10.5);let p=PlayerSave::new(feet,0.,0.,feet,a.survival.clone());
        let entry=create_world_entry(&root.join("mundos"),name,seed,GameMode::Creative.name()).unwrap();
        let raw=save::game_to_bytes(&a.world,Some(&p),&HashMap::new());assert!(!raw.is_empty());
        put(&entry.save_path,&raw).unwrap();
        a.current_world=Some(entry.clone());a.spawn_egg_room=None;a.screen=ShellScreen::Playing;
        a.mobs.clear();a.horses=HorseFleet::new(seed);a.eco=None;
        assert!(!a.spawn_egg_active()&&!a.equine_egg_active()&&!a.egg_tab_active());
        a.open_ui(2,2);a.switch_creative_tab(crate::hud::CreativeTab::Search,true);
        assert!(eggs.iter().all(|&id|!a.qa_room_item_visible(id)));
        let offers=a.creative_filtered();
        assert!(eggs.iter().all(|id|!offers.contains(&CreativeOffer::Item(*id))));
        a.close_ui();a.screen=ShellScreen::Playing;
        aim(&mut a,feet,Vec3::new(8.5,219.99,8.5));
        for mode in [GameMode::Survival,GameMode::Creative]{
            a.survival.mode=mode;
            for id in eggs{
                a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,id,1));a.survival.inventory.selected=0;
                let old=a.survival.inventory.held();let counter=a.survival.use_counter;
                a.use_right(true);
                assert_eq!(a.survival.inventory.held(),old);assert_eq!(a.survival.use_counter,counter);
                assert!(a.mobs.is_empty()&&a.horses.records().is_empty());assert_eq!(a.world.get_block(at),crate::block::STONE);
                assert!(!a.spawn_egg_save_scope());refusals+=1;
            }
        }
        assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),raw);
        a.survival.inventory.slots[0]=None;
        assert!(a.spawn_egg_save_scope());
    }
    assert_eq!(refusals,24);
    println!("NORMAL_EGG_ARCH_APP_BLOCKER_OK real_click_refused=24 both_QA_seeds_unbound=2 creative_hidden=6 unchanged_slots_counter=1 prior_save_unchanged=2");
}
