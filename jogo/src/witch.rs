//! Java 1.21.1 witch decision rules, independent of frame rate.
//! Audit: official client JAR and mappings, verified against manifest SHA-1;
//! no Minecraft code, texture or sound included. Raid targeting is separate.
use crate::alchemy::{EffectKind as E, EffectSet, PotionKind, PotionSpec, PotionVariant, potion_item};
use crate::item::ItemId;

pub const HEALTH: f32 = 26.;
pub const WIDTH: f32 = 0.6;
pub const HEIGHT: f32 = 1.95;
pub const MOVEMENT_ATTRIBUTE: f32 = 0.25;
pub const DRINK_TICKS: u8 = 32;
pub const THROW_PERIOD_TICKS: u8 = 60;
pub const THROW_RADIUS: f32 = 10.;
pub const SIGHT_STOP_TICKS:u8=5;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ActionSound{Drink,Throw}

/// Java RangedAttackGoal stores seeTime and cooldown as transient AI state.
/// Zero at entry means no timer (original negative state); 1 means fire this tick.
/// The cooldown is reset even if the Witch is drinking; loss of sight on the
/// firing tick arms a new timer on the next update.
pub fn attack_due(left:&mut u8,seen:&mut u8,visible:bool)->bool{
    *seen=if visible{seen.saturating_add(1).min(SIGHT_STOP_TICKS)}else{0};
    if *left==0{*left=THROW_PERIOD_TICKS;return false;}
    *left-=1;
    if *left==0&&visible{*left=THROW_PERIOD_TICKS;true}else{false}
}
pub fn stop_navigation(distance_squared:f32,seen:u8)->bool{distance_squared<=THROW_RADIUS*THROW_RADIUS&&seen>=SIGHT_STOP_TICKS}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Drink { WaterBreathing, FireResistance, Healing, Swiftness }
impl Drink {
    pub fn effect(self)->E { match self {
        Self::WaterBreathing=>E::WaterBreathing,Self::FireResistance=>E::FireResistance,
        Self::Healing=>E::Healing,Self::Swiftness=>E::Speed,
    }}
    pub fn spec(self)->PotionSpec { PotionSpec{kind:PotionKind::Effect(self.effect()),variant:PotionVariant::Base,splash:false} }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct DrinkState { pub active:Option<Drink>, pub remaining:u8 }
impl DrinkState {
    /// Vanilla post-decrement: 32 ticks using, complete on the following AI tick.
    pub fn tick(&mut self)->Option<Drink>{
        if self.active.is_none(){return None;}
        if self.remaining>0{self.remaining-=1;None}else{self.active.take()}
    }
    pub fn begin(&mut self,drink:Drink){debug_assert!(self.active.is_none());self.active=Some(drink);self.remaining=DRINK_TICKS;}
}

#[derive(Clone,Copy,Debug)]
pub struct DrinkContext {
    pub eyes_in_water:bool,
    pub burning_or_recent_fire:bool,
    pub health:f32,
    pub target_distance_squared:Option<f32>,
}
/// Draws occur in order even when a preceding condition is false; successful
/// branch short circuits the rest, as the original AI does.
pub fn choose_drink(c:DrinkContext, effects:&EffectSet,mut roll:impl FnMut()->f32)->Option<Drink>{
    if roll()<0.15&&c.eyes_in_water&&!effects.has(E::WaterBreathing){Some(Drink::WaterBreathing)}
    else if roll()<0.15&&c.burning_or_recent_fire&&!effects.has(E::FireResistance){Some(Drink::FireResistance)}
    else if roll()<0.05&&c.health<HEALTH{Some(Drink::Healing)}
    else if roll()<0.5&&!effects.has(E::Speed)&&c.target_distance_squared.is_some_and(|d|d>121.){Some(Drink::Swiftness)}
    else {None}
}

/// Horizontal distance accounts for one tick of target motion upstream.
pub fn choose_throw(horizontal:f32,target_health:f32,effects:&EffectSet,mut roll:impl FnMut()->f32)->E{
    if horizontal>=8.&&!effects.has(E::Slowness){E::Slowness}
    else if target_health>=8.&&!effects.has(E::Poison){E::Poison}
    else if horizontal<=3.&&!effects.has(E::Weakness)&&roll()<0.25{E::Weakness}
    else{E::Harming}
}
/// Vanilla Projectile.getMovementToShoot: normalizes once, adds three
/// independent triangular offsets of width 0.0172275*8, then scales
/// by 0.75 block/tick. TechCraft RNG has its own sequence, not Java's.
pub fn throw_velocity(direction:crate::math::Vec3,mut uniform:impl FnMut()->f64)->crate::math::Vec3{
    let d=direction.normalized();let mut tri=||((uniform()-uniform())*0.0172275*8.)as f32;
    (d+crate::math::Vec3::new(tri(),tri(),tri()))*15.
}
/// Java splash ellipse query inflates the potion AABB 4,2,4 and then
/// rejects entity-position distance²>=16. Direct hit gets full potency.
pub fn impact_factor(center:crate::math::Vec3,pos:crate::math::Vec3,height:f32,direct:bool,spec:PotionSpec)->Option<f32>{
    if pos.y>center.y+2.125||pos.y+height<center.y-2.125{return None;}
    let delta=pos-center;let squared=delta.dot(delta);
    if squared>=16.{return None;}
    let factor=if direct{1.}else{1.-squared.sqrt()*0.25};
    let Some((kind,_,duration))=spec.effect()else{return None;};
    if kind.is_instant(){return Some(factor);}
    let ticks=(duration*20.*factor).round();
    if ticks<=20.{None}else{Some(ticks/(duration*20.))}
}
pub fn splash_item(effect:E)->ItemId{
    potion_item(PotionSpec{kind:PotionKind::Effect(effect),variant:PotionVariant::Base,splash:true})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn c()->DrinkContext{DrinkContext{eyes_in_water:true,burning_or_recent_fire:true,health:10.,target_distance_squared:Some(144.)}}
    #[test]fn priority_and_boundaries(){
        let e=EffectSet::new();
        for (values,want) in [
            ([0.,0.,0.,0.],Some(Drink::WaterBreathing)),
            ([0.15,0.,0.,0.],Some(Drink::FireResistance)),
            ([0.15,0.15,0.,0.],Some(Drink::Healing)),
            ([0.15,0.15,0.05,0.49],Some(Drink::Swiftness)),
            ([0.15,0.15,0.05,0.5],None)]{
            let mut r=values.into_iter();assert_eq!(choose_drink(c(),&e,||r.next().unwrap()),want);
        }
        let mut c=c();c.target_distance_squared=Some(121.);
        let mut r=[0.15,0.15,0.05,0.].into_iter();assert_eq!(choose_drink(c,&e,||r.next().unwrap()),None);
        let mut s=DrinkState::default();s.begin(Drink::Healing);
        for _ in 0..32{assert_eq!(s.tick(),None);}
        assert_eq!(s.tick(),Some(Drink::Healing));assert_eq!(s.tick(),None);
    }
    #[test]fn attack_priority_and_effect_gates(){
        let mut e=EffectSet::new();
        assert_eq!(choose_throw(8.,20.,&e,||panic!()),E::Slowness);
        assert_eq!(choose_throw(7.999,8.,&e,||panic!()),E::Poison);
        assert_eq!(choose_throw(3.,7.999,&e,||0.249),E::Weakness);
        assert_eq!(choose_throw(3.,7.999,&e,||0.25),E::Harming);
        assert_eq!(choose_throw(3.001,1.,&e,||panic!()),E::Harming);
        e.apply_java_duration(E::Slowness,0,90.);
        assert_eq!(choose_throw(9.,20.,&e,||panic!()),E::Poison);
        e.apply_java_duration(E::Poison,0,45.);
        assert_eq!(choose_throw(2.,20.,&e,||0.),E::Weakness);
        e.apply_java_duration(E::Weakness,0,90.);
        assert_eq!(choose_throw(2.,20.,&e,||panic!()),E::Harming);
        for kind in [E::Slowness,E::Poison,E::Weakness,E::Harming]{
            assert!(crate::alchemy::potion_spec(splash_item(kind)).unwrap().splash);
        }
    }
}

