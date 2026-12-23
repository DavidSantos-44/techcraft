//! Explicit QA transport, NOT a DVXL version and not routed by the game.
//! Old readers reject its distinct magic rather than silently discarding
//! live statuses. Empty statuses return the original DVXL bytes verbatim.
use super::{crc32,game_from_bytes,SaveError,SaveGame};
use crate::suspicious_stew_effects_core::StewEffects;

const MAGIC:&[u8;4]=b"SSQ1";
const PREFIX:usize=20;
const MAX_INNER:usize=16*1024*1024;

pub struct Opened {
    pub inner:Vec<u8>,
    pub game:SaveGame,
    pub effects:StewEffects,
}

pub fn seal(inner:&[u8],effects:StewEffects)->Result<Vec<u8>,SaveError>{
    if inner.len()>MAX_INNER{return Err(SaveError::CorruptChunk);}
    let game=game_from_bytes(inner)?;
    if effects.is_empty(){return Ok(inner.to_vec());}
    if !game.player.as_ref().is_some_and(|p|StewEffects::valid_player(&p.survival))||StewEffects::restore(effects.remaining_saturation(),effects.remaining_blindness(),effects.subtick()).is_none(){
        return Err(SaveError::CorruptChunk);
    }
    let mut bytes=Vec::with_capacity(PREFIX+inner.len()+4);
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&(inner.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&effects.remaining_saturation().to_le_bytes());
    bytes.extend_from_slice(&effects.remaining_blindness().to_le_bytes());
    bytes.extend_from_slice(&effects.subtick().to_le_bytes());
    bytes.extend_from_slice(inner);
    let crc=crc32(&bytes);
    bytes.extend_from_slice(&crc.to_le_bytes());
    Ok(bytes)
}

