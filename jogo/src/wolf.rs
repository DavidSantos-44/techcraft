//! First singleplayer wolf QA slice; natural spawning, combat and variants
//! deliberately not enabled before Java calibration.
use crate::{dye_palette::DyeColor,math::Vec3,mobs::Mob,wolf_variant::WolfVariant};
pub const CAP:usize=1024;
// Vanilla Java 1.21.1 generated item component max_damage=64.
// Protection remains separate. Scoped equipped repair is verified at 8/64.
pub const ARMOR_DURABILITY:u16=64;
pub fn valid_armor(s:crate::item::ItemStack)->bool{
    s.item==crate::item::ITEM_WOLF_ARMOR&&s.count==1&&
        s.durability.is_some_and(|d|(1..=ARMOR_DURABILITY).contains(&d))&&
        s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()&&!s.name.is_some_and(|n|n.is_empty())
}
/// Java 1.21.1 wolf_food resolves to the eleven meat items only.
#[cfg(feature="qa-wolf-health-care")]
pub fn wolf_food(item:crate::item::ItemId)->bool {
    use crate::item::*;
    matches!(item,ITEM_RAW_BEEF|ITEM_RAW_CHICKEN|ITEM_COOKED_BEEF|ITEM_COOKED_CHICKEN|
        ITEM_COOKED_MUTTON|ITEM_COOKED_PORK|ITEM_COOKED_RABBIT|ITEM_RAW_MUTTON|
        ITEM_RAW_PORK|ITEM_RAW_RABBIT|ITEM_ROTTEN_FLESH)
}
/// Java 1.21.1 armor crackiness is based on remaining durability.
#[cfg(feature="qa-wolf-armor-absorb")]
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum ArmorCrack{None,Low,Medium,High}
#[cfg(feature="qa-wolf-armor-absorb")]
pub fn armor_crack(armor:Option<crate::item::ItemStack>)->ArmorCrack{
    let Some(left)=armor.and_then(|s|s.durability)else{return ArmorCrack::None;};
    let remaining=f32::from(left)/f32::from(ARMOR_DURABILITY);
    if remaining<0.32{ArmorCrack::High}else if remaining<0.69{ArmorCrack::Medium}
    else if remaining<0.95{ArmorCrack::Low}else{ArmorCrack::None}
}
#[cfg(feature="qa-wolf-armor-absorb")]
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct ArmorAbsorption{
    pub remaining:Option<crate::item::ItemStack>,
    pub crack_changed:bool,
}
/// Only a previously admitted, non-bypassing melee hit with plain body
/// armor. The last hit is absorbed in full, even when it breaks armor.
/// Unknown enchantments/metadata remain refused, not treated as plain.
#[cfg(feature="qa-wolf-armor-absorb")]
pub fn absorb_plain_melee(armor:crate::item::ItemStack,damage:f32,registry:&crate::item::ItemRegistry)->Option<ArmorAbsorption>{
    if !valid_armor(armor)||!crate::item::persistable_stack(armor,registry)
        ||!armor.enchants.is_empty()||armor.trim.is_some()||!damage.is_finite()||damage<=0.{return None;}
    let left=armor.durability?;
    let remaining=if damage.ceil()>=f32::from(left){None}else{
        let mut next=armor;next.durability=Some(left-damage.ceil()as u16);Some(next)
    };
    Some(ArmorAbsorption{remaining,crack_changed:armor_crack(Some(armor))!=armor_crack(remaining)})
}
pub const WILD_HEALTH:f32=8.; // candidate, not measured against local Java
pub const TAMED_HEALTH:f32=40.; // Mojang Java 1.20.5 release
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum WolfUse{Ignored,Failed,Tamed,OrderedSit(bool)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct WolfRecord{
    pub id:u64,pub rng:u64,pub pos:Vec3,pub yaw:f32,pub health:f32,
    pub anger:f32,pub tamed:bool,pub sitting:bool,pub collar:DyeColor,pub variant:WolfVariant,
    pub armor:Option<crate::item::ItemStack>,
}
pub fn valid(records:&[WolfRecord])->bool{
    if records.len()>CAP{return false;}
    let mut ids=std::collections::HashSet::new();
    records.iter().all(|r|r.id!=0&&r.rng!=0&&ids.insert(r.id)&&
        r.pos.x.abs()<30_000_000.&&r.pos.z.abs()<30_000_000.&&
        (0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&r.pos.y)&&r.yaw.is_finite()&&
        r.health.is_finite()&&r.health>0.&&r.health<=(if r.tamed{TAMED_HEALTH}else{WILD_HEALTH})&&
        r.anger.is_finite()&&(0.0..=20.).contains(&r.anger)&&(!r.tamed||r.anger==0.)&&(r.tamed||!r.sitting)&&(r.tamed||r.collar==DyeColor::Red)&&r.armor.is_none_or(|s|r.tamed&&valid_armor(s)))
}
pub fn snapshot(mobs:&[Mob])->Vec<WolfRecord>{
    mobs.iter().filter_map(Mob::wolf_record).collect()
}
pub fn restore(mobs:&mut Vec<Mob>,records:&[WolfRecord])->bool{
    if !valid(records)||records.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(records.iter().copied().map(Mob::from_wolf_record));true
}
pub fn encode(records:&[WolfRecord])->Option<Vec<u8>>{
    if !valid(records){return None;}
    let mut rows=records.to_vec();rows.sort_unstable_by_key(|r|r.id);
    let varied=rows.iter().any(|r|r.variant!=WolfVariant::Pale);
    let colored=varied||rows.iter().any(|r|r.collar!=DyeColor::Red);
    let mut out=Vec::with_capacity(6+rows.len()*if varied{42}else{41});out.extend_from_slice(if varied{b"WLF3"}else if colored{b"WLF2"}else{b"WLF1"});out.extend_from_slice(&(rows.len()as u16).to_le_bytes());
    for r in rows{
        for v in [r.id,r.rng]{out.extend_from_slice(&v.to_le_bytes());}
        for v in [r.pos.x,r.pos.y,r.pos.z,r.yaw,r.health,r.anger]{out.extend_from_slice(&v.to_le_bytes());}
        out.push(u8::from(r.tamed)|u8::from(r.sitting)<<1|if colored{(r.collar as u8)<<2}else{0});
        if varied{out.push(r.variant as u8);}
    }
    Some(out)
}
pub fn decode(data:&[u8])->Option<Vec<WolfRecord>>{
    let format=match data.get(..4)?{b"WLF1"=>1,b"WLF2"=>2,b"WLF3"=>3,_=>return None};
    let colored=format>=2;let varied=format==3;let row_len=if varied{42}else{41};
    let n=u16::from_le_bytes(data.get(4..6)?.try_into().ok()?)as usize;
    if n>CAP||data.len()!=6+row_len*n{return None;}
    let mut out=Vec::with_capacity(n);let mut previous=0;
    for row in data[6..].chunks_exact(row_len){
        let id=u64::from_le_bytes(row[..8].try_into().ok()?);if id<=previous||row[40] & (if colored{!63u8}else{!3u8}) !=0{return None;}previous=id;
        let f=|i|f32::from_le_bytes(row[i..i+4].try_into().unwrap());
        out.push(WolfRecord{id,rng:u64::from_le_bytes(row[8..16].try_into().ok()?),
            pos:Vec3::new(f(16),f(20),f(24)),yaw:f(28),health:f(32),anger:f(36),
            tamed:row[40]&1!=0,sitting:row[40]&2!=0,collar:if colored{DyeColor::ALL[(row[40]>>2)as usize]}else{DyeColor::Red},variant:if varied{*WolfVariant::ALL.get(row[41]as usize)?}else{WolfVariant::Pale},armor:None});
    }
    let highest=if out.iter().any(|r|r.variant!=WolfVariant::Pale){3}else if out.iter().any(|r|r.collar!=DyeColor::Red){2}else{1};
    (valid(&out)&&highest==format).then_some(out)
}

#[cfg(all(test,feature="qa-wolf-armor-repair"))]
#[test]
fn wolf_armor_repair_transaction_exact_debit_metadata_and_guards(){
    use crate::{item::{ItemRegistry,ItemStack,ItemName,ITEM_WOLF_ARMOR,ITEM_ARMADILLO_SCUTE,ITEM_STICK},
        mobs::MobKind,survival::{SurvivalState,GameMode}};
    let r=ItemRegistry::new();let mut armor=ItemStack::new(&r,ITEM_WOLF_ARMOR,1);
    armor.durability=Some(46);armor.name=ItemName::new("Guardiao QA");
    let mut w=Mob::from_wolf_record(WolfRecord{id:91012401,rng:9,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:40.,
        anger:0.,tamed:true,sitting:true,collar:DyeColor::Blue,variant:WolfVariant::Woods,armor:Some(armor)});
    let mut p=SurvivalState::new();p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_ARMADILLO_SCUTE,4));
    for (mode,hp,count)in [(GameMode::Survival,54,3),(GameMode::Creative,62,2),(GameMode::Creative,64,1)]{
        p.mode=mode;assert!(w.wolf_repair_armor_held(&mut p,&r));armor.durability=Some(hp);
        assert_eq!(w.wolf_armor(),Some(armor));assert_eq!(p.inventory.held().unwrap().count,count);
    }
    assert!(!w.wolf_repair_armor_held(&mut p,&r));assert_eq!(p.inventory.held().unwrap().count,1);
    w.wolf_remove_armor();armor.durability=Some(46);assert!(w.wolf_equip_armor(armor));
    w.wolf_toggle_sit();assert!(!w.wolf_repair_armor_held(&mut p,&r));w.wolf_toggle_sit();
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_STICK,1));assert!(!w.wolf_repair_armor_held(&mut p,&r));
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_ARMADILLO_SCUTE,1));p.health=0.;assert!(!w.wolf_repair_armor_held(&mut p,&r));
    p.health=20.;let mut wild=Mob::new(MobKind::Wolf,w.pos,9);assert!(!wild.wolf_repair_armor_held(&mut p,&r));
    assert_eq!(w.wolf_armor(),Some(armor));assert_eq!(p.inventory.held().unwrap().count,1);
    println!("WOLF_REPAIR_CORE_OK durability46_54_62_64=1 survival_debit=1 creative_debits=2 full_no_debit=1 standing_wild_wrong_dead_refused=1 metadata_preserved=1");
}

