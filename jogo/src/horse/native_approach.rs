//! Bounded dry level-ground navigation for native courting horses.
//! The Java goal search range is eight, with a sixty-tick deadline;
//! this uses the engine's actual resident collision, not the Java
//! pathfinder. Slopes, fluid travel, and other movement goals are separate.
use super::*;
use std::collections::VecDeque;

const HALF_BODY:f32=1.396484375_f32*0.5;
const RADIUS:i32=10;
const SIDE:usize=(2*RADIUS+1) as usize;
const N:usize=SIDE*SIDE;
const RETRY:u8=10;
const MAX_EXPANDED:usize=192;
#[derive(Default)]
pub(super) struct Approach{target:Option<Vec3>,route:VecDeque<Vec3>,retry:u8}

fn walkable(w:&World,p:Vec3,active:&mut impl FnMut(Vec3)->bool)->bool{
    if !active(p)||vehicle::blocked(w,vehicle::body(p,HALF_BODY,1.6),true){return false;}
    // Do not count an unloaded neighbor as floor; require the center
    // support cell resident and geometrically below the feet.
    let foot=p-Vec3::new(0.,0.03,0.);
    if !w.is_resident(foot.block_pos())||crate::block::is_water(w.get_block(p.block_pos())){return false;}
    let support=vehicle::body(foot,0.15,0.03);
    w.collision_boxes(foot.block_pos()).into_iter().any(|b|b.intersects(support))
}
fn segment(w:&World,a:Vec3,b:Vec3,active:&mut impl FnMut(Vec3)->bool)->bool{
    let steps=((b-a).length()*8.).ceil().max(1.) as usize;
    (1..=steps).all(|i|walkable(w,a+(b-a)*(i as f32/steps as f32),active))
}
fn at_goal(w:&World,p:Vec3,target:Vec3)->bool{
    let d=target-p;let dist=d.length();
    dist>=1.5&&dist<2.9&&crate::raycast::raycast_collision(w,p+Vec3::new(0.,1.,0.),d,dist).is_none()
}
fn route(w:&World,start:Vec3,target:Vec3,active:&mut impl FnMut(Vec3)->bool)->Option<VecDeque<Vec3>>{
    if (target.y-start.y).abs()>0.05||!walkable(w,start,active){return None;}
    let index=|x:i32,z:i32|((z+RADIUS) as usize)*SIDE+(x+RADIUS) as usize;
    let origin=index(0,0);
    let mut parent=[usize::MAX;N];parent[origin]=origin;
    let mut queue=VecDeque::from([(0,0)]);
    let point=|x:i32,z:i32|start+Vec3::new(x as f32,0.,z as f32);
    let mut expanded=0;
    while let Some((x,z))=queue.pop_front(){
        if expanded==MAX_EXPANDED{return None;}expanded+=1;
        let prev=index(x,z);let p=point(x,z);
        if at_goal(w,p,target){
            let mut path=VecDeque::new();let mut k=prev;
            while k!=origin{
                path.push_front(point((k%SIDE)as i32-RADIUS,(k/SIDE)as i32-RADIUS));
                k=parent[k];
            }
            return Some(path);
        }
        // Stable directional order; a rejected segment may be reachable
        // from another edge, so mark only after the actual sweep passes.
        for (dx,dz) in [(1,0),(-1,0),(0,1),(0,-1)]{
            let xx=x+dx;let zz=z+dz;
            if xx.abs()>RADIUS||zz.abs()>RADIUS{continue;}
            let next=index(xx,zz);
            if parent[next]!=usize::MAX||!segment(w,p,point(xx,zz),active){continue;}
            parent[next]=prev;queue.push_back((xx,zz));
        }
    }
    None
}
impl Approach{
    pub(super) fn advance(&mut self,w:&World,start:Vec3,target:Vec3,speed:f64,active:&mut impl FnMut(Vec3)->bool,plans:&mut u8)->Option<Vec3>{
        if self.target!=Some(target){self.target=Some(target);self.route.clear();self.retry=0;}
        if self.route.is_empty(){
            if self.retry>0{self.retry-=1;return None;}
            if *plans==0{return None;}*plans-=1;
            match route(w,start,target,active){
                Some(path)=>self.route=path,
                None=>{self.retry=RETRY;return None;}
            }
        }
        let next=*self.route.front()?;
        let delta=next-start;let len=delta.length();
        // Use inherited movement attribute; no teleport, and never
        // advance past the waypoint. Full AI acceleration is not claimed.
        let step=(speed as f32).clamp(0.,0.3);
        let end=if len<=step{next}else{start+delta*(step/len)};
        if !segment(w,start,end,active){self.route.clear();self.retry=RETRY;return None;}
        if end==next{self.route.pop_front();}
        Some(end)
    }
}
