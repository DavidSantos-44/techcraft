//! Isolated adult armadillo QA. Mojang Java 1.20.5: hiding head/feet after threat,
 //! four clear seconds before unrolling, scute from brushing; range, HP,
 //! exact brush wear, periodic shedding and breeding are not yet locally calibrated.
use crate::{item::{ItemStack,ItemRegistry,ITEM_BRUSH,ITEM_ARMADILLO_SCUTE},math::{Aabb,Vec3},mobs::{Mob,MobKind},survival::SurvivalState};
pub const CAP:usize=1024;
pub const HEALTH:f32=12.; // candidate
pub const CLEAR_SECS:f32=4.; // Java 1.20.5 changelog
pub const THREAT_RANGE:f32=7.; // QA candidate; Yarn 1.21.1 unmapped range
pub const BRUSH_DURABILITY:u16=64; // QA candidate, four brushes reported in Java snapshot
pub const BRUSH_WEAR:u16=16;
pub fn brush_held(mob:&Mob,state:&mut SurvivalState,registry:&ItemRegistry)->Option<ItemStack>{
    let held=state.inventory.held()?;
    if mob.kind!=MobKind::Armadillo||mob.eco_id.is_some()||mob.health<=0.||mob.is_juvenile()||
        held.item!=ITEM_BRUSH||held.count!=1||held.durability.unwrap_or(0)==0{return None;}
    crate::survival::damage_held_tool_points(state,registry,BRUSH_WEAR);
    Some(ItemStack::new(registry,ITEM_ARMADILLO_SCUTE,1))
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct ArmadilloRecord{
    pub id:u64,pub rng:u64,pub pos:Vec3,pub yaw:f32,pub health:f32,pub roll_left:f32,pub juvenile_ticks:u16,pub cooldown_ticks:u16,
}
pub fn valid(rows:&[ArmadilloRecord])->bool{
    let mut ids=std::collections::HashSet::new();
    rows.len()<=CAP&&rows.iter().all(|r|r.id!=0&&r.rng!=0&&ids.insert(r.id)
        &&r.pos.x.abs()<30_000_000.&&r.pos.z.abs()<30_000_000.
        &&(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&r.pos.y)
        &&r.yaw.is_finite()&&r.health.is_finite()&&r.health>0.&&r.health<=HEALTH
        &&r.roll_left.is_finite()&&(0.0..=CLEAR_SECS).contains(&r.roll_left)
        &&!(r.juvenile_ticks>0&&r.cooldown_ticks>0)&&u64::from(r.juvenile_ticks)<=crate::breeding::GROW_TICKS
        &&u64::from(r.cooldown_ticks)<=crate::breeding::COOLDOWN_TICKS)
}
pub fn snapshot(mobs:&[Mob],now:u64)->Vec<ArmadilloRecord>{mobs.iter().filter_map(|m|m.armadillo_record(now)).collect()}
pub fn restore(mobs:&mut Vec<Mob>,rows:&[ArmadilloRecord],now:u64)->bool{
    if !valid(rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(rows.iter().copied().map(|r|Mob::from_armadillo_record(r,now)));true
}
pub fn encode(rows:&[ArmadilloRecord])->Option<Vec<u8>>{
    if !valid(rows){return None;}
    let mut rows=rows.to_vec();rows.sort_unstable_by_key(|r|r.id);
    let ages=rows.iter().any(|r|r.juvenile_ticks>0||r.cooldown_ticks>0);
    let mut out=Vec::with_capacity(6+rows.len()*if ages{44}else{40});out.extend_from_slice(if ages{b"ARD2"}else{b"ARD1"});out.extend_from_slice(&(rows.len()as u16).to_le_bytes());
    for r in rows{for v in [r.id,r.rng]{out.extend_from_slice(&v.to_le_bytes());}
        for v in [r.pos.x,r.pos.y,r.pos.z,r.yaw,r.health,r.roll_left]{out.extend_from_slice(&v.to_le_bytes());}
        if ages{out.extend_from_slice(&r.juvenile_ticks.to_le_bytes());out.extend_from_slice(&r.cooldown_ticks.to_le_bytes());}}
    Some(out)
}
pub fn decode(data:&[u8])->Option<Vec<ArmadilloRecord>>{
    let ages=match data.get(..4)?{b"ARD1"=>false,b"ARD2"=>true,_=>return None};let len=if ages{44}else{40};
    let n=u16::from_le_bytes(data.get(4..6)?.try_into().ok()?)as usize;if n>CAP||data.len()!=6+len*n{return None;}
    let mut rows=Vec::with_capacity(n);let mut previous=0;
    for row in data[6..].chunks_exact(len){
        let id=u64::from_le_bytes(row[..8].try_into().ok()?);if id<=previous{return None;}previous=id;
        let f=|i|f32::from_le_bytes(row[i..i+4].try_into().unwrap());
        rows.push(ArmadilloRecord{id,rng:u64::from_le_bytes(row[8..16].try_into().ok()?),
            pos:Vec3::new(f(16),f(20),f(24)),yaw:f(28),health:f(32),roll_left:f(36),juvenile_ticks:if ages{u16::from_le_bytes(row[40..42].try_into().ok()?)}else{0},
            cooldown_ticks:if ages{u16::from_le_bytes(row[42..44].try_into().ok()?)}else{0}});
    }
    (valid(&rows)&&ages==rows.iter().any(|r|r.juvenile_ticks>0||r.cooldown_ticks>0)).then_some(rows)
}

/// Called only by the real simulation; no new scan when the world has no tatu.
pub fn update_threats(mobs:&mut [Mob],world:&crate::world::World,player_pos:Vec3,player_threat:bool,dt:f32){
    update_threats_with_extra(mobs,world,player_pos,player_threat,dt,std::iter::empty());
}
/// Vanilla 1.21.1 undead tag includes Wither and Phantom in addition
/// to the skeletons/zombies tags. Those two live in separate App systems.
/// Keep the existing QA scan radius and cadence; no new numeric claims.
pub fn update_threats_with_extra(mobs:&mut [Mob],world:&crate::world::World,player_pos:Vec3,player_threat:bool,dt:f32,extra:impl IntoIterator<Item=Vec3>){
    update_threats_inner(mobs,world,player_pos,player_threat,dt,extra,|_|false,|_|false);
}
// G62 binary leash eligibility only; ordinary App supplies the exact
// world and active body qualifier. No changes to threat radius, cadence
// or undead list.
#[cfg(feature="qa-armadillo-ordinary-leash")]
pub(crate) fn update_threats_with_ordinary_leash(
    mobs:&mut [Mob],world:&crate::world::World,player_pos:Vec3,player_threat:bool,dt:f32,
    extra:impl IntoIterator<Item=Vec3>,guard:impl Fn(&Mob)->bool
){
    update_threats_inner(mobs,world,player_pos,player_threat,dt,extra,guard,|_|false);
}
// G62 source tag membership only; ordinary eligibility is supplied by App.
#[cfg(feature="qa-armadillo-ordinary-undead")]
pub(crate) fn update_threats_with_ordinary_undead(
    mobs:&mut [Mob],world:&crate::world::World,player_pos:Vec3,player_threat:bool,dt:f32,
    extra:impl IntoIterator<Item=Vec3>,guard:impl Fn(&Mob)->bool
){
    update_threats_inner(mobs,world,player_pos,player_threat,dt,extra,|m|guard(m)&&m.leash.is_some(),&guard);
}
#[cfg(feature="qa-armadillo-ordinary-undead")]
fn source_undead_addition(kind:MobKind)->bool{
    matches!(kind,MobKind::Husk|MobKind::Drowned|MobKind::ZombieVillager|MobKind::Stray|MobKind::Bogged|MobKind::Zoglin)
}
fn update_threats_inner(
    mobs:&mut [Mob],world:&crate::world::World,player_pos:Vec3,player_threat:bool,dt:f32,
    extra:impl IntoIterator<Item=Vec3>,ordinary_leash_guard:impl Fn(&Mob)->bool,ordinary_undead_guard:impl Fn(&Mob)->bool
){
    if !mobs.iter().any(|m|m.kind==MobKind::Armadillo){return;}
    // No additional scan without an eligible target. Keep legacy list and
    // all numeric threat/cadence code intact.
    #[cfg(feature="qa-armadillo-ordinary-undead")]
    let additions:Vec<Vec3>=if mobs.iter().any(|m|m.kind==MobKind::Armadillo&&m.health>0.&&ordinary_undead_guard(m)){
        mobs.iter().filter(|m|m.health>0.&&source_undead_addition(m.kind)&&world.is_resident(m.pos.block_pos())).map(|m|m.pos).collect()
    }else{Vec::new()};
    #[cfg(not(feature="qa-armadillo-ordinary-undead"))]
    let _=&ordinary_undead_guard;
    #[cfg(not(feature="qa-armadillo-threat-contract"))]
    let undead:Vec<Vec3>=mobs.iter().filter(|m|m.health>0.&&legacy_undead(m.kind)).map(|m|m.pos).chain(extra).collect();
    #[cfg(feature="qa-armadillo-threat-contract")]
    let (undead,source_undead)={
        let selected=mobs.iter().any(Mob::armadillo_source_threat_selected);
        let mut old=Vec::new();let mut source=Vec::new();
        for m in mobs.iter().filter(|m|m.health>0.){
            if legacy_undead(m.kind){old.push(m.pos);}
            if selected&&source_undead_kind(m.kind)&&world.is_resident(m.pos.block_pos()){source.push(m.pos);}
        }
        for p in extra{old.push(p);if selected{source.push(p);}}
        (old,source)
    };
    for mob in mobs.iter_mut().filter(|m|m.kind==MobKind::Armadillo&&m.health>0.){
        if !world.is_resident(mob.pos.block_pos())||(mob.pos-player_pos).length()>80.{continue;}
        let bb=mob.aabb();let lower=Vec3::new(0.,0.1,0.);
        let grounded=crate::physics::aabb_collides(world,Aabb{min:bb.min-lower,max:bb.max-lower})
            // Same bounded fluid surface/AABB query as the player, not just
            // the cell containing the center of its feet; no flow computed.
            &&!crate::fluid::water_contact(world,bb,false).0;
        let near=|p:Vec3|(p-mob.pos).length()<=THREAT_RANGE;
        #[cfg(feature="qa-armadillo-threat-contract")]
        let nearby=if mob.armadillo_source_threat_selected(){&source_undead}else{&undead};
        #[cfg(not(feature="qa-armadillo-threat-contract"))]
        let nearby=&undead;
        let threat=mob.hurt_timer>0.||player_threat&&near(player_pos)||nearby.iter().any(|&p|near(p));
        #[cfg(feature="qa-armadillo-threat-contract")]
        let grounded=grounded&&(!mob.armadillo_source_threat_selected()||
            mob.leash.is_none()&&mob.state!=crate::mobs::MobState::Flee);
        #[cfg(feature="qa-armadillo-ordinary-undead")]
        let threat=threat||(ordinary_undead_guard(mob)&&additions.iter().any(|&p|near(p)));
        mob.armadillo_threat_tick(threat,grounded&&!ordinary_leash_guard(mob),dt.min(0.05));
    }
}

// Factual Java 1.21.1 tag membership, not the generic damage predicate.
// Separate legacy and selected lists so unmarked bodies remain unchanged.
fn legacy_undead(kind:MobKind)->bool{
    matches!(kind,MobKind::Zombie|MobKind::PigZombie|MobKind::Skeleton|MobKind::WitherSkeleton)
}
#[cfg(feature="qa-armadillo-threat-contract")]
fn source_undead_kind(kind:MobKind)->bool{
    legacy_undead(kind)||matches!(kind,MobKind::Husk|MobKind::Drowned|MobKind::ZombieVillager
        |MobKind::Stray|MobKind::Bogged|MobKind::Zoglin)
}

// Source-verified raw shell adjustment for the explicitly selected
// rolled body. This does not claim a shared damage window, source
// attribution, environmental damage, or hit animation at zero HP loss.
#[cfg(feature="qa-armadillo-source-shell")]
pub(crate) fn source_shell_raw(mob:&Mob,raw:f32)->f32{
    if mob.armadillo_source_threat_selected()&&mob.armadillo_rolled(){
        ((raw-1.)/2.).max(0.)
    }else{raw}
}

// Isolated admission before inventory debit: the historical archive
// cap is an engine safety invariant, not a Java gameplay rule.
#[cfg(feature="qa-armadillo-brush-atomic")]
pub(crate) fn brush_selected_atomic(mob:&Mob,state:&mut SurvivalState,registry:&ItemRegistry,
    drops:&mut Vec<crate::drops::DroppedItem>)->Option<()>{
    use crate::drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive};
    let held=state.inventory.held()?;
    if !mob.armadillo_source_threat_selected()||mob.kind!=MobKind::Armadillo||mob.eco_id.is_some()
        ||!mob.health.is_finite()||mob.health<=0.||mob.is_juvenile()
        ||held.item!=ITEM_BRUSH||held.count!=1||held.durability.unwrap_or(0)==0
        ||!crate::item::persistable_stack(held,registry)
        ||drops.len()>=DROP_ARCHIVE_LIMIT||validate_archive(drops,registry).is_err(){return None;}
    let scute=ItemStack::new(registry,ITEM_ARMADILLO_SCUTE,1);
    let drop=DroppedItem::new(scute,mob.pos+Vec3::new(0.,0.45,0.),Vec3::new(0.,1.8,0.));
    validate_archive(std::slice::from_ref(&drop),registry).ok()?;
    crate::survival::damage_held_tool_points(state,registry,BRUSH_WEAR);
    drops.push(drop);Some(())
}

// G64 source-supported 16-wear ground-drop transaction, independent of the
// signed scute clock. Caller proves actual ordinary active-body ray input.
#[cfg(feature="qa-armadillo-ordinary-interactions")]
pub(crate) fn brush_ordinary_atomic(mob:&Mob,state:&mut SurvivalState,registry:&ItemRegistry,
    drops:&mut Vec<crate::drops::DroppedItem>)->Option<()>{
    use crate::drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive};
    let held=state.inventory.held()?;
    if mob.kind!=MobKind::Armadillo||mob.eco_id.is_some()||mob.id==0
        ||!mob.health.is_finite()||mob.health<=0.||mob.is_juvenile()
        ||held.item!=ITEM_BRUSH||held.count!=1||held.durability.unwrap_or(0)==0
        ||!crate::item::persistable_stack(held,registry)
        ||drops.len()>=DROP_ARCHIVE_LIMIT||validate_archive(drops,registry).is_err(){return None;}
    let scute=ItemStack::new(registry,ITEM_ARMADILLO_SCUTE,1);
    let drop=DroppedItem::new(scute,mob.pos+Vec3::new(0.,0.45,0.),Vec3::new(0.,1.8,0.));
    validate_archive(std::slice::from_ref(&drop),registry).ok()?;
    crate::survival::damage_held_tool_points(state,registry,BRUSH_WEAR);
    drops.push(drop);Some(())
}

