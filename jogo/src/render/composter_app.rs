//! Native App probe only. No runtime launch, visual or normal-game hook.
//! Uses TechCraft's existing random source, not Java RNG-sequence parity.
use super::*;
use crate::{composter::{PlayerUse,ManualExtract,ExtractRolls},composter_rack as qa};
impl App{
    fn composter_scope(&self)->bool{
        self.current_world.as_ref().is_some_and(|e|self.composter_test_root.as_ref().is_some_and(|r|{
            #[cfg(feature="qa-composter-clock")]
            if self.composter_clock_state.is_some(){return crate::composter_clock::matches(r,&e.save_path);}
            qa::matches(r,&e.save_path)
        }))
            &&self.world.seed==qa::SEED&&self.world.dimension==crate::dimension::Dimension::Overworld
    }
    pub(super) fn composter_use(&mut self,initial:bool){
        if !initial||!self.composter_scope()||self.survival.is_dead()||sneak_pressed(self.mod_keys()){return;}
        let Some(hit)=raycast(&self.world,self.player.eye(),self.player.look_dir(),4.5)else{return;};
        if hit.id!=crate::block::COMPOSTER{return;}
        let Some(mut rack)=self.world.qa_composter.take()else{return;};
        let before=rack.analog(&self.world,hit.block);let index=self.survival.inventory.selected;
        let mut slot=self.survival.inventory.held();
        #[cfg(feature="qa-composter-clock")]
        let mut clock=self.composter_clock_state;
        #[cfg(feature="qa-composter-clock")]
        if clock.is_some_and(|s|!s.can_draw(5)){self.world.qa_composter=Some(rack);return;}
        let use_result=rack.use_item(&self.world,hit.block,&mut slot,&self.items,false,self.survival.mode==GameMode::Creative,||{
            #[cfg(feature="qa-composter-clock")]
            if let Some(state)=clock.as_mut(){return state.uniform();}
            ((self.farm_rng.next()>>11)as f64)*(1.0/9007199254740992.0)
        });
        #[cfg(feature="qa-composter-clock")]
        if matches!(use_result,PlayerUse::Success{..}){self.composter_clock_state=clock;}
        if matches!(use_result,PlayerUse::Success{..}){self.survival.inventory.slots[index]=slot;}
        if use_result==PlayerUse::PassToDefault{
            let rng=&mut self.farm_rng;
            let _result:ManualExtract=rack.extract(&self.world,hit.block,&self.items,&mut self.drops,false,||{
                #[cfg(feature="qa-composter-clock")]
                if let Some(state)=clock.as_mut(){return state.extraction();}
                let offset=std::array::from_fn(|_|((rng.next()>>40)as f32)*(1.0/16777216.0));
                let motion=std::array::from_fn(|_|((rng.next()>>11)as f64)*(1.0/9007199254740992.0));
                ExtractRolls{offset,motion}
            });
            #[cfg(feature="qa-composter-clock")]
            if matches!(_result,ManualExtract::Success{spawned:true,..}){self.composter_clock_state=clock;}
        }
        let after=rack.analog(&self.world,hit.block);self.world.qa_composter=Some(rack);
        if before!=after{self.redstone.notify_furnace_inventory(&self.world,hit.block);#[cfg(feature="qa-composter-mesh")] self.queue_affected(hit.block);}
    }
    #[cfg(feature="qa-composter-clock")]
    pub(super) fn composter_clock_frame(&mut self,dt:f32){
        if !self.composter_scope(){return;}
        let Some(n)=self.composter_clock_state.as_mut().and_then(|s|s.advance(dt))else{return;};
        for _ in 0..n{self.composter_tick();}
    }
    pub(super) fn composter_tick(&mut self){
        if !self.composter_scope(){return;}
        let Some(mut rack)=self.world.qa_composter.take()else{return;};
        let changes=rack.tick(&self.world);self.world.qa_composter=Some(rack);
        if let Some(t)=changes{for p in t.ready{self.redstone.notify_furnace_inventory(&self.world,p);#[cfg(feature="qa-composter-mesh")] self.queue_affected(p);}}
    }
}
#[test]fn composter_actual_app_two_cells_real_ray_compare_and_save(){
    use crate::{block::{AIR,COMPOSTER,comparator_block,comparator_state},item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL,ITEM_STONE},save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-composter-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Clean(root.clone());
    let dir=root.join("mundos/qa-compoteira");std::fs::create_dir_all(&dir).unwrap();std::fs::write(root.join("qa-compoteira-root.txt"),b"TECHCRAFT CPS1 QA ROOT\n").unwrap();std::fs::write(dir.join("qa-compoteira-world.txt"),b"TECHCRAFT CPS1 QA ROOM\n").unwrap();
    let path=dir.join("mundo.dvxl");let pa=IVec3::new(5,150,8);let pb=IVec3::new(10,150,8);
    let ca=pa+IVec3::new(1,0,0);let cb=pb+IVec3::new(1,0,0);
    let mut world=World::new(qa::SEED);for x in 2..=13{for z in 4..=11{for y in 149..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    for p in [pa,pb]{world.set_block_quiet(p,COMPOSTER);}for p in [ca,cb]{world.set_block_quiet(p,comparator_block(2,false,0));}
    let items=ItemRegistry::new();let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,16));sv.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_STONE,2));
    let spawn=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);
    let bytes=save::game_to_bytes(&world,Some(&player),&Default::default());qa::persist(&root,&path,&bytes,&qa::Rack::default()).unwrap();
    let entry=crate::shell::WorldEntry{name:"QA Compoteira".into(),slug:"qa-compoteira".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=App::build(AudioEngine::silent_for_test);a.composter_test_root=Some(root.clone());a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a};
    let click=|a:&mut App,p:IVec3|{a.player.pos=Vec3::new(p.x as f32+0.5,150.,5.5);let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.6,p.z as f32)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,p);a.use_right(true);};
    let settle=|a:&mut App|{for _ in 0..8{a.redstone.tick_for_containers(&mut a.world,0.05,&a.furnaces,&a.chests,&a.items);}};
    let analog=|a:&App,p|a.world.qa_composter.as_ref().unwrap().analog(&a.world,p).unwrap();
    let signal=|a:&App,p|comparator_state(a.world.get_block(p)).unwrap().output;
    let mut a=open();a.survival.inventory.set_selected(0);
    for i in 1..=7{click(&mut a,pa);settle(&mut a);assert_eq!(analog(&a,pa),i);assert_eq!(signal(&a,ca),i);assert_eq!(signal(&a,cb),0);}
    click(&mut a,pa);assert_eq!(a.survival.inventory.count_item(ITEM_PUMPKIN_PIE),9);
    for _ in 0..10{a.update(0.025);}
    assert_eq!(a.world.qa_composter.as_ref().unwrap().pending_ticks(&a.world,pa),Some(15));
    for i in 1..=7{click(&mut a,pb);settle(&mut a);assert_eq!(analog(&a,pb),i);assert_eq!(signal(&a,cb),i);}
    assert_eq!(a.survival.inventory.count_item(ITEM_PUMPKIN_PIE),2);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!((analog(&a,pa),analog(&a,pb)),(7,7));assert_eq!(a.survival.inventory.count_item(ITEM_PUMPKIN_PIE),2);
    for _ in 0..14{a.update(0.05);}settle(&mut a);assert_eq!((signal(&a,ca),signal(&a,cb)),(7,7));
    a.update(0.05);settle(&mut a);assert_eq!((signal(&a,ca),signal(&a,cb)),(8,7));
    a.survival.inventory.set_selected(1);click(&mut a,pa);settle(&mut a);assert_eq!(signal(&a,ca),0);assert_eq!(a.survival.inventory.count_item(ITEM_STONE),2);assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    click(&mut a,pa);assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    for _ in 0..5{a.composter_tick();}settle(&mut a);assert_eq!(signal(&a,cb),8);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!((analog(&a,pa),analog(&a,pb)),(0,8));assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    let original=std::fs::read(&path).unwrap();std::fs::write(root.join("qa-compoteira-root.txt"),b"invalid").unwrap();
    click(&mut a,pb);assert_eq!(analog(&a,pb),8);assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),original);
    assert!(save::game_from_bytes(&original).is_err());
    println!("COMPOSTER_ACTUAL_APP_OK real_clicks=18 positions=2 comparator_independent=1 native_drops=1 no_duplicate=1 reopens=2 invalid_marker=1 legacy_refused=1 fixed_tick_hook=1 frame_updates=25 split_dt=10 render_not_proven=1");
}

