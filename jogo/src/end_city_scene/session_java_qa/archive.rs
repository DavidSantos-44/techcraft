//! Experimental envelope for the unshifted procedural End. The only
//! generation metadata stored is a versioned source-identity digest.
//! No baked templates, assets or resolved world generation plans are
//! added to the archive. Native DVXL inner state remains unchanged.
use super::*;
use crate::{save::{SaveGame,game_from_bytes},texpack::crc32,updater::Sha256};
use std::{fs,io::{Write,Read},path::{Path,PathBuf}};
const MAGIC:[u8;4]=crate::launch_root::END_JAVA_SAVE_MAGIC;
#[cfg(feature="qa-end-normal-world")]
pub(crate) const NORMAL_MAGIC:[u8;4]=*b"EJN1";
const HEADER:usize=if cfg!(feature="qa-end-chorus-runtime"){80}else{72};
const MAX_CHORUS:usize=56+65536*8+65536*9*12+2_097_152*3+4;
const MAX_GATEWAYS:usize=20+20*27;
const MAX_LEDGER:usize=12+65536*24;
const MAX_INNER:usize=128*1024*1024;
pub(crate) const FILE:&str=crate::shell::WORLD_SAVE_FILE;
const TEMP:&str="mundo.dvxl.ejw.tmp";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ArchiveError{Invalid,Source,Seed,Scope,Stale,Io,LostHistory}
type Result<T>=std::result::Result<T,ArchiveError>;
fn sha(bytes:&[u8])->[u8;32]{let mut s=Sha256::new();s.update(bytes);s.finalize()}
fn put_len(s:&mut Sha256,n:usize){s.update(&(n as u64).to_le_bytes());}
fn put_text(s:&mut Sha256,t:&str){put_len(s,t.len());s.update(t.as_bytes());}
/// Names, ordered cells, markers, pending states and banner descriptors
/// are hashed locally. The digest cannot reconstruct template material.
pub(super) fn catalog_identity(placement:Placement,catalog:&Catalog)->[u8;32]{
    let mut s=Sha256::new();s.update(if cfg!(feature="qa-end-chorus-runtime"){b"TechCraft End Java 1.21.1 unshifted profile schema 3 chorus\0".as_slice()}else if cfg!(feature="qa-end-small-islands"){b"TechCraft End Java 1.21.1 unshifted profile schema 2 small islands\0".as_slice()}else{b"TechCraft End Java 1.21.1 unshifted profile schema 1\0".as_slice()});
    for n in [placement.spacing,placement.separation,placement.salt]{s.update(&n.to_le_bytes());}
    s.update(&[match placement.spread{crate::end_city_region_qa::Spread::Linear=>0,crate::end_city_region_qa::Spread::Triangular=>1}]);
    put_len(&mut s,catalog.len());
    for (name,variants) in catalog{
        put_text(&mut s,name);
        for (turn,piece) in variants.iter().enumerate(){s.update(&[turn as u8]);piece.update_qa_identity(&mut s);}
    }
    s.finalize()
}
fn read_inner(session:&Session,inner:&[u8])->Result<SaveGame>{
    if inner.is_empty()||inner.len()>MAX_INNER{return Err(ArchiveError::Invalid);}
    #[cfg(feature="qa-end-chorus-runtime")]
    let game=crate::end_chorus_java_qa::state_id::with_private_read(||game_from_bytes(inner)).map_err(|_|ArchiveError::Invalid)?;
    #[cfg(not(feature="qa-end-chorus-runtime"))]
    let game=game_from_bytes(inner).map_err(|_|ArchiveError::Invalid)?;
    if game.base_seed!=session.base{return Err(ArchiveError::Seed);}
    let mut found=0;
    if game.world.dimension==Dimension::Final{
        if !game.endgame.shulkers.guards.is_empty(){return Err(ArchiveError::Scope);}found+=1;
    }
    for other in &game.others{
        if other.world.dimension==Dimension::Final{
            if !other.endgame.shulkers.guards.is_empty(){return Err(ArchiveError::Scope);}found+=1;
        }
    }
    if found!=1{return Err(ArchiveError::Scope);}
    Ok(game)
}
fn bind_inner(session:&Session,game:&mut SaveGame)->Result<()>{
    if game.world.dimension==Dimension::Final{session.bind(&mut game.world,&mut game.endgame).map_err(|_|ArchiveError::Scope)?;}
    for other in &mut game.others{
        if other.world.dimension==Dimension::Final{session.bind(&mut other.world,&mut other.endgame).map_err(|_|ArchiveError::Scope)?;}
    }
    Ok(())
}
fn validate_ledger(session:&Session,ledger:&[u8])->Result<()>{
    let parsed=Ledger::decode(ledger).ok_or(ArchiveError::Invalid)?;
    parsed.verify_owners(&session.resolver).map_err(|_|ArchiveError::Scope)?;
    if parsed.encode()!=ledger{return Err(ArchiveError::Invalid);}Ok(())
}
fn validate_gateways(session:&Session,game:&SaveGame,gateways:&[u8])->Result<()>{
    let book=super::gateway::Book::decode(session.base,gateways).ok_or(ArchiveError::Invalid)?;
    let world=if game.world.dimension==Dimension::Final{Some(&game.world)}
        else{game.others.iter().find(|o|o.world.dimension==Dimension::Final).map(|o|&o.world)};
    if !world.is_some_and(|w|book.validates_world(w)){return Err(ArchiveError::Scope);}Ok(())
}
fn pack(session:&Session,inner:&[u8],ledger:&[u8],gateways:&[u8],chorus:&[u8],magic:[u8;4])->Result<Vec<u8>>{
    let game=read_inner(session,inner)?;validate_ledger(session,ledger)?;validate_gateways(session,&game,gateways)?;
    #[cfg(feature="qa-end-chorus-runtime")]
    if crate::end_chorus_java_qa::native_view::NativeBook::from_archive(session.base,session.source,chorus).is_none(){return Err(ArchiveError::Invalid);}
    #[cfg(not(feature="qa-end-chorus-runtime"))]
    if !chorus.is_empty(){return Err(ArchiveError::Invalid);}
    let mut bytes=Vec::with_capacity(HEADER+inner.len()+ledger.len()+gateways.len()+chorus.len()+4);
    bytes.extend(magic);bytes.extend(1u16.to_le_bytes());bytes.extend(0u16.to_le_bytes());
    bytes.extend(session.base.to_le_bytes());bytes.extend(session.source);
    bytes.extend((inner.len() as u64).to_le_bytes());bytes.extend((ledger.len() as u64).to_le_bytes());bytes.extend((gateways.len() as u64).to_le_bytes());
    #[cfg(feature="qa-end-chorus-runtime")]
    bytes.extend((chorus.len()as u64).to_le_bytes());
    assert_eq!(bytes.len(),HEADER);
    bytes.extend(inner);bytes.extend(ledger);bytes.extend(gateways);bytes.extend(chorus);bytes.extend(crc32(&bytes).to_le_bytes());Ok(bytes)
}
fn unpack<'a>(session:&Session,bytes:&'a[u8],magic:[u8;4])->Result<(&'a[u8],&'a[u8],&'a[u8],&'a[u8])>{
    if bytes.len()<HEADER+5||bytes[..4]!=magic||bytes[4..8]!=[1,0,0,0]{return Err(ArchiveError::Invalid);}
    let n=u64::from_le_bytes(bytes[48..56].try_into().unwrap());
    let l=u64::from_le_bytes(bytes[56..64].try_into().unwrap());let g=u64::from_le_bytes(bytes[64..72].try_into().unwrap());
    #[cfg(feature="qa-end-chorus-runtime")]
    let c=u64::from_le_bytes(bytes[72..80].try_into().unwrap());
    #[cfg(not(feature="qa-end-chorus-runtime"))]
    let c=0u64;
    if n==0||n>MAX_INNER as u64||l<12||l>MAX_LEDGER as u64||g<20||g>MAX_GATEWAYS as u64||c>MAX_CHORUS as u64||bytes.len()!=HEADER+n as usize+l as usize+g as usize+c as usize+4{return Err(ArchiveError::Invalid);}
    if bytes[bytes.len()-4..]!=crc32(&bytes[..bytes.len()-4]).to_le_bytes(){return Err(ArchiveError::Invalid);}
    if bytes[16..48]!=session.source{return Err(ArchiveError::Source);}
    if bytes[8..16]!=session.base.to_le_bytes(){return Err(ArchiveError::Seed);}
    let split=HEADER+n as usize;
    let ledger_end=split+l as usize;let gateway_end=ledger_end+g as usize;
    Ok((&bytes[HEADER..split],&bytes[split..ledger_end],&bytes[ledger_end..gateway_end],&bytes[gateway_end..bytes.len()-4]))
}
fn file_hash(path:&Path,len:u64)->Result<[u8;32]>{
    let meta=fs::symlink_metadata(path).map_err(|_|ArchiveError::Io)?;
    if !meta.file_type().is_file()||meta.len()!=len{return Err(ArchiveError::Stale);}
    let mut f=fs::File::open(path).map_err(|_|ArchiveError::Io)?;let mut h=Sha256::new();let mut buf=[0u8;16384];let mut count=0;
    loop{let n=f.read(&mut buf).map_err(|_|ArchiveError::Io)?;if n==0{break;}count+=n as u64;if count>len{return Err(ArchiveError::Stale);}h.update(&buf[..n]);}
    if count!=len{return Err(ArchiveError::Stale);}Ok(h.finalize())
}
fn snapshot_chorus(session:&Session)->Result<Vec<u8>>{
    #[cfg(feature="qa-end-chorus-runtime")]
    {session.resolver.chorus_archive().ok_or(ArchiveError::Scope)}
    #[cfg(not(feature="qa-end-chorus-runtime"))]
    {let _=session;Ok(Vec::new())}
}
pub(crate) struct Archive{dir:PathBuf,magic:[u8;4],session:Arc<Session>,len:u64,digest:[u8;32],ledger:Vec<u8>,gateways:Vec<u8>,chorus:Vec<u8>}
impl Archive{
    pub(crate) fn matches_path(&self,path:&Path)->bool{
        path.file_name().and_then(|p|p.to_str())==Some(FILE)
            &&fs::symlink_metadata(path).is_ok_and(|m|m.file_type().is_file())
            &&path.canonicalize().is_ok_and(|p|p==self.dir.join(FILE))
    }
    pub(crate) fn matches_session(&self,session:&Arc<Session>)->bool{Arc::ptr_eq(&self.session,session)}

