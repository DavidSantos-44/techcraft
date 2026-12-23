//! Transient flock goal for the isolated QA candidate. No spawn scheduler,
//! save footer, second locomotion solver or per-frame allocation.
//! Java: AbstractSchoolingFish + FollowFlockLeaderGoal (1.21.1).
use super::*;
const ACQUIRE: f32=8.;
pub(super) const FOLLOW_RANGE_SQUARED:f32=121.;
const PATH_EVALUATIONS:u8=5;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct SchoolMetrics{
    pub probes:u64,pub inspected:u64,pub attached:u64,pub detached:u64,pub path_refresh:u64,
    pub max_probe_checks:usize,
}
#[derive(Clone,Copy,Debug)]
struct Member{
    leader:Option<u32>,followers:u8,probe:u16,path_delay:u8,target:Option<Vec3>,
}
impl Member{
    fn new(id:u32,epoch:u64)->Self{
        Self{leader:None,followers:0,probe:wait(id,epoch),path_delay:0,target:None}
    }
}
fn wait(id:u32,epoch:u64)->u16{
    // Java reducedTickDelay(200 + nextInt(200) % 20), represented as
    // goal evaluations at the existing 10 Hz fish update cadence.
    let ticks=200+(mix(u64::from(id)^epoch.rotate_left(17)^0x8d2f_29c1)%20)as u16;
    ticks.div_ceil(2)
}
pub(super) fn capacity(species:FishSpecies)->Option<u8>{
    match species{FishSpecies::Cod|FishSpecies::Tropical=>Some(8),FishSpecies::Salmon=>Some(5),FishSpecies::Pufferfish=>None}
}
fn box_for(f:&Cod)->Aabb{
    let (half,height)=f.record.species.body_for(f.record.puff);vehicle::body(f.record.pos,half,height)
}
fn expanded(b:Aabb)->Aabb{
    let d=Vec3::new(ACQUIRE,ACQUIRE,ACQUIRE);
    Aabb{min:b.min-d,max:b.max+d}
}
#[derive(Default)]
pub(super) struct SchoolRuntime{
    index:HashMap<u32,usize>,
    members:HashMap<u32,Member>,
    pub metrics:SchoolMetrics,
}
impl SchoolRuntime{
    pub fn sync(&mut self,fish:&[Cod],epoch:u64){
        self.index.clear();
        for (i,f)in fish.iter().enumerate(){let id=f.record.id;if capacity(f.record.species).is_some(){
            self.index.insert(id,i);self.members.entry(id).or_insert_with(||Member::new(id,epoch));
        }}
        self.members.retain(|id,_|self.index.contains_key(id));
        // Mutation-only repair: no stale followers after capture, kill,
        // unload or a swap_remove. Restore clears the entire runtime.
        for member in self.members.values_mut(){
            member.followers=0;
            if member.leader.is_some_and(|id|!self.index.contains_key(&id)){
                member.leader=None;member.target=None;member.path_delay=0;
                self.metrics.detached=self.metrics.detached.saturating_add(1);
            }
        }
        for f in fish{
            if let Some(leader)=self.members.get(&f.record.id).and_then(|m|m.leader){
                if let Some(m)=self.members.get_mut(&leader){m.followers=m.followers.saturating_add(1);}
            }
        }
    }
    pub fn reset(&mut self,fish:&[Cod],epoch:u64){
        self.index.clear();self.members.clear();self.metrics=SchoolMetrics::default();self.sync(fish,epoch);
    }
    pub fn leader(&self,id:u32)->Option<u32>{self.members.get(&id)?.leader}
    pub fn size(&self,id:u32)->Option<u8>{self.members.get(&id).map(|m|m.followers+1)}
    pub fn target(&self,id:u32)->Option<Vec3>{self.members.get(&id)?.target}
    fn detach(&mut self,id:u32){
        let Some(member)=self.members.get_mut(&id)else{return;};
        let Some(leader)=member.leader.take()else{return;};
        member.target=None;member.path_delay=0;
        if let Some(m)=self.members.get_mut(&leader){m.followers=m.followers.saturating_sub(1);}
        self.metrics.detached=self.metrics.detached.saturating_add(1);
    }
    fn attach(&mut self,id:u32,leader:u32,max:u8)->bool{
        if id==leader{return false;}
        let Some(a)=self.members.get(&id)else{return false;};
        let Some(b)=self.members.get(&leader)else{return false;};
        // Conservative subset: refuse joining a second established group
        // as a follower, so no cyclic or nested graph is invented.
        if a.leader.is_some()||a.followers!=0||b.leader.is_some()||b.followers>=max-1{return false;}
        let a=self.members.get_mut(&id).unwrap();a.leader=Some(leader);a.path_delay=0;a.target=None;
        self.members.get_mut(&leader).unwrap().followers+=1;
        self.metrics.attached=self.metrics.attached.saturating_add(1);true
    }
    fn follow_target(&mut self,fish:&[Cod],i:usize,w:&World,_epoch:u64)->Option<Vec3>{
        let f=&fish[i];let id=f.record.id;let leader=self.leader(id)?;
        let live=self.index.get(&leader).and_then(|&i|fish.get(i)).filter(|l|{
            l.record.id==leader&&l.record.health>0&&l.record.species==f.record.species
                &&w.is_resident(l.record.pos.block_pos())
                &&(l.record.pos-f.record.pos).dot(l.record.pos-f.record.pos)<=FOLLOW_RANGE_SQUARED
        });
        let Some(l)=live else{self.detach(id);return None;};
        let member=self.members.get_mut(&id).unwrap();
        if member.target.is_none()||member.path_delay<=1{
            member.target=Some(l.record.pos);member.path_delay=PATH_EVALUATIONS;
            self.metrics.path_refresh=self.metrics.path_refresh.saturating_add(1);
        }else{member.path_delay-=1;}
        member.target
    }
    /// One existing fish movement-budget slot. Acquisition visits at most
    /// two bounded scans of the current live vector, only when delay expires.
    pub fn update(&mut self,fish:&[Cod],i:usize,w:&World,epoch:u64)->Option<Vec3>{
        let f=&fish[i];let id=f.record.id;let max=capacity(f.record.species)?;
        let member=*self.members.get(&id)?;
        if member.leader.is_some(){return self.follow_target(fish,i,w,epoch);}
        if member.followers>0{return None;}
        if member.probe>0{
            self.members.get_mut(&id).unwrap().probe-=1;return None;
        }
        self.members.get_mut(&id).unwrap().probe=wait(id,epoch);
        self.metrics.probes=self.metrics.probes.saturating_add(1);
        let vicinity=expanded(box_for(f));
        let eligible=|other:&Cod|{
            other.record.health>0&&other.record.species==f.record.species
                &&vicinity.intersects(box_for(other))&&w.is_resident(other.record.pos.block_pos())
        };
        let mut checks=0usize;
        let mut leader=id;
        // Prefer a nearby established school that is not full.
        for other in fish{
            checks+=1;
            if eligible(other)&&self.members.get(&other.record.id).is_some_and(|m|m.leader.is_none()&&m.followers>0&&m.followers<max-1){
                leader=other.record.id;break;
            }
        }
        let room=max-1-self.members[&leader].followers;
        let mut considered=0;
        for other in fish{
            if considered>=room{break;}
            checks+=1;
            if !eligible(other)||!self.members.get(&other.record.id).is_some_and(|m|m.leader.is_none()&&m.followers==0){continue;}
            // Java limits the candidate stream before removing self; use
            // this vector's stable encounter order, not Java RNG ordering.
            considered+=1;
            self.attach(other.record.id,leader,max);
        }
        self.metrics.inspected=self.metrics.inspected.saturating_add(checks as u64);
        self.metrics.max_probe_checks=self.metrics.max_probe_checks.max(checks);
        self.follow_target(fish,i,w,epoch)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{STONE,WATER},tropical_fish::TropicalVariant};
    fn water()->World{
        let mut w=World::new(32);
        for x in 2..=20{for z in 2..=20{
            w.set_block_quiet(IVec3::new(x,79,z),STONE);
            for y in 80..=82{w.set_block_quiet(IVec3::new(x,y,z),WATER);}
        }}w
    }
    fn record(id:u32,species:FishSpecies,p:Vec3)->CodRecord{
        CodRecord{species,puff:PuffState::Small,tropical:(species==FishSpecies::Tropical).then_some(TropicalVariant::default()),id,pos:p,yaw:0.,health:3,name:None}
    }
    fn row(id:u32,species:FishSpecies,p:Vec3)->Cod{
        Cod{record:record(id,species,p),home:None,heading:mix(u64::from(id)),dry_steps:0,puff_clock:PuffClock::default()}
    }
    #[test]
    fn school_java_caps_delay_class_and_bounded_probes(){
        assert_eq!(capacity(FishSpecies::Cod),Some(8));assert_eq!(capacity(FishSpecies::Salmon),Some(5));
        assert_eq!(capacity(FishSpecies::Tropical),Some(8));assert_eq!(capacity(FishSpecies::Pufferfish),None);
        for id in 1..=4096{assert!((100..=110).contains(&wait(id,0)));}
        let w=water();
        let mut fish=Vec::new();let mut id=0;
        for (species,n) in [(FishSpecies::Cod,11),(FishSpecies::Salmon,8),(FishSpecies::Tropical,11),(FishSpecies::Pufferfish,4)]{
            for j in 0..n{id+=1;fish.push(row(id,species,Vec3::new(8.5+(j%4)as f32,80.3,8.5+(j/4)as f32)));}
        }
        let mut s=SchoolRuntime::default();s.reset(&fish,0);
        for epoch in 1..=100{for i in 0..fish.len(){assert!(s.update(&fish,i,&w,epoch).is_none());}}
        assert_eq!(s.metrics.probes,0);
        for epoch in 101..=240{for i in 0..fish.len(){s.update(&fish,i,&w,epoch);}}
        let mut maxima=[0u8;4];let mut followers=[0u8;4];
        for f in &fish{
            let species=f.record.species;let id=f.record.id;
            if let Some(max)=capacity(species){
                let size=s.size(id).unwrap();assert!(size<=max);maxima[species as usize]=maxima[species as usize].max(size);
                if let Some(leader)=s.leader(id){
                    let lead=&fish[s.index[&leader]];
                    assert_eq!(lead.record.species,species);assert_ne!(leader,id);assert_eq!(s.leader(leader),None);
                    assert_eq!(s.size(id),Some(1));followers[species as usize]+=1;
                }
            }else{assert_eq!(s.size(id),None);}
        }
        assert_eq!(maxima,[8,5,0,8]);assert!(followers[0]>0&&followers[1]>0&&followers[3]>0);
        assert!(s.metrics.probes>0&&s.metrics.max_probe_checks<=fish.len()*2);
        println!("SCHOOL_CAPS_OK cod=8 salmon=5 tropical=8 puffer_excluded=4 delay=100_110 class=3 max_checks={}",s.metrics.max_probe_checks);
    }
    #[test]
    fn school_exact_range_repath_deletion_and_transient_archive(){
        let w=water();
        let mut fish=vec![row(1,FishSpecies::Cod,Vec3::new(15.5,80.3,8.5)),row(2,FishSpecies::Cod,Vec3::new(4.5,80.3,8.5))];
        let mut s=SchoolRuntime::default();s.reset(&fish,0);assert!(s.attach(2,1,8));
        assert_eq!(s.follow_target(&fish,1,&w,1),Some(fish[0].record.pos));assert_eq!(s.size(1),Some(2));
        let first=fish[0].record.pos;
        fish[0].record.pos.x-=0.25;
        for epoch in [2,30,90,150]{assert_eq!(s.follow_target(&fish,1,&w,epoch),Some(first));}
        assert_eq!(s.follow_target(&fish,1,&w,151),Some(fish[0].record.pos));assert_eq!(s.metrics.path_refresh,2);
        fish[0].record.pos.x=15.51;assert_eq!(s.follow_target(&fish,1,&w,152),None);
        assert_eq!(s.leader(2),None);assert_eq!(s.size(1),Some(1));assert_eq!(s.metrics.detached,1);
        fish[0].record.pos.x=12.5;assert!(s.attach(2,1,8));fish.swap_remove(0);s.sync(&fish,153);
        assert_eq!(s.leader(2),None);assert_eq!(s.metrics.detached,2);
        // Static record identity independent of transient school graph.
        let rows=[record(1,FishSpecies::Cod,Vec3::new(8.5,80.3,8.5)),record(2,FishSpecies::Cod,Vec3::new(10.5,80.3,8.5))];
        let mut f=CodFleet::default();assert!(f.restore(&rows));let mut world=water();assert!(world.set_cod_records(&f.archive()));
        let bytes=crate::save::world_to_bytes(&world);f.set_schooling_qa(true);
        assert!(f.school.as_mut().unwrap().attach(2,1,8));assert_eq!(f.school_leader_qa(2),Some(1));
        assert!(world.set_cod_records(&f.archive()));assert_eq!(crate::save::world_to_bytes(&world),bytes);
        let g=crate::save::game_from_bytes(&bytes).unwrap();assert!(f.restore(g.world.cod_records()));
        assert_eq!(f.school_leader_qa(2),None);assert_eq!(f.school_size_qa(1),Some(1));assert_eq!(f.archive(),rows);
        assert!(f.school.as_mut().unwrap().attach(2,1,8));assert!(f.hurt(1,3).is_some());assert_eq!(f.school_leader_qa(2),None);
        println!("SCHOOL_RANGE_SAVE_OK range=11 boundary_out=1 refresh=5 detached=3 save=byte_exact restore=unlinked");
    }
    #[test]
    fn school_follower_uses_existing_movement_budget_and_refuses_wall(){
        let mut w=water();
        for y in 80..=82{for z in 2..=20{w.set_block_quiet(IVec3::new(8,y,z),STONE);}}
        let rows=[record(1,FishSpecies::Cod,Vec3::new(10.5,80.3,8.5)),record(2,FishSpecies::Cod,Vec3::new(7.5,80.3,8.5))];
        let mut f=CodFleet::default();assert!(f.restore(&rows));f.set_schooling_qa(true);assert!(f.school.as_mut().unwrap().attach(2,1,8));
        let mut prior=rows[1].pos;let mut max_step=0f32;
        for _ in 0..40{
            f.tick(&w,Vec3::new(8.,80.,8.),0.1);
            let p=f.records().find(|r|r.id==2).unwrap().pos;
            max_step=max_step.max((p-prior).length());assert!(p.x<8.-HALF+1e-4);
            assert!(submerged(&w,p));prior=p;
        }
        assert!(max_step<=0.09001);
        // Non-QA path never allocates the school and stays on original solver.
        let mut legacy=CodFleet::default();assert!(legacy.restore(&rows));assert!(legacy.school_metrics_qa().is_none());
        println!("SCHOOL_WALL_OK frames=40 max_step={max_step:.6} cross=0 teleport=0 off_alloc=0");
    }
}
