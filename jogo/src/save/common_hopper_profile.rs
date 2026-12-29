//! HPC1: native ordinary hopper ownership and slots 2–5.
//! Slot 1 and cooldown remain in unchanged inner DVXL; explicit marker
//! even if tail is empty, so no accidental single-slot fallback.
use super::*;
use crate::{block::HOPPER,common_hopper::safe_stack,item::ItemRegistry,dimension::Dimension};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"HPC1");
const FOOT:&[u8;4]=b"HPCF";
const CAP:usize=65_536;
fn err()->SaveError{SaveError::CorruptChunk}
fn canonical(s:Option<ItemStack>,items:&ItemRegistry)->bool{
    if s.is_some_and(|s|!safe_stack(s,items)){return false;}
    let mut row=Vec::with_capacity(50);write_slot(&mut row,s);
    let mut r=Reader{data:&row,at:0};r.slot(5).ok()==Some(s)&&r.at==row.len()
}
fn resident(w:&World,p:IVec3)->bool{
    let limit=crate::dimension::WORLD_LIMIT as u32;
    (0..crate::chunk::WORLD_HEIGHT).contains(&p.y)&&p.x.unsigned_abs()<=limit&&p.z.unsigned_abs()<=limit
        &&w.is_resident(p)&&crate::block::is_hopper_block(w.get_block(p))
        &&w.chunk(crate::chunk::ChunkPos::from_world(p.x,p.z)).is_some_and(|c|c.edited)
}
#[cfg(feature="qa-common-hopper-oriented-block")]
fn oriented_world_claims(w:&World,tech:Option<&crate::tech::TechState>)->bool{
    use crate::chunk::CHUNK_SIZE;
    for chunk in w.chunks(){
        if !chunk.edited{continue;}
        let (ox,oz)=chunk.pos.origin();
        for (index,&id) in chunk.blocks().iter().enumerate(){
            if !(4190..=4193).contains(&id.0){continue;}
            let x=index%CHUNK_SIZE as usize;let z=index/CHUNK_SIZE as usize%CHUNK_SIZE as usize;let y=index/(CHUNK_SIZE as usize*CHUNK_SIZE as usize);
            let p=IVec3::new(ox+x as i32,y as i32,oz+z as i32);
            if !tech.and_then(|t|t.kinetic.nodes.get(&p)).is_some_and(|n|n.common_hopper.is_some()){return false;}
        }
    }
    true
}
#[cfg(feature="qa-common-hopper-oriented-block")]
pub(super) fn oriented_claims_valid(g:&SaveGame)->bool{
    oriented_world_claims(&g.world,Some(&g.tech))&&g.others.iter().all(|o|oriented_world_claims(&o.world,Some(&o.tech)))
}
#[cfg(feature="qa-common-hopper-oriented-block")]
thread_local!{static INSIDE_HPC:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
#[cfg(feature="qa-common-hopper-oriented-block")]
pub(super) fn decoding_inner()->bool{INSIDE_HPC.with(|c|c.get())}
#[cfg(feature="qa-common-hopper-oriented-block")]
fn decode_inner(data:&[u8])->Result<SaveGame,SaveError>{
    // Only this authenticated envelope can defer oriented claims checking
    // until its native ownership rows are restored. Restore on all paths.
    struct Reset(bool);impl Drop for Reset{fn drop(&mut self){INSIDE_HPC.with(|c|c.set(self.0));}}
    let old=INSIDE_HPC.with(|c|c.replace(true));let _reset=Reset(old);game_from_bytes(data)
}
pub(super) fn wrap(mut bytes:Vec<u8>,world:&World,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    if bytes.is_empty(){return bytes;}
    let items=ItemRegistry::new();let mut rows=Vec::new();let mut dims=[false;3];
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let d=w.dimension.id();if dims[d as usize]{return Vec::new();}dims[d as usize]=true;
        #[cfg(feature="qa-common-hopper-oriented-block")]
        if !oriented_world_claims(w,e.tech){return Vec::new();}
        if let Some(tech)=e.tech{
            for (&p,node) in &tech.kinetic.nodes{
                let Some(slots)=node.common_hopper_slots()else{continue;};
                if rows.len()>=CAP||!resident(w,p)||!node.common_hopper_valid(&items)||!slots.into_iter().all(|s|canonical(s,&items)){return Vec::new();}
                rows.push((d,p,slots));
            }
        }
    }
    if rows.is_empty(){return bytes;}
    rows.sort_unstable_by_key(|(d,p,_)|(*d,p.x,p.y,p.z));
    let Some(inner)=save_version_of(&bytes)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    bytes.truncate(bytes.len()-4);let start=bytes.len();bytes.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for (d,p,slots) in rows{
        bytes.push(d);for n in [p.x,p.y,p.z]{bytes.extend(n.to_le_bytes());}
        for slot in slots.into_iter().skip(1){write_slot(&mut bytes,slot);}
    }
    let len=(bytes.len()-start)as u32;bytes.extend(len.to_le_bytes());bytes.extend(inner.to_le_bytes());bytes.extend(FOOT);
    bytes[4..8].copy_from_slice(&VERSION.to_le_bytes());bytes.extend(crc32(&bytes).to_le_bytes());bytes
}

