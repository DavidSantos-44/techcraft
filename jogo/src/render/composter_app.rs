//! Native App probe only. No runtime launch, visual or normal-game hook.
//! Uses TechCraft's existing random source, not Java RNG-sequence parity.
use super::*;
use crate::{composter::{PlayerUse,ManualExtract,ExtractRolls},composter_rack as qa};
impl App{
    #[cfg(feature="qa-composter-feedback")]
    fn composter_feedback_sound(&mut self,p:IVec3,sound:Sound){
        let (sy,cy)=self.player.yaw.sin_cos();
        let right=Vec3::new(cy,0.,-sy);
        self.audio.play_at(sound,self.player.eye(),right,Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5));
    }
    pub(super) fn composter_scope(&self)->bool{
        self.current_world.as_ref().is_some_and(|e|self.composter_test_root.as_ref().is_some_and(|r|{
            #[cfg(any(all(test,feature="qa-composter-hopper-app"),feature="qa-composter-hopper-runtime"))]
            if self.composter_hopper_active{return save::composter_hopper_profile::matches(r,&e.save_path);}
            #[cfg(feature="qa-composter-clock")]
            if self.composter_clock_state.is_some(){return crate::composter_clock::matches(r,&e.save_path);}
            qa::matches(r,&e.save_path)
        }))
            &&self.world.seed==qa::SEED&&self.world.dimension==crate::dimension::Dimension::Overworld
    }
    pub(super) fn composter_use(&mut self,initial:bool){
        if !initial||!self.composter_scope()||self.survival.is_dead()||sneak_pressed(self.mod_keys()){return;}
        let Some(hit)=raycast(&self.world,self.player.eye(),self.player.look_dir(),4.5)else{return;};
        #[cfg(any(all(test,feature="qa-composter-hopper-ui"),feature="qa-composter-hopper-runtime"))]
        if self.composter_hopper_active{
            use save::composter_hopper_profile as profile;
            if hit.id==crate::block::HOPPER&&profile::HOPPERS.contains(&hit.block){self.open_hopper_qa(hit.block);return;}
            if hit.id==crate::block::CHEST&&profile::CHESTS.contains(&hit.block){self.open_chest(hit.block);return;}
            if [profile::LEVER,profile::LOWER_LEVER].contains(&hit.block)&&matches!(hit.id,crate::block::LEVER_ON|crate::block::LEVER_OFF){
                self.redstone.toggle_lever(&mut self.world,hit.block);self.queue_affected(hit.block);return;
            }
        }
        if hit.id!=crate::block::COMPOSTER{
            #[cfg(feature="qa-composter-lifecycle")]
            self.composter_place_hit(hit);
            return;
        }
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
        #[cfg(feature="qa-composter-feedback")]
        if let PlayerUse::Success{level_event_1500:Some(data),..}=use_result{
            let event=if data==1{Sound::ComposterFillSuccess}else{Sound::ComposterFill};
            self.composter_feedback_sound(hit.block,event);
        }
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
            #[cfg(feature="qa-composter-feedback")]
            if matches!(_result,ManualExtract::Success{spawned:true,..}){self.composter_feedback_sound(hit.block,Sound::ComposterEmpty);}
        }
        let after=rack.analog(&self.world,hit.block);self.world.qa_composter=Some(rack);
        if before!=after{#[cfg(feature="qa-composter-feedback")] self.world.notify_observer_sensor(hit.block);self.redstone.notify_furnace_inventory(&self.world,hit.block);#[cfg(feature="qa-composter-mesh")] self.queue_affected(hit.block);}
    }
    #[cfg(feature="qa-composter-clock")]
    pub(super) fn composter_clock_frame(&mut self,dt:f32){
        if !self.composter_scope(){return;}
        #[cfg(any(all(test,feature="qa-composter-hopper-app"),feature="qa-composter-hopper-runtime"))]
        if self.composter_hopper_active&&(!save::composter_hopper_profile::live_allowed(&self.world,&self.tech,&self.chests,&self.items)
            ||self.composter_clock_state.is_none_or(|s|!s.can_draw(2))){return;}
        let Some(n)=self.composter_clock_state.as_mut().and_then(|s|s.advance(dt))else{return;};
        for _ in 0..n{
            self.composter_tick();
            #[cfg(any(all(test,feature="qa-composter-hopper-app"),feature="qa-composter-hopper-runtime"))]
            if self.composter_hopper_active{self.composter_hopper_tick();}
        }
    }
    #[cfg(any(all(test,feature="qa-composter-hopper-app"),feature="qa-composter-hopper-runtime"))]
    fn composter_hopper_tick(&mut self){
        use crate::{composter_hopper as h,save::composter_hopper_profile as profile};
        if !self.composter_scope()||!profile::live_allowed(&self.world,&self.tech,&self.chests,&self.items){return;}
        let Some(mut rack)=self.world.qa_composter.take()else{return;};
        let Some(mut state)=self.composter_clock_state else{self.world.qa_composter=Some(rack);return;};
        let old=rack.analog(&self.world,profile::COMPOST);
        let input=h::tick_in(&mut rack,&self.world,profile::HOPPERS[1],self.tech.kinetic.nodes.get_mut(&profile::HOPPERS[1]).unwrap(),self.chests.get_mut(&profile::CHESTS[1]).unwrap(),&self.items,||state.uniform());
        let output=h::tick_out(&mut rack,&self.world,profile::HOPPERS[0],self.tech.kinetic.nodes.get_mut(&profile::HOPPERS[0]).unwrap(),self.chests.get_mut(&profile::CHESTS[0]).unwrap(),&self.items);
        let new=rack.analog(&self.world,profile::COMPOST);self.world.qa_composter=Some(rack);self.composter_clock_state=Some(state);
        if old!=new{self.redstone.notify_furnace_inventory(&self.world,profile::COMPOST);self.world.notify_observer_sensor(profile::COMPOST);#[cfg(feature="qa-composter-mesh")] self.queue_affected(profile::COMPOST);}
        for (i,r) in [(1,input),(0,output)]{if r.is_some_and(|r|r.pushed||r.pulled){self.redstone.notify_chest_inventory(&self.world,profile::CHESTS[i]);self.redstone.notify_chest_inventory(&self.world,profile::HOPPERS[i]);}}
    }
    pub(super) fn composter_tick(&mut self){
        if !self.composter_scope(){return;}
        let Some(mut rack)=self.world.qa_composter.take()else{return;};
        let changes=rack.tick(&self.world);self.world.qa_composter=Some(rack);
        if let Some(t)=changes{for p in t.ready{#[cfg(feature="qa-composter-feedback")] {self.world.notify_observer_sensor(p);self.composter_feedback_sound(p,Sound::ComposterReady);}self.redstone.notify_furnace_inventory(&self.world,p);#[cfg(feature="qa-composter-mesh")] self.queue_affected(p);}}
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
    #[cfg(feature="qa-composter-feedback")]
    let feedback=|a:&mut App|a.audio.drain_test_events().into_iter().filter(|s|matches!(s,Sound::ComposterFill|Sound::ComposterFillSuccess|Sound::ComposterReady|Sound::ComposterEmpty)).collect::<Vec<_>>();
    let mut a=open();a.survival.inventory.set_selected(0);
    #[cfg(feature="qa-composter-feedback")]
    {feedback(&mut a);}
    for _ in 0..7{click(&mut a,p);}assert_eq!(a.composter_clock_state.unwrap().draws(),6);
    #[cfg(feature="qa-composter-feedback")]
    assert_eq!(feedback(&mut a),vec![Sound::ComposterFillSuccess;7]);
    click(&mut a,p);assert_eq!(a.composter_clock_state.unwrap().draws(),6);
    #[cfg(feature="qa-composter-feedback")] assert!(feedback(&mut a).is_empty());
    a.update(0.025);assert_eq!(remain(&a),20);let half=a.composter_clock_state.unwrap();assert_eq!(half.phase(),f64::from(0.025f32));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.composter_clock_state,Some(half));assert_eq!(remain(&a),20);
    a.screen=ShellScreen::Paused;a.update(0.05);assert_eq!(remain(&a),20);assert_eq!(a.composter_clock_state,Some(half));a.screen=ShellScreen::Playing;
    a.update(0.025);assert_eq!(remain(&a),19);assert_eq!(a.composter_clock_state.unwrap().phase(),0.);
    for _ in 0..19{a.update(0.05);}
    #[cfg(feature="qa-composter-feedback")] assert_eq!(feedback(&mut a),vec![Sound::ComposterReady]);
    let mut expected=a.composter_clock_state.unwrap();let rolls=expected.extraction();
    a.survival.inventory.set_selected(2);click(&mut a,p);assert_eq!(a.composter_clock_state,Some(expected));
    let d=a.drops.iter().find(|d|d.stack.item==ITEM_BONE_MEAL).unwrap();let offset=|v:f32|f64::from((v-0.5)*0.7);
    assert_eq!(d.pos,Vec3::new((f64::from(p.x)+0.5+offset(rolls.offset[0]))as f32,(f64::from(p.y)+1.01+offset(rolls.offset[1]))as f32,(f64::from(p.z)+0.5+offset(rolls.offset[2]))as f32));
    click(&mut a,p);assert_eq!(a.composter_clock_state,Some(expected));assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    #[cfg(feature="qa-composter-feedback")] assert_eq!(feedback(&mut a),vec![Sound::ComposterEmpty]);
    // First valid item has no draw; next attempt uses the stream exactly
    // once, whether accepted roll raises or does not.
    a.survival.inventory.set_selected(1);click(&mut a,q);assert_eq!(a.composter_clock_state,Some(expected));
    let roll=expected.uniform();click(&mut a,q);
    assert_eq!(a.composter_clock_state,Some(expected));assert_eq!(a.world.qa_composter.as_ref().unwrap().analog(&a.world,q),Some(if roll<f64::from(0.3f32){2}else{1}));
    assert_eq!(a.survival.inventory.count_item(ITEM_SEEDS),18);
    #[cfg(feature="qa-composter-feedback")] assert_eq!(feedback(&mut a),vec![Sound::ComposterFillSuccess,Sound::ComposterFillSuccess]);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.composter_clock_state,Some(expected));assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    #[cfg(feature="qa-composter-feedback")]
    {
        assert!(feedback(&mut a).is_empty()); // no ready/empty replay
        let before=a.world.qa_composter.as_ref().unwrap().analog(&a.world,q).unwrap();
        let mut next=expected;let roll=next.uniform();assert!(roll>=f64::from(0.3f32));
        a.survival.inventory.set_selected(1);click(&mut a,q);
        assert_eq!(a.survival.inventory.count_item(ITEM_SEEDS),17);assert_eq!(a.composter_clock_state,Some(next));
        assert_eq!(a.world.qa_composter.as_ref().unwrap().analog(&a.world,q),Some(before));
        assert_eq!(feedback(&mut a),vec![Sound::ComposterFill]);
        assert!(a.save_game(),"{}",a.error_message);drop(a);a=open();assert!(feedback(&mut a).is_empty());
        println!("COMPOSTER_FEEDBACK_APP_OK raised_events=9 failure_event=1 failure_debit=1 level7_silent=1 ready_once=1 empty_once=1 reload_silent=1");
    }
    let original=std::fs::read(&path).unwrap();assert!(save::game_from_bytes(&original).is_err());assert!(qa::open(&root,&path).is_err());
    std::fs::write(root.join("qa-compoteira-tempo-root.txt"),b"invalid").unwrap();assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),original);
    println!("COMPOSTER_ACTUAL_CPS2_OK cps1_isolated=1 actual_half_tick_reopen=1 paused_no_advance=1 ticks_after_reopen=20 rng_draws=12 first_no_draw=1 level7_no_draw=1 extraction_draws5=1 probabilistic_seed_exact=1 drop_unique=1 reopens=2 signed_refused=1");
}

