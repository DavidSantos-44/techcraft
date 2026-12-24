//! Selective private snowball-flight archive. SBQ1 is NOT a DVXL version.
//! The caller must authenticate the one-owner room and validate the ordinary
//! save bytes before opening/writing. Empty flights keep exact base bytes.
use crate::{item::{ItemRegistry,ItemStack,ItemName,ITEM_NAME_BYTES,ITEM_SNOWBALL,persistable_stack},enchant::EnchantSet,
    player_snowball_qa::PlayerSnowball,pearl_kinematics::Flight};
const MAGIC:&[u8;4]=b"SBQ1";
const LIMIT:usize=32*1024*1024;
pub const MAX_FLIGHTS:usize=16;
const HEADER:usize=20;
const RECORD:usize=65+ITEM_NAME_BYTES;
const MAX_BYTES:usize=LIMIT+HEADER+MAX_FLIGHTS*RECORD+4;
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Entry{pub id:u64,pub snowball:PlayerSnowball}
#[derive(Clone,Debug,PartialEq)]
pub struct Archive{pub next_id:u64,pub entries:Vec<Entry>}
impl Default for Archive{fn default()->Self{Self{next_id:1,entries:Vec::new()}}}
fn valid_item(s:ItemStack,items:&ItemRegistry)->bool{
    s.item==ITEM_SNOWBALL&&s.count==1&&persistable_stack(s,items)&&s.durability.is_none()&&s.trim.is_none()
        &&s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()
        &&EnchantSet::unpack(s.enchants.pack())==s.enchants
}
fn valid_state(s:PlayerSnowball,items:&ItemRegistry)->bool{
    valid_item(s.item,items)&&(!s.left_owner||s.has_been_shot)
        &&Flight::new(s.flight.position,s.flight.motion).is_some()
        &&s.flight.position[0].abs()<=30_000_000.&&s.flight.position[2].abs()<=30_000_000.
        &&(f64::from(crate::chunk::WORLD_MIN_Y)..f64::from(crate::chunk::WORLD_MIN_Y+crate::chunk::WORLD_HEIGHT)).contains(&s.flight.position[1])
        &&s.flight.motion.iter().all(|x|x.abs()<=16.)
}
impl Archive{
    pub fn can_add(&self)->bool{self.entries.len()<MAX_FLIGHTS&&self.next_id>0&&self.next_id<u64::MAX}
    pub fn add(&mut self,snowball:PlayerSnowball,items:&ItemRegistry)->Option<u64>{
        if !self.can_add()||!valid_state(snowball,items){return None;}
        let id=self.next_id;self.next_id+=1;
        self.entries.push(Entry{id,snowball});Some(id)
    }
    fn valid(&self,items:&ItemRegistry)->bool{
        self.entries.len()<=MAX_FLIGHTS&&self.next_id>0&&self.entries.iter().all(|e|e.id>0&&e.id<self.next_id&&valid_state(e.snowball,items))
            &&self.entries.windows(2).all(|p|p[0].id<p[1].id)
    }
}
fn plain(base:&[u8])->bool{base.len()<=LIMIT&&base.starts_with(b"DVXL")}
pub fn wrap(base:&[u8],a:&Archive,items:&ItemRegistry)->Result<Vec<u8>,String>{
    if !plain(base)||!a.valid(items){return Err("Estado de neve QA inválido".into());}
    if a.entries.is_empty(){return Ok(base.to_vec());}
    let mut out=Vec::with_capacity(HEADER+RECORD*a.entries.len()+base.len()+4);
    out.extend(MAGIC);out.extend((base.len()as u32).to_le_bytes());out.extend((a.entries.len()as u32).to_le_bytes());out.extend(a.next_id.to_le_bytes());
    for e in &a.entries{
        let s=e.snowball;out.extend(e.id.to_le_bytes());
        out.push(u8::from(s.creative_owner)|2*u8::from(s.left_owner)|4*u8::from(s.has_been_shot));
        out.push(s.item.count);out.extend(s.item.item.0.to_le_bytes());out.extend(s.item.enchants.pack().to_le_bytes());
        let name=s.item.name.map(|n|n.as_str().as_bytes().to_vec()).unwrap_or_default();
        out.push(name.len()as u8);out.extend(&name);out.resize(out.len()+ITEM_NAME_BYTES-name.len(),0);
        for x in s.flight.position.into_iter().chain(s.flight.motion){out.extend(x.to_le_bytes());}
    }
    out.extend(base);out.extend(crate::texpack::crc32(&out).to_le_bytes());Ok(out)
}
pub fn split<'a>(raw:&'a[u8],items:&ItemRegistry)->Result<(&'a[u8],Archive),String>{
    let err=||"Arquivo de voo de neve QA inválido".to_string();
    if !raw.starts_with(MAGIC){return if plain(raw){Ok((raw,Archive::default()))}else{Err(err())};}
    if !(HEADER+4..=MAX_BYTES).contains(&raw.len()){return Err(err());}
    let base_len=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    let n=u32::from_le_bytes(raw[8..12].try_into().unwrap())as usize;
    let next_id=u64::from_le_bytes(raw[12..20].try_into().unwrap());
    if base_len>LIMIT||!(1..=MAX_FLIGHTS).contains(&n){return Err(err());}
    let offset=HEADER+n*RECORD;
    if offset+base_len+4!=raw.len()||crate::texpack::crc32(&raw[..raw.len()-4])!=u32::from_le_bytes(raw[raw.len()-4..].try_into().unwrap()){return Err(err());}
    let mut a=Archive{next_id,entries:Vec::with_capacity(n)};
    for r in raw[HEADER..offset].chunks_exact(RECORD){
        let id=u64::from_le_bytes(r[..8].try_into().unwrap());
        let flags=r[8];if flags&!7!=0||r[9]!=1||u16::from_le_bytes(r[10..12].try_into().unwrap())!=ITEM_SNOWBALL.0{return Err(err());}
        let packed=u32::from_le_bytes(r[12..16].try_into().unwrap());
        let enchants=EnchantSet::unpack(packed);if enchants.pack()!=packed{return Err(err());}
        let len=r[16]as usize;if len>ITEM_NAME_BYTES||r[17+len..17+ITEM_NAME_BYTES].iter().any(|b|*b!=0){return Err(err());}
        let bytes=&r[17..17+len];
        let name=if len==0{None}else{let name=std::str::from_utf8(bytes).ok().and_then(ItemName::new).ok_or_else(err)?;
            if name.as_str().as_bytes()!=bytes{return Err(err());}Some(name)};
        let v:[f64;6]=std::array::from_fn(|i|{let o=17+ITEM_NAME_BYTES+i*8;f64::from_le_bytes(r[o..o+8].try_into().unwrap())});
        let flight=Flight{position:v[..3].try_into().unwrap(),motion:v[3..].try_into().unwrap()};
        let item=ItemStack{enchants,name,..ItemStack::new(items,ITEM_SNOWBALL,1)};
        a.entries.push(Entry{id,snowball:PlayerSnowball{flight,item,creative_owner:flags&1!=0,left_owner:flags&2!=0,has_been_shot:flags&4!=0}});
    }
    let base=&raw[offset..offset+base_len];if !plain(base)||!a.valid(items){return Err(err());}Ok((base,a))
}

