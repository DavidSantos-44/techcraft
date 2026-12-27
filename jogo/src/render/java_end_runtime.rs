//! Opt-in procedural End runtime bridge. It owns its own typed generation
//! queue and never consumes old static city results for the same seed.
//! UI activation and profile persistence are separate explicit steps.
use super::*;
use crate::end_city_scene::session_java_qa::{Session,Pool,archive::Archive};

pub(super) struct Runtime{
    pub session:std::sync::Arc<Session>,
    pub pool:Option<Pool>,
    pub archive:Option<Archive>,
    #[cfg(feature="qa-end-normal-world")]
    pending_normal:Option<std::path::PathBuf>,
}
pub(super) struct Projection{
    pub end:EndgameState,
    pub ledger:Vec<u8>,
    pub gateways:Vec<u8>,
}
impl Runtime{
    pub fn new(session:std::sync::Arc<Session>,archive:Option<Archive>)->Self{
        #[cfg(feature="qa-end-normal-world")]
        let pool=if archive.as_ref().is_some_and(|a|a.is_normal()){None}else{Some(Pool::new(std::sync::Arc::clone(&session),3))};
        #[cfg(not(feature="qa-end-normal-world"))]
        let pool=Some(Pool::new(std::sync::Arc::clone(&session),3));
        Self{session,pool,archive,#[cfg(feature="qa-end-normal-world")] pending_normal:None}
    }
    pub fn open_authenticated(path:&Path)->Option<Result<(Self,save::SaveGame),String>>{
        crate::launch_root::authenticated_java_end_scope().map(|_|{
            crate::end_city_scene::session_java_qa::scope::open(path).map(|(session,archive,game)|(Self::new(session,Some(archive)),game))
        })
    }
    pub fn ready_to_save(&self)->bool{
        let existing=self.archive.is_some();
        #[cfg(feature="qa-end-normal-world")]
        {existing||self.pending_normal.is_some()}
        #[cfg(not(feature="qa-end-normal-world"))]
        {existing}
    }
    #[cfg(feature="qa-end-normal-world")]
    pub(super) fn normal_world(&self)->bool{self.pending_normal.is_some()||self.archive.as_ref().is_some_and(|a|a.is_normal())}
    #[cfg(feature="qa-end-normal-world")]
    fn pending(session:std::sync::Arc<Session>,path:&Path)->Result<Self,String>{
        let parent=path.parent().ok_or("Pasta do End ausente")?.canonicalize().map_err(|e|e.to_string())?;
        if path.file_name().and_then(|v|v.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)||path.symlink_metadata().is_ok(){return Err("Novo End só pode inicializar um arquivo ausente".into());}
        Ok(Self{session,pool:None,archive:None,pending_normal:Some(parent.join(crate::shell::WORLD_SAVE_FILE))})
    }
    #[cfg(feature="qa-end-normal-world")]
    fn pending_matches(&self,path:&Path)->bool{
        self.pending_normal.as_ref().is_some_and(|target|path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
            &&path.symlink_metadata().is_err()&&path.parent().and_then(|p|p.canonicalize().ok()).is_some_and(|dir|dir.join(crate::shell::WORLD_SAVE_FILE)==*target))
    }
    #[cfg(feature="qa-end-normal-world")]
    pub fn open_normal(path:&Path)->Option<Result<(Self,save::SaveGame),String>>{
        use std::io::Read;
        let meta=path.symlink_metadata().ok()?;
        if !meta.file_type().is_file(){return None;}
        let mut header=[0u8;16];std::fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
        if header[..4]!=crate::end_city_scene::session_java_qa::archive::NORMAL_MAGIC{return None;}
        Some((||{
            if !ordinary_path(path){return Err("End normal fora do mundo local autorizado".into());}
            let base=u64::from_le_bytes(header[8..16].try_into().unwrap());
            let jar=normal_reference().ok_or("End Java: selecione a instalação original usada por este mundo; o arquivo ficou intacto.")?;
            let session=std::sync::Arc::new(Session::from_local(base,&jar)?);
            let(archive,game)=Archive::open_normal(path.parent().ok_or("Pasta do mundo ausente")?,session.clone())
                .map_err(|e|format!("End normal: {e:?}; confira a mesma referência Java local. O save ficou intacto."))?;
            Ok((Self::new(session,Some(archive)),game))
        })())
    }
    pub fn reload(&self,path:&Path)->Option<Result<(Self,save::SaveGame),String>>{
        let archive=self.archive.as_ref().filter(|a|a.matches_path(path))?;
        Some((||{
            if !archive.matches_session(&self.session){return Err("Sessão Java não pertence ao arquivo".into());}
            let fresh=std::sync::Arc::new(self.session.fresh().ok_or("Catálogo do End mudou")?);
            let parent=path.parent().ok_or("Pasta do perfil ausente")?;
            #[cfg(feature="qa-end-normal-world")]
            let open=if archive.is_normal(){Archive::open_normal(parent,fresh.clone())}else{Archive::open(parent,fresh.clone())};
            #[cfg(not(feature="qa-end-normal-world"))]
            let open=Archive::open(parent,fresh.clone());
            let(archive,game)=open.map_err(|e|format!("{e:?}"))?;
            Ok((Self::new(fresh,Some(archive)),game))
        })())
    }
    pub fn project(&self,path:&Path,world:&mut World,end:&mut EndgameState)->Result<Projection,String>{
        let existing=self.archive.as_ref().is_some_and(|a|a.matches_path(path)&&a.matches_session(&self.session));
        #[cfg(feature="qa-end-normal-world")]
        let existing=existing||self.pending_matches(path);
        if !existing{return Err("O perfil Java só salva no mundo de origem".into());}
        let ledger=self.session.snapshot_ledger(world,end).map_err(|e|format!("{e:?}"))?;
        let gateways=self.session.snapshot_gateways();
        let mut native=end.clone();native.shulkers.guards.clear();
        Ok(Projection{end:native,ledger,gateways})
    }
    pub fn persist(&mut self,path:&Path,inner:&[u8],projection:&Projection)->Result<(),String>{
        #[cfg(feature="qa-end-normal-world")]
        if self.pending_matches(path){
            let parent=path.parent().ok_or("Pasta do mundo ausente")?;
            let archive=Archive::initialize_normal(parent,self.session.clone(),inner,&projection.ledger,&projection.gateways).map_err(|e|format!("{e:?}"))?;
            self.archive=Some(archive);self.pending_normal=None;return Ok(());
        }
        let archive=self.archive.as_mut().filter(|a|a.matches_path(path)&&a.matches_session(&self.session)).ok_or("O perfil Java só salva no mundo de origem")?;
        archive.save(inner,&projection.ledger,&projection.gateways).map_err(|e|format!("{e:?}"))
    }
}
#[cfg(feature="qa-end-normal-world")]
pub(super) fn ordinary_path(path:&Path)->bool{
    let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let Some(parent)=path.parent()else{return false;};
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)||!parent.symlink_metadata().is_ok_and(|m|m.file_type().is_dir()){return false;}
    let Ok(parent)=parent.canonicalize()else{return false;};let Ok(worlds)=root.join("mundos").canonicalize()else{return false;};
    parent.parent()==Some(worlds.as_path())&&!parent.join("qa-end-java-world.txt").exists()&&parent.join("meta.cfg").symlink_metadata().is_ok_and(|m|m.file_type().is_file())
}
#[cfg(feature="qa-end-normal-world")]
pub(super) fn normal_reference()->Option<std::path::PathBuf>{
    crate::launch_root::ordinary_end_root()?;
    if std::env::var("DADOS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){return None;}
    if let Some(path)=crate::texpack::java_data_reference(){return path.canonicalize().ok().filter(|p|p.is_file()&&p.extension().is_some_and(|e|e.eq_ignore_ascii_case("jar")));}
    let roots=crate::texpack::java_roots();
    ["1.21.1","1.21.8"].into_iter().find_map(|v|roots.iter().map(|r|r.join("versions").join(v).join(format!("{v}.jar"))).find(|p|p.is_file()).and_then(|p|p.canonicalize().ok()))
}
impl App{
    #[cfg(feature="qa-end-normal-world")]
    fn prepare_ordinary_end_with_session(&mut self,path:&Path,session:std::sync::Arc<Session>)->Result<(),String>{
        if self.base_seed!=session.base_seed()||self.world.dimension!=Dimension::Overworld||self.java_end_runtime.is_some()||self.city_profile.is_some(){return Err("Estado do mundo novo incompatível com End normal".into());}
        let runtime=Runtime::pending(session.clone(),path)?;
        let state=self.inactive.iter_mut().find(|s|s.dimension==Dimension::Final).ok_or("End inativo ausente")?;
        // Bind a fresh empty dimension before any native or old chunk can
        // be materialized. Never migrate an existing world implicitly.
        let mut fresh=crate::dimension::DimensionState::new(self.base_seed,Dimension::Final);
        session.bind(&mut fresh.world,&mut fresh.endgame).map_err(|e|format!("{e:?}"))?;
        *state=fresh;self.java_end_runtime=Some(runtime);Ok(())
    }
    #[cfg(feature="qa-end-normal-world")]
    pub(super) fn maybe_begin_ordinary_end(&mut self)->bool{
        let Some(path)=self.current_world.as_ref().map(|e|e.save_path.clone())else{return false;};
        if !ordinary_path(&path){return false;}
        let Some(jar)=normal_reference()else{crate::diag::info("End normal: referência local ausente ou desativada; mundo novo usa geração legada.");return false;};
        match Session::from_local(self.base_seed,&jar).map(std::sync::Arc::new).and_then(|s|self.prepare_ordinary_end_with_session(&path,s)){
            Ok(())=>{crate::diag::info("End normal: geração Java local aprovada ativada no mundo novo; perfil EJN1.");true}
            Err(e)=>{crate::diag::warn(&format!("End normal: catálogo local recusado ({e}); mantendo geração legada."));false}
        }
    }
    pub(super) fn java_projection(&mut self,path:&Path)->Result<Option<Projection>,String>{
        let Some(runtime)=self.java_end_runtime.as_ref()else{return Ok(None);};
        if runtime.session.base_seed()!=self.base_seed{return Err("Seed do perfil Java mudou".into());}
        if self.world.dimension==Dimension::Final{return runtime.project(path,&mut self.world,&mut self.endgame).map(Some);}
        let state=self.inactive.iter_mut().find(|d|d.dimension==Dimension::Final).ok_or("End inativo ausente")?;
        runtime.project(path,&mut state.world,&mut state.endgame).map(Some)
    }
    pub(super) fn java_end_active(&self)->bool{self.world.dimension==Dimension::Final&&self.java_end_runtime.is_some()}
    fn java_session(&self)->Option<std::sync::Arc<Session>>{
        self.java_end_active().then(||std::sync::Arc::clone(&self.java_end_runtime.as_ref().unwrap().session))
    }
    fn java_end_error(&mut self,reason:impl std::fmt::Debug){
        self.show_error("END PROCEDURAL",format!("O perfil do End interrompeu a operação sem substituir o mundo: {reason:?}."),ShellScreen::Paused);
    }
    pub(super) fn java_reset_streaming(&mut self)->bool{
        if let Some(runtime)=&mut self.java_end_runtime{
            #[cfg(feature="qa-end-normal-world")]
            let dormant=runtime.normal_world()&&self.world.dimension!=Dimension::Final;
            #[cfg(not(feature="qa-end-normal-world"))]
            let dormant=false;
            runtime.pool=(!dormant).then(||Pool::new(std::sync::Arc::clone(&runtime.session),3));
        }
        if let Some(session)=self.java_session(){
            if let Err(e)=session.bind(&mut self.world,&mut self.endgame){self.java_end_error(e);return false;}
        }
        true
    }
    pub(super) fn java_in_flight(&self)->Option<usize>{self.java_end_active().then(||self.java_end_runtime.as_ref().unwrap().pool.as_ref().map_or(0,Pool::in_flight))}
    pub(super) fn java_submit(&mut self,pos:ChunkPos)->bool{
        if !self.java_end_active(){return false;}
        let runtime=self.java_end_runtime.as_mut().unwrap();
        if runtime.pool.is_none(){runtime.pool=Some(Pool::new(runtime.session.clone(),3));}
        let result=runtime.pool.as_mut().unwrap().submit(pos);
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
            let Some((pos,result))=self.java_end_runtime.as_mut().unwrap().pool.as_mut().and_then(Pool::recv)else{break;};
            if !self.streamer.complete_load(pos){discarded+=1;if discarded>8{break;}continue;}
            let t=Instant::now();
            let p=match result{Ok(p)=>p,Err(e)=>{self.world.fail_java_sync(pos,format!("{e:?}"));self.java_end_error(e);break;}};
            if let Err(e)=session.install(&mut self.world,&mut self.endgame,p){self.world.fail_java_sync(pos,format!("{e:?}"));self.java_end_error(e);break;}
            #[cfg(feature="qa-pearl-stream-tickets")]
            if !self.streamer.is_active(pos){self.queue_arrival_light_repairs();budget.spend(StreamQueue::Insert,t.elapsed().as_secs_f32()*1000.);inserted+=1;continue;}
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
        let margin=self.effective_stream_radius()+1;
        if let Err(e)=session.cleanup_untracked(&mut self.world,&mut self.endgame,center,margin){self.java_end_error(e);return false;}
        self.java_flush()
    }
    pub(super) fn java_locate_city(&mut self,want_ship:bool){
        if crate::launch_root::authenticated_java_end_scope().is_none()||!self.survival.mode.is_creative(){return;}
        let Some(session)=self.java_session()else{return;};
        let center=ChunkPos::from_world(self.player.pos.x.floor()as i32,self.player.pos.z.floor()as i32);
        match session.locate_city(&mut self.world,&mut self.endgame,center,want_ship){
            Ok((p,start))=>{
                self.detach_vehicle();self.swim_audio.reset();
                self.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
                self.player.vel=Vec3::ZERO;self.player.knockback=Vec3::ZERO;self.player.gliding=false;self.player.rocket_timer=0.;self.fall_peak_y=p.y as f32;
                self.reset_streaming_around_player();
                let center=ChunkPos::from_world(p.x,p.z);self.java_gateway_cleanup(center);
                println!("END_JAVA_LOCATED city_chunk={},{} ship={want_ship}",start.x,start.z);
            }
            Err(e)=>self.java_end_error(e),
        }
    }
    #[cfg(feature="qa-end-small-islands")]
    pub(super) fn java_locate_small_island(&mut self)->Option<IVec3>{
        if crate::launch_root::authenticated_java_end_scope().is_none()||!self.survival.mode.is_creative(){return None;}
        let session=self.java_session()?;
        let center=ChunkPos::from_world(self.player.pos.x.floor()as i32,self.player.pos.z.floor()as i32);
        match session.locate_small_island(&mut self.world,&mut self.endgame,center){
            Ok(Some(p))=>{
                self.detach_vehicle();self.swim_audio.reset();
                self.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
                self.player.vel=Vec3::ZERO;self.player.knockback=Vec3::ZERO;self.player.gliding=false;self.player.rocket_timer=0.;self.fall_peak_y=p.y as f32;
                self.reset_streaming_around_player();
                if !self.java_gateway_cleanup(ChunkPos::from_world(p.x,p.z)){return None;}
                println!("END_JAVA_SMALL_ISLAND_LOCATED x={} y={} z={} native=1",p.x,p.y-1,p.z);
                Some(p)
            }
            Ok(None)=>{println!("Nenhuma ilha pequena encontrada no raio local; explore mais longe.");None}
            Err(e)=>{self.java_end_error(e);None}
        }
    }
    #[cfg(feature="qa-end-panorama")]
    pub(super) fn java_city_panorama(&mut self){
        if crate::launch_root::authenticated_java_end_scope().is_none(){return;}
        self.java_city_panorama_active();
    }
    #[cfg(feature="qa-end-panorama")]
    pub(super) fn java_city_panorama_active(&mut self)->bool{
        if !self.survival.mode.is_creative()||self.screen!=ShellScreen::Playing{return false;}
        let Some(session)=self.java_session()else{return false;};
        let center=ChunkPos::from_world(self.player.pos.x.floor()as i32,self.player.pos.z.floor()as i32);
        let result=(||->Result<(Vec3,Vec3,usize,Vec<ChunkPos>),String>{
            let (_,plan)=session.resolver().locate_city(center,true).map_err(|e|format!("{e:?}"))?;
            let (lo,hi,count)=plan.java_scenic_bounds().ok_or("Cidade sem geometria")?;
            let target=Vec3::new((lo.x+hi.x+1)as f32*0.5,(lo.y+hi.y+1)as f32*0.5,(lo.z+hi.z+1)as f32*0.5);
            let span=Vec3::new((hi.x-lo.x+1)as f32,(hi.y-lo.y+1)as f32,(hi.z-lo.z+1)as f32);
            let far=self.effective_stream_radius()as f32*16.;
            // Keep the city within the cylindrical view distance, including
            // its far edge, not just the geometric center.
            let width=span.x.hypot(span.z);
            let distance=(width*0.68+span.y*0.20).clamp(36.,(far-width*0.5-8.).max(36.).min(far*0.72));
            let chunks=plan.java_scenic_chunks();
            let ship=plan.java_frame_probe().ok_or("Navio ausente")?.at;
            let side=Vec3::new(ship.x as f32-target.x,0.,ship.z as f32-target.z);
            let side=if side.length()>0.01{side.normalized()}else{Vec3::new(1.,0.,0.)};
            let angle=std::f32::consts::FRAC_PI_4;
            for i in 0..8{
                let a=angle*i as f32;let(c,s)=(a.cos(),a.sin());
                let d=Vec3::new(side.x*c-side.z*s,0.,side.x*s+side.z*c);
                let eye=target+d*distance+Vec3::new(0.,(span.y*0.35+6.).clamp(12.,45.),0.);
                let feet=eye-Vec3::new(0.,1.62,0.);
                let cell=IVec3::new(feet.x.floor()as i32,feet.y.floor()as i32,feet.z.floor()as i32);
                if !(1..crate::chunk::WORLD_HEIGHT-2).contains(&cell.y){continue;}
                let body=Player::new(feet).aabb();
                let min=body.min.block_pos();let max=(body.max-Vec3::new(0.0001,0.0001,0.0001)).block_pos();
                let a=ChunkPos::from_world(min.x,min.z);let b=ChunkPos::from_world(max.x,max.z);
                for z in a.z..=b.z{for x in a.x..=b.x{
                    session.ensure(&mut self.world,&mut self.endgame,ChunkPos::new(x,z)).map_err(|e|format!("{e:?}"))?;
                }}
                if crate::armor_stand::clear_box(&self.world,body){return Ok((feet,target,count,chunks));}
            }
            Err("Nenhum ponto panorâmico desobstruído".into())
        })();
        match result{
            Ok((feet,target,count,chunks))=>{
                self.detach_vehicle();self.swim_audio.reset();self.player.pos=feet;self.player.flying=true;self.player.vel=Vec3::ZERO;
                self.player.knockback=Vec3::ZERO;self.player.gliding=false;self.player.rocket_timer=0.;self.fall_peak_y=feet.y;
                let d=target-self.player.eye();self.player.yaw=(-d.x).atan2(-d.z);self.player.pitch=d.y.atan2(d.x.hypot(d.z));
                self.reset_streaming_around_player();
                let center=ChunkPos::from_world(feet.x.floor()as i32,feet.z.floor()as i32);
                let radius=self.effective_stream_radius();
                if self.screen!=ShellScreen::Playing{return false;}
                // Prioritize real city/ship chunks and immediately adjacent
                // native terrain. This replaces the usual wait for the
                // distant structure to appear; no authored island fill.
                let mut focus=chunks.iter().copied().collect::<std::collections::BTreeSet<_>>();
                for cp in &chunks{for d in [(-1,0),(1,0),(0,-1),(0,1)]{focus.insert(cp.offset(d.0,d.1));}}
                let target_chunk=ChunkPos::from_world(target.x.floor()as i32,target.z.floor()as i32);
                let mut focus=focus.into_iter().filter(|p|(p.x-center.x).abs().max((p.z-center.z).abs())<=radius).collect::<Vec<_>>();
                focus.sort_by_key(|p|(!chunks.contains(p),(p.x-target_chunk.x).abs()+(p.z-target_chunk.z).abs(),p.x,p.z));
                let mut primed=0;
                for at in focus.into_iter().take(96){
                    if let Err(e)=session.ensure(&mut self.world,&mut self.endgame,at){self.java_end_error(e);return false;}
                    for p in self.streamer.prime(&mut self.world,at,0){
                        self.check_block_support_on_arrival(p);self.falling.loaded(&self.world,p);self.queue_chunk_and_neighbors(p);primed+=1;
                    }
                }
                let visible_city=chunks.iter().filter(|&&p|self.streamer.is_active(p)).count();
                if visible_city==0||!self.java_gateway_cleanup(center){return false;}
                self.scenic_targets=chunks.iter().copied().filter(|p|self.streamer.is_active(*p)).collect();
                if let Some(gfx)=self.gfx.as_mut(){gfx.scenic_reported=false;}
                println!("END_CITY_PANORAMA native_structure_cells={count} creative_only=1 body_clear=1 city_chunks_active={visible_city}/{} priority_chunks={primed}",chunks.len());
                true
            }
            Err(e)=>{crate::diag::warn(&format!("Panorama do End: {e}"));false},
        }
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

#[cfg(test)]
#[test]
fn end_java_runtime_actual_app_atomic_save_reload(){
    use crate::{end_city_region_qa::{Placement,Spread},item::ITEM_ELYTRA,block::END_GATEWAY,shell::WorldEntry};
    use std::{fs,path::PathBuf,collections::HashMap,sync::Arc};
    let base=42;let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let session=Arc::new(Session::new(base,placement,Arc::new(crate::end_city_scene::region_native_qa::tests::synthetic_catalog())).unwrap());
    let mut app=App::build(AudioEngine::silent_for_test);app.eco=None;app.base_seed=base;
    app.world=World::new_dimension(base,Dimension::Final);app.endgame=EndgameState::default();app.inactive.clear();
    session.bind(&mut app.world,&mut app.endgame).unwrap();
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let initial=save::game_to_bytes_dimensions(base,&app.world,None,&extras,&[]);
    let ledger=session.snapshot_ledger(&mut app.world,&mut app.endgame).unwrap();let gateways=session.snapshot_gateways();
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-java-end-app-{}-{stamp}",std::process::id()));
    struct Cleanup(PathBuf,PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::env::set_current_dir(&self.1);let _=fs::remove_dir_all(&self.0);}}
    let previous=std::env::current_dir().unwrap();fs::create_dir(&root).unwrap();let _cleanup=Cleanup(root.clone(),previous);
    fs::create_dir(root.join("mundos")).unwrap();let dir=root.join("mundos/qa-end-java");
    let archive=Archive::create(&dir,Arc::clone(&session),&initial,&ledger,&gateways).unwrap();
    let entry=WorldEntry{name:"End procedural (descartável)".into(),slug:"qa-end-java".into(),dir:dir.clone(),
        save_path:dir.join(crate::shell::WORLD_SAVE_FILE),seed:Some(base),mode:Some("Survival".into()),size_bytes:0,modified_unix:None};
    crate::shell::write_world_meta(&entry).unwrap();
    std::env::set_current_dir(&root).unwrap();
    app.current_world=Some(entry.clone());app.java_end_runtime=Some(Runtime::new(Arc::clone(&session),Some(archive)));
    app.screen=ShellScreen::Playing;app.config.radius=2;app.player.pos=Vec3::new(0.5,166.0,0.5);
    app.reset_streaming_around_player();
    app.on_dragon_death(app.player.pos);
    let inner=crate::end_gateway_java_qa::ring(crate::end_gateway_java_qa::order(base)[0]).unwrap()+IVec3::new(0,96,0);
    app.try_end_gateway(inner);assert_eq!(app.screen,ShellScreen::Playing);
    let link=session.gateway_links()[0];assert_eq!(link.0,inner);
    let mut frame=None;
    'search:for rz in -8..=8{for rx in -8..=8{
        let at=placement.start_from_world_seed(base,(rx,rz)).unwrap();
        if let Some(plan)=session.resolver().plan_for_chunk(at).unwrap(){if let Some(f)=plan.java_frame_probe(){frame=Some(f);break 'search;}}
    }}
    let frame=frame.unwrap();let origin=frame.center()+frame.normal()*2.;let dir=frame.normal()*-1.;
    app.player.pos=origin;app.reset_streaming_around_player();assert_eq!(app.screen,ShellScreen::Playing);
    assert!(app.attack_ship_frame(origin,dir));
    let chest=app.world.ship_treasures().iter().min_by_key(|r|{
        let x=i64::from(r.at.x-frame.at.x);let z=i64::from(r.at.z-frame.at.z);x*x+z*z
    }).unwrap().at;
    app.world.ensure_chunk(ChunkPos::from_world(chest.x,chest.z));app.open_chest_with_loot(chest,|_,r|Some(vec![ItemStack::new(r,crate::item::ITEM_DIAMOND,1)]));app.close_ui();
    assert!(app.world.ship_treasures().iter().any(|r|r.at==chest&&r.resolved));
    assert!(app.save_game(),"{}",app.error_message);
    let first=fs::read(&entry.save_path).unwrap();assert_eq!(first[..4],crate::launch_root::END_JAVA_SAVE_MAGIC);assert!(save::game_from_bytes(&first).is_err());
    app.load_save_from(&entry.save_path).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    assert_eq!(app.world.dimension,Dimension::Final);
    let new=Arc::clone(&app.java_end_runtime.as_ref().unwrap().session);
    assert!(!Arc::ptr_eq(&new,&session));assert_eq!(new.gateway_links(),[link]);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    let mut reroll=0;app.world.ensure_chunk(ChunkPos::from_world(chest.x,chest.z));
    app.open_chest_with_loot(chest,|_,_|{reroll+=1;None});app.close_ui();assert_eq!(reroll,0);
    app.travel_through_final_portal();assert_eq!(app.world.dimension,Dimension::Overworld);
    assert!(app.save_game(),"{}",app.error_message);
    let second=fs::read(&entry.save_path).unwrap();assert_ne!(second,first);
    app.load_save_from(&entry.save_path).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    assert_eq!(app.world.dimension,Dimension::Overworld);
    app.travel_through_final_portal();assert_eq!(app.world.dimension,Dimension::Final);
    assert_eq!(app.world.get_block(inner),END_GATEWAY);
    let new=Arc::clone(&app.java_end_runtime.as_ref().unwrap().session);assert_eq!(new.gateway_links(),[link]);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    assert!(app.world.ship_treasures().iter().any(|r|r.at==chest&&r.resolved));
    // A different world path must not receive the EJW2 profile or its
    // ledger; same-directory save is the only authorized projection.
    let other=root.join("mundos/ordinary");fs::create_dir(&other).unwrap();
    let copied=other.join(crate::shell::WORLD_SAVE_FILE);fs::copy(&entry.save_path,&copied).unwrap();
    assert!(app.load_save_from(&copied).is_err());
    assert_eq!(fs::read(&entry.save_path).unwrap(),second);
    assert!(!entry.dir.join("mundo.dvxl.ejw.tmp").exists());
    println!("END_JAVA_ACTUAL_APP_ARCHIVE_OK native_saves=2 native_reloads=2 inactive_end=1 portal_return=1 fresh_session=1 inner_ejw2=1 frame_once=1 chest_once=1 copied_path_refused=1 previous_preserved=1");
}

/// Actual executable proof in an independently marked disposable copy.
pub(super) fn process_proof()->Result<(),String>{
    use crate::{block::END_GATEWAY,item::ITEM_ELYTRA};
    let (root,_)=crate::launch_root::authenticated_java_end_scope().ok_or("Escopo E ausente")?;
    let marker=root.join("qa-end-java-process-proof.txt");
    let expected=b"TECHCRAFT END JAVA DISPOSABLE PROCESS PROOF 1\n";
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)
        ||std::fs::read(&marker).ok().as_deref()!=Some(expected){return Err("Prova exige cópia descartável".into());}
    let room=crate::end_city_scene::session_java_qa::scope::room_path().ok_or("Sala E inválida")?;
    let path=room.join(crate::shell::WORLD_SAVE_FILE);
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.save_path==path).ok_or("Mundo E ausente")?;
    let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("java-proof-audio.cfg"))));
    app.eco=None;app.current_world=Some(entry.clone());app.load_save_from(&path)?;app.screen=ShellScreen::Playing;
    #[cfg(feature="qa-end-panorama")]
    {
        app.open_world(entry.clone());
        if app.screen!=ShellScreen::Playing||!app.player.flying||app.player.pos.x.hypot(app.player.pos.z)<768.{return Err("Abertura direta da cidade falhou".into());}
        println!("G50_DIRECT_SCENIC_OPEN_OK outer=1 creative=1 flying=1");
    }
    let session=app.java_session().ok_or("App não ligou perfil E")?;
    let base=session.base_seed();let inner=crate::end_gateway_java_qa::ring(crate::end_gateway_java_qa::order(base)[0]).ok_or("Ring")?+IVec3::new(0,96,0);
    #[cfg(feature="qa-end-panorama")]
    {
        app.player.pos=Vec3::new(inner.x as f32+0.5,inner.y as f32+1.,inner.z as f32+0.5);
        app.reset_streaming_around_player();
        session.ensure(&mut app.world,&mut app.endgame,ChunkPos::from_world(inner.x,inner.z)).map_err(|e|format!("{e:?}"))?;
    }
    if app.world.get_block(inner)!=END_GATEWAY{return Err("Portal inicial ausente".into());}
    app.try_end_gateway(inner);
    let pair=session.gateway_links().into_iter().find(|(a,_)|*a==inner).ok_or("Link E ausente")?;
    if !app.java_end_active()||app.screen!=ShellScreen::Playing{return Err(app.error_message.clone());}
    #[cfg(feature="qa-end-small-islands")]
    let small_edit={
        let p=app.java_locate_small_island().ok_or("Localizador de ilha pequena")?;
        let floor=p+IVec3::new(0,-1,0);
        if app.world.get_block(floor)!=crate::block::VOID_STONE{return Err("Ilha pequena sem piso nativo".into());}
        let adj=floor+IVec3::new(1,0,0);
        session.ensure(&mut app.world,&mut app.endgame,ChunkPos::from_world(adj.x,adj.z)).map_err(|e|format!("{e:?}"))?;
        if app.world.get_block(adj)!=crate::block::VOID_STONE{return Err("Ilha pequena sem superfície lateral".into());}
        app.world.set_block(floor,crate::block::AIR);
        if !app.world.get_block(floor).is_air(){return Err("Edição da ilha recusada".into());}
        (floor,adj)
    };
    let center=ChunkPos::from_world(app.player.pos.x.floor()as i32,app.player.pos.z.floor()as i32);
    let (no_ship,no_ship_plan)=session.resolver().locate_city(center,false).map_err(|e|format!("{e:?}"))?;
    if no_ship_plan.java_frame_probe().is_some(){return Err("Localizador sem navio incorreto".into());}
    app.java_locate_city(false);if app.screen!=ShellScreen::Playing{return Err(app.error_message.clone());}
    let no_ship_landing=ChunkPos::from_world(app.player.pos.x.floor()as i32,app.player.pos.z.floor()as i32);
    if (no_ship_landing.x-no_ship.x).abs()>2||(no_ship_landing.z-no_ship.z).abs()>2{return Err("Pouso longe da cidade sem navio".into());}
    let (_,plan)=session.resolver().locate_city(no_ship_landing,true).map_err(|e|format!("{e:?}"))?;
    let frame=plan.java_frame_probe().ok_or("Cidade procedimental sem navio")?;
    app.java_locate_city(true);if app.screen!=ShellScreen::Playing{return Err(app.error_message.clone());}
    if (app.player.pos.x-frame.at.x as f32).abs()>17.||(app.player.pos.z-frame.at.z as f32).abs()>17.{return Err("Pouso longe do navio".into());}
    #[cfg(feature="qa-end-chorus-runtime")]
    let chorus_edit={
        use crate::end_chorus_java_qa::state_id as c;
        let center=ChunkPos::from_world(frame.at.x,frame.at.z);
        let mut target=None;
        'field:for radius in 0i32..=6{for dz in -radius..=radius{for dx in -radius..=radius{
            if dx.abs().max(dz.abs())!=radius{continue;}
            let at=center.offset(dx,dz);session.ensure(&mut app.world,&mut app.endgame,at).map_err(|e|format!("{e:?}"))?;
            let chunk=app.world.chunk(at).ok_or("Coro: chunk ausente")?;
            let counts=chunk.blocks().iter().filter(|&&b|c::registered(b)).count();
            if counts<3{continue;}
            if let Some(i)=chunk.blocks().iter().position(|&b|c::is_flower(b)){
                let (x,z)=at.origin();let p=IVec3::new(x+(i%16)as i32,(i/256)as i32,z+((i/16)%16)as i32);
                let mesh=crate::meshing::mesh_chunk(chunk,&app.world.registry,|p|app.world.get_block(p),|p|app.world.get_light(p));
                let stem=mesh.vertices.iter().chain(mesh.transparent_vertices.iter()).filter(|v|v.tile==u32::from(crate::texture::TILE_CHORUS_STEM)).count();
                let flowers=mesh.vertices.iter().chain(mesh.transparent_vertices.iter()).filter(|v|v.tile==u32::from(crate::texture::TILE_CHORUS_MATURE)).count();
                if stem==0||flowers==0{continue;}
                let witness=chunk.blocks().iter().position(|&b|c::is_stem(b)).map(|i|IVec3::new(x+(i%16)as i32,(i/256)as i32,z+((i/16)%16)as i32)).ok_or("Coro: caule ausente")?;
                let id=app.world.get_block(witness);
                app.world.set_block(p,crate::block::AIR);
                target=Some((p,witness,id,stem,flowers));break 'field;
            }
        }}}
        let target=target.ok_or("Campo natural de coro não apareceu")?;
        if app.effective_stream_radius()!=crate::perf::end_view_radius(app.config.radius)||app.streamer.config().radius!=app.effective_stream_radius(){return Err("Raio do End não corresponde à configuração ativa".into());}
        target
    };
    #[cfg(feature="qa-end-panorama")]
    {
        let center=ChunkPos::from_world(app.player.pos.x.floor()as i32,app.player.pos.z.floor()as i32);
        let (_,pan)=session.resolver().locate_city(center,true).map_err(|e|format!("{e:?}"))?;
        let (lo,hi,count)=pan.java_scenic_bounds().ok_or("Panorama: bounds")?;
        let target=Vec3::new((lo.x+hi.x+1)as f32*0.5,(lo.y+hi.y+1)as f32*0.5,(lo.z+hi.z+1)as f32*0.5);
        let old=app.player.pos;
        app.survival.mode=GameMode::Survival;app.java_city_panorama();
        if app.player.pos!=old{return Err("Panorama alterou o modo sobrevivência".into());}
        app.survival.mode=GameMode::Creative;app.java_city_panorama();
        let delta=target-app.player.eye();let far=app.effective_stream_radius()as f32*16.;
        if app.player.pos==old||!app.player.flying||app.screen!=ShellScreen::Playing
            ||app.player.look_dir().dot(delta.normalized())<0.999
            ||delta.x.hypot(delta.z)>far*0.73
            ||!crate::armor_stand::clear_box(&app.world,app.player.aabb()){
            return Err("Panorama E não posicionou a câmera com segurança".into());
        }
        println!("G50_SCENIC_ACTUAL_PROCESS_OK native_structure_cells={count} camera_target=1 survival_unchanged=1 body_clear=1 flying=1");
    }
    app.survival.mode=GameMode::Survival; // CI exercises the real elytra drop, not creative deletion.
    let origin=frame.center()+frame.normal()*2.;let direction=frame.normal()*-1.;
    app.player.pos=origin;app.reset_streaming_around_player();
    let hit=app.frame_hit(origin,direction,3.).ok_or("Moldura não atingida por raio real")?;
    if hit.at!=frame.at||!app.attack_ship_frame(origin,direction){return Err("Retirada de élitros".into());}
    let chest=app.world.ship_treasures().iter().min_by_key(|r|{
        let dx=i64::from(r.at.x-frame.at.x);let dz=i64::from(r.at.z-frame.at.z);dx*dx+dz*dz
    }).ok_or("Baú nativo ausente")?.at;
    app.open_chest_with_loot(chest,|_,r|Some(vec![ItemStack::new(r,crate::item::ITEM_DIAMOND,1)]));app.close_ui();
    if !app.save_game(){return Err(app.error_message.clone());}
    app.load_save_from(&path)?;
    if app.java_session().is_none_or(|s|s.gateway_links()!=[pair])||!app.world.ship_treasures().iter().any(|r|r.at==chest&&r.resolved)
        ||app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).map(|d|u32::from(d.stack.count)).sum::<u32>()!=1{return Err("Estado E não reabriu".into());}
    #[cfg(feature="qa-end-small-islands")]
    {
        let restored=app.java_session().ok_or("Sessão E não reabriu")?;
        for p in [small_edit.0,small_edit.1]{
            restored.ensure(&mut app.world,&mut app.endgame,ChunkPos::from_world(p.x,p.z)).map_err(|e|format!("{e:?}"))?;
        }
        if !app.world.get_block(small_edit.0).is_air()||app.world.get_block(small_edit.1)!=crate::block::VOID_STONE{return Err("Edição da ilha pequena não reabriu".into());}
        println!("G48_SMALL_ISLAND_ACTUAL_PROCESS_OK natural_locator=1 floor=1 adjacent=1 edit_preserved=1");
    }
    #[cfg(feature="qa-end-chorus-runtime")]
    {
        let restored=app.java_session().ok_or("Sessão de coro não reabriu")?;
        let (p,witness,id,stem,flowers)=chorus_edit;
        restored.ensure(&mut app.world,&mut app.endgame,ChunkPos::from_world(p.x,p.z)).map_err(|e|format!("{e:?}"))?;
        if !app.world.get_block(p).is_air()||app.world.get_block(witness)!=id{return Err("Coro editado não reabriu".into());}
        println!("G49_CHORUS_ACTUAL_PROCESS_OK native_field=1 mesh_stem_vertices={stem} mesh_mature_vertices={flowers} edit_preserved=1 horizon_radius={} normal_setting={}",app.effective_stream_radius(),app.config.radius);
    }
    println!("G47_END_SIGNED_APP_PROCESS_OK bootstrap=1 gateway=1 native_city=1 ship_locator=1 no_ship_locator=1 frame=1 chest=1 native_save=1 reopen=1 source_bound=1");
    Ok(())
}

