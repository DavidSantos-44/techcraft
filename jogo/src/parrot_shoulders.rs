//! Native player-owned shoulder slots use the full body carrier, not
//! a second Mob or a lossy copy. Source gates verified mount criteria,
//! release clock and slot NBT (the timestamp itself is not saved).
use crate::{dimension::Dimension,mobs::{Mob,MobKind},parrot_archive::{self,Record},
    parrot_contract::{Variant,shoulder::{Owner},shoulder_delay_elapsed},math::Vec3,vehicle,world::World};
#[derive(Clone,Debug,Default,PartialEq)]
pub(crate) struct Shoulders{pub slots:[Option<Record>;2],pub mounted_at:u64}
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(crate) struct ReleaseFacts{
    pub fall_distance:f32,pub water:bool,pub flying:bool,pub sleeping:bool,pub powder_snow:bool,pub damage:bool
}
impl ReleaseFacts{
    pub fn triggered(self)->bool{
        self.fall_distance.is_finite()&&(self.fall_distance>0.5||self.water||self.flying||self.sleeping||self.powder_snow||self.damage)
    }
}
impl Shoulders{
    pub fn valid(&self)->bool{
        let list:Vec<_>=self.slots.iter().flatten().copied().collect();
        parrot_archive::valid(Dimension::Overworld,&list)&&list.iter().all(|r|r.tamed&&!r.sitting)
    }
    pub fn owns(&self,id:u64)->bool{self.slots.iter().flatten().any(|r|r.body.id==id)}
    pub fn disjoint(&self,mobs:&[Mob])->bool{mobs.iter().all(|m|!self.owns(m.id))}
    pub fn mount(&mut self,dimension:Dimension,mobs:&mut Vec<Mob>,id:u64,owner:Owner,tick:u64)->bool{
        if !self.valid()||!self.disjoint(mobs)||!owner.is_owner||owner.spectator||owner.flying||owner.in_water
            ||!vehicle::finite(owner.body.min)||!vehicle::finite(owner.body.max)
            ||owner.body.min.x>=owner.body.max.x||owner.body.min.y>=owner.body.max.y||owner.body.min.z>=owner.body.max.z{return false;}
        let Some(slot)=self.slots.iter().position(Option::is_none)else{return false;};
        if mobs.iter().filter(|m|m.id==id).count()!=1{return false;}
        let Some(index)=mobs.iter().position(|m|m.id==id&&m.kind==MobKind::Parrot)else{return false;};
        let m=&mobs[index];
        if m.health<=0.||!m.parrot_tamed||m.parrot_sitting||!shoulder_delay_elapsed(m.parrot_ride_ticks)
            ||!owner.body.intersects(m.aabb())||!parrot_archive::can_snapshot(dimension,std::slice::from_ref(m)){return false;}
        let rows=parrot_archive::snapshot(std::slice::from_ref(m));if rows.len()!=1{return false;}
        let r=rows[0];if !parrot_archive::valid(Dimension::Overworld,&[r]){return false;}
        self.slots[slot]=Some(r);self.mounted_at=tick;mobs.remove(index);true
    }
    pub fn may_release(&self,tick:u64,facts:ReleaseFacts)->bool{facts.triggered()&&self.mounted_at.checked_add(20).is_some_and(|t|tick>t)}
    /// Caller presents an actual resident release destination. If it is
    /// blocked/unloaded, retain the slot unchanged rather than lose it.
    pub fn release(&mut self,w:&World,mobs:&mut Vec<Mob>,slot:usize,pos:Vec3,tick:u64,facts:ReleaseFacts)->bool{
        if !self.valid()||!self.disjoint(mobs)||!self.may_release(tick,facts)||!vehicle::finite(pos)
            ||!w.is_resident(pos.block_pos())||vehicle::blocked(w,vehicle::body(pos,0.25,0.9),true){return false;}
        let Some(mut r)=self.slots.get(slot).copied().flatten()else{return false;};
        r.body.floats[..3].copy_from_slice(&[pos.x,pos.y,pos.z]);r.body.floats[3..6].copy_from_slice(&[0.;3]);
        r.ride_ticks=0;
        if !parrot_archive::restore(w.dimension,mobs,&[r]){return false;}
        self.slots[slot]=None;true
    }
    /// Separate player payload; no dimension ownership. Java serializes
    /// slots but not timeEntitySatOnShoulder, so cold restore resets it.
    pub fn encode(&self)->Option<Vec<u8>>{
        if !self.valid(){return None;}
        let mask=u8::from(self.slots[0].is_some())|(u8::from(self.slots[1].is_some())<<1);
        let mut out=b"PQS1".to_vec();out.push(mask);
        for r in self.slots.iter().flatten(){
            out.push(r.variant as u8);out.push(u8::from(r.tamed)|(u8::from(r.sitting)<<1));
            out.extend(r.ride_ticks.to_le_bytes());crate::cave_spider::encode(std::slice::from_ref(&r.body),&mut out);
        }
        out.extend(crate::texpack::crc32(&out).to_le_bytes());Some(out)
    }
    pub fn decode(bytes:&[u8])->Option<Self>{
        if bytes.len()<9||bytes.len()>1024||&bytes[..4]!=b"PQS1"{return None;}
        let end=bytes.len()-4;if crate::texpack::crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return None;}
        let mask=bytes[4];if mask&!3!=0{return None;}
        let mut at=5;let mut slots=[None;2];
        for(i,slot)in slots.iter_mut().enumerate(){
            if mask&(1<<i)==0{continue;}
            let b=bytes.get(at..at+4)?;let variant=Variant::decode(b[0])?;
            if b[1]!=1{return None;}let ride_ticks=u16::from_le_bytes(b[2..4].try_into().ok()?);at+=4;
            let mut read=crate::cave_spider::Reader{bytes:bytes.get(at..end)?,at:0};
            let body=read.records_for(6.).ok()?;if body.len()!=1{return None;}at+=read.at;
            *slot=Some(Record{body:body[0],variant,tamed:true,sitting:false,ride_ticks});
        }
        if at!=end{return None;}
        let x=Self{slots,mounted_at:0};x.valid().then_some(x)
    }
}
#[cfg(test)]
#[test]
fn parrot_native_shoulders_actual_mobs_full_carrier_and_boundary(){
    use crate::{block::{AIR,STONE},chunk::ChunkPos,math::IVec3,alchemy::EffectKind};
    let p=Vec3::new(6.5,220.,6.5);let mut world=World::new(97);world.generate_area(ChunkPos::new(0,0),1);
    for y in 219..223{world.set_block_quiet(IVec3::new(6,y,6),if y==219{STONE}else{AIR});}
    let mk=|id,var|{let mut m=Mob::new_selected_parrot(p,id,|_|Some(var)).unwrap();m.parrot_tamed=true;m.parrot_ride_ticks=101;
        m.effects.apply_java_periodic(EffectKind::Poison,0,876);m.effects.apply_java_periodic(EffectKind::Regeneration,0,120);m.health=4.;m};
    let mut mobs=vec![mk(21,2),mk(23,4),mk(25,1)];let full=parrot_archive::snapshot(&mobs);
    let mut store=Shoulders::default();let owner=Owner{body:vehicle::body(p,0.3,1.8),is_owner:true,spectator:false,flying:false,in_water:false};
    mobs[0].parrot_ride_ticks=100;assert!(!store.mount(world.dimension,&mut mobs,21,owner,100));
    mobs[0].parrot_ride_ticks=101;
    assert!(store.mount(world.dimension,&mut mobs,21,owner,100));assert!(store.mount(world.dimension,&mut mobs,23,owner,105));
    assert_eq!(mobs.len(),1);assert_eq!(store.slots,[Some(full[0]),Some(full[1])]);assert!(!store.mount(world.dimension,&mut mobs,25,owner,110));
    let facts=ReleaseFacts{fall_distance:0.5,..Default::default()};assert!(!facts.triggered());
    let f=ReleaseFacts{fall_distance:0.5001,..Default::default()};
    assert!(!store.may_release(125,f));assert!(store.may_release(126,f));assert!(!store.release(&world,&mut mobs,0,p,125,f));
    let bytes=store.encode().unwrap();let mut restored=Shoulders::decode(&bytes).unwrap();assert_eq!(restored.slots,store.slots);assert_eq!(restored.mounted_at,0);
    assert_eq!(restored.encode(),Some(bytes.clone()));assert!(!restored.release(&world,&mut mobs,0,p,20,f));
    for cut in 0..bytes.len(){assert!(Shoulders::decode(&bytes[..cut]).is_none());}
    let mut malformed=bytes.clone();malformed[4]=4;let end=malformed.len()-4;let crc=crate::texpack::crc32(&malformed[..end]).to_le_bytes();malformed[end..].copy_from_slice(&crc);assert!(Shoulders::decode(&malformed).is_none());
    let mut duplicate=store.clone();duplicate.slots[1]=duplicate.slots[0];assert!(duplicate.encode().is_none());
    let old=restored.clone();assert!(!restored.release(&world,&mut mobs,0,Vec3::new(900.,220.,900.),21,f));assert_eq!(restored,old);
    world.set_block_quiet(p.block_pos(),STONE);assert!(!restored.release(&world,&mut mobs,0,p,21,f));assert_eq!(restored,old);
    world.set_block_quiet(p.block_pos(),AIR);assert!(restored.release(&world,&mut mobs,0,p,21,f));
    assert!(restored.slots[0].is_none());assert!(restored.owns(23));let r=parrot_archive::snapshot(&mobs).into_iter().find(|r|r.body.id==21).unwrap();
    let mut expected=full[0];expected.ride_ticks=0;expected.body.floats[3..6].copy_from_slice(&[0.;3]);assert_eq!(r,expected);
    assert!(restored.disjoint(&mobs));assert_eq!(mobs.len(),2);
    println!("PARROT_NATIVE_SHOULDER_OK full_effects_rng_body=1 owner_overlap=1 no_duplicate=1 strict20=1 cold_clock_reset=1 blocked_retained=1 two_slots=1 payload_crc=1");
}
