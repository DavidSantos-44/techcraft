//! Procura de rota residente para POIs. O pathfinder do End é uma
//! bancada específica do Player (1/4 de bloco); aqui reaproveitamos a
//! grade vertical de 1/4 e as mesmas AABBs/collision_boxes com o corpo
//! e degrau do aldeão. Sem teleporte: o motor de mobs segue waypoints
//! usando sua velocidade e colisão normais. Orçamento compartilhado
//! entre aquisições e navegação a cada passo, sem varrer o volume.
use std::{cmp::Reverse,collections::{BinaryHeap,HashMap}};
use crate::{block::{door_info,door_block,shape_boxes},math::{Aabb,IVec3,Vec3},mobs::{mob_def,MobKind},world::World};

pub const MAX_NODES_PER_TICK:u32=192;
pub const MAX_PROBES_PER_TICK:u32=4096;
const MAX_NODES_PER_ROUTE:u32=96;
const MAX_PROBES_PER_ROUTE:u32=2048;
const ROUTE_PREFIX:usize=10;
const MAX_POS_RADIUS:i32=48;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Purpose{Bed,Work,Pursuit}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
struct Node{x:i32,y4:i32,z:i32}
impl Node{
    fn from(pos:Vec3)->Self{let p=pos.block_pos();Self{x:p.x,y4:(pos.y*4.).round()as i32,z:p.z}}
    fn pos(self)->Vec3{Vec3::new(self.x as f32+0.5,self.y4 as f32*0.25,self.z as f32+0.5)}
    fn shifted(self,dx:i32,dy:i32,dz:i32)->Option<Self>{Some(Self{x:self.x.checked_add(dx)?,y4:self.y4.checked_add(dy)?,z:self.z.checked_add(dz)?})}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct RoutePrefix{
    pub target:IVec3,pub purpose:Purpose,
    next:Node,packed:u64,left:u8,
}
impl RoutePrefix{
    fn build(target:IVec3,purpose:Purpose,start:Node,path:&[Node])->Self{
        let mut packed=0u64;let mut prev=start;let mut left=0;
        for &n in path.iter().take(ROUTE_PREFIX){
            let dir=match(n.x-prev.x,n.z-prev.z){(1,0)=>0,(-1,0)=>1,(0,1)=>2,(0,-1)=>3,_=>unreachable!()};
            let dy=n.y4-prev.y4;debug_assert!((-4..=4).contains(&dy));
            packed|=((dir*9+dy+4)as u64)<<(usize::from(left)*6);left+=1;prev=n;
        }
        Self{target,purpose,next:start,packed,left}
    }
    fn advance(&mut self)->bool{
        if self.left==0{return false;}
        let code=(self.packed&63)as i32;self.packed>>=6;self.left-=1;
        let (dx,dz)=match code/9{0=>(1,0),1=>(-1,0),2=>(0,1),_=>(0,-1)};
        let Some(n)=self.next.shifted(dx,code%9-4,dz)else{return false;};
        self.next=n;true
    }
    pub fn waypoint(&self)->Vec3{self.next.pos()}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct NavBudget{pub nodes:u32,pub probes:u32}
impl Default for NavBudget{fn default()->Self{Self{nodes:0,probes:0}}}
impl NavBudget{
    fn node(&mut self)->bool{if self.nodes>=MAX_NODES_PER_TICK{false}else{self.nodes+=1;true}}
    fn probe(&mut self)->bool{if self.probes>=MAX_PROBES_PER_TICK{false}else{self.probes+=1;true}}
    pub fn exhausted(&self)->bool{self.nodes>=MAX_NODES_PER_TICK||self.probes>=MAX_PROBES_PER_TICK}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Plan{Found(RoutePrefix),NoPath,Deferred}

struct Walker<'a>{
    world:&'a World,budget:&'a mut NavBudget,probe_start:u32,
    cache:HashMap<IVec3,Vec<Aabb>>,limited:bool,purpose:Purpose,
}
impl Walker<'_>{
    fn clear(&mut self,pos:Vec3)->bool{
        if self.budget.probes-self.probe_start>=MAX_PROBES_PER_ROUTE||!self.budget.probe(){
            self.limited=true;return false;
        }
        let body=mob_def(if self.purpose==Purpose::Pursuit{MobKind::Witch}else{MobKind::Villager});
        let bb=Aabb{min:Vec3::new(pos.x-body.half_width,pos.y,pos.z-body.half_width),
            max:Vec3::new(pos.x+body.half_width,pos.y+body.height,pos.z+body.half_width)};
        let lo=bb.min.block_pos();let hi=(bb.max-Vec3::new(1e-4,1e-4,1e-4)).block_pos();
        for y in lo.y..=hi.y{for z in lo.z..=hi.z{for x in lo.x..=hi.x{
            let p=IVec3::new(x,y,z);
            if !self.world.is_resident(p){return false;}
            let w=self.world;let may_open=self.purpose!=Purpose::Pursuit;
            let shapes=self.cache.entry(p).or_insert_with(||{
                // A IA já abre portas no choque. Planeja pela forma
                // aberta apenas se as duas metades da porta existem.
                let id=w.get_block(p);
                if let Some((upper,false,facing))=door_info(id).filter(|_| may_open&&!crate::block::door_powered(id)){
                    let other=IVec3::new(x,y+if upper{-1}else{1},z);
                    if w.is_resident(other)&&door_info(w.get_block(other))==Some((!upper,false,facing)){
                        return shape_boxes(door_block(upper,true,facing)).into_iter().map(|(lo,hi)|{
                            let offset=Vec3::new(x as f32,y as f32,z as f32);
                            Aabb{min:offset+Vec3::new(lo[0],lo[1],lo[2]),max:offset+Vec3::new(hi[0],hi[1],hi[2])}
                        }).collect();
                    }
                }
                w.collision_boxes(p)
            });
            if shapes.iter().any(|b|bb.intersects(*b)){return false;}
        }}}
        true
    }
    fn ground(&mut self,n:Node)->bool{
        let p=n.pos();
        p.y>=0.25&&self.clear(p)&&!self.clear(p-Vec3::new(0.,0.25,0.))&&!self.limited
    }
    fn edge(&mut self,a:Node,b:Node)->bool{
        let pa=a.pos();let pb=b.pos();let y=pa.y.max(pb.y);
        // Subida/descida <=1 bloco, respeitando o step_height real.
        // Verifica passagem em quartos de bloco pela mesma AABB.
        for i in 0..=4{
            let f=i as f32*0.25;
            if !self.clear(Vec3::new(pa.x+(pb.x-pa.x)*f,y,pa.z+(pb.z-pa.z)*f)){return false;}
        }
        let low=if pa.y<pb.y{pa}else{pb};
        for i in 1..=((y-low.y)*4.).round()as i32{
            if !self.clear(Vec3::new(low.x,low.y+i as f32*0.25,low.z)){return false;}
        }
        true
    }
}
fn horizontal_sq(pos:Vec3,target:IVec3)->f32{
    (pos.x-(target.x as f32+0.5)).powi(2)+(pos.z-(target.z as f32+0.5)).powi(2)
}
/// Posição efetivamente próxima e sem parede entre corpo e POI.
pub fn at_access(world:&World,pos:Vec3,target:IVec3,purpose:Purpose)->bool{
    let h=horizontal_sq(pos,target);let dy=(pos.y-target.y as f32).abs();
    let (radius,dy_limit,hit_y)=match purpose{Purpose::Bed=>(1.4,0.75,0.35),Purpose::Work=>(1.8,1.02,0.5),Purpose::Pursuit=>(1.4,1.02,0.9)};
    if h+dy*dy>=radius*radius||dy>dy_limit||!world.is_resident(target)||!world.is_resident(pos.block_pos()){return false;}
    let eye=pos+Vec3::new(0.,0.9,0.);let end=Vec3::new(target.x as f32+0.5,target.y as f32+hit_y,target.z as f32+0.5);
    let ray=end-eye;
    match crate::raycast::raycast_solid(world,eye,ray,ray.length()+0.05){
        Some(hit)=>purpose!=Purpose::Pursuit&&(hit.block==target||(purpose==Purpose::Bed&&crate::village_claims::bed_head(world,hit.block)==crate::village_claims::Probe::Valid(target))),
        None=>purpose!=Purpose::Work,
    }
}
fn goal(world:&World,n:Node,targets:&[IVec3],purpose:Purpose)->Option<IVec3>{
    targets.iter().copied().find(|&p|at_access(world,n.pos(),p,purpose))
}
fn heuristic(n:Node,targets:&[IVec3])->u32{
    targets.iter().map(|p|{
        (i64::from(n.x)-i64::from(p.x)).abs().saturating_add((i64::from(n.z)-i64::from(p.z)).abs())
            .saturating_sub(1).max(0).saturating_mul(10).min(i64::from(u32::MAX)) as u32
    }).min().unwrap_or(0)
}
/// A* multi-alvo: o primeiro alcançável tem rota, não apenas distância.
/// Busca conservadora de 4 direções, +/−1 bloco; sem passagem por chunk
/// frio. O orçamento esgotado não prova que o alvo é impossível.
pub fn plan(world:&World,start:Vec3,targets:&[IVec3],purpose:Purpose,budget:&mut NavBudget)->Plan{
    if targets.is_empty(){return Plan::NoPath;}
    let node_start=budget.nodes;let probe_start=budget.probes;
    let mut walker=Walker{world,budget,probe_start,cache:HashMap::new(),limited:false,purpose};
    let raw=Node::from(start);
    let Some(from)=[0,1,-1,2,-2,3,-3].into_iter().filter_map(|dy|raw.shifted(0,dy,0)).find(|&n|walker.ground(n))else{
        return if walker.limited{Plan::Deferred}else{Plan::NoPath};
    };
    // A centralização inicial também percorre através das caixas, não
    // salta para o nó do grid caso esteja separado por uma parede.
    for i in 0..=4{
        let f=i as f32*0.25;let p=start+(from.pos()-start)*f;
        if !walker.clear(p){return if walker.limited{Plan::Deferred}else{Plan::NoPath};}
    }
    let mut known=HashMap::from([(from,(0u32,from))]);
    let mut open=BinaryHeap::from([Reverse((heuristic(from,targets),Reverse(0u32),from))]);
    while let Some(Reverse((_,Reverse(g),n)))=open.pop(){
        if known.get(&n).is_none_or(|&(d,_)|d!=g){continue;}
        if walker.budget.nodes-node_start>=MAX_NODES_PER_ROUTE||!walker.budget.node(){return Plan::Deferred;}
        if let Some(target)=goal(world,n,targets,purpose){
            let mut path=Vec::new();let mut cur=n;
            while cur!=from{path.push(cur);cur=known[&cur].1;}
            path.reverse();return Plan::Found(RoutePrefix::build(target,purpose,from,&path));
        }
        for (dx,dz) in [(1,0),(-1,0),(0,1),(0,-1)]{
            // Primeiro o mesmo nível. Só um piso realmente livre e
            // suportado por direção; rampas/lajes usam quartos de altura.
            for dy in [0,1,-1,2,-2,3,-3,4,-4]{
                let Some(next)=n.shifted(dx,dy,dz)else{continue;};
                if (i64::from(next.x)-i64::from(from.x)).abs()>i64::from(MAX_POS_RADIUS)
                    ||(i64::from(next.z)-i64::from(from.z)).abs()>i64::from(MAX_POS_RADIUS)
                    ||(i64::from(next.y4)-i64::from(from.y4)).abs()>i64::from(MAX_POS_RADIUS)*4{continue;}
                let cost=g+10+dy.unsigned_abs();
                if known.get(&next).is_some_and(|&(old,_)|old<=cost){break;}
                if !walker.ground(next)||!walker.edge(n,next){
                    if walker.limited{return Plan::Deferred;}continue;
                }
                known.insert(next,(cost,n));open.push(Reverse((cost+heuristic(next,targets),Reverse(cost),next)));
                break;
            }
        }
    }
    Plan::NoPath
}

/// Prefixo compacto (10 movimentos de 6 bits). Não guarda rota longa
/// em cada mob nem no save, e replaneja quando consome prefixo.
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Follow{Arrived,Move(Vec3),OpenDoor(IVec3),Wait}
pub fn follow(world:&World,pos:Vec3,target:IVec3,purpose:Purpose,route:&mut Option<RoutePrefix>,retry:&mut f32,dt:f32,budget:&mut NavBudget)->Follow{
    *retry=(*retry-dt.max(0.)).max(0.);
    if at_access(world,pos,target,purpose){*route=None;return Follow::Arrived;}
    if route.is_some_and(|r|r.target!=target||r.purpose!=purpose||(r.waypoint()-pos).length()>1.8){
        *route=None;*retry=0.;
    }
    if route.is_none(){
        if *retry>0.{return Follow::Wait;}
        match plan(world,pos,&[target],purpose,budget){
            Plan::Found(r)=>*route=Some(r),
            Plan::Deferred=>{*retry=0.25;return Follow::Wait;},
            Plan::NoPath=>{*retry=2.;return Follow::Wait;},
        }
    }
    let r=route.as_mut().unwrap();
    let waypoint=r.waypoint();
    if (Vec3::new(pos.x-waypoint.x,0.,pos.z-waypoint.z)).length()<0.24&&(pos.y-waypoint.y).abs()<0.40{
        if !r.advance(){*route=None;return Follow::Wait;}
    }
    let waypoint=r.waypoint();
    // Revalidate only the current waypoint, not the entire route.
    // Stops horizontal movement at a chunk that became cold.
    let probe_start=budget.probes;let mut walker=Walker{world,budget,probe_start,cache:HashMap::new(),limited:false,purpose};
    if !walker.ground(r.next){*route=None;*retry=0.25;return Follow::Wait;}
    // O painel fechado pode estar na borda distante da célula; o
    // detector genérico de choque olha adiante e pode ultrapassá-lo.
    // Solicita a abertura real antes de avançar na célula da porta.
    if purpose!=Purpose::Pursuit {for cell in [waypoint.block_pos(),pos.block_pos()] {
        for dy in [0,1] {
            let lower=cell+IVec3::new(0,dy,0);
            if let Some((false,false,facing))=door_info(world.get_block(lower)){
                let upper=lower+IVec3::new(0,1,0);
                if world.is_resident(lower)&&world.is_resident(upper)
                    &&door_info(world.get_block(upper))==Some((true,false,facing))
                    &&!crate::block::door_powered(world.get_block(lower)){
                    return Follow::OpenDoor(lower);
                }
            }
        }
    }
    }
    let horizontal=Vec3::new(waypoint.x-pos.x,0.,waypoint.z-pos.z);let d=horizontal.length();
    if d<=0.001 {Follow::Wait}else{Follow::Move(horizontal*(1./d)*(d/0.35).min(1.))}
}
