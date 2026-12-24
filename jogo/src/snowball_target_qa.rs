//! SBT1: private target carrier for the authenticated snowball QA room.
//! Not a DVXL version. No ordinary farm/village/mob registration.
//! Target owns its real Mob privately: no arbitrary mutable Mob access,
//! so unrepresented AI state cannot silently change between snapshots.
use crate::{snowball_flight_qa as flight,snowball_thrown_qa::{self as damage,Sandbox,Eligibility,ThrownSource,HitReceipt},
    player_snowball_qa::PlayerSnowball,mobs::{Mob,MobKind},math::Vec3,item::ItemRegistry};
const MAGIC:&[u8;4]=b"SBT1";
const LIMIT:usize=33*1024*1024;
const HEADER:usize=12;
const RECORD:usize=48;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Origin{Blaze,Cow}
impl Origin{
    fn kind(self)->MobKind{match self{Self::Blaze=>MobKind::Blaze,Self::Cow=>MobKind::Cow}}
    /// Explicit stable identity inside this disposable scene only.
    fn id(self)->u64{match self{Self::Blaze=>184221,Self::Cow=>184223}}
    fn tag(self)->u8{match self{Self::Blaze=>1,Self::Cow=>2}}
    fn from_tag(t:u8)->Option<Self>{match t{1=>Some(Self::Blaze),2=>Some(Self::Cow),_=>None}}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Record{
    pub origin:Origin,pub id:u64,pub pos:Vec3,pub velocity:Vec3,pub yaw:f32,pub health:f32,
    pub grounded:bool,pub hurt_ticks:u8,pub hurt_by_timestamp:i32,
}
/// All other Mob state is canonical from the explicit origin/seed.
/// No caller can mutate AI, effects, armor, breeding, or private RNG.
pub struct Target{origin:Origin,mob:Mob,damage:Sandbox,grounded:bool,tick_count:i32,hurt_by_timestamp:i32}
fn valid(r:Record)->bool{
    let def=crate::mobs::mob_def(r.origin.kind());
    r.id==r.origin.id()&&crate::vehicle::finite(r.pos)&&crate::vehicle::finite(r.velocity)
        &&r.yaw.is_finite()&&r.yaw.abs()<=std::f32::consts::TAU
        &&r.health.is_finite()&&r.health>0.&&r.health<=def.max_health&&r.hurt_ticks<=10&&r.hurt_by_timestamp>=0
        &&r.pos.x-def.half_width>=1.&&r.pos.x+def.half_width<=15.
        &&r.pos.z-def.half_width>=1.&&r.pos.z+def.half_width<=15.
        &&r.pos.y>=81.&&r.pos.y+def.height<=86.
        &&(!r.grounded||r.pos.y==81.)
        &&[r.velocity.x,r.velocity.y,r.velocity.z].into_iter().all(|x|x.abs()<=320.)
}
impl Target{
    pub fn new(origin:Origin,pos:Vec3,yaw:f32,grounded:bool)->Option<Self>{
        let mut mob=Mob::new(origin.kind(),pos,origin.id());mob.yaw=yaw;
        let damage=Sandbox::new(&mob);
        let t=Self{origin,mob,damage,grounded,tick_count:0,hurt_by_timestamp:0};
        t.record().map(|_|t)
    }
    pub fn mob(&self)->&Mob{&self.mob}
    pub fn damage(&self)->&Sandbox{&self.damage}
    pub fn tick_count(&self)->i32{self.tick_count}
    pub fn record(&self)->Option<Record>{
        let m=&self.mob;let r=Record{origin:self.origin,id:m.id,pos:m.pos,velocity:m.vel,yaw:m.yaw,health:m.health,
            grounded:self.grounded,hurt_ticks:self.damage.hurt_ticks,hurt_by_timestamp:self.hurt_by_timestamp};
        (m.kind==self.origin.kind()&&m.effects.is_empty()&&m.hurt_timer==f32::from(r.hurt_ticks)/20.&&valid(r)).then_some(r)
    }
    pub fn tick(&mut self)->bool{
        let Some(next)=self.tick_count.checked_add(1)else{return false;};
        if !self.damage.tick(&mut self.mob){return false;}self.tick_count=next;true
    }
    /// Only the already-proved bare-target sandbox. Physics/collision
    /// and root/scene authorization remain the future App caller's job.
    pub fn hit(&mut self,snowball:PlayerSnowball,source:ThrownSource,eligibility:Eligibility,resistance:f64,game_tick:u64)->Option<HitReceipt>{
        // Work on a candidate first: no state if the resulting actual
        // Mob cannot be represented by this carrier.
        let mut mob=self.mob;let mut state=self.damage;
        let receipt=damage::hit(&mut mob,&mut state,snowball,source,eligibility,self.grounded,resistance,game_tick)?;
        let hurt_by_timestamp=if receipt.admission.is_some(){self.tick_count}else{self.hurt_by_timestamp};
        let candidate=Self{origin:self.origin,mob,damage:state,grounded:self.grounded,tick_count:self.tick_count,hurt_by_timestamp};
        candidate.record()?;*self=candidate;Some(receipt)
    }
    fn restore(r:Record)->Option<Self>{
        if !valid(r){return None;}
        let mut t=Self::new(r.origin,r.pos,r.yaw,r.grounded)?;
        t.mob.health=r.health;t.mob.vel=r.velocity;
        t.damage.hurt_ticks=r.hurt_ticks;t.mob.hurt_timer=f32::from(r.hurt_ticks)/20.;
        t.hurt_by_timestamp=r.hurt_by_timestamp;
        // Java NBT persists HurtTime/HurtByTimestamp, Pos/Motion,
        // Rotation/OnGround/Health; does NOT serialize invulnerableTime,
        // lastHurt, tickCount, lastHurtByMob/Player nor lastDamageSource.
        // The transient DamageWindow, owner attribution and tick count
        // are explicitly fresh, while the visual hurt timer survives.
        (t.record()==Some(r)).then_some(t)
    }
}
/// Inner plain DVXL or exact SBQ1 (already validated by the shared
/// flight codec). Target actors are owned solely by SBT1 and must
/// never also exist in any ordinary/machine/farm/village carrier.
fn checked_base(bytes:&[u8],items:&ItemRegistry)->Result<(),String>{
    if bytes.len()>LIMIT{return Err("Snapshot de alvo QA grande demais".into());}
    let (plain,_)=flight::split(bytes,items)?;
    let game=crate::save::game_from_bytes(plain).map_err(|e|e.to_string())?;
    let actor_free=|w:&crate::world::World|w.farm_records().is_empty()&&w.boat_records().is_empty()&&w.cart_records().is_empty()
        &&w.horse_records().is_empty()&&w.squid_records().is_empty()&&w.cod_records().is_empty()&&w.armadillo_records().is_empty()
        &&w.slime_records().is_empty()&&w.husk_records().is_empty()&&w.cave_spider_records().is_empty()&&w.stray_records().is_empty()
        &&w.witch_records().is_empty()&&w.wolf_records().is_empty()&&w.cerco.membros.is_empty()&&w.cerco.moradores_mansao.is_empty()
        &&w.cerco.invasao.is_none()&&w.paintings().is_empty()&&w.item_frames().is_empty()&&w.armor_stands().is_empty()&&w.falling_records().is_empty();
    let combat_free=|e:&crate::endgame::EndgameState|e.projectiles.is_empty()&&e.boss.is_none()&&e.shulkers.guards.is_empty()&&e.shulkers.bolts.is_empty()&&e.lingering.clouds.is_empty()&&e.dragon_breath.clouds().next().is_none();
    if game.base_seed!=flight::SEED||game.dimension!=crate::dimension::Dimension::Overworld||!flight::room_valid(&game.world)
        ||game.player.is_none()||!actor_free(&game.world)||!game.village_mobs.is_empty()
        ||!combat_free(&game.endgame)||game.wither.is_some()||game.others.iter().any(|d|!actor_free(&d.world)||!d.village_mobs.is_empty()
            ||!combat_free(&d.endgame)||d.wither.is_some()){
        return Err("Alvo QA fora da sala exclusiva ou duplicado em carrier comum".into());
    }
    Ok(())
}
fn ordered(records:&[Record])->bool{
    records.len()<=2&&records.iter().copied().all(valid)&&records.windows(2).all(|pair|pair[0].id<pair[1].id)
}
pub fn wrap(base:&[u8],targets:&[Target],items:&ItemRegistry)->Result<Vec<u8>,String>{
    checked_base(base,items)?;
    let rs=targets.iter().map(Target::record).collect::<Option<Vec<_>>>().ok_or("Estado de alvo não representável")?;
    if !ordered(&rs){return Err("Alvos QA repetidos ou inválidos".into());}
    if rs.is_empty(){return Ok(base.to_vec());}
    let mut out=Vec::with_capacity(HEADER+rs.len()*RECORD+base.len()+4);
    out.extend(MAGIC);out.extend((base.len()as u32).to_le_bytes());out.extend((rs.len()as u32).to_le_bytes());
    for r in rs{
        out.extend(r.id.to_le_bytes());out.push(r.origin.tag());out.push(r.hurt_ticks);out.push(u8::from(r.grounded));out.push(0);
        out.extend(r.hurt_by_timestamp.to_le_bytes());
        for f in [r.pos.x,r.pos.y,r.pos.z,r.velocity.x,r.velocity.y,r.velocity.z,r.yaw,r.health]{out.extend(f.to_le_bytes());}
    }
    out.extend(base);out.extend(crate::texpack::crc32(&out).to_le_bytes());Ok(out)
}
pub fn split<'a>(raw:&'a[u8],items:&ItemRegistry)->Result<(&'a[u8],Vec<Target>),String>{
    let err=||"Arquivo de alvo QA inválido".to_string();
    if !raw.starts_with(MAGIC){checked_base(raw,items)?;return Ok((raw,Vec::new()));}
    if raw.len()<HEADER+4||raw.len()>LIMIT+HEADER+2*RECORD+4{return Err(err());}
    let len=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    let n=u32::from_le_bytes(raw[8..12].try_into().unwrap())as usize;
    if len>LIMIT||!(1..=2).contains(&n){return Err(err());}
    let offset=HEADER+n*RECORD;
    if offset+len+4!=raw.len()||crate::texpack::crc32(&raw[..raw.len()-4])!=u32::from_le_bytes(raw[raw.len()-4..].try_into().unwrap()){return Err(err());}
    let mut rs=Vec::with_capacity(n);
    for r in raw[HEADER..offset].chunks_exact(RECORD){
        let id=u64::from_le_bytes(r[..8].try_into().unwrap());let origin=Origin::from_tag(r[8]).ok_or_else(err)?;
        let hurt_ticks=r[9];let grounded=match r[10]{0=>false,1=>true,_=>return Err(err())};if r[11]!=0{return Err(err());}
        let hurt_by_timestamp=i32::from_le_bytes(r[12..16].try_into().unwrap());
        let f:[f32;8]=std::array::from_fn(|i|f32::from_le_bytes(r[16+i*4..20+i*4].try_into().unwrap()));
        rs.push(Record{origin,id,pos:Vec3::new(f[0],f[1],f[2]),velocity:Vec3::new(f[3],f[4],f[5]),yaw:f[6],health:f[7],grounded,hurt_ticks,hurt_by_timestamp});
    }
    if !ordered(&rs){return Err(err());}
    let base=&raw[offset..offset+len];checked_base(base,items)?;
    let targets=rs.into_iter().map(Target::restore).collect::<Option<Vec<_>>>().ok_or_else(err)?;
    Ok((base,targets))
}