#[cfg(test)]
mod tests{
    use super::*;use crate::{world::World,save::{self,PlayerSave},survival::SurvivalState,math::Vec3};
    #[test]
    fn snowball_qa_archive_roundtrip_metadata_identity_and_fail_closed(){
        let items=ItemRegistry::new();let mut p=SurvivalState::new();
        let pos=Vec3::new(2.,80.,2.);let w=World::new(1421);
        let base=save::game_to_bytes(&w,Some(&PlayerSave::new(pos,0.,0.,pos,p.clone())),&Default::default());
        assert_eq!(wrap(&base,&Archive::default(),&items).unwrap(),base);
        let mut item=ItemStack::new(&items,ITEM_SNOWBALL,3);item.name=ItemName::new("Neve á");p.inventory.slots[0]=Some(item);
        let q=PlayerSnowball::use_held(&mut p,&items,[2.,80.,2.],[0.,0.,1.],[0.5;6],[0.;3],true).unwrap();
        let mut a=Archive::default();assert_eq!(a.add(q,&items),Some(1));assert_eq!(a.add(q,&items),Some(2));
        let mut q2=q.advance_clear(true,true).unwrap();q2.creative_owner=true;a.entries[1].snowball=q2;
        let encoded=wrap(&base,&a,&items).unwrap();
        assert!(save::game_from_bytes(&encoded).is_err());
        for _ in 0..2{let (inner,opened)=split(&encoded,&items).unwrap();assert_eq!(inner,base);assert_eq!(opened,a);assert_eq!(wrap(inner,&opened,&items).unwrap(),encoded);}
        let mut z=a.clone();z.entries[0].snowball.item.count=2;assert!(wrap(&base,&z,&items).is_err());
        z=a.clone();z.entries[1].id=1;assert!(wrap(&base,&z,&items).is_err());
        z=a.clone();z.entries[0].snowball.flight.motion[0]=f64::NAN;assert!(wrap(&base,&z,&items).is_err());
        z=a.clone();z.entries[0].snowball.left_owner=true;assert!(wrap(&base,&z,&items).is_err());
        assert!(wrap(&encoded,&a,&items).is_err());assert!(split(&encoded[..encoded.len()-1],&items).is_err());
        let corrupt=|offset:usize,value:u8|{
            let mut b=encoded.clone();b[offset]=value;let end=b.len()-4;let check=crate::texpack::crc32(&b[..end]);b[end..].copy_from_slice(&check.to_le_bytes());b
        };
        for (off,val) in [(HEADER+8,8),(HEADER+9,0),(HEADER+10,0),(HEADER+16,255),(HEADER+17+ITEM_NAME_BYTES-1,1),(HEADER+RECORD,1)]{assert!(split(&corrupt(off,val),&items).is_err(),"offset {off}");}
        a.entries.clear();assert_eq!(wrap(&base,&a,&items).unwrap(),base);
        println!("PLAYER_SNOWBALL_ARCHIVE_OK named=1 id_distinct=2 flags=3 two_roundtrips=2 legacy_exact=1 raw_refused=1 invalid_encode=5 invalid_decode=7 no_global_version=1");
    }
}

pub const SEED:u64=184219;
pub const SLUG:&str="qa-bola-de-neve";
pub const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA SNOWBALL ROOT 1\n";
pub const ROOM_MAGIC:&[u8]=b"TECHCRAFT QA SNOWBALL ROOM 1\n";
pub fn room_block(p:crate::math::IVec3)->crate::block::BlockId{
    use crate::block::*;
    if p.y==80&&p.z==1&&p.x==1{return GOLD_BLOCK;}
    if p.y==80&&p.z==1&&p.x==2{return EMERALD_BLOCK;}
    if p.y==80&&p.z==1&&p.x==3{return DIAMOND_BLOCK;}
    if p.y==80||p.y==86||p.x==0||p.x==15||p.z==0||p.z==15{STONE}else{AIR}
}
pub fn room_valid(w:&crate::world::World)->bool{
    w.seed==SEED&&w.dimension==crate::dimension::Dimension::Overworld&&(80..=86).all(|y|(0..16).all(|x|(0..16).all(|z|{
        let p=crate::math::IVec3::new(x,y,z);w.is_resident(p)&&w.get_block(p)==room_block(p)
    })))
}
