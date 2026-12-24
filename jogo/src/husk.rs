//! Java 1.21.1 Husk (Zombie.tick / Husk.doHurtTarget).
//! State advances only on an active simulation tick. Natural spawning
//! remains disabled until the real sky/light/placement scheduler is proven.
pub const SUBMERGED_TICKS:i16=600;
pub const CONVERSION_TICKS:i16=300;

/// Vanilla initializes the Zombie water counter to its Java default zero;
/// a dry tick sets it to -1. Conversion keeps running after leaving water.
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(crate) struct Conversion{
    pub wet:i16,
    pub converting:Option<i16>,
    pub clock:f32,
    pub converted:bool,
}
impl Conversion{
    pub fn tick(&mut self,eyes_wet:bool)->bool{
        if let Some(left)=self.converting.as_mut(){
            *left-=1;
            return *left<0;
        }
        if eyes_wet{
            self.wet+=1;
            if self.wet>=SUBMERGED_TICKS{self.converting=Some(CONVERSION_TICKS);}
        }else{self.wet=-1;}
        false
    }
    pub fn advance(&mut self,dt:f32,eyes_wet:bool)->bool{
        if !dt.is_finite()||dt<=0.{return false;}
        self.clock+=dt.min(0.05);
        if self.clock+1e-6<0.05{return false;}
        self.clock=(self.clock-0.05).max(0.);
        self.tick(eyes_wet)
    }
}
/// Java: 140 ticks x floor(effective/regional difficulty). The caller
/// supplies the actual world-clock/chunk-occupation-derived value when
/// the game has one (verified regional clock).
pub fn hunger_ticks(applied_damage:bool,unarmed:bool,effective:Option<f32>)->u32{
    if !applied_damage||!unarmed{return 0;}
    effective.filter(|v|v.is_finite()&&(0. ..=6.75).contains(v)).map_or(0,|v|140*(v as u32))
}
/// Normal play has no regional-difficulty clock (it only exists in the
/// QA timing bench), so gating Hunger on it meant the husk never
/// applied the effect for the player. Fallback by difficulty setting:
/// Easy 140 ticks (7s), Normal 280 (14s), Hard 420 (21s), Peaceful 0.
pub fn hunger_ticks_without_regional_clock(applied_damage:bool,unarmed:bool,difficulty:crate::shell::Difficulty)->u32{
    if !applied_damage||!unarmed{return 0;}
    use crate::shell::Difficulty::*;
    match difficulty{Peaceful=>0,Easy=>140,Normal=>280,Hard=>420}
}

/// Certified early-world interval only. Until day 72,000 age and moon
/// bonuses are zero; occupation cannot exceed total simulated ticks.
/// We use the existing Java regional function at both extrema and
/// return a duration only when the floor is invariant. No assumed
/// chunk membership, no guessed occupation and no late-world fallback.
pub fn hunger_ticks_fresh_bounds(applied:bool,unarmed:bool,difficulty:crate::shell::Difficulty,
    age_upper:u64,occupation_upper:u64)->Option<u32>{
    if !applied||!unarmed{return Some(0);}
    if age_upper>72_000||occupation_upper>72_000{return None;}
    let lo=crate::phantom_attempt::java_regional_difficulty_at(difficulty,0,Some(0));
    let hi=crate::phantom_attempt::java_regional_difficulty_at(difficulty,age_upper,Some(occupation_upper));
    let a=hunger_ticks(true,true,Some(lo));let b=hunger_ticks(true,true,Some(hi));
    (a==b).then_some(a)
}