#[derive(Clone,Copy,Debug)]
pub struct Target { pub pos:crate::math::Vec3,pub velocity:crate::math::Vec3,pub health:f32,pub effects:EffectSet }
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Runtime { pub drink:DrinkState,pub attack_left:u8,pub clock:f32 }
impl Default for Runtime {fn default()->Self{Self{drink:DrinkState::default(),attack_left:0,clock:0.}}}

#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record {pub id:u64,pub rng:u64,pub runtime:Runtime,pub effects:EffectSet,pub floats:[f32;15]}
pub(crate) fn snapshot(mobs:&[crate::mobs::Mob])->Vec<Record>{mobs.iter().filter_map(|m|m.witch_record()).collect()}
pub(crate) fn restore(mobs:&mut Vec<crate::mobs::Mob>,records:&[Record])->bool{
    if !valid(records)||records.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(records.iter().copied().map(crate::mobs::Mob::from_witch_record));true
}
pub(crate) fn valid(records:&[Record])->bool {
    if records.len()>256{return false;}
    let mut ids=std::collections::HashSet::new();
    records.iter().all(|r|r.id!=0&&r.rng!=0&&ids.insert(r.id)&&r.floats.into_iter().all(f32::is_finite)
        &&r.floats[0].abs()<=30_000_010.&&r.floats[1].abs()<=1_000_000.&&r.floats[2].abs()<=30_000_010.
        &&r.floats[7]>0.&&r.floats[7]<=HEALTH&&r.floats[8..13].iter().all(|&f|f>=0.)
        &&r.runtime.clock.is_finite()&&(0. ..0.05).contains(&r.runtime.clock)
        &&r.runtime.attack_left<=THROW_PERIOD_TICKS&&r.runtime.drink.remaining<=DRINK_TICKS
        &&(r.runtime.drink.active.is_some()||r.runtime.drink.remaining==0)
        &&r.effects.iter().all(|e|!e.kind.is_instant()&&e.remaining.is_finite()&&e.remaining>0.&&e.tick_accum.is_finite()&&e.tick_accum>=0.))
}
pub(crate) const VERSION:u32=95;
use crate::{dimension::Dimension,save::{SaveError,SaveGame,save_version_of},texpack::crc32,world::World};
fn encode(records:&[Record],out:&mut Vec<u8>){
    out.extend_from_slice(&(records.len()as u16).to_le_bytes());
    for r in records{
        out.extend_from_slice(&r.id.to_le_bytes());out.extend_from_slice(&r.rng.to_le_bytes());
        for f in r.floats{out.extend_from_slice(&f.to_le_bytes());}
        out.push(match r.runtime.drink.active{None=>0,Some(Drink::WaterBreathing)=>1,Some(Drink::FireResistance)=>2,Some(Drink::Healing)=>3,Some(Drink::Swiftness)=>4});
        out.push(r.runtime.drink.remaining);out.push(r.runtime.attack_left);out.extend_from_slice(&r.runtime.clock.to_le_bytes());
        out.extend_from_slice(&r.effects.java_periodic_mask().to_le_bytes());out.push(r.effects.len()as u8);
        for e in r.effects.iter(){out.push(e.kind.id());out.push(e.amplifier);out.extend_from_slice(&e.remaining.to_le_bytes());out.extend_from_slice(&e.tick_accum.to_le_bytes());}
    }
}
struct Reader<'a>{b:&'a[u8],i:usize}
impl<'a> Reader<'a>{
    fn bytes(&mut self,n:usize)->Result<&'a[u8],SaveError>{let end=self.i.checked_add(n).ok_or(SaveError::CorruptChunk)?;let b=self.b.get(self.i..end).ok_or(SaveError::Truncated)?;self.i=end;Ok(b)}
    fn u8(&mut self)->Result<u8,SaveError>{Ok(self.bytes(1)?[0])}
    fn u16(&mut self)->Result<u16,SaveError>{Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))}
    fn u32(&mut self)->Result<u32,SaveError>{Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))}
    fn u64(&mut self)->Result<u64,SaveError>{Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))}
    fn f32(&mut self)->Result<f32,SaveError>{Ok(f32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))}
    fn records(&mut self)->Result<Vec<Record>,SaveError>{
        let n=self.u16()?as usize;if n==0||n>256{return Err(SaveError::CorruptChunk);}
        let mut out=Vec::with_capacity(n);
        for _ in 0..n{
            let id=self.u64()?;let rng=self.u64()?;let mut floats=[0.;15];for f in &mut floats{*f=self.f32()?;}
            let active=match self.u8()?{0=>None,1=>Some(Drink::WaterBreathing),2=>Some(Drink::FireResistance),3=>Some(Drink::Healing),4=>Some(Drink::Swiftness),_=>return Err(SaveError::CorruptChunk)};
            let runtime=Runtime{drink:DrinkState{active,remaining:self.u8()?},attack_left:self.u8()?,clock:self.f32()?};
            let mask=self.u32()?;let n=self.u8()?;if n>17{return Err(SaveError::CorruptChunk);}
            let mut effects=EffectSet::new();
            for _ in 0..n{let k=E::from_id(self.u8()?).ok_or(SaveError::CorruptChunk)?;let amp=self.u8()?;let dur=self.f32()?;let phase=self.f32()?;
                if k.is_instant()||effects.has(k)||!dur.is_finite()||dur<=0.||!phase.is_finite()||phase<0.{return Err(SaveError::CorruptChunk);}
                effects.restore(k,amp,dur,phase);
            }
            if !effects.restore_java_periodic_mask(mask){return Err(SaveError::CorruptChunk);}
            out.push(Record{id,rng,runtime,effects,floats});
        }
        if !valid(&out){return Err(SaveError::CorruptChunk);}Ok(out)
    }
}
pub(crate) fn wrap(mut base:Vec<u8>,worlds:impl IntoIterator<Item=impl std::borrow::Borrow<World>>)->Vec<u8>{
    let mut payload=b"WCH1".to_vec();payload.push(0);let mut dims=0;
    // Input order from save writer need not be sorted; record dimension explicitly.
    for w in worlds{let w=w.borrow();if w.witch_records().is_empty(){continue;}
        dims+=1;payload.push(w.dimension.id());encode(w.witch_records(),&mut payload);}
    if dims==0{return base;}payload[4]=dims;
    let inner=save_version_of(&base).unwrap();
    base.truncate(base.len()-4);base.extend_from_slice(&payload);base.extend_from_slice(&(payload.len()as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(b"WCF1");base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    base.extend_from_slice(&crc32(&base).to_le_bytes());base
}
pub(crate) fn split(bytes:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,checksum)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let footer=body.len()-12;if &body[footer+8..]!=b"WCF1"{return Err(SaveError::CorruptChunk);}
    let count=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
    if count<5||count>3*256*300+32{return Err(SaveError::CorruptChunk);}
    let at=footer.checked_sub(count).filter(|&x|x>=8).ok_or(SaveError::CorruptChunk)?;
    let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
    if inner==VERSION{return Err(SaveError::CorruptChunk);}
    let mut base=body[..at].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
    Ok((base,&body[at..footer]))
}
pub(crate) fn restore_save(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{b:payload,i:0};if r.bytes(4)?!=b"WCH1"{return Err(SaveError::CorruptChunk);}
    let n=r.u8()?;if !(1..=3).contains(&n){return Err(SaveError::CorruptChunk);}
    let mut seen=std::collections::HashSet::new();
    for _ in 0..n{
        let dimension=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if !seen.insert(dimension.id()){return Err(SaveError::CorruptChunk);}
        let records=r.records()?;
        let (w,villagers)=if game.dimension==dimension{(&mut game.world,&game.village_mobs)}
            else{let d=game.others.iter_mut().find(|d|d.dimension==dimension).ok_or(SaveError::CorruptChunk)?;(&mut d.world,&d.village_mobs)};
        let farm=w.farm_records();
        if records.iter().any(|r|villagers.iter().any(|m|m.id==r.id)||farm.iter().any(|m|m.id==r.id)
            ||w.squid_records().iter().any(|m|m.id==r.id)||w.wolf_records().iter().any(|m|m.id==r.id)||w.armadillo_records().iter().any(|m|m.id==r.id)){
            return Err(SaveError::CorruptChunk);
        }
        if !w.set_witch_records(&records){return Err(SaveError::CorruptChunk);}
    }
    if r.i!=payload.len(){return Err(SaveError::CorruptChunk);}game.versao=VERSION;Ok(())
}
#[cfg(test)]
mod archive_tests {
    use super::*;
    #[test]
    fn records_v95_conditional_and_exact_inner(){
        use crate::{world::World,mobs::{Mob,MobKind},math::Vec3,save};
        let mut w=World::new(733);
        let base=save::game_to_bytes(&w,None,&std::collections::HashMap::new());
        assert_eq!(wrap(base.clone(),[&w]),base);
        let mut m=Mob::new(MobKind::Witch,Vec3::new(8.5,120.,8.5),711);
        m.health=15.;m.witch.drink.begin(Drink::Healing);for _ in 0..12{m.witch.drink.tick();}
        m.effects.apply_java_duration(E::Poison,0,45.);
        m.effects.tick(0.02);
        let rs=snapshot(&[m]);assert!(w.set_witch_records(&rs));
        let bytes=save::game_to_bytes(&w,None,&std::collections::HashMap::new());
        assert_eq!(save_version_of(&bytes),Some(VERSION));assert_eq!(split(&bytes).unwrap().0,base);
        let got=save::game_from_bytes(&bytes).unwrap();assert_eq!(got.world.witch_records(),rs);
        let mut again=Vec::new();assert!(restore(&mut again,&rs));assert_eq!(snapshot(&again),rs);
        assert!(!restore(&mut again,&rs));
        let mut bad=bytes.clone();let i=bad.len()-15;bad[i]^=1;
        assert!(save::game_from_bytes(&bad).is_err());
        let mut malformed=rs.clone();malformed[0].runtime.drink.remaining=33;
        assert!(!w.set_witch_records(&malformed));assert_eq!(w.witch_records(),rs);
        println!("WITCH_V95_OK inner_equal=1 restored=1 duplicate_refused=1 corrupt_refused=1");
    }
}

#[cfg(test)]
mod ranged_goal_tests{
    use super::*;
    #[test]
    fn java_ranged_goal_timer_and_five_tick_visibility(){
        let mut left=0;let mut seen=0;
        assert!(!attack_due(&mut left,&mut seen,true));assert_eq!(left,60);
        for _ in 0..3{assert!(!attack_due(&mut left,&mut seen,true));}
        assert_eq!(seen,4);assert!(!stop_navigation(100.,seen));
        assert!(!attack_due(&mut left,&mut seen,true));assert!(stop_navigation(100.,seen));
        assert!(!stop_navigation(100.001,seen));
        for _ in 0..55{assert!(!attack_due(&mut left,&mut seen,true));}
        assert_eq!(left,1);
        assert!(attack_due(&mut left,&mut seen,true));assert_eq!(left,60);
        // Expired behind wall does not attack; timer restarts next AI tick.
        left=1;assert!(!attack_due(&mut left,&mut seen,false));assert_eq!((left,seen),(0,0));
        assert!(!attack_due(&mut left,&mut seen,true));assert_eq!((left,seen),(60,1));
        println!("WITCH_RANGED_GOAL_OK first_delay=60 visibility_stop=5 radius=10 lost_sight_reset=1 drinking_timer=60");
    }
}

#[cfg(test)]
#[test]
fn witch_projectile_20hz_constants_and_splash_cutoff(){
    use crate::{world::World,math::{Vec3,IVec3},endgame::{Projectile,ProjectileOrigin,WitchImpact,step_witch_splash},mobs::MobKind};
    let mut world=World::new(9);let start=Vec3::new(5.5,150.,5.5);
    world.set_block_quiet(IVec3::new(5,149,5),crate::block::STONE);
    let speed=throw_velocity(Vec3::new(1.,0.,0.),||0.5);assert_eq!(speed,Vec3::new(15.,0.,0.));
    let mut p=Projectile::splash(start,speed,splash_item(E::Poison)).with_origin(ProjectileOrigin::Mob{kind:MobKind::Witch,id:1});
    for _ in 0..4{assert_eq!(step_witch_splash(&mut p,&world,None,&[],0.01),WitchImpact::Flying);assert_eq!(p.pos,start);}
    assert_eq!(step_witch_splash(&mut p,&world,None,&[],0.01),WitchImpact::Flying);
    assert_eq!(p.pos,start+Vec3::new(0.75,0.,0.));assert!((p.vel.x-14.85).abs()<1e-5);assert_eq!(p.vel.y,-1.);
    assert_eq!(step_witch_splash(&mut p,&world,None,&[],0.05),WitchImpact::Flying);
    assert!((p.pos.x-(start.x+0.75+14.85*0.05)).abs()<1e-5);assert!((p.pos.y-(start.y-0.05)).abs()<1e-5);
    assert!((p.vel.y+1.99).abs()<1e-5);
    let spec=PotionSpec{kind:PotionKind::Effect(E::Poison),variant:PotionVariant::Base,splash:false};
    assert_eq!(impact_factor(start,start+Vec3::new(2.,0.,0.),1.8,true,spec),Some(1.));
    assert_eq!(impact_factor(start,start+Vec3::new(2.,0.,0.),1.8,false,spec),Some(0.5));
    assert_eq!(impact_factor(start,start+Vec3::new(3.95,0.,0.),1.8,false,spec),None);
    println!("WITCH_PROJECTILE_OK step=20hz speed=15 air_drag=0.99 gravity=1 direct=1 cutoff_ticks=20");
}