#[cfg(all(test,feature="qa-wolf-health-care"))]
#[test]
fn wolf_health_exact_meat_after_consume() {
    use crate::{item::*,mobs::MobKind,survival::{SurvivalState,GameMode}};
    let r=ItemRegistry::new();
    let mut armor=ItemStack::new(&r,ITEM_WOLF_ARMOR,1);armor.durability=Some(46);armor.name=ItemName::new("Guardiao QA");
    let record=WolfRecord{id:91012401,rng:9,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:1.,
        anger:0.,tamed:true,sitting:false,collar:DyeColor::Blue,variant:WolfVariant::Woods,armor:Some(armor)};
    let mut w=Mob::from_wolf_record(record);let mut p=SurvivalState::new();
    for (item,nutrition) in [(ITEM_RAW_BEEF,3),(ITEM_RAW_CHICKEN,2),(ITEM_COOKED_BEEF,8),
        (ITEM_COOKED_CHICKEN,6),(ITEM_COOKED_MUTTON,6),(ITEM_COOKED_PORK,8),(ITEM_COOKED_RABBIT,5),
        (ITEM_RAW_MUTTON,2),(ITEM_RAW_PORK,3),(ITEM_RAW_RABBIT,3),(ITEM_ROTTEN_FLESH,4)] {
        assert!(wolf_food(item));assert_eq!(r.get(item).unwrap().food.unwrap().hunger,nutrition);
        for (mode,count,remaining,heal) in [(GameMode::Survival,2,1,2*nutrition),
            (GameMode::Survival,1,0,2),(GameMode::Creative,1,1,2*nutrition)] {
            let mut s=ItemStack::new(&r,item,count);s.name=ItemName::new("Carne QA");
            w.health=1.;p.mode=mode;p.inventory.slots[0]=Some(s);
            assert!(w.wolf_heal_held(&mut p,&r));assert_eq!(w.health,1.+f32::from(heal));
            s.count=remaining;assert_eq!(p.inventory.held(),(remaining>0).then_some(s));
            assert!(!w.wolf_sitting());assert_eq!(w.wolf_armor(),Some(armor));
            assert_eq!((w.wolf_collar(),w.wolf_variant()),(DyeColor::Blue,WolfVariant::Woods));
        }
    }
    p.mode=GameMode::Survival;w.health=1.;
    for item in [ITEM_COD,ITEM_COOKED_COD,ITEM_SALMON,ITEM_PUFFERFISH,ITEM_POISONOUS_POTATO] {
        assert!(!wolf_food(item));let s=ItemStack::new(&r,item,1);p.inventory.slots[0]=Some(s);
        assert!(!w.wolf_heal_held(&mut p,&r));assert_eq!(p.inventory.held(),Some(s));assert_eq!(w.health,1.);
    }
    let s=ItemStack::new(&r,ITEM_COOKED_BEEF,1);p.inventory.slots[0]=Some(s);
    w.health=TAMED_HEALTH;assert!(!w.wolf_heal_held(&mut p,&r));w.health=0.;assert!(!w.wolf_heal_held(&mut p,&r));
    p.health=0.;w.health=1.;assert!(!w.wolf_heal_held(&mut p,&r));
    p.health=20.;let mut wild=Mob::new(MobKind::Wolf,w.pos,9);assert!(!wild.wolf_heal_held(&mut p,&r));
    assert_eq!(p.inventory.held(),Some(s));
    println!("WOLF_HEALTH_CORE_OK meat=11 scenarios=33 last_unit_fallback2=11 creative_retains=11 metadata=33 negatives=9");
}

