//! Payload opcional de caixas. Não modifica a escrita dos saves DVXL
//! existentes: só será ativado quando todos os portadores forem auditados.
use std::collections::BTreeMap;

use super::{crc32,write_slot,Reader,SaveError};
use crate::{
    dimension::Dimension,
    item::ItemRegistry,
    shulker_box::{BoxAnchor,BoxId,BoxOwner,BoxRecord,ShulkerBoxes,MAX_BOXES},
    storage::{ChestState,CHEST_SLOTS},
};

const MAGIC: &[u8;4] = b"SBX1";
const HEADER: usize = 12;
const MIN_RECORD: usize = 5 + CHEST_SLOTS * 10;
const MAX_RECORD: usize = 18 + CHEST_SLOTS * (10 + u8::MAX as usize);

pub fn encode(boxes: &ShulkerBoxes, claims: impl IntoIterator<Item=(BoxId,BoxOwner)>)
    -> Result<Vec<u8>,SaveError>
{
    if !boxes.validate_claims(claims) { return Err(SaveError::CorruptChunk); }
    #[cfg(feature="experimental-totem")]
    if boxes.records.values().any(|row|row.chest.slots.iter().flatten().any(|s|s.item==crate::item::ITEM_TOTEM)){return Err(SaveError::QaTotemPending);}
    // Sem caixas, nenhum byte / nenhum aumento de versão no envelope futuro.
    if boxes.records.is_empty() && boxes.next == 1 { return Ok(Vec::new()); }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&boxes.next.to_le_bytes());
    out.extend_from_slice(&(boxes.records.len() as u32).to_le_bytes());
    for (&id,row) in &boxes.records {
        out.extend_from_slice(&id.get().to_le_bytes());
        match row.owner {
            BoxOwner::Packed => out.push(0),
            BoxOwner::Placed(anchor) => {
                out.push(1);
                out.push(anchor.dimension.id());
                for v in [anchor.pos.x,anchor.pos.y,anchor.pos.z] { out.extend_from_slice(&v.to_le_bytes()); }
            }
        }
        for slot in row.chest.slots { write_slot(&mut out,slot); }
    }
    out.extend_from_slice(&crc32(&out).to_le_bytes());
    Ok(out)
}

pub fn decode(bytes: &[u8], claims: impl IntoIterator<Item=(BoxId,BoxOwner)>, items: &ItemRegistry)
    -> Result<ShulkerBoxes,SaveError>
{
    let boxes = decode_unbound(bytes,items)?;
    if !boxes.validate_claims(claims) { return Err(SaveError::CorruptChunk); }
    Ok(boxes)
}

