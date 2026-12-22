//! Sino de vila: bancada de suporte no chão, toque e memória de alarme.
//! Java 1.21.1: BellBlockEntity MAX_BELL_HEARING_DISTANCE=32,
//! MAX_RINGING_TICKS=50; ForgetBellRingTask MIN_HEARD_BELL_TIME=300.
//! Sem raid, brilho ou geração de sinos nesta frente.
use std::collections::HashMap;
use crate::{block::BlockId,chunk::{Chunk,CHUNK_SIZE,SECTION_HEIGHT,WORLD_HEIGHT},
    math::{IVec3,Vec3},mobs::{Mob,MobKind,MobState},world::World};

pub const FIRST:BlockId=BlockId(817);
pub const LAST:BlockId=BlockId(820);
pub const HEARING_DISTANCE:f32=32.;
pub const RING_TICKS:u16=50;
pub const HEARD_TICKS:u16=300;
pub fn facing(id:BlockId)->Option<u8>{let d=id.0.checked_sub(FIRST.0)?;(d<4).then_some(d as u8)}
pub fn block(facing:u8)->BlockId{BlockId(FIRST.0+u16::from(facing%4))}
pub fn supported(world:&World,p:IVec3)->bool{
    crate::building::repeater_floor_supported(world,p+IVec3::new(0,-1,0))
}
pub fn yaw(f:u8)->f32{[0.,std::f32::consts::PI,-std::f32::consts::FRAC_PI_2,std::f32::consts::FRAC_PI_2][(f%4)as usize]}

/// Caixa conservadora da bancada de chão: dois pés, suporte e corpo.
/// Modelo renderizado do suporte usa o JSON local quando disponível;
/// dimensões de colisão exatas do VoxelShape Java ainda não verificadas.
pub fn floor_boxes(f:u8)->Vec<([f32;3],[f32;3])>{
    let mut boxes=vec![([0.,0.,7./16.],[2./16.,1.,9./16.]),
        ([14./16.,0.,7./16.],[1.,1.,9./16.]),
        ([0.,14./16.,7./16.],[1.,1.,9./16.]),
        ([5./16.,5./16.,5./16.],[11./16.,13./16.,11./16.]),
        ([4./16.,3./16.,4./16.],[12./16.,5./16.,12./16.])];
    if f>=2{for (lo,hi)in &mut boxes{lo.swap(0,2);hi.swap(0,2);}}
    boxes
}
pub(crate) fn positions(chunk:&Chunk)->impl Iterator<Item=IVec3>+'_ {
    let(ox,oz)=chunk.pos.origin();
    chunk.section_summaries().iter().enumerate()
        .filter(|(_,s)|s.has_unknown_id||s.id_mask.get(12).is_some_and(|w|w&(0xFu64<<49)!=0))
        .flat_map(move |(sec,_)|{
            let y0=sec as i32*SECTION_HEIGHT;
            (y0..(y0+SECTION_HEIGHT).min(WORLD_HEIGHT)).flat_map(move |y|
                (0..CHUNK_SIZE).flat_map(move |z|(0..CHUNK_SIZE).filter_map(move |x|
                    facing(chunk.get(x,y,z)).map(|_|IVec3::new(ox+x,y,oz+z)))))
        })
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Ring {pub remaining:u16,pub hit_face:u8}
/// Amortecimento visual adaptado; os 50 ticks são de Java, não
/// se afirma a curva angular exata sem referência verificável.
pub fn swing(r:Ring,facing:u8,partial:f32)->(f32,f32){
    let t=(f32::from(RING_TICKS.saturating_sub(r.remaining))+partial.clamp(0.,1.)).min(f32::from(RING_TICKS));
    let amount=(t*0.38).sin()*0.24*(1.-t/f32::from(RING_TICKS));
    if r.hit_face==facing {(amount,0.)}
    else if r.hit_face==(facing^1) {(-amount,0.)}
    else if r.hit_face==2||r.hit_face==0 {(0.,amount)}else{(0.,-amount)}
}
#[derive(Default,Debug)]
pub struct Bells {
    // None em carga de chunk: primeiro sinal inicializa, sem disparo
    // fantasma ao abrir um save/chunk já energizado.
    poses:HashMap<IVec3,Option<bool>>,
    ringing:HashMap<IVec3,Ring>,
    alerts_active:bool,
}
impl Bells{
    pub fn is_empty(&self)->bool{self.poses.is_empty()}
    pub fn needs_tick(&self)->bool{!self.poses.is_empty()||self.alerts_active}
    pub fn positions(&self)->impl Iterator<Item=IVec3>+'_ {self.poses.keys().copied()}
    pub fn ring_state(&self,p:IVec3)->Option<Ring>{self.ringing.get(&p).copied()}
    pub(crate) fn insert_loaded(&mut self,p:IVec3){self.poses.insert(p,None);self.ringing.remove(&p);}
    pub(crate) fn insert_placed(&mut self,p:IVec3){self.poses.entry(p).or_insert(Some(false));}
    pub(crate) fn remove(&mut self,p:IVec3){self.poses.remove(&p);self.ringing.remove(&p);}
    pub fn ring(&mut self,world:&World,mobs:&mut[Mob],p:IVec3,face:u8)->Option<usize>{
        if facing(world.get_block(p)).is_none()||!world.is_resident(p)||!supported(world,p)||!self.poses.contains_key(&p){return None;}
        self.ringing.insert(p,Ring{remaining:RING_TICKS,hit_face:face%4});
        let count=hear(world,mobs,p);self.alerts_active|=count>0;Some(count)
    }
    /// Um passo a 20Hz. Consulta apenas sinos residentes, nunca voxels.
    /// Bordas frias conservam estado até conhecer entradas reais.
    pub fn tick(&mut self,world:&World,mobs:&mut[Mob])->Vec<IVec3>{
        self.ringing.retain(|_,r|{r.remaining=r.remaining.saturating_sub(1);r.remaining>0});
        if self.alerts_active{
            self.alerts_active=false;
            for m in mobs.iter_mut().filter(|m|m.kind==MobKind::Villager&&m.bell_alert_ticks>0){
                if world.is_resident(m.pos.block_pos()){m.bell_alert_ticks-=1;}
                self.alerts_active|=m.bell_alert_ticks>0;
            if m.bell_alert_ticks==0&&m.state==MobState::Home{
                m.state=MobState::Idle;m.think_timer=0.;
                if let Some(d)=m.villager.as_mut(){d.poi_route=None;d.target=None;}
                }
            }
        }
        let mut edges=Vec::new();
        for (&p,known) in &mut self.poses{
            if !crate::redstone::door_inputs_resident(world,p){continue;}
            let powered=crate::redstone::power_at(world,p)>0;
            if *known==Some(false)&&powered{edges.push(p);}
            *known=Some(powered);
        }
        edges.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        edges.retain(|p|self.ring(world,mobs,*p,facing(world.get_block(*p)).unwrap_or(0)).is_some());
        edges
    }
}
fn hear(world:&World,mobs:&mut[Mob],p:IVec3)->usize{
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    let mut count=0;
    for m in mobs.iter_mut(){
        let d=m.pos-center;
        if m.kind!=MobKind::Villager||m.villager.is_none()||!m.health.is_finite()||m.health<=0.
            ||!world.is_resident(m.pos.block_pos())||d.dot(d)>HEARING_DISTANCE*HEARING_DISTANCE{continue;}
        m.bell_alert_ticks=HEARD_TICKS;
        if let Some(v)=m.villager.as_mut(){v.poi_route=None;v.poi_route_retry=0.;v.target=None;}
        count+=1;
    }
    count
}
