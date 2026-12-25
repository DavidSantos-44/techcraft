//! Delayed ALZ1 resident conversion: behavior verified against Mojang's
//! published Java 1.21.1 server (SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c)
//! and official mappings (SHA1 03f8985492bda0afc0898465341eb0acef35f570).
//! Reference: https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-1
//! Only behavior is implemented in Rust, no server code or data included.
//! Generic non-ALZ1 igloo handling and complete converter reputation,
//! equipment and visual shaking remain separate. Cure/converted events use local resources only.
use crate::{aldeia_zumbi::infectado,item::{Inventory,ITEM_GOLDEN_APPLE},mobs::{Mob,MobKind},alchemy::EffectKind,world::World,math::{Vec3,IVec3}};
pub const MIN:u16=3600;
pub const MAX:u16=6000;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Clock{left:u16,boost:u16,rng:u64}
impl Clock{
    pub(crate) fn from_parts(left:u16,boost:u16,rng:u64)->Option<Self>{
        (left>0&&left<=MAX&&(boost==0||(boost>=left&&boost<=MAX))).then_some(Self{left,boost,rng})
    }
    pub(crate) fn ticks(self)->u16{self.left}
    pub(crate) fn strength_ticks(self)->u16{self.boost}
    pub(crate) fn rng(self)->u64{self.rng}
    // Independent deterministic carrier preserves its own random stream
    // on save; same Java probabilities, not a claim of Java RNG sequence.
    fn next_float(&mut self)->f32{
        self.rng=self.rng.wrapping_add(0x9e3779b97f4a7c15);
        let mut z=self.rng;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);
        ((z^(z>>31))>>40)as f32*(1./16777216.)
    }
}
fn sample(mut next:impl FnMut()->u64)->u16{
    let width=u64::from(MAX-MIN)+1;let reject=width.wrapping_neg()%width;
    loop{let n=next();if n>=reject{return MIN+(n%width)as u16;}}
}
pub(crate) fn begin(m:&mut Mob,inventory:&mut Inventory,creative:bool,boost:bool,mut next:impl FnMut()->u64)->bool{
    if !infectado(m)||m.health<=0.||!m.effects.has(EffectKind::Weakness)
        ||inventory.held().map(|s|s.item)!=Some(ITEM_GOLDEN_APPLE){return false;}
    if !creative&&!inventory.consume_from(inventory.selected,1){return false;}
    let left=sample(&mut next);
    m.resident_cure=Clock::from_parts(left,if boost{left}else{0},next());
    m.effects.remove(EffectKind::Weakness);
    // Java amplifier is min(difficulty ID - 1, 0). Peaceful's
    // otherwise negative level has no attack bonus in this engine.
    if boost{m.effects.apply(EffectKind::Strength,0,f32::from(left)/20.);}
    true
}
/// Enrol the ordinary Overworld zombie villager (including igloo
/// residents) in the native ALZ1 carrier only when a legitimate cure
/// starts. Before admission it remains the original actor and does not
/// gain invented professional data. Existing home anchor is preserved.
#[cfg(feature="qa-generic-cure-native")]
pub(crate) fn begin_generic(m:&mut Mob,inventory:&mut Inventory,creative:bool,boost:bool,next:impl FnMut()->u64)->bool{
    if m.kind!=MobKind::ZombieVillager||m.villager.is_some()||m.health<=0.||m.cure_timer>0.{return false;}
    let mut pending=*m;let at=pending.pos.block_pos();let home=pending.home_center.unwrap_or(at);
    pending.villager=Some(crate::village::VillagerData::new(None,at,home,at,home));
    pending.home_center=Some(home);
    if !begin(&mut pending,inventory,creative,boost,next){return false;}
    *m=pending;true
}