    pub(crate) fn create(dir:&Path,session:Arc<Session>,inner:&[u8],ledger:&[u8],gateways:&[u8])->Result<Self>{
        fs::create_dir(dir).map_err(|_|ArchiveError::Io)?;
        let result=Self::initialize_existing(dir,session,inner,ledger,gateways);
        if result.is_err(){let _=fs::remove_dir(dir);}
        result
    }
    pub(crate) fn initialize_existing(dir:&Path,session:Arc<Session>,inner:&[u8],ledger:&[u8],gateways:&[u8])->Result<Self>{
        Self::initialize_kind(dir,session,inner,ledger,gateways,MAGIC)
    }
    #[cfg(feature="qa-end-normal-world")]
    pub(crate) fn initialize_normal(dir:&Path,session:Arc<Session>,inner:&[u8],ledger:&[u8],gateways:&[u8])->Result<Self>{
        Self::initialize_kind(dir,session,inner,ledger,gateways,NORMAL_MAGIC)
    }
    fn initialize_kind(dir:&Path,session:Arc<Session>,inner:&[u8],ledger:&[u8],gateways:&[u8],magic:[u8;4])->Result<Self>{
        let chorus=snapshot_chorus(&session)?;let bytes=pack(&session,inner,ledger,gateways,&chorus,magic)?;
        let meta=fs::symlink_metadata(dir).map_err(|_|ArchiveError::Io)?;
        if !meta.file_type().is_dir(){return Err(ArchiveError::Scope);}
        let dir=dir.canonicalize().map_err(|_|ArchiveError::Io)?;
        let temp=dir.join(TEMP);let target=dir.join(FILE);
        if target.symlink_metadata().is_ok(){return Err(ArchiveError::Stale);}
        let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&temp).map_err(|_|ArchiveError::Io)?;
        let result=(||->Result<()>{f.write_all(&bytes).map_err(|_|ArchiveError::Io)?;f.sync_all().map_err(|_|ArchiveError::Io)?;Ok(())})();
        drop(f);
        let result=result.and_then(|()|fs::hard_link(&temp,&target).map_err(|_|ArchiveError::Io));
        let _=fs::remove_file(&temp);result?;
        Ok(Self{dir,magic,session,len:bytes.len() as u64,digest:sha(&bytes),ledger:ledger.to_vec(),gateways:gateways.to_vec(),chorus:chorus.to_vec()})
    }
    pub(crate) fn open(dir:&Path,session:Arc<Session>)->Result<(Self,SaveGame)>{Self::open_kind(dir,session,MAGIC)}
    #[cfg(feature="qa-end-normal-world")]
    pub(crate) fn open_normal(dir:&Path,session:Arc<Session>)->Result<(Self,SaveGame)>{Self::open_kind(dir,session,NORMAL_MAGIC)}
    #[cfg(feature="qa-end-normal-world")]
    pub(crate) fn is_normal(&self)->bool{self.magic==NORMAL_MAGIC}
    fn open_kind(dir:&Path,session:Arc<Session>,magic:[u8;4])->Result<(Self,SaveGame)>{
        let dir=dir.canonicalize().map_err(|_|ArchiveError::Io)?;let path=dir.join(FILE);
        let meta=fs::symlink_metadata(&path).map_err(|_|ArchiveError::Io)?;
        if !meta.file_type().is_file()||meta.len()>(HEADER+MAX_INNER+MAX_LEDGER+MAX_GATEWAYS+MAX_CHORUS+4)as u64{return Err(ArchiveError::Invalid);}
        let bytes=fs::read(&path).map_err(|_|ArchiveError::Io)?;
        let (inner,ledger,gateways,chorus)=unpack(&session,&bytes,magic)?;
        let mut game=read_inner(&session,inner)?;validate_ledger(&session,ledger)?;validate_gateways(&session,&game,gateways)?;
        session.restore_ledger(ledger).map_err(|_|ArchiveError::Scope)?;session.restore_gateways(gateways).map_err(|_|ArchiveError::Scope)?;
        #[cfg(feature="qa-end-chorus-runtime")]
        if !session.resolver.restore_chorus(chorus){return Err(ArchiveError::Scope);}
        #[cfg(not(feature="qa-end-chorus-runtime"))]
        if !chorus.is_empty(){return Err(ArchiveError::Invalid);}
        bind_inner(&session,&mut game)?;
        Ok((Self{dir,magic,session,len:bytes.len() as u64,digest:sha(&bytes),ledger:ledger.to_vec(),gateways:gateways.to_vec(),chorus:chorus.to_vec()},game))
    }
    pub(crate) fn save(&mut self,inner:&[u8],ledger:&[u8],gateways:&[u8])->Result<()>{
        let chorus=snapshot_chorus(&self.session)?;
        #[cfg(feature="qa-end-chorus-runtime")]
        {
            use crate::end_chorus_java_qa::native_view::NativeBook;
            let before=NativeBook::from_archive(self.session.base,self.session.source,&self.chorus).ok_or(ArchiveError::Invalid)?;
            let after=NativeBook::from_archive(self.session.base,self.session.source,&chorus).ok_or(ArchiveError::Invalid)?;
            if !after.preserves_history(&before){return Err(ArchiveError::LostHistory);}
        }
        let bytes=pack(&self.session,inner,ledger,gateways,&chorus,self.magic)?;
        let before=Ledger::decode(&self.ledger).ok_or(ArchiveError::Invalid)?;
        let after=Ledger::decode(ledger).ok_or(ArchiveError::Invalid)?;
        if !after.preserves_history(&before){return Err(ArchiveError::LostHistory);}
        let before=super::gateway::Book::decode(self.session.base,&self.gateways).ok_or(ArchiveError::Invalid)?;
        let after=super::gateway::Book::decode(self.session.base,gateways).ok_or(ArchiveError::Invalid)?;
        if !after.preserves_history(&before){return Err(ArchiveError::LostHistory);}
        let temp=self.dir.join(TEMP);let target=self.dir.join(FILE);
        let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&temp).map_err(|_|ArchiveError::Io)?;
        let result=(||->Result<()>{
            if file_hash(&target,self.len)?!=self.digest{return Err(ArchiveError::Stale);}
            f.write_all(&bytes).map_err(|_|ArchiveError::Io)?;f.sync_all().map_err(|_|ArchiveError::Io)
        })();drop(f);
        let result=result.and_then(|()|fs::rename(&temp,&target).map_err(|_|ArchiveError::Io));
        if let Err(e)=result{let _=fs::remove_file(&temp);return Err(e);}
        self.len=bytes.len()as u64;self.digest=sha(&bytes);self.ledger=ledger.to_vec();self.gateways=gateways.to_vec();self.chorus=chorus;Ok(())
    }
}

