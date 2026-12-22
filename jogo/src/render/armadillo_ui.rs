use super::*;
impl App{
    pub(super) fn use_armadillo_qa(&mut self,index:usize)->bool{
        if self.mobs[index].kind!=MobKind::Armadillo{return false;}
        // Attraction is enabled; feeding/breeding are not yet implemented. Do not eat the eye while targeting it.
        if self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_SPIDER_EYE){return true;}
        if !self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_BRUSH){return false;}
        if let Some(scute)=crate::armadillo::brush_held(&self.mobs[index],&mut self.survival,&self.items){
            let p=self.mobs[index].pos+Vec3::new(0.,0.45,0.);
            self.drops.push(DroppedItem::new(scute,p,Vec3::new(0.,1.8,0.)));
        }
        true
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::item::{ITEM_ARMADILLO_SCUTE,ITEM_BRUSH,ITEM_SPIDER_EYE};
    #[test]
    fn tatu_app_roll_eye_brush_break_and_reopen(){
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(114);
        for x in 1..=14{for z in 1..=14{app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
        let p=Vec3::new(8.5,150.,8.5);app.mobs=vec![Mob::new(MobKind::Armadillo,p,901)];
        app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.player=Player::new(p+Vec3::new(0.,0.,3.5));
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SPIDER_EYE,2));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_BRUSH,1));
        app.survival.inventory.selected=0;
        for _ in 0..10{app.update(0.05);}
        let index=|a:&App|a.mobs.iter().position(|m|m.id==901).unwrap();
        let moved=app.mobs[index(&app)].pos;
        assert!(moved.z>p.z+0.1,"eye attraction did not move tatu");
        let mut unrolled=Vec::new();app.mob_vertices(&mut unrolled,&app.mobs[index(&app)]);
        app.keys.insert(KeyCode::ShiftLeft);app.keys.insert(KeyCode::KeyW);app.update(0.05);app.keys.clear();
        assert!(app.mobs[index(&app)].armadillo_rolled());
        let rolled_pos=app.mobs[index(&app)].pos;
        let mut rolled=Vec::new();app.mob_vertices(&mut rolled,&app.mobs[index(&app)]);
        assert!(!rolled.is_empty()&&rolled.len()<unrolled.len(),"head/feet must be hidden");
        for _ in 0..79{app.update(0.05);}
        assert!(app.mobs[index(&app)].armadillo_rolled());
        assert!((app.mobs[index(&app)].pos-rolled_pos).length()<0.05);
        app.update(0.05);assert!(!app.mobs[index(&app)].armadillo_rolled());
        assert_eq!(app.survival.inventory.count_item(ITEM_SPIDER_EYE),2);
        let p=app.mobs[index(&app)].pos;app.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.35,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        app.survival.inventory.selected=1;
        app.use_right(true);app.use_right(true);
        assert_eq!(app.held_stack().unwrap().durability,Some(32));
        let drops=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_ARMADILLO_SCUTE).map(|d|d.stack.count as u32).sum::<u32>();
        assert_eq!(drops(&app),2);
        let dir=std::env::temp_dir().join(format!("techcraft-tatu-app-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA tatu".into(),slug:"qa-tatu".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,81);
        app.load_save_from(&path).unwrap();
        assert_eq!(drops(&app),2);assert_eq!(app.held_stack().unwrap().durability,Some(32));
        assert!(!app.mobs[index(&app)].armadillo_rolled());
        let p=app.mobs[index(&app)].pos;app.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.35,0.)-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        app.use_right(true);assert_eq!(app.held_stack().unwrap().durability,Some(16));
        app.use_right(true);assert!(app.held_stack().is_none());assert_eq!(drops(&app),4);
        app.use_right(true);assert_eq!(drops(&app),4);
        app.survival.mode=GameMode::Creative;app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_BRUSH,1));
        app.use_right(true);assert_eq!(app.held_stack().unwrap().durability,Some(64));assert_eq!(drops(&app),5);
        std::fs::remove_dir_all(dir).unwrap();
        println!("ARMADILLO_APP_OK eye=1 rolled_ticks=80 hidden_parts=1 survival_scutes=4 durability=64:32:16:0 creative=1 reopened=1");
    }
}
