//! Contained singleplayer owner interaction. The normal spawner is not enabled yet.
use super::*;
use crate::wolf::WolfUse;
impl App{
    pub(super) fn use_wolf_qa(&mut self,index:usize)->bool{
        let held=self.held_stack();
        #[cfg(feature="qa-wolf-health-care")]
        if held.is_some_and(|s|crate::wolf::wolf_food(s.item))&&self.wolf_repair_scope()
            &&self.mobs[index].wolf_heal_held(&mut self.survival,&self.items){return true;}
        let mob=&self.mobs[index];
        if mob.kind!=MobKind::Wolf||mob.health<=0.||mob.eco_id.is_some(){return false;}
        if let Some(color)=held.and_then(|s|crate::dye_palette::DyeColor::from_dye(s.item)){
            if !mob.wolf_tamed()||mob.wolf_collar()==color{return true;}
            if self.survival.mode==GameMode::Survival&&!self.survival.inventory.consume_from(self.survival.inventory.selected,1){return true;}
            self.mobs[index].set_wolf_collar(color);
            return true;
        }
        // Singleplayer only: every tamed wolf belongs to this player.
        if let Some(s)=held.filter(|s|s.item==crate::item::ITEM_WOLF_ARMOR){
            if self.mobs[index].wolf_equip_armor(s)&&self.survival.mode==GameMode::Survival{
                let slot=self.survival.inventory.selected;
                self.survival.inventory.slots[slot]=None;
            }
            return true;
        }
        if held.is_some_and(|s|s.item==crate::item::ITEM_SHEARS){
            if let Some(armor)=self.mobs[index].wolf_remove_armor(){
                let p=self.mobs[index].pos+Vec3::new(0.,0.45,0.);
                self.drops.push(DroppedItem::new(armor,p,Vec3::new(0.,1.8,0.)));
                damage_held_tool(&mut self.survival,&self.items);
            }
            return true;
        }
        // Exact verified repair is opt-in for the dedicated signed scene;
        // legacy/ordinary worlds retain the original non-consuming refusal.
        if held.is_some_and(|s|s.item==crate::item::ITEM_ARMADILLO_SCUTE){
            #[cfg(feature="qa-wolf-armor-repair")]
            if self.wolf_repair_scope(){
                let _=self.mobs[index].wolf_repair_armor_held(&mut self.survival,&self.items);
            }
            return true;
        }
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
                self.observe_qa_advancement(crate::advancement::Event::TamedAnimal);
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
        let expected=if cfg!(feature="qa-wolf-entity-atlas"){
            crate::texture::entity_atlas_tile(crate::texture::TILE_WOLF_SHEET+1,
                crate::wolf_variant::WolfVariant::Pale.entity_layer(crate::wolf_variant::WolfSkin::Tame,crate::dye_palette::DyeColor::Red))
        }else{crate::texture::wolf_collar_tile(crate::dye_palette::DyeColor::Red)as u32};
        assert!(sitting_art.iter().all(|v|v.tile==expected));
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
    fn wolf_collar_app_dye_save_without_geometry_change(){
        use crate::dye_palette::DyeColor as C;
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(113);
        for x in 1..=14{for z in 1..=14{app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
        let p=Vec3::new(8.5,150.,8.5);
        app.mobs=vec![Mob::new(MobKind::Wolf,p,9)];
        app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.4,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,C::Blue.dye(),3));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_BONE,3));
        app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,C::Green.dye(),2));
        app.survival.inventory.selected=0;
        app.use_right(true);assert_eq!(app.held_stack().unwrap().count,3);
        assert!(!app.mobs[0].wolf_tamed());
        app.survival.inventory.selected=1;app.use_right(true);app.use_right(true);
        assert!(app.mobs[0].wolf_tamed()&&app.mobs[0].wolf_sitting());assert_eq!(app.mobs[0].wolf_collar(),C::Red);
        let mut red=Vec::new();app.mob_vertices(&mut red,&app.mobs[0]);
        app.survival.inventory.selected=0;app.use_right(true);assert_eq!(app.held_stack().unwrap().count,2);
        assert_eq!(app.mobs[0].wolf_collar(),C::Blue);
        app.use_right(true);assert_eq!(app.held_stack().unwrap().count,2);
        let mut blue=Vec::new();app.mob_vertices(&mut blue,&app.mobs[0]);assert_eq!(red.len(),blue.len());
        for (a,b) in red.iter().zip(&blue){
            assert_eq!(a.position,b.position);assert_eq!(a.normal,b.normal);assert_eq!(a.uv,b.uv);
            assert_eq!(a.color,b.color);assert_eq!(a.light,b.light);
            let expected=|color|if cfg!(feature="qa-wolf-entity-atlas"){
                crate::texture::entity_atlas_tile(crate::texture::TILE_WOLF_SHEET+1,
                    crate::wolf_variant::WolfVariant::Pale.entity_layer(crate::wolf_variant::WolfSkin::Tame,color))
            }else{crate::texture::wolf_collar_tile(color)as u32};
            assert_eq!(a.tile,expected(C::Red));assert_eq!(b.tile,expected(C::Blue));
        }
        app.survival.mode=GameMode::Creative;app.survival.inventory.selected=2;
        app.use_right(true);assert_eq!(app.held_stack().unwrap().count,2);
        assert_eq!(app.mobs[0].wolf_collar(),C::Green);
        app.survival.mode=GameMode::Survival;
        let dir=std::env::temp_dir().join(format!("techcraft-wolf-collar-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA coleira".into(),slug:"qa-coleira".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,79);
        app.load_save_from(&path).unwrap();
        let wolf=app.mobs.iter().find(|m|m.id==9).unwrap();
        assert_eq!(wolf.wolf_collar(),C::Green);assert!(wolf.wolf_sitting());
        assert_eq!(app.survival.inventory.count_item(C::Blue.dye()),2);
        assert_eq!(app.survival.inventory.count_item(C::Green.dye()),2);
        std::fs::remove_dir_all(dir).unwrap();
        println!("WOLF_COLLAR_APP_OK wild=1 survival=1 same=1 creative=1 geometry_exact=1 reopened=1");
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

#[cfg(test)]
#[test]
#[ignore="requer o save descartável de lobo preparado"]
fn wolf_prepared_app_tame_and_reopen() {
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_WOLF_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-lobo-e-domesticacao").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let id=(1u64<<63)|401;let i=|app:&App|app.mobs.iter().position(|m|m.id==id).unwrap();
    assert!(app.mobs[i(&app)].wolf_can_tame());
    app.use_right(true);assert!(!app.mobs[i(&app)].wolf_tamed());
    app.use_right(true);assert!(app.mobs[i(&app)].wolf_tamed()&&app.mobs[i(&app)].wolf_sitting());
    assert_eq!(app.held_stack().unwrap().count,10);
    app.survival.inventory.selected=1;app.use_right(true);
    assert!(!app.mobs[i(&app)].wolf_sitting());
    let start=app.mobs[i(&app)].pos;
    app.player=Player::new(Vec3::new(4.5,start.y,8.5));
    for _ in 0..50{app.update(0.05);}
    let pos=app.mobs[i(&app)].pos;assert!(pos.x<start.x-0.5);
    app.player=Player::new(pos+Vec3::new(0.,0.,2.2));
    let d=pos+Vec3::new(0.,0.4,0.)-app.player.eye();
    app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    app.use_right(true);assert!(app.mobs[i(&app)].wolf_sitting());
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert!(app.mobs[i(&app)].wolf_tamed()&&app.mobs[i(&app)].wolf_sitting());
    assert_eq!(app.mobs[i(&app)].health,40.);assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_BONE),10);
    println!("GENERAL_WOLF_PREPARED_APP_OK failed=1 tamed=1 follow=1 sit=1 health=40 reopened=1 before_save_unchanged=1");
}

