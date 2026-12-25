//! Test-only multi-position native envelope. Not a player placement/drop
//! implementation: facing is supplied by the fixture, and nonempty detach
//! refuses. No gameplay/save-version/loader/registry integration.
use super::*;
use crate::{block::{AIR,STONE},chunk::WORLD_HEIGHT,math::Vec3};
use std::collections::BTreeMap;
const CAP:usize=64; // diagnostic bound, NOT a Java limit
const INNER_CAP:usize=64*1024*1024;
type Key=(i32,i32,i32);
fn key(p:IVec3)->Key{(p.x,p.y,p.z)}
fn pos(k:Key)->IVec3{IVec3::new(k.0,k.1,k.2)}
fn valid_pos(p:IVec3)->bool{(0..WORLD_HEIGHT).contains(&p.y)&&(-1_048_576..=1_048_576).contains(&p.x)&&(-1_048_576..=1_048_576).contains(&p.z)}
fn valid_state(s:&State,items:&ItemRegistry)->bool{s.facing<4&&s.shelf.slots().iter().flatten().all(|b|book(*b))&&Shelf::checked(*s.shelf.slots(),s.shelf.last_slot().map(|i|i as u8),items).is_some()}
#[derive(Debug,Clone,Default,PartialEq,Eq)]
struct Multi{rows:BTreeMap<Key,State>}
impl Multi{
    fn valid(&self,w:&World,items:&ItemRegistry)->bool{
        w.seed==SEED&&w.dimension==Dimension::Overworld&&self.rows.len()<=CAP&&raw_count(w)==self.rows.len()
            &&self.rows.iter().all(|(&k,s)|valid_pos(pos(k))&&valid_state(s,items)&&w.get_block(pos(k))==s.id())
    }
    // Explicit fixture cell operation. Facing is not inferred from a ray,
    // camera or player; no inventory mint/debit, placement or drop claim.
    fn attach_empty_fixture(&mut self,w:&mut World,p:IVec3,facing:u8,items:&ItemRegistry)->bool{
        if !self.valid(w,items)||!valid_pos(p)||facing>=4||self.rows.len()>=CAP||self.rows.contains_key(&key(p))||w.get_block(p)!=AIR{return false;}
        let s=State{facing,shelf:Shelf::default()};w.set_block_quiet(p,s.id());self.rows.insert(key(p),s);true
    }
    // Empty-only fixture detach ensures no content loss without verified
    // Java break/loot routing, including Silk Touch.
    fn detach_empty_fixture(&mut self,w:&mut World,p:IVec3,items:&ItemRegistry)->Option<State>{
        if !self.valid(w,items)||self.rows.get(&key(p))?.shelf.slots().iter().any(Option::is_some){return None;}
        w.set_block_quiet(p,AIR);self.rows.remove(&key(p))
    }
    fn edit(&mut self,w:&mut World,p:IVec3,index:usize,stack:&mut Option<ItemStack>,items:&ItemRegistry,insert:bool)->bool{
        if !self.valid(w,items){return false;}
        let Some(mut next)=self.rows.get(&key(p)).cloned()else{return false;};
        let mut staged=*stack;
        let changed=if insert{next.shelf.insert(index,&mut staged,items)}else{next.shelf.remove(index,&mut staged)};
        if !changed||!valid_state(&next,items){return false;}
        // All checks before changing the world, row or caller's stack.
        w.set_block_quiet(p,next.id());self.rows.insert(key(p),next);*stack=staged;true
    }
    fn signal(&self,w:&World,p:IVec3)->Option<Option<u8>>{
        let s=self.rows.get(&key(p))?;
        (w.seed==SEED&&w.dimension==Dimension::Overworld&&w.get_block(p)==s.id()).then(||s.shelf.comparator_after_interaction())
    }
}
fn encode_row(out:&mut Vec<u8>,k:Key,s:&State,items:&ItemRegistry)->Option<()> {
    if !valid_pos(pos(k))||!valid_state(s,items){return None;}
    for coord in [k.0,k.1,k.2]{out.extend_from_slice(&coord.to_le_bytes());}
    out.extend_from_slice(&s.id().0.to_le_bytes());out.push(s.shelf.last_slot().map_or(255,|i|i as u8));
    for &slot in s.shelf.slots(){if let Some(s)=slot{
        if !book(s){return None;}out.push(1);out.extend_from_slice(&s.item.0.to_le_bytes());out.extend_from_slice(&s.enchants.pack().to_le_bytes());
        let name=s.name.map(|n|n.as_str().as_bytes().to_vec()).unwrap_or_default();out.push(name.len().try_into().ok()?);out.extend_from_slice(&name);
    }else{out.push(0);}}
    Some(())
}
fn decode_row(b:&mut &[u8],items:&ItemRegistry)->Option<(Key,State)>{
    let mut coords=[0;3];for v in &mut coords{*v=i32::from_le_bytes(take(b,4)?.try_into().ok()?);}
    let k=(coords[0],coords[1],coords[2]);if !valid_pos(pos(k)){return None;}
    let id=u16::from_le_bytes(take(b,2)?.try_into().ok()?);if !(FIRST..=LAST).contains(&id){return None;}
    let last=match byte(b)?{255=>None,n@0..=5=>Some(n),_=>return None};
    let mut slots=[None;6];for dst in &mut slots{
        match byte(b)?{0=>continue,1=>{},_=>return None}
        let item=ItemId(u16::from_le_bytes(take(b,2)?.try_into().ok()?));
        let packed=u32::from_le_bytes(take(b,4)?.try_into().ok()?);let enchants=EnchantSet::unpack(packed);if enchants.pack()!=packed{return None;}
        let n=byte(b)? as usize;let raw=take(b,n)?;
        let name=if n==0{None}else{let name=ItemName::new(std::str::from_utf8(raw).ok()?)?;if name.as_str().as_bytes()!=raw{return None;}Some(name)};
        let s=ItemStack{name,enchants,..ItemStack::new(items,item,1)};if !book(s){return None;}*dst=Some(s);
    }
    let s=State{facing:((id-FIRST)/64)as u8,shelf:Shelf::checked(slots,last,items)?};(s.id().0==id&&valid_state(&s,items)).then_some((k,s))
}
fn envelope(inner:&[u8],m:&Multi,items:&ItemRegistry)->Option<Vec<u8>>{
    if inner.len()>INNER_CAP||m.rows.len()>CAP{return None;}
    let mut out=b"CSQ2".to_vec();out.extend_from_slice(&(inner.len() as u32).to_le_bytes());out.extend_from_slice(inner);
    out.extend_from_slice(&(m.rows.len()as u16).to_le_bytes());for(&k,s)in &m.rows{encode_row(&mut out,k,s,items)?;}
    let crc=crate::texpack::crc32(&out);out.extend_from_slice(&crc.to_le_bytes());Some(out)
}
fn decode_multi(bytes:&[u8],items:&ItemRegistry)->Option<(SaveGame,Multi)> {
    let(mut b,crc)=bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
    if crate::texpack::crc32(b)!=u32::from_le_bytes(crc.try_into().ok()?){return None;}
    if take(&mut b,4)?!=b"CSQ2"{return None;}
    let n=u32::from_le_bytes(take(&mut b,4)?.try_into().ok()?)as usize;if n>INNER_CAP{return None;}
    let inner=take(&mut b,n)?;let count=u16::from_le_bytes(take(&mut b,2)?.try_into().ok()?)as usize;if count>CAP{return None;}
    let mut m=Multi::default();let mut prior=None;
    for _ in 0..count{let(k,s)=decode_row(&mut b,items)?;if prior.is_some_and(|old|k<=old)||m.rows.insert(k,s).is_some(){return None;}prior=Some(k);}
    if !b.is_empty()||envelope(inner,&m,items)?.as_slice()!=bytes{return None;}
    let game=with_read(||crate::save::game_from_bytes(inner)).ok()?;
    if game.base_seed!=SEED||!m.valid(&game.world,items)||game.others.iter().any(|d|raw_count(&d.world)!=0)||!game.player.as_ref().is_some_and(|p|p.survival.mode==GameMode::Survival){return None;}
    Some((game,m))
}
fn native_snapshot(w:&World,m:&Multi,items:&ItemRegistry)->Option<Vec<u8>>{
    if !m.valid(w,items){return None;}
    let spawn=Vec3::new(8.5,150.,5.5);let mut surv=crate::survival::SurvivalState::new();surv.mode=GameMode::Survival;
    let p=crate::save::PlayerSave::new(spawn,0.,0.,spawn,surv);
    let inner=crate::save::game_to_bytes(w,Some(&p),&Default::default());let out=envelope(&inner,m,items)?;
    decode_multi(&out,items)?;Some(out)
}
fn migrate_legacy(bytes:&[u8],items:&ItemRegistry)->Option<Vec<u8>>{
    let game=super::decode(bytes,items)?;let s=game.world.qa_shelf.as_ref()?.clone();
    let mut m=Multi::default();m.rows.insert(key(POS),s);
    let n=u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?)as usize;let inner=bytes.get(8..8usize.checked_add(n)?)?;
    let out=envelope(inner,&m,items)?;decode_multi(&out,items)?;Some(out)
}
#[test]
fn shelf_multi_native_transaction_and_legacy_isolation(){
    let items=ItemRegistry::new();let mut w=World::new(SEED);let mut m=Multi::default();
    let points=[POS,IVec3::new(10,150,8),IVec3::new(-2,151,-3),IVec3::new(32,154,16)];
    for(p,f)in points.into_iter().zip(0..4){w.set_block_quiet(p,AIR);assert!(m.attach_empty_fixture(&mut w,p,f,&items));assert_eq!(m.signal(&w,p),Some(None));}
    let mut books=Some(ItemStack{name:ItemName::new("livro multi"),..ItemStack::new(&items,ITEM_BOOK,2)});
    let mut enchants=EnchantSet::new();enchants.set(crate::enchant::Enchantment::Sharpness,3);
    let magic=ItemStack{name:ItemName::new("encanto multi"),enchants,..ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1)};let mut source=Some(magic);
    assert!(m.edit(&mut w,points[0],5,&mut books,&items,true));assert!(m.edit(&mut w,points[1],0,&mut books,&items,true));assert!(books.is_none());
    assert!(m.edit(&mut w,points[2],2,&mut source,&items,true));assert!(source.is_none());
    assert_eq!(points.map(|p|m.signal(&w,p)),[Some(Some(6)),Some(Some(1)),Some(Some(3)),Some(None)]);
    let before=m.clone();let world_before=crate::save::world_to_bytes(&w);
    assert!(!m.attach_empty_fixture(&mut w,points[0],0,&items));assert!(!m.attach_empty_fixture(&mut w,points[3],4,&items));
    assert!(m.detach_empty_fixture(&mut w,points[2],&items).is_none());
    let mut occupied=Some(magic);assert!(!m.edit(&mut w,points[2],2,&mut occupied,&items,false));assert_eq!(occupied,Some(magic));
    let mut wrong=Some(ItemStack::new(&items,crate::item::ITEM_STONE,1));let wrong_before=wrong;
    assert!(!m.edit(&mut w,points[3],0,&mut wrong,&items,true));assert_eq!(wrong,wrong_before);
    assert!(!m.edit(&mut w,points[3],6,&mut occupied,&items,true));assert_eq!(m,before);assert_eq!(crate::save::world_to_bytes(&w),world_before);
    let mut dst=None;assert!(m.edit(&mut w,points[0],5,&mut dst,&items,false));assert!(dst.is_some());assert_eq!(m.signal(&w,points[0]),Some(Some(6)));
    assert!(m.detach_empty_fixture(&mut w,points[3],&items).is_some());assert_eq!(m.signal(&w,points[3]),None);assert_eq!(m.rows.len(),3);
    let bytes=native_snapshot(&w,&m,&items).unwrap();let(g,loaded)=decode_multi(&bytes,&items).unwrap();assert_eq!(loaded,m);assert!(loaded.valid(&g.world,&items));
    assert_eq!(loaded.rows[&key(points[2])].shelf.slots()[2],Some(magic));assert_eq!(native_snapshot(&g.world,&loaded,&items).unwrap(),bytes);
    assert!(crate::save::game_from_bytes(&bytes).is_err());assert!(super::decode(&bytes,&items).is_none());assert!(items.get(ItemId(3800)).is_none());
    // Invalid world/cell mismatches refuse without updating any participant.
    let old=loaded.clone();let mut bad_world=g.world;bad_world.set_block_quiet(points[2],STONE);let mut edited=loaded;let mut same=Some(magic);
    assert!(!edited.edit(&mut bad_world,points[0],0,&mut same,&items,true));assert_eq!(edited,old);assert_eq!(same,Some(magic));assert!(native_snapshot(&bad_world,&edited,&items).is_none());
    // Retain independent original CSQ1 bytes and one-way explicit migration.
    let mut legacy_w=World::new(SEED);let singleton=State{facing:0,shelf:Shelf::default()};legacy_w.set_block_quiet(POS,singleton.id());
    let spawn=Vec3::new(8.5,150.,5.5);let p=crate::save::PlayerSave::new(spawn,0.,0.,spawn,crate::survival::SurvivalState::new());
    let inner=crate::save::game_to_bytes(&legacy_w,Some(&p),&Default::default());let legacy=super::encode(&inner,&singleton,&items).unwrap();let original=legacy.clone();
    assert!(super::decode(&legacy,&items).is_some());assert!(decode_multi(&legacy,&items).is_none());let migrated=migrate_legacy(&legacy,&items).unwrap();
    assert_eq!(legacy,original);assert_eq!(super::encode(&inner,&singleton,&items).unwrap(),original);assert_eq!(decode_multi(&migrated,&items).unwrap().1.rows[&key(POS)],singleton);
    assert!(super::decode(&migrated,&items).is_none());assert!(crate::save::game_from_bytes(&migrated).is_err());
    println!("SHELF_MULTI_NATIVE_CONTRACT_OK positions=4 facings_supplied=4 inserts=3 remove=1 detach_empty=1 filled_detach_refused=1 independent_signal=1 exact_enchanted=1 roundtrip=1 atomic_refusals=6 csq1_exact=1 explicit_migration=1 normal_refused=1 placement_gameplay=0 loot_gameplay=0");
}
#[test]
fn shelf_multi_corruption_and_capacity_refused(){
    let items=ItemRegistry::new();let mut w=World::new(SEED);let mut m=Multi::default();
    // All empty rows have fixed 21-byte shape (12 position, 2 ID, 1 last, 6 empty).
    for x in 0..CAP{let p=IVec3::new(x as i32,150,5);w.set_block_quiet(p,AIR);assert!(m.attach_empty_fixture(&mut w,p,(x%4)as u8,&items));}
    let bytes=native_snapshot(&w,&m,&items).unwrap();let b0=bytes.clone();let count_at=8+u32::from_le_bytes(bytes[4..8].try_into().unwrap())as usize;let row=count_at+2;
    let rec=|mut v:Vec<u8>|{let n=v.len()-4;let c=crate::texpack::crc32(&v[..n]);v[n..].copy_from_slice(&c.to_le_bytes());v};
    let mut bad=bytes.clone();bad[count_at..count_at+2].copy_from_slice(&65u16.to_le_bytes());assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();bad.copy_within(row..row+12,row+21);assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();let a=bad[row..row+21].to_vec();let b=bad[row+21..row+42].to_vec();bad[row..row+21].copy_from_slice(&b);bad[row+21..row+42].copy_from_slice(&a);assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();bad[row+12..row+14].copy_from_slice(&4056u16.to_le_bytes());assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();bad[row+14]=6;assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();bad[row+15]=2;assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();bad[row+4..row+8].copy_from_slice(&i32::MAX.to_le_bytes());assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();bad[row+12..row+14].copy_from_slice(&3801u16.to_le_bytes());assert!(decode_multi(&rec(bad),&items).is_none());
    let mut bad=bytes.clone();bad[row+14]=1;let last=bad.len()-1;bad[last]^=1;assert!(decode_multi(&bad,&items).is_none());
    let p=IVec3::new(100,150,5);w.set_block_quiet(p,AIR);assert!(!m.attach_empty_fixture(&mut w,p,0,&items));assert_eq!(m.rows.len(),CAP);assert_eq!(w.get_block(p),AIR);
    assert_eq!(bytes,b0);assert!(decode_multi(&bytes,&items).is_some());
    w.set_block_quiet(p,BlockId(FIRST));assert!(native_snapshot(&w,&m,&items).is_none());
    println!("SHELF_MULTI_FAIL_CLOSED_OK cap=64 crc_correct_corrupt=8 crc_mismatch=1 capacity_refused=1 untracked_raw_refused=1 source_unchanged=1 feature_off_runtime=1");
}