/// In-memory evidence starts only at an admitted fresh-world creation.
/// The conservative bound double-counts visual age plus simulation time,
/// including sleep/day-length differences, rather than map accelerated
/// sunlight to precise Java occupation. Any uncertain reset expires it.
#[cfg(any(test,feature="qa-husk-fresh-evidence"))]
#[derive(Clone,Debug)]
pub(crate) struct FreshBound{
    elapsed:std::time::Duration,
    visual_seen:u64,
    valid:bool,
}
#[cfg(any(test,feature="qa-husk-fresh-evidence"))]
impl FreshBound{
    fn visual_upper(day:u64,phase:f32)->Option<u64>{
        if !phase.is_finite()||!(0.0..1.0).contains(&phase){return None;}
        day.checked_mul(24_000)?.checked_add((f64::from(phase)*24_000.).ceil()as u64)
    }
    pub(crate) fn new(day:u64,phase:f32)->Option<Self>{
        if day!=0{return None;}
        Some(Self{elapsed:std::time::Duration::ZERO,visual_seen:Self::visual_upper(day,phase)?,valid:true})
    }
    pub(crate) fn invalidate(&mut self){self.valid=false;}
    pub(crate) fn observe(&mut self,dt:f32,day:u64,phase:f32){
        if !self.valid{return;}
        let Some(visual)=Self::visual_upper(day,phase)else{self.invalidate();return;};
        if visual<self.visual_seen{self.invalidate();return;}
        self.visual_seen=visual;
        let Ok(duration)=std::time::Duration::try_from_secs_f32(dt)else{self.invalidate();return;};
        let Some(elapsed)=self.elapsed.checked_add(duration)else{self.invalidate();return;};
        self.elapsed=elapsed;
        if self.bounds(day,phase).is_none(){self.invalidate();}
    }
    fn bounds(&self,day:u64,phase:f32)->Option<(u64,u64)>{
        if !self.valid{return None;}
        let visual=Self::visual_upper(day,phase)?;
        if visual<self.visual_seen{return None;}
        // Round up and allow a partial 20-Hz tick. A chunk receives at
        // most one occupation increment per world tick in the Java rule.
        let occupation=u64::try_from(self.elapsed.as_nanos().div_ceil(50_000_000)).ok()?.checked_add(1)?;
        let age=visual.checked_add(occupation)?;
        (age<=72_000&&occupation<=72_000).then_some((age,occupation))
    }
    pub(crate) fn duration(&self,difficulty:crate::shell::Difficulty,day:u64,phase:f32)->Option<u32>{
        let (age,occupation)=self.bounds(day,phase)?;
        hunger_ticks_fresh_bounds(true,true,difficulty,age,occupation)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_conversion_ticks(){
        let mut s=Conversion::default();assert!(!s.tick(false));assert_eq!(s.wet,-1);
        for _ in 0..600{assert!(!s.tick(true));assert_eq!(s.converting,None);}
        assert!(!s.tick(true));assert_eq!(s.converting,Some(300));
        for _ in 0..300{assert!(!s.tick(false));}
        assert!(s.tick(false));
        let mut initial=Conversion::default();
        for _ in 0..599{assert!(!initial.tick(true));}
        assert_eq!(initial.converting,None);
        assert!(!initial.tick(true));assert_eq!(initial.converting,Some(300));
        let mut reset=Conversion::default();for _ in 0..599{assert!(!reset.tick(true));}
        assert!(!reset.tick(false));assert_eq!(reset.wet,-1);
        println!("HUSK_CONVERSION_RULES_OK dry_reset=-1 submerged=600 countdown=301 continues_dry=1");
    }
    #[test]fn hunger_truncates_before_multiply(){
        assert_eq!(hunger_ticks(true,true,Some(0.75)),0);
        assert_eq!(hunger_ticks(true,true,Some(1.5)),140);
        assert_eq!(hunger_ticks(true,true,Some(2.25)),280);
        assert_eq!(hunger_ticks(true,true,Some(6.75)),840);
        assert_eq!(hunger_ticks(false,true,Some(3.)),0);
        assert_eq!(hunger_ticks(true,false,Some(3.)),0);
        assert_eq!(hunger_ticks(true,true,None),0);
        println!("HUSK_HUNGER_RULES_OK easy=0 normal=140 hard=280 shield=0 armed=0 unknown=0");
    }
    #[test]fn hunger_fallback_by_difficulty_without_regional_clock(){
        use crate::shell::Difficulty::*;
        assert_eq!(hunger_ticks_without_regional_clock(true,true,Peaceful),0);
        assert_eq!(hunger_ticks_without_regional_clock(true,true,Easy),140);
        assert_eq!(hunger_ticks_without_regional_clock(true,true,Normal),280);
        assert_eq!(hunger_ticks_without_regional_clock(true,true,Hard),420);
        assert_eq!(hunger_ticks_without_regional_clock(false,true,Hard),0);
        assert_eq!(hunger_ticks_without_regional_clock(true,false,Hard),0);
        println!("HUSK_HUNGER_FALLBACK_OK peaceful=0 easy=140 normal=280 hard=420 shield=0 armed=0");
    }
}
use crate::{alchemy::{EffectKind,EffectSet},dimension::Dimension,mobs::{Mob,MobKind},save::{SaveError,SaveGame,save_version_of},texpack::crc32,world::World};
pub(crate) const VERSION:u32=103;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{
    pub id:u64,pub rng:u64,pub kind:MobKind,pub state:Conversion,pub effects:EffectSet,
    pub floats:[f32;16],
}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{mobs.iter().filter_map(|m|m.husk_record()).collect()}
pub(crate) fn valid(records:&[Record])->bool{
    if records.len()>256{return false;}
    let mut ids=std::collections::HashSet::new();
    records.iter().all(|r|r.id!=0&&r.rng!=0&&ids.insert(r.id)&&matches!(r.kind,MobKind::Husk|MobKind::Zombie)&&r.state.converted==(r.kind==MobKind::Zombie)
        &&r.state.clock.is_finite()&&(0. ..0.05).contains(&r.state.clock)
        &&(-1..=600).contains(&r.state.wet)&&r.state.converting.map_or(true,|n|(0..=300).contains(&n))
        &&(r.kind!=MobKind::Zombie||r.state.converting.is_none()&&r.state.wet==0&&r.state.clock==0.)
        &&(r.kind!=MobKind::Husk||r.state.converting.is_some()==(r.state.wet==600))
        &&r.floats.into_iter().all(f32::is_finite)&&r.floats[0].abs()<=30_000_010.&&r.floats[2].abs()<=30_000_010.
        &&r.floats[1].abs()<=1_000_000.&&r.floats[7]>0.&&r.floats[7]<=20.
        &&r.floats[8..14].iter().all(|&v|v>=0.)&&r.effects.iter().all(|e|!e.kind.is_instant()&&e.remaining.is_finite()&&e.remaining>0.&&e.tick_accum.is_finite()&&e.tick_accum>=0.))
}
pub(crate) fn restore(mobs:&mut Vec<Mob>,records:&[Record])->bool{
    if !valid(records)||records.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(records.iter().copied().map(Mob::from_husk_record));true
}
fn encode(records:&[Record],out:&mut Vec<u8>){
    out.extend_from_slice(&(records.len()as u16).to_le_bytes());
    for r in records{
        out.extend_from_slice(&r.id.to_le_bytes());out.extend_from_slice(&r.rng.to_le_bytes());
        out.push(u8::from(r.kind==MobKind::Zombie));out.extend_from_slice(&r.state.wet.to_le_bytes());
        out.extend_from_slice(&r.state.converting.unwrap_or(-1).to_le_bytes());out.extend_from_slice(&r.state.clock.to_le_bytes());
        for f in r.floats{out.extend_from_slice(&f.to_le_bytes());}
        out.extend_from_slice(&r.effects.java_periodic_mask().to_le_bytes());out.push(r.effects.len()as u8);
        for e in r.effects.iter(){out.push(e.kind.id());out.push(e.amplifier);out.extend_from_slice(&e.remaining.to_le_bytes());out.extend_from_slice(&e.tick_accum.to_le_bytes());}
    }
}
struct Reader<'a>{bytes:&'a[u8],at:usize}
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8],SaveError>{let end=self.at.checked_add(n).ok_or(SaveError::CorruptChunk)?;let b=self.bytes.get(self.at..end).ok_or(SaveError::Truncated)?;self.at=end;Ok(b)}
    fn u8(&mut self)->Result<u8,SaveError>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->Result<u16,SaveError>{Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))}
    fn u32(&mut self)->Result<u32,SaveError>{Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn u64(&mut self)->Result<u64,SaveError>{Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))}
    fn f32(&mut self)->Result<f32,SaveError>{Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn records(&mut self)->Result<Vec<Record>,SaveError>{
        let n=self.u16()?as usize;if n==0||n>256{return Err(SaveError::CorruptChunk);}
        let mut rows=Vec::with_capacity(n);
        for _ in 0..n{
            let id=self.u64()?;let rng=self.u64()?;
            let kind=match self.u8()?{0=>MobKind::Husk,1=>MobKind::Zombie,_=>return Err(SaveError::CorruptChunk)};
            let wet=i16::from_le_bytes(self.take(2)?.try_into().unwrap());
            let counter=i16::from_le_bytes(self.take(2)?.try_into().unwrap());
            let converting=if counter== -1{None}else if counter>=0{Some(counter)}else{return Err(SaveError::CorruptChunk)};
            let state=Conversion{wet,converting,clock:self.f32()?,converted:kind==MobKind::Zombie};
            let mut floats=[0.;16];for f in &mut floats{*f=self.f32()?;}
            let mask=self.u32()?;let count=self.u8()?;if count>17{return Err(SaveError::CorruptChunk);}
            let mut effects=EffectSet::new();
            for _ in 0..count{
                let k=EffectKind::from_id(self.u8()?).ok_or(SaveError::CorruptChunk)?;let amp=self.u8()?;let dur=self.f32()?;let phase=self.f32()?;
                if k.is_instant()||effects.has(k)||!dur.is_finite()||dur<=0.||!phase.is_finite()||phase<0.{return Err(SaveError::CorruptChunk);}
                effects.restore(k,amp,dur,phase);
            }
            if !effects.restore_java_periodic_mask(mask){return Err(SaveError::CorruptChunk);}
            rows.push(Record{id,rng,kind,state,effects,floats});
        }
        if !valid(&rows){return Err(SaveError::CorruptChunk);}Ok(rows)
    }
}
pub(crate) fn wrap(mut base:Vec<u8>,worlds:impl IntoIterator<Item=impl std::borrow::Borrow<World>>)->Vec<u8>{
    let mut payload=b"HSK1".to_vec();payload.push(0);let mut n=0;
    for w in worlds{let w=w.borrow();if w.husk_records().is_empty(){continue;}
        n+=1;payload.push(w.dimension.id());encode(w.husk_records(),&mut payload);}
    if n==0{return base;}payload[4]=n;
    let inner=save_version_of(&base).unwrap();
    base.truncate(base.len()-4);base.extend_from_slice(&payload);base.extend_from_slice(&(payload.len()as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(b"HSF1");base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());base
}
pub(crate) fn split(bytes:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,checksum)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let footer=body.len()-12;if &body[footer+8..]!=b"HSF1"{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
    if n<5||n>3*256*300+32{return Err(SaveError::CorruptChunk);}
    let at=footer.checked_sub(n).filter(|&x|x>=8).ok_or(SaveError::CorruptChunk)?;
    let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());if inner==VERSION{return Err(SaveError::CorruptChunk);}
    let mut base=body[..at].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
    Ok((base,&body[at..footer]))
}
pub(crate) fn restore_save(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{bytes:payload,at:0};if r.take(4)?!=b"HSK1"{return Err(SaveError::CorruptChunk);}
    let n=r.u8()?;if !(1..=3).contains(&n){return Err(SaveError::CorruptChunk);}
    let mut seen=std::collections::HashSet::new();
    for _ in 0..n{
        let d=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if !seen.insert(d.id()){return Err(SaveError::CorruptChunk);}
        let rows=r.records()?;
        let (w,villagers)=if game.dimension==d{(&mut game.world,&game.village_mobs)}
            else{let x=game.others.iter_mut().find(|x|x.dimension==d).ok_or(SaveError::CorruptChunk)?;(&mut x.world,&x.village_mobs)};
        let farm=w.farm_records();
        if rows.iter().any(|r|villagers.iter().any(|m|m.id==r.id)||farm.iter().any(|m|m.id==r.id)
            ||w.squid_records().iter().any(|m|m.id==r.id)||w.wolf_records().iter().any(|m|m.id==r.id)
            ||w.armadillo_records().iter().any(|m|m.id==r.id)||w.witch_records().iter().any(|m|m.id==r.id)||w.slime_records().iter().any(|m|m.id==r.id)){return Err(SaveError::CorruptChunk);}
        if !w.set_husk_records(&rows){return Err(SaveError::CorruptChunk);}
    }
    if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}game.versao=VERSION;Ok(())
}