// H2 is only the private finalized-holder reader. The ordinary HPC path
// retains its existing decode order and ownership checks.
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
pub(in crate::save) fn h2_resident(w:&World,p:IVec3)->bool{resident(w,p)}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
type H2Tail=(u8,IVec3,[Option<ItemStack>;4]);
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
pub(crate) type H2Native=Vec<(u8,[i32;3],u32,[Option<ItemStack>;5])>;
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
thread_local!{static H2_TAILS:std::cell::RefCell<Option<Vec<H2Tail>>>=const{std::cell::RefCell::new(None)};}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
struct H2Stage;
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
impl Drop for H2Stage{fn drop(&mut self){H2_TAILS.with(|v|*v.borrow_mut()=None);}}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
fn h2_parse(data:&[u8])->Result<Vec<H2Tail>,SaveError>{
    let items=ItemRegistry::new();let mut r=Reader{data,at:0};let count=r.u32()? as usize;
    if count==0||count>CAP||data.len()<4+count*(13+40)||data.len()>4+CAP*(13+4*50){return Err(err())}
    let mut prior=None;let mut rows=Vec::with_capacity(count);
    for _ in 0..count{
        let d=r.u8()?;if Dimension::from_id(d).is_none(){return Err(err())}
        let p=r.ivec3(0)?;let key=(d,p.x,p.y,p.z);if prior.is_some_and(|k|k>=key){return Err(err())}prior=Some(key);
        let mut tail=[None;4];for s in &mut tail{
            let at=r.at;*s=r.slot(5)?;if !canonical(*s,&items){return Err(err())}
            let mut b=Vec::with_capacity(50);write_slot(&mut b,*s);if r.data[at..r.at]!=b{return Err(err())}
        }
        rows.push((d,p,tail));
    }
    if r.at!=data.len(){return Err(err())}Ok(rows)
}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
fn h2_stage(data:&[u8])->Result<H2Stage,SaveError>{
    if !crate::save::normal_egg_profile::finalized::h2_expected_tail()||H2_TAILS.with(|v|v.borrow().is_some()){return Err(err())}
    let rows=h2_parse(data)?;H2_TAILS.with(|v|*v.borrow_mut()=Some(rows));Ok(H2Stage)
}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
pub(in crate::save) fn h2_projection(g:&SaveGame)->Result<Option<Vec<crate::tech::TechState>>,SaveError>{
    let pending=H2_TAILS.with(|v|v.borrow().clone());let Some(rows)=pending else{return Ok(None)};
    if !crate::save::normal_egg_profile::finalized::h2_expected_tail(){return Err(err())}
    let worlds:Vec<_>=std::iter::once(&g.world).chain(g.others.iter().map(|o|&o.world)).collect();
    let mut tech:Vec<_>=std::iter::once(&g.tech).chain(g.others.iter().map(|o|&o.tech)).cloned().collect();
    if worlds.len()!=tech.len()||tech.iter().any(|t|t.kinetic.nodes.values().any(|n|n.common_hopper.is_some())){return Err(err())}
    let items=ItemRegistry::new();
    for (d,p,tail) in rows {
        let i=worlds.iter().position(|w|w.dimension.id()==d).ok_or_else(err)?;
        if !resident(worlds[i],p){return Err(err())}
        let node=tech[i].kinetic.nodes.get_mut(&p).ok_or_else(err)?;
        if !node.claim_common_hopper(&items){return Err(err())}
        // Slot0 and cooldown are owned by the unchanged numeric decoder.
        let slot0=node.hopper_buffer;let cooldown=node.hopper_cooldown;
        let [a,b,c,d]=tail;
        if !node.replace_common_hopper_slots([slot0,a,b,c,d],&items)||!node.common_hopper_valid(&items)
            ||node.hopper_buffer!=slot0||node.hopper_cooldown!=cooldown{return Err(err())}
    }
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if worlds.iter().zip(&tech).any(|(w,t)|!oriented_world_claims(w,Some(t))){return Err(err())}
    Ok(Some(tech))
}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
pub(in crate::save) fn h2_snapshot<'a>(dims:impl IntoIterator<Item=(&'a World,&'a crate::tech::TechState)>)->Result<H2Native,SaveError>{
    let mut out=vec![];let mut seen=[false;3];let items=ItemRegistry::new();
    for (w,t) in dims{let d=w.dimension.id();if seen[d as usize]{return Err(err())}seen[d as usize]=true;
        for (&p,n) in &t.kinetic.nodes{
            let Some(slots)=n.common_hopper_slots()else{continue};
            if out.len()>=CAP||!resident(w,p)||!n.common_hopper_valid(&items)||!slots.into_iter().all(|s|canonical(s,&items)){return Err(err())}
            out.push((d,[p.x,p.y,p.z],n.hopper_cooldown,slots));
        }
    }
    out.sort_unstable_by_key(|r|(r.0,r.1));Ok(out)
}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
pub(in crate::save) fn h2_loaded_snapshot(g:&SaveGame)->Result<H2Native,SaveError>{
    h2_snapshot(std::iter::once((&g.world,&g.tech)).chain(g.others.iter().map(|d|(&d.world,&d.tech))))
}

pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if bytes.len()<8+4+13+40+12+4||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if inner==VERSION||!supported_disk_version(inner)||n>CAP*(13+4*50)+4{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
    let h2_stage=if crate::save::normal_egg_profile::finalized::h2_expected_tail(){Some(h2_stage(&bytes[start..f])?)}else{None};
    #[cfg(not(feature="qa-common-hopper-oriented-block"))]
    let mut game=game_from_bytes(&base)?;
    #[cfg(feature="qa-common-hopper-oriented-block")]
    let mut game=decode_inner(&base)?;
    #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
    let h2_expected=if h2_stage.is_some(){
        let tech=h2_projection(&game)?.ok_or_else(err)?;
        let worlds=std::iter::once(&game.world).chain(game.others.iter().map(|o|&o.world));
        Some(h2_snapshot(worlds.zip(&tech))?)
    }else{None};
    #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
    drop(h2_stage);
    let items=ItemRegistry::new();
    if std::iter::once(&game.tech).chain(game.others.iter().map(|o|&o.tech))
        .any(|t|t.kinetic.nodes.values().any(|n|n.common_hopper.is_some())){return Err(err());}
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()? as usize;
    if count==0||count>CAP||n<4+count*(13+40){return Err(err());}
    let mut prior=None;
    for _ in 0..count{
        let d=r.u8()?;let p=r.ivec3(0)?;let key=(d,p.x,p.y,p.z);if prior.is_some_and(|k|k>=key){return Err(err());}prior=Some(key);
        let dim=Dimension::from_id(d).ok_or_else(err)?;
        let (world,tech)=if game.world.dimension==dim{(&game.world,&mut game.tech)}else{
            let o=game.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?;(&o.world,&mut o.tech)};
        if !resident(world,p){return Err(err());}
        let node=tech.kinetic.nodes.get_mut(&p).ok_or_else(err)?;
        if !node.claim_common_hopper(&items){return Err(err());}
        let mut slots=node.common_hopper_slots().unwrap();
        for slot in slots.iter_mut().skip(1){
            let from=r.at;*slot=r.slot(5)?;if !canonical(*slot,&items){return Err(err());}
            let mut encoded=Vec::with_capacity(50);write_slot(&mut encoded,*slot);if r.data[from..r.at]!=encoded{return Err(err());}
        }
        if !node.replace_common_hopper_slots(slots,&items)||!node.common_hopper_valid(&items){return Err(err());}
    }
    if r.at!=r.data.len(){return Err(err());}
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if !oriented_claims_valid(&game){return Err(err());}
    #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
    if let Some(expected)=h2_expected{if h2_loaded_snapshot(&game)?!=expected{return Err(err())}}
    game.versao=VERSION;Ok(game)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::{ItemName,ITEM_SEEDS,ITEM_STONE,ITEM_IRON_PICKAXE,ITEM_BONE_MEAL},tech::TechState};
    #[test]
    fn common_hopper_native_archive_five_slots_two_dimensions(){
        let items=ItemRegistry::new();let p=IVec3::new(-33,169,18);let q=p+IVec3::new(1,0,0);
        let mut w=World::new(73);let mut n=World::new_dimension(73,Dimension::Infernal);
        w.set_block_quiet(p,HOPPER);w.set_block_quiet(q,HOPPER);n.set_block_quiet(p,HOPPER);
        let mut a=TechState::new();let mut b=TechState::new();a.ensure_kinetic(p);a.ensure_kinetic(q);b.ensure_kinetic(p);
        let named=ItemStack{name:ItemName::new("Sementes"),..ItemStack::new(&items,ITEM_SEEDS,7)};
        let pick=ItemStack{durability:Some(22),..ItemStack::new(&items,ITEM_IRON_PICKAXE,1)};
        let slots=[Some(ItemStack::new(&items,ITEM_STONE,2)),None,Some(named),Some(pick),Some(ItemStack::new(&items,ITEM_BONE_MEAL,13))];
        let configure=|t:&mut TechState,pos,s|{
            let node=t.kinetic.nodes.get_mut(&pos).unwrap();assert!(node.claim_common_hopper(&items));assert!(node.replace_common_hopper_slots(s,&items));node.hopper_cooldown=6;
        };
        configure(&mut a,p,slots);configure(&mut a,q,[None;5]);configure(&mut b,p,[None,Some(named),None,None,Some(pick)]);
        let (f,c,t,e,v)=(Default::default(),Default::default(),Default::default(),Default::default(),Default::default());
        let ea=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&v,tech:Some(&a),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let eb=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&v,tech:Some(&b),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let bytes=game_to_bytes_dimensions(73,&w,None,&ea,&[(&n,&eb)]);assert_eq!(save_version_of(&bytes),Some(VERSION));
        let loaded=game_from_bytes(&bytes).unwrap();assert_eq!(loaded.tech.kinetic.nodes[&p].common_hopper_slots(),Some(slots));
        assert_eq!(loaded.tech.kinetic.nodes[&q].common_hopper_slots(),Some([None;5]));
        assert_eq!(loaded.tech.kinetic.nodes[&p].hopper_cooldown,6);
        let other=loaded.others.iter().find(|o|o.dimension==Dimension::Infernal).unwrap();
        assert_eq!(other.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None,Some(named),None,None,Some(pick)]));
        let mut corrupt=bytes.clone();let end=corrupt.len()-4;let f=end-12;
        let len=u32::from_le_bytes(corrupt[f..f+4].try_into().unwrap())as usize;let at=f-len+4;corrupt[at]=99;
        let crc=crc32(&corrupt[..end]);corrupt[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&corrupt).is_err());
        if let Some(out)=std::env::var_os("TECHCRAFT_COMMON_HOPPER_OUT"){std::fs::write(out,&bytes).unwrap();}
        println!("COMMON_HOPPER_HPC1_OK slots=5 dimensions=2 empty_owner=1 cooldown=6 named=1 durable=1 wrong_dimension_refused=1");
    }
}

