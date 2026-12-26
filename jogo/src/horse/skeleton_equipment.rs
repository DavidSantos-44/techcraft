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
impl Kind{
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
#[derive(Clone,Debug,PartialEq,Eq)]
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
        let before=mobs[0].trap_equipment.clone();assert!(!equip_native_trap_riders(&receipt,&mut mobs,&reg,4.,&mut r));assert_eq!(mobs[0].trap_equipment,before);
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

}