#[cfg(test)]
#[test]
fn husk_v103_wraps_v100_and_refuses_corruption(){
    use crate::{save,math::Vec3};
    let mut w=World::new(903);
    let slime=Mob::new_slime(MobKind::Slime,Vec3::new(5.5,150.,5.5),10001,4).unwrap();
    assert!(w.set_qa_slimes(&[slime]));
    let base=save::game_to_bytes(&w,None,&Default::default());assert_eq!(save_version_of(&base),Some(100));
    let mut h=Mob::new(MobKind::Husk,Vec3::new(7.5,150.,7.5),10301);
    h.health=12.;h.husk.wet=600;h.husk.converting=Some(123);h.husk.clock=0.025;
    assert!(w.set_qa_husks(&[h]));let rows=w.husk_records().to_vec();
    let bytes=save::game_to_bytes(&w,None,&Default::default());assert_eq!(save_version_of(&bytes),Some(103));
    assert_eq!(split(&bytes).unwrap().0,base);
    let got=save::game_from_bytes(&bytes).unwrap();assert_eq!(got.world.husk_records(),rows);
    let mut restored=Vec::new();assert!(restore(&mut restored,&rows));assert_eq!(snapshot(&restored),rows);
    assert!(w.set_qa_husks(&[]));assert_eq!(save::game_to_bytes(&w,None,&Default::default()),base);
    let mut corrupt=bytes.clone();let at=corrupt.len()-15;corrupt[at]^=2;assert!(save::game_from_bytes(&corrupt).is_err());
    let mut invalid=rows.clone();invalid[0].state.converting=Some(301);assert!(!w.set_husk_records(&invalid));
    println!("HUSK_V103_OK prior=100 exact=1 restored=1 corruption_refused=1 removal=1");
}

