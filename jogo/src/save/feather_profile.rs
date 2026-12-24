//! V120: identity claims only for a scoped iron-boots/book QA room.
//! Ordinary DVXL reader/writer never supports V120. No global enchant word.
use super::*;
use crate::feather_falling_core::{Identity,Profile};
use std::{collections::BTreeMap,path::{Path,PathBuf}};
pub const VERSION:u32=120;
pub const SEED:u64=910120;
pub const SLUG:&str="qa-passos-leves";
const ROOT_MARKER:&str="qa-feather-root.txt";
const WORLD_MARKER:&str="qa-feather-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA FEATHER ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA FEATHER WORLD 1\n";
const TAG:&[u8;4]=b"FFL2";
const FOOT:&[u8;4]=b"FFLF";
const MAX_ROWS:usize=crate::item::INVENTORY_SLOTS+1;
const MAX_PAYLOAD:usize=MAX_ROWS*(255+2)+5;
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(3,149,3),crate::block::GOLD_BLOCK),
    (IVec3::new(4,149,3),crate::block::EMERALD_BLOCK),(IVec3::new(5,149,3),crate::block::DIAMOND_BLOCK)];
pub fn world_scope(w:&World)->bool{w.seed==SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)}
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,magic:&[u8])->bool{
    real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==magic.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(magic)
}
/// Called only from the authenticated T root (test helper is cfg(test)).
pub(crate) struct Scope{root:PathBuf,path:PathBuf}
impl Scope{
    fn for_root(root:&Path,path:&Path)->Option<Self>{
        let dir=root.join("mundos").join(SLUG);
        let expected=dir.join(crate::shell::WORLD_SAVE_FILE);
        if !real(root,true)||!real(&root.join("mundos"),true)||!real(&dir,true)||!real(path,false)
            ||!marker(&root.join(ROOT_MARKER),ROOT_MAGIC)||!marker(&dir.join(WORLD_MARKER),WORLD_MAGIC){return None;}
        let actual=path.canonicalize().ok()?;
        if expected.canonicalize().ok()?!=actual{return None;}
        Some(Self{root:root.canonicalize().ok()?,path:actual})
    }
    pub(crate) fn authenticated(path:&Path)->Option<Self>{Self::for_root(crate::launch_root::authenticated_general_root("T")?,path)}
    #[cfg(test)]
    pub(crate) fn test_root(root:&Path,path:&Path)->Option<Self>{Self::for_root(root,path)}
    #[cfg(test)]
    pub(crate) fn matches(&self,path:&Path)->bool{path.canonicalize().ok().as_ref()==Some(&self.path)&&self.recheck().is_ok()}
    fn recheck(&self)->Result<(),SaveError>{Self::for_root(&self.root,&self.path).map(|_|()).ok_or(SaveError::CorruptChunk)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) enum Locator{Inventory(u8),Feet}
impl Locator{
    fn code(self)->Option<u8>{match self{Self::Inventory(n) if usize::from(n)<crate::item::INVENTORY_SLOTS=>Some(n),Self::Feet=>Some(255),_=>None}}
    fn from_code(n:u8)->Option<Self>{if n==255{Some(Self::Feet)}else if usize::from(n)<crate::item::INVENTORY_SLOTS{Some(Self::Inventory(n))}else{None}}
    fn get(self,state:&SurvivalState)->Option<ItemStack>{match self{Self::Inventory(n)=>state.inventory.slots.get(usize::from(n)).copied().flatten(),Self::Feet=>state.armor[3]}}
}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub(crate) struct Claims(BTreeMap<Locator,Identity>);
impl Claims{
    pub(crate) fn get(&self,at:Locator)->Option<Identity>{self.0.get(&at).copied()}
    pub(crate) fn insert(&mut self,at:Locator,id:Identity,profile:&Profile,s:&SurvivalState)->bool{
        if self.0.contains_key(&at)||!valid_row(at,id,profile,s,&ItemRegistry::new()){return false;}
        self.0.insert(at,id);true
    }
    pub(crate) fn valid(&self,profile:&Profile,s:&SurvivalState)->bool{
        let items=ItemRegistry::new();self.0.iter().all(|(&l,&id)|valid_row(l,id,profile,s,&items))
    }
    /// Only supported locators; the real stack and claim move together.
    /// Refuse occupied destination, wrong current stack, unsupported feet book.
    pub(crate) fn move_to_empty(&mut self,from:Locator,to:Locator,profile:&Profile,s:&mut SurvivalState)->bool{
        if from==to||from.code().is_none()||to.code().is_none()||!self.valid(profile,s)||to.get(s).is_some()||self.0.contains_key(&to){return false;}
        let Some(id)=self.get(from)else{return false;};
        if to==Locator::Feet&&!profile.eligible_boots(id.stack,crate::item::ArmorSlot::Boots,&ItemRegistry::new()){return false;}
        let set=|s:&mut SurvivalState,at,stack|match at{Locator::Inventory(n)=>s.inventory.slots[usize::from(n)]=stack,Locator::Feet=>s.armor[3]=stack};
        set(s,from,None);set(s,to,Some(id.stack));self.0.remove(&from);self.0.insert(to,id);true
    }
    /// Writes preserve identities as a multiset, including equal plain
    /// stacks with distinct levels; losing a claim is not ordinary downgrade.
    fn same_identities(&self,other:&Self)->bool{
        if self.0.len()!=other.0.len(){return false;}
        let mut pending:Vec<_>=other.0.values().copied().collect();
        for id in self.0.values(){let Some(i)=pending.iter().position(|v|v==id)else{return false;};pending.swap_remove(i);}
        pending.is_empty()
    }
}
fn valid_row(at:Locator,id:Identity,p:&Profile,s:&SurvivalState,items:&ItemRegistry)->bool{
    at.code().is_some()&&at.get(s)==Some(id.stack)&&id.feather.is_some()&&
        id.encode_candidate_record(p,items).is_some_and(|bytes|Identity::decode_candidate_record(&bytes,p,items)==Some(id))&&
        (at!=Locator::Feet||p.eligible_boots(id.stack,crate::item::ArmorSlot::Boots,items))
}
fn check_game(base:&[u8],profile:&Profile,claims:&Claims)->Result<SaveGame,SaveError>{
    if save_version_of(base)==Some(VERSION){return Err(SaveError::CorruptChunk);}
    let g=game_from_bytes(base)?;
    // Even the original one-world serializer writes the two unvisited
    // dimension sections. Admit exactly these empty sections, not an
    // active/edited second dimension (or any cross-dimension transfer).
    let quiet=g.others.len()==2&&[Dimension::Infernal,Dimension::Final].iter().all(|dim|g.others.iter().filter(|d|d.dimension==*dim).count()==1)
        &&g.others.iter().all(|d|d.world.chunks().next().is_none()&&d.furnaces.is_empty()&&d.chests.is_empty()
            &&d.button_timers.is_empty()&&d.enchanting.is_empty()&&d.anvils.is_empty()&&d.village_mobs.is_empty()
            &&d.brewing.is_empty()&&d.wither.is_none()&&d.beacons.is_empty());
    if !world_scope(&g.world)||g.base_seed!=SEED||g.dimension!=Dimension::Overworld||!quiet
        ||!g.player.as_ref().is_some_and(|p|!p.survival.mode.is_creative()&&claims.valid(profile,&p.survival)){return Err(SaveError::CorruptChunk);}
    Ok(g)
}
fn wrap(mut base:Vec<u8>,profile:&Profile,claims:&Claims)->Result<Vec<u8>,SaveError>{
    check_game(&base,profile,claims)?;
    if claims.0.is_empty(){return Ok(base);}
    if claims.0.len()>MAX_ROWS{return Err(SaveError::CorruptChunk);}
    let reg=ItemRegistry::new();let mut payload=TAG.to_vec();payload.push(claims.0.len()as u8);
    for (&at,&id)in &claims.0{
        let rec=id.encode_candidate_record(profile,&reg).ok_or(SaveError::CorruptChunk)?;
        payload.push(at.code().ok_or(SaveError::CorruptChunk)?);
        payload.push(u8::try_from(rec.len()).map_err(|_|SaveError::CorruptChunk)?);
        payload.extend(rec);
    }
    let inner=save_version_of(&base).ok_or(SaveError::BadMagic)?;
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());
    base.extend(inner.to_le_bytes());base.extend(FOOT);base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    base.extend(crc32(&base).to_le_bytes());Ok(base)
}
pub(crate) struct Loaded{pub game:SaveGame,pub claims:Claims,pub base:Vec<u8>}
fn open(data:&[u8],p:&Profile)->Result<Loaded,SaveError>{
    if save_version_of(data)!=Some(VERSION){
        let claims=Claims::default();return Ok(Loaded{game:check_game(data,p,&claims)?,claims,base:data.to_vec()});
    }
    if data.len()<8+5+12+4{return Err(SaveError::Truncated);}
    let(body,crc)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(crc.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;
    if &body[f+8..]!=FOOT{return Err(SaveError::CorruptChunk);}
    let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if !(5..=MAX_PAYLOAD).contains(&len)||inner==VERSION{return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut r=Reader{data:&body[start..f],at:0};
    if r.take(4)?!=TAG{return Err(SaveError::CorruptChunk);}
    let count=usize::from(r.u8()?);if !(1..=MAX_ROWS).contains(&count){return Err(SaveError::CorruptChunk);}
    let mut claims=Claims::default();let mut prev=None;let reg=ItemRegistry::new();
    for _ in 0..count{
        let at=Locator::from_code(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if prev.is_some_and(|last|last>=at){return Err(SaveError::CorruptChunk);}prev=Some(at);
        let size=usize::from(r.u8()?);let id=Identity::decode_candidate_record(r.take(size)?,p,&reg).ok_or(SaveError::CorruptChunk)?;
        claims.0.insert(at,id);
    }
    if r.at!=len{return Err(SaveError::CorruptChunk);}
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    let game=check_game(&base,p,&claims)?;
    if wrap(base.clone(),p,&claims)?!=data{return Err(SaveError::CorruptChunk);}
    Ok(Loaded{game,claims,base})
}
pub(crate) fn load(scope:&Scope,p:&Profile)->Result<Loaded,SaveError>{
    scope.recheck()?;open(&std::fs::read(&scope.path)?,p)
}
/// Existing marks may relocate but not vanish/change during this proof.
/// First write can create new marks from an explicit claims argument;
/// future enchanting/consumption needs its own audited transition.
pub(crate) fn write(scope:&Scope,p:&Profile,base:Vec<u8>,claims:&Claims)->Result<(),SaveError>{
    let old=load(scope,p)?;
    if !old.claims.0.is_empty()&&!old.claims.same_identities(claims){return Err(SaveError::CorruptChunk);}
    let bytes=wrap(base,p,claims)?;open(&bytes,p)?;
    // Refuse symlink/reparse/malformed temporaries or backups in the room.
    let tmp=scope.path.with_extension("tmp");if tmp.exists()||tmp.symlink_metadata().is_ok(){return Err(SaveError::CorruptChunk);}
    let previous=save_version_of(&std::fs::read(&scope.path)?).ok_or(SaveError::BadMagic)?;
    let bak=version_backup_path(&scope.path,previous);
    if bak.symlink_metadata().is_ok()&&!real(&bak,false){return Err(SaveError::CorruptChunk);}
    checked_save_write_in_scope(&scope.path,&bytes,&[VERSION])
}

#[cfg(test)]
#[test]
fn feather_v120_locator_scoped_roundtrip(){
    use crate::{item::{ITEM_IRON_BOOTS,ITEM_ENCHANTED_BOOK,ITEM_IRON_HELMET,ItemName},enchant::Enchantment,feather_falling_core::Level,chunk::ChunkPos};
    let temp=std::env::temp_dir().join(format!("tc-v120-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&temp).unwrap();
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(temp.clone());
    let local=temp.join("local");std::fs::create_dir(&local).unwrap();
    for (name,text) in crate::feather_falling_core::synthetic_files(){let p=local.join(name);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,text).unwrap();}
    let profile=crate::vanilla_data::qa_feather_profile_from_local(&local).unwrap();
    let entry=crate::shell::create_world_entry(&temp.join("mundos"),"QA passos leves",SEED,GameMode::Survival.name()).unwrap();
    assert_eq!(entry.slug,SLUG);let path=&entry.save_path;
    let mut w=World::new(SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));for(p,b)in MARKERS{w.set_block_quiet(p,b);}
    let reg=ItemRegistry::new();let mut boots=ItemStack::new(&reg,ITEM_IRON_BOOTS,1);boots.name=ItemName::new("Bota duplicada visual");boots.durability=Some(70);boots.enchants.set(Enchantment::Protection,4);
    let book=ItemStack::new(&reg,ITEM_ENCHANTED_BOOK,1);
    let mut s=SurvivalState::new();s.mode=GameMode::Survival;s.inventory.slots.fill(None);s.armor.fill(None);
    s.inventory.slots[0]=Some(boots);s.inventory.slots[1]=Some(boots);s.inventory.slots[2]=Some(book);
    let pos=Vec3::new(8.5,150.,8.5);let snapshot=|s:SurvivalState|PlayerSave::new(pos,0.,0.,pos,s);
    let legacy=game_to_bytes(&w,Some(&snapshot(s.clone())),&HashMap::new());std::fs::write(path,&legacy).unwrap();
    let empty=Claims::default();assert_eq!(wrap(legacy.clone(),&profile,&empty).unwrap(),legacy);
    assert!(Scope::authenticated(path).is_none());assert!(Scope::for_root(&temp,path).is_none());
    std::fs::write(temp.join(ROOT_MARKER),ROOT_MAGIC).unwrap();std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
    let scope=Scope::for_root(&temp,path).unwrap();let original=load(&scope,&profile).unwrap();assert_eq!(original.base,legacy);assert!(original.claims.0.is_empty());
    let mut claims=Claims::default();let mk=|stack,level|Identity{stack,feather:Level::new(level)};
    let l0=Locator::Inventory(0);let l1=Locator::Inventory(1);let l2=Locator::Inventory(2);
    assert!(claims.insert(l0,mk(boots,1),&profile,&s));assert!(claims.insert(l1,mk(boots,4),&profile,&s));assert!(claims.insert(l2,mk(book,3),&profile,&s));
    assert!(!claims.insert(l0,mk(boots,4),&profile,&s));assert!(!claims.insert(Locator::Inventory(36),mk(book,1),&profile,&s));assert!(!claims.insert(Locator::Feet,mk(boots,1),&profile,&s));
    assert!(!claims.move_to_empty(l2,Locator::Feet,&profile,&mut s));assert!(!claims.move_to_empty(l1,l0,&profile,&mut s));
    assert!(claims.move_to_empty(l1,Locator::Feet,&profile,&mut s));let next=game_to_bytes(&w,Some(&snapshot(s.clone())),&HashMap::new());
    write(&scope,&profile,next.clone(),&claims).unwrap();let first=std::fs::read(path).unwrap();assert_eq!(save_version_of(&first),Some(VERSION));assert!(game_from_bytes(&first).is_err());
    // Ordinary writer cannot overwrite V120 even with an otherwise valid legacy snapshot.
    assert!(save_game(&w,&snapshot(s.clone()),&HashMap::new(),path).is_err());assert_eq!(std::fs::read(path).unwrap(),first);
    let mut reopen=load(&scope,&profile).unwrap();assert_eq!(reopen.base,next);assert_eq!(reopen.claims,claims);
    assert_eq!(reopen.claims.get(l0),Some(mk(boots,1)));assert_eq!(reopen.claims.get(Locator::Feet),Some(mk(boots,4)));assert_eq!(reopen.claims.get(l2),Some(mk(book,3)));
    let surv=&mut reopen.game.player.as_mut().unwrap().survival;
    assert!(reopen.claims.move_to_empty(Locator::Feet,l1,&profile,surv));assert_eq!(surv.inventory.slots[1],Some(boots));assert!(surv.armor[3].is_none());
    let again=game_to_bytes(&reopen.game.world,reopen.game.player.as_ref(),&HashMap::new());
    // Reopened claims may change locators but not lose (or add) an identity.
    assert!(write(&scope,&profile,again.clone(),&empty).is_err());assert_eq!(std::fs::read(path).unwrap(),first);
    write(&scope,&profile,again.clone(),&reopen.claims).unwrap();let second=std::fs::read(path).unwrap();
    let final_load=load(&scope,&profile).unwrap();assert_eq!(final_load.base,again);assert_eq!(final_load.claims,reopen.claims);
    assert_eq!(wrap(final_load.base.clone(),&profile,&empty).unwrap(),again);
    assert_eq!(wrap(final_load.base.clone(),&profile,&final_load.claims).unwrap(),second);
    let controls=final_load.game.player.as_ref().unwrap().survival.clone();
    let mut wrong=controls.clone();wrong.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_IRON_HELMET,1));
    let changed=game_to_bytes(&w,Some(&snapshot(wrong)),&HashMap::new());assert!(wrap(changed,&profile,&final_load.claims).is_err());
    let f=second.len()-4-12;let len=u32::from_le_bytes(second[f..f+4].try_into().unwrap())as usize;let start=f-len;
    let fix=|mut b:Vec<u8>|{b.truncate(b.len()-4);b.extend(crc32(&b).to_le_bytes());b};
    for i in [start,start+4,start+5,start+6,start+7,start+15,f,f+4,f+8]{
        let mut bad=second.clone();bad[i]^=0x80;assert!(open(&fix(bad),&profile).is_err(),"corrupt offset {i}");
    }
    let mut dup=second.clone();let next_row=start+7+usize::from(second[start+6]);dup[next_row]=dup[start+5];assert!(open(&fix(dup),&profile).is_err());
    let mut rows=final_load.claims.clone();rows.0.remove(&l2);assert!(write(&scope,&profile,again.clone(),&rows).is_err());
    assert!(write(&scope,&profile,again,&Claims::default()).is_err());
    let other=entry.dir.join("other.dvxl");std::fs::write(&other,&second).unwrap();assert!(Scope::for_root(&temp,&other).is_none());
    std::fs::write(entry.dir.join(WORLD_MARKER),b"wrong").unwrap();assert!(load(&scope,&profile).is_err());assert_eq!(std::fs::read(path).unwrap(),second);
    for (name,text) in crate::feather_falling_core::synthetic_files(){assert_eq!(std::fs::read_to_string(local.join(name)).unwrap(),text);}
    println!("FEATHER_V120_LOCATORS_OK two_reopens=2 equal_stacks_distinct=2 book=1 feet_move=2 empty_exact=1 normal_read_write_refused=2 corrupt=10 loss_refused=3 mismatch=1 occupied=1 wrong_path_marker=2 source_unchanged=1");
}
