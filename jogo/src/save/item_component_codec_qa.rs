//! Authenticated disposable T scene only; single atomic private file.
//! Not a DVXL version, not a production item component codec.
use super::*;
use crate::{item::{ItemComponents,ItemRegistry,ItemStack},updater::sha256_hex};
use std::{collections::BTreeMap,fs,io::Write,path::{Path,PathBuf}};

pub(crate) const SLUG:&str="qa-item-components";
pub(crate) const SEED:u64=42;
pub(crate) const SCENE_MARKER:&str="TECHCRAFT QA ITEM COMPONENTS 1\nseed=42\n";
const MAGIC:&[u8;4]=b"ICM1";
const MAX_BYTES:usize=128*1024*1024;
const MAX_ROWS:usize=1024;

fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn authorized_path(path:&Path)->Option<PathBuf>{
    let root=crate::launch_root::authenticated_general_root("T")?;
    let worlds=root.join("mundos");let scene=worlds.join(SLUG);
    let expected=scene.join(crate::shell::WORLD_SAVE_FILE);
    let mark=scene.join("qa-item-components.txt");
    if !real(root,true)||!real(&worlds,true)||!real(&scene,true)||!real(&mark,false)||!real(&expected,false)
        ||!real(path,false)||path.canonicalize().ok()?!=expected||expected.canonicalize().ok()?!=expected
        ||fs::metadata(&mark).ok()?.len()!=SCENE_MARKER.len() as u64
        ||fs::read(&mark).ok()?!=SCENE_MARKER.as_bytes(){return None;}
    Some(expected)
}
fn bounded_read(path:&Path)->Option<Vec<u8>>{
    if !real(path,false)||fs::metadata(path).ok()?.len()>MAX_BYTES as u64{return None;}
    let b=fs::read(path).ok()?;(b.len()<=MAX_BYTES).then_some(b)
}
/// No public constructor. Captures old bytes' digest to refuse stale write.
pub(crate) struct Session{path:PathBuf,old_hash:String}
impl Session{
    pub(crate) fn authorize(path:&Path)->Option<Self>{
        let path=authorized_path(path)?;let old=bounded_read(&path)?;
        Some(Self{path,old_hash:sha256_hex(&old)})
    }
    pub(crate) fn matches(&self,path:&Path)->bool{authorized_path(path).as_ref()==Some(&self.path)}
    #[cfg(any(feature="qa-feather-component-app",feature="qa-rod-component-app"))]
    pub(crate) fn scope_authorized(path:&Path)->bool{authorized_path(path).is_some()}
    pub(crate) fn open(path:&Path,items:&ItemRegistry)->Result<SaveGame,SaveError>{
        let session=Self::authorize(path).ok_or(SaveError::CorruptChunk)?;
        let bytes=bounded_read(&session.path).ok_or(SaveError::CorruptChunk)?;
        let (_,game)=decode(&bytes,items)?;Ok(game)
    }
    pub(crate) fn is_file(path:&Path)->bool{
        authorized_path(path).and_then(|p|bounded_read(&p)).is_some_and(|b|b.starts_with(MAGIC))
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) enum Key{
    Inventory(u16), Chest{dim:u8,pos:[i32;3],slot:u8},
    Drop{dim:u8,row:u16}, Machine{dim:u8,pos:[i32;3],slot:u8},
    #[cfg(feature="qa-feather-component-app")]
    Equipment{slot:u8},
}
impl Key{
    fn write(self,out:&mut Vec<u8>){
        match self{
            Self::Inventory(i)=>{out.push(0);out.extend(i.to_le_bytes());}
            Self::Chest{dim,pos,slot}|Self::Machine{dim,pos,slot}=>{
                out.extend([if matches!(self,Self::Chest{..}){1}else{3},dim]);
                for n in pos{out.extend(n.to_le_bytes());}out.push(slot);
            }
            Self::Drop{dim,row}=>{out.extend([2,dim]);out.extend(row.to_le_bytes());}
            #[cfg(feature="qa-feather-component-app")]
            Self::Equipment{slot}=>out.extend([4,slot]),
        }
    }
    fn read(r:&mut Reader<'_>)->Result<Self,SaveError>{
        let tag=r.u8()?;Ok(match tag{
            0=>Self::Inventory(r.u16()?),
            1|3=>{let dim=r.u8()?;let pos=[r.i32()?,r.i32()?,r.i32()?];let slot=r.u8()?;
                if tag==1{Self::Chest{dim,pos,slot}}else{Self::Machine{dim,pos,slot}}}
            2=>Self::Drop{dim:r.u8()?,row:r.u16()?},
            #[cfg(feature="qa-feather-component-app")]
            4=>Self::Equipment{slot:r.u8()?},
            _=>return Err(SaveError::CorruptChunk),
        })
    }
}
pub(crate) type Rows=BTreeMap<Key,ItemStack>;
fn canonical(core:ItemStack)->Vec<u8>{let mut bytes=Vec::new();write_slot(&mut bytes,Some(core));bytes}
fn core(stack:ItemStack)->ItemStack{ItemStack{components:ItemComponents::EMPTY,..stack}}
fn target<'a>(game:&'a mut SaveGame,key:Key)->Option<&'a mut ItemStack>{
    // This first scene only certifies Overworld. Other dimensions explicitly fail closed.
    if game.dimension!=Dimension::Overworld||game.base_seed!=SEED||game.world.seed!=SEED{return None;}
    let dim=game.dimension.id();
    match key{
        Key::Inventory(i)=>game.player.as_mut()?.survival.inventory.slots.get_mut(i as usize)?.as_mut(),
        Key::Chest{dim:d,pos:[x,y,z],slot} if d==dim=>{
            let p=IVec3::new(x,y,z);if !game.world.is_resident(p)||!(crate::block::is_chest(game.world.get_block(p))||crate::barrel::is_barrel(game.world.get_block(p))){return None;}
            game.chests.get_mut(&p)?.slots.get_mut(slot as usize)?.as_mut()
        },
        Key::Machine{dim:d,pos:[x,y,z],slot} if d==dim=>{
            let p=IVec3::new(x,y,z);if !game.world.is_resident(p)||crate::dispenser::state(game.world.get_block(p)).is_none(){return None;}
            game.world.dispensers.inventories.get_mut(&p)?.slots.get_mut(slot as usize)?.as_mut()
        },
        Key::Drop{dim:d,row} if d==dim=>Some(&mut game.world.qa_component_drop_rows_mut().get_mut(row as usize)?.stack),
        #[cfg(feature="qa-feather-component-app")]
        Key::Equipment{slot} if slot==crate::item::ArmorSlot::Boots as u8=>
            game.player.as_mut()?.survival.armor.get_mut(slot as usize)?.as_mut(),
        _=>None,
    }
}
fn validate_rows(native:&[u8],rows:&Rows,items:&ItemRegistry)->Result<SaveGame,SaveError>{
    if rows.len()>MAX_ROWS||native.len()>MAX_BYTES{return Err(SaveError::CorruptChunk);}
    let mut g=game_from_bytes(native)?;
    if g.base_seed!=SEED||g.world.seed!=SEED||g.dimension!=Dimension::Overworld{return Err(SaveError::CorruptChunk);}
    for (&key,&stack) in rows{
        if stack.components.is_empty(){return Err(SaveError::CorruptChunk);}
        #[cfg(feature="qa-feather-component-app")]
        if matches!(key,Key::Equipment{..})&&stack.components.qa_bytes()[0]!=1{return Err(SaveError::CorruptChunk);}
        let dest=target(&mut g,key).ok_or(SaveError::CorruptChunk)?;
        if *dest!=core(stack)||ItemComponents::qa_restore(*dest,stack.components.qa_bytes(),items)!=Some(stack){return Err(SaveError::CorruptChunk);}
        *dest=stack;
    }
    Ok(g)
}
fn encode(native:&[u8],rows:&Rows,items:&ItemRegistry)->Result<Vec<u8>,SaveError>{
    validate_rows(native,rows,items)?;
    let mut bytes=MAGIC.to_vec();bytes.extend((native.len() as u32).to_le_bytes());
    bytes.extend(sha256_hex(native).as_bytes());bytes.extend((rows.len() as u16).to_le_bytes());
    bytes.extend(native);
    for (&key,&stack) in rows{
        key.write(&mut bytes);
        let slot=canonical(core(stack));bytes.extend((slot.len()as u16).to_le_bytes());bytes.extend(slot);
        bytes.extend(stack.components.qa_bytes());
    }
    let sum=crc32(&bytes);bytes.extend(sum.to_le_bytes());
    if bytes.len()>MAX_BYTES{return Err(SaveError::CorruptChunk);}Ok(bytes)
}
pub(crate) fn decode(bytes:&[u8],items:&ItemRegistry)->Result<(Vec<u8>,SaveGame),SaveError>{
    if bytes.len()<4+4+64+2+4||bytes.len()>MAX_BYTES{return Err(SaveError::CorruptChunk);}
    let(body,tail)=bytes.split_at(bytes.len()-4);
    if crc32(body).to_le_bytes()!=tail{return Err(SaveError::ChecksumMismatch);}
    let mut r=Reader{data:body,at:0};
    if r.take(4)?!=MAGIC{return Err(SaveError::BadMagic);}
    let len=r.u32()? as usize;let hash=r.take(64)?;let n=r.u16()? as usize;
    if n>MAX_ROWS||len>MAX_BYTES{return Err(SaveError::CorruptChunk);}
    let native=r.take(len)?;
    if sha256_hex(native).as_bytes()!=hash{return Err(SaveError::CorruptChunk);}
    let mut rows=Rows::new();let mut prev=None;
    for _ in 0..n{
        let key=Key::read(&mut r)?;
        if prev.is_some_and(|p|p>=key){return Err(SaveError::CorruptChunk);}prev=Some(key);
        let count=r.u16()? as usize;if !(10..=265).contains(&count){return Err(SaveError::CorruptChunk);}
        let bytes=r.take(count)?;let mut slot=Reader{data:bytes,at:0};
        let plain=slot.slot(5)?.ok_or(SaveError::CorruptChunk)?;
        if slot.at!=bytes.len()||canonical(plain)!=bytes{return Err(SaveError::CorruptChunk);}
        let component:[u8;4]=r.take(4)?.try_into().map_err(|_|SaveError::CorruptChunk)?;
        let stack=ItemComponents::qa_restore(plain,component,items).ok_or(SaveError::CorruptChunk)?;
        if rows.insert(key,stack).is_some(){return Err(SaveError::CorruptChunk);}
    }
    if r.at!=body.len(){return Err(SaveError::CorruptChunk);}
    let game=validate_rows(native,&rows,items)?;
    if encode(native,&rows,items)?.as_slice()!=bytes{return Err(SaveError::CorruptChunk);}
    Ok((native.to_vec(),game))
}
/// Called only after the App removes supported components from all native
/// slots. The normal serialization guard is intact; this private function
/// holds the path-bound session and validates the legacy inner before write.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_projection(session:&Session,path:&Path,rows:&Rows,base_seed:u64,world:&World,
    player:&PlayerSave,extras:&SaveExtras,others:&[(&World,&SaveExtras)],weather:&Weather,progress:&DiscoverySave,
    items:&ItemRegistry)->Result<(),SaveError>{
    if !session.matches(path)||base_seed!=SEED||world.dimension!=Dimension::Overworld{return Err(SaveError::CorruptChunk);}
    let old=bounded_read(&session.path).ok_or(SaveError::CorruptChunk)?;
    if sha256_hex(&old)!=session.old_hash{return Err(SaveError::CorruptChunk);}
    if old.starts_with(MAGIC){decode(&old,items)?;}else{
        let g=game_from_bytes(&old)?;if g.base_seed!=SEED||g.dimension!=Dimension::Overworld{return Err(SaveError::CorruptChunk);}
    }
    let native=game_to_bytes_with_discoveries_validated(base_seed,world,player,extras,others,weather,None,progress,false)?;
    let sealed=encode(&native,rows,items)?;
    let (inner,_)=decode(&sealed,items)?;if inner!=native||game_from_bytes(&sealed).is_ok(){return Err(SaveError::CorruptChunk);}
    let tmp=session.path.with_extension("icm1-tmp");
    let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;
    let result=(||{
        f.write_all(&sealed)?;f.sync_all()?;drop(f);
        if !session.matches(path)||bounded_read(&session.path).is_none_or(|b|sha256_hex(&b)!=session.old_hash){
            return Err(SaveError::CorruptChunk);
        }
        fs::rename(&tmp,&session.path)?;Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(&tmp);}result
}


/// Five structural negatives carry a recomputed CRC, so checksum alone
/// cannot explain refusal. Test fixture has two inventory keys, then chest.
pub(crate) fn negative_matrix(bytes:&[u8],items:&ItemRegistry)->usize{
    let len=u32::from_le_bytes(bytes[4..8].try_into().unwrap())as usize;
    let row0=74+len;
    assert_eq!(bytes[row0],0);
    let slot0=u16::from_le_bytes(bytes[row0+3..row0+5].try_into().unwrap())as usize;
    let component0=row0+5+slot0;
    let row1=component0+4;assert_eq!(bytes[row1],0);
    let slot1=u16::from_le_bytes(bytes[row1+3..row1+5].try_into().unwrap())as usize;
    let row2=row1+5+slot1+4;assert_eq!(bytes[row2],1);
    let mut cases=Vec::new();
    let mut bad=bytes.to_vec();bad[8]^=1;cases.push(bad); // inner digest
    let mut bad=bytes.to_vec();bad[row0+1]=255;cases.push(bad); // inventory location
    let mut bad=bytes.to_vec();bad[row1+1]=bad[row0+1];cases.push(bad); // duplicate/order
    let mut bad=bytes.to_vec();bad[row2+1]=1;cases.push(bad); // wrong dimension
    let mut bad=bytes.to_vec();bad[component0+1]=5;cases.push(bad); // invalid amplifier
    for mut bad in cases{let end=bad.len()-4;let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(decode(&bad,items).is_err());}
    5
}

#[cfg(feature="qa-feather-component-app")]
pub(crate) fn negative_equipment(bytes:&[u8],items:&ItemRegistry)->usize{
    let len=u32::from_le_bytes(bytes[4..8].try_into().unwrap())as usize;let row=74+len;
    assert_eq!(bytes[row],4);assert_eq!(bytes[row+1],3);
    let n=u16::from_le_bytes(bytes[row+2..row+4].try_into().unwrap())as usize;let component=row+4+n;
    let mut a=bytes.to_vec();a[row+1]=0; // invalid helmet slot
    let mut b=bytes.to_vec();b[component]=2;b[component+1]=1; // rod component on boots
    for mut bad in [a,b]{let end=bad.len()-4;let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(decode(&bad,items).is_err());}
    2
}