/// Test-only file commit; the caller owns a fresh disposable fixture folder.
/// A preexisting foreign/CSQ1 file is never consumed, migrated or overwritten.
fn commit_fixture(path:&Path,w:&World,m:&Multi,items:&ItemRegistry)->Result<(),String>{
    let bytes=native_snapshot(w,m,items).ok_or("invalid staged snapshot")?;
    if path.exists(){let old=std::fs::read(path).map_err(|e|e.to_string())?;decode_multi(&old,items).ok_or("previous file not CSQ2")?;}
    let tmp=path.with_extension("csq2-tmp");use std::io::Write;
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
    let result=f.write_all(&bytes).and_then(|_|f.sync_all());drop(f);
    let result=result.and_then(|_|std::fs::rename(&tmp,path));
    if result.is_err(){let _=std::fs::remove_file(&tmp);}result.map_err(|e|e.to_string())
}
#[test]
fn shelf_multi_fixture_file_atomic_reopens(){
    let root=std::env::temp_dir().join(format!("tc-shelf-multi-native-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Cleanup(root.clone());let path=root.join("room.csq2");let items=ItemRegistry::new();let mut w=World::new(SEED);let mut m=Multi::default();
    let second=IVec3::new(20,150,-2);for(p,f)in [(POS,0),(second,2)]{w.set_block_quiet(p,AIR);assert!(m.attach_empty_fixture(&mut w,p,f,&items));}
    let mut source=Some(ItemStack::new(&items,ITEM_BOOK,1));assert!(m.edit(&mut w,second,4,&mut source,&items,true));
    commit_fixture(&path,&w,&m,&items).unwrap();let first=std::fs::read(&path).unwrap();let(_,loaded)=decode_multi(&first,&items).unwrap();assert_eq!(loaded,m);
    // Invalid world state and stale temp file must not overwrite the last valid snapshot.
    w.set_block_quiet(second,STONE);assert!(commit_fixture(&path,&w,&m,&items).is_err());assert_eq!(std::fs::read(&path).unwrap(),first);
    w.set_block_quiet(second,m.rows[&key(second)].id());let tmp=path.with_extension("csq2-tmp");std::fs::write(&tmp,b"existing unrelated fixture").unwrap();
    assert!(commit_fixture(&path,&w,&m,&items).is_err());assert_eq!(std::fs::read(&path).unwrap(),first);assert_eq!(std::fs::read(&tmp).unwrap(),b"existing unrelated fixture");std::fs::remove_file(&tmp).unwrap();
    let mut got=None;assert!(m.edit(&mut w,second,4,&mut got,&items,false));assert_eq!(got.map(|s|s.item),Some(ITEM_BOOK));
    commit_fixture(&path,&w,&m,&items).unwrap();let last=std::fs::read(&path).unwrap();assert_ne!(last,first);let(_,loaded)=decode_multi(&last,&items).unwrap();assert_eq!(loaded,m);assert_eq!(m.signal(&w,second),Some(Some(5)));assert!(!tmp.exists());
    // A real old CSQ1 file remains byte-identical even if passed as the
    // destination. Conversion is the explicit in-memory migration only.
    let legacy_path=root.join("old.csq1");let mut legacy_w=World::new(SEED);let singleton=State{facing:0,shelf:Shelf::default()};legacy_w.set_block_quiet(POS,singleton.id());
    let at=Vec3::new(8.5,150.,5.5);let p=crate::save::PlayerSave::new(at,0.,0.,at,crate::survival::SurvivalState::new());
    let inner=crate::save::game_to_bytes(&legacy_w,Some(&p),&Default::default());let csq1=super::encode(&inner,&singleton,&items).unwrap();std::fs::write(&legacy_path,&csq1).unwrap();
    assert!(commit_fixture(&legacy_path,&w,&m,&items).is_err());assert_eq!(std::fs::read(&legacy_path).unwrap(),csq1);
    assert!(super::decode(&csq1,&items).is_some());
    println!("SHELF_MULTI_FILE_ATOMIC_OK native_file=1 initial_reopen=1 replacement_reopen=1 invalid_staged_refused=1 stale_temp_refused=1 csq1_overwrite_refused=1 previous_bytes_exact=1 gameplay_writer=0");
}