pub fn open(bytes:&[u8])->Result<Opened,SaveError>{
    if !bytes.starts_with(MAGIC){
        if bytes.len()>MAX_INNER{return Err(SaveError::CorruptChunk);}
        return Ok(Opened{inner:bytes.to_vec(),game:game_from_bytes(bytes)?,effects:StewEffects::default()});
    }
    if bytes.len()<PREFIX+4||bytes.len()>PREFIX+MAX_INNER+4{return Err(SaveError::CorruptChunk);}
    let (body,tail)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(tail.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let len=u32::from_le_bytes(body[4..8].try_into().unwrap()) as usize;
    if PREFIX.checked_add(len)!=Some(body.len()){return Err(SaveError::CorruptChunk);}
    let s=u16::from_le_bytes(body[8..10].try_into().unwrap());
    let b=u16::from_le_bytes(body[10..12].try_into().unwrap());
    let phase=f64::from_le_bytes(body[12..20].try_into().unwrap());
    let effects=StewEffects::restore(s,b,phase).filter(|e|!e.is_empty()).ok_or(SaveError::CorruptChunk)?;
    let inner=body[PREFIX..].to_vec();
    let game=game_from_bytes(&inner)?;
    if !game.player.as_ref().is_some_and(|p|StewEffects::valid_player(&p.survival)){return Err(SaveError::CorruptChunk);}
    Ok(Opened{inner,game,effects})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{world::World,save::{game_to_bytes,PlayerSave},math::Vec3,survival::SurvivalState,
        item::{ItemRegistry,ItemStack,ITEM_DIAMOND},alchemy::EffectKind,suspicious_stew_core::Flower};
    fn fixture()->Vec<u8>{
        let mut player=SurvivalState::new();player.hunger=4.;player.saturation=0.;
        player.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_DIAMOND,12));
        player.effects.apply(EffectKind::Speed,0,10.);
        let pos=Vec3::new(4.5,150.,4.5);
        game_to_bytes(&World::new(204),Some(&PlayerSave::new(pos,0.,0.,pos,player)),&Default::default())
    }
    fn fix_crc(bytes:&mut [u8]){
        let end=bytes.len()-4;let crc=crc32(&bytes[..end]);bytes[end..].copy_from_slice(&crc.to_le_bytes());
    }
    #[test]
    fn suspicious_stew_effect_profile_reopens_and_preserves_legacy(){
        let legacy=fixture();let original=open(&legacy).unwrap();
        assert!(original.effects.is_empty());assert_eq!(seal(&legacy,original.effects).unwrap(),legacy);
        let mut fx=StewEffects::default();assert!(fx.apply_stew(Flower::Dandelion.spec()));
        assert!(fx.apply_stew(Flower::AzureBluet.spec()));
        let mut current=original.game;
        assert_eq!(fx.advance_elapsed(&mut current.player.as_mut().unwrap().survival,0.125),Some(2));
        assert_eq!(fx.subtick(),0.5);
        let updated=game_to_bytes(&current.world,current.player.as_ref(),&Default::default());
        let outer=seal(&updated,fx).unwrap();assert!(game_from_bytes(&outer).is_err());
        let mut one=open(&outer).unwrap();assert_eq!(one.inner,updated);assert_eq!(one.effects,fx);
        assert_eq!(one.game.player.as_ref().unwrap().survival.hunger,6.);
        assert_eq!(one.effects.advance_elapsed(&mut one.game.player.as_mut().unwrap().survival,0.025),Some(1));
        let updated2=game_to_bytes(&one.game.world,one.game.player.as_ref(),&Default::default());
        let two=open(&seal(&updated2,one.effects).unwrap()).unwrap();
        assert_eq!(two.effects.remaining_saturation(),4);assert_eq!(two.effects.remaining_blindness(),157);
        let mut restored=two.game.player.unwrap().survival;
        assert_eq!(restored.inventory.slots[0].unwrap().count,12);assert!(restored.effects.has(EffectKind::Speed));
        let mut fx=two.effects;assert_eq!(fx.advance_ticks(&mut restored,157),Some(4));
        assert_eq!(restored.hunger,11.);assert_eq!(restored.saturation,11.);assert!(fx.is_empty());
        let pos=Vec3::new(4.5,150.,4.5);
        let final_inner=game_to_bytes(&World::new(204),Some(&PlayerSave::new(pos,0.,0.,pos,restored)),&Default::default());
        assert_eq!(seal(&final_inner,fx).unwrap(),final_inner);assert!(game_from_bytes(&final_inner).is_ok());
        println!("STEW_EFFECTS_SAVE_OK reopens=2 phase=1 legacy_exact=1 old_reject=1 pulses=7");
    }
    #[test]
    fn suspicious_stew_effect_profile_refuses_corruption(){
        let legacy=fixture();let mut fx=StewEffects::default();fx.apply_stew(Flower::Dandelion.spec());
        let outer=seal(&legacy,fx).unwrap();
        let mut failures=0;
        for (offset,value) in [(4,0xff),(8,8),(10,161),(8,0)] {
            let mut bad=outer.clone();bad[offset]=value;fix_crc(&mut bad);
            assert!(open(&bad).is_err());failures+=1;
        }
        let mut bad=outer.clone();bad[12..20].copy_from_slice(&f64::NAN.to_le_bytes());fix_crc(&mut bad);assert!(open(&bad).is_err());failures+=1;
        let mut bad=outer.clone();bad[PREFIX+1]^=1;fix_crc(&mut bad);assert!(open(&bad).is_err());failures+=1;
        let mut bad=outer.clone();bad[PREFIX+1]^=1;assert!(open(&bad).is_err());failures+=1;
        assert!(open(&outer[..outer.len()-1]).is_err());failures+=1;
        assert_eq!(failures,8);
        let empty=game_to_bytes(&World::new(204),None,&Default::default());
        assert_eq!(seal(&empty,StewEffects::default()).unwrap(),empty);
        assert!(seal(&empty,fx).is_err());
        let mut invalid=open(&legacy).unwrap().game;
        invalid.player.as_mut().unwrap().survival.hunger=4.5;
        let bytes=game_to_bytes(&invalid.world,invalid.player.as_ref(),&Default::default());
        assert!(seal(&bytes,fx).is_err());
        println!("STEW_EFFECTS_SAVE_REFUSALS_OK corrupt=8 invalid_player=2");
    }
}
