//! Selected factual Java 1.21.1 MOB_SPAWN_EQUIPMENT provider. Separate
//! from legacy six-entry EnchantSet, which cannot represent this full
//! pool. Source data/ordered tags: 52023199989, 52024703682, 52025812359, 52026327927.
//! Actual equipment ownership/combat/drop integration must consume this
//! typed result; never silently map a missing enchantment to another ID.
use crate::{item::{ItemId,ItemRegistry,ItemStack,ITEM_BOW,ITEM_IRON_HELMET},slime_spawn::{self,NaturalDraws}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Gear{Bow,IronHelmet}
impl Gear{
    pub(crate) fn item(self)->ItemId{match self{Self::Bow=>ITEM_BOW,Self::IronHelmet=>ITEM_IRON_HELMET}}
    fn enchantability(self)->u32{match self{Self::Bow=>1,Self::IronHelmet=>9}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub(crate) enum Kind{Protection,FireProtection,BlastProtection,ProjectileProtection,Respiration,AquaAffinity,Unbreaking,Power,Punch,Flame,Infinity}
#[cfg(feature="qa-skeleton-trap-player-helmet")]
pub(crate) fn living_burning_ticks(ticks:u32,fire_protection:u8)->u32{
    // 1.21.1 LivingEntity.igniteForTicks multiplies the burning_time
    // attribute and ceils before Entity max assignment. The effect's
    // level-based value is f32, then converted to the attribute double.
    let level=fire_protection.min(4);let modif=if level==0{0.}else{-0.15_f32+(-0.15_f32)*f32::from(level-1)};
    (f64::from(ticks)*(1.+f64::from(modif))).ceil().clamp(0.,u32::MAX as f64)as u32
}
impl Kind{
    #[cfg(feature="qa-skeleton-trap-items")]
    pub(crate) const TOOLTIP_ORDER:[Kind;11]=[Kind::Power,Kind::Flame,Kind::Punch,Kind::Protection,Kind::BlastProtection,Kind::FireProtection,Kind::ProjectileProtection,Kind::Respiration,Kind::AquaAffinity,Kind::Unbreaking,Kind::Infinity];
    #[cfg(feature="qa-skeleton-trap-items")]
    pub(crate) fn tooltip_label(self)->(&'static str,&'static str){match self{
        Self::Power=>("enchantment.minecraft.power","Força"),Self::Flame=>("enchantment.minecraft.flame","Chama"),Self::Punch=>("enchantment.minecraft.punch","Impacto"),
        Self::Protection=>("enchantment.minecraft.protection","Proteção"),Self::BlastProtection=>("enchantment.minecraft.blast_protection","Proteção contra explosões"),
        Self::FireProtection=>("enchantment.minecraft.fire_protection","Proteção contra fogo"),Self::ProjectileProtection=>("enchantment.minecraft.projectile_protection","Proteção contra projéteis"),
        Self::Respiration=>("enchantment.minecraft.respiration","Respiração"),Self::AquaAffinity=>("enchantment.minecraft.aqua_affinity","Afinidade aquática"),
        Self::Unbreaking=>("enchantment.minecraft.unbreaking","Inquebrável"),Self::Infinity=>("enchantment.minecraft.infinity","Infinidade"),
    }}
    const ALL:[Self;11]=[Self::Protection,Self::FireProtection,Self::BlastProtection,Self::ProjectileProtection,Self::Respiration,Self::AquaAffinity,Self::Unbreaking,Self::Power,Self::Punch,Self::Flame,Self::Infinity];
    fn spec(self)->Spec{match self{
        Self::Protection=>Spec::new(10,4,1,11,12,11,1),
        Self::FireProtection=>Spec::new(5,4,10,8,18,8,1),
        Self::BlastProtection=>Spec::new(2,4,5,8,13,8,1),
        Self::ProjectileProtection=>Spec::new(5,4,3,6,9,6,1),
        Self::Respiration=>Spec::new(2,3,10,10,40,10,0),
        Self::AquaAffinity=>Spec::new(2,1,1,0,41,0,0),
        Self::Unbreaking=>Spec::new(5,3,5,8,55,8,0),
        Self::Power=>Spec::new(10,5,1,10,16,10,0),
        Self::Punch=>Spec::new(2,2,12,20,37,20,0),
        Self::Flame=>Spec::new(2,1,20,0,50,0,0),
        Self::Infinity=>Spec::new(1,1,20,0,50,0,0),
    }}
    fn supported(self,gear:Gear)->bool{match gear{
        Gear::IronHelmet=>(self as u8)<=Self::Unbreaking as u8,
        Gear::Bow=>(self as u8)>=Self::Unbreaking as u8,
    }}
    fn compatible(self,other:Self)->bool{
        self!=other&&!(self.spec().exclusive!=0&&self.spec().exclusive==other.spec().exclusive)
    }
}
#[derive(Clone,Copy)]
struct Spec{weight:u32,max:u8,min_base:u32,min_step:u32,max_base:u32,max_step:u32,exclusive:u8}
impl Spec{
    const fn new(weight:u32,max:u8,min_base:u32,min_step:u32,max_base:u32,max_step:u32,exclusive:u8)->Self{Self{weight,max,min_base,min_step,max_base,max_step,exclusive}}
    fn level(self,power:u32)->Option<u8>{
        (1..=self.max).rev().find(|&n|{let n=u32::from(n-1);(self.min_base+self.min_step*n..=self.max_base+self.max_step*n).contains(&power)})
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Levels([u8;11]);
impl Levels{
    pub(crate) fn level(self,k:Kind)->u8{self.0[k as usize]}
    pub(crate) fn iter(self)->impl Iterator<Item=(Kind,u8)>{Kind::ALL.into_iter().zip(self.0).filter(|(_,l)|*l>0)}
    pub(crate) fn valid(self,gear:Gear)->bool{
        for(k,l)in self.iter(){if !k.supported(gear)||l>k.spec().max||self.iter().any(|(other,_)|other!=k&&!k.compatible(other)){return false}}true
    }
    pub(crate) fn bytes(self)->[u8;11]{self.0}
    pub(crate) fn from_bytes(gear:Gear,b:[u8;11])->Option<Self>{let v=Self(b);v.valid(gear).then_some(v)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Roll{pub gear:Gear,pub cost:u32,pub modified:u32,pub levels:Levels}
impl Roll{
    pub(crate) fn base_stack(self,items:&ItemRegistry)->ItemStack{ItemStack::new(items,self.gear.item(),1)}
}
fn bounded(draw:&mut impl NaturalDraws,n:u32)->Option<u32>{let v=draw.bounded(n)?;(v<n).then_some(v)}
fn unit(draw:&mut impl NaturalDraws)->Option<f32>{let v=draw.unit()?;(0.0..1.0).contains(&v).then_some(v)}
fn candidates(gear:Gear,power:u32)->Vec<(Kind,u8)>{
    Kind::ALL.into_iter().filter(|&k|k.supported(gear)).filter_map(|k|k.spec().level(power).map(|l|(k,l))).collect()
}
fn choose(rows:&[(Kind,u8)],draw:&mut impl NaturalDraws)->Option<(Kind,u8)>{
    let total=rows.iter().map(|(k,_)|k.spec().weight).sum();if total==0{return None}
    let mut n=bounded(draw,total)?;
    for &(k,l) in rows{let weight=k.spec().weight;if n<weight{return Some((k,l))}n-=weight;}None
}
pub(crate) fn roll(gear:Gear,effective:f32,draw:&mut impl NaturalDraws)->Option<Roll>{
    if !effective.is_finite()||!(0.0..=6.75).contains(&effective){return None}
    let special=slime_spawn::special_multiplier(effective)?;
    let max=(17.0_f32*special)as u32;
    let cost=5+bounded(draw,max+1)?;
    let enchantability=gear.enchantability();let bound=enchantability/4+1;
    let power=cost+1+bounded(draw,bound)?+bounded(draw,bound)?;
    let delta=(unit(draw)?+unit(draw)?-1.)*0.15_f32;
    let modified=((power as f32)+(power as f32)*delta).round().max(1.)as u32;
    let mut rows=candidates(gear,modified);let mut levels=Levels::default();
    if !rows.is_empty(){
        let(mut k,mut l)=choose(&rows,draw)?;levels.0[k as usize]=l;
        let mut continuation=modified;
        loop{
            if bounded(draw,50)?>continuation{break;}
            rows.retain(|(candidate,_)|candidate.compatible(k));
            if rows.is_empty(){break}
            (k,l)=choose(&rows,draw)?;levels.0[k as usize]=l;
            continuation/=2;
        }
    }
    levels.valid(gear).then_some(Roll{gear,cost,modified,levels})
}

#[cfg(feature="qa-skeleton-trap-gear-native")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct NativeGear{
    bow:ItemStack,bow_levels:Levels,
    helmet:Option<ItemStack>,helmet_levels:Levels,
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum HelmetTick{NotSun,Absent,Protected,Broke}
#[cfg(feature="qa-skeleton-trap-gear-native")]
impl NativeGear{
    fn new(items:&ItemRegistry,effective:f32,order:[Gear;2],draw:&mut impl NaturalDraws)->Option<Self>{
        // Caller supplies the audited slot order. Each provider consumes
        // its own source sequence; both distinct slots must be present.
        if order[0]==order[1]{return None}
        let first=roll(order[0],effective,draw)?;let second=roll(order[1],effective,draw)?;
        let (bow,helmet)=if first.gear==Gear::Bow{(first,second)}else{(second,first)};
        Some(Self{bow:bow.base_stack(items),bow_levels:bow.levels,
            helmet:Some(helmet.base_stack(items)),helmet_levels:helmet.levels})
    }
    pub(crate) fn bow(&self)->(ItemStack,Levels){(self.bow,self.bow_levels)}
    pub(crate) fn helmet(&self)->Option<(ItemStack,Levels)>{self.helmet.map(|h|(h,self.helmet_levels))}
    /// Actual helmet stack loses 0 or 1 durability on a positive
    /// source sunlight candidate. Java's direct damage-value write does
    /// not run the ordinary tool Unbreaking event. The breaking tick
    /// still blocks ignition because the slot was occupied at its start.
    fn sunlight(&mut self,source_sun:bool,draw:&mut impl NaturalDraws)->Option<HelmetTick>{
        if !source_sun{return Some(HelmetTick::NotSun)}
        let Some(mut h)=self.helmet else{return Some(HelmetTick::Absent)};
        let wear=bounded(draw,2)? as u16;let d=h.durability?;
        if h.item!=ITEM_IRON_HELMET||h.count!=1||d==0||d>165{return None}
        if wear>=d{self.helmet=None;self.helmet_levels=Levels::default();Some(HelmetTick::Broke)}
        else{h.durability=Some(d-wear);self.helmet=Some(h);Some(HelmetTick::Protected)}
    }
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
pub(crate) fn prepare_group_gear(items:&ItemRegistry,effective:f32,draw:&mut impl NaturalDraws)->Option<[NativeGear;4]>{
    let order=[Gear::Bow,Gear::IronHelmet];
    Some([NativeGear::new(items,effective,order,draw)?,NativeGear::new(items,effective,order,draw)?,
        NativeGear::new(items,effective,order,draw)?,NativeGear::new(items,effective,order,draw)?])
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
impl super::HorseFleet{
    /// All gear is constructed before the body transaction. Existing
    /// commit appends exactly the four native receipt identities; no
    /// second fallible item allocation after a successful group commit.
    pub(crate) fn commit_selected_equipped_skeleton_trap(&mut self,id:super::HorseId,w:&crate::world::World,mobs:&mut Vec<crate::mobs::Mob>,
        mob_capacity:usize,unit:impl FnMut()->f64,items:&ItemRegistry,effective:f32,draw:&mut impl NaturalDraws)->Option<super::TrapReceipt>{
        let prepared=prepare_group_gear(items,effective,draw)?;
        let begin=mobs.len();let receipt=self.commit_selected_skeleton_trap(id,w,mobs,mob_capacity,unit)?;
        for ((m,link),gear) in mobs[begin..].iter_mut().zip(receipt.riders).zip(prepared){
            debug_assert_eq!(m.id,link.skeleton);debug_assert_eq!(m.trap_mount,Some(link.horse));m.trap_equipment=Some(gear);
        }
        Some(receipt)
    }
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
pub(crate) fn equip_native_trap_riders(receipt:&super::TrapReceipt,mobs:&mut [crate::mobs::Mob],items:&ItemRegistry,
    effective:f32,order:[Gear;2],draw:&mut impl NaturalDraws)->bool{
    let mut rows=Vec::with_capacity(4);let mut seen=std::collections::HashSet::new();
    for link in &receipt.riders{
        if !seen.insert(link.skeleton){return false}
        let Some(index)=mobs.iter().position(|m|m.id==link.skeleton&&m.kind==crate::mobs::MobKind::Skeleton&&m.health>0.
            &&m.trap_rider&&m.trap_mount==Some(link.horse)&&m.trap_equipment.is_none())else{return false};
        if mobs.iter().filter(|m|m.id==link.skeleton).count()!=1{return false}
        rows.push(index);
    }
    let mut generated=Vec::with_capacity(rows.len());
    for _ in &rows{let Some(gear)=NativeGear::new(items,effective,order,draw)else{return false};generated.push(gear);}
    for (index,gear)in rows.into_iter().zip(generated){mobs[index].trap_equipment=Some(gear);}
    true
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
impl crate::mobs::Mob{
    pub(crate) fn selected_trap_helmet_tick(&mut self,source_sun:bool,draw:&mut impl NaturalDraws)->Option<HelmetTick>{
        if !self.trap_rider||self.kind!=crate::mobs::MobKind::Skeleton||self.health<=0.{return None}
        self.trap_equipment.as_mut()?.sunlight(source_sun,draw)
    }
}

#[cfg(feature="qa-skeleton-trap-gear-native")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct GearRecord{pub owner:u64,bow_dur:u16,bow_levels:Levels,helmet_dur:Option<u16>,helmet_levels:Levels}
#[cfg(feature="qa-skeleton-trap-gear-native")]
impl GearRecord{
    fn valid(self)->bool{
        self.owner>0&&self.owner&1==1&&self.owner<=u64::MAX>>1&&(1..=384).contains(&self.bow_dur)&&self.bow_levels.valid(Gear::Bow)
            &&match self.helmet_dur{Some(d)=>(1..=165).contains(&d)&&self.helmet_levels.valid(Gear::IronHelmet),
                None=>self.helmet_levels==Levels::default()}
    }
    fn native(self,items:&ItemRegistry)->Option<NativeGear>{
        if !self.valid(){return None}
        let mut bow=ItemStack::new(items,ITEM_BOW,1);bow.durability=Some(self.bow_dur);
        let helmet=self.helmet_dur.map(|d|{let mut h=ItemStack::new(items,ITEM_IRON_HELMET,1);h.durability=Some(d);h});
        Some(NativeGear{bow,bow_levels:self.bow_levels,helmet,helmet_levels:self.helmet_levels})
    }
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
impl NativeGear{
    fn record(&self,owner:u64,items:&ItemRegistry)->Option<GearRecord>{
        let r=GearRecord{owner,bow_dur:self.bow.durability?,bow_levels:self.bow_levels,helmet_dur:self.helmet.map(|h|h.durability).flatten(),helmet_levels:self.helmet_levels};
        // Every real ItemStack field must round-trip, not just the
        // item id or its typed enchantment data.
        (r.native(items).as_ref()==Some(self)).then_some(r)
    }
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
pub(crate) fn gear_records(mobs:&[crate::mobs::Mob],items:&ItemRegistry)->Option<Vec<GearRecord>>{
    let mut rows=Vec::new();let mut seen=std::collections::HashSet::new();
    for m in mobs{
        if !seen.insert(m.id){return None;}
        if let Some(g)=&m.trap_equipment{
            if !m.trap_rider||m.kind!=crate::mobs::MobKind::Skeleton||m.health<=0.{return None;}
            rows.push(g.record(m.id,items)?);
        }
    }
    rows.sort_unstable_by_key(|r|r.owner);(rows.len()<=256).then_some(rows)
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
pub(crate) fn gear_bound_to_riders(body:&super::TrapArchive,rows:&[GearRecord])->bool{
    if rows.is_empty(){return true;}
    rows.len()==body.riders.len()&&rows.windows(2).all(|p|p[0].owner<p[1].owner)
        &&rows.iter().zip(&body.riders).all(|(g,r)|g.owner==r.body.id&&g.valid())
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
pub(crate) fn restore_gear_records(mobs:&mut [crate::mobs::Mob],rows:&[GearRecord],items:&ItemRegistry)->bool{
    if rows.len()>256||rows.windows(2).any(|p|p[0].owner>=p[1].owner)||mobs.iter().any(|m|m.trap_equipment.is_some()){return false;}
    let mut staged=Vec::with_capacity(rows.len());
    for r in rows{
        let Some(i)=mobs.iter().position(|m|m.id==r.owner&&m.trap_rider&&m.kind==crate::mobs::MobKind::Skeleton&&m.health>0.)else{return false;};
        if mobs.iter().filter(|m|m.id==r.owner).count()!=1{return false;}
        let Some(gear)=r.native(items)else{return false};staged.push((i,gear));
    }
    for(i,g)in staged{mobs[i].trap_equipment=Some(g);}true
}
/// Selected standalone owner codec; not yet a world-save version.
/// Four known base item identities are not inferred from an arbitrary
/// legacy item, and a detached living rider retains the same owner id.
#[cfg(feature="qa-skeleton-trap-gear-native")]
pub(crate) fn encode_gear_records(rows:&[GearRecord])->Option<Vec<u8>>{
    if rows.len()>256||rows.windows(2).any(|p|p[0].owner>=p[1].owner)||rows.iter().any(|r|!r.valid()){return None;}
    let mut out=Vec::with_capacity(6+35*rows.len());out.extend(b"SGO1");out.extend((rows.len()as u16).to_le_bytes());
    for r in rows{
        out.extend(r.owner.to_le_bytes());out.extend(r.bow_dur.to_le_bytes());out.extend(r.bow_levels.bytes());
        out.push(u8::from(r.helmet_dur.is_some()));out.extend(r.helmet_dur.unwrap_or(0).to_le_bytes());out.extend(r.helmet_levels.bytes());
    }
    Some(out)
}
#[cfg(feature="qa-skeleton-trap-gear-native")]
pub(crate) fn decode_gear_records(bytes:&[u8])->Option<Vec<GearRecord>>{
    if bytes.get(..4)!=Some(&b"SGO1"[..]){return None}
    let n=u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?)as usize;if n>256||bytes.len()!=6+35*n{return None}
    let mut out=Vec::with_capacity(n);
    for row in bytes[6..].chunks_exact(35){
        let owner=u64::from_le_bytes(row[..8].try_into().ok()?);
        let bow_dur=u16::from_le_bytes(row[8..10].try_into().ok()?);
        let bow_levels=Levels::from_bytes(Gear::Bow,row[10..21].try_into().ok()?)?;
        let d=u16::from_le_bytes(row[22..24].try_into().ok()?);
        let helmet_dur=match row[21]{0 if d==0=>None,1 if d>0=>Some(d),_=>return None};
        let helmet_levels=Levels::from_bytes(Gear::IronHelmet,row[24..35].try_into().ok()?)?;
        out.push(GearRecord{owner,bow_dur,bow_levels,helmet_dur,helmet_levels});
    }
    (encode_gear_records(&out)?.as_slice()==bytes).then_some(out)
}

#[cfg(feature="qa-skeleton-trap-combat")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum DamageClass{Melee,Projectile,Explosion,Fire,Other}
#[cfg(feature="qa-skeleton-trap-combat")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct DamageSource{
    pub class:DamageClass,pub bypass_armor:bool,pub bypass_cooldown:bool,pub bypass_enchantments:bool,
    pub bypass_invulnerability:bool,pub bypass_resistance:bool,pub no_knockback:bool,
}
#[cfg(feature="qa-skeleton-trap-combat")]
impl DamageSource{
    pub(crate) const MELEE:Self=Self{class:DamageClass::Melee,bypass_armor:false,bypass_cooldown:false,bypass_enchantments:false,bypass_invulnerability:false,bypass_resistance:false,no_knockback:false};
    pub(crate) const ARROW:Self=Self{class:DamageClass::Projectile,..Self::MELEE};
    pub(crate) const EXPLOSION:Self=Self{class:DamageClass::Explosion,..Self::MELEE};
    pub(crate) const ON_FIRE:Self=Self{class:DamageClass::Fire,bypass_armor:true,no_knockback:true,..Self::MELEE};
}
#[cfg(feature="qa-skeleton-trap-combat")]
impl NativeGear{
    /// Java 1.21.1 numeric CombatRules and protection effect facts.
    /// For this actual native skeleton the only armor point source is
    /// its iron helmet (2 points, zero toughness). LivingEntity/Mob
    /// does not implement ordinary armor wear; sunlight direct wear is
    /// handled separately. Existing player/ordinary mob damage is unchanged.
    pub(crate) fn mitigate(&self,amount:f32,source:DamageSource,resistance:f32)->f32{
        let points=if self.helmet.is_some(){2.0_f32}else{0.};
        let armor=if source.bypass_armor||points==0.{amount}else{
            let used=(points-amount/2.).clamp(points*0.2,20.);amount*(1.-used/25.)
        };
        let resistant=if source.bypass_resistance{armor}else{armor*resistance.clamp(0.,1.)};
        if self.helmet.is_none()||source.bypass_enchantments||source.bypass_invulnerability{return resistant}
        let l=self.helmet_levels;let mut epf=u32::from(l.level(Kind::Protection));
        epf+=2*u32::from(match source.class{DamageClass::Projectile=>l.level(Kind::ProjectileProtection),DamageClass::Fire=>l.level(Kind::FireProtection),
            DamageClass::Explosion=>l.level(Kind::BlastProtection),_=>0});
        resistant*(1.-epf.min(20)as f32/25.)
    }
}
#[cfg(feature="qa-skeleton-trap-combat")]
impl crate::mobs::Mob{
    /// The typed entry is available only on a real selected equipped
    /// body. Cooldown uses raw damage; armor/EPF then affect the accepted
    /// amount. Rejected or partial hits do not replay the full impulse.
    pub(crate) fn hurt_selected_trap(&mut self,raw:f32,dir:crate::math::Vec3,source:DamageSource)->Option<bool>{
        if !self.trap_rider||self.kind!=crate::mobs::MobKind::Skeleton||self.trap_equipment.is_none(){return None}
        if self.health<=0.{return Some(false)}
        let Some(window)=self.trap_damage.as_mut()else{return Some(false)};
        let Some(hit)=window.hit(raw,source.bypass_cooldown)else{return Some(false)};
        let applied=self.trap_equipment.as_ref().unwrap().mitigate(hit.amount,source,self.effects.resistance_factor());
        self.health-=applied;
        if hit.full{
            self.hurt_timer=0.35;
            // Existing native mob knockback adapter; source exact
            // displacement/anti-knockback attributes are separate.
            if !source.no_knockback{let kb=crate::math::Vec3::new(dir.x,0.,dir.z).normalized();
                self.vel.x+=kb.x*6.;self.vel.z+=kb.z*6.;self.vel.y=self.vel.y.max(3.5);}
        }
        Some(self.health<=0.)
    }
}

#[cfg(feature="qa-skeleton-trap-sun")]
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct SunObservation{
    pub day:bool,pub sky_visible:bool,pub wet:bool,pub brightness:f32,
}
#[cfg(feature="qa-skeleton-trap-sun")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum SunOutcome{NoCandidate,Helmet,HelmetBroke,Ignited,Dead}
#[cfg(feature="qa-skeleton-trap-sun")]
pub(crate) fn source_sun_candidate(o:SunObservation,draw:&mut impl NaturalDraws)->Option<bool>{
    if !o.brightness.is_finite()||!(0.0..=1.0).contains(&o.brightness){return None}
    if !o.day||o.brightness<=0.5{return Some(false)}
    let roll=unit(draw)?;
    Some(roll*30.0_f32<(o.brightness-0.4_f32)*2.0_f32&&!o.wet&&o.sky_visible)
}
#[cfg(feature="qa-skeleton-trap-sun")]
impl crate::mobs::Mob{
    /// One actual completed resident native tick. Selected equipped body
    /// stores positive remaining fire ticks in its already archived body
    /// fire field. The legacy sunlight seconds path is bypassed only
    /// for the selected native owner. Source baseTick burns before
    /// AbstractSkeleton's new sunlight ignition candidate.
    pub(crate) fn complete_selected_trap_sun(&mut self,o:SunObservation,draw:&mut impl NaturalDraws)->Option<SunOutcome>{
        if !self.trap_rider||self.kind!=crate::mobs::MobKind::Skeleton||self.health<=0.||self.trap_equipment.is_none(){return None;}
        if !self.burn_timer.is_finite()||self.burn_timer<0.||self.burn_timer>32767.||self.burn_timer.fract()!=0.{return None;}
        let mut fire=self.burn_timer as u16;
        if o.wet{fire=0;}
        if fire>0{
            if fire%20==0&&self.hurt_selected_trap(1.,crate::math::Vec3::ZERO,DamageSource::ON_FIRE)==Some(true){
                self.burn_timer=f32::from(fire.saturating_sub(1));return Some(SunOutcome::Dead);
            }
            fire-=1;
        }
        self.burn_timer=f32::from(fire);
        if !source_sun_candidate(o,draw)?{return Some(SunOutcome::NoCandidate)}
        match self.selected_trap_helmet_tick(true,draw)?{
            HelmetTick::Protected=>Some(SunOutcome::Helmet),
            HelmetTick::Broke=>Some(SunOutcome::HelmetBroke),
            HelmetTick::Absent=>{self.burn_timer=self.burn_timer.max(160.);Some(SunOutcome::Ignited)},
            HelmetTick::NotSun=>None,
        }
    }
}

#[cfg(feature="qa-skeleton-trap-items")]
pub(crate) const GEAR_BOW_TAG:u8=4;
#[cfg(feature="qa-skeleton-trap-items")]
pub(crate) const GEAR_HELMET_TAG:u8=5;
/// Stable typed payload in four bytes. Tag 3 is unclaimed here (other
/// component families keep their existing namespace). The old EnchantSet
/// stays empty for this equipment and may not silently stand in for it.
#[cfg(feature="qa-skeleton-trap-items")]
pub(crate) fn encode_gear_component(gear:Gear,l:Levels)->Option<[u8;4]>{
    encode_gear_payload(gear,l,false)
}
#[cfg(feature="qa-skeleton-trap-items")]
fn encode_gear_payload(gear:Gear,l:Levels,zero:bool)->Option<[u8;4]>{
    if !l.valid(gear)||(!zero&&l.iter().next().is_none()){return None;}
    let get=|k|u16::from(l.level(k));
    let (tag,bits)=match gear{
        Gear::Bow=>(GEAR_BOW_TAG,get(Kind::Unbreaking)|(get(Kind::Power)<<2)|(get(Kind::Punch)<<5)|(get(Kind::Flame)<<7)|(get(Kind::Infinity)<<8)),
        Gear::IronHelmet=>{
            let mut protection=0u16;let mut level=0u16;
            for (i,k)in [Kind::Protection,Kind::FireProtection,Kind::BlastProtection,Kind::ProjectileProtection].into_iter().enumerate(){if get(k)>0{protection=(i+1)as u16;level=get(k);}}
            (GEAR_HELMET_TAG,protection|(level<<3)|(get(Kind::Respiration)<<6)|(get(Kind::AquaAffinity)<<8)|(get(Kind::Unbreaking)<<9))
        }
    };
    let [lo,hi]=bits.to_le_bytes();Some([tag,lo,hi,u8::from(zero)])
}
#[cfg(feature="qa-skeleton-trap-items")]
pub(crate) fn decode_gear_component(b:[u8;4])->Option<(Gear,Levels)>{
    if b[3]>1{return None}
    let bits=u16::from_le_bytes([b[1],b[2]]);let mut levels=[0u8;11];
    let gear=match b[0]{
        GEAR_BOW_TAG=>{
            if bits>>9!=0{return None}
            for(k,shift,mask)in[(Kind::Unbreaking,0,3),(Kind::Power,2,7),(Kind::Punch,5,3),(Kind::Flame,7,1),(Kind::Infinity,8,1)]{levels[k as usize]=((bits>>shift)&mask)as u8;}
            Gear::Bow
        },
        GEAR_HELMET_TAG=>{
            if bits>>11!=0{return None}
            let protect=bits&7;let level=((bits>>3)&7)as u8;
            if protect==0&&level!=0||protect>0&&level==0||protect>4{return None}
            if protect>0{levels[(protect-1)as usize]=level;}
            levels[Kind::Respiration as usize]=((bits>>6)&3)as u8;levels[Kind::AquaAffinity as usize]=((bits>>8)&1)as u8;
            levels[Kind::Unbreaking as usize]=((bits>>9)&3)as u8;Gear::IronHelmet
        },
        _=>return None,
    };
    let l=Levels::from_bytes(gear,levels)?;
    (encode_gear_payload(gear,l,b[3]==1)==Some(b)).then_some((gear,l))
}
#[cfg(feature="qa-skeleton-trap-items")]
pub(crate) fn typed_gear_stack(mut core:ItemStack,gear:Gear,levels:Levels,items:&ItemRegistry)->Option<ItemStack>{
    if core.item!=gear.item(){return None}
    let zero=core.durability==Some(0);
    if !zero&&levels.iter().next().is_none(){return (core.components.is_empty()&&crate::item::persistable_stack(core,items)).then_some(core);}
    if zero{core.durability=Some(1);}
    crate::item::ItemComponents::restore_skeleton_gear(core,encode_gear_payload(gear,levels,zero)?,items)
}
/// Direct credited-player loot. Probability and nested bounded draws follow the
/// audited selected equipment path; the zero remaining endpoint remains
/// a broken-but-present source stack (not silently replaced by one durability).
#[cfg(feature="qa-skeleton-trap-items")]
pub(crate) fn drop_selected_equipment(gear:&NativeGear,credited:bool,items:&ItemRegistry,draw:&mut impl NaturalDraws)->Option<Vec<ItemStack>>{
    let mut out=Vec::new();
    if !credited{return Some(out);}
    for (kind,source,l) in std::iter::once((Gear::Bow,gear.bow,gear.bow_levels))
        .chain(gear.helmet.map(|h|(Gear::IronHelmet,h,gear.helmet_levels))){
        let chance=draw.unit()?;
        if !chance.is_finite()||!(0.0..1.0).contains(&chance){return None}
        if chance>=0.085{continue}
        let max=items.get(kind.item())?.max_durability()?;
        let outer=bounded(draw,u32::from(max).checked_sub(3)?)?;
        let remaining=bounded(draw,outer+1)? as u16;
        let core=ItemStack{durability:Some(remaining),..source};
        out.push(typed_gear_stack(core,kind,l,items)?);
    }
    Some(out)
}
#[cfg(test)]
mod tests{
    use super::*;
    struct Script{ints:std::collections::VecDeque<(u32,u32)>,f:std::collections::VecDeque<f32>,log:Vec<u32>}
    impl Script{fn new(ints:&[(u32,u32)],f:&[f32])->Self{Self{ints:ints.iter().copied().collect(),f:f.iter().copied().collect(),log:Vec::new()}}}
    impl NaturalDraws for Script{
        fn bounded(&mut self,n:u32)->Option<u32>{self.log.push(n);let(b,v)=self.ints.pop_front()?;assert_eq!(b,n);Some(v)}
        fn unit(&mut self)->Option<f32>{self.log.push(0);self.f.pop_front()}
    }
    #[test]fn skeleton_trap_equipment_order_cost_weights_and_exclusives(){
        let mut a=Script::new(&[(1,0),(1,0),(1,0),(15,5),(50,49)],&[0.5,0.5]);
        let r=roll(Gear::Bow,0.,&mut a).unwrap();assert_eq!(r.cost,5);assert_eq!(r.modified,6);
        assert_eq!(r.levels.iter().collect::<Vec<_>>(),[(Kind::Power,1)]);assert_eq!(a.log,[1,1,1,0,0,15,50]);assert!(a.ints.is_empty()&&a.f.is_empty());
        let mut b=Script::new(&[(18,17),(3,0),(3,2),(31,0),(50,0),(9,8),(50,49)],&[0.5,0.5]);
        let r=roll(Gear::IronHelmet,6.75,&mut b).unwrap();assert_eq!(r.cost,22);assert_eq!(r.modified,25);
        assert_eq!(r.levels.iter().collect::<Vec<_>>(),[(Kind::Protection,3),(Kind::Unbreaking,3)]);
        assert_eq!(r.levels.level(Kind::FireProtection),0);assert!(b.ints.is_empty()&&b.f.is_empty());
        let reg=ItemRegistry::new();assert_eq!(r.base_stack(&reg).item,ITEM_IRON_HELMET);assert_eq!(r.base_stack(&reg).durability,Some(165));
        let mut invalid=r.levels.bytes();invalid[Kind::BlastProtection as usize]=1;assert!(Levels::from_bytes(Gear::IronHelmet,invalid).is_none());
        assert!(Levels::from_bytes(Gear::Bow,r.levels.bytes()).is_none());assert_eq!(Levels::from_bytes(Gear::IronHelmet,r.levels.bytes()),Some(r.levels));
        println!("SKELETON_TRAP_EQUIPMENT_PROVIDER_OK cost5_22=1 exact_draws=1 supported_tag=1 ordered_weight=1 exclusive_armor=1 native_base_item=1 full_typed_levels=1");
    }
    #[test]fn skeleton_trap_equipment_matrix_java_rng_adapter(){
        use crate::slime_spawn::SchedulerRandom;
        let mut digest=0xcbf29ce484222325u64;let mut counts=[0u32;11];let mut rows=0;
        let mut byte=|v:u8|{digest=(digest^u64::from(v)).wrapping_mul(0x100000001b3);};
        for j in 0..64u64{
            let mut r=SchedulerRandom::direct_reference_seed(0x9e3779b97f4a7c15u64.wrapping_mul(j));
            for effective in [0.,1.5,2.5,3.5,4.,6.75]{for (g,gear) in [Gear::Bow,Gear::IronHelmet].into_iter().enumerate(){for _ in 0..16{
                let got=roll(gear,effective,&mut r).unwrap();byte(g as u8);byte(got.cost as u8);byte(got.modified as u8);
                for (i,v) in got.levels.bytes().into_iter().enumerate(){byte(v);if v>0{counts[i]+=1;}}rows+=1;
            }}}
        }
        // Independent integer/f32 reference, using the audited bounded
        // RNG order, ordered tag and numeric entry metadata.
        assert_eq!(rows,12288);assert_eq!(digest,0xcc34c2eee9ff9b93);assert_eq!(counts,[2369,632,484,1245,540,856,4631,4410,381,92,52]);
        println!("SKELETON_TRAP_EQUIPMENT_MATRIX_OK rows={rows} digest={digest:016x} counts={counts:?}");
    }

    #[cfg(feature="qa-skeleton-trap-gear-native")]
    #[test]fn skeleton_trap_equipment_actual_native_mob_ownership_and_helmet_durability(){
        use crate::{horse::HorseFleet,world::World,math::{Vec3,IVec3},horse_breeding::{Record,Life,Phenotype,Attributes},slime_spawn::SchedulerRandom};
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let reg=ItemRegistry::new();let mut f=HorseFleet::new(11);
        let rec=Record{id:81,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}};
        f.arm_selected_skeleton_trap(81,p,rec,0).unwrap();let mut mobs=Vec::new();let receipt=f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5).unwrap();
        let mut r=SchedulerRandom::direct_reference_seed(73);
        assert!(equip_native_trap_riders(&receipt,&mut mobs,&reg,4.,[Gear::Bow,Gear::IronHelmet],&mut r));
        assert!(mobs.iter().all(|m|{let g=m.trap_equipment.as_ref().unwrap();g.bow().0.item==ITEM_BOW&&g.bow().1.valid(Gear::Bow)&&g.helmet().unwrap().0.item==ITEM_IRON_HELMET&&g.helmet().unwrap().1.valid(Gear::IronHelmet)}));
        let before=mobs[0].trap_equipment.clone();assert!(!equip_native_trap_riders(&receipt,&mut mobs,&reg,4.,[Gear::Bow,Gear::IronHelmet],&mut r));assert_eq!(mobs[0].trap_equipment,before);
        // Deliberately no gear owner codec yet: the legacy rider archive
        // must reject a positive equipment owner, never lose the levels.
        assert!(f.skeleton_trap_archive(&[],&mobs,&reg).is_none());
        let mut none=Script::new(&[],&[]);assert_eq!(mobs[0].selected_trap_helmet_tick(false,&mut none),Some(HelmetTick::NotSun));
        let mut zero=Script::new(&[(2,0)],&[]);assert_eq!(mobs[0].selected_trap_helmet_tick(true,&mut zero),Some(HelmetTick::Protected));
        assert_eq!(mobs[0].trap_equipment.as_ref().unwrap().helmet().unwrap().0.durability,Some(165));
        for n in (1..=165u16).rev(){
            let mut one=Script::new(&[(2,1)],&[]);
            assert_eq!(mobs[0].selected_trap_helmet_tick(true,&mut one),Some(if n==1{HelmetTick::Broke}else{HelmetTick::Protected}));
            if n>1{assert_eq!(mobs[0].trap_equipment.as_ref().unwrap().helmet().unwrap().0.durability,Some(n-1));}
        }
        assert!(mobs[0].trap_equipment.as_ref().unwrap().helmet().is_none());
        assert_eq!(mobs[0].selected_trap_helmet_tick(true,&mut none),Some(HelmetTick::Absent));
        println!("SKELETON_TRAP_NATIVE_GEAR_OK four_real_skeletons=1 actual_bow_helmet=1 full_levels=1 debit_once=1 sunlight_0_1=1 breaks_exact165=1 old_archive_refuses=1");
    }

    #[cfg(feature="qa-skeleton-trap-gear-native")]
    #[test]fn skeleton_trap_equipment_native_owner_record_cold_and_malformed(){
        use crate::{horse::HorseFleet,world::World,math::{Vec3,IVec3},horse_breeding::{Record,Life,Phenotype,Attributes},slime_spawn::SchedulerRandom};
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let reg=ItemRegistry::new();let mut f=HorseFleet::new(11);
        let rec=Record{id:81,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}};
        f.arm_selected_skeleton_trap(81,p,rec,0).unwrap();let mut mobs=Vec::new();let receipt=f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5).unwrap();
        let base=f.skeleton_trap_archive(&[],&mobs,&reg).unwrap();
        let mut r=SchedulerRandom::direct_reference_seed(73);
        assert!(equip_native_trap_riders(&receipt,&mut mobs,&reg,4.,[Gear::Bow,Gear::IronHelmet],&mut r));
        let mut one=Script::new(&[(2,1)],&[]);assert_eq!(mobs[0].selected_trap_helmet_tick(true,&mut one),Some(HelmetTick::Protected));
        let rows=gear_records(&mobs,&reg).unwrap();let bytes=encode_gear_records(&rows).unwrap();
        assert_eq!(bytes.len(),146);assert_eq!(decode_gear_records(&bytes),Some(rows.clone()));
        let mut cold=HorseFleet::new(11);assert!(cold.restore(f.records()));assert!(cold.restore_native(f.native_archive()));assert!(cold.restore_equine_archive(&f.equine_archive(&reg).unwrap(),&reg));
        let mut bodies=Vec::new();assert!(cold.restore_skeleton_trap_archive(&mut bodies,&base,&reg).is_some());
        assert!(restore_gear_records(&mut bodies,&rows,&reg));assert_eq!(gear_records(&bodies,&reg),Some(rows.clone()));assert!(!restore_gear_records(&mut bodies,&rows,&reg));
        assert_eq!(bodies[0].trap_equipment.as_ref().unwrap().helmet().unwrap().0.durability,Some(164));
        for (i,v) in [(6,0),(6+9,255),(6+10,1),(6+21,2),(6+35,1)]{
            let mut bad=bytes.clone();bad[i]=v;assert!(decode_gear_records(&bad).is_none(),"malformed byte {i}");
        }
        assert!(decode_gear_records(&bytes[..bytes.len()-1]).is_none());
        println!("SKELETON_TRAP_GEAR_OWNER_CODEC_OK four_native_owners=1 exact_typed_levels=1 worn_helmet=1 cold_attach=1 no_duplicate=1 malformed=6");
    }

    #[cfg(feature="qa-skeleton-trap-combat")]
    #[test]fn skeleton_trap_equipment_actual_typed_selected_damage(){
        use crate::{horse::HorseFleet,world::World,math::{Vec3,IVec3},horse_breeding::{Record,Life,Phenotype,Attributes},slime_spawn::SchedulerRandom};
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let reg=ItemRegistry::new();let mut f=HorseFleet::new(11);let r=Record{id:81,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}};
        f.arm_selected_skeleton_trap(81,p,r,0).unwrap();let mut mobs=Vec::new();let receipt=f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5).unwrap();
        let mut rng=SchedulerRandom::direct_reference_seed(73);assert!(equip_native_trap_riders(&receipt,&mut mobs,&reg,4.,[Gear::Bow,Gear::IronHelmet],&mut rng));
        let g=mobs[0].trap_equipment.as_mut().unwrap();g.helmet_levels=Levels::default();g.helmet_levels.0[Kind::ProjectileProtection as usize]=4;
        let expected_melee=4.*(1.-0.4/25.);assert!(!mobs[0].hurt_physical(4.,Vec3::new(1.,0.,0.)));
        assert!((mobs[0].health-(20.-expected_melee)).abs()<1e-5);assert!(!mobs[0].hurt_arrow_physical(4.,Vec3::new(1.,0.,0.)));
        assert!((mobs[0].health-(20.-expected_melee)).abs()<1e-5);
        let expected_arrow=2.*(1.-1./25.)*(1.-8./25.);
        assert!(!mobs[0].hurt_arrow_physical(6.,Vec3::new(1.,0.,0.)));
        assert!((mobs[0].health-(20.-expected_melee-expected_arrow)).abs()<1e-5);
        assert_eq!(mobs[0].vel,Vec3::ZERO);assert_eq!(mobs[0].trap_equipment.as_ref().unwrap().helmet().unwrap().0.durability,Some(165));
        let g=mobs[0].trap_equipment.as_ref().unwrap();
        assert!((g.mitigate(2.,DamageSource{bypass_enchantments:true,..DamageSource::ARROW},1.)-1.92).abs()<1e-5);
        assert!((g.mitigate(2.,DamageSource{bypass_armor:true,bypass_invulnerability:true,..DamageSource::ARROW},1.)-2.).abs()<1e-5);
        println!("SKELETON_TRAP_TYPED_COMBAT_OK raw_delta=1 actual_helmet2=1 projectile_epf8=1 melee_no_projectile_prot=1 no_mob_armor_wear=1 bypass=1");
    }

    #[cfg(feature="qa-skeleton-trap-sun")]
    #[test]fn skeleton_trap_equipment_actual_native_sun_helmet_and_fire(){
        use crate::{horse::HorseFleet,world::World,math::{Vec3,IVec3},horse_breeding::{Record,Life,Phenotype,Attributes},slime_spawn::SchedulerRandom};
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let reg=ItemRegistry::new();let mut f=HorseFleet::new(11);let r=Record{id:81,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}};
        f.arm_selected_skeleton_trap(81,p,r,0).unwrap();let mut mobs=Vec::new();let receipt=f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5).unwrap();
        let mut rng=SchedulerRandom::direct_reference_seed(73);assert!(equip_native_trap_riders(&receipt,&mut mobs,&reg,4.,[Gear::Bow,Gear::IronHelmet],&mut rng));
        let o=SunObservation{day:true,sky_visible:true,wet:false,brightness:1.};
        let mut fail=Script::new(&[],&[0.5]);assert_eq!(mobs[0].complete_selected_trap_sun(o,&mut fail),Some(SunOutcome::NoCandidate));
        let mut wet=Script::new(&[],&[0.]);assert_eq!(mobs[0].complete_selected_trap_sun(SunObservation{wet:true,..o},&mut wet),Some(SunOutcome::NoCandidate));
        let g=mobs[0].trap_equipment.as_mut().unwrap();g.helmet.as_mut().unwrap().durability=Some(1);
        let mut one=Script::new(&[(2,1)],&[0.]);assert_eq!(mobs[0].complete_selected_trap_sun(o,&mut one),Some(SunOutcome::HelmetBroke));
        assert_eq!(mobs[0].burn_timer,0.);assert!(mobs[0].trap_equipment.as_ref().unwrap().helmet().is_none());
        let mut ignite=Script::new(&[],&[0.]);assert_eq!(mobs[0].complete_selected_trap_sun(o,&mut ignite),Some(SunOutcome::Ignited));assert_eq!(mobs[0].burn_timer,160.);
        let mut shade=Script::new(&[],&[]);assert_eq!(mobs[0].complete_selected_trap_sun(SunObservation{day:false,..o},&mut shade),Some(SunOutcome::NoCandidate));
        assert_eq!(mobs[0].burn_timer,159.);assert_eq!(mobs[0].health,19.);assert_eq!(mobs[0].vel,Vec3::ZERO);
        assert_eq!(mobs[0].complete_selected_trap_sun(SunObservation{day:false,wet:true,..o},&mut shade),Some(SunOutcome::NoCandidate));assert_eq!(mobs[0].burn_timer,0.);
        println!("SKELETON_TRAP_NATIVE_SUN_OK source_random=1 wet_rejected=1 helmet_break_tick_protected=1 next_ignition160=1 shade_fire=1 wet_extinguish=1 actual_native_health=1");
    }

    #[cfg(feature="qa-skeleton-trap-credit")]
    #[test]fn skeleton_trap_equipment_recent_credit_exact_timer(){
        use crate::{mobs::{Mob,MobKind},math::Vec3};
        let items=ItemRegistry::new();let mut l=Levels::default();l.0[Kind::Power as usize]=3;
        let gear=NativeGear{bow:ItemStack::new(&items,ITEM_BOW,1),bow_levels:l,helmet:None,helmet_levels:Levels::default()};
        let mut m=Mob::new(MobKind::Skeleton,Vec3::new(8.5,220.,8.5),123);m.trap_rider=true;m.trap_equipment=Some(gear);
        assert!(!m.selected_recent_credit());m.note_selected_trap_player_hit();assert_eq!(m.trap_player_credit,100);
        for _ in 0..99{m.selected_trap_credit_tick();}assert!(m.selected_recent_credit());assert_eq!(m.trap_player_credit,1);
        m.selected_trap_credit_tick();assert!(!m.selected_recent_credit());
        assert!(m.qa_select_credited_gear_loot_draw(&items));m.note_selected_trap_player_hit();m.health=0.;m.selected_trap_credit_tick();
        let(d,_)=m.death_loot_with(None,&items,false);assert!(d.iter().any(|s|!s.components.is_empty()));assert!(m.trap_equipment.is_none());
        println!("SKELETON_TRAP_CREDIT_CORE_OK timer100=1 tick99=1 tick100=0 credited_environment=1");
    }
    #[cfg(feature="qa-skeleton-trap-items")]
    #[test]fn skeleton_trap_equipment_death_loot_native_owner_consumed_once(){
        use crate::{mobs::{Mob,MobKind},math::Vec3};
        let items=ItemRegistry::new();let mut l=Levels::default();l.0[Kind::Power as usize]=3;
        let gear=NativeGear{bow:ItemStack::new(&items,ITEM_BOW,1),bow_levels:l,helmet:None,helmet_levels:Levels::default()};
        let mut accepted=0;let mut no_credit=0;
        for seed in 1..=512{
            let mut m=Mob::new(MobKind::Skeleton,Vec3::new(8.5,220.,8.5),seed);m.trap_rider=true;m.trap_equipment=Some(gear.clone());m.health=0.;
            let (d,_)=m.death_loot_with(None,&items,true);assert!(m.trap_equipment.is_none());
            accepted+=d.iter().filter(|s|s.components.skeleton_gear()==Some((Gear::Bow,l))).count();
            let (again,_)=m.death_loot_with(None,&items,true);assert!(again.iter().all(|s|s.components.is_empty()));
            let mut m=Mob::new(MobKind::Skeleton,Vec3::new(8.5,220.,8.5),seed);m.trap_rider=true;m.trap_equipment=Some(gear.clone());m.health=0.;
            let(d,_)=m.death_loot_with(None,&items,false);no_credit+=d.iter().filter(|s|!s.components.is_empty()).count();assert!(m.trap_equipment.is_none());
        }
        assert!((16..=80).contains(&accepted),"{accepted}");assert_eq!(no_credit,0);
        println!("SKELETON_TRAP_GEAR_NATIVE_DEATH_OK bodies=512 credited_drops={accepted} noncredited=0 consumed_once=1");
    }
    #[cfg(feature="qa-skeleton-trap-items")]
    #[test]fn skeleton_trap_equipment_drop_order_and_zero_endpoint(){
        let items=ItemRegistry::new();let mut bow_levels=Levels::default();bow_levels.0[Kind::Power as usize]=4;
        let gear=NativeGear{bow:ItemStack::new(&items,ITEM_BOW,1),bow_levels,helmet:Some(ItemStack::new(&items,ITEM_IRON_HELMET,1)),helmet_levels:Levels::default()};
        let mut draw=Script::new(&[(381,380),(381,0),(162,10),(11,5)],&[0.0,0.084]);
        let drops=drop_selected_equipment(&gear,true,&items,&mut draw).unwrap();
        assert_eq!(drops.len(),2);assert_eq!(drops[0].durability,Some(0));assert_eq!(drops[0].components.skeleton_gear(),Some((Gear::Bow,bow_levels)));
        assert_eq!(drops[1].durability,Some(5));assert!(drops[1].components.is_empty());
        let mut no=Script::new(&[],&[0.085,0.99]);assert!(drop_selected_equipment(&gear,true,&items,&mut no).unwrap().is_empty());
        let mut none=Script::new(&[],&[]);assert!(drop_selected_equipment(&gear,false,&items,&mut none).unwrap().is_empty());
        let plain=ItemStack{components:crate::item::ItemComponents::EMPTY,durability:Some(1),..drops[0]};
        assert_eq!(crate::item::ItemComponents::restore_skeleton_gear(plain,drops[0].components.bytes(),&items),Some(drops[0]));
        assert!(crate::item::ItemComponents::restore_skeleton_gear(ItemStack{durability:Some(2),..plain},drops[0].components.bytes(),&items).is_none());
        println!("SKELETON_TRAP_GEAR_DROP_ENDPOINT_OK credited=1 chance_085=1 nested_draws=2 zero_endpoint=1");
    }
    #[cfg(feature="qa-skeleton-trap-items")]
    #[test]fn skeleton_trap_equipment_typed_item_actual_ground_pickup_and_slots(){
        use crate::{item::{Inventory,ItemComponents,click_stack_slot},world::World,math::{Vec3,IVec3},drops::{DroppedItem,update_drops}};
        let items=ItemRegistry::new();
        let mut bow=Levels::default();for(k,l)in [(Kind::Power,5),(Kind::Punch,2),(Kind::Flame,1),(Kind::Infinity,1),(Kind::Unbreaking,3)]{bow.0[k as usize]=l;}
        let mut helm=Levels::default();for(k,l)in [(Kind::ProjectileProtection,4),(Kind::Respiration,3),(Kind::AquaAffinity,1),(Kind::Unbreaking,3)]{helm.0[k as usize]=l;}
        let mut first=ItemStack::new(&items,ITEM_BOW,1);first.durability=Some(175);
        let mut second=ItemStack::new(&items,ITEM_IRON_HELMET,1);second.durability=Some(71);
        first=typed_gear_stack(first,Gear::Bow,bow,&items).unwrap();second=typed_gear_stack(second,Gear::IronHelmet,helm,&items).unwrap();
        assert_eq!(first.components.skeleton_gear(),Some((Gear::Bow,bow)));assert_eq!(second.components.skeleton_gear(),Some((Gear::IronHelmet,helm)));
        assert_eq!(first.enchants.iter().count(),0);assert_eq!(second.enchants.iter().count(),0);
        let p=Vec3::new(8.5,220.15,8.5);let mut w=World::new(11);
        w.set_block_quiet(IVec3::new(8,219,8),crate::block::STONE);
        let mut drops=vec![DroppedItem::new(first,p,Vec3::ZERO),DroppedItem::new(second,p,Vec3::ZERO)];
        for d in &mut drops{d.pickup_delay=0.;}
        let mut inv=Inventory::new();assert_eq!(update_drops(&mut drops,&w,p,&mut inv,&items,0.05),2);
        assert!(drops.is_empty());assert_eq!(inv.slots[0],Some(first));assert_eq!(inv.slots[1],Some(second));
        let mut chest=None;let cursor=click_stack_slot(&mut inv.slots[0],None,false,&items);assert_eq!(cursor,Some(first));
        assert!(click_stack_slot(&mut chest,cursor,false,&items).is_none());assert_eq!(chest,Some(first));
        assert_eq!(click_stack_slot(&mut chest,None,true,&items),Some(first));assert!(chest.is_none());
        assert!(!crate::item::persistable_stack(first,&items)); // old native writer must project
        for b in [[GEAR_BOW_TAG,0,0,0],[GEAR_BOW_TAG,0,2,0],[GEAR_BOW_TAG,28,0,0],[GEAR_HELMET_TAG,1,0,0],[GEAR_HELMET_TAG,0,8,0],[GEAR_HELMET_TAG,9,0,2]]{assert!(decode_gear_component(b).is_none(),"{b:?}")}
        let plain=ItemStack{components:ItemComponents::EMPTY,..first};assert_eq!(ItemComponents::restore_skeleton_gear(plain,second.components.bytes(),&items),None);
        assert_eq!(ItemComponents::restore_skeleton_gear(plain,first.components.bytes(),&items),Some(first));
        println!("SKELETON_TRAP_TYPED_ITEM_OK exact_bow_helmet_levels=1 actual_ground_pickup=2 chest_transaction=1 durability=1 old_writer_refuses=1 malformed=6");
    }

}