#[test]
fn end_city_java_archive_atomic_and_bound_source(){
    use crate::{save::{SaveExtras,game_to_bytes_dimensions},block::STONE};
    use std::collections::HashMap;
    let base=42;let placement=Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular};
    let catalog=Arc::new(super::super::region_native_qa::tests::synthetic_catalog());
    let fresh=||Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
    let session=fresh();let mut world=World::new_dimension(base,Dimension::Final);let mut end=EndgameState::default();
    session.bind(&mut world,&mut end).unwrap();
    let at=ChunkPos::new(0,0);session.ensure(&mut world,&mut end,at).unwrap();
    let p=IVec3::new(4,249,4);world.set_block(p,STONE);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let inner=game_to_bytes_dimensions(base,&world,None,&extras,&[]);let ledger=session.snapshot_ledger(&mut world,&mut end).unwrap();let gateways=session.snapshot_gateways();
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("techcraft-ejw-{}-{stamp}",std::process::id()));
    struct Cleanup(PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fs::create_dir(&root).unwrap();let _cleanup=Cleanup(root.clone());let dir=root.join("disposable");
    let mut archive=Archive::create(&dir,Arc::clone(&session),&inner,&ledger,&gateways).unwrap();
    let path=dir.join(FILE);let first=fs::read(&path).unwrap();
    assert_eq!(unpack(&session,&first,MAGIC).unwrap(),(inner.as_slice(),ledger.as_slice(),gateways.as_slice(),snapshot_chorus(&session).unwrap().as_slice()));
    assert!(game_from_bytes(&first).is_err());assert!(Archive::create(&dir,fresh(),&inner,&ledger,&gateways).is_err());
    // Different spacing/salt or different baked cell identity cannot
    // reopen the native archive, even though the seed is unchanged.
    let changed=Arc::new(Session::new(base,Placement{salt:18,..placement},Arc::clone(&catalog)).unwrap());
    assert!(matches!(Archive::open(&dir,changed),Err(ArchiveError::Source)));
    let mut changed_catalog=super::super::region_native_qa::tests::synthetic_catalog();
    // Baked content changes without changing dimensions or rotation contract.
    let size=changed_catalog.get("base_roof").unwrap()[0].dimensions();
    let template=crate::vanilla_structure::Template{size,palette:vec![crate::vanilla_structure::TemplateState{name:"minecraft:purpur_block".into(),properties:Default::default()}],
        cells:vec![crate::vanilla_structure::TemplateCell{pos:[1,0,1],state:0,marker:None}],banners:BTreeMap::new(),entities:vec![]};
    let a=template.rotated_clockwise();let b=a.rotated_clockwise();let c=b.rotated_clockwise();
    changed_catalog.insert("base_roof".into(),[template,a,b,c].map(|t|BakedPiece::compile(&t).unwrap()));
    let changed=Arc::new(Session::new(base,placement,Arc::new(changed_catalog)).unwrap());
    assert!(matches!(Archive::open(&dir,changed),Err(ArchiveError::Source)));
    let wrong=Arc::new(Session::new(base+1,placement,Arc::clone(&catalog)).unwrap());
    assert!(matches!(Archive::open(&dir,wrong),Err(ArchiveError::Seed)));
    let (mut stale,mut opened)=Archive::open(&dir,fresh()).unwrap();
    assert_eq!(opened.world.get_block(p),STONE);
    let p2=IVec3::new(5,249,5);opened.world.set_block(p2,STONE);
    let new_inner=game_to_bytes_dimensions(base,&opened.world,None,&extras,&[]);
    archive.save(&new_inner,&ledger,&gateways).unwrap();
    let second=fs::read(&path).unwrap();assert_ne!(first,second);
    assert_eq!(stale.save(&inner,&ledger,&gateways),Err(ArchiveError::Stale));assert_eq!(fs::read(&path).unwrap(),second);
    let (_,again)=Archive::open(&dir,fresh()).unwrap();
    assert_eq!((again.world.get_block(p),again.world.get_block(p2)),(STONE,STONE));
    let mut corrupt=second.clone();corrupt[HEADER]^=1;fs::write(&path,&corrupt).unwrap();
    assert!(matches!(Archive::open(&dir,fresh()),Err(ArchiveError::Invalid)));
    assert!(archive.save(&new_inner,&ledger,&gateways).is_err());assert_eq!(fs::read(&path).unwrap(),corrupt);
    assert!(!dir.join(TEMP).exists());
    println!("END_CITY_JAVA_ARCHIVE_OK atomic=1 two_reopens=1 old_reader_refused=1 changed_catalog=1 changed_placement=1 wrong_seed=1 stale_refused=1 corruption=1 edits_preserved=2 no_tmp=1 source_digest_only=1");
}