// G63 source-verified raw scalar for an already rolled body.
// Ordinary App explicitly admits only standard Survival melee here;
// no change to threat timing, projectiles, mace or other damage routes.
#[cfg(feature="qa-armadillo-ordinary-shell-melee")]
pub(crate) fn ordinary_shell_raw_melee(mob:&Mob,raw:f32)->f32{
    if mob.kind==MobKind::Armadillo&&mob.armadillo_rolled(){((raw-1.)/2.).max(0.)}else{raw}
}

#[cfg(all(test,feature="qa-armadillo-ordinary-shell-melee"))]
#[test]
fn ordinary_armadillo_shell_raw_melee_exact(){
    let mut m=Mob::new(MobKind::Armadillo,Vec3::new(1.,150.,1.),901);
    assert_eq!(ordinary_shell_raw_melee(&m,5.),5.);
    m.armadillo_threat_tick(true,true,0.05);assert!(m.armadillo_rolled());
    for (raw,want) in [(0.,0.),(0.5,0.),(1.,0.),(1.5,0.25),(2.,0.5),(5.,2.),(10.,4.5)]{
        assert_eq!(ordinary_shell_raw_melee(&m,raw),want);
    }
    println!("ARMADILLO_ORDINARY_SHELL_RAW_OK subtract_1_divide_2=1 clamp=1 unrolled=1");
}
