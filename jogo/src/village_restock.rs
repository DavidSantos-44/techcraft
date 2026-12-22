//! Limite de reposição por dia: candidato opt-in persistente. O relógio
//! é o dia/phase do DayCycle, não um cronômetro de parede separado.
//! Intervalo e alcance anteriores são mantidos até auditoria Java.

use crate::{math::Vec3,village::{VillagerData,OFFERS_PER_PROFESSION},world::World};

pub const MAX_RESTOCKS_PER_DAY:u8=2;
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct DayStamp{pub day:u64,pub phase:f32}
impl DayStamp{
    pub fn new(day:u64,phase:f32)->Option<Self>{
        (phase.is_finite()&&(0.0..1.0).contains(&phase)).then_some(Self{day,phase})
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DailyRestock{pub day:u64,pub count:u8}
impl DailyRestock{
    pub fn valid_at(self,day:u64)->bool{self.day<=day&&(1..=MAX_RESTOCKS_PER_DAY).contains(&self.count)}
}
pub fn used_today(data:&VillagerData,clock:DayStamp)->u8{
    data.daily_restock.filter(|r|r.day==clock.day).map_or(0,|r|r.count)
}

/// Proximidade/identidade barata. O acesso geométrico é consultado
/// somente no instante em que existe uma reposição elegível.
fn near_workstation(w:&World,data:&VillagerData,pos:Vec3)->bool{
    let p=data.workstation;
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    data.profession.is_some_and(|profession| w.is_resident(p)
        &&w.get_block(p)==profession.workstation()&&(center-pos).length()<4.5)
}

pub fn can_access(w:&World,data:&VillagerData,pos:Vec3)->bool{
    if !near_workstation(w,data,pos){return false;}
    let p=data.workstation;
    let origin=pos+Vec3::new(0.0,0.9,0.0);
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    let delta=center-origin;
    // DDA sólido existente encerra também no primeiro chunk frio;
    // decoração não bloqueia o trabalho. Sem varrer área por frame.
    crate::raycast::raycast_solid(w,origin,delta,delta.length()+0.05)
        .is_some_and(|hit|hit.block==p)
}

/// Mantém intervalo e aceleração do perfil existente; o novo limite é
/// independente de estoque, visitas, perda de bloco e reabertura.
pub fn tick_daily(w:&World,data:&mut VillagerData,pos:Vec3,dt:f32,is_day:bool,clock:DayStamp)->bool{
    if data.nitwit{return false;}
    if data.uses.iter().all(|&u|u==0){
        data.restock_timer=0.;return false;
    }
    let already=used_today(data,clock);
    if already>=MAX_RESTOCKS_PER_DAY{
        data.restock_timer=(data.restock_timer-dt.max(0.)).max(0.);
        return false;
    }
    let near=near_workstation(w,data,pos);
    let speed=if near{1.5}else{1.0};
    data.restock_timer=(data.restock_timer-dt.max(0.)*speed).max(0.);
    if data.restock_timer>0.||!is_day||!near||!can_access(w,data,pos){return false;}
    data.uses=[0;OFFERS_PER_PROFESSION];
    data.restock_timer=0.;
    data.daily_restock=Some(DailyRestock{day:clock.day,count:already+1});
    true
}
