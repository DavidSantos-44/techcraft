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
        &&w.is_resident(p)&&w.get_block(p)==HOPPER
        &&w.chunk(crate::chunk::ChunkPos::from_world(p.x,p.z)).is_some_and(|c|c.edited)
}
pub(super) fn wrap(mut bytes:Vec<u8>,world:&World,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    if bytes.is_empty(){return bytes;}
    let items=ItemRegistry::new();let mut rows=Vec::new();let mut dims=[false;3];
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let d=w.dimension.id();if dims[d as usize]{return Vec::new();}dims[d as usize]=true;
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
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if bytes.len()<8+4+13+40+12+4||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if inner==VERSION||!supported_disk_version(inner)||n>CAP*(13+4*50)+4{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    let mut game=game_from_bytes(&base)?;let items=ItemRegistry::new();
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
    if r.at!=r.data.len(){return Err(err());}game.versao=VERSION;Ok(game)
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
