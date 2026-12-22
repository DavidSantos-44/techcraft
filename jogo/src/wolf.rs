//! First singleplayer wolf QA slice; natural spawning, combat and variants
//! deliberately not enabled before Java calibration.
use crate::{math::Vec3,mobs::Mob};
pub const CAP:usize=1024;
pub const WILD_HEALTH:f32=8.; // candidate, not measured against local Java
pub const TAMED_HEALTH:f32=40.; // Mojang Java 1.20.5 release
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum WolfUse{Ignored,Failed,Tamed,OrderedSit(bool)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct WolfRecord{
    pub id:u64,pub rng:u64,pub pos:Vec3,pub yaw:f32,pub health:f32,
    pub anger:f32,pub tamed:bool,pub sitting:bool,
}
pub fn valid(records:&[WolfRecord])->bool{
    if records.len()>CAP{return false;}
    let mut ids=std::collections::HashSet::new();
    records.iter().all(|r|r.id!=0&&r.rng!=0&&ids.insert(r.id)&&
        r.pos.x.abs()<30_000_000.&&r.pos.z.abs()<30_000_000.&&
        (0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&r.pos.y)&&r.yaw.is_finite()&&
        r.health.is_finite()&&r.health>0.&&r.health<=(if r.tamed{TAMED_HEALTH}else{WILD_HEALTH})&&
        r.anger.is_finite()&&(0.0..=20.).contains(&r.anger)&&(!r.tamed||r.anger==0.)&&(r.tamed||!r.sitting))
}
pub fn snapshot(mobs:&[Mob])->Vec<WolfRecord>{
    mobs.iter().filter_map(Mob::wolf_record).collect()
}
pub fn restore(mobs:&mut Vec<Mob>,records:&[WolfRecord])->bool{
    if !valid(records)||records.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(records.iter().copied().map(Mob::from_wolf_record));true
}
pub fn encode(records:&[WolfRecord])->Option<Vec<u8>>{
    if !valid(records){return None;}
    let mut rows=records.to_vec();rows.sort_unstable_by_key(|r|r.id);
    let mut out=Vec::with_capacity(6+rows.len()*41);out.extend_from_slice(b"WLF1");out.extend_from_slice(&(rows.len()as u16).to_le_bytes());
    for r in rows{
        for v in [r.id,r.rng]{out.extend_from_slice(&v.to_le_bytes());}
        for v in [r.pos.x,r.pos.y,r.pos.z,r.yaw,r.health,r.anger]{out.extend_from_slice(&v.to_le_bytes());}
        out.push(u8::from(r.tamed)|u8::from(r.sitting)<<1);
    }
    Some(out)
}
pub fn decode(data:&[u8])->Option<Vec<WolfRecord>>{
    if data.get(..4)!=Some(b"WLF1"){return None;}
    let n=u16::from_le_bytes(data.get(4..6)?.try_into().ok()?)as usize;
    if n>CAP||data.len()!=6+41*n{return None;}
    let mut out=Vec::with_capacity(n);let mut previous=0;
    for row in data[6..].chunks_exact(41){
        let id=u64::from_le_bytes(row[..8].try_into().ok()?);if id<=previous||row[40]&!3!=0{return None;}previous=id;
        let f=|i|f32::from_le_bytes(row[i..i+4].try_into().unwrap());
        out.push(WolfRecord{id,rng:u64::from_le_bytes(row[8..16].try_into().ok()?),
            pos:Vec3::new(f(16),f(20),f(24)),yaw:f(28),health:f(32),anger:f(36),
            tamed:row[40]&1!=0,sitting:row[40]&2!=0});
    }
    valid(&out).then_some(out)
}

// Local flat-ground navigation candidate. Java FollowOwnerGoal uses navigation;
// numeric thresholds and teleport eligibility still require the local Java oracle.
// Only plan for tamed wolves in active chunks, and never move a mob directly.
mod follow {
    use crate::{math::{Aabb,IVec3,Vec3},physics::aabb_collides,world::World};
    const RADIUS:i32=8;
    const SIDE:usize=(RADIUS*2+1)as usize;
    const N:usize=SIDE*SIDE;
    const CAP:usize=128;
    const CHECK_SECS:f32=0.5;
    #[derive(Clone,Debug,Default)]
    pub(crate) struct Route {
        pending:Vec<Vec3>,
        check:f32,
        target:Option<IVec3>,
    }
    fn body(p:Vec3,half:f32,height:f32)->Aabb{
        Aabb{min:Vec3::new(p.x-half,p.y,p.z-half),max:Vec3::new(p.x+half,p.y+height,p.z+half)}
    }
    fn walkable(world:&World,p:Vec3,half:f32,height:f32)->bool{
        let bb=body(p,half,height);
        world.is_resident(p.block_pos())&&world.is_resident(bb.min.block_pos())&&
            world.is_resident(bb.max.block_pos())&& !aabb_collides(world,bb)&&
            aabb_collides(world,body(p-Vec3::new(0.,0.1,0.),half,height))
    }
    fn direct(world:&World,a:Vec3,b:Vec3,half:f32,height:f32)->bool{
        let d=Vec3::new(b.x-a.x,0.,b.z-a.z);
        let steps=(d.length()*2.).ceil()as usize;
        if steps>RADIUS as usize*2{return false;}
        (1..=steps).all(|k|walkable(world,a+d*(k as f32/steps as f32),half,height))
    }
    fn plan(world:&World,from:Vec3,to:Vec3,half:f32,height:f32)->Vec<Vec3>{
        let origin=from.block_pos();
        let goal=to.block_pos();
        let gx=goal.x-origin.x+RADIUS;let gz=goal.z-origin.z+RADIUS;
        if !(0..SIDE as i32).contains(&gx)||!(0..SIDE as i32).contains(&gz){return Vec::new();}
        let center=|i:usize|Vec3::new(
            (origin.x+i as i32%SIDE as i32-RADIUS)as f32+0.5,
            from.y,(origin.z+i as i32/SIDE as i32-RADIUS)as f32+0.5);
        let start=(RADIUS as usize)*SIDE+RADIUS as usize;
        let end=gz as usize*SIDE+gx as usize;
        let mut prev=[usize::MAX;N];
        let mut distance=[usize::MAX;N];
        let heuristic=|v:usize| (v%SIDE).abs_diff(end%SIDE)+(v/SIDE).abs_diff(end/SIDE);
        let mut queue=std::collections::BinaryHeap::new();
        prev[start]=start;distance[start]=0;
        queue.push(std::cmp::Reverse((heuristic(start),0usize,start)));
        let mut expanded=0;
        while let Some(std::cmp::Reverse((_,g,v)))=queue.pop(){
            if g!=distance[v]{continue;}
            if expanded==CAP{break;}
            expanded+=1;
            if v==end{
                let mut path=vec![];let mut cur=end;
                while cur!=start{path.push(center(cur));cur=prev[cur];}
                return path;
            }
            let x=v%SIDE;let z=v/SIDE;
            for (nx,nz) in [(x as i32+1,z as i32),(x as i32-1,z as i32),(x as i32,z as i32+1),(x as i32,z as i32-1)]{
                if !(0..SIDE as i32).contains(&nx)||!(0..SIDE as i32).contains(&nz){continue;}
                let u=nz as usize*SIDE+nx as usize;
                if distance[u]<=g+1{continue;}
                let p=center(u);let before=if v==start{from}else{center(v)};
                if !walkable(world,p,half,height)||!direct(world,before,p,half,height){continue;}
                prev[u]=v;distance[u]=g+1;
                queue.push(std::cmp::Reverse((g+1+heuristic(u),g+1,u)));
            }
        }
        Vec::new()
    }
    impl Route {
        pub(crate) fn waypoint(&mut self,world:&World,from:Vec3,to:Vec3,half:f32,height:f32,dt:f32)->Vec3{
            // Flat sections only; uphill and downhill keep current physics.
            if (from.y-to.y).abs()>0.4 || (to-from).length()>RADIUS as f32 {
                *self=Self::default();return to;
            }
            self.check=(self.check-dt).max(0.);
            let target=to.block_pos();
            if self.check<=0. || self.target!=Some(target){
                self.check=CHECK_SECS;self.target=Some(target);
                self.pending=if direct(world,from,to,half,height){Vec::new()}
                    else{plan(world,from,to,half,height)};
            }
            while self.pending.last().is_some_and(|p|(*p-from).length()<0.22){self.pending.pop();}
            self.pending.last().copied().unwrap_or(to)
        }
    }
}
pub(crate) use follow::Route as FollowRoute;