#[cfg(all(test,feature="qa-common-hopper-oriented-block"))]
#[test]
fn common_hopper_oriented_block_native_archive_and_orphan_refusal(){
    use crate::{common_hopper::HopperFacing,block::oriented_hopper,tech::TechState,item::ITEM_SEEDS};
    let items=ItemRegistry::new();let mut w=World::new(73);let mut n=World::new_dimension(73,Dimension::Infernal);
    let p=IVec3::new(-33,169,18);let positions=[p,p+IVec3::new(1,0,0),p+IVec3::new(2,0,0),p+IVec3::new(3,0,0)];
    let faces=[HopperFacing::North,HopperFacing::South,HopperFacing::East,HopperFacing::West];
    let mut tech=TechState::new();let mut nether=TechState::new();
    for (at,face) in positions.into_iter().zip(faces){w.set_block_quiet(at,oriented_hopper(face));tech.ensure_kinetic(at);let node=tech.kinetic.nodes.get_mut(&at).unwrap();assert!(node.claim_common_hopper(&items));node.hopper_cooldown=6;node.replace_common_hopper_slots([None,None,None,None,Some(ItemStack::new(&items,ITEM_SEEDS,9))],&items);}
    n.set_block_quiet(p,oriented_hopper(HopperFacing::West));nether.ensure_kinetic(p);assert!(nether.kinetic.nodes.get_mut(&p).unwrap().claim_common_hopper(&items));
    let(f,c,t,e,v)=(Default::default(),Default::default(),Default::default(),Default::default(),Default::default());
    let extras=|tech|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&v,tech:Some(tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let a=extras(&tech);let b=extras(&nether);let bytes=game_to_bytes_dimensions(73,&w,None,&a,&[(&n,&b)]);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();for(at,face)in positions.into_iter().zip(faces){assert_eq!(g.world.get_block(at),oriented_hopper(face));let node=&g.tech.kinetic.nodes[&at];assert_eq!(node.hopper_cooldown,6);assert_eq!(node.common_hopper_slots().unwrap()[4],Some(ItemStack::new(&items,ITEM_SEEDS,9)));}
    let other=g.others.iter().find(|o|o.dimension==Dimension::Infernal).unwrap();assert_eq!(other.world.get_block(p),oriented_hopper(HopperFacing::West));assert_eq!(other.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));
    // A valid-CRC stripped inner archive is refused instead of silently
    // replacing a directional block's five native slots with a legacy slot.
    let end=bytes.len()-4;let foot=end-12;let n=u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;let start=foot-n;
    let mut naked=bytes[..start].to_vec();naked[4..8].copy_from_slice(&bytes[foot+4..foot+8]);naked.extend(crc32(&naked).to_le_bytes());
    assert!(game_from_bytes(&naked).is_err());
    if let Some(path)=std::env::var_os("TECHCRAFT_HPC_ORIENTED_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    let orphan=p+IVec3::new(0,0,2);w.set_block_quiet(orphan,oriented_hopper(HopperFacing::East));assert!(game_to_bytes_dimensions(73,&w,None,&a,&[(&other.world,&b)]).is_empty());
    println!("COMMON_HOPPER_ORIENTED_HPC_OK stored=5 dimensions=2 naked_refused=1 orphan_write_refused=1");
}

#[cfg(all(test,not(feature="qa-common-hopper-oriented-block")))]
#[test]
fn common_hopper_oriented_old_hpc_reader_refusal(){
    if let Some(path)=std::env::var_os("TECHCRAFT_HPC_ORIENTED_WITNESS"){
        let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(VERSION));assert!(game_from_bytes(&bytes).is_err());
        println!("COMMON_HOPPER_ORIENTED_OLD_HPC_REFUSED prior_native_reader=1");
    }
}