#[cfg(feature="qa-composter-clock")]
#[test]
fn composter_actual_app_cps2_partial_tick_rng_reopen(){
    use crate::{block::{AIR,COMPOSTER},composter_clock as clock,item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL,ITEM_SEEDS},save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-composter-cps2-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Clean(root.clone());let dir=root.join("mundos/qa-compoteira-tempo");std::fs::create_dir_all(&dir).unwrap();std::fs::write(root.join("qa-compoteira-tempo-root.txt"),clock::ROOT).unwrap();std::fs::write(dir.join("qa-compoteira-tempo-world.txt"),clock::ROOM).unwrap();
    let path=dir.join("mundo.dvxl");let p=IVec3::new(6,150,8);let q=IVec3::new(10,150,8);let mut world=World::new(qa::SEED);
    for x in 3..=13{for z in 4..=11{for y in 149..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}world.set_block_quiet(p,COMPOSTER);world.set_block_quiet(q,COMPOSTER);
    let items=ItemRegistry::new();let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,16));sv.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_SEEDS,20));
    let spawn=Vec3::new(6.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);let native=save::game_to_bytes(&world,Some(&player),&Default::default());clock::persist(&root,&path,&native,&qa::Rack::default(),clock::State::default()).unwrap();
    let entry=crate::shell::WorldEntry{name:"QA Compoteira Tempo".into(),slug:"qa-compoteira-tempo".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=App::build(AudioEngine::silent_for_test);a.composter_test_root=Some(root.clone());a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a};
    let click=|a:&mut App,p:IVec3|{a.player.pos=Vec3::new(p.x as f32+0.5,150.,5.5);let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.6,p.z as f32)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,p);a.use_right(true);};
    let remain=|a:&App|a.world.qa_composter.as_ref().unwrap().pending_ticks(&a.world,p).unwrap();
    let mut a=open();a.survival.inventory.set_selected(0);
    for _ in 0..7{click(&mut a,p);}assert_eq!(a.composter_clock_state.unwrap().draws(),6);
    click(&mut a,p);assert_eq!(a.composter_clock_state.unwrap().draws(),6);
    a.update(0.025);assert_eq!(remain(&a),20);let half=a.composter_clock_state.unwrap();assert_eq!(half.phase(),f64::from(0.025f32));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.composter_clock_state,Some(half));assert_eq!(remain(&a),20);
    a.screen=ShellScreen::Paused;a.update(0.05);assert_eq!(remain(&a),20);assert_eq!(a.composter_clock_state,Some(half));a.screen=ShellScreen::Playing;
    a.update(0.025);assert_eq!(remain(&a),19);assert_eq!(a.composter_clock_state.unwrap().phase(),0.);
    for _ in 0..19{a.update(0.05);}
    let mut expected=a.composter_clock_state.unwrap();let rolls=expected.extraction();
    a.survival.inventory.set_selected(2);click(&mut a,p);assert_eq!(a.composter_clock_state,Some(expected));
    let d=a.drops.iter().find(|d|d.stack.item==ITEM_BONE_MEAL).unwrap();let offset=|v:f32|f64::from((v-0.5)*0.7);
    assert_eq!(d.pos,Vec3::new((f64::from(p.x)+0.5+offset(rolls.offset[0]))as f32,(f64::from(p.y)+1.01+offset(rolls.offset[1]))as f32,(f64::from(p.z)+0.5+offset(rolls.offset[2]))as f32));
    click(&mut a,p);assert_eq!(a.composter_clock_state,Some(expected));assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    // First valid item has no draw; next attempt uses the stream exactly
    // once, whether accepted roll raises or does not.
    a.survival.inventory.set_selected(1);click(&mut a,q);assert_eq!(a.composter_clock_state,Some(expected));
    let roll=expected.uniform();click(&mut a,q);
    assert_eq!(a.composter_clock_state,Some(expected));assert_eq!(a.world.qa_composter.as_ref().unwrap().analog(&a.world,q),Some(if roll<f64::from(0.3f32){2}else{1}));
    assert_eq!(a.survival.inventory.count_item(ITEM_SEEDS),18);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.composter_clock_state,Some(expected));assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    let original=std::fs::read(&path).unwrap();assert!(save::game_from_bytes(&original).is_err());assert!(qa::open(&root,&path).is_err());
    std::fs::write(root.join("qa-compoteira-tempo-root.txt"),b"invalid").unwrap();assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),original);
    println!("COMPOSTER_ACTUAL_CPS2_OK cps1_isolated=1 actual_half_tick_reopen=1 paused_no_advance=1 ticks_after_reopen=20 rng_draws=12 first_no_draw=1 level7_no_draw=1 extraction_draws5=1 probabilistic_seed_exact=1 drop_unique=1 reopens=2 signed_refused=1");
}
