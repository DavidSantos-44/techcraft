//! No global enablement. Only a dedicated signed T root and prepared scene.
use super::*;
use crate::golem_repair::{SEED,SLUG,ROOT_MARKER,WORLD_MARKER,ROOT_MAGIC,WORLD_MAGIC};
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,magic:&[u8])->bool{
    real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==magic.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(magic)
}
impl App{
    pub(super)fn golem_repair_scope(&self)->bool{
        if self.base_seed!=SEED||self.world.seed!=SEED||self.world.dimension!=Dimension::Overworld||self.eco.is_some(){return false;}
        #[cfg(test)]let root=self.golem_repair_test_root.as_deref().or_else(||crate::launch_root::authenticated_general_root("T"));
        #[cfg(not(test))]let root=crate::launch_root::authenticated_general_root("T");
        let (Some(root),Some(entry))=(root,self.current_world.as_ref())else{return false;};
        let worlds=root.join("mundos");let expected=worlds.join(SLUG);
        entry.slug==SLUG&&entry.seed==Some(SEED)&&real(root,true)&&real(&worlds,true)
            &&real(&expected,true)&&real(&entry.dir,true)
            &&expected.canonicalize().ok().zip(entry.dir.canonicalize().ok()).is_some_and(|(a,b)|a==b)
            &&entry.save_path==entry.dir.join(crate::shell::WORLD_SAVE_FILE)&&real(&entry.save_path,false)
            &&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)&&marker(&entry.dir.join(WORLD_MARKER),WORLD_MAGIC)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::item::{ITEM_IRON_INGOT,ITEM_STICK};
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    #[test]
    fn golem_repair_app_click_wall_full_creative_and_reopen(){
        let root=std::env::temp_dir().join(format!("tc-golem-repair-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let _clean=Scratch(root.clone());
        std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA reparo golem",SEED,GameMode::Survival.name()).unwrap();
        assert_eq!(entry.slug,SLUG);std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
        let mut world=World::new(SEED);let pos=Vec3::new(8.5,150.,8.5);let player_pos=Vec3::new(8.5,150.,11.5);
        for x in 5..=11{for z in 5..=12{
            world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
            for y in 150..=154{world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        }}
        let mut g=Mob::new(MobKind::Golem,pos,42);g.health=40.;let id=g.id;
        let mut state=SurvivalState::new();let r=crate::item::ItemRegistry::new();
        state.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_IRON_INGOT,4));
        state.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_STICK,1));
        let player=save::PlayerSave::new(player_pos,0.,0.,player_pos,state);
        let village_state=crate::village::VillageState::default();
        let extras=save::SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:Some(save::VillageSave{state:&village_state,mobs:&[g]}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        save::save_game_extras(&world,&player,&extras,&entry.save_path).unwrap();let original=std::fs::read(&entry.save_path).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
        let i=|a:&App|a.mobs.iter().position(|m|m.id==id).unwrap();
        let aim=|a:&mut App|{
            a.player=Player::new(player_pos);let d=pos+Vec3::new(0.,1.2,0.)-a.player.eye();
            a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
            assert_eq!(nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).unwrap().0,i(a));
        };
        aim(&mut app);assert!(!app.golem_repair_scope());app.use_right(true);assert_eq!(app.mobs[i(&app)].health,40.);
        app.golem_repair_test_root=Some(root.clone());assert!(app.golem_repair_scope());
        for y in 150..=152{app.world.set_block_quiet(IVec3::new(8,y,10),crate::block::STONE);}
        app.use_right(true);assert_eq!(app.mobs[i(&app)].health,40.);assert_eq!(app.held_stack().unwrap().count,4);
        for y in 150..=152{app.world.set_block_quiet(IVec3::new(8,y,10),crate::block::AIR);}
        app.survival.inventory.selected=1;app.use_right(true);assert_eq!(app.mobs[i(&app)].health,40.);
        app.survival.inventory.selected=0;
        app.use_right(true);assert_eq!(app.mobs[i(&app)].health,65.);assert_eq!(app.held_stack().unwrap().count,3);
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
        assert!(app.save_game(),"{}",app.error_message);
        app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
        assert!(app.golem_repair_scope());assert_eq!(app.mobs[i(&app)].health,65.);assert_eq!(app.held_stack().unwrap().count,3);
        assert_eq!(save::load_game(&entry.save_path).unwrap().village_mobs.iter().find(|m|m.id==id).unwrap().health,65.);
        aim(&mut app);
        for (hp,count)in [(90.,2),(100.,1)]{app.use_right(true);assert_eq!(app.mobs[i(&app)].health,hp);assert_eq!(app.held_stack().unwrap().count,count);}
        app.use_right(true);assert_eq!(app.held_stack().unwrap().count,1);
        let idx=i(&app);app.mobs[idx].health=75.;app.survival.mode=GameMode::Creative;app.use_right(true);
        assert_eq!(app.mobs[idx].health,100.);assert_eq!(app.held_stack().unwrap().count,1);
        app.survival.mode=GameMode::Survival;
        assert!(app.save_game(),"{}",app.error_message);
        for _ in 0..2{
            app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
            assert!(app.golem_repair_scope());assert_eq!(app.mobs[i(&app)].health,100.);assert_eq!(app.held_stack().unwrap().count,1);assert!(app.save_game());
        }
        std::fs::remove_file(entry.dir.join(WORLD_MARKER)).unwrap();assert!(!app.golem_repair_scope());
        println!("GOLEM_REPAIR_APP_OK wall_refused=1 wrong_item_refused=1 normal_off=1 survival_debits=3 clamp=100 full_no_debit=1 creative_no_debit=1 reopens=3 nondefault65=1 marker_refused=1 source_unchanged=1");
    }
}