#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
pub(in crate::save) mod h3_audit {
    //! Detached diagnostic only. Never called by ordinary HPC/open.
    use super::*;
    use crate::{drops::DroppedItem,item::{ITEM_STONE,ITEM_SEEDS,ITEM_IRON_PICKAXE,ItemName}};
    use std::{cell::Cell,path::PathBuf};
    pub(in crate::save) const POS:IVec3=IVec3::new(-33,169,18);
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub(in crate::save) enum Refusal{Malformed,PrivateEnvelope,UnsupportedEggTail}
    pub(in crate::save) struct Native {
        pub(in crate::save) bytes:Vec<u8>,
        pub(in crate::save) ground:Vec<u8>,
        pub(in crate::save) slots:[Option<ItemStack>;5],
    }
    pub(in crate::save) fn archive<'a>(raw:&'a [u8],version:u32,foot:&[u8;4],min:usize,max:usize)->Result<(Vec<u8>,&'a [u8]),Refusal>{
        if raw.len()<8+16+min||save_version_of(raw)!=Some(version){return Err(Refusal::Malformed)}
        let end=raw.len()-4;if crc32(&raw[..end]).to_le_bytes()!=raw[end..]{return Err(Refusal::Malformed)}
        let f=end-12;if &raw[f+8..end]!=foot{return Err(Refusal::Malformed)}
        let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(raw[f+4..f+8].try_into().unwrap());
        if !(min..=max).contains(&n)||inner==version||!supported_disk_version(inner){return Err(Refusal::Malformed)}
        let start=f.checked_sub(n).filter(|&x|x>=8).ok_or(Refusal::Malformed)?;
        let mut b=raw[..start].to_vec();b[4..8].copy_from_slice(&inner.to_le_bytes());b.extend(crc32(&b).to_le_bytes());
        Ok((b,&raw[start..f]))
    }
    pub(in crate::save) fn envelope(base:&[u8],version:u32,foot:&[u8;4],payload:&[u8])->Vec<u8>{
        let inner=save_version_of(base).unwrap();let mut out=base[..base.len()-4].to_vec();
        out[4..8].copy_from_slice(&version.to_le_bytes());out.extend(payload);out.extend((payload.len()as u32).to_le_bytes());
        out.extend(inner.to_le_bytes());out.extend(foot);let c=crc32(&out);out.extend(c.to_le_bytes());out
    }
    pub(in crate::save) struct Chain{
        pub(in crate::save) numeric:Vec<u8>,
        pub(in crate::save) hpc:Vec<u8>,
        pub(in crate::save) clock:Option<Vec<u8>>,
        pub(in crate::save) occupation:Option<Vec<u8>>,
    }
    pub(in crate::save) fn chain(raw:&[u8])->Result<Chain,Refusal>{
        // Deliberately only authenticated HPC1 and known native outer order.
        // No support for private/unknown chains in this unowned diagnostic.
        let mut data=raw.to_vec();let mut occupation=None;let mut clock=None;
        if save_version_of(&data)==Some(occupation_profile::VERSION){
            let (b,p)=archive(&data,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16)?;
            if save_version_of(&b)!=Some(native_clock_profile::VERSION){return Err(Refusal::Malformed)}
            occupation=Some(p.to_vec());data=b;
        }
        if save_version_of(&data)==Some(native_clock_profile::VERSION){
            let (b,p)=archive(&data,native_clock_profile::VERSION,b"NWCF",21,21)?;
            clock=Some(p.to_vec());data=b;
        }
        if save_version_of(&data)!=Some(VERSION){return Err(Refusal::PrivateEnvelope)}
        let (numeric,p)=archive(&data,VERSION,FOOT,4+13+40,4+CAP*(13+4*50))?;
        let v=save_version_of(&numeric).ok_or(Refusal::Malformed)?;
        if !native_save_version(v)&&v!=SAVE_VERSION_NEW_MOBS{return Err(Refusal::Malformed)}
        Ok(Chain{numeric,hpc:p.to_vec(),clock,occupation})
    }
    pub(in crate::save) fn preflight(raw:&[u8])->Result<(),Refusal>{
        let c=chain(raw)?;
        let rows=h2_parse(&c.hpc).map_err(|_|Refusal::Malformed)?;
        let limit=crate::dimension::WORLD_LIMIT as u32;
        for (_,p,tail) in rows{
            if p.x.unsigned_abs()>limit||p.z.unsigned_abs()>limit||!(0..crate::chunk::WORLD_HEIGHT).contains(&p.y){return Err(Refusal::Malformed)}
            if tail.into_iter().flatten().any(|s|crate::spawn_egg::catalog_by_item(s.item).is_some()){
                return Err(Refusal::UnsupportedEggTail)
            }
        }
        // This only says native tail bytes have no selected egg. Native
        // numeric decoder still owns slot0, block, owner and every other guard.
        Ok(())
    }
    pub(in crate::save) fn checked_read(raw:&[u8],calls:&Cell<u8>)->Result<Result<SaveGame,SaveError>,Refusal>{
        preflight(raw)?;
        calls.set(calls.get()+1);
        Ok(game_from_bytes(raw))
    }
    pub(in crate::save) fn unique(hay:&[u8],needle:&[u8])->Option<usize>{
        if needle.is_empty(){return None}
        let mut hits=hay.windows(needle.len()).enumerate().filter_map(|(i,s)|(s==needle).then_some(i));
        let at=hits.next()?;if hits.next().is_some(){None}else{Some(at)}
    }
    pub(in crate::save) fn native_author(seed:u64,slots:[Option<ItemStack>;5],
        time:Option<(crate::native_world_clock::Clock,crate::slime_population::EngineOccupation)>,
        marked:Option<(&[crate::farm_save::FarmRecord],u128,&[u8])>)->Native {
        // Detached authored native state, no App, inventory grant or user save.
        // The non-egg ground record is a genuine serializer section boundary.
        let items=ItemRegistry::new();let mut w=World::new(seed);
        let nether=World::new_dimension(seed,Dimension::Infernal);let end=World::new_dimension(seed,Dimension::Final);
        w.set_block_quiet(POS,HOPPER);assert!(resident(&w,POS));
        let mut tech=TechState::new();tech.ensure_kinetic(POS);
        let node=tech.kinetic.nodes.get_mut(&POS).unwrap();
        assert!(node.claim_common_hopper(&items));assert!(node.replace_common_hopper_slots(slots,&items));node.hopper_cooldown=6;
        let stone=DroppedItem::new(ItemStack::new(&items,ITEM_STONE,7),Vec3::new(-32.25,170.5,18.75),Vec3::ZERO);
        w.set_drop_records(&[stone],&items).unwrap();
        if let Some((clock,occupation))=time{w.native_clock=Some(clock);w.engine_occupation=Some(occupation);}
        if let Some((rows,instance,raw))=marked{
            // Authenticate only the actual captured FAR8 in its exact private owner.
            // The native writer below must execute after this scope is dropped.
            { let _scope=crate::save::normal_egg_profile::finalized::begin_hopper_scope(instance).unwrap();
              w.set_finalized_cow_farm_schema(rows,instance).unwrap();
              assert_eq!(w.farm_archive(),raw); }
            assert_eq!(crate::save::normal_egg_profile::finalized::scope_instance(),None);
        }else{assert!(w.farm_archive().is_empty());}
        let (f,c,t,e,v)=(Default::default(),Default::default(),Default::default(),Default::default(),Default::default());
        let empty=TechState::new();
        let extras=|tech|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&v,tech:Some(tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let a=extras(&tech);let b=extras(&empty);let other=[(&nether,&b),(&end,&b)];
        let eye=Vec3::new(-30.5,171.,18.5);
        let p=PlayerSave::new(eye,0.,0.,eye,SurvivalState::new());
        let mut ground=Vec::new();
        write_ground_archives(&mut ground,DROP_ARCHIVES,&w,&other,World::drop_records,write_drop);
        assert!(!ground.is_empty());
        let bytes=game_to_bytes_dimensions(seed,&w,Some(&p),&a,&other);
        Native{bytes,ground,slots}
    }
    pub(in crate::save) fn plain_egg(n:u8)->ItemStack{ItemStack::new(&ItemRegistry::new(),crate::spawn_egg::COW,n)}
    pub(in crate::save) fn verify_anchorless(n:&Native)->SaveGame{
        assert!(!n.bytes.is_empty());let c=chain(&n.bytes).unwrap();
        assert!(unique(&c.numeric,&n.ground).is_some());
        let g=game_from_bytes(&n.bytes).unwrap();
        let slots=g.tech.kinetic.nodes[&POS].common_hopper_slots().unwrap();
        assert_eq!(slots,n.slots);assert_eq!(g.tech.kinetic.nodes[&POS].hopper_cooldown,6);
        assert!(!spawn_egg_profile::has_claims(&g));
        assert_eq!(g.tech.kinetic.nodes.len(),1);
        assert!(g.tech.machines.is_empty()&&g.tech.conduits.is_empty()&&g.tech.digital.drives.is_empty()&&g.tech.digital.interfaces.is_empty()&&g.tech.digital.cpus.is_empty());
        assert!(g.chests.is_empty()&&g.furnaces.is_empty()&&g.enchanting.is_empty()&&g.anvils.is_empty()&&g.brewing.is_empty());
        assert!(g.others.iter().all(|o|o.tech.kinetic.nodes.is_empty()&&o.chests.is_empty()&&o.world.drop_records().is_empty()));
        let p=g.player.as_ref().unwrap();assert!(p.survival.inventory.slots.iter().all(Option::is_none)&&p.survival.offhand().is_none());
        assert!(g.world.farm_archive().is_empty()&&g.others.iter().all(|o|o.world.farm_archive().is_empty()));
        assert_eq!(g.world.drop_records().len(),1);
        assert_eq!(g.world.drop_records()[0].stack.item,ITEM_STONE);
        let stripped=game_from_bytes(&c.numeric).unwrap();
        assert!(!spawn_egg_profile::has_claims(&stripped));
        assert!(stripped.world.farm_archive().is_empty());
        assert!(stripped.tech.kinetic.nodes[&POS].hopper_buffer.is_none());
        assert!(stripped.tech.kinetic.nodes[&POS].common_hopper_slots().is_none());
        assert!(stripped.player.as_ref().unwrap().survival.inventory.slots.iter().all(Option::is_none));
        g
    }
    pub(in crate::save) fn export(name:&str,b:&[u8]){
        let root=PathBuf::from(std::env::var_os("TC_NORMAL_EGG_ALL_HOPPER_AUDIT_EXPORT").expect("scratch export"));
        std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join(name),b).unwrap();
    }
    #[test]
    fn normal_egg_all_hopper_anchorless_audit(){
        if std::env::var_os("TC_NORMAL_EGG_ALL_HOPPER_AUDIT_EXPORT").is_none(){return}
        let items=ItemRegistry::new();assert!(items.get(crate::spawn_egg::COW).is_some());assert!(safe_stack(plain_egg(1),&items));
        for slot in 1..5{
            let mut slots=[None;5];slots[slot]=Some(plain_egg(1));
            let n=native_author(73,slots,None,None);
            assert_eq!(save_version_of(&n.bytes),Some(VERSION));
            let _=verify_anchorless(&n);
            let calls=Cell::new(0);assert!(matches!(checked_read(&n.bytes,&calls),Err(Refusal::UnsupportedEggTail)));assert_eq!(calls.get(),0);
            export(&format!("anchorless-tail{slot}.dvxl"),&n.bytes);
            println!("NORMAL_EGG_ALL_HOPPER_ANCHORLESS_OBSERVED slot={slot} legacy_native_read=1 numeric_visible_egg=0 private_preflight_refused_before_decode=1 no_ownership_claim=1");
        }
        let slots=[None,None,None,None,Some(plain_egg(64))];let n=native_author(73,slots,None,None);
        let _=verify_anchorless(&n);assert_eq!(preflight(&n.bytes),Err(Refusal::UnsupportedEggTail));
        export("anchorless-all64.dvxl",&n.bytes);
        let slots=[None,None,None,Some(plain_egg(1)),Some(plain_egg(64))];let n=native_author(73,slots,None,None);
        let _=verify_anchorless(&n);assert_eq!(preflight(&n.bytes),Err(Refusal::UnsupportedEggTail));
        export("anchorless-all65.dvxl",&n.bytes);
        let slot0=native_author(73,[Some(plain_egg(1)),None,None,None,None],None,None);assert!(slot0.bytes.is_empty());
        let slot0_signed=native_author(crate::save::spawn_egg_profile::SEED,[Some(plain_egg(1)),None,None,None,None],None,None);
        assert_eq!(save_version_of(&slot0_signed.bytes),Some(crate::save::spawn_egg_profile::VERSION));
        let (stripped,_)=archive(&slot0_signed.bytes,crate::save::spawn_egg_profile::VERSION,b"SEGF",1,2*1024*1024).unwrap();
        assert!(game_from_bytes(&slot0_signed.bytes).is_ok());assert!(preflight(&stripped).is_ok());
        let calls=Cell::new(0);assert!(checked_read(&stripped,&calls).unwrap().is_err());assert_eq!(calls.get(),1);
        export("slot0-stripped.dvxl",&stripped);
        let named=ItemStack{name:ItemName::new("Sementes"),..ItemStack::new(&items,ITEM_SEEDS,7)};
        let pick=ItemStack{durability:Some(22),..ItemStack::new(&items,ITEM_IRON_PICKAXE,1)};
        let slots=[None,Some(named),None,Some(pick),None];let n=native_author(73,slots,None,None);
        let g=verify_anchorless(&n);let calls=Cell::new(0);let read=checked_read(&n.bytes,&calls).unwrap().unwrap();
        assert_eq!(calls.get(),1);assert_eq!(read.tech.kinetic.nodes[&POS].common_hopper_slots(),g.tech.kinetic.nodes[&POS].common_hopper_slots());
        assert_eq!(native_author(73,slots,None,None).bytes,n.bytes);export("ordinary-non-egg-native.dvxl",&n.bytes);
        // Actual malformed native payload with valid outer CRC: duplicate
        // count/trailing bytes and invalid CRC must fail before decoder too.
        let mut bad=n.bytes.clone();let end=bad.len()-1;bad[end]^=1;
        let calls=Cell::new(0);assert!(checked_read(&bad,&calls).is_err());assert_eq!(calls.get(),0);
        let c=chain(&n.bytes).unwrap();let mut count=c.hpc.clone();count[..4].copy_from_slice(&0u32.to_le_bytes());
        let mut trailing=c.hpc.clone();trailing.push(0);
        let mut dim=c.hpc.clone();dim[4]=99;
        for payload in [count,trailing,dim]{
            let malformed=envelope(&c.numeric,VERSION,FOOT,&payload);
            assert!(matches!(checked_read(&malformed,&calls),Err(Refusal::Malformed)));assert_eq!(calls.get(),0);
            assert!(game_from_bytes(&malformed).is_err());
        }
        println!("NORMAL_EGG_ALL_HOPPER_NATIVE_CONTROLS_OK all64_all65_anchorless=1 slot0_ordinary_writer_refused=1 slot0_signed_stripped_native_refused=1 ordinary_non_egg_named_durable_exact=1 malformed_crc_predecode=1 native_count_trailing_dim_predecode=3");
    }
}