#[cfg(test)]
#[test]
fn wolf_armor_app_equip_shear_and_reload(){
    use crate::item::{ITEM_WOLF_ARMOR,ITEM_SHEARS,ITEM_ARMADILLO_SCUTE,ItemName};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(117);
    for x in 1..=14{for z in 1..=14{app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
    let p=Vec3::new(8.5,150.,8.5);app.mobs=vec![Mob::new(MobKind::Wolf,p,9)];
    app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
    app.survival.mode=GameMode::Survival;app.player=Player::new(p+Vec3::new(0.,0.,2.2));
    let d=p+Vec3::new(0.,0.4,0.)-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    let mut armor=ItemStack::new(&app.items,ITEM_WOLF_ARMOR,1);
    assert_eq!(armor.durability,Some(64));armor.durability=Some(39);armor.name=ItemName::new("Guardião");
    app.survival.inventory.slots[0]=Some(armor);app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_SHEARS,1));
    app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,ITEM_WOLF_ARMOR,1));
    app.survival.inventory.slots[3]=Some(ItemStack::new(&app.items,ITEM_ARMADILLO_SCUTE,2));
    app.survival.inventory.selected=0;app.use_right(true);
    assert_eq!(app.held_stack(),Some(armor));assert!(app.mobs[0].wolf_armor().is_none());
    app.mobs[0].wolf_attempt_tame();app.mobs[0].wolf_attempt_tame();assert!(app.mobs[0].wolf_tamed());
    app.use_right(true);assert!(app.held_stack().is_none());assert_eq!(app.mobs[0].wolf_armor(),Some(armor));
    app.survival.inventory.selected=2;app.use_right(true);assert_eq!(app.held_stack().unwrap().durability,Some(64));
    assert_eq!(app.mobs[0].wolf_armor(),Some(armor));
    app.survival.inventory.selected=3;app.use_right(true);assert_eq!(app.held_stack().unwrap().count,2);
    let dir=std::env::temp_dir().join(format!("techcraft-wolf-armor-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA armadura lobo".into(),slug:"qa-armadura-lobo".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,88);
    app.load_save_from(&path).unwrap();let i=app.mobs.iter().position(|m|m.id==9).unwrap();
    assert_eq!(app.mobs[i].wolf_armor(),Some(armor));
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;app.survival.inventory.selected=1;
    let durability=app.held_stack().unwrap().durability.unwrap();app.use_right(true);
    assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    assert!(app.mobs[i].wolf_armor().is_none());assert_eq!(app.drops.iter().filter(|d|d.stack==armor).count(),1);
    app.use_right(true);assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    assert_eq!(app.drops.iter().filter(|d|d.stack==armor).count(),1);assert!(app.save_game());
    assert_eq!(save::load_game(&path).unwrap().versao,76);
    app.load_save_from(&path).unwrap();assert_eq!(app.drops.iter().filter(|d|d.stack==armor).count(),1);
    let i=app.mobs.iter().position(|m|m.id==9).unwrap();assert!(app.mobs[i].wolf_armor().is_none());
    app.survival.mode=GameMode::Creative;app.survival.inventory.selected=2;assert!(app.use_wolf_qa(i));
    assert_eq!(app.held_stack().unwrap().durability,Some(64));assert!(app.mobs[i].wolf_armor().is_some());
    std::fs::remove_dir_all(dir).unwrap();
    println!("WOLF_ARMOR_APP_OK wild_refused=1 equipped=1 named_wear=39 reload=2 shear_drop=1 repeat_refused=1 creative=1");
}
