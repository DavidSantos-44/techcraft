//! Opt-in procedural End runtime bridge. It owns its own typed generation
//! queue and never consumes old static city results for the same seed.
//! UI activation and profile persistence are separate explicit steps.
use super::*;
use crate::end_city_scene::session_java_qa::{Session,Pool,archive::Archive};

pub(super) struct Runtime{
    pub session:std::sync::Arc<Session>,
    pub pool:Pool,
    pub archive:Option<Archive>,
}
impl Runtime{
    pub fn new(session:std::sync::Arc<Session>,archive:Option<Archive>)->Self{
        let pool=Pool::new(std::sync::Arc::clone(&session),3);Self{session,pool,archive}
    }
}
impl App{
    pub(super) fn java_end_active(&self)->bool{self.world.dimension==Dimension::Final&&self.java_end_runtime.is_some()}
    fn java_session(&self)->Option<std::sync::Arc<Session>>{
        self.java_end_active().then(||std::sync::Arc::clone(&self.java_end_runtime.as_ref().unwrap().session))
    }
    fn java_end_error(&mut self,reason:impl std::fmt::Debug){
        self.show_error("END PROCEDURAL",format!("O perfil do End interrompeu a operação sem substituir o mundo: {reason:?}."),ShellScreen::Paused);
    }
    pub(super) fn java_reset_streaming(&mut self)->bool{
        if let Some(runtime)=&mut self.java_end_runtime{runtime.pool=Pool::new(std::sync::Arc::clone(&runtime.session),3);}
        if let Some(session)=self.java_session(){
            if let Err(e)=session.bind(&mut self.world,&mut self.endgame){self.java_end_error(e);return false;}
        }
        true
    }
    pub(super) fn java_in_flight(&self)->Option<usize>{self.java_end_active().then(||self.java_end_runtime.as_ref().unwrap().pool.in_flight())}
    pub(super) fn java_submit(&mut self,pos:ChunkPos)->bool{
        if !self.java_end_active(){return false;}
        let result=self.java_end_runtime.as_mut().unwrap().pool.submit(pos);
        if let Err(e)=result{self.java_end_error(e);}
        true
    }
    pub(super) fn java_flush(&mut self)->bool{
        let Some(session)=self.java_session()else{return true;};
        if let Err(e)=session.flush_sync(&mut self.world,&mut self.endgame){
            let details=self.world.java_sync_error().cloned();self.java_end_error((e,details));return false;
        }
        let active=self.streamer.active_positions();
        if let Err(e)=session.retain_active(&self.world,&mut self.endgame,|p|active.contains(&p)){self.java_end_error(e);return false;}
        true
    }
    pub(super) fn java_activate_resident(&mut self,at:ChunkPos)->bool{
        let Some(session)=self.java_session()else{return true;};
        if let Err(e)=session.activate_resident(&mut self.world,&mut self.endgame,at){self.java_end_error(e);return false;}
        true
    }
    pub(super) fn java_insert_ready(&mut self,budget:&mut FrameBudget)->usize{
        let Some(session)=self.java_session()else{return 0;};
        let(mut inserted,mut discarded)=(0,0);
        while inserted<self.config.insert_budget&&budget.allow(StreamQueue::Insert){
            let Some((pos,result))=self.java_end_runtime.as_mut().unwrap().pool.recv()else{break;};
            if !self.streamer.complete_load(pos){discarded+=1;if discarded>8{break;}continue;}
            let t=Instant::now();
            let p=match result{Ok(p)=>p,Err(e)=>{self.world.fail_java_sync(pos,format!("{e:?}"));self.java_end_error(e);break;}};
            if let Err(e)=session.install(&mut self.world,&mut self.endgame,p){self.world.fail_java_sync(pos,format!("{e:?}"));self.java_end_error(e);break;}
            self.check_block_support_on_arrival(pos);
            self.falling.loaded(&self.world,pos);
            if !self.snowball_scope_active(){self.horses.spawn_chunk(&self.world,pos);}
            self.campfire_view.load(&self.world,pos);
            if !self.snowball_scope_active(){self.cod.spawn_chunk(&self.world,pos);}
            self.fluids.notify_chunk_border(&self.world,pos);
            self.carts.refresh_detector_chunk(&self.world,pos);self.flush_cart_detectors();
            self.redstone.revalidate_detector_chunk(&self.world,pos);
            self.redstone.revalidate_powered_rails(&self.world,pos);
            budget.spend(StreamQueue::Insert,t.elapsed().as_secs_f32()*1000.0);
            self.queue_chunk_and_neighbors(pos);inserted+=1;
        }
        if inserted>0{self.java_flush();}
        inserted
    }
    pub(super) fn java_issue_inner_gateway(&mut self,first_only:bool)->bool{
        let Some(session)=self.java_session()else{return false;};
        match session.issue_gateway(&mut self.world,&mut self.endgame,first_only){
            Ok(Some(at))=>{let changed=crate::end_gateway_java_qa::gateway_cells(at).into_iter().map(|(p,_)|p).collect::<Vec<_>>();self.queue_affected_many(&changed);}
            Ok(None)=>{}
            Err(e)=>self.java_end_error(e),
        }
        true
    }
    pub(super) fn java_gateway_cleanup(&mut self,center:ChunkPos)->bool{
        let Some(session)=self.java_session()else{return true;};
        if let Err(e)=session.cleanup_untracked(&mut self.world,&mut self.endgame,center,self.config.radius+1){self.java_end_error(e);return false;}
        self.java_flush()
    }
    pub(super) fn java_gateway_arrival(&mut self,at:IVec3)->Option<Vec3>{
        let session=self.java_session()?;
        match session.travel_gateway(&mut self.world,&mut self.endgame,at){
            Ok((p,changed))=>{self.queue_affected_many(&changed);Some(Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5))}
            Err(e)=>{self.java_end_error(e);None}
        }
    }
}

