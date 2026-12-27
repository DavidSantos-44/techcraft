//! SGI1: selected trap loot item's exact native slot attachment. The old
//! native writer is deliberately unchanged and rejects unprojected payloads.
//! App scope and path authentication are separate from this data parser.
use super::*;
use crate::item::{ArmorSlot,ItemComponents,ItemRegistry,ItemStack};
use std::collections::BTreeMap;
pub(super) const VERSION:u32=u32::from_le_bytes(*b"SGI1");
const FOOT:&[u8;4]=b"SGIF";
const MAX:usize=1024;
const MAX_PAYLOAD:usize=MAX*300+4;
fn err()->SaveError{SaveError::CorruptChunk}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) enum Key{Inventory(u16),Equipment(u8),Offhand,Ender(u8),Chest{pos:[i32;3],slot:u8},Drop(u16)}
pub(crate) type Rows=BTreeMap<Key,ItemStack>;
impl Key{
    fn write(self,out:&mut Vec<u8>){match self{
        Self::Inventory(i)=>{out.push(0);out.extend(i.to_le_bytes());},
        Self::Equipment(i)=>out.extend([1,i]),Self::Offhand=>out.push(2),Self::Ender(i)=>out.extend([3,i]),
        Self::Chest{pos,slot}=>{out.push(4);for x in pos{out.extend(x.to_le_bytes());}out.push(slot);},
        Self::Drop(i)=>{out.push(5);out.extend(i.to_le_bytes());},
    }}
    fn read(r:&mut Reader<'_>)->Result<Self,SaveError>{Ok(match r.u8()?{
        0=>Self::Inventory(r.u16()?),1=>Self::Equipment(r.u8()?),2=>Self::Offhand,3=>Self::Ender(r.u8()?),
        4=>Self::Chest{pos:[r.i32()?,r.i32()?,r.i32()?],slot:r.u8()?},5=>Self::Drop(r.u16()?),_=>return Err(err())})}
}
pub(crate) fn core(s:ItemStack)->ItemStack{ItemStack{components:ItemComponents::EMPTY,durability:if s.components.bytes()[3]==1&&s.durability==Some(0){Some(1)}else{s.durability},..s}}
fn canonical(s:ItemStack)->Vec<u8>{let mut out=Vec::new();write_slot(&mut out,Some(s));out}
fn scope(g:&SaveGame)->bool{g.base_seed==956&&g.dimension==Dimension::Overworld&&g.world.seed==956&&g.player.is_some()}
fn target(g:&mut SaveGame,key:Key)->Option<&mut ItemStack>{match key{
    Key::Inventory(i)=>g.player.as_mut()?.survival.inventory.slots.get_mut(i as usize)?.as_mut(),
    Key::Equipment(i) if i==ArmorSlot::Helmet as u8=>g.player.as_mut()?.survival.armor.get_mut(i as usize)?.as_mut(),
    Key::Offhand=>g.player.as_mut()?.survival.offhand_slot_mut().as_mut(),
    Key::Ender(i)=>g.player.as_mut()?.survival.skeleton_item_ender_mut()?.slots.get_mut(i as usize)?.as_mut(),
    Key::Chest{pos:[x,y,z],slot}=>{
        let p=IVec3::new(x,y,z);if !g.world.is_resident(p)||!(crate::block::is_chest(g.world.get_block(p))||crate::barrel::is_barrel(g.world.get_block(p))){return None}
        g.chests.get_mut(&p)?.slots.get_mut(slot as usize)?.as_mut()
    },
    Key::Drop(i)=>Some(&mut g.world.skeleton_item_drop_rows_mut().get_mut(i as usize)?.stack),_=>None,
}}
fn attach(g:&mut SaveGame,key:Key,stack:ItemStack,items:&ItemRegistry)->Result<(),SaveError>{
    if !scope(g)||stack.components.is_empty()||ItemComponents::restore_skeleton_gear(core(stack),stack.components.bytes(),items)!=Some(stack){return Err(err())}
    if matches!(key,Key::Equipment(_))&&stack.item!=crate::item::ITEM_IRON_HELMET{return Err(err())}
    let slot=target(g,key).ok_or_else(err)?;
    if *slot!=core(stack){return Err(err())}*slot=stack;Ok(())
}
pub(crate) fn wrap(mut base:Vec<u8>,rows:&Rows,items:&ItemRegistry)->Result<Vec<u8>,SaveError>{
    let inner=save_version_of(&base).filter(|v|*v!=VERSION&&supported_disk_version(*v)).ok_or_else(err)?;
    let mut g=game_from_bytes(&base)?;if !scope(&g)||rows.len()>MAX{return Err(err())}
    if rows.is_empty(){return Ok(base)}
    let mut payload=Vec::new();payload.extend((rows.len() as u32).to_le_bytes());
    for (&key,&s) in rows{attach(&mut g,key,s,items)?;key.write(&mut payload);
        let slot=canonical(core(s));payload.extend((slot.len() as u16).to_le_bytes());payload.extend(slot);payload.extend(s.components.bytes());}
    if payload.len()>MAX_PAYLOAD{return Err(err())}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());game_from_bytes(&base)?;Ok(base)
}
/// The signed App has verified path, scene, seed and old file digest.
pub(crate) fn write_scoped(path:&std::path::Path,old_hash:&str,base:Vec<u8>,rows:&Rows,items:&ItemRegistry)->Result<(),SaveError>{
    let old=std::fs::read(path)?;if crate::updater::sha256_hex(&old)!=old_hash{return Err(err())}
    if !scope(&game_from_bytes(&old)?){return Err(err())}
    let sealed=wrap(base,rows,items)?;checked_save_write(path,&sealed)
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|c|c.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let foot=end-12;if &bytes[foot+8..end]!=FOOT{return Err(err())}
    let length=u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap()) as usize;
    let inner=u32::from_le_bytes(bytes[foot+4..foot+8].try_into().unwrap());
    if length>MAX_PAYLOAD||inner==VERSION||!supported_disk_version(inner){return Err(err())}
    let start=foot.checked_sub(length).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;if !scope(&g){return Err(err())}
    let items=ItemRegistry::new();let mut r=Reader{data:&bytes[start..foot],at:0};let n=r.u32()?as usize;
    if n==0||n>MAX{return Err(err())}
    let mut prev=None;for _ in 0..n{
        let key=Key::read(&mut r)?;if prev.is_some_and(|p|p>=key){return Err(err())}prev=Some(key);
        let size=r.u16()?as usize;if !(10..=265).contains(&size){return Err(err())}
        let raw=r.take(size)?;let mut sr=Reader{data:raw,at:0};let plain=sr.slot(5)?.ok_or_else(err)?;
        if sr.at!=size||canonical(plain)!=raw{return Err(err())}
        let b=r.take(4)?.try_into().map_err(|_|err())?;
        let typed=ItemComponents::restore_skeleton_gear(plain,b,&items).ok_or_else(err)?;
        attach(&mut g,key,typed,&items)?;
    }
    if r.at!=length{return Err(err())}g.versao=VERSION;Ok(g)
}
#[test]
fn skeleton_trap_item_profile_native_slots_zero_ground_and_old_inner(){
    use crate::{horse::skeleton_equipment::{Gear,Kind,Levels,typed_gear_stack},item::{ITEM_BOW,ITEM_IRON_HELMET},drops::DroppedItem};
    let items=ItemRegistry::new();let p=Vec3::new(8.5,220.,8.5);let mut w=World::new(956);
    w.set_block_quiet(IVec3::new(8,219,8),crate::block::STONE);
    let mut l=[0;11];l[Kind::Power as usize]=5;let level=Levels::from_bytes(Gear::Bow,l).unwrap();
    let mut bow=ItemStack::new(&items,ITEM_BOW,1);bow.durability=Some(0);
    let bow=typed_gear_stack(bow,Gear::Bow,level,&items).unwrap();
    let mut h=[0;11];h[Kind::Protection as usize]=4;let h=Levels::from_bytes(Gear::IronHelmet,h).unwrap();
    let helm=typed_gear_stack(ItemStack::new(&items,ITEM_IRON_HELMET,1),Gear::IronHelmet,h,&items).unwrap();
    let mut player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
    player.survival.inventory.slots[0]=Some(core(bow));player.survival.armor[ArmorSlot::Helmet as usize]=Some(core(helm));
    let d=DroppedItem::new(core(bow),p,Vec3::ZERO);w.set_drop_records(&[d],&items).unwrap();
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let base=game_to_bytes_dimensions(956,&w,Some(&player),&ex,&[]);
    let rows=Rows::from([(Key::Inventory(0),bow),(Key::Equipment(ArmorSlot::Helmet as u8),helm),(Key::Drop(0),bow)]);
    let sealed=wrap(base.clone(),&rows,&items).unwrap();assert_eq!(save_version_of(&sealed),Some(VERSION));let mut g=game_from_bytes(&sealed).unwrap();
    let su=g.player.unwrap().survival;assert_eq!(su.inventory.slots[0],Some(bow));assert_eq!(su.armor[ArmorSlot::Helmet as usize],Some(helm));assert_eq!(g.world.take_drop_records()[0].stack,bow);
    let end=sealed.len()-4;let foot=end-12;let start=foot-u32::from_le_bytes(sealed[foot..foot+4].try_into().unwrap())as usize;
    let mut bare=sealed[..start].to_vec();bare[4..8].copy_from_slice(&sealed[foot+4..foot+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,base);
    assert!(wrap(base.clone(),&Rows::from([(Key::Inventory(1),bow)]),&items).is_err());
    assert!(wrap(base.clone(),&Rows::from([(Key::Equipment(ArmorSlot::Helmet as u8),bow)]),&items).is_err());
    let mut bad=sealed.clone();bad[start+4]=255;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    if let Some(path)=std::env::var_os("TECHCRAFT_SGI_WITNESS"){std::fs::write(path,&sealed).unwrap();}
    println!("SKELETON_TRAP_ITEM_PROFILE_OK SGI1=1 inventory=1 armor=1 ground=1 zero=1 exact_inner=1 malformed=3");
}