#[cfg(all(test,feature="qa-end-panorama"))]
#[test]
fn end_city_panorama_actual_app_camera_and_mode(){
    use crate::end_city_region_qa::{Placement,Spread};
    let base=42;let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let catalog=std::sync::Arc::new(crate::end_city_scene::region_native_qa::tests::synthetic_catalog());
    let session=std::sync::Arc::new(Session::new(base,placement,catalog).unwrap());
    let mut app=App::build(AudioEngine::silent_for_test);app.eco=None;app.base_seed=base;
    app.world=World::new_dimension(base,Dimension::Final);app.endgame=EndgameState::default();app.inactive.clear();
    app.java_end_runtime=Some(Runtime::new(std::sync::Arc::clone(&session),None));app.screen=ShellScreen::Playing;
    app.config.radius=2;app.player.pos=Vec3::new(-88.*16.,80.,-90.*16.);
    app.reset_streaming_around_player();assert_eq!(app.screen,ShellScreen::Playing);
    let old=app.player.pos;app.survival.mode=GameMode::Survival;assert!(!app.java_city_panorama_active());assert_eq!(app.player.pos,old);
    let center=ChunkPos::from_world(old.x.floor()as i32,old.z.floor()as i32);
    let(_,plan)=session.resolver().locate_city(center,true).unwrap();
    let(lo,hi,count)=plan.java_scenic_bounds().unwrap();
    let target=Vec3::new((lo.x+hi.x+1)as f32*0.5,(lo.y+hi.y+1)as f32*0.5,(lo.z+hi.z+1)as f32*0.5);
    app.survival.mode=GameMode::Creative;
    // The public shortcut still refuses this unsigned test process.
    app.java_city_panorama();assert_eq!(app.player.pos,old);
    assert!(app.java_city_panorama_active(),"{}",app.error_message);
    let delta=target-app.player.eye();
    assert_ne!(app.player.pos,old);assert!(app.player.flying&&app.player.look_dir().dot(delta.normalized())>0.999);
    assert!(delta.x.hypot(delta.z)<=app.effective_stream_radius()as f32*16.*0.73);
    assert!(crate::armor_stand::clear_box(&app.world,app.player.aabb()));
    let chunks=plan.java_scenic_chunks();
    assert!(chunks.iter().filter(|&&p|app.streamer.is_active(p)).count()>0);
    assert!(app.streamer.active_count()<=25+96);
    assert_eq!(app.config.radius,2);assert_eq!(app.effective_stream_radius(),8);
    println!("G50_PANORAMA_CAMERA_APP_OK native_structure_cells={count} body_clear=1 look_target=1 min_radius=8 survival_unchanged=1 unsigned_refused=1");
}

