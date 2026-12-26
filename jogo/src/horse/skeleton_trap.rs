//! Selected native skeleton trap group contract. Java 1.21.1 facts from
//! source 52021959033, 52022557164: trapTime++ >= 18000, nearby alive
//! non-spectator <10, source lightning visual-only, four skeleton riders
//! including original horse. No weather scheduler, equipment enchant
//! execution, passenger AI or save profile in this layer.
use super::*;
#[cfg(feature="qa-skeleton-trap-profile")] use crate::mobs::MobState;
use crate::{equine_cargo::{Species,Variant},horse_breeding::{self as life,Archive,Record,Life,Attributes,Phenotype},mobs::{Mob,MobKind}};
pub(crate) const EXPIRY:u32=18_000;
pub(crate) const RIDER_Y:f32=1.31875;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct PlayerObservation{pub pos:Vec3,pub alive:bool,pub spectator:bool}
impl PlayerObservation{
    pub(crate) fn near(self,p:Vec3)->bool{
        self.alive&&!self.spectator&&vehicle::finite(self.pos)&&vehicle::finite(p)&&(self.pos-p).dot(self.pos-p)<100.
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum TrapTick{Idle,Remote,Waiting,Triggered,Expired,ClockGap,Refused}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct TrapClock{pub horse:HorseId,elapsed:u32,last:u64,armed:bool}
impl TrapClock{
    pub(crate) fn new(horse:HorseId,tick:u64)->Option<Self>{(horse!=0).then_some(Self{horse,elapsed:0,last:tick,armed:true})}
    pub(crate) fn cold(horse:HorseId,elapsed:u32,tick:u64)->Option<Self>{(horse!=0&&elapsed<=EXPIRY).then_some(Self{horse,elapsed,last:tick,armed:true})}
    pub(crate) fn elapsed(self)->u32{self.elapsed}
    pub(crate) fn armed(self)->bool{self.armed}
    pub(crate) fn complete(&mut self,tick:u64,active:bool,near:bool,commit:impl FnOnce()->bool)->TrapTick{
        if self.last.checked_add(1)!=Some(tick){return TrapTick::ClockGap}
        self.last=tick;
        if !self.armed{return TrapTick::Idle}
        if !active{return TrapTick::Remote}
        if near&&commit(){self.armed=false;return TrapTick::Triggered}
        // Post-increment source comparison: 18000 completed active ticks
        // remain armed; the following untriggered active tick discards.
        let prior=self.elapsed;self.elapsed+=1;
        if prior>=EXPIRY{self.armed=false;TrapTick::Expired}else if near{TrapTick::Refused}else{TrapTick::Waiting}
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct RiderLink{pub horse:HorseId,pub skeleton:u64,pub invulnerable_ticks:u16,pub origin:Vec3}
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct TrapReceipt{pub original:HorseId,pub riders:[RiderLink;4],pub lightning_visual_only:bool}
impl HorseFleet{
    /// Real native trap body, not a parallel horse simulation.
    pub(crate) fn arm_selected_skeleton_trap(&mut self,id:HorseId,pos:Vec3,record:Record,tick:u64)->Option<TrapClock>{
        if record.id!=id||record.life!=Life::default()||record.attributes.health!=15.||record.attributes.movement_speed!=0.20000000298023224||self.rows.len()>=CAP||self.rows.iter().any(|h|h.id==id){return None}
        let b=HorseRecord{id,pos,yaw:0.,temper:0,tamed:false,saddled:false,health:15.,armor:None};
        let check=Archive{records:vec![record],phase:0.};if !validate_records(&[b])||!check.valid(&[b]){return None}
        let trap=TrapClock::new(id,tick)?;let variant=Variant::bind(&b,Species::Skeleton).ok()?;
        self.rows.try_reserve(1).ok()?;
        let archive=self.native_life.get_or_insert_with(||Archive{records:Vec::new(),phase:0.});
        if archive.records.try_reserve(1).is_err(){if archive.records.is_empty(){self.native_life=None;}return None}
        let index=archive.records.binary_search_by_key(&id,|r|r.id).err()?;
        self.rows.push(b);archive.records.insert(index,record);self.equine_variants.insert(id,variant);Some(trap)
    }
    /// Selected group admission. Vanilla creates all four at the trap
    /// origin and visually strikes lightning. The actual native bodies
    /// and links are committed together, avoiding partial engine CAP.
    pub(crate) fn commit_selected_skeleton_trap(&mut self,id:HorseId,w:&World,mobs:&mut Vec<Mob>,mob_capacity:usize,mut unit:impl FnMut()->f64)->Option<TrapReceipt>{
        let original=self.rows.iter().find(|b|b.id==id).copied()?;
        if original.health<=0.||original.tamed||self.ridden==Some(id)||self.equine(id)?.species()!=Species::Skeleton||self.native_record(id).is_none()
            ||self.rows.len().checked_add(3)?>CAP||mobs.len().checked_add(4)?>mob_capacity{return None}
        let pos=original.pos;
        let body=vehicle::body(pos,1.396484375_f32*0.5,1.6);
        let riding=pos+Vec3::new(0.,RIDER_Y,0.);
        if !w.is_resident(pos.block_pos())||vehicle::blocked(w,body,true)||vehicle::blocked(w,vehicle::body(riding,0.30,1.8),true){return None}
        let max_h=self.rows.iter().map(|b|b.id).max()?;
        // Mob::new masks the upper bit and forces the lower bit to one.
        // Allocate in its actual native identity domain, not sequential
        // raw seeds (which would alias 2 and 3, 4 and 5).
        const MAX_NATIVE:u64=u64::MAX>>1;
        let max_m=mobs.iter().filter(|m|m.id<=MAX_NATIVE).map(|m|m.id).max().unwrap_or(0);
        let last_h=max_h.checked_add(3)?;
        let mut next=max_m.checked_add(1)?|1;
        let mut rider_ids=[0u64;4];
        for slot in &mut rider_ids{
            loop{
                if next>MAX_NATIVE{return None;}
                let reserved=self.rows.iter().any(|h|u64::from(h.id)==next)||(next>u64::from(max_h)&&next<=u64::from(last_h));
                if !reserved{*slot=next;next=next.checked_add(2)?;break;}
                next=next.checked_add(2)?;
            }
        }
        let mut additions=Vec::with_capacity(3);let mut life_rows=Vec::with_capacity(3);let mut variants=Vec::with_capacity(3);
        let mut new_mobs=Vec::with_capacity(4);
        let mut links=[RiderLink{horse:id,skeleton:0,invulnerable_ticks:60,origin:riding};4];
        for i in 0..4usize{
            let horse=if i==0{id}else{max_h+i as u32};let rider=rider_ids[i];
            if i>0{
                let attributes=Attributes{health:15.,jump_strength:life::generate_jump(&mut unit)?,movement_speed:0.20000000298023224};
                let row=HorseRecord{id:horse,pos,yaw:original.yaw,temper:0,tamed:true,saddled:false,health:15.,armor:None};
                let record=Record{id:horse,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes};
                if !(Archive{records:vec![record],phase:0.}).valid(&[row]){return None}
                variants.push(Variant::bind(&row,Species::Skeleton).ok()?);additions.push(row);life_rows.push(record);
            }
            new_mobs.push(Mob::new(MobKind::Skeleton,riding,rider));
            links[i]=RiderLink{horse,skeleton:rider,invulnerable_ticks:60,origin:riding};
        }
        self.rows.try_reserve(3).ok()?;mobs.try_reserve(4).ok()?;
        let s=self.native_life.as_mut()?;s.records.try_reserve(3).ok()?;
        let original=self.rows.iter_mut().find(|b|b.id==id)?;original.tamed=true;
        self.rows.extend(additions);s.records.extend(life_rows);
        for variant in variants{self.equine_variants.insert(variant.id(),variant);}
        #[cfg(feature="qa-skeleton-trap-links")]
        for (i,link) in links.iter().enumerate(){new_mobs[i].trap_rider=true;new_mobs[i].trap_mount=Some(link.horse);self.trap_mounts.insert(link.horse,link.skeleton);}
        mobs.extend(new_mobs);
        Some(TrapReceipt{original:id,riders:links,lightning_visual_only:true})
    }
    #[cfg(feature="qa-skeleton-trap-links")]
    pub(crate) fn sync_selected_skeleton_mounts(&mut self,mobs:&mut [Mob]){
        let rows=&self.rows;
        self.trap_mounts.retain(|id,rider|{
            let Some(m)=mobs.iter_mut().find(|m|m.id==*rider&&m.trap_rider&&m.trap_mount==Some(*id))else{return false};
            let horse=rows.iter().find(|h|h.id==*id&&h.health>0.);
            if let Some(h)=horse.filter(|_|m.health>0.){m.pos=h.pos+Vec3::new(0.,RIDER_Y,0.);m.vel=Vec3::ZERO;true}else{m.trap_mount=None;false}
        });
    }
    /// Source discard emits no loot. Retain the native dead ID tombstone
    /// and remove life/cargo so it cannot resurrect or drop twice.
    pub(crate) fn discard_expired_skeleton_trap(&mut self,id:HorseId,reg:&ItemRegistry)->bool{
        let Some(b)=self.rows.iter().find(|b|b.id==id)else{return false};
        if b.tamed||b.health<=0.||self.ridden==Some(id)||self.equine(id).is_none_or(|v|v.species()!=Species::Skeleton||v.slots().is_some()){return false}
        if self.hurt(id,100.,true).is_none(){return false}
        self.collect_equine_dead_cargo(id,reg).is_ok_and(|items|items.is_empty())
    }
}

#[cfg(feature="qa-skeleton-trap-profile")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct ArmedRecord{pub horse:HorseId,pub elapsed:u32,pub last:u64}
#[cfg(feature="qa-skeleton-trap-profile")]
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct TrapRiderRecord{
    pub body:crate::cave_spider::Record,pub mount:Option<HorseId>,pub state:MobState,pub aggro:f32,pub shoot:f32,
}
#[cfg(feature="qa-skeleton-trap-profile")]
#[derive(Clone,Debug,Default,PartialEq)]
pub(crate) struct TrapArchive{pub armed:Vec<ArmedRecord>,pub riders:Vec<TrapRiderRecord>}
#[cfg(feature="qa-skeleton-trap-profile")]
impl TrapArchive{
    pub(crate) fn is_empty(&self)->bool{self.armed.is_empty()&&self.riders.is_empty()}
    pub(crate) fn valid(&self,bodies:&[HorseRecord],equines:&[crate::equine_cargo::Record])->bool{
        if self.armed.len()>CAP||self.riders.len()>256
            ||self.armed.windows(2).any(|p|p[0].horse>=p[1].horse)
            ||self.riders.windows(2).any(|p|p[0].body.id>=p[1].body.id){return false}
        let lookup=|id:HorseId,tamed:bool|bodies.iter().find(|b|b.id==id&&b.health>0.&&b.tamed==tamed)
            .filter(|_|equines.iter().any(|v|v.id==id&&v.species==Species::Skeleton&&v.cargo.is_none()));
        let mut occupied=std::collections::HashSet::new();
        for a in &self.armed{
            if a.horse==0||a.elapsed>EXPIRY||lookup(a.horse,false).is_none_or(|h|h.saddled)
                ||!occupied.insert(a.horse){return false}
        }
        let body_rows:Vec<_>=self.riders.iter().map(|r|r.body).collect();
        if !crate::cave_spider::valid_for(&body_rows,20.){return false}
        for r in &self.riders{
            if r.body.id&1!=1||r.body.id>(u64::MAX>>1)||bodies.iter().any(|h|u64::from(h.id)==r.body.id)
                ||!r.aggro.is_finite()||r.aggro<0.||!r.shoot.is_finite()||r.shoot<0.{return false}
            if let Some(id)=r.mount{
                let Some(h)=lookup(id,true)else{return false};
                let pos=h.pos+Vec3::new(0.,RIDER_Y,0.);
                if !occupied.insert(id)||r.body.floats[..3]!=[pos.x,pos.y,pos.z]||r.body.floats[3..6]!=[0.,0.,0.]{return false}
            }
        }
        true
    }
}
#[cfg(feature="qa-skeleton-trap-profile")]
impl HorseFleet{
    pub(crate) fn skeleton_trap_archive(&self,clocks:&[TrapClock],mobs:&[Mob],reg:&ItemRegistry)->Option<TrapArchive>{
        let mut armed=clocks.iter().filter(|c|c.armed).map(|c|ArmedRecord{horse:c.horse,elapsed:c.elapsed,last:c.last}).collect::<Vec<_>>();
        armed.sort_unstable_by_key(|r|r.horse);
        let mut riders=Vec::new();
        let mut seen=std::collections::HashSet::new();
        let mut live_links=std::collections::BTreeMap::new();
        for m in mobs{
            if !seen.insert(m.id){return None}
            if !m.trap_rider{if m.trap_mount.is_some(){return None}continue;}
            if m.kind!=MobKind::Skeleton||m.health<=0.{return None}
            #[cfg(feature="qa-contact-hostile-archive")] if m.contact_hostile_archive_marked(){return None}
            if let Some(id)=m.trap_mount{if live_links.insert(id,m.id).is_some(){return None}}
            riders.push(TrapRiderRecord{body:m.registro_corpo(),mount:m.trap_mount,state:m.state,aggro:m.aggro_timer,shoot:m.shoot_cooldown});
        }
        if live_links!=self.trap_mounts{return None}
        riders.sort_unstable_by_key(|r|r.body.id);
        let a=TrapArchive{armed,riders};let v=self.equine_archive(reg).ok()?;
        a.valid(self.records(),&v).then_some(a)
    }
    pub(crate) fn restore_skeleton_trap_archive(&mut self,mobs:&mut Vec<Mob>,a:&TrapArchive,reg:&ItemRegistry)->Option<Vec<TrapClock>>{
        if !self.trap_mounts.is_empty()||mobs.iter().any(|m|m.trap_rider||m.trap_mount.is_some())||self.ridden.is_some(){return None}
        let v=self.equine_archive(reg).ok()?;
        if !a.valid(self.records(),&v)||a.riders.iter().any(|r|mobs.iter().any(|m|m.id==r.body.id)){return None}
        mobs.try_reserve(a.riders.len()).ok()?;
        let clocks=a.armed.iter().map(|a|TrapClock::cold(a.horse,a.elapsed,a.last)).collect::<Option<Vec<_>>>()?;
        for r in &a.riders{
            let mut m=Mob::de_registro_corpo(MobKind::Skeleton,r.body);
            m.trap_rider=true;m.trap_mount=r.mount;m.state=r.state;m.aggro_timer=r.aggro;m.shoot_cooldown=r.shoot;
            if let Some(id)=r.mount{self.trap_mounts.insert(id,m.id);}
            mobs.push(m);
        }
        Some(clocks)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn rec(id:HorseId)->Record{Record{id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}}}
    #[test]fn skeleton_trap_exact_lifetime_and_nearby(){
        let mut c=TrapClock::new(1,0).unwrap();
        for t in 1..=EXPIRY as u64{assert_eq!(c.complete(t,true,false,||panic!("no near player")),TrapTick::Waiting);}
        assert!(c.armed());assert_eq!(c.elapsed(),EXPIRY);
        let mut cold=TrapClock::cold(1,c.elapsed(),EXPIRY as u64).unwrap();
        assert_eq!(cold.complete(EXPIRY as u64+2,true,false,||panic!()),TrapTick::ClockGap);
        assert_eq!(cold.complete(EXPIRY as u64+1,false,true,||panic!("remote")),TrapTick::Remote);
        assert_eq!(cold.elapsed(),EXPIRY);assert_eq!(cold.complete(EXPIRY as u64+2,true,false,||panic!()),TrapTick::Expired);assert!(!cold.armed());
        let p=Vec3::ZERO;
        assert!(PlayerObservation{pos:Vec3::new(9.999,0.,0.),alive:true,spectator:false}.near(p));
        assert!(!PlayerObservation{pos:Vec3::new(10.,0.,0.),alive:true,spectator:false}.near(p));
        assert!(!PlayerObservation{pos:p,alive:false,spectator:false}.near(p));assert!(!PlayerObservation{pos:p,alive:true,spectator:true}.near(p));
        println!("SKELETON_TRAP_CLOCK_OK active18000=1 next_expiry=1 remote_frozen=1 strict10=1 alive_nonspectator=1 no_replay=1");
    }
    #[test]fn skeleton_trap_native_identity_collision_and_exhaustion(){
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..12{for z in 5..12{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let mut f=HorseFleet::new(11);f.arm_selected_skeleton_trap(81,p,rec(81),0).unwrap();
        let mut mobs=vec![Mob::new(MobKind::Skeleton,p,9),Mob::new(MobKind::Skeleton,p,u64::MAX>>1)];
        assert!(f.commit_selected_skeleton_trap(81,&w,&mut mobs,6,||0.5).is_none());
        assert_eq!(f.records().len(),1);assert!(!f.records()[0].tamed);assert_eq!(mobs.len(),2);
        mobs.pop();let receipt=f.commit_selected_skeleton_trap(81,&w,&mut mobs,5,||0.5).unwrap();
        let expected=[11,13,15,17];
        for (i,r) in receipt.riders.iter().enumerate(){assert_eq!(r.skeleton,expected[i]);assert_eq!(mobs[i+1].id,expected[i]);}
        assert_eq!(mobs.iter().map(|m|m.id).collect::<std::collections::BTreeSet<_>>().len(),5);
        println!("SKELETON_TRAP_NATIVE_ID_OK unique=5 overflow_atomic=1 receipt_matches_body=1");
    }
    #[test]fn skeleton_trap_actual_four_native_mounts_and_skeletons(){
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..12{for z in 5..12{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let mut f=HorseFleet::new(11);let mut clock=f.arm_selected_skeleton_trap(81,p,rec(81),0).unwrap();let mut mobs=Vec::new();
        assert_eq!(clock.complete(1,true,true,||f.commit_selected_skeleton_trap(81,&w,&mut mobs,3,||0.5).is_some()),TrapTick::Refused);
        assert_eq!(f.records().len(),1);assert!(mobs.is_empty());assert!(clock.armed());assert!(!f.records()[0].tamed);
        let mut receipt=None;assert_eq!(clock.complete(2,true,true,||{receipt=f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5);receipt.is_some()}),TrapTick::Triggered);
        let r=receipt.unwrap();assert!(r.lightning_visual_only);assert_eq!(r.original,81);assert_eq!(f.records().len(),4);assert_eq!(mobs.len(),4);
        for (i,link) in r.riders.iter().enumerate(){
            assert_eq!(link.horse,81+i as u32);assert_eq!(link.skeleton,1+2*i as u64);assert_eq!(mobs[i].id,link.skeleton);assert_eq!(link.invulnerable_ticks,60);
            assert_eq!(f.equine(link.horse).unwrap().species(),Species::Skeleton);
            assert!(f.records().iter().find(|b|b.id==link.horse).unwrap().tamed);
            assert_eq!(mobs[i].kind,MobKind::Skeleton);assert_eq!(mobs[i].pos,link.origin);
        }
        assert_eq!(mobs.iter().map(|m|m.id).collect::<std::collections::BTreeSet<_>>().len(),4);
        assert!(f.native_archive().unwrap().valid(f.records()));assert_eq!(clock.complete(3,true,true,||panic!("triggered twice")),TrapTick::Idle);
        assert!(f.commit_selected_skeleton_trap(81,&w,&mut mobs,20,||0.5).is_none());
        let mut gone=HorseFleet::new(11);gone.arm_selected_skeleton_trap(82,p,rec(82),0).unwrap();
        assert!(gone.discard_expired_skeleton_trap(82,&ItemRegistry::new()));assert_eq!(gone.records()[0].health,0.);assert!(!gone.discard_expired_skeleton_trap(82,&ItemRegistry::new()));
        println!("SKELETON_TRAP_GROUP_OK native_four_horses=1 native_four_skeletons=1 links=4 cap_atomic=1 visual_only=1 expires_without_loot=1 no_duplicate=1");
    }
    #[cfg(feature="qa-skeleton-trap-links")]
    #[test]fn skeleton_trap_native_link_lifecycle(){
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let mut f=HorseFleet::new(11);f.arm_selected_skeleton_trap(81,p,rec(81),0).unwrap();let mut mobs=Vec::new();
        f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5).unwrap();
        assert_eq!(f.trap_mounts.len(),4);assert!(!f.board(&w,81,p));
        f.rows[0].pos=p+Vec3::new(1.,0.,0.);f.sync_selected_skeleton_mounts(&mut mobs);
        let anchor=f.rows[0].pos+Vec3::new(0.,RIDER_Y,0.);assert_eq!(mobs[0].pos,anchor);
        crate::mobs::update_mobs(&mut mobs,&w,p,false,-1.,0.05);
        assert_eq!(mobs[0].pos,anchor);assert_eq!(mobs[0].vel,Vec3::ZERO);
        crate::mobs::update_mobs(&mut mobs,&w,p+Vec3::new(1000.,0.,0.),false,-1.,0.05);
        assert_eq!(mobs.len(),4);
        mobs[0].health=0.;f.sync_selected_skeleton_mounts(&mut mobs);
        assert_eq!(f.trap_mounts.len(),3);assert_eq!(mobs[0].trap_mount,None);assert!(f.board(&w,81,p));
        assert!(f.hurt(82,100.,true).is_some());f.sync_selected_skeleton_mounts(&mut mobs);
        assert_eq!(f.trap_mounts.len(),2);assert_eq!(mobs[1].trap_mount,None);assert!(mobs[1].trap_rider&&mobs[1].health>0.);
        let before=mobs[1].pos;crate::mobs::update_mobs(&mut mobs,&w,p,false,-1.,0.05);
        let rider=mobs.iter().find(|m|m.id==3).unwrap();assert!(rider.pos.y<before.y);
        println!("SKELETON_TRAP_MOUNT_LINK_OK native_anchor=1 passenger_no_gravity=1 remote_retained=1 rider_death_release=1 horse_death_fall=1");
    }

}
