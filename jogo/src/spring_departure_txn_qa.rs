//! QA-only transactional departure: no resident is removed before
//! the remaining cardinal chunks have final light prepared off-thread.
use crate::{chunk::{Chunk,ChunkPos},dimension::Dimension,world::World,streaming::ChunkStreamer,
    spring_runtime::{Identity,PROVIDER_RECIPE},spring_arrival_txn_qa::{capture_entry,Entry,Validation,CommitProfile}};
use std::time::Instant;
type Channels=(Vec<u8>,Vec<u8>);
fn cardinal(p:ChunkPos)->[ChunkPos;4]{[p.offset(1,0),p.offset(-1,0),p.offset(0,1),p.offset(0,-1)]}
pub(crate) struct DepartureCapture{identity:Identity,serial:u64,target:Entry,needed:Vec<ChunkPos>,entries:Vec<Entry>,stamped:bool}
pub(crate) struct DepartureStage{identity:Identity,serial:u64,pos:ChunkPos,validation:Validation,lights:Vec<(ChunkPos,Channels)>,pub(crate) worker_ms:f64}
impl DepartureCapture{
    fn new(identity:Identity,serial:u64,world:&World,stream:&ChunkStreamer,pos:ChunkPos,stamped:bool)->Option<Self>{
        if identity.world==0||identity.profile_epoch==0||identity.recipe!=PROVIDER_RECIPE||identity.seed!=world.seed
            ||world.dimension!=Dimension::Overworld||stream.qa_departure_pending()!=Some(pos)||stream.is_active(pos)
            ||world.chunk(pos).is_none_or(|c|c.edited){return None;}
        let target=capture_entry(world,pos,stamped);let mut needed=Vec::new();
        for dz in -2i32..=2{for dx in -2i32..=2{if dx.abs()+dz.abs()<=2&&(dx!=0||dz!=0){needed.push(pos.offset(dx,dz));}}}
        Some(Self{identity,serial,target,needed,entries:Vec::with_capacity(13),stamped})
    }
    fn capture_step(&mut self,world:&World)->bool{
        let Some(&pos)=self.needed.get(self.entries.len())else{return true;};
        self.entries.push(capture_entry(world,pos,self.stamped));self.entries.len()==self.needed.len()
    }
    fn compute(self)->DepartureStage{
        let start=Instant::now();let p=self.target.pos;
        let chunks:Vec<_>=self.entries.iter().filter_map(|e|e.chunk.clone()).collect();
        // O alvo NÃO entra no World de trabalho: simula ausência sem
        // tocar o vivo. Halo Manhattan 2 cobre dependência dos cardinais.
        let mut stage=World::spring_probe_from_chunks(self.identity.seed,chunks);
        let mut positions:Vec<_>=stage.chunks().map(|c|c.pos).collect();positions.sort_unstable();
        stage.relight_positions(&positions);
        let lights=cardinal(p).iter().filter_map(|&q|stage.chunk(q).map(|c|(q,(c.sky_light().to_vec(),c.block_light().to_vec())))).collect();
        let mut entries=self.entries;entries.push(self.target);
        let validation=Validation::finish(entries,self.stamped);
        DepartureStage{identity:self.identity,serial:self.serial,pos:p,validation,lights,worker_ms:start.elapsed().as_secs_f64()*1000.}
    }
}
impl DepartureStage{
    pub(crate) fn commit(self,identity:Identity,serial:u64,world:&mut World,stream:&mut ChunkStreamer)->bool{
        self.commit_profiled(identity,serial,world,stream).0
    }
    pub(crate) fn commit_profiled(self,identity:Identity,serial:u64,world:&mut World,stream:&mut ChunkStreamer)->(bool,CommitProfile){
        let total=Instant::now();let p=self.pos;let mut profile=CommitProfile::default();
        (profile.halo_resident,profile.halo_bytes)=self.validation.stats();
        let start=Instant::now();let valid=identity==self.identity&&serial==self.serial&&identity.seed==world.seed
            &&world.dimension==Dimension::Overworld&&stream.qa_departure_pending()==Some(p)&&!stream.is_active(p)
            &&world.chunk(p).is_some_and(|c|!c.edited)&&self.validation.matches(world);
        profile.validate_ms=start.elapsed().as_secs_f64()*1000.;
        if !valid{let start=Instant::now();drop(self);profile.release_ms=start.elapsed().as_secs_f64()*1000.;
            profile.total_ms=total.elapsed().as_secs_f64()*1000.;return (false,profile);}
        let start=Instant::now();let ok=world.qa_publish_departure_light(p,self.lights);
        if ok{assert!(stream.qa_finish_departure(p));}profile.publish_ms=start.elapsed().as_secs_f64()*1000.;profile.success=ok;
        let start=Instant::now();drop(self.validation);profile.release_ms=start.elapsed().as_secs_f64()*1000.;
        profile.total_ms=total.elapsed().as_secs_f64()*1000.;(ok,profile)
    }
}
pub(crate) enum DepartureLane{Idle,Capturing(DepartureCapture),Computing{worker:std::thread::JoinHandle<DepartureStage>,cancelled:bool},Ready(DepartureStage)}
impl DepartureLane{
    pub(crate) fn busy(&self)->bool{!matches!(self,Self::Idle)}
    pub(crate) fn capturing(&self)->bool{matches!(self,Self::Capturing(_))}
    pub(crate) fn submit(&mut self,identity:Identity,serial:u64,world:&World,stream:&ChunkStreamer,pos:ChunkPos)->bool{
        if self.busy(){return false;}let Some(c)=DepartureCapture::new(identity,serial,world,stream,pos,false)else{return false;};
        *self=Self::Capturing(c);true
    }
    pub(crate) fn submit_stamped(&mut self,identity:Identity,serial:u64,world:&World,stream:&ChunkStreamer,pos:ChunkPos)->bool{
        if self.busy(){return false;}let Some(c)=DepartureCapture::new(identity,serial,world,stream,pos,true)else{return false;};
        *self=Self::Capturing(c);true
    }
    pub(crate) fn cancel(&mut self){match self{Self::Computing{cancelled,..}=>*cancelled=true,_=>*self=Self::Idle}}
    pub(crate) fn advance(&mut self,world:&World){
        let state=std::mem::replace(self,Self::Idle);*self=match state{
            Self::Capturing(mut c)=>if c.capture_step(world){Self::Computing{worker:std::thread::spawn(move||c.compute()),cancelled:false}}else{Self::Capturing(c)},
            Self::Computing{worker,cancelled}=>if worker.is_finished(){
                let result=worker.join().ok();if cancelled{Self::Idle}else{result.map_or(Self::Idle,Self::Ready)}
            }else{Self::Computing{worker,cancelled}},
            other=>other,
        };
    }
    pub(crate) fn take(&mut self)->Option<DepartureStage>{
        if !matches!(self,Self::Ready(_)){return None;}
        let Self::Ready(s)=std::mem::replace(self,Self::Idle)else{unreachable!()};Some(s)
    }
}
