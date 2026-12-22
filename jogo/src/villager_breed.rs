//! Reprodução isolada V84. Constantes verificadas no bytecode Java
//! 1.21.1 de referência, nenhuma tabela/arte redistribuída.
//! A atividade só existe em mundo QA explicitamente marcado.
use std::collections::{HashMap,HashSet};
use crate::{block::{bed_facing,facing_offset},item::{ItemId,ITEM_BREAD,ITEM_CARROT,ITEM_POTATO,ITEM_BEETROOT},
    math::{IVec3,Vec3},mobs::{Mob,MobKind,MobState},village::VillagerData,
    village_claims::{self,Probe},village_nav::{NavBudget,Plan},villager_farm::{FarmState,PrivateInventory},world::World};
pub const FOOD_REQUIRED:u8=12;
pub const BABY_TICKS:i32=24_000;
pub const PARENT_COOLDOWN:i32=6_000;
pub const COURTSHIP_MIN:u16=275;
pub const COURTSHIP_SPAN:u16=50;
const CONTACT_SQ:f32=5.;
const MAX_PAIRS:usize=4;
const MAX_PAIR_PROBES:usize=64;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Life{pub age:i32,pub food:u8}
impl Life{
    pub fn valid(self)->bool{(-BABY_TICKS..=PARENT_COOLDOWN).contains(&self.age)&&self.food<FOOD_REQUIRED&&!(self.age<0&&self.food>0)}
    pub fn empty(self)->bool{self.age==0&&self.food==0}
}
#[derive(Clone,Copy,Debug)]
struct Court{a:u64,b:u64,remaining:u16}
#[derive(Clone,Debug)]
pub struct BreedState{
    pub records:HashMap<u64,Life>,
    pub serial:u64,
    pub rng:u64,
    courts:Vec<Court>,cursor:usize,
}
impl Default for BreedState{
    fn default()->Self{Self{records:HashMap::new(),serial:0,rng:1,courts:Vec::new(),cursor:0}}
}
pub fn food_value(item:ItemId)->u8{
    match item{ITEM_BREAD=>4,ITEM_CARROT|ITEM_POTATO|ITEM_BEETROOT=>1,_=>0}
}
fn food_total(inv:Option<&PrivateInventory>,points:u8)->u32{
    u32::from(points)+inv.into_iter().flat_map(|x|x.slots.iter().flatten())
        .map(|s|u32::from(food_value(s.item))*u32::from(s.count)).sum::<u32>()
}
/// Java: come na ordem do inventário até 12 pontos e digere 12;
/// excesso de um último pão é preservado no foodLevel.
pub fn digest(inv:&mut PrivateInventory,points:&mut u8)->bool{
    if *points>=FOOD_REQUIRED||!inv.valid()||food_total(Some(inv),*points)<u32::from(FOOD_REQUIRED){return false;}
    for s in &mut inv.slots{
        let Some(st)=s.as_mut()else{continue;};
        let value=food_value(st.item);
        if value==0{continue;}
        while st.count>0&&*points<FOOD_REQUIRED{
            st.count-=1;*points+=value;
        }
        if st.count==0{*s=None;}
        if *points>=FOOD_REQUIRED{break;}
    }
    if *points<FOOD_REQUIRED{return false;}
    *points-=FOOD_REQUIRED;true
}
pub fn bed_clear(world:&World,head:IVec3)->bool{
    if village_claims::bed_head(world,head)!=Probe::Valid(head){return false;}
    let(dx,dz)=facing_offset(bed_facing(world.get_block(head)));
    let foot=head+IVec3::new(-dx,0,-dz);
    // Vaga real e espaço para o corpo, sem materializar chunk frio.
    [head,foot].into_iter().all(|p|(1..=2).all(|dy|{
        let q=p+IVec3::new(0,dy,0);world.is_resident(q)&&world.collision_boxes(q).is_empty()
    }))
}
fn active(world:&World,m:&Mob,player:Vec3)->bool{
    m.kind==MobKind::Villager&&m.villager.is_some()&&m.health.is_finite()&&m.health>0.&&
        world.is_resident(m.pos.block_pos())&&(m.pos-player).length()<80.
}
fn contact(world:&World,a:&Mob,b:&Mob)->bool{
    let delta=b.pos-a.pos;
    if delta.dot(delta)>CONTACT_SQ{return false;}
    let origin=a.pos+Vec3::new(0.,0.9,0.);
    crate::raycast::raycast_solid(world,origin,delta,delta.length()).is_none()
}
#[derive(Clone,Debug,Default)]
pub struct BreedReport{pub started:usize,pub rejected:usize,pub hearts:Vec<Vec3>,pub births:Vec<Vec3>,pub probes:usize,pub bed_searches:usize}
impl BreedState{
    pub fn life(&self,id:u64)->Life{self.records.get(&id).copied().unwrap_or_default()}
    fn set(&mut self,id:u64,value:Life){if value.empty(){self.records.remove(&id);}else{self.records.insert(id,value);}}
    pub fn cleanup(&mut self,mobs:&[Mob]){
        if self.records.is_empty()&&self.courts.is_empty(){return;}
        let live:HashSet<_>=mobs.iter().filter(|m|m.kind==MobKind::Villager&&m.health>0.).map(|m|m.id).collect();
        self.records.retain(|id,_|live.contains(id));
        self.courts.retain(|p|live.contains(&p.a)&&live.contains(&p.b));
    }
    pub fn sync_loaded(&self,mobs:&mut[Mob]){
        for m in mobs.iter_mut().filter(|m|m.kind==MobKind::Villager){m.villager_baby=self.life(m.id).age<0;}
    }
    fn ready(&self,farm:&FarmState,m:&Mob)->bool{
        if m.bell_alert_ticks>0{return false;}
        let life=self.life(m.id);
        life.age==0&&!m.is_juvenile()&&
            food_total(farm.inventories.get(&m.id),life.food)>=u32::from(FOOD_REQUIRED)
    }
    fn busy(&self,id:u64)->bool{self.courts.iter().any(|p|p.a==id||p.b==id)}
    fn duration(&mut self)->u16{
        // Mesmo intervalo inclusivo verificado, não tenta reproduzir
        // o fluxo aleatório global do Java.
        let mut x=self.rng.max(1);x^=x<<13;x^=x>>7;x^=x<<17;self.rng=x;
        COURTSHIP_MIN+(x%u64::from(COURTSHIP_SPAN))as u16
    }
    fn next_child_id(&mut self,mobs:&[Mob])->Option<u64>{
        // Namespace de série de nascimento com checagem de colisões.
        for _ in 0..64{
            let id=u64::MAX.checked_sub(self.serial)?;
            self.serial=self.serial.checked_add(1)?;
            if !mobs.iter().any(|m|m.id==id)&&!self.records.contains_key(&id){return Some(id);}
        }
        None
    }
    pub fn tick(&mut self,world:&World,mobs:&mut Vec<Mob>,farm:&mut FarmState,player:Vec3,is_day:bool)->BreedReport{
        let mut report=BreedReport::default();
        self.cleanup(mobs);
        // Idade e cooldown contam somente ticks ativos de 20 Hz.
        for m in mobs.iter_mut().filter(|m|m.kind==MobKind::Villager){
            m.villager_court_target=None;
            if !active(world,m,player){continue;}
            let mut life=self.life(m.id);
            if life.age<0{life.age+=1;}else if life.age>0{life.age-=1;}
            m.villager_baby=life.age<0;
            self.set(m.id,life);
        }
        // O cortejo existe só na bancada marcada; pausa ao cair em
        // chunk frio. Sem comida antes do instante de tentativa.
        let mut pending=std::mem::take(&mut self.courts);
        let mut budget=NavBudget::default();
        for mut pair in pending.drain(..){
            let Some(a)=mobs.iter().find(|m|m.id==pair.a).copied()else{continue;};
            let Some(b)=mobs.iter().find(|m|m.id==pair.b).copied()else{continue;};
            if !active(world,&a,player)||!active(world,&b,player){self.courts.push(pair);continue;}
            if !is_day||!self.ready(farm,&a)||!self.ready(farm,&b)||matches!(a.state,MobState::Sleep|MobState::Flee)||matches!(b.state,MobState::Sleep|MobState::Flee){continue;}
            pair.remaining=pair.remaining.saturating_sub(1);
            if pair.remaining>0{
                for m in mobs.iter_mut(){if m.id==a.id{m.villager_court_target=Some(b.pos);}
                    else if m.id==b.id{m.villager_court_target=Some(a.pos);}}
                self.courts.push(pair);continue;
            }
            if !contact(world,&a,&b){continue;}
            if report.bed_searches>0{self.courts.push(pair);continue;}
            report.bed_searches+=1;
            let bed=village_claims::vacant_bed_for_birth(world,mobs,a.pos,&mut budget);
            if matches!(bed,Plan::Deferred){self.courts.push(pair);continue;}
            // Transação de dois pais sem perda parcial. Java come antes
            // da tentativa de cama, inclusive quando a vaga não existe.
            let mut ai=farm.inventories.get(&a.id).cloned().unwrap_or_default();
            let mut bi=farm.inventories.get(&b.id).cloned().unwrap_or_default();
            let mut al=self.life(a.id);let mut bl=self.life(b.id);
            if !digest(&mut ai,&mut al.food)||!digest(&mut bi,&mut bl.food){continue;}
            if ai.is_empty(){farm.inventories.remove(&a.id);}else{farm.inventories.insert(a.id,ai);}
            if bi.is_empty(){farm.inventories.remove(&b.id);}else{farm.inventories.insert(b.id,bi);}
            self.set(a.id,al);self.set(b.id,bl);
            let Plan::Found(route)=bed else{report.rejected+=1;continue;};
            let Some(id)=self.next_child_id(mobs)else{report.rejected+=1;continue;};
            al.age=PARENT_COOLDOWN;bl.age=PARENT_COOLDOWN;self.set(a.id,al);self.set(b.id,bl);
            self.set(id,Life{age:-BABY_TICKS,food:0});
            let mut child=Mob::new(MobKind::Villager,a.pos,id);child.id=id;child.villager_baby=true;
            child.villager=Some(VillagerData::new(None,route.target,route.target,route.target,a.villager.unwrap().village_center));
            child.home_center=a.home_center; // mesmo registro de vila, leito próprio.
            mobs.push(child);report.births.push(a.pos);
        }
        if !is_day||mobs.is_empty(){return report;}
        // Candidatos ativos e já em contato. Seleção limitada por passo;
        // o cursor circular não monopoliza os IDs posteriores.
        let mut inspected=0;
        while self.courts.len()<MAX_PAIRS&&inspected<mobs.len()&&report.probes<MAX_PAIR_PROBES{
            let i=self.cursor%mobs.len();self.cursor=(i+1)%mobs.len();inspected+=1;
            let a=&mobs[i];
            if !active(world,a,player)||!self.ready(farm,a)||self.busy(a.id)||matches!(a.state,MobState::Sleep|MobState::Flee){continue;}
            for offset in 1..mobs.len(){
                let j=(i+offset)%mobs.len();
                if report.probes>=MAX_PAIR_PROBES{break;}
                report.probes+=1;let b=&mobs[j];
                if active(world,b,player)&&self.ready(farm,b)&&!self.busy(b.id)&&!matches!(b.state,MobState::Sleep|MobState::Flee)&&contact(world,a,b){
                    let duration=self.duration();let (aid,bid,apos,bpos)=(a.id,b.id,a.pos,b.pos);
                    self.courts.push(Court{a:aid,b:bid,remaining:duration});
                    mobs[i].villager_court_target=Some(bpos);mobs[j].villager_court_target=Some(apos);
                    report.hearts.extend([apos,bpos]);report.started+=1;break;
                }
            }
        }
        report
    }
}
