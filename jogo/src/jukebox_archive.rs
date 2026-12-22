//! Rodapé externo candidato v67, ligado aos bytes DVXL que o contêm.
//! Não altera reader/writer de saves anteriores, nem grava um novo
//! arquivo por conta própria. A integração App anexa somente se há
//! discos e valida cada âncora de bloco nas duas/três dimensões.
use crate::{
    dimension::Dimension,
    enchant::EnchantSet,
    item::{ItemId,ItemName,ItemStack},
    jukebox::{Anchor,Jukeboxes,Record},
    math::IVec3,
};
const MAGIC:&[u8;4]=b"JBX1";
pub const VERSION:u32=67;
const MAX_RECORDS:usize=65_536;
const MAX_BYTES:usize=4*1024*1024;
const HASH_BYTES:usize=64; // ASCII hex SHA256, módulo próprio existente.

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ArchiveError {InvalidBase,TooLarge,Truncated,WrongVersion,WrongWorld,Corrupt,InvalidRecord,Duplicate,Orphan,Trailing}
fn base_digest(base:&[u8])->Result<String,ArchiveError>{
    if !base.starts_with(b"DVXL"){return Err(ArchiveError::InvalidBase);}
    Ok(crate::updater::sha256_hex(base))
}
/// Retorna None para jogo sem disco: a versão e os bytes do save
/// anterior ficam intocados. O chamador publica o rodapé atomicamente
/// com seu DVXL, sem criar um sidecar solto que possa ficar obsoleto.
pub fn encode(base:&[u8],boxes:&Jukeboxes,is_jukebox:impl Fn(Anchor)->bool)->Result<Option<Vec<u8>>,ArchiveError>{
    if boxes.is_empty(){return Ok(None);}
    if boxes.len()>MAX_RECORDS{return Err(ArchiveError::TooLarge);}
    let digest=base_digest(base)?;
    let mut out=Vec::new();out.extend_from_slice(MAGIC);out.extend_from_slice(&VERSION.to_le_bytes());out.extend_from_slice(digest.as_bytes());
    out.extend_from_slice(&(boxes.len() as u32).to_le_bytes());
    let mut records:Vec<_>=boxes.occupied.iter().collect();records.sort_by_key(|(&a,_)|a.key());
    for (&a,&r) in records {
        if !a.valid()||!r.valid(){return Err(ArchiveError::InvalidRecord);}
        if !is_jukebox(a){return Err(ArchiveError::Orphan);}
        out.push(a.dimension.id());
        for v in [a.pos.x,a.pos.y,a.pos.z]{out.extend_from_slice(&v.to_le_bytes());}
        out.extend_from_slice(&r.stack.item.0.to_le_bytes());
        out.extend_from_slice(&r.ticks.to_le_bytes());out.push(r.playing as u8);
        out.extend_from_slice(&r.stack.enchants.pack().to_le_bytes());
        let name=r.stack.name.as_ref().map(ItemName::as_str).unwrap_or("");
        out.push(name.len() as u8);out.extend_from_slice(name.as_bytes());
    }
    if out.len()+HASH_BYTES>MAX_BYTES{return Err(ArchiveError::TooLarge);}
    let checksum=crate::updater::sha256_hex(&out);out.extend_from_slice(checksum.as_bytes());
    Ok(Some(out))
}
struct Reader<'a>{data:&'a[u8],at:usize}
impl<'a> Reader<'a>{
    fn bytes(&mut self,n:usize)->Result<&'a[u8],ArchiveError>{
        let end=self.at.checked_add(n).ok_or(ArchiveError::Truncated)?;
        let b=self.data.get(self.at..end).ok_or(ArchiveError::Truncated)?;
        self.at=end;Ok(b)
    }
    fn u8(&mut self)->Result<u8,ArchiveError>{Ok(self.bytes(1)?[0])}
    fn u16(&mut self)->Result<u16,ArchiveError>{Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))}
    fn u32(&mut self)->Result<u32,ArchiveError>{Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))}
    fn i32(&mut self)->Result<i32,ArchiveError>{Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))}
}
pub fn decode(base:&[u8],archive:Option<&[u8]>,is_jukebox:impl Fn(Anchor)->bool)->Result<Jukeboxes,ArchiveError>{
    let Some(bytes)=archive else{return Ok(Jukeboxes::default());};
    if bytes.len()>MAX_BYTES{return Err(ArchiveError::TooLarge);}
    let end=bytes.len().checked_sub(HASH_BYTES).ok_or(ArchiveError::Truncated)?;
    let (body,checksum)=bytes.split_at(end);
    if crate::updater::sha256_hex(body).as_bytes()!=checksum{return Err(ArchiveError::Corrupt);}
    let mut r=Reader{data:body,at:0};
    if r.bytes(4)?!=MAGIC||r.u32()?!=VERSION{return Err(ArchiveError::WrongVersion);}
    if r.bytes(HASH_BYTES)?!=base_digest(base)?.as_bytes(){return Err(ArchiveError::WrongWorld);}
    let n=r.u32()? as usize;
    if n==0||n>MAX_RECORDS{return Err(ArchiveError::InvalidRecord);}
    // Não reservar a partir de contagem forjada.
    if n>(body.len()-r.at)/25{return Err(ArchiveError::Truncated);}
    let mut boxes=Jukeboxes::default();
    for _ in 0..n{
        let dim=Dimension::from_id(r.u8()?).ok_or(ArchiveError::InvalidRecord)?;
        let a=Anchor{dimension:dim,pos:IVec3::new(r.i32()?,r.i32()?,r.i32()?)};
        let item=ItemId(r.u16()?);let ticks=r.u32()?;
        let playing=match r.u8()?{0=>false,1=>true,_=>return Err(ArchiveError::InvalidRecord)};
        let packed=r.u32()?;let enchants=EnchantSet::unpack(packed);
        if enchants.pack()!=packed{return Err(ArchiveError::InvalidRecord);}
        let name_len=r.u8()? as usize;
        if name_len>crate::item::ITEM_NAME_BYTES{return Err(ArchiveError::InvalidRecord);}
        let name=if name_len==0{None}else{
            let s=std::str::from_utf8(r.bytes(name_len)?).map_err(|_|ArchiveError::InvalidRecord)?;
            let name=ItemName::new(s).ok_or(ArchiveError::InvalidRecord)?;
            if name.as_str()!=s{return Err(ArchiveError::InvalidRecord);}
            Some(name)
        };
        let record=Record{stack:ItemStack{item,count:1,durability:None,enchants,name,shulker_box:None},ticks,playing};
        if !a.valid()||!record.valid(){return Err(ArchiveError::InvalidRecord);}
        if !is_jukebox(a){return Err(ArchiveError::Orphan);}
        if boxes.occupied.insert(a,record).is_some(){return Err(ArchiveError::Duplicate);}
    }
    if r.at!=body.len(){return Err(ArchiveError::Trailing);}
    Ok(boxes)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::ItemRegistry,jukebox::{disc_id,SongCatalog,Playback},world::World,save::world_to_bytes};
    fn fixture()->SongCatalog{
        SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:synthetic","description":"fixture","length_in_seconds":4,"comparator_output":9}"#.to_vec())])
    }
    #[test]
    fn arquivo_externo_reabre_relogio_dimensoes_e_nome(){
        let base=world_to_bytes(&World::new(9));let previous=base.clone();
        let cat=fixture();let mut b=Jukeboxes::default();
        let a=Anchor{dimension:Dimension::Overworld,pos:IVec3::new(1,72,-5)};
        let other=Anchor{dimension:Dimension::Infernal,pos:a.pos};
        let mut disc=ItemStack::new(&ItemRegistry::default(),disc_id("cat").unwrap(),1);
        disc.name=ItemName::new("Música do Açude");
        for pos in [a,other]{b.insert_automation(pos,&mut Some(disc),&cat).unwrap();}
        for _ in 0..17 {b.tick(Dimension::Overworld,&cat,|_|true);}
        let exists=|x|x==a||x==other;
        let bytes=encode(&base,&b,exists).unwrap().unwrap();
        assert_eq!(base,previous);
        let mut restored=decode(&base,Some(&bytes),exists).unwrap();
        assert_eq!(restored.record(a),b.record(a));assert_eq!(restored.record(other),b.record(other));
        assert_eq!(encode(&base,&restored,exists).unwrap(),Some(bytes.clone()));
        for _ in 17..79 {assert!(restored.tick(Dimension::Overworld,&cat,|_|true).is_empty());}
        assert_eq!(restored.tick(Dimension::Overworld,&cat,|_|true),vec![Playback::Stopped{anchor:a,disc:disc.item}]);
        assert_eq!(restored.record(other).unwrap().ticks,0);
        let mut slot=[None];assert!(restored.extract_automation(a,&mut slot,&cat));assert_eq!(slot[0],Some(disc));
        assert!(restored.eject(other).is_some());
        assert_eq!(encode(&base,&restored,exists),Ok(None));
        assert!(decode(&base,None,exists).unwrap().is_empty());
        println!("JUKEBOX_ARCHIVE_OK dimensions=2 elapsed=17 stop=80 legacy_unchanged=1 nickname=1");
    }
    #[test]
    fn arquivo_recusa_mundo_orfao_truncado_e_duplicata(){
        let base=world_to_bytes(&World::new(9));let wrong=world_to_bytes(&World::new(10));
        let a=Anchor{dimension:Dimension::Overworld,pos:IVec3::new(1,72,-5)};
        let mut b=Jukeboxes::default();b.insert_automation(a,&mut Some(ItemStack::new(&ItemRegistry::default(),disc_id("cat").unwrap(),1)),&fixture()).unwrap();
        assert_eq!(encode(&base,&b,|_|false),Err(ArchiveError::Orphan));
        let bytes=encode(&base,&b,|_|true).unwrap().unwrap();
        assert_eq!(decode(&base,Some(&bytes),|_|false).unwrap_err(),ArchiveError::Orphan);
        assert_eq!(decode(&wrong,Some(&bytes),|_|true).unwrap_err(),ArchiveError::WrongWorld);
        assert!(decode(&base,Some(&bytes[..bytes.len()-2]),|_|true).is_err());
        let mut corrupt=bytes.clone();corrupt[20]^=1;
        assert_eq!(decode(&base,Some(&corrupt),|_|true).unwrap_err(),ArchiveError::Corrupt);
        let mut dup=bytes[..bytes.len()-HASH_BYTES].to_vec();
        let offset=4+4+HASH_BYTES;dup[offset..offset+4].copy_from_slice(&2u32.to_le_bytes());
        let record=dup[offset+4..].to_vec();dup.extend_from_slice(&record);
        let sha=crate::updater::sha256_hex(&dup);dup.extend_from_slice(sha.as_bytes());
        assert_eq!(decode(&base,Some(&dup),|_|true).unwrap_err(),ArchiveError::Duplicate);
        println!("JUKEBOX_ARCHIVE_NEGATIVE_OK world=1 orphan=1 truncated=1 corrupt=1 duplicate=1");
    }
}
