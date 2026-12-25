//! CPS3: only the two fixed native hoppers' missing four slots, over
//! unchanged canonical CPS2/native DVXL bytes. No launch or App integration.
//! The first slot and cooldown remain in DVXL and are matched to live
//! node state before sealing; no second owner or duplicate item copy.
use std::path::Path;
use super::{Reader,write_slot,SaveGame};
use crate::{block::{COMPOSTER,HOPPER,CHEST},composter_clock as clock,composter_hopper,composter_rack::Rack,item::{ItemRegistry,ItemStack},math::IVec3,tech::TechState,texpack::crc32,updater::sha256_hex};
pub const ROOT:&[u8]=b"TECHCRAFT CPS3 QA ROOT\n";
pub const ROOM:&[u8]=b"TECHCRAFT CPS3 QA ROOM\n";
const MAX:usize=128*1024*1024+4096*14+1024;
pub const COMPOST:IVec3=IVec3::new(5,150,5);
pub const HOPPERS:[IVec3;2]=[IVec3::new(5,149,5),IVec3::new(5,151,5)];
pub const CHESTS:[IVec3;2]=[IVec3::new(5,148,5),IVec3::new(5,152,5)];
pub const LEVER:IVec3=IVec3::new(5,151,6);
pub const LOWER_LEVER:IVec3=IVec3::new(5,149,4);
pub const COMPOST_COMPARATOR:IVec3=IVec3::new(4,150,5);
pub const INPUT_COMPARATOR:IVec3=IVec3::new(6,151,5);
pub(crate) fn live_allowed(w:&crate::world::World,tech:&TechState,chests:&std::collections::HashMap<IVec3,crate::storage::ChestState>,items:&ItemRegistry)->bool{
    w.seed==crate::composter_rack::SEED&&w.dimension==crate::dimension::Dimension::Overworld
    &&w.is_resident(COMPOST)&&w.get_block(COMPOST)==COMPOSTER
    &&HOPPERS.iter().all(|p|w.is_resident(*p)&&w.get_block(*p)==HOPPER
        &&tech.kinetic.nodes.get(p).is_some_and(|n|composter_hopper::valid_node(n,items)))
    &&CHESTS.iter().all(|p|w.is_resident(*p)&&w.get_block(*p)==CHEST
        &&chests.get(p).is_some_and(|c|c.slots.iter().flatten().all(|&s|crate::item::persistable_stack(s,items))))
    // Other ordinary native chests can be materialized by the App
    // on load. They are not CPS3 carriers; leave them to DVXL.
    &&tech.kinetic.nodes.len()==2
}
fn allowed(g:&SaveGame,items:&ItemRegistry)->bool{
    live_allowed(&g.world,&g.tech,&g.chests,items)
    &&g.others.iter().all(|d|d.tech.kinetic.nodes.is_empty()&&d.chests.is_empty())
}
fn protect(body:&mut Vec<u8>){body.extend_from_slice(sha256_hex(body).as_bytes());body.extend_from_slice(&crc32(body).to_le_bytes());}
pub fn seal(native:&[u8],rack:&Rack,state:clock::State,live:&TechState,items:&ItemRegistry)->Option<Vec<u8>>{
    let inner=clock::encode(native,rack,state)?;
    let (_,g,_,_)=clock::decode(&inner)?;
    if !allowed(&g,items)||live.kinetic.nodes.len()!=2{return None;}
    let mut b=b"CPS3".to_vec();b.extend_from_slice(&u32::try_from(inner.len()).ok()?.to_le_bytes());b.extend_from_slice(&inner);
    // Two ordered fixed carriers, always include all four positions; even
    // all-empty is explicit and cannot be omitted/reinterpreted by CPS2.
    for p in HOPPERS{
        let n=live.kinetic.nodes.get(&p)?;let saved=g.tech.kinetic.nodes.get(&p)?;
        if !composter_hopper::valid_node(n,items)||n.hopper_buffer!=saved.hopper_buffer||n.hopper_cooldown!=saved.hopper_cooldown{return None;}
        for x in [p.x,p.y,p.z]{b.extend_from_slice(&x.to_le_bytes());}
        for slot in n.hopper_slots_qa().into_iter().skip(1){write_slot(&mut b,slot);}
    }
    protect(&mut b);let (_,read,_,_)=decode(&b,items)?;
    if HOPPERS.iter().any(|p|read.tech.kinetic.nodes[p].hopper_slots_qa()!=live.kinetic.nodes[p].hopper_slots_qa()){return None;}
    Some(b)
}
pub fn decode(bytes:&[u8],items:&ItemRegistry)->Option<(Vec<u8>,SaveGame,Rack,clock::State)>{
    if bytes.len()>MAX{return None;}
    let (hash,crc)=bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
    if crc32(hash)!=u32::from_le_bytes(crc.try_into().ok()?){return None;}
    let (body,sha)=hash.split_at_checked(hash.len().checked_sub(64)?)?;
    if sha256_hex(body).as_bytes()!=sha||body.get(..4)?!=b"CPS3"{return None;}
    let mut r=Reader{data:body,at:4};let n=r.u32().ok()? as usize;
    let (native,mut g,rack,state)=clock::decode(r.take(n).ok()?)?;
    if !allowed(&g,items){return None;}
    for pos in HOPPERS{
        if r.ivec3(0).ok()!=Some(pos){return None;}
        let node=g.tech.kinetic.nodes.get_mut(&pos)?;
        if node.hopper_extra_qa.is_some(){return None;}
        let mut slots=node.hopper_slots_qa();
        for slot in slots.iter_mut().skip(1){
            let start=r.at;*slot=r.slot(5).ok()?;
            let mut canonical=Vec::with_capacity(34);write_slot(&mut canonical,*slot);
            if r.data.get(start..r.at)?!=canonical{return None;}
        }
        node.store_hopper_slots_qa(slots);
        if !composter_hopper::valid_node(node,items){return None;}
    }
    (r.at==body.len()).then_some((native,g,rack,state))
}
pub fn matches(root:&Path,path:&Path)->bool{
    let Ok(root)=root.canonicalize()else{return false;};let want=root.join("mundos/qa-compoteira-funis/mundo.dvxl");
    let Some(dir)=path.parent()else{return false;};
    if path.file_name()!=want.file_name()||dir.canonicalize().ok().as_deref()!=want.parent(){return false;}
    if path.exists()&&path.canonicalize().ok().as_deref()!=Some(want.as_path()){return false;}
    for (p,m) in [(root.join("qa-compoteira-funis-root.txt"),ROOT),(dir.join("qa-compoteira-funis-world.txt"),ROOM)]{
        let Ok(meta)=p.symlink_metadata()else{return false;};
        if !meta.file_type().is_file()||meta.len()!=m.len()as u64||std::fs::read(p).ok().as_deref()!=Some(m){return false;}
    }true
}
pub fn open(root:&Path,path:&Path,items:&ItemRegistry)->Result<(Vec<u8>,SaveGame,Rack,clock::State),String>{
    if !matches(root,path){return Err("unsigned CPS3 room".into());}
    if std::fs::metadata(path).map_err(|e|e.to_string())?.len()>MAX as u64{return Err("oversize CPS3 room".into());}
    decode(&std::fs::read(path).map_err(|e|e.to_string())?,items).ok_or("invalid CPS3 room".into())
}
pub fn persist(root:&Path,path:&Path,native:&[u8],rack:&Rack,state:clock::State,live:&TechState,items:&ItemRegistry)->Result<(),String>{
    if !matches(root,path){return Err("unsigned CPS3 room".into());}
    if path.exists(){open(root,path,items)?;}
    let bytes=seal(native,rack,state,live,items).ok_or("invalid CPS3 snapshot")?;
    let temp=path.with_extension("cps3-tmp");use std::io::Write;
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
    let result=(||{file.write_all(&bytes)?;file.sync_all()?;drop(file);std::fs::rename(&temp,path)})();
    if result.is_err(){let _=std::fs::remove_file(temp);}result.map_err(|e|e.to_string())
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{item::{ItemName,ITEM_SEEDS,ITEM_STONE,ITEM_IRON_PICKAXE,ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL},world::World,storage::ChestState,composter_rack::SEED,save::{self,SaveExtras},composter::PlayerUse};
    use std::collections::HashMap;
    fn native(w:&World,tech:&TechState,chests:&HashMap<IVec3,ChestState>)->Vec<u8>{
        let extras=SaveExtras{furnaces:&HashMap::new(),chests,button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:Some(tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        save::game_to_bytes_dimensions(SEED,w,None,&extras,&[])
    }
    #[test]fn composter_hopper_cps3_native_slots_clock_and_replay(){
        let items=ItemRegistry::new();let mut w=World::new(SEED);w.set_block_quiet(COMPOST,COMPOSTER);
        let mut tech=TechState::new();let mut chests=HashMap::new();for p in HOPPERS{w.set_block_quiet(p,HOPPER);tech.ensure_kinetic(p);}for p in CHESTS{w.set_block_quiet(p,CHEST);chests.insert(p,ChestState::new());}
        let named=ItemStack{name:ItemName::new("Sementes"),..ItemStack::new(&items,ITEM_SEEDS,4)};
        let pick=ItemStack{name:ItemName::new("Picareta"),durability:Some(22),..ItemStack::new(&items,ITEM_IRON_PICKAXE,1)};
        let a=tech.kinetic.nodes.get_mut(&HOPPERS[1]).unwrap();a.store_hopper_slots_qa([None,Some(pick),None,Some(named),Some(ItemStack::new(&items,ITEM_STONE,13))]);a.hopper_cooldown=8;
        let mut rack=Rack::default();let mut s=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7));
        for _ in 0..7{assert!(matches!(rack.use_item(&w,COMPOST,&mut s,&items,false,false,||0.),PlayerUse::Success{..}));}for _ in 0..20{rack.tick(&w);}
        let mut state=clock::State::default();assert_eq!(state.advance(0.025),Some(0));state.uniform();
        let n=native(&w,&tech,&chests);let b=seal(&n,&rack,state,&tech,&items).unwrap();
        let (nn,mut g,mut rr,mut ss)=decode(&b,&items).unwrap();assert_eq!(nn,n);assert_eq!(rr,rack);assert_eq!(ss,state);
        assert_eq!(g.tech.kinetic.nodes[&HOPPERS[1]].hopper_slots_qa(),tech.kinetic.nodes[&HOPPERS[1]].hopper_slots_qa());
        assert_eq!(g.tech.kinetic.nodes[&HOPPERS[1]].hopper_cooldown,8);assert_eq!(ss.advance(0.025),Some(1));
        // Exactly one pending output traverses native carrier and arrives after reopen.
        let r=composter_hopper::tick_out(&mut rr,&g.world,HOPPERS[0],g.tech.kinetic.nodes.get_mut(&HOPPERS[0]).unwrap(),g.chests.get_mut(&CHESTS[0]).unwrap(),&items).unwrap();assert!(r.pulled);
        let n2=native(&g.world,&g.tech,&g.chests);let b2=seal(&n2,&rr,ss,&g.tech,&items).unwrap();
        let (_,mut g,mut rr,ss)=decode(&b2,&items).unwrap();assert_eq!(rr.analog(&g.world,COMPOST),Some(0));assert_eq!(g.tech.kinetic.nodes[&HOPPERS[0]].hopper_cooldown,8);
        for _ in 0..8{composter_hopper::tick_out(&mut rr,&g.world,HOPPERS[0],g.tech.kinetic.nodes.get_mut(&HOPPERS[0]).unwrap(),g.chests.get_mut(&CHESTS[0]).unwrap(),&items).unwrap();}
        assert_eq!(g.chests[&CHESTS[0]].slots[0],Some(ItemStack::new(&items,ITEM_BONE_MEAL,1)));assert_eq!(g.tech.kinetic.nodes[&HOPPERS[0]].hopper_slots_qa(),[None;5]);
        let b3=seal(&native(&g.world,&g.tech,&g.chests),&rr,ss,&g.tech,&items).unwrap();assert!(decode(&b3,&items).is_some());assert!(save::game_from_bytes(&b).is_err());assert!(clock::decode(&b).is_none());assert!(decode(&clock::encode(&n,&rack,state).unwrap(),&items).is_none());
        // CRC/SHA-correct mutations are rejected independently of checksums.
        let body=&b[..b.len()-68];let inner=u32::from_le_bytes(body[4..8].try_into().unwrap())as usize;let offset=8+inner;
        for i in [offset,offset+4,offset+8,offset+12] {let mut bad=body.to_vec();bad[i]^=0x7f;protect(&mut bad);assert!(decode(&bad,&items).is_none());}
        let mut extra=body.to_vec();extra.push(0);protect(&mut extra);assert!(decode(&extra,&items).is_none());
        let mut mismatched=tech.clone();mismatched.kinetic.nodes.get_mut(&HOPPERS[1]).unwrap().hopper_cooldown=7;assert!(seal(&n,&rack,state,&mismatched,&items).is_none());
        let root=std::env::temp_dir().join(format!("tc-cps3-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir=root.join("mundos/qa-compoteira-funis");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
        assert!(persist(&root,&path,&n,&rack,state,&tech,&items).is_err());std::fs::write(root.join("qa-compoteira-funis-root.txt"),ROOT).unwrap();std::fs::write(dir.join("qa-compoteira-funis-world.txt"),ROOM).unwrap();
        persist(&root,&path,&n,&rack,state,&tech,&items).unwrap();assert_eq!(std::fs::read(&path).unwrap(),b);assert!(open(&root,&path,&items).is_ok());
        assert!(persist(&root,&path,&n,&rack,state,&mismatched,&items).is_err());assert_eq!(std::fs::read(&path).unwrap(),b);
        assert!(clock::open(&root,&path).is_err());std::fs::remove_dir_all(root).unwrap();
        println!("COMPOSTER_CPS3_HOPPER_OK two_native_hoppers=1 tail_identity=3 cooldown=8 clock_exact=1 transit_reopen=1 delivery_once=1 malformed5=1 mismatch_refused=1 unsigned_refused=1 old_readers_refuse=2 bytes_unchanged=1");
    }
}
