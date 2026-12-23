//! V117 transport for explicitly isolated, canonical QA player inventory only.
//! No normal dispatch; old/default readers refuse V117. Unwrapped legacy
//! bytes are never interpreted as stew components, even unknown item 795.
use super::{crc32,game_from_bytes,game_to_bytes,save_version_of,SaveError,SaveGame};
use crate::{suspicious_stew_stack::{StewSlots,StewStack,ITEM_SUSPICIOUS_STEW},
    suspicious_stew_core::{StewEffect,StewSpec},suspicious_stew_effects_core::StewEffects,
    item::{ItemRegistry,ItemName,INVENTORY_SLOTS,ITEM_NAME_BYTES}};
pub const VERSION:u32=117;
const FOOTER_MAGIC:&[u8;4]=b"STW1";
const MAX_INNER:usize=16*1024*1024;
const PREFIX:usize=29;

pub struct Opened{pub inner:Vec<u8>,pub game:SaveGame,pub slots:StewSlots,pub effects:StewEffects}

fn code(e:StewEffect)->u8{match e{
    StewEffect::Saturation=>0,StewEffect::NightVision=>1,StewEffect::FireResistance=>2,StewEffect::Blindness=>3,
    StewEffect::Weakness=>4,StewEffect::Regeneration=>5,StewEffect::Leaping=>6,StewEffect::Poison=>7,StewEffect::Wither=>8
}}
fn effect(code:u8)->Option<StewEffect>{Some(match code{
    0=>StewEffect::Saturation,1=>StewEffect::NightVision,2=>StewEffect::FireResistance,3=>StewEffect::Blindness,
    4=>StewEffect::Weakness,5=>StewEffect::Regeneration,6=>StewEffect::Leaping,7=>StewEffect::Poison,8=>StewEffect::Wither,
    _=>return None,
})}
/// Only canonical empty scratch world with player. Equality against the
/// simple writer rejects unrepresented extras, dimensions and carriers.
/// Inventory, armor/offhand raw 795 always veto. No personal world path.
fn require_scope(inner:&[u8],game:&SaveGame,slots:&StewSlots)->Result<(),SaveError>{
    let p=game.player.as_ref().ok_or(SaveError::CorruptChunk)?;
    if game.world.chunk_count()!=0||!game.world.item_frames().is_empty()||game.others.iter().any(|d|d.world.chunk_count()!=0||!d.world.item_frames().is_empty())
        ||!StewEffects::valid_player(&p.survival)||!slots.valid_projection(&p.survival.inventory)
        ||p.survival.inventory.slots.iter().chain(p.survival.armor.iter()).flatten().any(|s|s.item==ITEM_SUSPICIOUS_STEW)
        ||p.survival.offhand().is_some_and(|s|s.item==ITEM_SUSPICIOUS_STEW)
        ||game_to_bytes(&game.world,Some(p),&Default::default())!=inner{
        return Err(SaveError::CorruptChunk);
    }
    Ok(())
}
pub fn seal(inner:&[u8],slots:&StewSlots,effects:StewEffects)->Result<Vec<u8>,SaveError>{
    if inner.len()>MAX_INNER{return Err(SaveError::CorruptChunk);}
    let game=game_from_bytes(inner)?;
    if slots.is_empty()&&effects.is_empty(){return Ok(inner.to_vec());}
    require_scope(inner,&game,slots)?;
    let mut out=Vec::with_capacity(PREFIX+inner.len()+INVENTORY_SLOTS*(5+ITEM_NAME_BYTES)+4);
    out.extend_from_slice(b"DVXL");out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(FOOTER_MAGIC);out.extend_from_slice(&(inner.len() as u32).to_le_bytes());
    out.extend_from_slice(&effects.remaining_saturation().to_le_bytes());
    out.extend_from_slice(&effects.remaining_blindness().to_le_bytes());
    out.extend_from_slice(&effects.subtick().to_le_bytes());
    out.push(slots.iter().count() as u8);
    out.extend_from_slice(inner);
    for (slot,stack) in slots.iter(){
        out.extend_from_slice(&[slot as u8,code(stack.spec().kind)]);
        out.extend_from_slice(&stack.spec().ticks.to_le_bytes());
        let name=stack.name();
        let name=name.as_ref().map(ItemName::as_str).unwrap_or("");
        out.push(name.len() as u8);out.extend_from_slice(name.as_bytes());
    }
    let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());Ok(out)
}
pub fn open(data:&[u8])->Result<Opened,SaveError>{
    if save_version_of(data)!=Some(VERSION){
        if data.len()>MAX_INNER{return Err(SaveError::CorruptChunk);}
        return Ok(Opened{inner:data.to_vec(),game:game_from_bytes(data)?,slots:StewSlots::default(),effects:StewEffects::default()});
    }
    if data.len()<PREFIX+4||data.len()>PREFIX+MAX_INNER+INVENTORY_SLOTS*(5+ITEM_NAME_BYTES)+4{return Err(SaveError::CorruptChunk);}
    let (body,tail)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(tail.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    if &body[8..12]!=FOOTER_MAGIC{return Err(SaveError::CorruptChunk);}
    let len=u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    if len>MAX_INNER{return Err(SaveError::CorruptChunk);}
    let end=PREFIX.checked_add(len).filter(|&end|end<=body.len()).ok_or(SaveError::CorruptChunk)?;
    let sat=u16::from_le_bytes(body[16..18].try_into().unwrap());
    let blind=u16::from_le_bytes(body[18..20].try_into().unwrap());
    let fraction=f64::from_le_bytes(body[20..28].try_into().unwrap());
    let effects=StewEffects::restore(sat,blind,fraction).ok_or(SaveError::CorruptChunk)?;
    let count=body[28] as usize;
    if count>INVENTORY_SLOTS||(count==0&&effects.is_empty()){return Err(SaveError::CorruptChunk);}
    let inner=body[PREFIX..end].to_vec();
    let game=game_from_bytes(&inner)?;
    let mut slots=StewSlots::default();let mut cursor=end;
    let reg=ItemRegistry::suspicious_stew_qa_registry();
    let p=game.player.as_ref().ok_or(SaveError::CorruptChunk)?;
    let mut prev=None;
    for _ in 0..count{
        let header=body.get(cursor..cursor+5).ok_or(SaveError::CorruptChunk)?;
        let slot=header[0] as usize;
        if prev.is_some_and(|last|last>=slot){return Err(SaveError::CorruptChunk);}
        prev=Some(slot);
        let spec=StewSpec{kind:effect(header[1]).ok_or(SaveError::CorruptChunk)?,ticks:u16::from_le_bytes(header[2..4].try_into().unwrap())};
        let len=header[4] as usize;cursor+=5;
        if len>ITEM_NAME_BYTES{return Err(SaveError::CorruptChunk);}
        let raw=body.get(cursor..cursor+len).ok_or(SaveError::CorruptChunk)?;cursor+=len;
        let name=if raw.is_empty(){None}else{
            let text=std::str::from_utf8(raw).map_err(|_|SaveError::CorruptChunk)?;
            let name=ItemName::new(text).filter(|n|n.as_str()==text).ok_or(SaveError::CorruptChunk)?;Some(name)
        };
        let stack=StewStack::from_spec(spec,name,&reg).ok_or(SaveError::CorruptChunk)?;
        if !slots.insert(slot,stack,&p.survival.inventory){return Err(SaveError::CorruptChunk);}
    }
    if cursor!=body.len(){return Err(SaveError::CorruptChunk);}
    require_scope(&inner,&game,&slots)?;
    Ok(Opened{inner,game,slots,effects})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{math::Vec3,world::World,save::PlayerSave,survival::SurvivalState,
        suspicious_stew_core::Flower,suspicious_stew_stack::StewUse,
        item::{ItemStack,ITEM_DIAMOND,ITEM_BOWL}};
    fn bytes(p:SurvivalState)->Vec<u8>{
        let pos=Vec3::new(4.5,150.,4.5);
        game_to_bytes(&World::new(204),Some(&PlayerSave::new(pos,0.,0.,pos,p)),&Default::default())
    }
    fn fix_crc(data:&mut [u8]){let n=data.len()-4;let crc=crc32(&data[..n]);data[n..].copy_from_slice(&crc.to_le_bytes());}
    #[test]
    fn suspicious_stew_stack_v117_two_reopens_no_duplication(){
        let reg=ItemRegistry::suspicious_stew_qa_registry();let mut p=SurvivalState::new();
        p.hunger=4.;p.saturation=0.;p.inventory.slots[5]=Some(ItemStack::new(&reg,ITEM_DIAMOND,7));
        let legacy=bytes(p.clone());assert_eq!(seal(&legacy,&StewSlots::default(),StewEffects::default()).unwrap(),legacy);
        let mut slots=StewSlots::default();let fx=StewEffects::default();
        let sat=StewStack::from_spec(Flower::Dandelion.spec(),ItemName::new("Saturação"),&reg).unwrap();
        let night=StewStack::from_spec(Flower::Poppy.spec(),None,&reg).unwrap();
        assert!(slots.insert(0,sat,&p.inventory));assert!(slots.insert(1,night,&p.inventory));
        let outer=seal(&legacy,&slots,fx).unwrap();assert_eq!(save_version_of(&outer),Some(117));assert!(game_from_bytes(&outer).is_err());
        let mut one=open(&outer).unwrap();assert_eq!(one.inner,legacy);assert_eq!(one.slots,slots);
        let mut p=one.game.player.take().unwrap().survival;
        let mut fx=one.effects;let mut usefx=StewUse::default();assert!(usefx.begin(&p,&one.slots));
        assert!(usefx.advance(true,31,&mut p,&mut one.slots,&mut fx,&reg).is_none());assert_eq!(p.hunger,4.);
        assert_eq!(usefx.advance(true,1,&mut p,&mut one.slots,&mut fx,&reg),Some(sat.spec()));
        assert_eq!(p.inventory.slots[0].unwrap().item,ITEM_BOWL);assert_eq!(one.slots.get(0),None);
        assert_eq!(p.hunger,10.);assert_eq!(fx.remaining_saturation(),7);
        assert_eq!(fx.advance_elapsed(&mut p,0.125),Some(2));
        assert!(one.slots.move_slot(1,9,&p.inventory));
        let updated=bytes(p);let outer2=seal(&updated,&one.slots,fx).unwrap();
        let mut two=open(&outer2).unwrap();assert_eq!(two.inner,updated);assert_eq!(two.slots.get(9),Some(night));assert_eq!(two.effects.subtick(),0.5);
        let mut p=two.game.player.take().unwrap().survival;assert_eq!(p.inventory.slots[5].unwrap().count,7);
        assert_eq!(two.effects.advance_elapsed(&mut p,0.025),Some(1));assert_eq!(two.effects.advance_ticks(&mut p,4),Some(4));assert_eq!(p.hunger,17.);
        assert!(two.slots.move_slot(9,1,&p.inventory));p.inventory.selected=1;
        let mut use2=StewUse::default();assert!(use2.begin(&p,&two.slots));
        assert_eq!(use2.advance(true,32,&mut p,&mut two.slots,&mut two.effects,&reg),Some(night.spec()));
        let final_inner=bytes(p);assert_eq!(seal(&final_inner,&two.slots,two.effects).unwrap(),final_inner);
        assert!(game_from_bytes(&final_inner).is_ok());
        println!("STEW_STACK_V117_OK claims=2 reopens=2 bowls=2 pulse7=1 phase=1 legacy_exact=1 old_refused=1");
    }
    #[test]
    fn suspicious_stew_stack_v117_strict_refusals(){
        let reg=ItemRegistry::suspicious_stew_qa_registry();let p=SurvivalState::new();
        let legacy=bytes(p.clone());let mut slots=StewSlots::default();
        let stack=StewStack::from_spec(Flower::Dandelion.spec(),None,&reg).unwrap();
        assert!(slots.insert(0,stack,&p.inventory));assert!(slots.insert(1,stack,&p.inventory));
        let outer=seal(&legacy,&slots,StewEffects::default()).unwrap();let start=PREFIX+legacy.len();
        for (off,value) in [(start,36),(start+1,255),(start+2,6),(start+4,25),(start+5,0),(28,37)]{
            let mut corrupt=outer.clone();corrupt[off]=value;fix_crc(&mut corrupt);assert!(open(&corrupt).is_err());
        }
        let mut bad=outer.clone();bad[8]^=1;fix_crc(&mut bad);assert!(open(&bad).is_err());
        let mut bad=outer.clone();bad[PREFIX]^=1;assert!(open(&bad).is_err());
        let mut occupied=p.clone();occupied.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_DIAMOND,1));
        assert!(seal(&bytes(occupied),&slots,StewEffects::default()).is_err());
        let mut raw=p;raw.inventory.slots[10]=Some(ItemStack::new(&reg,ITEM_SUSPICIOUS_STEW,1));
        let raw_legacy=bytes(raw);
        assert!(seal(&raw_legacy,&slots,StewEffects::default()).is_err());
        let legacy_open=open(&raw_legacy).unwrap();assert!(legacy_open.slots.is_empty());
        assert_eq!(legacy_open.inner,raw_legacy); // unknown legacy ID is not a claim
        let pos=Vec3::new(4.5,150.,4.5);
        let mut world=World::new(204);
        world.set_block_quiet(crate::math::IVec3::new(1,149,1),crate::block::STONE);
        assert!(world.chunk_count()>0);
        let outside=game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,SurvivalState::new())),&Default::default());
        assert!(seal(&outside,&slots,StewEffects::default()).is_err());
        println!("STEW_STACK_V117_REFUSALS_OK corrupt=8 scope=3 legacy_unknown_unclaimed=1");
    }
}
