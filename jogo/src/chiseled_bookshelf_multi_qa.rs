//! Diagnostic multi-position native envelope. Only compiled in tests or
//! the isolated L disposable lifecycle process. Never used by App/ordinary
//! loader, registry or save-version dispatch. Lifecycle admits an already
//! accepted placement/break event; ray/collision/mining clock/tool wear and
//! actual comparator scheduler remain unwired.
use super::*;
use crate::{block::{AIR,STONE},chunk::WORLD_HEIGHT,math::Vec3};
use std::collections::BTreeMap;
#[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
use crate::{chiseled_bookshelf_runtime as runtime,drops::DroppedItem,enchant::Enchantment,item::persistable_stack,survival::SurvivalState};
const CAP:usize=64; // diagnostic bound, NOT a Java limit
const INNER_CAP:usize=64*1024*1024;
type Key=(i32,i32,i32);
fn key(p:IVec3)->Key{(p.x,p.y,p.z)}
fn pos(k:Key)->IVec3{IVec3::new(k.0,k.1,k.2)}
fn valid_pos(p:IVec3)->bool{(0..WORLD_HEIGHT).contains(&p.y)&&(-1_048_576..=1_048_576).contains(&p.x)&&(-1_048_576..=1_048_576).contains(&p.z)}
fn valid_state(s:&State,items:&ItemRegistry)->bool{s.facing<4&&s.shelf.slots().iter().flatten().all(|b|book(*b))&&Shelf::checked(*s.shelf.slots(),s.shelf.last_slot().map(|i|i as u8),items).is_some()}
#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub(crate) struct Multi{rows:BTreeMap<Key,State>}
impl Multi{
    pub(crate) fn valid(&self,w:&World,items:&ItemRegistry)->bool{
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
    pub(crate) fn edit(&mut self,w:&mut World,p:IVec3,index:usize,stack:&mut Option<ItemStack>,items:&ItemRegistry,insert:bool)->bool{
        if !self.valid(w,items){return false;}
        let Some(mut next)=self.rows.get(&key(p)).cloned()else{return false;};
        let mut staged=*stack;
        let changed=if insert{next.shelf.insert(index,&mut staged,items)}else{next.shelf.remove(index,&mut staged)};
        if !changed||!valid_state(&next,items){return false;}
        // All checks before changing the world, row or caller's stack.
        w.set_block_quiet(p,next.id());self.rows.insert(key(p),next);*stack=staged;true
    }
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")]
    pub(crate) fn get(&self,p:IVec3)->Option<&State>{self.rows.get(&key(p))}
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")]
    pub(crate) fn len(&self)->usize{self.rows.len()}
    pub(crate) fn signal(&self,w:&World,p:IVec3)->Option<Option<u8>>{
        let s=self.rows.get(&key(p))?;
        (w.seed==SEED&&w.dimension==Dimension::Overworld&&w.get_block(p)==s.id()).then(||s.shelf.comparator_after_interaction())
    }
}
// Source-derived Java 1.21.1 nominal local progress: hardness 1.5,
// correct-tool divisor 30, hand speed 1 and iron axe speed 6.
// START counts one increment. This offline clock does not emulate packets.
#[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
#[derive(Default)]
pub(crate) struct MiningClock{identity:Option<(IVec3,BlockId,usize,Option<ItemStack>)>,ticks:u32,acc:f64}
#[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
impl MiningClock{
    pub(crate) fn reset(&mut self){*self=Self::default();}
    pub(crate) fn advance(&mut self,p:IVec3,id:BlockId,slot:usize,tool:Option<ItemStack>,speed:f32,dt:f32)->f32{
        let identity=(p,id,slot,tool);
        if self.identity!=Some(identity){self.identity=Some(identity);self.ticks=1;self.acc=0.;}
        else{self.acc+=dt as f64;while self.acc+1e-8>=0.05{self.acc-=0.05;self.ticks+=1;}}
        ((speed/1.5f32)/30.0f32)*self.ticks as f32
    }
}
#[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
pub(crate) fn mining_speed(tool:Option<ItemStack>,items:&ItemRegistry)->Option<f32>{
    let Some(t)=tool else{return Some(1.);};
    let mut canonical=ItemStack::new(items,crate::item::ITEM_IRON_AXE,1);
    if canonical.durability!=Some(250)||!persistable_stack(t,items)||!t.durability.is_some_and(|d|(1..=250).contains(&d)){return None;}
    canonical.durability=t.durability;canonical.name=t.name;
    if t.enchants.level(Enchantment::SilkTouch)==1{canonical.enchants.set(Enchantment::SilkTouch,1);}
    (t==canonical).then_some(6.)
}
#[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
pub(crate) fn break_app_admitted(m:&mut Multi,w:&mut World,p:IVec3,surv:&mut SurvivalState,drops:&mut Vec<DroppedItem>,items:&ItemRegistry)->Option<bool>{
    if !runtime::multi_app_active()||!runtime::craft_enabled()||surv.mode!=GameMode::Survival||!APP_PLACE_POINTS.contains(&p)||!m.valid(w,items){return None;}
    let s=m.rows.get(&key(p))?;let tool=surv.inventory.slots.get(surv.inventory.selected).copied()?;mining_speed(tool,items)?;
    let books:Vec<_>=s.shelf.slots().iter().copied().flatten().collect();
    let mut next=drops.clone();next.extend(books.iter().copied().map(|b|DroppedItem::from_block(b,p)));
    if tool.is_some_and(|t|t.enchants.level(Enchantment::SilkTouch)==1){next.push(DroppedItem::from_block(ItemStack::new(items,runtime::ITEM,1),p));}
    crate::drops::validate_archive(&next,items).ok()?;
    let mut staged=surv.clone();
    if let Some(t)=tool{crate::survival::damage_held_tool(&mut staged,items);let expected=match t.durability?{1=>None,d=>Some(ItemStack{durability:Some(d-1),..t})};if staged.inventory.held()!=expected{return None;}}
    w.set_block_quiet(p,AIR);m.rows.remove(&key(p));*surv=staged;*drops=next;Some(!books.is_empty())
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
fn native_snapshot_player(w:&World,m:&Multi,p:&crate::save::PlayerSave,items:&ItemRegistry)->Option<Vec<u8>>{
    if !m.valid(w,items)||p.survival.mode!=GameMode::Survival{return None;}
    let inner=crate::save::game_to_bytes(w,Some(p),&Default::default());let out=envelope(&inner,m,items)?;
    decode_multi(&out,items)?;Some(out)
}
fn native_snapshot(w:&World,m:&Multi,items:&ItemRegistry)->Option<Vec<u8>>{
    let spawn=Vec3::new(8.5,150.,5.5);let mut surv=crate::survival::SurvivalState::new();surv.mode=GameMode::Survival;
    let p=crate::save::PlayerSave::new(spawn,0.,0.,spawn,surv);native_snapshot_player(w,m,&p,items)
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
    let bytes=native_snapshot(w,m,items).ok_or("invalid staged snapshot")?;commit_bytes_fixture(path,&bytes,items)
}
fn commit_bytes_fixture(path:&Path,bytes:&[u8],items:&ItemRegistry)->Result<(),String>{
    decode_multi(bytes,items).ok_or("invalid staged snapshot")?;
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

#[cfg(feature="qa-chiseled-bookshelf-multi-lifecycle")]
mod lifecycle {
    use super::*;
    use crate::{chiseled_bookshelf_runtime as runtime,drops::{DroppedItem,DROP_ARCHIVE_LIMIT},
        enchant::Enchantment,item::{ITEM_STONE,ITEM_IRON_AXE,persistable_stack},survival::SurvivalState,save::PlayerSave};
    /// Shelf catalog order: N,E,S,W. Not global Block facing encoding.
    /// Java 1.21.1 placement: opposite of already resolved horizontal
    /// player direction. Clicked face does not choose shelf facing.
    fn facing(player_horizontal:u8,clicked_face:u8)->Option<u8>{
        if player_horizontal<4&&clicked_face<6{Some((player_horizontal+2)%4)}else{None}
    }
    fn plain_shelf(s:ItemStack,items:&ItemRegistry)->bool{
        s.item==runtime::ITEM&&persistable_stack(s,items)&&s.durability.is_none()&&s.enchants.is_empty()&&s.name.is_none()
            &&s.trim.is_none()&&s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()
            &&{
                #[cfg(feature="qa-item-components-live")] {s.components.is_empty()}
                #[cfg(not(feature="qa-item-components-live"))] {true}
            }
    }
    // Carrier transaction AFTER caller admits target/ray/collision.
    // Only AIR and canonical plain item supported in this diagnostic. No
    // Creative, replaceable plants, component-bearing shelf or timing claim.
    pub(super) fn place(m:&mut Multi,w:&mut World,p:IVec3,player_horizontal:u8,clicked_face:u8,surv:&mut SurvivalState,items:&ItemRegistry)->bool{
        let Some(facing)=facing(player_horizontal,clicked_face)else{return false;};
        if !runtime::craft_enabled()||surv.mode!=GameMode::Survival||!m.valid(w,items)||!valid_pos(p)||m.rows.len()>=CAP||m.rows.contains_key(&key(p))||w.get_block(p)!=AIR{return false;}
        let slot=surv.inventory.selected;let Some(s)=surv.inventory.slots.get(slot).copied().flatten()else{return false;};if !plain_shelf(s,items){return false;}
        let mut inv=surv.inventory.clone();if !inv.consume_from(slot,1){return false;}
        let state=State{facing,shelf:Shelf::default()};w.set_block_quiet(p,state.id());m.rows.insert(key(p),state);surv.inventory=inv;true
    }
    #[derive(Debug,PartialEq,Eq)]
    struct BreakEffect{books:Vec<ItemStack>,block:Option<ItemStack>,refresh_comparator:bool}
    // Java evidence: occupied books scatter independently on replacement;
    // the shelf loot is separately conditioned on Silk Touch >=1, with no
    // components copied. The deterministic TechCraft scatter physics/uids
    // and relative block-vs-book emission order are NOT Java RNG claims.
    // Call after admitted survival break, not a mining time/tool wear check.
    fn break_after_admission(m:&mut Multi,w:&mut World,p:IVec3,surv:&SurvivalState,items:&ItemRegistry)->Option<BreakEffect>{
        if !runtime::craft_enabled()||surv.mode!=GameMode::Survival||!m.valid(w,items){return None;}
        let s=m.rows.get(&key(p))?;let tool=surv.inventory.slots.get(surv.inventory.selected).copied()?;
        if tool.is_some_and(|t|!persistable_stack(t,items)){return None;}
        let silk=tool.is_some_and(|t|t.enchants.level(Enchantment::SilkTouch)>=1);
        // Unsupported artificial enchant on a non-tool fails closed.
        if silk&&!tool.and_then(|t|items.get(t.item)).is_some_and(|d|d.tool.is_some()){return None;}
        let books:Vec<_>=s.shelf.slots().iter().copied().flatten().collect();
        let block=silk.then(||ItemStack::new(items,runtime::ITEM,1));if block.is_some_and(|x|!plain_shelf(x,items)){return None;}
        let mut drops=w.drop_records().to_vec();drops.extend(books.iter().copied().chain(block).map(|stack|DroppedItem::from_block(stack,p)));
        // Whole archive validates before any world/shelf removal; no partial
        // loss if capacity, invalid stack or positional constraints refuse.
        w.set_drop_records(&drops,items).ok()?;w.set_block_quiet(p,AIR);m.rows.remove(&key(p));
        Some(BreakEffect{refresh_comparator:!books.is_empty(),books,block})
    }
    fn marker_ok(p:&Path)->bool{
        let Ok(m)=p.symlink_metadata()else{return false;};
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
        m.is_file()&&!m.file_type().is_symlink()&&std::fs::read(p).ok().as_deref()==Some(b"TECHCRAFT SHELF MULTI LIFECYCLE DISPOSABLE 1\n")
    }
    fn save_player(path:&Path,w:&World,m:&Multi,surv:&SurvivalState,items:&ItemRegistry)->Result<(),String>{
        let at=Vec3::new(8.5,150.,5.5);let p=PlayerSave::new(at,0.,0.,at,surv.clone());
        let bytes=native_snapshot_player(w,m,&p,items).ok_or("invalid native player/drop snapshot")?;commit_bytes_fixture(path,&bytes,items)
    }
    fn reopen(path:&Path,items:&ItemRegistry)->Result<(World,Multi,SurvivalState),String>{
        let bytes=std::fs::read(path).map_err(|e|e.to_string())?;let(g,m)=decode_multi(&bytes,items).ok_or("native CSQ2 reopen refused")?;
        Ok((g.world,m,g.player.ok_or("player missing")?.survival))
    }
    pub(super) fn run()->Result<(),String>{
        let root=runtime::root().ok_or("authenticated L scope required")?;
        if !marker_ok(&root.join("qa-shelf-multi-life-proof.txt"))||!runtime::craft_enabled(){return Err("disposable proof marker and exact local shelf item required".into());}
        let old=root.join("mundos/qa-estante/mundo.dvxl");let items=ItemRegistry::new();open(root,&old,&items)?;let csq1_before=std::fs::read(&old).map_err(|e|e.to_string())?;
        let path=root.join("qa-shelf-multi-life.csq2");if path.exists(){return Err("fresh disposable CSQ2 path required".into());}
        let mut w=World::new(SEED);let mut m=Multi::default();let mut surv=SurvivalState::new();surv.mode=GameMode::Survival;
        let pts=[POS,IVec3::new(10,150,8),IVec3::new(-2,151,-3),IVec3::new(32,154,16)];
        for p in pts{w.set_block_quiet(p,AIR);}
        surv.inventory.slots[0]=Some(ItemStack::new(&items,runtime::ITEM,4));
        for player in 0..4{for side in 0..6{assert_eq!(facing(player,side),Some((player+2)%4));}}
        assert_eq!(facing(4,0),None);assert_eq!(facing(0,6),None);assert_eq!(facing(255,255),None);
        // Invalid contents/occupied cell do not debit a real inventory.
        let bogus=ItemStack{name:ItemName::new("conteudo artificial proibido"),..ItemStack::new(&items,runtime::ITEM,4)};
        surv.inventory.slots[0]=Some(bogus);let before=surv.clone();assert!(!place(&mut m,&mut w,pts[0],0,0,&mut surv,&items));assert_eq!(surv,before);
        surv.inventory.slots[0]=Some(ItemStack::new(&items,runtime::ITEM,4));w.set_block_quiet(pts[0],STONE);let before=surv.clone();assert!(!place(&mut m,&mut w,pts[0],0,0,&mut surv,&items));assert_eq!(surv,before);w.set_block_quiet(pts[0],AIR);
        surv.mode=GameMode::Creative;let before=surv.clone();assert!(!place(&mut m,&mut w,pts[0],0,0,&mut surv,&items));assert_eq!(surv,before);surv.mode=GameMode::Survival;
        for (i,p) in pts.into_iter().enumerate(){assert!(place(&mut m,&mut w,p,i as u8,(i+1)as u8,&mut surv,&items));assert_eq!(m.rows[&key(p)].facing,(i as u8+2)%4);assert_eq!(m.signal(&w,p),Some(None));}
        assert_eq!(surv.inventory.count_item(runtime::ITEM),0);assert_eq!(raw_count(&w),4);
        let named=ItemStack{name:ItemName::new("livro comum exato"),..ItemStack::new(&items,ITEM_BOOK,1)};
        let mut ench=EnchantSet::new();ench.set(Enchantment::Sharpness,3);
        let magic=ItemStack{name:ItemName::new("encanto exato"),enchants:ench,..ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1)};
        for (p,i,s) in [(pts[0],5,magic),(pts[0],1,named),(pts[1],4,magic),(pts[1],0,named)]{let mut source=Some(s);assert!(m.edit(&mut w,p,i,&mut source,&items,true));assert!(source.is_none());}
        assert!(w.drop_records().is_empty()); // occupancy-only mutation never breaks/drops
        save_player(&path,&w,&m,&surv,&items)?;let initial_bytes=std::fs::read(&path).map_err(|e|e.to_string())?;
        let(w2,m2,s2)=reopen(&path,&items)?;assert_eq!(m2,m);assert_eq!(s2,surv);w=w2;m=m2;surv=s2;
        // Force a native drop-archive overflow; no partial loss or mutation.
        let filler=DroppedItem::from_block(ItemStack::new(&items,ITEM_STONE,1),pts[0]);let full=vec![filler;DROP_ARCHIVE_LIMIT];w.set_drop_records(&full,&items).map_err(|e|format!("{e:?}"))?;
        let old_map=m.clone();let old_w=crate::save::world_to_bytes(&w);assert!(break_after_admission(&mut m,&mut w,pts[0],&surv,&items).is_none());assert_eq!(m,old_map);assert_eq!(crate::save::world_to_bytes(&w),old_w);assert_eq!(w.drop_records(),full);
        w.set_drop_records(&[],&items).unwrap();assert_eq!(std::fs::read(&path).unwrap(),initial_bytes);
        w.set_block_quiet(pts[0],STONE);assert!(save_player(&path,&w,&m,&surv,&items).is_err());assert_eq!(std::fs::read(&path).unwrap(),initial_bytes);w.set_block_quiet(pts[0],m.rows[&key(pts[0])].id());
        surv.mode=GameMode::Creative;let snapshot=m.clone();assert!(break_after_admission(&mut m,&mut w,pts[0],&surv,&items).is_none());assert_eq!(m,snapshot);assert!(w.drop_records().is_empty());surv.mode=GameMode::Survival;
        let mut artificial_enchant=EnchantSet::new();artificial_enchant.set(Enchantment::SilkTouch,1);surv.inventory.slots[0]=Some(ItemStack{enchants:artificial_enchant,..ItemStack::new(&items,ITEM_STONE,1)});
        assert!(break_after_admission(&mut m,&mut w,pts[0],&surv,&items).is_none());assert_eq!(m,snapshot);assert!(w.drop_records().is_empty());surv.inventory.slots[0]=None;
        // Filled bare hand: exact metadata in slot order, no shelf item.
        let effect=break_after_admission(&mut m,&mut w,pts[0],&surv,&items).unwrap();assert_eq!(effect,BreakEffect{books:vec![named,magic],block:None,refresh_comparator:true});
        let mut silk=EnchantSet::new();silk.set(Enchantment::SilkTouch,1);
        let axe=ItemStack{enchants:silk,..ItemStack::new(&items,ITEM_IRON_AXE,1)};surv.inventory.slots[1]=Some(axe);surv.inventory.set_selected(1);
        let plain=ItemStack::new(&items,runtime::ITEM,1);
        let effect=break_after_admission(&mut m,&mut w,pts[1],&surv,&items).unwrap();assert_eq!(effect,BreakEffect{books:vec![named,magic],block:Some(plain),refresh_comparator:true});
        let empty_silk=break_after_admission(&mut m,&mut w,pts[2],&surv,&items).unwrap();assert_eq!(empty_silk,BreakEffect{books:vec![],block:Some(plain),refresh_comparator:false});
        surv.inventory.set_selected(0);let empty_plain=break_after_admission(&mut m,&mut w,pts[3],&surv,&items).unwrap();assert_eq!(empty_plain,BreakEffect{books:vec![],block:None,refresh_comparator:false});
        assert!(m.rows.is_empty());assert_eq!(raw_count(&w),0);assert!(break_after_admission(&mut m,&mut w,pts[0],&surv,&items).is_none());
        let drops=w.drop_records().to_vec();assert_eq!(drops.iter().map(|d|d.stack).collect::<Vec<_>>(),vec![named,magic,named,magic,plain,plain]);
        assert_eq!(surv.inventory.slots[1],Some(axe)); // no invented tool-wear implementation
        save_player(&path,&w,&m,&surv,&items)?;let(mut w2,m2,mut s2)=reopen(&path,&items)?;assert!(m2.rows.is_empty());assert_eq!(w2.drop_records(),drops);assert_eq!(s2,surv);
        // Exercise the real existing ground-item pickup pipeline after the
        // native reopen. Move fixture player near one loose item at a time;
        // this is TechCraft pickup persistence, not Java scatter timing.
        let mut loose=w2.take_drop_records();
        for _ in 0..200{let Some(d)=loose.first()else{break;};let at=d.pos-Vec3::new(0.,0.9,0.);
            crate::drops::update_drops(&mut loose,&w2,at,&mut s2.inventory,&items,0.05);}
        assert!(loose.is_empty());assert_eq!(s2.inventory.count_item(runtime::ITEM),2);assert_eq!(s2.inventory.count_item(ITEM_BOOK),2);assert_eq!(s2.inventory.count_item(ITEM_ENCHANTED_BOOK),2);
        assert_eq!(s2.inventory.slots.iter().flatten().filter(|s|s.item==ITEM_BOOK&&s.name==named.name).map(|s|u32::from(s.count)).sum::<u32>(),2);
        assert_eq!(s2.inventory.slots.iter().flatten().filter(|s|**s==magic).count(),2);
        save_player(&path,&w2,&m2,&s2,&items)?;let(w3,m3,s3)=reopen(&path,&items)?;assert!(m3.rows.is_empty());assert!(w3.drop_records().is_empty());assert_eq!(s3,s2);
        assert_eq!(std::fs::read(&old).unwrap(),csq1_before);assert!(crate::save::game_from_bytes(&std::fs::read(&path).unwrap()).is_err());
        println!("SHELF_MULTI_LIFECYCLE_NATIVE_OK placements=4 opposite_facing=24 clicked_face_independent=1 item_debits=4 books_plain_break=2 books_silk_break=2 shelf_plain_break=0 shelf_silk_break=2 comparator_refresh_events=2 empty_refresh=0 overflow_atomic=1 invalid_save_preserved=1 creative_refused=2 artificial_silk_refused=1 book_metadata_exact=1 pickup_books=4 pickup_shelves=2 duplicate=0 native_reopens=3 csq1_exact=1 normal_refused=1 mining_timing=0 tool_wear=0 ray_collision=0 scheduler_runtime=0 synthetic_only=1");
        Ok(())
    }
}
#[cfg(feature="qa-chiseled-bookshelf-multi-lifecycle")]
pub(crate) fn lifecycle_probe()->Result<(),String>{lifecycle::run()}

#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
const APP_ROOT_MARKER:&[u8]=b"TECHCRAFT SHELF MULTI APP ROOT 1\n";
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
const APP_WORLD_MARKER:&[u8]=b"TECHCRAFT SHELF MULTI APP ROOM 1\n";
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
fn regular(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn multi_app_marker_scope(root:&Path)->Result<bool,String>{
    let a=root.join("qa-shelf-multi-app-root.txt");let b=root.join("mundos/qa-estante/qa-shelf-multi-app-world.txt");
    if a.symlink_metadata().is_err()&&b.symlink_metadata().is_err(){return Ok(false);}
    if !regular(&a,false)||!regular(&b,false)||std::fs::read(&a).ok().as_deref()!=Some(APP_ROOT_MARKER)||std::fs::read(&b).ok().as_deref()!=Some(APP_WORLD_MARKER){return Err("invalid/partial multi shelf App markers".into());}Ok(true)
}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn multi_app_matches(root:&Path,path:&Path)->bool{matches(root,path)&&multi_app_marker_scope(root).is_ok_and(|x|x)}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn open_multi_signed(root:&Path,path:&Path,items:&ItemRegistry)->Result<SaveGame,String>{
    if !multi_app_matches(root,path){return Err("unsigned multi shelf App room".into());}
    let bytes=std::fs::read(path).map_err(|e|e.to_string())?;let(mut game,m)=decode_multi(&bytes,items).ok_or("invalid CSQ2 App snapshot")?;
    if game.world.qa_shelf.is_some(){return Err("mixed CSQ1/CSQ2 claim".into());}game.world.qa_shelves_multi=Some(m);Ok(game)
}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn persist_multi_signed(root:&Path,path:&Path,inner:&[u8],m:&Multi,items:&ItemRegistry)->Result<(),String>{
    if !multi_app_matches(root,path){return Err("unsigned multi shelf App room".into());}
    let bytes=envelope(inner,m,items).ok_or("invalid CSQ2 App rows")?;commit_bytes_fixture(path,&bytes,items)
}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) const APP_POINTS:[IVec3;4]=[IVec3::new(5,150,5),IVec3::new(14,150,5),IVec3::new(5,150,14),IVec3::new(14,150,14)];
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) const APP_PLACE_POINTS:[IVec3;4]=[IVec3::new(5,150,9),IVec3::new(14,150,9),IVec3::new(9,150,5),IVec3::new(9,150,14)];
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) const APP_TABLE:IVec3=IVec3::new(10,150,10);
/// Official Java horizontal ordering: sector index S,W,N,E. Shelf rows
/// are N,E,S,W; the TechCraft camera starts North and increases toward West.
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn java_horizontal(yaw:f64)->Option<u8>{if !yaw.is_finite(){return None;}let sector=((yaw.rem_euclid(360.)/90.+0.5).floor()as usize)&3;Some([2,3,0,1][sector])}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn techcraft_horizontal(yaw_rad:f32)->Option<u8>{java_horizontal(180.-f64::from(yaw_rad).to_degrees())}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn place_admitted_app(m:&mut Multi,w:&mut World,p:IVec3,player_facing:u8,surv:&mut crate::survival::SurvivalState,items:&ItemRegistry)->bool{
    // Caller has already admitted an actual top-face ray and collision-free
    // designated AIR cell. Java does not use clicked face for facing.
    lifecycle::place(m,w,p,player_facing,1,surv,items)
}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn front(f:u8)->Option<IVec3>{match f{0=>Some(IVec3::new(0,0,-1)),1=>Some(IVec3::new(1,0,0)),2=>Some(IVec3::new(0,0,1)),3=>Some(IVec3::new(-1,0,0)),_=>None}}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn comparator_at(f:u8)->(IVec3,u8){comparator_behind(APP_POINTS[f as usize],f)}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn comparator_behind(p:IVec3,f:u8)->(IVec3,u8){let n=front(f).unwrap();let d=IVec3::new(-n.x,0,-n.z);let facing=[1,3,0,2][f as usize];(p+d,facing)}
/// Java1.21.1 fact audit: front-face only; N=1-x,S=x,W=z,E=1-z;
/// float thresholds .375 and .6875 (equal goes next col); top y>=.5.
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn slot_at_hit(f:u8,normal:IVec3,local:Vec3)->Option<usize>{
    if front(f)!=Some(normal)||![local.x,local.y,local.z].iter().all(|v|v.is_finite()){return None;}
    let u=match f{0=>1.-local.x,1=>1.-local.z,2=>local.x,3=>local.z,_=>return None};
    let col=if u<0.375{0}else if u<0.6875{1}else{2};let row=if local.y>=0.5{0}else{1};Some(row*3+col)
}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn initial_app_inventory(items:&ItemRegistry)->crate::item::Inventory{
    let mut inv=crate::item::Inventory::new();
    inv.slots[5]=Some(ItemStack::new(items,crate::item::ITEM_PLANKS,24));inv.slots[6]=Some(ItemStack::new(items,crate::item::ITEM_WOOD_SLAB,12));
    inv.slots[0]=Some(ItemStack{name:ItemName::new("livro QA multi"),..ItemStack::new(items,ITEM_BOOK,20)});
    let mut ench=EnchantSet::new();ench.set(crate::enchant::Enchantment::Sharpness,3);
    for i in 1..=4{inv.slots[i]=Some(ItemStack{name:ItemName::new("encanto QA multi"),enchants:ench,..ItemStack::new(items,ITEM_ENCHANTED_BOOK,1)});}
    #[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
    {let axe=ItemStack::new(items,crate::item::ITEM_IRON_AXE,1);let mut silk=axe;silk.enchants.set(Enchantment::SilkTouch,1);inv.slots[7]=Some(axe);inv.slots[8]=Some(silk);}
    inv
}
#[cfg(feature="qa-chiseled-bookshelf-multi-app")]
pub(crate) fn stage_multi_scene(root:&Path)->Result<std::path::PathBuf,String>{
    use crate::{shell::{WorldEntry,write_world_meta},save::{self,PlayerSave},survival::SurvivalState,block::{comparator_block,GLOWSTONE}};
    if crate::chiseled_bookshelf_runtime::active()||!root.is_absolute()||root.file_name().and_then(|n|n.to_str())!=Some("qa-estante-entalhada")
        ||!regular(root,true)||!regular(&root.join("mundos"),true)||!regular(&root.join("atualizador.txt"),false)||!regular(&root.join("techcraft-geral-root.txt"),false)
        ||std::fs::read_to_string(root.join("atualizador.txt")).ok().is_none_or(|s|s.trim()!="off")
        ||std::fs::read_to_string(root.join("techcraft-geral-root.txt")).ok().is_none_or(|s|!s.lines().any(|l|l=="mode=L")){
        return Err("invalid fresh multi shelf stage root".into());}
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    if std::fs::read_dir(root.join("mundos")).map_err(|e|e.to_string())?.next().is_some(){return Err("multi stage never overwrites a world".into());}
    let dir=root.join("mundos/qa-estante");let base_marker=root.join("qa-estante-root.txt");let extra_marker=root.join("qa-shelf-multi-app-root.txt");
    if base_marker.symlink_metadata().is_ok()||extra_marker.symlink_metadata().is_ok(){return Err("multi markers already exist".into());}
    std::fs::create_dir(&dir).map_err(|e|e.to_string())?;
    struct Cleanup{dir:std::path::PathBuf,markers:Vec<std::path::PathBuf>,armed:bool}
    impl Drop for Cleanup{fn drop(&mut self){if self.armed{let _=std::fs::remove_dir_all(&self.dir);for p in &self.markers{let _=std::fs::remove_file(p);}}}}
    let mut cleanup=Cleanup{dir:dir.clone(),markers:Vec::new(),armed:true};use std::io::Write;
    for (path,bytes) in [(base_marker.as_path(),ROOT_MARKER),(extra_marker.as_path(),APP_ROOT_MARKER)]{
        let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|e.to_string())?;cleanup.markers.push(path.to_path_buf());f.write_all(bytes).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;
    }
    for (name,bytes) in [("qa-estante-world.txt",WORLD_MARKER),("qa-shelf-multi-app-world.txt",APP_WORLD_MARKER)]{
        let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(dir.join(name)).map_err(|e|e.to_string())?;f.write_all(bytes).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;
    }
    let mut w=World::new(SEED);for x in 0..=20{for z in 0..=20{for y in 149..=155{
        let id=if y==149{if x%5==0&&z%5==0{GLOWSTONE}else{STONE}}else{AIR};w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    let items=ItemRegistry::new();let mut m=Multi::default();for f in 0..4u8{
        if !m.attach_empty_fixture(&mut w,APP_POINTS[f as usize],f,&items){return Err("multi fixture state refused".into());}
        let (p,dir)=comparator_at(f);w.set_block_quiet(p,comparator_block(dir,false,0));
    }
    w.set_block_quiet(APP_TABLE,crate::block::CRAFTING_TABLE);
    for (i,p) in APP_PLACE_POINTS.into_iter().enumerate(){let(c,f)=comparator_behind(p,((i+2)%4)as u8);w.set_block_quiet(c,comparator_block(f,false,0));}
    let mut surv=SurvivalState::new();surv.mode=GameMode::Survival;surv.inventory=initial_app_inventory(&items);
    let spawn=Vec3::new(9.5,150.,9.5);let p=PlayerSave::new(spawn,0.,0.,spawn,surv);
    let inner=save::game_to_bytes(&w,Some(&p),&Default::default());let path=dir.join("mundo.dvxl");persist_multi_signed(&root,&path,&inner,&m,&items)?;
    let entry=WorldEntry{name:"QA Estantes 4 faces".into(),slug:"qa-estante".into(),dir:dir.clone(),save_path:path.clone(),seed:Some(SEED),mode:Some(GameMode::Survival.name().to_string()),size_bytes:std::fs::metadata(&path).map_err(|e|e.to_string())?.len(),modified_unix:None};
    write_world_meta(&entry).map_err(|e|e.to_string())?;
    let mining=if cfg!(feature="qa-chiseled-bookshelf-multi-mining"){
        " Somente as quatro celulas de colocacao acima permitem quebra. Mao vazia ou machado de ferro comum ou Toque Suave I; no chao seco e sem efeitos. Livros caem sempre; estante inteira somente com Toque Suave. Recolha e salve/reabra. As quatro estantes iniciais nao quebram."
    }else{" Nao quebra nesta etapa."};
    std::fs::write(dir.join("LEIA-TESTE.txt"),format!("Quatro estantes, cada uma orientada para um lado. Insira/remova livros pelas seis cavidades, veja comparadores, salve/reabra. Fabrique 4 estantes (24 tabuas e 12 lajes); coloque no piso junto aos comparadores das celulas X5 Z9, X14 Z9, X9 Z5, X9 Z14.{mining}\n")).map_err(|e|e.to_string())?;
    cleanup.armed=false;Ok(path)
}