#[cfg(all(test,feature="qa-end-normal-world"))]
#[test]
fn end_normal_unvisited_archive_portal_gateway_and_isolation(){
    use crate::{end_city_region_qa::{Placement,Spread},block::END_GATEWAY};
    use std::sync::Arc;
    let root=std::env::temp_dir().join(format!("tc-end-normal-unvisited-{}",std::process::id()));
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());
    let base=73;let p=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let catalog=Arc::new(crate::end_city_scene::region_native_qa::tests::synthetic_catalog());
    let session=Arc::new(Session::new(base,p,catalog.clone()).unwrap());
    let entry=crate::shell::create_world_entry(&root,"Normal End",base,GameMode::Survival.name()).unwrap();
    let mut app=Box::new(App::build(AudioEngine::silent_for_test));app.eco=None;
    app.new_game(base,GameMode::Survival,crate::generation::find_dry_spawn(base).unwrap());app.current_world=Some(entry.clone());
    app.prepare_ordinary_end_with_session(&entry.save_path,session.clone()).unwrap();
    #[cfg(feature="qa-common-hopper-oriented-app")]
    let (native_hopper,native_slots)={
        let at=app.player.pos.block_pos()+IVec3::new(2,8,0);
        app.world.set_block_quiet(at,crate::block::oriented_hopper(crate::common_hopper::HopperFacing::East));
        app.tech.ensure_kinetic(at);
        let node=app.tech.kinetic.nodes.get_mut(&at).unwrap();assert!(node.claim_common_hopper(&app.items));
        let slots=[None,None,None,None,Some(ItemStack::new(&app.items,crate::item::ITEM_SEEDS,13))];
        assert!(node.replace_common_hopper_slots(slots,&app.items));node.hopper_cooldown=6;(at,slots)
    };
    assert!(app.save_game(),"{}",app.error_message);
    assert!(app.java_end_runtime.as_ref().unwrap().pool.is_none());
    let original=std::fs::read(&entry.save_path).unwrap();assert_eq!(&original[..4],b"EJN1");
    assert!(save::game_from_bytes(&original).is_err());
    assert!(Archive::open(&entry.dir,Arc::new(session.fresh().unwrap())).is_err());
    assert!(Archive::open_normal(&entry.dir,Arc::new(Session::new(base+1,p,catalog.clone()).unwrap())).is_err());
    assert!(Archive::open_normal(&entry.dir,Arc::new(Session::new(base,Placement{salt:18,..p},catalog).unwrap())).is_err());
    let cold=Archive::open_normal(&entry.dir,Arc::new(session.fresh().unwrap())).unwrap();
    assert_eq!(cold.1.dimension,Dimension::Overworld);
    #[cfg(feature="qa-common-hopper-oriented-app")]
    {
        assert_eq!(crate::block::hopper_facing(cold.1.world.get_block(native_hopper)),Some(crate::common_hopper::HopperFacing::East));
        let node=&cold.1.tech.kinetic.nodes[&native_hopper];assert_eq!(node.common_hopper_slots(),Some(native_slots));assert_eq!(node.hopper_cooldown,6);
    }
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    app.screen=ShellScreen::Playing;app.travel_through_final_portal();
    assert!(app.java_end_active()&&app.java_end_runtime.as_ref().unwrap().normal_world());
    assert!(app.java_end_runtime.as_ref().unwrap().pool.is_some());
    assert!(app.endgame.boss.is_some()&&!app.endgame.boss_defeated);
    app.on_dragon_death(app.player.pos);
    let inner=crate::end_gateway_java_qa::ring(crate::end_gateway_java_qa::order(base)[0]).unwrap()+IVec3::new(0,96,0);
    assert_eq!(app.world.get_block(inner),END_GATEWAY);app.try_end_gateway(inner);
    assert!(app.player.pos.x.hypot(app.player.pos.z)>700.);
    let pair=session.gateway_links()[0];
    let at=app.player.pos.block_pos()+IVec3::new(0,30,0);
    session.ensure(&mut app.world,&mut app.endgame,ChunkPos::from_world(at.x,at.z)).unwrap();
    app.world.set_block(at,crate::block::STONE);
    assert!(app.save_game(),"{}",app.error_message);
    let reopened=Arc::new(session.fresh().unwrap());let (archive,game)=Archive::open_normal(&entry.dir,reopened.clone()).unwrap();
    assert_eq!(game.dimension,Dimension::Final);
    let mut b=Box::new(App::build(AudioEngine::silent_for_test));b.eco=None;b.current_world=Some(entry.clone());
    b.java_end_runtime=Some(Runtime::new(reopened,Some(archive)));b.load_save_from(&entry.save_path).unwrap();b.screen=ShellScreen::Playing;
    assert_eq!(b.java_session().unwrap().gateway_links(),[pair]);
    let s=b.java_session().unwrap();s.ensure(&mut b.world,&mut b.endgame,ChunkPos::from_world(at.x,at.z)).unwrap();assert_eq!(b.world.get_block(at),crate::block::STONE);
    b.survival.mode=GameMode::Creative;let pos=b.player.pos;b.java_city_panorama();assert_eq!(b.player.pos,pos); // no signed QA teleport
    b.travel_through_final_portal();assert_eq!(b.world.dimension,Dimension::Overworld);
    assert!(b.java_end_runtime.as_ref().unwrap().pool.is_none());assert!(b.save_game(),"{}",b.error_message);
    b.load_save_from(&entry.save_path).unwrap();assert_eq!(b.world.dimension,Dimension::Overworld);
    assert!(b.java_end_runtime.as_ref().unwrap().normal_world());
    #[cfg(feature="qa-common-hopper-oriented-app")]
    {
        assert_eq!(crate::block::hopper_facing(b.world.get_block(native_hopper)),Some(crate::common_hopper::HopperFacing::East));
        let node=&b.tech.kinetic.nodes[&native_hopper];assert_eq!(node.common_hopper_slots(),Some(native_slots));assert_eq!(node.hopper_cooldown,6);
        println!("GENERAL51_EJN1_HPC1_MIXED_OK slot5=13 inactive_dimension=1 direction=1 cooldown=6");
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_EJN1_WITNESS"){std::fs::copy(&entry.save_path,path).unwrap();}
    println!("END_NORMAL_NATIVE_APP_OK seed={base} initial_overworld=1 boss=1 gateway=1 native_edit=1 reopens=2 normal_magic=1 old_reader_refused=1 source_and_seed_refused=1 qa_shortcut_refused=1 inactive_workers=0");
}