#[cfg(all(test,feature="qa-end-chorus-runtime"))]
#[test]
fn end_chorus_archive_actual_edited_field_reopens(){
    use crate::{save::{SaveExtras,game_to_bytes_dimensions},end_chorus_java_qa::state_id as c};
    use std::collections::HashMap;
    let base=42;let placement=Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular};
    let catalog=Arc::new(super::super::region_native_qa::tests::synthetic_catalog());
    let fresh=||Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
    let session=fresh();let mut world=World::new_dimension(base,Dimension::Final);let mut end=EndgameState::default();
    session.bind(&mut world,&mut end).unwrap();
    let (city,_)=session.resolver.locate_city(ChunkPos::new(-88,-90),true).unwrap();
    let mut found=None;
    'field:for dz in -3..=3{for dx in -3..=3{
        let at=city.offset(dx,dz);session.ensure(&mut world,&mut end,at).unwrap();
        let chunk=world.chunk(at).unwrap();
        let stem=chunk.blocks().iter().position(|&b|c::is_stem(b));
        let flower=chunk.blocks().iter().position(|&b|c::is_flower(b));
        if let (Some(s),Some(f))=(stem,flower){
            let (x,z)=at.origin();let p=|i:usize|IVec3::new(x+(i%16)as i32,(i/256)as i32,z+((i/16)%16)as i32);
            found=Some((at,p(s),p(f)));break 'field;
        }
    }}
    let (at,stem,flower)=found.unwrap();let state=world.get_block(stem);
    world.set_block(flower,crate::block::AIR);
    let (f,ch,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let inner=game_to_bytes_dimensions(base,&world,None,&extras,&[]);
    assert!(game_from_bytes(&inner).is_err(),"bare DVXL must refuse reserved plant claims");
    let ledger=session.snapshot_ledger(&mut world,&mut end).unwrap();let gates=session.snapshot_gateways();let chorus=session.resolver.chorus_archive().unwrap();
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir=std::env::temp_dir().join(format!("techcraft-chorus-ejw4-{}-{stamp}",std::process::id()));
    struct Cleanup(PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(dir.clone());
    let _archive=Archive::create(&dir,Arc::clone(&session),&inner,&ledger,&gates).unwrap();
    let bytes=fs::read(dir.join(FILE)).unwrap();assert_eq!(&bytes[..4],b"EJW4");
    let next=fresh();let(_,mut game)=Archive::open(&dir,Arc::clone(&next)).unwrap();
    assert_eq!(next.resolver.chorus_archive().unwrap(),chorus);
    assert_eq!(game.world.get_block(stem),state);assert!(game.world.get_block(flower).is_air());
    assert!(!next.ensure(&mut game.world,&mut game.endgame,at).unwrap());
    let adjacent=at.offset(1,0);let a=session.resolver.chunk(adjacent).unwrap().0;let b=next.resolver.chunk(adjacent).unwrap().0;assert_eq!(a.blocks(),b.blocks());
    assert_eq!(session.resolver.chorus_archive(),next.resolver.chorus_archive());
    println!("END_CHORUS_EJW4_NATIVE_OK edited_stem=1 removed_flower=1 bare_dvxl_refused=1 replay_exact=1 shared_owner_history=1");
}