#[cfg(feature="qa-composter-runtime")]
pub fn composter_runtime_process_probe()->Result<(),String>{
    use crate::{composter_clock as clock,composter_runtime as runtime,block::{COMPOSTER,comparator_state},item::{ITEM_BONE_MEAL,ITEM_PUMPKIN_PIE}};
    let root=runtime::root().ok_or("missing P root")?;
    let proof=root.join("qa-compoteira-process-proof.txt");
    if !proof.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())||std::fs::read(proof).ok().as_deref()!=Some(b"TECHCRAFT COMPOSTER DISPOSABLE PROCESS PROOF 1\n"){return Err("missing disposable process marker".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("composter-proof-audio.cfg"))));
    let path=root.join("mundos/qa-compoteira-tempo/mundo.dvxl");
    let open=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let e=a.worlds.iter().find(|e|e.slug=="qa-compoteira-tempo").cloned().ok_or("P room missing")?;
        a.start_loading("Abrir Compoteira QA",PendingAction::Open(e));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.world.qa_composter.is_none(){return Err(format!("P open failed: {}",a.error_message));}
        a.grabbed=true;a.eco=None;Ok(())
    };
    open(&mut a)?;
    let p=IVec3::new(5,150,8);let q=IVec3::new(10,150,8);let ca=p+IVec3::new(1,0,0);
    let rack=|a:&App,i|a.world.qa_composter.as_ref().and_then(|r|r.analog(&a.world,i));
    if rack(&a,p)!=Some(0)||rack(&a,q)!=Some(0)||a.composter_clock_state!=Some(clock::State::default())||a.survival.inventory.count_item(ITEM_PUMPKIN_PIE)!=32{return Err("nonpristine P scene".into());}
    let click=|a:&mut App,pos:IVec3|->Result<(),String>{
        a.player.pos=Vec3::new(pos.x as f32+0.5,150.,5.5);
        let d=Vec3::new(pos.x as f32+0.5,pos.y as f32+0.6,pos.z as f32)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        if !raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).is_some_and(|h|h.block==pos&&h.id==COMPOSTER){return Err("P ray refused".into());}
        a.use_right(true);Ok(())
    };
    let mesh=|a:&App|->Result<crate::meshing::Mesh,String>{
        let cp=crate::chunk::ChunkPos::from_world(p.x,p.z);
        let ch=a.world.chunk(cp).ok_or("P mesh chunk missing")?;
        let snapshot=crate::meshing::ChunkSnapshot::capture_world(ch,&a.world,None);
        let mut meshes=crate::meshing::mesh_snapshot_sections_with_models(&snapshot,&a.world.registry,Some(&runtime::data().ok_or("P models missing")?.models));
        Ok(std::mem::take(&mut meshes[(p.y/crate::chunk::SECTION_HEIGHT)as usize]))
    };
    runtime::check_runtime()?;
    let mut atlas=crate::texture::generate_atlas();let stride=(crate::texture::TILE_SIZE*crate::texture::TILE_SIZE*4)as usize;
    let extra=runtime::extra_layers();let base=crate::texture::atlas_layers()-extra;
    if atlas.len()!=crate::texture::atlas_layers()as usize*stride{return Err("P atlas size mismatch".into());}
    let tail=atlas[base as usize*stride..].to_vec();let _=crate::texpack::apply_to_atlas(&mut atlas);
    if atlas[base as usize*stride..]!=tail{return Err("P local atlas tail changed".into());}
    let empty_mesh=mesh(&a)?;
    a.survival.inventory.set_selected(0);for level in 1..=7{click(&mut a,p)?;if rack(&a,p)!=Some(level){return Err("P level mismatch".into());}}
    if a.survival.inventory.count_item(ITEM_PUMPKIN_PIE)!=25||rack(&a,q)!=Some(0){return Err("P debit/cell mismatch".into());}
    let fill_mesh=mesh(&a)?;if fill_mesh==empty_mesh{return Err("P fill mesh unchanged".into());}
    a.update(0.025);if !a.save_game(){return Err(a.error_message.clone());}
    a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("composter-proof-audio.cfg"))));open(&mut a)?;if a.composter_clock_state.is_none_or(|s|s.draws()!=6||s.phase()!=f64::from(0.025f32)){return Err("P reopen clock mismatch".into());}
    a.update(0.025);for _ in 0..19{a.update(0.05);}
    for _ in 0..6{a.redstone.tick_for_containers(&mut a.world,0.05,&a.furnaces,&a.chests,&a.items);}
    if rack(&a,p)!=Some(8)||comparator_state(a.world.get_block(ca)).is_none_or(|s|s.output!=8){return Err("P maturity/comparator mismatch".into());}
    let ready_mesh=mesh(&a)?;if ready_mesh==fill_mesh{return Err("P ready mesh unchanged".into());}
    a.survival.inventory.set_selected(3);click(&mut a,p)?;click(&mut a,p)?;
    if rack(&a,p)!=Some(0)||a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count()!=1{return Err("P extraction mismatch".into());}
    if !a.save_game(){return Err(a.error_message.clone());}
    a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("composter-proof-audio.cfg"))));open(&mut a)?;
    if rack(&a,p)!=Some(0)||a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count()!=1||a.composter_clock_state.is_none_or(|s|s.draws()!=11){return Err("P final reopen mismatch".into());}
    let after=std::fs::read(&path).map_err(|e|e.to_string())?;
    if save::game_from_bytes(&after).is_ok(){return Err("P ordinary reader unexpectedly accepted".into());}
    println!("COMPOSTER_RUNTIME_PROCESS_OK actual_exe=1 rays=9 half_tick_reopened=1 two_reopens=1 levels=9 model_transitions=2 atlas_tail_exact=1 cmp8=1 unique_drop=1 ordinary_refused=1 rng11=1");
    #[cfg(feature="qa-composter-lifecycle")]
    {
        use crate::{item::{ITEM_COMPOSTER,ITEM_IRON_AXE},block::{AIR,STONE},composter_lifecycle as life};
        let [pa,pb]=life::POINTS;
        if !a.composter_lifecycle_active()||a.survival.inventory.count_item(ITEM_COMPOSTER)!=2{return Err("P lifecycle stage missing".into());}
        let floor_aim=|a:&mut App,p:IVec3,inside:bool|->Result<(),String>{
            a.player.pos=Vec3::new(p.x as f32+0.5,150.,if inside{p.z as f32+0.5}else{p.z as f32-1.8});
            let d=Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)-a.player.eye();
            a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
            let floor=p+IVec3::new(0,-1,0);if !raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).is_some_and(|h|h.block==floor&&h.id==STONE&&h.normal==IVec3::new(0,1,0)){return Err("P floor ray failed".into());}
            a.use_right(true);Ok(())
        };
        a.survival.inventory.set_selected(4);floor_aim(&mut a,pa,true)?;
        if a.world.get_block(pa)!=AIR||a.survival.inventory.count_item(ITEM_COMPOSTER)!=2{return Err("P colliding placement admitted".into());}
        floor_aim(&mut a,pa,false)?;floor_aim(&mut a,pb,false)?;
        if rack(&a,pa)!=Some(0)||rack(&a,pb)!=Some(0)||a.survival.inventory.count_item(ITEM_COMPOSTER)!=0{return Err("P placement not empty/debit".into());}
        let aim=|a:&mut App,p:IVec3|{
            a.player.pos=Vec3::new(p.x as f32+0.5,150.,p.z as f32-1.8);
            let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.6,p.z as f32)-a.player.eye();
            a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        };
        a.survival.inventory.set_selected(0);aim(&mut a,pa);for _ in 0..7{a.use_right(true);}
        for _ in 0..20{a.update(0.05);}
        if rack(&a,pa)!=Some(8){return Err("P placed composter not ready".into());}
        let begin=|a:&mut App,p:IVec3,i:usize|{aim(a,p);a.grabbed=true;a.player.on_ground=true;a.player.in_water=false;a.player.head_in_water=false;a.player.in_lava=false;a.player.flying=false;a.player.gliding=false;a.survival.inventory.set_selected(i);a.mouse_left=true;};
        let block_drops=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_COMPOSTER).count();
        let meal_drops=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count();
        let b=block_drops(&a);let m=meal_drops(&a);
        // A prior bone-meal pickup may occupy the originally empty
        // slot. Select a genuinely empty hotbar cell, as the user would.
        let hand=a.survival.inventory.slots[..crate::item::HOTBAR_SLOTS].iter().position(Option::is_none).ok_or("P empty hand missing")?;
        begin(&mut a,pb,hand);for _ in 0..17{a.break_tick(0.05);}if rack(&a,pb)!=Some(0)||a.breaking.progress<0.9{return Err(format!("P hand admission/progress invalid: {}",a.breaking.progress));}
        a.break_tick(0.05);if a.world.get_block(pb)!=AIR||block_drops(&a)!=b+1{return Err("P hand break mismatch".into());}
        let axe=a.survival.inventory.slots[5].ok_or("P axe missing")?;if axe.item!=ITEM_IRON_AXE{return Err("P axe wrong".into());}
        begin(&mut a,pa,5);a.break_tick(0.05);a.mouse_left=false;a.break_tick(0.05);
        begin(&mut a,pa,5);for _ in 0..2{a.break_tick(0.05);}if rack(&a,pa)!=Some(8){return Err("P axe early/cancel mismatch".into());}
        a.break_tick(0.05);if a.world.get_block(pa)!=AIR||block_drops(&a)!=b+2||meal_drops(&a)!=m+1||a.survival.inventory.slots[5].and_then(|s|s.durability)!=axe.durability.map(|v|v-1){return Err("P ready break loot/wear mismatch".into());}
        a.mouse_left=false;a.break_tick(0.05);let expected=a.drops.clone();if !a.save_game(){return Err(a.error_message.clone());}
        a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("composter-proof-audio.cfg"))));open(&mut a)?;
        if a.world.get_block(pa)!=AIR||a.world.get_block(pb)!=AIR||a.drops!=expected{return Err("P lifecycle save mismatch".into());}
        println!("COMPOSTER_LIFECYCLE_PROCESS_OK actual_placements=2 collision_refused=1 hand18=1 axe3=1 release_cancel=1 ready_loot=2 empty_loot=1 wear1=1 reopen_exact=1 designated_only=1");
    }
    Ok(())
}

