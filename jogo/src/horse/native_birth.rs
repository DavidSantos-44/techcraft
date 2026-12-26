//! Scoped first native breeding transaction: already-near eligible
//! horses only. No teleport, navigation, or ordinary spawn changes.
//! Reference goal selects partner at 8, adjusted 60 game tick delay,
//! final squared distance <9, child at initiating parent, cooldown 6000.
//! Goal navigation/target acquisition outside contact is not yet ported.
use super::*;
use crate::{horse_breeding::{self as n,Body,Record},end_city_region_qa::Java48};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Birth {pub id:HorseId,pub pos:Vec3,pub xp:u8}

const COURTSHIP_TICKS:u8=60;
// Actual source uses 3 block strict distance at the birth step.
// Restrict this stage to a clear, resident contact the whole courtship.
fn clear_contact(world:&World,a:Vec3,b:Vec3)->bool{
    let delta=b-a;let d=delta.length();
    if !d.is_finite()||d>=3.||!world.is_resident(a.block_pos())||!world.is_resident(b.block_pos()){return false;}
    d<1e-5||crate::raycast::raycast_collision(world,a+Vec3::new(0.,1.,0.),delta,d).is_none()
}
fn body(h:HorseRecord,r:Record,ridden:Option<HorseId>)->Body{
    Body{health:h.health,max_health:r.attributes.health as f32,temper:h.temper,max_temper:100,tamed:h.tamed,passenger:false,vehicle:ridden==Some(h.id)}
}
fn sampled_double(r:&mut Java48)->f64{
    ((u64::from(r.bits(26))<<27)+u64::from(r.bits(27)))as f64/9_007_199_254_740_992.
}
impl HorseFleet{
    pub(crate) fn native_love_pair_possible(&self)->bool{
        self.native_life.as_ref().is_some_and(|s|s.records.iter().filter(|r|r.life.love>0).take(2).count()==2)
    }
    fn birth_contact(&mut self,world:&World,a_id:HorseId,b_id:HorseId,mob_loot:bool,xp_slots:usize)->Option<Birth>{
        if self.rows.len()>=CAP||self.ridden==Some(a_id)||self.ridden==Some(b_id)||a_id==b_id{return None;}
        let ai=self.rows.iter().position(|h|h.id==a_id)?;let bi=self.rows.iter().position(|h|h.id==b_id)?;
        let a=self.rows[ai];let b=self.rows[bi];
        let s=self.native_life.as_mut()?;
        let ar=s.records.binary_search_by_key(&a_id,|r|r.id).ok()?;let br=s.records.binary_search_by_key(&b_id,|r|r.id).ok()?;
        let ra=s.records[ar];let rb=s.records[br];
        let ba=body(a,ra,self.ridden);let bb=body(b,rb,self.ridden);
        if !n::can_parent(ba,ra.life)||!n::can_parent(bb,rb.life)||!clear_contact(world,a.pos,b.pos){return None;}
        // Java places child at initiating parent. The existing vehicle
        // collision query refuses unloaded neighbors; check the actual foal.
        let pos=a.pos;let half=1.396484375_f32*0.25;let height=1.6_f32*0.5;
        let bounds=vehicle::body(pos,half,height);
        let support=pos-Vec3::new(0.,0.03,0.);
        if !world.is_resident(support.block_pos())||vehicle::blocked(world,bounds,true)
            || !vehicle::blocked(world,vehicle::body(support,half,height),false){return None;}
        if mob_loot&&xp_slots==0{return None;}
        // Dead horse IDs are retained by the existing archive, so this
        // never reuses a previously committed identity. Overflow refuses.
        let id=self.rows.iter().map(|h|h.id).max()?.checked_add(1)?;
        let seed=mix(self.seed^u64::from(id)^((u64::from(a_id)<<32)|u64::from(b_id)));
        // Fresh deterministic per-event RNG; distribution/draw order from
        // the reference, not a claim of its global per-entity RNG sequence.
        let mut rng=Java48::new(seed);
        let phenotype=n::inherit(ra.phenotype,rb.phenotype,|b|rng.bounded(b).unwrap())?;
        let attributes=n::inherit_attributes(ra.attributes,rb.attributes,||sampled_double(&mut rng))?;
        let receipt=n::commit_child(a_id,b_id,ba,ra.life,bb,rb.life,phenotype,true,mob_loot,|b|rng.bounded(b).unwrap())?;
        let foal=HorseRecord{id,pos,yaw:0.,temper:0,tamed:false,saddled:false,health:attributes.health as f32,armor:None};
        let record=Record{id,life:receipt.child,phenotype,attributes};
        // No partial transaction: reserve both row vectors before changing
        // the live parents. The next ID is sorted after every stored row.
        self.rows.try_reserve(1).ok()?;s.records.try_reserve(1).ok()?;
        self.rows.push(foal);
        s.records[ar].life=receipt.parent_a;s.records[br].life=receipt.parent_b;s.records.push(record);
        debug_assert!(super::validate_records(&self.rows)&&s.valid(&self.rows));
        Some(Birth{id,pos,xp:receipt.xp})
    }