#[cfg(test)]
#[test]
fn end_java_runtime_actual_app_gateway_stream_and_items(){
    use crate::{end_city_region_qa::{Placement,Spread},item::ITEM_ELYTRA,block::END_GATEWAY};
    let base=42;
    let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let catalog=std::sync::Arc::new(crate::end_city_scene::region_native_qa::tests::synthetic_catalog());
    let session=std::sync::Arc::new(Session::new(base,placement,catalog).unwrap());
    let mut app=App::build(AudioEngine::silent_for_test);
    app.base_seed=base;app.world=World::new_dimension(base,Dimension::Final);app.endgame=EndgameState::default();
    app.inactive.clear();
    app.java_end_runtime=Some(Runtime::new(std::sync::Arc::clone(&session),None));
    app.screen=ShellScreen::Playing;app.config.radius=3;app.config.load_budget=16;app.config.insert_budget=8;
    app.player.pos=Vec3::new(0.5,166.,0.5);
    app.reset_streaming_around_player();assert_eq!(app.screen,ShellScreen::Playing);
    app.on_dragon_death(app.player.pos);
    let inner=crate::end_gateway_java_qa::ring(crate::end_gateway_java_qa::order(base)[0]).unwrap()+IVec3::new(0,96,0);
    assert_eq!(app.world.get_block(inner),END_GATEWAY);
    app.try_end_gateway(inner);
    assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_message);
    assert!(app.player.pos.x*app.player.pos.x+app.player.pos.z*app.player.pos.z>700.0*700.0);
    let links=session.gateway_links();assert_eq!(links.len(),1);assert_eq!(links[0].0,inner);
    app.endgame.gateway_cooldown=0.;app.try_end_gateway(links[0].1);
    assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_message);
    assert!(app.player.pos.x*app.player.pos.x+app.player.pos.z*app.player.pos.z<150.0*150.0);
    let mut frame=None;
    'search:for rz in -8..=8{for rx in -8..=8{
        let pos=placement.start_from_world_seed(base,(rx,rz)).unwrap();
        if let Some(plan)=session.resolver().plan_for_chunk(pos).unwrap(){if let Some(f)=plan.java_frame_probe(){frame=Some(f);break 'search;}}
    }}
    let frame=frame.unwrap();
    app.player.pos=frame.center()+frame.normal()*2.0;
    app.reset_streaming_around_player();assert_eq!(app.screen,ShellScreen::Playing);
    let initial=app.streamer.active_positions().len();
    let deadline=std::time::Instant::now()+std::time::Duration::from_secs(30);
    let mut inserted=0;
    while app.streamer.active_positions().len()<=initial||inserted==0{
        app.plan_streaming();
        inserted+=app.insert_ready(&mut FrameBudget::new([true,false,false],crate::streaming::STREAM_EST_FLOOR_MS));
        assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_message);
        assert!(std::time::Instant::now()<deadline);std::thread::yield_now();
    }
    let origin=frame.center()+frame.normal()*2.0;let direction=frame.normal()*-1.0;
    let hit=app.frame_hit(origin,direction,3.).expect("procedural native frame ray");
    assert_eq!(hit.at,frame.at);assert!(app.attack_ship_frame(origin,direction));
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    let chest=app.world.ship_treasures().iter().min_by_key(|r|{
        let x=i64::from(r.at.x-frame.at.x);let z=i64::from(r.at.z-frame.at.z);x*x+z*z
    }).expect("procedural chest").at;
    app.world.ensure_chunk(ChunkPos::from_world(chest.x,chest.z));
    app.open_chest_with_loot(chest,|_,r|Some(vec![ItemStack::new(r,crate::item::ITEM_DIAMOND,1)]));
    assert!(app.world.ship_treasures().iter().any(|r|r.at==chest&&r.resolved));
    app.close_ui();
    assert!(!app.save_game()); // never write a legacy inner save from an unattached runtime
    println!("END_JAVA_ACTUAL_APP_OK dragon_death=1 outer_travel=1 return=1 typed_stream=1 inserted={inserted} frame_ray=1 elytra=1 chest_ui=1 ordinary_save_refused=1");
}