#[cfg(test)]
mod tests{
    use super::*;use crate::{world::World,chunk::{Chunk,ChunkPos},math::IVec3,save::{self,PlayerSave},survival::SurvivalState,item::{ItemStack,ITEM_SNOWBALL}};
    fn fixture(items:&ItemRegistry)->(World,PlayerSave,[PlayerSnowball;3]){
        let mut w=World::new(flight::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        for y in 80..=86{for x in 0..16{for z in 0..16{let p=IVec3::new(x,y,z);w.set_block_quiet(p,flight::room_block(p));}}}
        let pos=Vec3::new(2.5,81.,6.5);let mut p=SurvivalState::new();p.inventory.slots[0]=Some(ItemStack::new(items,ITEM_SNOWBALL,4));
        let shots=std::array::from_fn(|_|PlayerSnowball::use_held(&mut p,items,[2.5,82.5,6.5],[1.,0.,0.],[0.5;6],[0.;3],true).unwrap().advance_clear(false,true).unwrap());
        assert_eq!(p.inventory.count_item(ITEM_SNOWBALL),1);(w,PlayerSave::new(pos,0.,0.,pos,p),shots)
    }
    fn source(id:u64)->ThrownSource{ThrownSource{projectile_id:id,player_owner_id:9}}
    #[test]
    fn snowball_target_qa_exact_two_reopens_transient_reset_and_claims(){
        let items=ItemRegistry::new();let(w,p,shots)=fixture(&items);
        let base=save::game_to_bytes(&w,Some(&p),&Default::default());
        let mut b=Target::new(Origin::Blaze,Vec3::new(8.5,81.,6.5),0.25,true).unwrap();
        let mut c=Target::new(Origin::Cow,Vec3::new(10.5,81.,9.5),-0.25,true).unwrap();
        assert!(b.tick());assert!(b.tick());assert!(c.tick());
        let hp_b=b.mob().health;let hp_c=c.mob().health;
        assert_eq!(b.hit(shots[0],source(1),Eligibility::VerifiedBareUnblocked,0.,100).unwrap().health_lost,3.);
        assert_eq!(c.hit(shots[1],source(2),Eligibility::VerifiedBareUnblocked,0.,100).unwrap().health_lost,0.);
        for _ in 0..3{assert!(b.tick());assert!(c.tick());}
        assert_eq!(b.mob().health,hp_b-3.);assert_eq!(c.mob().health,hp_c);
        assert_eq!(b.damage().window.remaining(),17);assert_eq!(b.damage().hurt_ticks,7);assert_eq!(b.damage().last_source,Some(source(1)));
        let rs=[b.record().unwrap(),c.record().unwrap()];assert_eq!(rs[0].hurt_by_timestamp,2);assert_eq!(rs[1].hurt_by_timestamp,1);
        let mut f=flight::Archive::default();for s in shots{f.add(s,&items).unwrap();}
        f.entries.retain(|row|row.id==3);assert_eq!(f.next_id,4);let active=flight::wrap(&base,&f,&items).unwrap();
        let mut targets=vec![b,c];let encoded=wrap(&active,&targets,&items).unwrap();
        assert!(save::game_from_bytes(&encoded).is_err());assert!(flight::split(&encoded,&items).is_err());
        for _ in 0..2{
            let(inner,restored)=split(&encoded,&items).unwrap();assert_eq!(inner,active);
            assert_eq!(flight::split(inner,&items).unwrap().1,f);
            assert_eq!(restored.iter().map(|t|t.record().unwrap()).collect::<Vec<_>>(),rs);
            for t in &restored{
                assert_eq!(t.damage().window,crate::damage_window::DamageWindow::fresh_after_nbt());
                assert_eq!(t.damage().last_source,None);assert_eq!(t.damage().last_source_tick,None);assert_eq!(t.damage().owner_credit_on_hit,0);
                assert_eq!(t.tick_count(),0);assert_eq!(t.damage().hurt_ticks,7);assert_eq!(t.mob().hurt_timer,0.35);
            }
            assert_eq!(wrap(inner,&restored,&items).unwrap(),encoded);
            targets=restored;
        }
        // HurtTime survives but window resets; a new eligible raw3 hit
        // is immediately full, not lost due to an invented saved cooldown.
        let mut player=p.survival.clone();let fresh=PlayerSnowball::use_held(&mut player,&items,[2.5,82.5,6.5],[1.,0.,0.],[0.5;6],[0.;3],true).unwrap().advance_clear(false,true).unwrap();assert_eq!(player.inventory.count_item(ITEM_SNOWBALL),0);
        let r=targets[0].hit(fresh,source(4),Eligibility::VerifiedBareUnblocked,0.,101).unwrap();
        assert_eq!(r.admission,Some(crate::damage_window::Admission::Full(3.)));assert_eq!(targets[0].mob().health,hp_b-6.);
        assert_eq!(wrap(&active,&[],&items).unwrap(),active);assert_eq!(wrap(&base,&[],&items).unwrap(),base);
        assert!(split(&encoded[..encoded.len()-1],&items).is_err());assert!(wrap(&encoded,&targets,&items).is_err());
        let corrupt=|offset:usize,value:u8|{let mut z=encoded.clone();z[offset]=value;let n=z.len()-4;let crc=crate::texpack::crc32(&z[..n]);z[n..].copy_from_slice(&crc.to_le_bytes());z};
        for (off,v) in [(HEADER+8,5),(HEADER+9,11),(HEADER+10,2),(HEADER+11,1),(HEADER+15,255),(HEADER+RECORD,0),(8,0)]{assert!(split(&corrupt(off,v),&items).is_err(),"offset {off}");}
        let wrong=World::new(1);let wrong=save::game_to_bytes(&wrong,Some(&p),&Default::default());assert!(wrap(&wrong,&targets,&items).is_err());
        let(mut hanging,_,_)=fixture(&items);let frame=crate::item_frame::ItemFrame::placed(IVec3::new(14,82,6),IVec3::new(-1,0,0)).unwrap();assert!(hanging.place_item_frame(frame));
        let hanging_bytes=save::game_to_bytes(&hanging,Some(&p),&Default::default());assert_eq!(save::game_from_bytes(&hanging_bytes).unwrap().world.item_frames().len(),1);assert!(wrap(&hanging_bytes,&targets,&items).is_err());
        let mut duplicate=w;let mut cow=*targets[1].mob();cow.farm_kept=true;
        duplicate.set_farm_records(&crate::farm_save::snapshot(&[cow],0)).unwrap();
        let claimed=save::game_to_bytes(&duplicate,Some(&p),&Default::default());assert!(wrap(&claimed,&targets,&items).is_err());
        assert!(Target::new(Origin::Cow,Vec3::new(0.,81.,9.),0.,true).is_none());
        let repeated=[Target::new(Origin::Cow,Vec3::new(3.,81.,3.),0.,true).unwrap(),Target::new(Origin::Cow,Vec3::new(4.,81.,4.),0.,true).unwrap()];assert!(wrap(&base,&repeated,&items).is_err());
        println!("SNOWBALL_TARGET_CARRIER_QA_OK origins=2 ids=2 hp_blaze3=1 hp_cow0=1 motion=2 hurt7=2 timestamp=2 reopens=2 window_reset=2 owner_reset=2 tick_reset=2 post_reopen_full3=1 mixed_sbq1=1 ordinary_refused=2 downgrade_exact=2 corrupt_refused=8 foreign_refused=1 duplicate_claim_refused=1 duplicate_identity_refused=1 bad_pose_refused=1 hanging_claim_refused=1");
    }
}

/// Collision is deliberately limited to robust, non-edge contacts in
/// this two-target room. Java 1.21.1 ThrowableProjectile/ProjectileUtil:
/// COLLIDER block hit first, truncate segment there, broadphase swept
/// physical projectile AABB inflated 1.0, inflate candidate by 0.3f,
/// pick strictly nearest squared distance. Unknown Java enumeration
/// order at ties and numerical face/endpoint boundaries fail closed.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Pick{None,Hit(u64),Refuse}
const PICK_MARGIN:f64=0.3_f32 as f64;
const AMBIGUITY:f64=1.0e-6;
fn java_box(t:&Target)->([f64;3],[f64;3]){
    let p=t.mob.pos;let x=f64::from(p.x);let y=f64::from(p.y);let z=f64::from(p.z);
    let (width,height)=match t.origin{Origin::Blaze=>(f64::from(0.6_f32),f64::from(1.8_f32)),Origin::Cow=>(f64::from(0.9_f32),f64::from(1.4_f32))};
    let h=width/2.;([x-h,y,z-h],[x+h,y+height,z+h])
}
fn broad(f:crate::pearl_kinematics::Flight,min:[f64;3],max:[f64;3])->bool{
    let p=f.position;let d=f.motion;let lo=[p[0]-0.125,p[1],p[2]-0.125];let hi=[p[0]+0.125,p[1]+0.25,p[2]+0.125];
    (0..3).all(|i|hi[i]+d[i].max(0.)+1.>min[i]&&lo[i]+d[i].min(0.)-1.<max[i])
}
/// Caller already established a resident solid block cutoff on the
/// same segment; 1.0 means no earlier block. No dimension transitions,
/// vehicles, hanging entities, player self-hit or unloaded cells.
pub fn pick(f:crate::pearl_kinematics::Flight,targets:&[Target],cutoff:f64)->Pick{
    if !f.position.iter().chain(f.motion.iter()).all(|x|x.is_finite())||!(0.0..=1.0).contains(&cutoff)||targets.len()>2{return Pick::Refuse;}
    let mut nearest:Option<(f64,u64)>=None;
    for target in targets{
        let Some(rec)=target.record()else{return Pick::Refuse;};
        let(min,max)=java_box(target);if !broad(f,min,max){continue;}
        let min:[f64;3]=std::array::from_fn(|i|min[i]-PICK_MARGIN);
        let max:[f64;3]=std::array::from_fn(|i|max[i]+PICK_MARGIN);
        if (0..3).all(|i|f.position[i]>=min[i]-AMBIGUITY&&f.position[i]<=max[i]+AMBIGUITY){return Pick::Refuse;}
        let mut entry=f64::NEG_INFINITY;let mut exit=f64::INFINITY;
        for i in 0..3{
            let p=f.position[i];let d=f.motion[i];
            if d.abs()<1e-12{
                if p<min[i]-AMBIGUITY||p>max[i]+AMBIGUITY{entry=f64::INFINITY;break;}
                if (p-min[i]).abs()<AMBIGUITY||(p-max[i]).abs()<AMBIGUITY{return Pick::Refuse;}
            }else{
                let a=(min[i]-p)/d;let b=(max[i]-p)/d;entry=entry.max(a.min(b));exit=exit.min(a.max(b));
            }
        }
        if entry>exit+AMBIGUITY||exit< -AMBIGUITY||entry>cutoff+AMBIGUITY{continue;}
        // Tangency, exact endpoint and near block tie are not admitted.
        if entry<=AMBIGUITY||entry>=cutoff-AMBIGUITY||(entry-exit).abs()<=AMBIGUITY{return Pick::Refuse;}
        match nearest{
            Some((best,_)) if (entry-best).abs()<=AMBIGUITY=>return Pick::Refuse,
            Some((best,_)) if entry>=best=>{},
            _=>nearest=Some((entry,rec.id)),
        }
    }
    nearest.map_or(Pick::None,|(_,id)|Pick::Hit(id))
}
#[cfg(test)]
mod collision_test{
    use super::*;use crate::pearl_kinematics::Flight;
    #[test]
    fn snowball_target_qa_java_margin_order_and_boundary_refusal(){
        let make=|o,x,z|Target::new(o,Vec3::new(x,81.,z),0.,true).unwrap();
        let targets=[make(Origin::Blaze,8.5,6.5),make(Origin::Cow,10.5,9.5)];
        let f=|z|Flight::new([2.5,82.4,z],[10.,0.,0.]).unwrap();
        assert_eq!(pick(f(6.5),&targets,1.),Pick::Hit(Origin::Blaze.id()));
        assert_eq!(pick(f(7.09),&targets,1.),Pick::Hit(Origin::Blaze.id()));
        // TechCraft Blaze half-width .35 would wrongly hit this ray;
        // Java .6 width plus .3f margin must miss.
        assert_eq!(pick(f(7.12),&targets,1.),Pick::None);
        assert_eq!(pick(f(10.24),&targets,1.),Pick::Hit(Origin::Cow.id()));
        assert_eq!(pick(f(10.27),&targets,1.),Pick::None);
        assert_eq!(pick(f(6.5),&targets,0.4),Pick::None);
        let cut=(8.5-f64::from(0.6_f32)/2.-PICK_MARGIN-2.5)/10.;
        assert_eq!(pick(f(6.5),&targets,cut),Pick::Refuse);
        assert_eq!(pick(Flight::new([8.5,82.4,6.5],[1.,0.,0.]).unwrap(),&targets,1.),Pick::Refuse);
        let ordered=[make(Origin::Cow,10.5,6.5),make(Origin::Blaze,8.5,6.5)];
        assert_eq!(pick(f(6.5),&ordered,1.),Pick::Hit(Origin::Blaze.id()));
        let tied=[make(Origin::Blaze,8.5,6.5),make(Origin::Cow,8.65,6.5)];
        assert_eq!(pick(f(6.5),&tied,1.),Pick::Refuse);
        println!("SNOWBALL_TARGET_COLLISION_QA_OK blaze_exact_width=1 cow_exact_width=1 margin_hit=2 margin_miss=2 nearer=1 block_first=1 tied_refused=2 inside_refused=1");
    }
}