#[cfg(feature="qa-composter-lifecycle")]
impl App{
    fn composter_lifecycle_active(&self)->bool{
        self.composter_clock_state.is_some()&&self.current_world.as_ref().is_some_and(|e|self.composter_test_root.as_ref().is_some_and(|r|crate::composter_lifecycle::matches(r,&e.save_path)))
    }
    fn composter_place_hit(&mut self,hit:crate::raycast::RayHit){
        if !self.composter_lifecycle_active()||hit.id!=crate::block::STONE||hit.normal!=IVec3::new(0,1,0){return;}
        let p=hit.place_pos();let Some(mut rack)=self.world.qa_composter.take()else{return;};
        let i=self.survival.inventory.selected;let mut slot=self.survival.inventory.held();
        let player=self.player.aabb();let mobs=&self.mobs;
        let placed=crate::composter_lifecycle::place(&mut rack,&mut self.world,p,&mut slot,&self.items,self.survival.mode==GameMode::Creative,|boxes|{
            boxes.iter().all(|b|!b.intersects(player)&&mobs.iter().all(|m|!m.aabb().intersects(*b)))
        });
        self.world.qa_composter=Some(rack);
        if placed{self.survival.inventory.slots[i]=slot;self.world.relight_positions(&affected_chunks(p));self.queue_affected(p);self.redstone.notify(p);self.redstone.notify_furnace_inventory(&self.world,p);self.fluids.notify(p);}
    }
    fn composter_mining_reset(&mut self){self.composter_mining.reset();self.breaking.reset();}
    pub(super) fn composter_break_tick(&mut self,dt:f32){
        if !self.mouse_left||!self.grabbed||self.ui_open||self.survival.is_dead()||!self.composter_lifecycle_active()||!dt.is_finite()||!(0.0..=0.25).contains(&dt){
            self.composter_mining_reset();return;
        }
        let creative=self.survival.mode==GameMode::Creative;
        if !creative&&(!self.player.on_ground||self.player.in_water||self.player.head_in_water||self.player.in_lava||self.player.flying||self.player.gliding||!self.survival.effects.is_empty()){
            self.composter_mining_reset();return;
        }
        let Some(hit)=raycast(&self.world,self.player.eye(),self.player.look_dir(),4.5)else{self.composter_mining_reset();return;};
        if hit.id!=crate::block::COMPOSTER||!crate::composter_lifecycle::POINTS.contains(&hit.block){self.composter_mining_reset();return;}
        let p=hit.block;
        let progress=if creative{1.}else{
            let Some(v)=self.composter_mining.advance(p,self.survival.inventory.selected,self.survival.inventory.held(),&self.items,dt)else{self.composter_mining_reset();return;};v
        };
        self.breaking.target=Some(p);self.breaking.block=hit.id;self.breaking.progress=progress.min(1.);
        if progress<1.{return;}
        let Some(mut rack)=self.world.qa_composter.take()else{self.composter_mining_reset();return;};
        let broken=crate::composter_lifecycle::break_admitted(&mut rack,&mut self.world,p,&mut self.survival,&mut self.drops,&self.items);
        self.world.qa_composter=Some(rack);self.composter_mining_reset();
        if broken{self.world.relight_positions(&affected_chunks(p));self.queue_affected(p);self.redstone.notify(p);self.redstone.notify_furnace_inventory(&self.world,p);self.fluids.notify(p);}
    }
}

