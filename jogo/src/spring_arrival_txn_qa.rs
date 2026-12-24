//! S15 QA: transação de chegada entre World e ChunkStreamer reais.
//! Um certificado não é um chunk ativo até o commit da luz final.
use crate::{chunk::{Chunk,ChunkPos},streaming::ChunkStreamer,dimension::Dimension,world::World,spring_runtime::{Identity,PROVIDER_RECIPE}};
use std::time::Instant;

type Channels=(Vec<u8>,Vec<u8>);
struct Entry{pos:ChunkPos,revision:Option<u64>,chunk:Option<Chunk>}
pub(crate) struct Capture{identity:Identity,epoch:u64,target:Chunk,needed:Vec<ChunkPos>,entries:Vec<Entry>}
pub(crate) struct Stage{identity:Identity,epoch:u64,target:Chunk,entries:Vec<Entry>,lights:Vec<(ChunkPos,Channels)>,pub(crate) worker_ms:f64}
fn cardinal(pos:ChunkPos)->[ChunkPos;4]{[pos.offset(1,0),pos.offset(-1,0),pos.offset(0,1),pos.offset(0,-1)]}
pub(crate) fn same_raw(a:&Chunk,b:&Chunk)->bool{
    a.pos==b.pos&&a.blocks()==b.blocks()&&a.edited==b.edited
        &&a.river_columns()==b.river_columns()&&a.aquifer_perimeter()==b.aquifer_perimeter()
}
impl Capture{
    fn new(identity:Identity,epoch:u64,world:&World,target:Chunk)->Option<Self>{
        if identity.world==0||identity.profile_epoch==0||identity.recipe!=PROVIDER_RECIPE
            ||identity.seed!=world.seed||world.dimension!=Dimension::Overworld||world.contains_chunk(target.pos){return None;}
        let mut needed=Vec::new();
        for dz in -2i32..=2{for dx in -2i32..=2{if dx.abs()+dz.abs()<=2&&(dx!=0||dz!=0){needed.push(target.pos.offset(dx,dz));}}}
        assert_eq!(needed.len(),12);
        Some(Self{identity,epoch,target,needed,entries:Vec::with_capacity(12)})
    }
    // Uma cópia residente no máximo por chamada/frame, sem escrita live.
    fn capture_step(&mut self,world:&World)->bool{
        let Some(&p)=self.needed.get(self.entries.len())else{return true;};
        self.entries.push(Entry{pos:p,revision:world.external_light_revision(p),chunk:world.chunk(p).cloned()});
        self.entries.len()==self.needed.len()
    }
    fn compute(self)->Stage{
        assert_eq!(self.entries.len(),self.needed.len());
        let start=Instant::now();let pos=self.target.pos;
        let mut chunks:Vec<_>=self.entries.iter().filter_map(|e|e.chunk.clone()).collect();chunks.push(self.target);
        let mut stage=World::spring_probe_from_chunks(self.identity.seed,chunks);
        let mut positions:Vec<_>=stage.chunks().map(|c|c.pos).collect();positions.sort_unstable();
        stage.relight_positions(&positions);
        let lights=cardinal(pos).iter().filter_map(|&p|stage.chunk(p).map(|c|(p,(c.sky_light().to_vec(),c.block_light().to_vec())))).collect();
        let target=stage.remove_chunk(pos).unwrap();
        Stage{identity:self.identity,epoch:self.epoch,target,entries:self.entries,lights,worker_ms:start.elapsed().as_secs_f64()*1000.}
    }
}
impl Stage{
    // Verifica todos os inputs ANTES da primeira escrita, inclusive raw
    // por causa de set_block_quiet sem incremento de revisão.
    pub(crate) fn commit(self,identity:Identity,epoch:u64,world:&mut World,stream:&mut ChunkStreamer)->bool{
        let p=self.target.pos;
        if identity!=self.identity||epoch!=self.epoch||identity.seed!=world.seed||world.dimension!=Dimension::Overworld
            ||world.contains_chunk(p)||!stream.is_loading(p){return false;}
        if !self.entries.iter().all(|e|world.external_light_revision(e.pos)==e.revision&&match (&e.chunk,world.chunk(e.pos)){
            (Some(a),Some(b))=>same_raw(a,b),(None,None)=>true,_=>false,
        }){return false;}
        if !world.qa_publish_arrival_light(self.target,self.lights){return false;}
        assert!(stream.complete_load(p));true
    }
}
pub(crate) enum Lane{Idle,Capturing(Capture),Computing{worker:std::thread::JoinHandle<Stage>,cancelled:bool},Ready(Stage)}
impl Lane{
    pub(crate) fn busy(&self)->bool{!matches!(self,Self::Idle)}
    pub(crate) fn capturing(&self)->bool{matches!(self,Self::Capturing(_))}
    pub(crate) fn submit(&mut self,identity:Identity,epoch:u64,world:&World,stream:&ChunkStreamer,target:Chunk)->bool{
        if !matches!(self,Self::Idle)||!stream.is_loading(target.pos){return false;}
        let Some(c)=Capture::new(identity,epoch,world,target)else{return false;};*self=Self::Capturing(c);true
    }
    // Cancelamento não aguarda join e não permite segundo worker até
    // terminar o primeiro. Nenhum retorno de worker cancelado é publicado.
    pub(crate) fn cancel(&mut self){match self{
        Self::Computing{cancelled,..}=>*cancelled=true,
        _=>*self=Self::Idle,
    }}
    pub(crate) fn advance(&mut self,world:&World){
        let state=std::mem::replace(self,Self::Idle);
        *self=match state{
            Self::Capturing(mut c)=>if c.capture_step(world){
                Self::Computing{worker:std::thread::spawn(move||c.compute()),cancelled:false}
            }else{Self::Capturing(c)},
            Self::Computing{worker,cancelled}=>if worker.is_finished(){
                let result=worker.join().ok();if cancelled{Self::Idle}else{result.map_or(Self::Idle,Self::Ready)}
            }else{Self::Computing{worker,cancelled}},
            other=>other,
        };
    }
    pub(crate) fn take(&mut self)->Option<Stage>{if !matches!(self,Self::Ready(_)){return None;}let Self::Ready(s)=std::mem::replace(self,Self::Idle)else{unreachable!()};Some(s)}
}
