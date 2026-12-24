//! First singleplayer wolf QA slice; natural spawning, combat and variants
//! deliberately not enabled before Java calibration.
use crate::{dye_palette::DyeColor,math::Vec3,mobs::Mob,wolf_variant::WolfVariant};
pub const CAP:usize=1024;
// Vanilla Java 1.21.1 generated item component max_damage=64.
// Protection and repair amount deliberately not enabled in this QA slice.
pub const ARMOR_DURABILITY:u16=64;
pub fn valid_armor(s:crate::item::ItemStack)->bool{
    s.item==crate::item::ITEM_WOLF_ARMOR&&s.count==1&&
        s.durability.is_some_and(|d|(1..=ARMOR_DURABILITY).contains(&d))&&
        s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()&&!s.name.is_some_and(|n|n.is_empty())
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
