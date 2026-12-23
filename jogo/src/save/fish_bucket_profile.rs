//! V94 outer metadata. V21 COD1 rows and all legacy slot bytes remain
//! unchanged when no payload exists. The tagged, item-specific fish health
//! lives in the slot itself; the outer carrier certifies all such slots and
//! names bound by exact dimension + live cod ID. No frame-time work.
use super::*;
use std::collections::BTreeMap;
const TAG:&[u8;4]=b"FSH1";
const FOOT:&[u8;4]=b"FSF1";
const MAX_ROWS:usize=crate::cod::ARCHIVE_CAP*3;
const MAX_BYTES:usize=4+4+4+4+MAX_ROWS*(1+4+1+crate::item::ITEM_NAME_BYTES);

fn fish(s:ItemStack)->bool{s.item==crate::item::ITEM_COD_BUCKET&&s.fish_bucket_health.is_some()}
pub(super) fn live_claims(player:Option<&PlayerSave>,world:&World,extras:&SaveExtras,others:&[(&World,&SaveExtras)],accept:fn(ItemStack)->bool)->Vec<ItemStack>{
    let mut claims=Vec::new();
    if let Some(p)=player{collect_survival_component_claims(&p.survival,&mut claims,accept);}
    for (w,e) in std::iter::once((world,extras)).chain(others.iter().copied()){
        dimension_component_claims(w,&VanillaSavedSlots::from(e),e.tech,None,&mut claims,accept,false);
    }
    claims
}
pub(super) fn loaded_claims(game:&SaveGame,accept:fn(ItemStack)->bool)->Vec<ItemStack>{
    let mut claims=Vec::new();
    if let Some(p)=game.player.as_ref(){collect_survival_component_claims(&p.survival,&mut claims,accept);}
    let slots=VanillaSavedSlots{furnaces:&game.furnaces,chests:&game.chests,enchanting:&game.enchanting,anvils:&game.anvils,brewing:Some(&game.brewing)};
    dimension_component_claims(&game.world,&slots,Some(&game.tech),None,&mut claims,accept,false);
    for d in &game.others{
        let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        dimension_component_claims(&d.world,&slots,Some(&d.tech),None,&mut claims,accept,false);
    }
    claims
}
pub(super) fn has_claims(game:&SaveGame)->bool{!loaded_claims(game,fish).is_empty()}
pub(super) fn claims_signature(claims:&[ItemStack])->(u32,u32){
    // Deterministic multiset of complete payload bytes; slot ownership is
    // preserved by the inner save itself. Multiple identical buckets are legal.
    let mut rows:Vec<Vec<u8>>=claims.iter().map(|&stack|{let mut b=Vec::new();write_slot(&mut b,Some(stack));b}).collect();
    rows.sort_unstable();
    let mut bytes=Vec::new();
    for r in rows{bytes.extend_from_slice(&(r.len()as u16).to_le_bytes());bytes.extend_from_slice(&r);}
    (claims.len()as u32,crc32(&bytes))
}
pub(super) fn wrap_game(mut base:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let claims=live_claims(player,world,extras,others,fish);
    let mut names:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .flat_map(|w|w.cod_records().iter().filter_map(move|r|r.name.map(|name|(w.dimension.id(),r.id,name)))).collect();
    if claims.is_empty()&&names.is_empty(){return base;}
    names.sort_unstable_by_key(|(dim,id,_)|(*dim,*id));
    let inner=save_version_of(&base).expect("DVXL writer");
    debug_assert!(supported_pre_fish_version(inner));
    base.truncate(base.len()-4);
    let start=base.len();
    base.extend_from_slice(TAG);
    let (count,signature)=claims_signature(&claims);
    base.extend_from_slice(&count.to_le_bytes());base.extend_from_slice(&signature.to_le_bytes());
    base.extend_from_slice(&(names.len()as u32).to_le_bytes());
    for (dim,id,name) in names{
        base.push(dim);base.extend_from_slice(&id.to_le_bytes());
        base.push(name.as_str().len()as u8);base.extend_from_slice(name.as_str().as_bytes());
    }
    let n=(base.len()-start)as u32;
    base.extend_from_slice(&n.to_le_bytes());base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&SAVE_VERSION_FISH_BUCKET.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    base
}

pub(super) fn open(data:&[u8])->Result<SaveGame,SaveError>{
    if data.len()<8+16+12+4||save_version_of(data)!=Some(SAVE_VERSION_FISH_BUCKET){return Err(SaveError::CorruptChunk);}
    let (body,check)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(check.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;
    if &body[f+8..]!=FOOT{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if !(16..=MAX_BYTES).contains(&n)||!supported_pre_fish_version(inner){return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    let mut game=game_from_bytes_body(&base)?;
    let mut r=Reader{data:&body[start..f],at:0};
    if r.take(4)?!=TAG{return Err(SaveError::CorruptChunk);}
    let count=r.u32()?;let signature=r.u32()?;let rows=r.u32()?as usize;
    if rows>MAX_ROWS||(rows==0&&count==0){return Err(SaveError::CorruptChunk);}
    let claims=loaded_claims(&game,fish);
    if claims_signature(&claims)!=(count,signature){return Err(SaveError::CorruptChunk);}
    let reg=ItemRegistry::new();
    if claims.into_iter().any(|s|!crate::item::persistable_stack(s,&reg)){return Err(SaveError::CorruptChunk);}
    let mut previous=None;
    let mut grouped:BTreeMap<u8,Vec<(u32,ItemName)>>=BTreeMap::new();
    for _ in 0..rows{
        let dim=r.u8()?;let id=r.u32()?;let len=r.u8()?as usize;
        let raw=r.take(len)?;
        let name=std::str::from_utf8(raw).ok().and_then(ItemName::new).ok_or(SaveError::CorruptChunk)?;
        if name.as_str().as_bytes()!=raw||previous.is_some_and(|k|k>=(dim,id)){return Err(SaveError::CorruptChunk);}
        previous=Some((dim,id));grouped.entry(dim).or_default().push((id,name));
    }
    if r.at!=n{return Err(SaveError::CorruptChunk);}
    for (dim,names) in grouped{
        let world=if game.world.dimension.id()==dim{&mut game.world}
            else{&mut game.others.iter_mut().find(|d|d.dimension.id()==dim).ok_or(SaveError::CorruptChunk)?.world};
        let mut records=world.cod_records().to_vec();
        for (id,name) in names{
            let record=records.iter_mut().find(|x|x.id==id&&x.health>0).ok_or(SaveError::CorruptChunk)?;
            if record.name.replace(name).is_some(){return Err(SaveError::CorruptChunk);}
        }
        if !world.set_cod_records(&records){return Err(SaveError::CorruptChunk);}
    }
    game.versao=SAVE_VERSION_FISH_BUCKET;Ok(game)
}