#[cfg(test)]
#[test]
fn husk_local_zombie_loot_player_gate(){
    use crate::{item::{ItemRegistry,ITEM_ROTTEN_FLESH,ITEM_IRON_INGOT,ITEM_CARROT,ITEM_POTATO},vanilla_data::load_from_path};
    let tmp=std::env::temp_dir().join(format!("tc-husk-loot-{}",std::process::id()));
    let root=tmp.join("data/minecraft/loot_table/entities");std::fs::create_dir_all(&root).unwrap();
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(tmp.clone());
    let fixture=r#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:rotten_flesh","functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":0,"max":2}}]}]},{"rolls":1,"conditions":[{"condition":"minecraft:killed_by_player"},{"condition":"minecraft:random_chance","chance":0.025}],"entries":[{"type":"minecraft:item","name":"minecraft:iron_ingot"},{"type":"minecraft:item","name":"minecraft:carrot"},{"type":"minecraft:item","name":"minecraft:potato"}]}]}"#;
    std::fs::write(root.join("husk.json"),fixture).unwrap();
    let data=load_from_path(&tmp).unwrap();let registry=ItemRegistry::new();let table=data.mob_loot(MobKind::Husk).unwrap();
    let rare=[ITEM_IRON_INGOT,ITEM_CARROT,ITEM_POTATO];let mut count=0;
    for seed in 1..=1024{
        let mut ctx=crate::vanilla_loot::LootContext::new(seed);
        assert!(data.roll_loot(table,&ctx,&registry).iter().all(|d|d.item==ITEM_ROTTEN_FLESH&&d.count<=2));
        ctx.killed_by_player=true;let drops=data.roll_loot(table,&ctx,&registry);
        assert!(drops.iter().all(|d|d.item==ITEM_ROTTEN_FLESH&&d.count<=2||rare.contains(&d.item)&&d.count==1));
        count+=drops.iter().filter(|d|rare.contains(&d.item)).count();
    }
    assert!(count>0);
    println!("HUSK_LOCAL_LOOT_OK seeds=1024 player_gate=1 rare_pool=1");
}