#[cfg(feature="qa-end-normal-world")]
pub(super) fn normal_process_proof(refuse:bool,fallback:bool)->Result<(),String>{
    use crate::{block::END_GATEWAY,item::ITEM_ELYTRA};
    let root=crate::launch_root::ordinary_end_root().ok_or("Escopo normal ausente")?;
    let marker=root.join("qa-end-normal-process-proof.txt");
    let expected=b"TECHCRAFT ORDINARY END DISPOSABLE PROCESS PROOF 1\n";
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)
        ||std::fs::read(&marker).ok().as_deref()!=Some(expected){return Err("Prova exige cópia normal descartável".into());}
    let worlds=root.join("mundos");
    if refuse{
        let entry=crate::shell::list_worlds(&worlds).into_iter().find(|e|e.name=="Ordinary native End").ok_or("Mundo EJN1 ausente")?;
        let before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
        let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("normal-proof-audio.cfg"))));
        app.current_world=Some(entry.clone());
        if app.load_save_from(&entry.save_path).is_ok(){return Err("A referência inválida abriu um arquivo EJN1".into());}
        if std::fs::read(&entry.save_path).map_err(|e|e.to_string())?!=before{return Err("Recusa modificou o save".into());}
        println!("END_NORMAL_WRONG_LOCAL_SOURCE_PROCESS_REFUSED save_unchanged=1");return Ok(());
    }
    if !crate::shell::list_worlds(&worlds).is_empty(){return Err("Prova deve começar com pasta mundos descartável vazia".into());}
    let base=73;let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("normal-proof-audio.cfg"))));
    app.eco=None;
    if fallback{
        if normal_reference().is_some(){return Err("Prova de fallback exige dados locais desativados".into());}
        if !app.create_world_with_proof(&worlds,"Fallback control",base,GameMode::Survival,None)?{return Err(app.error_message.clone());}
        let entry=app.current_world.as_ref().ok_or("Mundo fallback ausente")?;
        let b=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
        if !b.starts_with(b"DVXL")||app.java_end_runtime.is_some(){return Err("Fallback comum não permaneceu DVXL".into());}
        #[cfg(feature="qa-native-clock-new-world")]
        {
            use crate::native_world_clock::Clock;
            // New ordinary carriers wrap NWC1 (OCC1 and possibly HLF1
            // for actual naturally generated horses). The old process
            // probe demanded NWC1 as the outermost version even when the
            // new known-history envelope was correctly present.
            let initial=crate::save::game_from_bytes(&b).map_err(|e|e.to_string())?;
            if app.native_clock!=Some(Clock::fresh())||initial.world.native_clock!=Some(Clock::fresh()){
                return Err("Criação fallback não iniciou o relógio nativo".into());
            }
            #[allow(unused_mut)] let mut expected=u32::from_le_bytes(*b"NWC1");
            #[cfg(feature="qa-slime-occupation-native")] {
                let fresh=crate::slime_population::EngineOccupation::new(Clock::fresh()).ok_or("Ocupação inicial inválida")?;
                if initial.world.engine_occupation.as_ref()!=Some(&fresh)||app.world.engine_occupation.as_ref()!=Some(&fresh){
                    return Err("Criação fallback perdeu ocupação nativa conhecida".into());
                }
                expected=u32::from_le_bytes(*b"OCC1");
            }
            #[cfg(feature="qa-horse-life-native")] if initial.world.horse_life_archive().is_some()
                ||initial.others.iter().any(|d|d.world.horse_life_archive().is_some()){
                expected=u32::from_le_bytes(*b"HLF1");
            }
            if crate::save::save_version_of(&b)!=Some(expected){return Err(format!("Envelope fallback inesperado: {:?}",crate::save::save_version_of(&b)));}
            #[cfg(feature="qa-slime-scheduler-native")] if app.slime_scheduler.is_some(){return Err("Fallback ativou catálogo sem dados locais".into());}
            let saved=entry.clone();app.screen=ShellScreen::Playing;app.update(0.05);
            let elapsed=app.native_clock.ok_or("Relógio ausente")?;
            if elapsed.simulated_ticks()!=1||elapsed.day_ticks()!=1||!app.save_game(){return Err("Primeiro tick fallback não persistiu".into());}
            let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("normal-proof-audio.cfg"))));cold.current_world=Some(saved.clone());cold.load_save_from(&saved.save_path)?;
            if cold.native_clock!=Some(elapsed){return Err("Relógio fallback não reabriu".into());}
            #[cfg(feature="qa-slime-occupation-native")] {
                let active=app.world.engine_occupation.as_ref().ok_or("Ocupação após primeiro tick ausente")?;
                if !active.known()||active.sampled_ticks()!=1||cold.world.engine_occupation.as_ref()!=Some(active){
                    return Err("Ocupação fallback não reabriu o primeiro tick conhecido".into());
                }
                println!("NATIVE_CLOCK_FALLBACK_OCC1_OK fresh=1 sampled_tick=1 cold=1 outer={expected:#x}");
            }
            let interrupted=crate::shell::create_world_entry(&worlds,"Incomplete ordinary control",base,GameMode::Creative.name()).map_err(|e|e.to_string())?;
            cold.open_world(interrupted.clone());
            if cold.native_clock!=Some(Clock::fresh())||!interrupted.save_path.is_file(){return Err("Pasta comum sem save não iniciou o relógio".into());}
            // A prepared test room must never gain authority from a normal
            // process if it has an extra marker, even without a save.
            let marked=crate::shell::create_world_entry(&worlds,"Marked empty control",base,GameMode::Creative.name()).map_err(|e|e.to_string())?;
            std::fs::write(marked.dir.join("qa-scope-marker.txt"),b"disposable negative witness").map_err(|e|e.to_string())?;
            cold.open_world(marked.clone());
            if cold.native_clock.is_some(){return Err("Sala marcada vazou no relógio de mundo novo".into());}
            let outside=root.join("nao-mundos");std::fs::create_dir(&outside).map_err(|e|e.to_string())?;
            if !cold.create_world_with_proof(&outside,"Outside normal worlds",base,GameMode::Creative,None)?||cold.native_clock.is_some(){return Err("Pasta fora da raiz recebeu relógio".into());}
            println!("NATIVE_CLOCK_NEW_WORLD_FALLBACK_OK new_clock=1 first_tick=1 cold_reopen=1 incomplete_world=1 marked_room_refused=1 outside_refused=1");
        }
        println!("END_NORMAL_NO_LOCAL_FALLBACK_PROCESS_OK world_created=1 legacy=1 no_java_runtime=1");return Ok(());
    }
    let old=crate::shell::create_world_entry(&worlds,"Legacy control",19,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    app.new_game(19,GameMode::Survival,crate::generation::find_dry_spawn(19).ok_or("Spawn controle")?);
    app.current_world=Some(old.clone());if !app.save_game(){return Err(app.error_message.clone());}
    let legacy=std::fs::read(&old.save_path).map_err(|e|e.to_string())?;
    if legacy.starts_with(b"EJN1"){return Err("Controle antigo deixou de ser legado".into());}
    if !app.create_world_with_proof(&worlds,"Ordinary native End",base,GameMode::Survival,None)?{return Err(app.error_message.clone());}
    let entry=app.current_world.clone().ok_or("Mundo novo ausente")?;
    let initial=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    if !initial.starts_with(b"EJN1")||app.java_end_runtime.as_ref().is_none_or(|r|!r.normal_world())||app.world.dimension!=Dimension::Overworld{return Err("Criação normal não ativou EJN1 local".into());}
    app.screen=ShellScreen::Playing;
    #[cfg(feature="qa-native-clock-new-world")]
    {
        if app.native_clock!=Some(crate::native_world_clock::Clock::fresh()){return Err("Novo mundo EJN1 não iniciou o relógio".into());}
        app.update(0.05);
        if app.native_clock.is_none_or(|c|c.day_ticks()!=1||c.simulated_ticks()!=1){return Err("Relógio EJN1 não avançou um tick real".into());}
    }
    app.travel_through_final_portal();
    if !app.java_end_active()||app.endgame.boss.is_none()||app.endgame.boss_defeated{return Err("Chegada natural não manteve dragão inicial".into());}
    app.on_dragon_death(app.player.pos);
    let inner=crate::end_gateway_java_qa::ring(crate::end_gateway_java_qa::order(base)[0]).ok_or("Portal interior")?+IVec3::new(0,96,0);
    if app.world.get_block(inner)!=END_GATEWAY{return Err("Gateway de vitória ausente".into());}
    #[cfg(not(feature="qa-pearl-ejn1-proof"))]
    app.try_end_gateway(inner);
    #[cfg(feature="qa-pearl-ejn1-proof")]
    {
        let stand=Vec3::new(inner.x as f32-3.5,inner.y as f32+0.5-(app.player.eye().y-app.player.pos.y),inner.z as f32+0.5);
        app.player=Player::new(stand);app.player.yaw=-std::f32::consts::FRAC_PI_2;app.player.on_ground=true;
        app.reset_streaming_around_player();app.mobs.clear();
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_ENDER_PEARL,2));app.survival.inventory.selected=0;
        let owner=app.player.pos;let health=app.survival.health;
        app.use_right(true);assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL),1);
        let mut moved=None;
        for _ in 0..8{
            app.tick_projectiles(0.05,false);
            assert_eq!(app.player.pos,owner,"End gateway transfers pearl, not player");
            let row=app.world.native_pearl_archive().unwrap().flights.rows()[0];
            if row.flight.motion==[0.,-1.,0.]{moved=Some(row);break;}
        }
        let moved=moved.expect("actual EJN1 pearl gateway transfer");
        assert_eq!(app.endgame.gateway_cooldown,2.);assert_eq!(app.survival.health,health);
        let destination=Vec3::new(moved.flight.position[0]as f32,moved.flight.position[1]as f32,moved.flight.position[2]as f32);
        assert!(destination.x*destination.x+destination.z*destination.z>700.*700.);
        let original_state=app.world.native_pearl_archive().unwrap().clone();
        let links=app.java_session().unwrap().gateway_links();assert_eq!(links.len(),1);
        if !app.save_game(){return Err(app.error_message.clone());}
        drop(app);
        let mut reopened=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("normal-proof-audio.cfg"))));
        reopened.eco=None;reopened.current_world=Some(entry.clone());reopened.load_save_from(&entry.save_path)?;reopened.screen=ShellScreen::Playing;
        assert!(reopened.java_end_active());assert_eq!(reopened.player.pos,owner);
        assert_eq!(reopened.world.native_pearl_archive(),Some(&original_state));
        assert_eq!(reopened.java_session().unwrap().gateway_links(),links);
        let p=destination.block_pos();let chunk=ChunkPos::from_world(p.x,p.z);
        let deadline=Instant::now()+std::time::Duration::from_secs(30);
        while !reopened.world.contains_chunk(chunk){
            reopened.plan_streaming();reopened.insert_ready(&mut FrameBudget::new([true,false,false],crate::streaming::STREAM_EST_FLOOR_MS));
            assert!(Instant::now()<deadline);std::thread::sleep(std::time::Duration::from_millis(2));
        }
        reopened.tick_projectiles(0.05,false);
        assert!(reopened.world.native_pearl_archive().unwrap().flights.rows().is_empty());
        assert_eq!(reopened.player.pos,destination);assert_eq!(reopened.survival.health,health-5.);
        reopened.tick_projectiles(0.2,false);assert_eq!(reopened.survival.health,health-5.);assert_eq!(reopened.player.pos,destination);
        assert_eq!(reopened.survival.inventory.count_item(ITEM_ENDER_PEARL),1);
        app=reopened;
        println!("PEARL_EJN1_GATEWAY_APP_OK ordinary_local_fixture=1 native_archive=1 transferred_flight=1 owner_stayed=1 actual_route=1 cold_reopen=1 terminal_once=1 raw_fall5=1");
    }
    let session=app.java_session().ok_or("Sessão normal ausente")?;
    let pair=session.gateway_links().into_iter().find(|p|p.0==inner).ok_or("Gateway exterior ausente")?;
    let center=ChunkPos::from_world(app.player.pos.x.floor()as i32,app.player.pos.z.floor()as i32);
    let(_,plan)=session.resolver().locate_city(center,true).map_err(|e|format!("{e:?}"))?;
    let f=plan.java_frame_probe().ok_or("Cidade normal sem navio")?;
    app.player.pos=f.center()+f.normal()*2.;app.reset_streaming_around_player();
    let before=app.player.pos;app.survival.mode=GameMode::Creative;app.java_city_panorama();
    if app.player.pos!=before{return Err("Atalho da sala E vazou ao mundo normal".into());}app.survival.mode=GameMode::Survival;
    if app.frame_hit(before,f.normal()*-1.,3.).is_none_or(|hit|hit.at!=f.at)||!app.attack_ship_frame(before,f.normal()*-1.){return Err("Elytra normal não foi retirada pela moldura".into());}
    #[cfg(feature="qa-native-clock-new-world")]
    let persisted_clock={app.advance_native_world_clock(0.025);let c=app.native_clock.ok_or("Relógio End ausente")?;if c.remainder()==0{return Err("Fração do tick não foi registrada no End".into());}c};
    if !app.save_game(){return Err(app.error_message.clone());}drop(app);
    let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("normal-proof-audio.cfg"))));cold.eco=None;
    cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;cold.screen=ShellScreen::Playing;
    if !cold.java_end_active()||cold.java_session().is_none_or(|s|s.gateway_links()!=[pair])
        ||cold.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).map(|d|u32::from(d.stack.count)).sum::<u32>()!=1{
        return Err("Reabertura normal perdeu gateway/elytra".into());
    }
    #[cfg(feature="qa-native-clock-new-world")]
    if cold.native_clock!=Some(persisted_clock){return Err("EJN1 perdeu NWC1 no Overworld inativo".into());}
    cold.travel_through_final_portal();if cold.world.dimension!=Dimension::Overworld||!cold.save_game(){return Err("Retorno e save normal".into());}
    cold.load_save_from(&entry.save_path)?;
    if cold.world.dimension!=Dimension::Overworld||cold.java_end_runtime.as_ref().is_none_or(|r|!r.normal_world()){return Err("End comum inativo não reabriu".into());}
    #[cfg(feature="qa-native-clock-new-world")]
    if cold.native_clock!=Some(persisted_clock){return Err("Retorno ao Overworld perdeu NWC1".into());}
    cold.current_world=Some(old.clone());cold.load_save_from(&old.save_path)?;
    #[cfg(feature="qa-native-clock-new-world")]
    if cold.native_clock.is_some(){return Err("Relógio foi migrado sem autorização no mundo legado".into());}
    if cold.java_end_runtime.is_some()||std::fs::read(&old.save_path).map_err(|e|e.to_string())?!=legacy{return Err("Mundo antigo mudou durante a prova".into());}
    #[cfg(feature="qa-native-clock-new-world")]
    println!("NATIVE_CLOCK_NEW_WORLD_EJN1_OK fresh_clock=1 mixed_ejn1_nwc1=1 fraction_end=1 inactive_overworld=1 reopens=2 old_save_unchanged=1");
    println!("END_NORMAL_ACTUAL_PROCESS_OK seed={base} normal_launch=1 new_world=1 legacy_byte_exact=1 boss=1 gateway=1 ship_elytra=1 cold_reopens=2 qa_shortcut_refused=1");
    Ok(())
}