    pub(crate) fn advance_native_births(&mut self,dt:f32,world:&World,mut active:impl FnMut(Vec3)->bool,mob_loot:bool,mut xp_slots:usize)->Vec<Birth>{
        let mut births=Vec::new();
        for _ in 0..self.native_ticks_due(dt){
            self.tick_native_life(&mut active);
            let Some(s)=self.native_life.as_ref()else{self.strong_pairs.clear();continue;};
            // Most frames have no eligible horse. Only tamed, healthy and
            // in-love, active parents participate. Stable ID order.
            if !s.records.iter().any(|r|r.life.love>0){self.strong_pairs.clear();continue;}
            let mut candidates:Vec<HorseRecord>=self.rows.iter().copied().filter(|h|{
                let Some(r)=self.native_record(h.id).copied()else{return false;};
                n::can_parent(body(*h,r,self.ridden),r.life)&&active(h.pos)
            }).collect();
            candidates.sort_unstable_by_key(|h|h.id);
            if candidates.len()<2{self.strong_pairs.clear();continue;}
            // Three-block grid, 27 adjacent cells. A crowded cell can
            // still be quadratic in its contents, bounded by HorseFleet CAP.
            let cell=|p:Vec3|((p.x/3.).floor()as i32,(p.y/3.).floor()as i32,(p.z/3.).floor()as i32);
            let mut cells:BTreeMap<(i32,i32,i32),Vec<usize>>=BTreeMap::new();
            for (i,h) in candidates.iter().enumerate(){cells.entry(cell(h.pos)).or_default().push(i);}
            let mut used=BTreeSet::new();let mut next=BTreeMap::new();let mut due=Vec::new();
            for a in &candidates{
                if used.contains(&a.id){continue;}
                let (x,y,z)=cell(a.pos);
                let mut best:Option<(f32,HorseId)>=None;
                for dx in -1..=1{for dy in -1..=1{for dz in -1..=1{
                    if let Some(rows)=cells.get(&(x+dx,y+dy,z+dz)){for i in rows{
                        let b=&candidates[*i];if a.id==b.id||used.contains(&b.id){continue;}
                        let delta=b.pos-a.pos;let dist=delta.dot(delta);
                        if dist>=9.||best.is_some_and(|(d,id)|dist>d||dist==d&&b.id>=id){continue;}
                        if clear_contact(world,a.pos,b.pos){best=Some((dist,b.id));}
                    }}
                }}}
                let Some((_,b))=best else{continue;};used.insert(a.id);used.insert(b);
                let key=(a.id.min(b),a.id.max(b));
                let ticks=self.strong_pairs.get(&key).copied().unwrap_or(0).saturating_add(1).min(COURTSHIP_TICKS);
                if ticks==COURTSHIP_TICKS{due.push(key);}else{next.insert(key,ticks);}
            }
            for (a,b) in due{
                if let Some(birth)=self.birth_contact(world,a,b,mob_loot,xp_slots){
                    if birth.xp>0{xp_slots-=1;}
                    births.push(birth);
                }
                // Failed admission resets the goal. Love and parent
                // cooldown are never consumed; the next goal can retry.
            }
            self.strong_pairs=next;
        }
        births
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::horse_breeding::{Archive,Life,Phenotype,Attributes,BABY_AGE,PARENT_COOLDOWN};
    fn pair()->(World,HorseFleet){
        let mut world=World::new(127);
        for x in 3..10{for z in 3..8{
            world.set_block_quiet(IVec3::new(x,249,z),crate::block::STONE);
            for y in 250..254{world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        }}
        let mut fleet=HorseFleet::new(127);
        let a=HorseRecord{id:11,pos:Vec3::new(5.5,250.,5.5),yaw:0.,temper:90,tamed:true,saddled:false,health:24.,armor:None};
        let b=HorseRecord{id:19,pos:Vec3::new(7.5,250.,5.5),yaw:0.,temper:90,tamed:true,saddled:false,health:25.,armor:None};
        let row=|h:HorseRecord,color|Record{id:h.id,life:Life{age:0,love:600},phenotype:Phenotype{color,markings:2},attributes:Attributes{health:f64::from(h.health),jump_strength:0.65,movement_speed:0.18}};
        assert!(fleet.restore(&[a,b]));
        assert!(fleet.restore_native(Some(Archive{records:vec![row(a,1),row(b,4)],phase:0.})));
        (world,fleet)
    }
    #[test]
    fn horse_native_birth_contact_transaction_atomic(){
        let (mut world,mut fleet)=pair();
        for _ in 0..59{assert!(fleet.advance_native_births(0.05,&world,|_|true,true,1).is_empty());}
        let birth=fleet.advance_native_births(0.05,&world,|_|true,true,1);
        assert_eq!(birth.len(),1);let b=birth[0];assert_eq!(b.id,20);assert_eq!(b.pos,fleet.rows[0].pos);assert!((1..=7).contains(&b.xp));
        assert_eq!(fleet.native_record(20).unwrap().life.age,BABY_AGE);
        for id in [11,19]{assert_eq!(fleet.native_record(id).unwrap().life,Life{age:PARENT_COOLDOWN,love:0});}
        assert_eq!(fleet.rows.len(),3);assert_eq!(fleet.rows[2].tamed,false);
        assert!(fleet.native_archive().unwrap().valid(fleet.records()));
        for _ in 0..80{assert!(fleet.advance_native_births(0.05,&world,|_|true,true,1).is_empty());}
        assert_eq!(fleet.rows.len(),3);
        let (_,mut other)=pair();
        // No XP receipt room: exactly 60 ticks, no birth and love not consumed.
        for _ in 0..60{assert!(other.advance_native_births(0.05,&world,|_|true,true,0).is_empty());}
        assert_eq!(other.rows.len(),2);assert_eq!(other.native_record(11).unwrap().life.love,540);
        // Gamerule off creates child but no XP, even with no room.
        for _ in 0..59{assert!(other.advance_native_births(0.05,&world,|_|true,false,0).is_empty());}
        assert_eq!(other.advance_native_births(0.05,&world,|_|true,false,0)[0].xp,0);
        let (_,mut blocked)=pair();
        // A solid wall prevents contact from accumulating.
        for y in 250..252{world.set_block_quiet(IVec3::new(6,y,5),crate::block::STONE);}
        for _ in 0..80{assert!(blocked.advance_native_births(0.05,&world,|_|true,true,1).is_empty());}
        assert_eq!(blocked.rows.len(),2);assert!(blocked.strong_pairs.is_empty());
        for y in 250..252{world.set_block_quiet(IVec3::new(6,y,5),crate::block::AIR);}
        for _ in 0..80{assert!(blocked.advance_native_births(0.05,&world,|p|p.x<6.,true,1).is_empty());}
        assert_eq!(blocked.rows.len(),2);
        // Direct commit rejects a duplicate identity, and avoids consuming parents.
        assert!(blocked.birth_contact(&world,11,11,true,1).is_none());
        assert!(blocked.native_record(11).unwrap().life.love>0);
        println!("HORSE_NATIVE_BIRTH_CORE_OK wait59=1 birth_once=1 parent_cooldown=6000 baby=-24000 xp=1..7 capacity_refusal=1 loot_off=1 blocked=1 inactive=1");
    }
}