#[cfg(test)]
#[test]
fn husk_fresh_bound_is_exact_only_over_proven_interval(){
    use crate::shell::Difficulty::*;
    for (mode,expect)in [(Peaceful,0),(Easy,0),(Normal,140),(Hard,280)]{
        for age in [0,1,24_000,48_000,72_000]{
            for occ in [0,1,150,24_000,48_000,72_000]{
                assert_eq!(hunger_ticks_fresh_bounds(true,true,mode,age,occ),Some(expect));
                let actual=crate::phantom_attempt::java_regional_difficulty_at(mode,age,Some(occ));
                assert_eq!(hunger_ticks(true,true,Some(actual)),expect);
            }
        }
        assert_eq!(hunger_ticks_fresh_bounds(true,true,mode,72_001,0),None);
        assert_eq!(hunger_ticks_fresh_bounds(true,true,mode,0,72_001),None);
    }
    assert_eq!(hunger_ticks_fresh_bounds(false,true,Hard,0,0),Some(0));assert_eq!(hunger_ticks_fresh_bounds(true,false,Hard,0,0),Some(0));
    let mut fresh=FreshBound::new(0,0.08).unwrap();assert_eq!(fresh.duration(Normal,0,0.08),Some(140));
    fresh.observe(0.05,0,0.08);assert_eq!(fresh.duration(Hard,1,0.),Some(280));
    assert_eq!(fresh.duration(Normal,3,0.),None);
    fresh.observe(0.05,0,0.07);assert_eq!(fresh.duration(Normal,0,0.08),None);
    assert!(FreshBound::new(1,0.07).is_none());
    let mut fresh=FreshBound::new(0,0.).unwrap();fresh.observe(f32::NAN,0,0.);assert_eq!(fresh.duration(Normal,0,0.),None);
    let mut fresh=FreshBound::new(0,0.).unwrap();fresh.observe(3600.,0,0.);assert_eq!(fresh.duration(Normal,0,0.),None);
    let mut fresh=FreshBound::new(0,0.).unwrap();fresh.invalidate();assert_eq!(fresh.duration(Normal,0,0.),None);
    println!("HUSK_FRESH_BOUND_OK points=120 early_easy=0 normal=140 hard=280 unknown=none blocked=0 backward=refused expired=refused");
}