#[cfg(feature="qa-composter-hopper-app")]
#[test]fn composter_hopper_actual_app_cps3_two_native_timers(){
    use crate::{save::composter_hopper_profile as profile,composter_clock as clock,block::{AIR,COMPOSTER,HOPPER,CHEST,STONE,LEVER_ON},item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL,ITEM_SEEDS,ITEM_STONE},save::{SaveExtras,PlayerSave}};
    let root=std::env::temp_dir().join(format!("tc-cps3-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Clean(root.clone());let dir=root.join("mundos/qa-compoteira-funis");std::fs::create_dir_all(&dir).unwrap();
    let marker=root.join("qa-compoteira-funis-root.txt");std::fs::write(&marker,profile::ROOT).unwrap();std::fs::write(dir.join("qa-compoteira-funis-world.txt"),profile::ROOM).unwrap();
    let path=dir.join("mundo.dvxl");let mut world=World::new(qa::SEED);
    for x in 2..=9{for z in 2..=9{for y in 147..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==147{STONE}else{AIR});}}}
    world.set_block_quiet(profile::COMPOST,COMPOSTER);let mut tech=TechState::new();let mut chests=HashMap::new();
    for p in profile::HOPPERS{world.set_block_quiet(p,HOPPER);tech.ensure_kinetic(p);}
    for p in profile::CHESTS{world.set_block_quiet(p,CHEST);chests.insert(p,crate::storage::ChestState::new());}
    let items=ItemRegistry::new();let in_h=profile::HOPPERS[1];let out_h=profile::HOPPERS[0];
    let source=profile::CHESTS[1];let sink=profile::CHESTS[0];
    tech.kinetic.nodes.get_mut(&in_h).unwrap().store_hopper_slots_qa([None,None,Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7)),None,Some(ItemStack::new(&items,ITEM_STONE,5))]);
    chests.get_mut(&source).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,2));
    let lever=in_h+IVec3::new(0,0,1);world.set_block_quiet(lever,LEVER_ON);
    #[cfg(feature="qa-composter-hopper-ui")]
    let comparator=in_h+IVec3::new(1,0,0);
    #[cfg(feature="qa-composter-hopper-ui")]
    world.set_block_quiet(comparator,crate::block::comparator_block(2,false,0));
    let mut sv=SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_STONE,64));let spawn=Vec3::new(3.5,148.,3.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let native=save::game_to_bytes_dimensions(qa::SEED,&world,Some(&player),&extras,&[]);
    profile::persist(&root,&path,&native,&qa::Rack::default(),clock::State::default(),&tech,&items).unwrap();
    let entry=crate::shell::WorldEntry{name:"QA funis".into(),slug:"qa-compoteira-funis".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=App::build(AudioEngine::silent_for_test);a.composter_test_root=Some(root.clone());a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a};
    let level=|a:&App|a.world.qa_composter.as_ref().unwrap().analog(&a.world,profile::COMPOST).unwrap();
    let mut a=open();assert!(a.composter_hopper_active);assert_eq!(a.tech.kinetic.nodes[&in_h].hopper_slots_qa()[2].unwrap().count,7);
    #[cfg(feature="qa-composter-hopper-ui")]
    {
        let original=a.player.pos;
        // Real view/click into the upper hopper. From the north side,
        // the chest above and composter below cannot intercept this ray.
        a.player.pos=Vec3::new(5.5,150.,2.5);
        let d=Vec3::new(5.5,151.5,5.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,in_h);
        a.use_right(true);assert_eq!(a.hopper_qa_open,Some(in_h));
        let layout=a.hopper_qa_layout();assert_eq!(layout.chest_len,5);assert!(!a.hopper_qa_vertices().is_empty());
        let aim=|(x0,y0,x1,y1):(f32,f32,f32,f32)|((x0+x1)/2.,(y0+y1)/2.);
        let settle=|a:&mut App|{for _ in 0..5{a.tick_scoped_redstone(0.1);}crate::block::comparator_state(a.world.get_block(comparator)).unwrap().output};
        assert_eq!(settle(&mut a),1);
        a.mouse_ndc=aim(layout.inventory[0]);a.ui_click(false);
        assert_eq!(a.cursor_stack.unwrap().count,64);
        a.mouse_ndc=aim(layout.chest[3]);a.ui_click(false);assert_eq!(a.tech.kinetic.nodes[&in_h].hopper_slots_qa()[3].unwrap().count,64);assert_eq!(settle(&mut a),4);
        assert!(a.save_game(),"{}",a.error_message);drop(a);a=open();
        assert_eq!(a.tech.kinetic.nodes[&in_h].hopper_slots_qa()[3].unwrap().count,64);assert_eq!(settle(&mut a),4);
        a.player.pos=Vec3::new(5.5,150.,2.5);let d=Vec3::new(5.5,151.5,5.5)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);assert_eq!(a.hopper_qa_open,Some(in_h));a.mouse_ndc=aim(a.hopper_qa_layout().chest[3]);
        a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.keys.remove(&KeyCode::ShiftLeft);
        assert!(a.tech.kinetic.nodes[&in_h].hopper_slots_qa()[3].is_none());assert_eq!(a.survival.inventory.count_item(ITEM_STONE),64);assert_eq!(settle(&mut a),1);
        a.close_ui();a.player.pos=Vec3::new(5.5,151.,2.5);
        let d=Vec3::new(5.5,152.5,5.5)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,source);
        a.use_right(true);assert_eq!(a.chest_open,Some(source));assert_eq!(a.chests[&source].slots[0].unwrap().count,2);
        a.close_ui();a.player.pos=original;a.grabbed=true;
        println!("COMPOSTER_CPS3_HOPPER_UI_OK real_raycast=2 five_slots=1 hud_vertices=1 move64=1 shift_return64=1 comparator_1_4_1=1 ui_reopen=1 chest_open=1 native_tail_unchanged=1");
    }
    a.update(0.05);assert_eq!(level(&a),0);assert_eq!(a.chests[&source].slots[0].unwrap().count,2);
    a.world.set_block_quiet(lever,AIR);
    let unrelated:HashMap<_,_>=a.chests.iter().filter(|(p,_)|!profile::CHESTS.contains(p)).map(|(p,c)|(*p,c.clone())).collect();
    assert!(!unrelated.is_empty(),"App materializes independent native chests");
    assert!(profile::live_allowed(&a.world,&a.tech,&a.chests,&a.items));
    a.update(0.025);assert_eq!(level(&a),0);assert_eq!(a.composter_clock_state.unwrap().phase(),f64::from(0.025f32));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();a.screen=ShellScreen::Paused;a.update(0.05);assert_eq!(level(&a),0);a.screen=ShellScreen::Playing;
    a.update(0.025);assert_eq!(level(&a),1);assert_eq!(a.tech.kinetic.nodes[&in_h].hopper_cooldown,8);assert_eq!(a.chests[&source].slots[0].unwrap().count,1);
    // If common tech ticks these two nodes a second time, cooldown/slot
    // count changes immediately; native scheduler is explicitly bypassed.
    for _ in 0..7{a.update(0.05);}assert_eq!(a.tech.kinetic.nodes[&in_h].hopper_cooldown,1);assert_eq!(level(&a),1);
    a.update(0.05);assert_eq!(a.tech.kinetic.nodes[&in_h].hopper_cooldown,8);assert!(a.chests[&source].is_empty());assert_eq!(a.composter_clock_state.unwrap().draws(),1);
    // Finish via actual update; it spends remaining seeds and seven pies,
    // then automatic output resets only once and enters the bottom hopper.
    for _ in 0..180{a.update(0.05);if a.tech.kinetic.nodes[&out_h].hopper_slots_qa().iter().flatten().any(|s|s.item==ITEM_BONE_MEAL){break;}}
    assert_eq!(level(&a),0);assert_eq!(a.tech.kinetic.nodes[&out_h].hopper_buffer.unwrap().item,ITEM_BONE_MEAL);assert!(a.chests[&sink].is_empty());
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.tech.kinetic.nodes[&out_h].hopper_cooldown,8);assert_eq!(a.tech.kinetic.nodes[&out_h].hopper_buffer.unwrap().item,ITEM_BONE_MEAL);
    for _ in 0..8{a.update(0.05);}assert_eq!(a.chests[&sink].slots[0],Some(ItemStack::new(&items,ITEM_BONE_MEAL,1)));
    for _ in 0..16{a.update(0.05);}assert_eq!(a.chests[&sink].slots.iter().flatten().map(|s|s.count as u32).sum::<u32>(),1);
    assert_eq!(a.tech.kinetic.nodes[&in_h].hopper_slots_qa()[4].unwrap().count,5);assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.chests[&sink].slots[0].unwrap().count,1);for (p,c) in unrelated{assert_eq!(a.chests.get(&p),Some(&c));}let old=std::fs::read(&path).unwrap();let snapshot=a.tech.clone();
    std::fs::write(&marker,b"invalid").unwrap();a.update(0.05);assert_eq!(a.tech,snapshot);assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),old);
    let blank=App::build(AudioEngine::silent_for_test);assert!(!blank.composter_hopper_active);
    println!("COMPOSTER_CPS3_APP_OK powered_hold=1 exact8=1 double_tick_refused=1 half_tick_reopen=1 paused_hold=1 source_empty=1 output_transit=1 delivery_once=1 reopens=3 marker_invalid_freeze=1 old_file_intact=1 normal_off=1");
}


