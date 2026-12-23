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
        let record=Record{stack:ItemStack{item,count:1,durability:None,enchants,name,shulker_box:None,hive_payload:None,fish_bucket_health:None,#[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))] stew_payload:None},ticks,playing};
        if !a.valid()||!record.valid(){return Err(ArchiveError::InvalidRecord);}
        if !is_jukebox(a){return Err(ArchiveError::Orphan);}
        if boxes.occupied.insert(a,record).is_some(){return Err(ArchiveError::Duplicate);}
    }
    if r.at!=body.len(){return Err(ArchiveError::Trailing);}
    Ok(boxes)
}

const FOOTER:&[u8;4]=b"JBF1";
fn checked_body(bytes:&[u8])->Result<(&[u8],u32),ArchiveError>{
    if bytes.len()<12{return Err(ArchiveError::Truncated);}
    let (body,crc)=bytes.split_at(bytes.len()-4);
    if !body.starts_with(b"DVXL"){return Err(ArchiveError::InvalidBase);}
    if crate::texpack::crc32(body)!=u32::from_le_bytes(crc.try_into().unwrap()){
        return Err(ArchiveError::Corrupt);
    }
    let version=u32::from_le_bytes(body[4..8].try_into().unwrap());
    if version==0{return Err(ArchiveError::WrongVersion);}
    Ok((body,version))
}
/// Integração separável no writer externo de SaveGame. `has_new_content`
/// significa bloco jukebox (também vazio) ou item/disco em slots do
/// jogo, inclusive dimensões inativas. O archive ocupado é opcional,
/// mas a versão 67 identifica mesmo um mundo com jukebox vazia.
pub fn wrap_game(mut base:Vec<u8>,boxes:&Jukeboxes,has_new_content:bool,
    is_jukebox:impl Fn(Anchor)->bool)->Result<Vec<u8>,ArchiveError>{
    let (_,inner)=checked_body(&base)?;
    if !crate::save::native_save_version(inner){return Err(ArchiveError::WrongVersion);}
    if !has_new_content&&boxes.is_empty(){return Ok(base);}
    let archive=encode(&base,boxes,is_jukebox)?.unwrap_or_default();
    base.truncate(base.len()-4);
    base.extend_from_slice(&archive);
    base.extend_from_slice(&(archive.len() as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(FOOTER);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    let crc=crate::texpack::crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    Ok(base)
}
pub struct SplitGame<'a>{
    /// DVXL interno completo, incluindo sua versão e CRC originais.
    pub base:std::borrow::Cow<'a,[u8]>,
    pub archive:Option<&'a[u8]>,
    pub wrapped:bool,
}
/// O reader chama antes de despachar versões internas. Depois de
/// decodificar o DVXL interno, chama decode com callback das âncoras
/// nas dimensões e confere presença efetiva de bloco/item novo.
pub fn split_game(bytes:&[u8])->Result<SplitGame<'_>,ArchiveError>{
    let (body,actual)=checked_body(bytes)?;
    if actual!=VERSION{return Ok(SplitGame{base:std::borrow::Cow::Borrowed(bytes),archive:None,wrapped:false});}
    let footer=body.len().checked_sub(12).filter(|&p|p>=8).ok_or(ArchiveError::Truncated)?;
    if &body[footer+8..]!=FOOTER{return Err(ArchiveError::WrongVersion);}
    let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap()) as usize;
    let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
    if !crate::save::native_save_version(inner){return Err(ArchiveError::WrongVersion);}
    if size>MAX_BYTES{return Err(ArchiveError::TooLarge);}
    let start=footer.checked_sub(size).filter(|&p|p>=8).ok_or(ArchiveError::Truncated)?;
    let archive=(size!=0).then_some(&body[start..footer]);
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crate::texpack::crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    Ok(SplitGame{base:std::borrow::Cow::Owned(base),archive,wrapped:true})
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
    #[test]
    fn wrapper_v67_dvxl_intacto_sem_conteudo_e_rodape_ocupado(){
        use crate::save::world_from_bytes;
        let base=world_to_bytes(&World::new(9));
        let a=Anchor{dimension:Dimension::Overworld,pos:IVec3::new(1,72,-5)};
        let mut boxes=Jukeboxes::default();
        let exists=|p|p==a;
        let legacy=wrap_game(base.clone(),&boxes,false,exists).unwrap();
        assert_eq!(legacy,base);
        let split=split_game(&legacy).unwrap();
        assert!(!split.wrapped&&split.archive.is_none());
        let with_empty=wrap_game(base.clone(),&boxes,true,exists).unwrap();
        assert_eq!(u32::from_le_bytes(with_empty[4..8].try_into().unwrap()),67);
        let split=split_game(&with_empty).unwrap();
        assert!(split.wrapped&&split.archive.is_none());assert_eq!(split.base.as_ref(),base);
        assert_eq!(world_from_bytes(split.base.as_ref()).unwrap().seed,9);
        let disc=ItemStack::new(&ItemRegistry::default(),disc_id("cat").unwrap(),1);
        boxes.insert_automation(a,&mut Some(disc),&fixture()).unwrap();
        boxes.tick(Dimension::Overworld,&fixture(),|_|true);
        let full=wrap_game(base.clone(),&boxes,true,exists).unwrap();
        let split=split_game(&full).unwrap();
        assert_eq!(split.base.as_ref(),base);
        let restored=decode(split.base.as_ref(),split.archive,exists).unwrap();
        assert_eq!(restored.record(a),boxes.record(a));
        assert_eq!(wrap_game(split.base.into_owned(),&restored,true,exists).unwrap(),full);
        let mut corrupt=full.clone();corrupt[8]^=1;
        assert_eq!(split_game(&corrupt).err(),Some(ArchiveError::Corrupt));
        assert_eq!(wrap_game(full,&boxes,true,exists),Err(ArchiveError::WrongVersion));
        println!("JUKEBOX_WRAPPER_OK v=67 legacy_identical=1 empty_content=1 occupied=1 checksum=1 nested_rejected=1");
    }

}