pub(crate) fn speed(pos:Vec3,mut special:impl FnMut(IVec3)->bool,mut next_float:impl FnMut()->f32)->u16{
    let mut speed=1;
    if next_float()>=0.01_f32{return speed;}
    let (x,y,z)=(pos.x as i32,pos.y as i32,pos.z as i32); // Java numeric truncation, not floor.
    let mut seen=0;
    'scan:for dx in -4..4{for dy in -4..4{for dz in -4..4{
        if special(IVec3::new(x+dx,y+dy,z+dz)){
            if next_float()<0.30_f32{speed+=1;}
            seen+=1;if seen==14{break 'scan;}
        }
    }}}
    speed
}
pub(crate) fn tick(m:&mut Mob,w:&World)->bool{
    let Some(mut clock)=m.resident_cure else{return false;};
    if !infectado(m)||m.health<=0.{m.resident_cure=None;return false;}
    let rate=speed(m.pos,|p|w.is_resident(p)&&{
        let id=w.get_block(p);id==crate::estruturas_menores::IRON_BARS||crate::block::is_bed(id)
    },||clock.next_float());
    clock.left=clock.left.saturating_sub(rate);clock.boost=clock.boost.saturating_sub(1);
    if clock.left>0{m.resident_cure=Some(clock);return false;}
    let mut healed=Mob::new(MobKind::Villager,m.pos,m.id);
    healed.villager=m.villager;healed.home_center=m.home_center;
    healed.effects.apply(EffectKind::Nausea,0,10.);
    *m=healed;true
}
#[cfg(test)]
#[test]
fn resident_cure_fixed_tick_baseline_bounds_and_debit(){
    use crate::{item::{ItemRegistry,ItemStack},math::{Vec3,IVec3},village::{VillagerData,Profession}};
    let items=ItemRegistry::new();
    let home=IVec3::new(5,150,8);
    let make=||{let mut m=Mob::new(MobKind::ZombieVillager,Vec3::new(5.5,150.,8.5),99);m.villager=Some(VillagerData::new(Some(Profession::Farmer),home,home,home,home));m.home_center=Some(home);m};
    let mut inv=Inventory::new();let world=World::new(7);
    inv.slots[0]=Some(ItemStack::new(&items,ITEM_GOLDEN_APPLE,2));
    let mut m=make();assert!(!begin(&mut m,&mut inv,false,true,||panic!()));
    m.effects.apply(EffectKind::Weakness,0,30.);
    let width=u64::from(MAX-MIN)+1;assert!(begin(&mut m,&mut inv,false,true,||width));
    assert_eq!(m.resident_cure.unwrap().ticks(),MIN);assert!(!m.effects.has(EffectKind::Weakness));assert!(m.effects.has(EffectKind::Strength));
    assert_eq!(inv.held().unwrap().count,1);assert!(!begin(&mut m,&mut inv,false,true,||panic!()));
    for _ in 0..MIN-1{assert!(!tick(&mut m,&world));}
    assert_eq!(m.kind,MobKind::ZombieVillager);assert_eq!(m.resident_cure.unwrap().ticks(),1);
    assert!(tick(&mut m,&world));assert_eq!(m.kind,MobKind::Villager);assert_eq!(m.id,99);
    assert_eq!(m.villager.unwrap().profession,Some(Profession::Farmer));assert_eq!(m.home_center,Some(home));assert!(m.effects.has(EffectKind::Nausea));
    assert!(!tick(&mut m,&world));
    let mut restart=make();restart.effects.apply(EffectKind::Weakness,0,1.);
    let mut apples=Inventory::new();apples.slots[0]=Some(ItemStack::new(&items,ITEM_GOLDEN_APPLE,2));
    assert!(begin(&mut restart,&mut apples,false,true,||width));assert_eq!(restart.resident_cure.unwrap().ticks(),MIN);
    assert!(!begin(&mut restart,&mut apples,false,true,||panic!()));
    restart.effects.apply(EffectKind::Weakness,0,1.);
    // A new weakness application permits a new apple and restart in
    // Java's mobInteract; an unmodified repeat click cannot restart it.
    assert!(begin(&mut restart,&mut apples,false,true,||width*2-1));assert_eq!(restart.resident_cure.unwrap().ticks(),MAX);
    assert!(apples.held().is_none());assert!(!restart.effects.has(EffectKind::Weakness));
    let mut m=make();m.effects.apply(EffectKind::Weakness,0,1.);
    assert!(begin(&mut m,&mut inv,true,true,||width*2-1));assert_eq!(m.resident_cure.unwrap().ticks(),MAX);
    assert_eq!(inv.held().unwrap().count,1);m.health=0.;assert!(!tick(&mut m,&world));assert!(m.resident_cure.is_none());
    println!("RESIDENT_CURE_BASELINE_OK min={MIN} max={MAX} exact_ticks=1 creative_no_debit=1 death_cancels=1 identity=1 reweaken_restart=1");
}

#[cfg(test)]
#[test]
fn resident_cure_java_accelerator_scan_order_cap_and_thresholds(){
    let p=Vec3::new(-0.75,150.9,-0.75);
    let mut calls=Vec::new();let mut draws=0;
    let n=speed(p,|at|{calls.push(at);true},||{draws+=1;0.});
    assert_eq!((n,draws,calls.len()),(15,15,14));
    assert_eq!(calls[0],IVec3::new(-4,146,-4));
    assert_eq!(calls[7],IVec3::new(-4,146,3));assert_eq!(calls[8],IVec3::new(-4,147,-4));
    let mut first=true;assert_eq!(speed(p,|_|true,||{if std::mem::take(&mut first){0.}else{0.30_f32}}),1);
    assert_eq!(speed(p,|_|panic!(),||0.01_f32),1);
    let mut count=0;assert_eq!(speed(p,|_|{count+=1;false},||0.),1);assert_eq!(count,512);
    // A block outside the truncation-based half-open 8^3 cube is ignored.
    assert_eq!(speed(p,|at|at.x==-5,||0.),1);
    println!("RESIDENT_CURE_JAVA_SPEED_OK 1percent=1 30percent=1 cap14=1 base1=1 scan_xyz=512 negative_truncation=1");
}