#[cfg(feature="qa-composter-feedback")]
#[test]
fn composter_feedback_observer_only_real_state_change(){
    use crate::{block::{AIR,COMPOSTER},composter_clock as clock,item::ITEM_SEEDS,observer as obs,save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-composter-observer-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/qa-compoteira-tempo");std::fs::create_dir_all(&dir).unwrap();std::fs::write(root.join("qa-compoteira-tempo-root.txt"),clock::ROOT).unwrap();std::fs::write(dir.join("qa-compoteira-tempo-world.txt"),clock::ROOM).unwrap();
    let path=dir.join("mundo.dvxl");let p=IVec3::new(6,150,8);let observer=p+IVec3::new(0,0,1);let mut world=World::new(qa::SEED);
    for x in 3..=10{for z in 4..=11{for y in 149..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    world.set_block_quiet(p,COMPOSTER);world.set_block_quiet(observer,obs::block(0,false));
    let items=ItemRegistry::new();let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,8));
    let spawn=Vec3::new(6.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);let native=save::game_to_bytes(&world,Some(&player),&Default::default());clock::persist(&root,&path,&native,&qa::Rack::default(),clock::State::default()).unwrap();
    let mut a=App::build(AudioEngine::silent_for_test);a.composter_test_root=Some(root.clone());a.current_world=Some(crate::shell::WorldEntry{name:"QA".into(),slug:"qa-compoteira-tempo".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;
    let click=|a:&mut App|{
        a.player.pos=spawn;
        let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.6,p.z as f32)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
    };
    let tick=|a:&mut App,dt|{a.redstone.tick_for_containers(&mut a.world,dt,&a.furnaces,&a.chests,&a.items);};
    for _ in 0..4{tick(&mut a,0.05);}assert_eq!(a.world.get_block(observer),obs::block(0,false));
    click(&mut a);assert_eq!(a.survival.inventory.count_item(ITEM_SEEDS),7);
    assert_eq!(a.world.get_block(observer),obs::block(0,false));tick(&mut a,0.05);assert_eq!(a.world.get_block(observer),obs::block(0,false));
    tick(&mut a,0.05);assert_eq!(a.world.get_block(observer),obs::block(0,true));tick(&mut a,0.1);assert_eq!(a.world.get_block(observer),obs::block(0,false));
    // First RNG draw is a known unsuccessful seed fill, no state edit.
    let mut wanted=a.composter_clock_state.unwrap();assert!(wanted.uniform()>=f64::from(0.3f32));
    click(&mut a);assert_eq!(a.survival.inventory.count_item(ITEM_SEEDS),6);assert_eq!(a.world.qa_composter.as_ref().unwrap().analog(&a.world,p),Some(1));assert_eq!(a.composter_clock_state,Some(wanted));
    tick(&mut a,0.05);tick(&mut a,0.05);assert_eq!(a.world.get_block(observer),obs::block(0,false));
    let events:Vec<_>=a.audio.drain_test_events().into_iter().filter(|s|matches!(s,Sound::ComposterFill|Sound::ComposterFillSuccess)).collect();
    assert_eq!(events,[Sound::ComposterFillSuccess,Sound::ComposterFill]);
    println!("COMPOSTER_OBSERVER_FEEDBACK_OK changed_state_pulse=1 two_50ms=1 clear100ms=1 failed_roll_spent=1 failed_roll_no_pulse=1 local_event_order=1");
}

#[cfg(feature="qa-composter-hopper-runtime")]
pub fn composter_hopper_runtime_process_probe()->Result<(),String>{
    use crate::{composter_clock as clock,composter_runtime as runtime,save::composter_hopper_profile as profile,item::{ITEM_PUMPKIN_PIE,ITEM_STONE,ITEM_BONE_MEAL},block::{LEVER_OFF,LEVER_ON,comparator_state}};
    let root=runtime::root().ok_or("missing P CPS3 root")?;
    let marker=root.join("qa-compoteira-funis-process-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CPS3 DISPOSABLE PROCESS PROOF 1\n"){return Err("missing disposable CPS3 process marker".into());}
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("composter-hopper-proof-audio.cfg"))));
        a.refresh_worlds();let e=a.worlds.iter().find(|e|e.slug=="qa-compoteira-funis").cloned().ok_or("P CPS3 room missing")?;
        a.start_loading("Abrir funis QA",PendingAction::Open(e));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.world.qa_composter.is_none()||!a.composter_hopper_active{return Err(format!("CPS3 open failed: {}",a.error_message));}
        a.grabbed=true;a.eco=None;Ok(a)
    };
    let mut a=open()?;
    let [out_h,in_h]=profile::HOPPERS;let [sink,source]=profile::CHESTS;
    let level=|a:&App|a.world.qa_composter.as_ref().and_then(|r|r.analog(&a.world,profile::COMPOST));
    let slots=|a:&App,p|a.tech.kinetic.nodes[&p].hopper_slots_qa();
    if level(&a)!=Some(0)||a.composter_clock_state!=Some(clock::State::default())||slots(&a,in_h)!=[None;5]||slots(&a,out_h)!=[None;5]||
        a.chests[&source].slots[0].is_none_or(|s|s.item!=ITEM_PUMPKIN_PIE||s.count!=7)||!a.chests[&sink].is_empty()||
        a.survival.inventory.count_item(ITEM_STONE)!=64||a.world.get_block(profile::LEVER)!=LEVER_ON||a.world.get_block(profile::LOWER_LEVER)!=LEVER_ON{return Err("CPS3 scene not pristine (replay refused)".into());}
    let aim=|a:&mut App,pos:IVec3,feet:Vec3|->Result<(),String>{
        a.player.pos=feet;let d=Vec3::new(pos.x as f32+0.5,pos.y as f32+0.5,pos.z as f32+0.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        if !raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).is_some_and(|h|h.block==pos){return Err(format!("CPS3 ray refused at {pos:?}"));}
        a.use_right(true);Ok(())
    };
    let rect=|(x0,y0,x1,y1):(f32,f32,f32,f32)|((x0+x1)/2.,(y0+y1)/2.);
    let settle=|a:&mut App,p|{for _ in 0..5{a.tick_scoped_redstone(0.1);}comparator_state(a.world.get_block(p)).map(|s|s.output)};
    aim(&mut a,in_h,Vec3::new(5.5,150.,2.5))?;
    if a.hopper_qa_open!=Some(in_h)||a.hopper_qa_layout().chest_len!=5||a.hopper_qa_vertices().is_empty(){return Err("CPS3 native UI missing".into());}
    let layout=a.hopper_qa_layout();a.mouse_ndc=rect(layout.inventory[0]);a.ui_click(false);a.mouse_ndc=rect(layout.chest[4]);a.ui_click(false);
    if slots(&a,in_h)[4].is_none_or(|s|s.item!=ITEM_STONE||s.count!=64)||settle(&mut a,profile::INPUT_COMPARATOR)!=Some(3){return Err("CPS3 UI or native analog mismatch".into());}
    if !a.save_game(){return Err(a.error_message.clone());}a=open()?;
    if slots(&a,in_h)[4].is_none_or(|s|s.count!=64){return Err("CPS3 UI reopen mismatch".into());}
    aim(&mut a,in_h,Vec3::new(5.5,150.,2.5))?;a.mouse_ndc=rect(a.hopper_qa_layout().chest[4]);a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.keys.remove(&KeyCode::ShiftLeft);a.close_ui();
    if slots(&a,in_h)!=[None;5]||a.survival.inventory.count_item(ITEM_STONE)!=64||settle(&mut a,profile::INPUT_COMPARATOR)!=Some(0){return Err("CPS3 UI return mismatch".into());}
    aim(&mut a,source,Vec3::new(5.5,151.,2.5))?;if a.chest_open!=Some(source){return Err("CPS3 input chest not open".into());}a.close_ui();
    runtime::check_runtime()?;
    let mesh=|a:&App|->Result<Vec<crate::meshing::Vertex>,String>{
        let cp=crate::chunk::ChunkPos::from_world(profile::COMPOST.x,profile::COMPOST.z);
        let ch=a.world.chunk(cp).ok_or("CPS3 mesh chunk missing")?;let snapshot=crate::meshing::ChunkSnapshot::capture_world(ch,&a.world,None);
        let mut sections=crate::meshing::mesh_snapshot_sections_with_models(&snapshot,&a.world.registry,Some(&runtime::data().ok_or("CPS3 local models missing")?.models));
        let m=std::mem::take(&mut sections[(profile::COMPOST.y/crate::chunk::SECTION_HEIGHT)as usize]);
        let extra=runtime::extra_layers();let end=crate::texture::atlas_layers();let base=end.checked_sub(extra).ok_or("CPS3 atlas range")?;
        Ok(m.vertices.into_iter().chain(m.transparent_vertices).filter(|v|v.tile>=base&&v.tile<end).collect())
    };
    let empty=mesh(&a)?;if empty.is_empty(){return Err("CPS3 local empty mesh missing".into());}
    aim(&mut a,profile::LEVER,Vec3::new(5.5,150.,9.5))?;
    if a.world.get_block(profile::LEVER)!=LEVER_OFF||crate::redstone::power_at(&a.world,in_h)>0||crate::redstone::power_at(&a.world,out_h)==0{return Err("CPS3 upper switch failed or cross-powered".into());}
    a.player.pos=a.spawn;a.grabbed=true;a.update(0.025);
    if level(&a)!=Some(0)||a.composter_clock_state.is_none_or(|s|s.phase()!=f64::from(0.025f32)){return Err("CPS3 half-tick phase mismatch".into());}
    if !a.save_game(){return Err(a.error_message.clone());}a=open()?;a.update(0.025);
    let mut filled=None;
    for _ in 0..150{a.update(0.05);if level(&a)==Some(1)&&filled.is_none(){filled=Some(mesh(&a)?);}if level(&a)==Some(8){break;}}
    let filled=filled.ok_or("CPS3 no fill mesh")?;let ready=mesh(&a)?;
    if filled==empty||ready==filled||ready.is_empty()||level(&a)!=Some(8)||settle(&mut a,profile::COMPOST_COMPARATOR)!=Some(8)||!a.chests[&source].is_empty()||!a.chests[&sink].is_empty()||slots(&a,out_h)!=[None;5]{return Err("CPS3 fill, readiness, or local geometry mismatch".into());}
    aim(&mut a,profile::LOWER_LEVER,Vec3::new(5.5,148.,2.5))?;
    if a.world.get_block(profile::LOWER_LEVER)!=LEVER_OFF||crate::redstone::power_at(&a.world,out_h)>0{return Err("CPS3 output switch failed".into());}
    a.player.pos=a.spawn;a.update(0.05);
    if level(&a)!=Some(0)||a.tech.kinetic.nodes[&out_h].hopper_cooldown!=8||slots(&a,out_h)[0].is_none_or(|s|s.item!=ITEM_BONE_MEAL)||!a.chests[&sink].is_empty(){return Err("CPS3 output transit mismatch".into());}
    if !a.save_game(){return Err(a.error_message.clone());}a=open()?;
    if slots(&a,out_h)[0].is_none_or(|s|s.item!=ITEM_BONE_MEAL)||a.tech.kinetic.nodes[&out_h].hopper_cooldown!=8{return Err("CPS3 transit reopen mismatch".into());}
    for _ in 0..24{a.update(0.05);}
    if a.chests[&sink].slots[0].is_none_or(|s|s.item!=ITEM_BONE_MEAL||s.count!=1)||a.chests[&sink].slots.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>()!=1||slots(&a,out_h)!=[None;5]||!a.drops.is_empty(){return Err("CPS3 delivery mismatch or duplicate".into());}
    if !a.save_game(){return Err(a.error_message.clone());}a=open()?;
    if a.chests[&sink].slots[0].is_none_or(|s|s.item!=ITEM_BONE_MEAL||s.count!=1){return Err("CPS3 final reopen mismatch".into());}
    println!("COMPOSTER_CPS3_ACTUAL_PROCESS_OK signed=1 real_rays=5 five_slots=1 ui_reopen=1 chest_ui=1 power_controls=2 local_model_transitions=2 composter_cmp8=1 half_tick=1 transit_reopen=1 delivered_once=1 final_reopen=1 no_drop=1");
    Ok(())
}