#[cfg(all(test,feature="qa-wolf-armor-absorb"))]
#[test]
fn wolf_armor_absorption_rounding_cracks_and_last_hit(){
    use crate::item::*;
    use ArmorCrack::*;
    let r=ItemRegistry::new();let mut armor=ItemStack::new(&r,ITEM_WOLF_ARMOR,1);
    armor.name=ItemName::new("Escudo QA");
    let mut count=0;
    for left in 1..=64 {
        armor.durability=Some(left);
        assert_eq!(armor_crack(Some(armor)),match left{1..=20=>High,21..=44=>Medium,45..=60=>Low,_=>None});
        for damage in [0.001,0.99,1.,1.00001,2.5,63.1,64.,100.,f32::MAX] {
            let result=absorb_plain_melee(armor,damage,&r).unwrap();
            let next=(f32::from(left)-damage.ceil()).max(0.)as u16;
            let expected=if next==0{Option::None}else{let mut s=armor;s.durability=Some(next);Some(s)};
            assert_eq!(result.remaining,expected);
            assert_eq!(result.crack_changed,armor_crack(Some(armor))!=armor_crack(expected));count+=1;
        }
    }
    assert_eq!(armor_crack(Option::None),None);
    for damage in [0.,-1.,f32::NAN,f32::INFINITY] {assert!(absorb_plain_melee(armor,damage,&r).is_none());}
    let mut wrong=armor;wrong.count=2;assert!(absorb_plain_melee(wrong,1.,&r).is_none());
    wrong=armor;wrong.enchants.set(crate::enchant::Enchantment::Unbreaking,1);assert!(absorb_plain_melee(wrong,1.,&r).is_none());
    armor.durability=Some(1);
    let mut w=Mob::from_wolf_record(WolfRecord{id:91012401,rng:9,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:10.,
        anger:0.,tamed:true,sitting:true,collar:DyeColor::Blue,variant:WolfVariant::Woods,armor:Some(armor)});
    let hit=w.wolf_absorb_melee(100.,Vec3::ZERO,&r).unwrap();
    assert!(hit.remaining.is_none()&&hit.crack_changed);assert_eq!(w.health,10.);assert!(!w.wolf_sitting());
    assert!(w.wolf_absorb_melee(1.,Vec3::ZERO,&r).is_none());assert_eq!(w.health,10.);
    assert!(!w.hurt_physical(1.,Vec3::ZERO));assert_eq!(w.health,9.);
    println!("WOLF_ARMOR_ABSORB_CORE_OK stages=64 cases={} invalid=6 overflow0=1 last_break=1 stands=1 ordinary_after=1",count);
}
