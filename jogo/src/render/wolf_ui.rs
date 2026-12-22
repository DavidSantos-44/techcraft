//! Contained singleplayer owner interaction. The normal spawner is not enabled yet.
use super::*;
use crate::wolf::WolfUse;
impl App{
    pub(super) fn use_wolf_qa(&mut self,index:usize)->bool{
        let mob=&self.mobs[index];
        if mob.kind!=MobKind::Wolf||mob.health<=0.||mob.eco_id.is_some(){return false;}
        let held=self.held_stack();
        let result=if held.is_some_and(|s|s.item==crate::item::ITEM_BONE){
            if !mob.wolf_can_tame(){return true;}
            if self.survival.mode==GameMode::Survival&&!self.survival.inventory.consume_from(self.survival.inventory.selected,1){
                return true;
            }
            self.mobs[index].wolf_attempt_tame()
        }else if held.is_none(){
            self.mobs[index].wolf_toggle_sit()
        }else{return false;};
        match result{
            WolfUse::Tamed=>{
                self.particles.burst_hearts(self.mobs[index].pos+Vec3::new(0.,1.0,0.),crate::anim::HeartBurst::Fed);
                true
            }
            WolfUse::Failed|WolfUse::OrderedSit(_)=>true,
            WolfUse::Ignored=>false,
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::item::{ITEM_BONE,ITEM_DIAMOND_SWORD};
    #[test]
    fn wolf_app_bone_fail_tame_sit_follow_owner_save(){
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(111);
        for x in 1..=14{for z in 1..=14{app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
        let p=Vec3::new(8.5,150.,8.5);let q=Vec3::new(11.5,150.,8.5);
        app.mobs=vec![Mob::new(MobKind::Wolf,p,9),Mob::new(MobKind::Wolf,q,11)];
        app.mobs[1].hurt(1.,Vec3::ZERO);
        let aim=|app:&mut App,target:Vec3|{
            let d=target-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        };
        app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BONE,8));
        app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,ITEM_DIAMOND_SWORD,1));
        app.survival.inventory.selected=0;
        app.player=Player::new(q+Vec3::new(0.,0.,2.5));aim(&mut app,q+Vec3::new(0.,0.4,0.));
        app.use_right(true);assert_eq!(app.held_stack().unwrap().count,8);assert!(!app.mobs[1].wolf_tamed());
        // Isolate the other interaction after the real angry-wolf rejection;
        // no unrelated wolf can occlude the owner test ray.
        app.mobs.retain(|m|m.id==9);
        app.player=Player::new(p+Vec3::new(0.,0.,2.5));aim(&mut app,p+Vec3::new(0.,0.4,0.));
        app.use_right(true);assert!(!app.mobs[0].wolf_tamed());assert_eq!(app.held_stack().unwrap().count,7);
        app.use_right(true);assert!(app.mobs[0].wolf_tamed()&&app.mobs[0].wolf_sitting());
        assert_eq!(app.held_stack().unwrap().count,6);assert_eq!(app.mobs[0].health,40.);
        let mut sitting_art=Vec::new();app.mob_vertices(&mut sitting_art,&app.mobs[0]);
        assert!(sitting_art.iter().all(|v|v.tile==crate::texture::TILE_WOLF_SHEET as u32+1));
        app.survival.inventory.selected=1;app.use_right(true);assert!(!app.mobs[0].wolf_sitting());
        let start=app.mobs[0].pos;app.player=Player::new(Vec3::new(4.5,150.,8.5));
        for _ in 0..40{app.update(0.05);}
        let i=app.mobs.iter().position(|m|m.id==9).unwrap();
        let moved=app.mobs[i].pos;assert!(moved.x<start.x-0.5);
        assert!((moved-app.player.pos).length()<(start-app.player.pos).length());
        app.player=Player::new(moved+Vec3::new(0.,0.,2.2));aim(&mut app,moved+Vec3::new(0.,0.4,0.));
        app.survival.inventory.selected=2;app.attack_cooldown=0.;assert!(app.attack_tick());
        assert!(app.mobs[i].health>0.&&app.mobs[i].health<40.);assert!(!app.mobs[i].wolf_angered());
        let outcome=crate::mobs::update_mobs(&mut app.mobs,&app.world,app.player.pos,true,1.,0.05);
        assert_eq!(outcome.player_damage,0.);
        let i=app.mobs.iter().position(|m|m.id==9).unwrap();
        let p=app.mobs[i].pos;app.player=Player::new(p+Vec3::new(0.,0.,2.2));aim(&mut app,p+Vec3::new(0.,0.4,0.));
        app.survival.inventory.selected=1;app.use_right(true);assert!(app.mobs[i].wolf_sitting());
        // Wait out existing hit impulse, then sitting is horizontal stationary.
        for _ in 0..20{app.update(0.05);}
        let i=app.mobs.iter().position(|m|m.id==9).unwrap();let seated=app.mobs[i].pos;
        app.player=Player::new(Vec3::new(13.5,150.,13.5));
        for _ in 0..20{app.update(0.05);}
        let i=app.mobs.iter().position(|m|m.id==9).unwrap();
        assert!((app.mobs[i].pos-seated).length()<0.05);
        let hp=app.mobs[i].health;
        let dir=std::env::temp_dir().join(format!("techcraft-wolf-app-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA lobo".into(),slug:"qa-lobo".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,76);
        app.load_save_from(&path).unwrap();
        let wolf=app.mobs.iter().find(|m|m.id==9).unwrap();
        assert!(wolf.wolf_tamed()&&wolf.wolf_sitting());assert_eq!(wolf.health,hp);
        assert_eq!(app.survival.inventory.count_item(ITEM_BONE),6);
        std::fs::remove_dir_all(dir).unwrap();
        println!("WOLF_APP_OK angry_rejected=1 failed=1 tamed=1 health=40 sit=1 follow=1 owner_damage_no_aggro=1 reopened=1");
    }
    #[test]
    fn wolf_app_routes_around_wall_without_teleport(){
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(111);
        for x in 1..=14{for z in 1..=14{app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
        for y in 150..=153{for z in 5..=10{
            app.world.set_block_quiet(IVec3::new(8,y,z),crate::block::STONE);
        }}
        let p=Vec3::new(5.5,150.,8.5);
        app.mobs=vec![Mob::new(MobKind::Wolf,p,9)];
        assert_eq!(app.mobs[0].wolf_attempt_tame(),WolfUse::Failed);
        assert_eq!(app.mobs[0].wolf_attempt_tame(),WolfUse::Tamed);
        assert_eq!(app.mobs[0].wolf_toggle_sit(),WolfUse::OrderedSit(false));
        app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.player=Player::new(Vec3::new(11.5,150.,8.5));
        let mut prev=p;let mut detour=false;let mut arrived=false;
        for _ in 0..240{
            app.update(0.05);
            let mob=app.mobs.iter().find(|m|m.id==9).unwrap();
            let pos=mob.pos;
            assert!((pos-prev).length()<0.35,"jump/teleport {:?} {:?}",prev,pos);
            assert!(!crate::physics::aabb_collides(&app.world,mob.aabb()),"collision at {pos:?}");
            assert!(pos.y<151.5,"must walk around rather than climb the four-block wall");
            detour|=pos.z>10.5||pos.z<4.5;
            prev=pos;
            if pos.x>9.4&&(pos-app.player.pos).length()<2.1{arrived=true;break;}
        }
        assert!(detour&&arrived,"no route: pos={prev:?}");
        let wolf=app.mobs.iter_mut().find(|m|m.id==9).unwrap();
        assert_eq!(wolf.wolf_toggle_sit(),WolfUse::OrderedSit(true));
        let seated=wolf.pos;
        app.player=Player::new(Vec3::new(3.5,150.,8.5));
        for _ in 0..40{app.update(0.05);}
        let wolf=app.mobs.iter().find(|m|m.id==9).unwrap();
        assert!((wolf.pos-seated).length()<0.05);
        println!("WOLF_ROUTE_APP_OK wall=4 detour=1 teleport=0 collision=0 seated=1");
    }
    #[test]
    fn wolf_rolls_and_creative_preserve_bones(){
        let mut wins=0;
        for seed in 1..=3000{
            let mut wolf=Mob::new(MobKind::Wolf,Vec3::new(8.5,150.,8.5),seed);
            wins+=usize::from(wolf.wolf_attempt_tame()==WolfUse::Tamed);
        }
        assert!((900..=1100).contains(&wins),"wins {wins}");
        let mut app=App::build(AudioEngine::silent_for_test);
        app.mobs=vec![Mob::new(MobKind::Wolf,Vec3::new(8.5,150.,8.5),9)];
        app.survival.mode=GameMode::Creative;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BONE,1));app.survival.inventory.selected=0;
        assert!(app.use_wolf_qa(0));assert!(app.use_wolf_qa(0));
        assert!(app.mobs[0].wolf_tamed());assert_eq!(app.held_stack().unwrap().count,1);
        println!("WOLF_RULES_OK rolls=3000 creative=1");
        println!("wolf tame successes={wins}/3000");
    }
}
