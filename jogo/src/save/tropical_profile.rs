//! V102 outer profile, explicit tropical marker in COD1 and typed bucket
//! payload. Identity is dimension + entity id, never row position.
use super::*;
use crate::{cod::FishSpecies,tropical_fish::TropicalVariant};
const TAG:&[u8;4]=b"TRF1";
const FOOT:&[u8;4]=b"TRFF";
const MAX_ROWS:usize=crate::cod::ARCHIVE_CAP*3;
const MAX_BYTES:usize=16+MAX_ROWS*9;
fn tropical(s:ItemStack)->bool{s.item==crate::item::ITEM_TROPICAL_FISH_BUCKET}
fn rows<'a>(worlds:impl Iterator<Item=&'a World>)->Vec<(u8,u32,TropicalVariant)>{
    let mut rows:Vec<_>=worlds.flat_map(|w|w.cod_records().iter().filter(|r|r.species==FishSpecies::Tropical)
        .map(move|r|(w.dimension.id(),r.id,r.tropical.expect("validated tropical record")))).collect();
    rows.sort_unstable_by_key(|(dim,id,_)|(*dim,*id));rows
}
fn loaded_rows(g:&SaveGame)->Vec<(u8,u32,TropicalVariant)>{rows(std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)))}
pub(super) fn has_claims(g:&SaveGame)->bool{!fish_bucket_profile::loaded_claims(g,tropical).is_empty()||!loaded_rows(g).is_empty()}
pub(super) fn wrap_game(mut base:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let claims=fish_bucket_profile::live_claims(player,world,extras,others,tropical);
    let rows=rows(std::iter::once(world).chain(others.iter().map(|(w,_)|*w)));
    if claims.is_empty()&&rows.is_empty(){return base;}
    let inner=save_version_of(&base).expect("DVXL writer");debug_assert!(supported_pre_tropical_version(inner));
    base.truncate(base.len()-4);let start=base.len();base.extend_from_slice(TAG);
    let (count,sig)=fish_bucket_profile::claims_signature(&claims);
    base.extend_from_slice(&count.to_le_bytes());base.extend_from_slice(&sig.to_le_bytes());
    base.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for (dim,id,variant) in rows{base.push(dim);base.extend_from_slice(&id.to_le_bytes());base.extend_from_slice(&variant.packed().to_le_bytes());}
    let n=(base.len()-start)as u32;base.extend_from_slice(&n.to_le_bytes());base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&SAVE_VERSION_TROPICAL_FISH.to_le_bytes());let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());base
}
pub(super) fn open(data:&[u8])->Result<SaveGame,SaveError>{
    if data.len()<40||save_version_of(data)!=Some(SAVE_VERSION_TROPICAL_FISH){return Err(SaveError::CorruptChunk);}
    let (body,check)=data.split_at(data.len()-4);if crc32(body)!=u32::from_le_bytes(check.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;if &body[f+8..]!=FOOT{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if !(16..=MAX_BYTES).contains(&n)||!supported_pre_tropical_version(inner){return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    let mut g=game_from_bytes_without_tropical(&base)?;
    let claims=fish_bucket_profile::loaded_claims(&g,tropical);
    let mut r=Reader{data:&body[start..f],at:0};if r.take(4)?!=TAG{return Err(SaveError::CorruptChunk);}
    let count=r.u32()?;let sig=r.u32()?;let count_rows=r.u32()?as usize;
    if count_rows>MAX_ROWS||n!=16+count_rows*9||(count==0&&count_rows==0)||fish_bucket_profile::claims_signature(&claims)!=(count,sig){return Err(SaveError::CorruptChunk);}
    let items=ItemRegistry::new();if claims.into_iter().any(|s|!crate::item::persistable_stack(s,&items)){return Err(SaveError::CorruptChunk);}
    let mut decoded=Vec::with_capacity(count_rows);let mut previous=None;
    for _ in 0..count_rows{
        let dim=r.u8()?;let id=r.u32()?;let v=TropicalVariant::from_packed(r.u32()?).ok_or(SaveError::CorruptChunk)?;
        if previous.is_some_and(|k|k>=(dim,id)){return Err(SaveError::CorruptChunk);}
        previous=Some((dim,id));decoded.push((dim,id,v));
    }
    if !decoded.iter().map(|&(d,id,_)|(d,id)).eq(loaded_rows(&g).into_iter().map(|(d,id,_)|(d,id))){return Err(SaveError::CorruptChunk);}
    for w in std::iter::once(&mut g.world).chain(g.others.iter_mut().map(|d|&mut d.world)){
        let dim=w.dimension.id();let mut records=w.cod_records().to_vec();
        for rec in records.iter_mut().filter(|r|r.species==FishSpecies::Tropical){
            let pos=decoded.binary_search_by_key(&(dim,rec.id),|(d,id,_)|(*d,*id)).map_err(|_|SaveError::CorruptChunk)?;
            rec.tropical=Some(decoded[pos].2);
        }
        if !w.set_cod_records(&records){return Err(SaveError::CorruptChunk);}
    }
    g.versao=SAVE_VERSION_TROPICAL_FISH;Ok(g)
}
