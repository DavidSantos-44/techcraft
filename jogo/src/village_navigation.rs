//! Caminho local de trabalho para aldeões. Não é chamado por frame:
//! a futura rotina guarda os passos até chegar ou o mundo mudar.
use std::collections::{HashMap,VecDeque};
use crate::{chunk::{ChunkPos,WORLD_HEIGHT},block::{door_info,is_fluid,gate_info},math::IVec3,world::World};

const CARDINAL: [(i32,i32);4]=[(0,-1),(1,0),(0,1),(-1,0)];
pub const WORK_SEARCH_LIMIT: usize = 320;

fn cell(p:IVec3,dx:i32,dy:i32,dz:i32)->IVec3{p+IVec3::new(dx,dy,dz)}

fn walkable(world:&World,p:IVec3)->bool {
    if !(0..WORLD_HEIGHT).contains(&p.y) || !world.contains_chunk(ChunkPos::from_world(p.x,p.z)) {return false;}
    let support=world.get_block(cell(p,0,-1,0));
    if is_fluid(support)||!world.registry.get(support).solid||
      !world.collision_boxes(cell(p,0,-1,0)).iter().any(|b|b.max.y<=p.y as f32+0.001) {return false;}
    for q in [p,cell(p,0,1,0)] {
        let id=world.get_block(q);
        if is_fluid(id) {return false;}
        if gate_info(id).is_some_and(|(open,_)|!open){return false;}
        if door_info(id).is_none() && world.registry.get(id).solid {return false;}
    }
    true
}

/// Rota de chegada local, nunca atravessa água/portão fechado nem
/// trata chunk ausente como ar. O chamador valida a estação real.
pub fn work_route(world:&World,start:IVec3,station:IVec3)->Option<Vec<IVec3>>{
    if !(0..WORLD_HEIGHT).contains(&station.y) || !world.contains_chunk(ChunkPos::from_world(station.x,station.z)){return None;}
    let start=[start,cell(start,0,1,0),cell(start,0,-1,0)].into_iter().find(|&p|walkable(world,p))?;
    let mut q=VecDeque::new();let mut parent=HashMap::new();
    q.push_back(start);parent.insert(start,start);
    let mut remaining=WORK_SEARCH_LIMIT;
    while let Some(p)=q.pop_front(){
      if remaining==0{break} remaining-=1;
      let dx=(station.x-p.x).abs();let dz=(station.z-p.z).abs();
      if dx+dz==1 && (p.y-station.y).abs()<=1 {
          let mut route=vec![p];let mut at=p;
          while at!=start {at=parent[&at];if at!=start{route.push(at);}}
          route.reverse();
          return Some(route);
      }
      for (dx,dz) in CARDINAL{
        for dy in [0,1,-1]{
          let n=cell(p,dx,dy,dz);
          if (n.x-start.x).abs()>16||(n.y-start.y).abs()>4||(n.z-start.z).abs()>16 {continue;}
          if parent.contains_key(&n) || !walkable(world,n) {continue;}
          parent.insert(n,p);q.push_back(n);
        }
      }
    }
    None
}

use crate::{math::Vec3,mobs::{Mob,MobState},village::{Poi,PoiKind,VillagePlan}};

#[derive(Default)]
pub struct VillageRuntime {
    routes:HashMap<u64,Route>,
    pub pois:Vec<(IVec3,Poi)>,
}
struct Route {station:IVec3,points:Vec<IVec3>,next:usize,retry:f32}

impl VillageRuntime {
    pub fn clear(&mut self) {self.routes.clear();self.pois.clear();}
    pub fn collect_plan(&mut self,plan:&VillagePlan) {
        self.pois.push((plan.center,Poi {
            kind:PoiKind::Meeting,pos:cell(plan.center,2,1,0),
        }));
        for a in &plan.areas {
            let front=if a.kind==PoiKind::Market{a.gate}
              else{cell(a.gate,(plan.center.x-a.center.x).signum(),0,0)};
            self.pois.push((plan.center,Poi{kind:a.kind,pos:front}));
        }
    }
    pub fn poi_for(&self,world:&World,center:IVec3,kind:PoiKind,from:Vec3)->Option<Poi>{
        self.pois.iter().filter(|(c,p)|*c==center&&p.kind==kind&&walkable(world,p.pos))
            .map(|(_,p)|*p).min_by(|a,b|
              (point(a.pos)-from).length().total_cmp(&(point(b.pos)-from).length()))
    }
    pub fn forget(&mut self,id:u64){self.routes.remove(&id);}
    pub fn prune(&mut self,mobs:&[Mob]){self.routes.retain(|id,_|mobs.iter().any(|m|m.id==*id));}
    pub fn work_wish(&mut self,mob:&mut Mob,world:&World,dt:f32,budget:&mut usize)->Option<Vec3>{
        let d=mob.villager?;
        let prof=d.profession?;
        let s=d.workstation;
        if !world.contains_chunk(ChunkPos::from_world(s.x,s.z))||world.get_block(s)!=prof.workstation() {
            self.forget(mob.id);
            return None;
        }
        let start=mob.pos.block_pos();
        if (start.x-s.x).abs()+(start.z-s.z).abs()>30 {return None;}
        let r=self.routes.entry(mob.id).or_insert(Route{station:s,points:Vec::new(),next:0,retry:0.});
        if r.station!=s {r.station=s;r.points.clear();r.next=0;r.retry=0.;}
        if let Some(next)=r.points.get(r.next) {
            let v=point(*next)-mob.pos;
            if v.x*v.x+v.z*v.z<0.22*0.22 && v.y.abs()<1.0 {
                r.next+=1;r.retry=3.0;
            }
        }
        r.retry=(r.retry-dt).max(0.);
        let nearby=(point(s)-mob.pos).length()<=1.45;
        if !nearby&&(r.next>=r.points.len()||!walkable(world,r.points[r.next])||r.retry==0.) {
            // No máximo um planejamento no passo; sem rota válida
            // aguarda em vez de dirigir o aldeão através da parede.
            if r.retry==0. || (!r.points.is_empty() && r.next>=r.points.len()) {
                if *budget>0 {
                    *budget-=1;
                    r.points=work_route(world,start,s).unwrap_or_default();r.next=0;r.retry=3.;
                }
            }
        }
        let go=r.points.get(r.next).filter(|&&p|walkable(world,p));
        let mut v=go.map_or(Vec3::ZERO,|&p|point(p)-mob.pos);v.y=0.;
        if let Some(d)=mob.villager.as_mut() {d.poi=None;d.poi_timer=0.;d.target=go.map(|&p|point(p));}
        mob.state=if nearby||go.is_some(){MobState::Work}else{MobState::Idle};
        Some(v.normalized())
    }
}
fn point(p:IVec3)->Vec3 {Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)}