#[cfg(feature="qa-composter-dual-runtime")]
pub fn composter_dual_runtime_process_probe()->Result<(),String>{
    use crate::{composter_clock as clock,composter_runtime as runtime,save::composter_hopper_profile as profile,item::ITEM_PUMPKIN_PIE};
    let root=runtime::root().ok_or("missing dual P root")?;
    let marker=root.join("qa-compoteira-dual-process-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CPS2 CPS3 DISPOSABLE DUAL PROCESS PROOF 1\n"){return Err("missing disposable dual proof".into());}
    let p2=root.join("mundos/qa-compoteira-tempo/mundo.dvxl");let p3=root.join("mundos/qa-compoteira-funis/mundo.dvxl");
    let initial2=std::fs::read(&p2).map_err(|e|e.to_string())?;let initial3=std::fs::read(&p3).map_err(|e|e.to_string())?;
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("composter-dual-proof-audio.cfg"))));
    let open=|a:&mut App,slug:&str,cps3:bool|->Result<(),String>{
        a.refresh_worlds();let e=a.worlds.iter().find(|e|e.slug==slug).cloned().ok_or("dual room missing")?;
        a.start_loading("Trocar sala P",PendingAction::Open(e));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.world.qa_composter.is_none()||a.composter_hopper_active!=cps3{return Err(format!("dual room switch failed: {}",a.error_message));}
        a.grabbed=true;a.eco=None;Ok(())
    };
    let native=|a:&App,p:IVec3|a.world.qa_composter.as_ref().and_then(|r|r.analog(&a.world,p));
    let aim=|a:&mut App,pos:IVec3,feet:Vec3|->Result<(),String>{
        a.player.pos=feet;let d=Vec3::new(pos.x as f32+0.5,pos.y as f32+0.6,pos.z as f32+0.5)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        if !raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).is_some_and(|h|h.block==pos){return Err(format!("dual real ray refused {pos:?}"));}a.use_right(true);Ok(())
    };
    let p=IVec3::new(5,150,8);
    open(&mut a,"qa-compoteira-tempo",false)?;
    if native(&a,p)!=Some(0)||a.survival.inventory.count_item(ITEM_PUMPKIN_PIE)!=32||a.composter_clock_state!=Some(clock::State::default())||!a.tech.kinetic.nodes.is_empty(){return Err("dual CPS2 not pristine".into());}
    a.survival.inventory.set_selected(0);aim(&mut a,p,Vec3::new(5.5,150.,5.5))?;
    if native(&a,p)!=Some(1)||a.survival.inventory.count_item(ITEM_PUMPKIN_PIE)!=31||!a.save_game(){return Err("dual CPS2 action/save".into());}
    let saved2=std::fs::read(&p2).map_err(|e|e.to_string())?;
    if saved2==initial2||std::fs::read(&p3).ok().as_deref()!=Some(&initial3){return Err("dual CPS2 wrote other room".into());}
    open(&mut a,"qa-compoteira-funis",true)?;
    let in_h=profile::HOPPERS[1];let source=profile::CHESTS[1];
    if native(&a,profile::COMPOST)!=Some(0)||a.composter_clock_state!=Some(clock::State::default())||a.tech.kinetic.nodes.len()!=2||a.chests[&source].slots[0].is_none_or(|s|s.count!=7){return Err("dual CPS3 not pristine".into());}
    aim(&mut a,profile::LEVER,Vec3::new(5.5,150.,9.5))?;if crate::redstone::power_at(&a.world,in_h)>0{return Err("dual upper lever not toggled".into());}
    a.player.pos=a.spawn;a.update(0.025);
    let half=a.composter_clock_state.ok_or("dual half clock")?;if half.phase()!=f64::from(0.025f32)||!a.save_game(){return Err("dual CPS3 half/save".into());}
    let saved3=std::fs::read(&p3).map_err(|e|e.to_string())?;
    if saved3==initial3||std::fs::read(&p2).ok().as_deref()!=Some(&saved2){return Err("dual CPS3 wrote other room".into());}
    open(&mut a,"qa-compoteira-tempo",false)?;
    if native(&a,p)!=Some(1)||a.survival.inventory.count_item(ITEM_PUMPKIN_PIE)!=31||a.composter_clock_state!=Some(clock::State::default())||!a.tech.kinetic.nodes.is_empty(){return Err("dual CPS2 contamination".into());}
    a.update(0.025);if a.composter_clock_state.is_none_or(|s|s.phase()!=f64::from(0.025f32))||!a.save_game(){return Err("dual CPS2 independent clock".into());}
    let saved2b=std::fs::read(&p2).map_err(|e|e.to_string())?;
    open(&mut a,"qa-compoteira-funis",true)?;
    if a.composter_clock_state!=Some(half)||a.tech.kinetic.nodes[&in_h].hopper_slots_qa()!=[None;5]{return Err("dual CPS3 contamination".into());}
    a.update(0.025);
    if a.chests[&source].slots[0].is_none_or(|s|s.count!=6)||a.tech.kinetic.nodes[&in_h].hopper_buffer.is_none_or(|s|s.item!=ITEM_PUMPKIN_PIE||s.count!=1)||a.tech.kinetic.nodes[&in_h].hopper_cooldown!=8||!a.save_game(){return Err("dual CPS3 real tick/save".into());}
    let final3=std::fs::read(&p3).map_err(|e|e.to_string())?;
    if std::fs::read(&p2).ok().as_deref()!=Some(&saved2b)||final3==saved3||clock::open(root,&p3).is_ok()||profile::open(root,&p2,&a.items).is_ok()||save::game_from_bytes(&saved2b).is_ok()||save::game_from_bytes(&final3).is_ok(){return Err("dual codec cross-read or write".into());}
    // Finish the automatic chain in the same dual executable; the
    // lower lever holds level 8 until an admitted real player click.
    let out_h=profile::HOPPERS[0];let sink=profile::CHESTS[0];
    for _ in 0..150{a.update(0.05);if native(&a,profile::COMPOST)==Some(8){break;}}
    if native(&a,profile::COMPOST)!=Some(8)||!a.chests[&source].is_empty()||!a.chests[&sink].is_empty(){return Err("dual CPS3 full input chain".into());}
    aim(&mut a,profile::LOWER_LEVER,Vec3::new(5.5,148.,2.5))?;if crate::redstone::power_at(&a.world,out_h)>0{return Err("dual output lever failed".into());}
    a.player.pos=a.spawn;a.update(0.05);
    if native(&a,profile::COMPOST)!=Some(0)||a.tech.kinetic.nodes[&out_h].hopper_cooldown!=8||a.tech.kinetic.nodes[&out_h].hopper_buffer.is_none_or(|s|s.item!=crate::item::ITEM_BONE_MEAL)||!a.chests[&sink].is_empty()||!a.save_game(){return Err("dual transit save".into());}
    open(&mut a,"qa-compoteira-tempo",false)?;
    if native(&a,p)!=Some(1)||a.survival.inventory.count_item(ITEM_PUMPKIN_PIE)!=31||a.composter_clock_state.is_none_or(|s|s.phase()!=f64::from(0.025f32))||std::fs::read(&p2).ok().as_deref()!=Some(&saved2b){return Err("dual CPS2 contamination during output".into());}
    open(&mut a,"qa-compoteira-funis",true)?;
    if a.tech.kinetic.nodes[&out_h].hopper_cooldown!=8||a.tech.kinetic.nodes[&out_h].hopper_buffer.is_none_or(|s|s.item!=crate::item::ITEM_BONE_MEAL){return Err("dual output transit reopen".into());}
    for _ in 0..24{a.update(0.05);}
    if a.chests[&sink].slots[0].is_none_or(|s|s.item!=crate::item::ITEM_BONE_MEAL||s.count!=1)||a.chests[&sink].slots.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>()!=1||a.tech.kinetic.nodes[&out_h].hopper_slots_qa()!=[None;5]||!a.save_game()||std::fs::read(&p2).ok().as_deref()!=Some(&saved2b){return Err("dual output not unique or CPS2 wrote".into());}
    println!("G44_COMPOSTER_DUAL_FULL_PROCESS_OK same_app=1 native_switches=5 independent_clocks=2 independent_saves=2 cps2_manual=1 cps3_tick=1 no_cross_read=4 no_cross_write=1 full_auto=1 transit_reopen=1 delivered_once=1 separate_owners=1");
    Ok(())
}