pub(super) fn decode_unbound(bytes: &[u8], items: &ItemRegistry) -> Result<ShulkerBoxes,SaveError> {
    if bytes.is_empty() { return Ok(ShulkerBoxes::default()); }
    if bytes.len() < HEADER + 4 { return Err(SaveError::Truncated); }
    if bytes.len() > HEADER + MAX_BOXES * MAX_RECORD + 4 { return Err(SaveError::CorruptChunk); }
    let (payload,tag) = bytes.split_at(bytes.len()-4);
    if crc32(payload) != u32::from_le_bytes(tag.try_into().unwrap()) { return Err(SaveError::ChecksumMismatch); }
    let mut r = Reader {data:payload,at:0};
    if r.take(4)? != MAGIC { return Err(SaveError::BadMagic); }
    let next = r.u32()?;
    let count = r.u32()? as usize;
    if count > MAX_BOXES || payload.len() < HEADER + count * MIN_RECORD || (count == 0 && next == 1) {
        return Err(SaveError::CorruptChunk);
    }
    let mut records = BTreeMap::new();
    let mut last = 0;
    let mut canonical = Vec::with_capacity(10 + u8::MAX as usize);
    for _ in 0..count {
        let raw = r.u32()?;
        if raw <= last { return Err(SaveError::CorruptChunk); }
        last = raw;
        let id = BoxId::new(raw).ok_or(SaveError::CorruptChunk)?;
        let owner = match r.u8()? {
            0 => BoxOwner::Packed,
            1 => BoxOwner::Placed(BoxAnchor {
                dimension:Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?,
                pos:r.ivec3(0)?,
            }),
            _ => return Err(SaveError::CorruptChunk),
        };
        let mut chest = ChestState::new();
        for slot in &mut chest.slots {
            let start = r.at;
            *slot = r.slot(5)?;
            // O decoder legado perdoa nome inválido e pilha de 0; no
            // payload novo rejeitamos qualquer reparo implícito.
            canonical.clear();
            write_slot(&mut canonical,*slot);
            if r.data[start..r.at] != canonical { return Err(SaveError::CorruptChunk); }
        }
        records.insert(id,BoxRecord {owner,chest});
    }
    if r.at != payload.len() { return Err(SaveError::CorruptChunk); }
    ShulkerBoxes::restore(next,records,items).map_err(|_|SaveError::CorruptChunk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dimension::Dimension,math::IVec3,shulker_box::SHULKER_BOX_ITEM};

    fn new_header(next: u32, count: u32) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&next.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out
    }

    fn footer(out: &mut Vec<u8>) { out.extend_from_slice(&crc32(out).to_le_bytes()); }

    #[test]
    fn checksum_correto_nao_mascara_dois_donos_no_mesmo_bloco() {
        let items = ItemRegistry::new();
        let p = BoxAnchor {dimension:Dimension::Final,pos:IVec3::new(1,2,3)};
        let mut bytes = new_header(3,2);
        for id in [1u32,2] {
            bytes.extend_from_slice(&id.to_le_bytes());
            bytes.extend_from_slice(&[1,p.dimension.id()]);
            for v in [p.pos.x,p.pos.y,p.pos.z] { bytes.extend_from_slice(&v.to_le_bytes()); }
            for _ in 0..CHEST_SLOTS { write_slot(&mut bytes,None); }
        }
        footer(&mut bytes);
        let result = decode(&bytes,[1,2].map(|raw|(BoxId::new(raw).unwrap(),BoxOwner::Placed(p))),&items);
        assert!(matches!(result,Err(SaveError::CorruptChunk)));
    }

    #[test]
    fn checksum_correto_nao_aceita_caixa_aninhada_nem_item_vazio_nao_canonico() {
        let items = ItemRegistry::new();
        let id = BoxId::new(1).unwrap();
        for count in [0,1] {
            let mut bytes = new_header(2,1);
            bytes.extend_from_slice(&id.get().to_le_bytes());
            bytes.push(0);
            write_slot(&mut bytes,Some(crate::item::ItemStack::new(&items,SHULKER_BOX_ITEM,count)));
            for _ in 1..CHEST_SLOTS { write_slot(&mut bytes,None); }
            footer(&mut bytes);
            assert!(matches!(decode(&bytes,[(id,BoxOwner::Packed)],&items),Err(SaveError::CorruptChunk)));
        }
    }
}

#[cfg(all(test,feature="experimental-totem"))]
#[test]
fn totem_qa_refuses_box_payload_before_seal(){
    let items=ItemRegistry::new();
    let id=BoxId::new(1).unwrap();let mut chest=ChestState::new();
    chest.slots[0]=Some(crate::item::ItemStack::new(&items,crate::item::ITEM_TOTEM,1));
    let boxes=ShulkerBoxes::restore(2,BTreeMap::from([(id,BoxRecord{owner:BoxOwner::Packed,chest})]),&items).unwrap();
    assert!(matches!(encode(&boxes,[(id,BoxOwner::Packed)]),Err(SaveError::QaTotemPending)));
    println!("TOTEM_QA_BOX_GUARD_OK box=1 sealed=0");
}
