//! STW2 V117 lab transport: component lives in ItemStack during every move.
//! The wire records carry explicit addresses only when saving projected data.
//! No App/global dispatch; STW1 and all older DVXL formats are not reinterpreted.
use super::{crc32,game_from_bytes,game_to_bytes,save_version_of,SaveError,SaveGame,PlayerSave};
use crate::{item::{ItemStack,ItemRegistry,ItemName,INVENTORY_SLOTS,ITEM_NAME_BYTES},
    suspicious_stew_stack::StewStack,suspicious_stew_core::{StewSpec,StewEffect},
    suspicious_stew_real_stack as real,storage::{ChestState,CHEST_SLOTS},
    drops::{DroppedItem,ground_state_valid},world::World,math::Vec3};
pub const VERSION:u32=117;
const MAGIC:&[u8;4]=b"STW2";
const PREFIX:usize=18;
const MAX_INNER:usize=16*1024*1024;
const MAX_DROPS:usize=64;
const MAX_RECORDS:usize=INVENTORY_SLOTS+1+1+CHEST_SLOTS+MAX_DROPS;

#[derive(Clone,Debug,Default,PartialEq)]
pub struct Carriers {
    pub cursor:Option<ItemStack>,
    pub chest:ChestState,
    pub drops:Vec<DroppedItem>,
}
pub struct Opened{pub inner:Vec<u8>,pub game:SaveGame,pub carriers:Carriers}

fn code(e:StewEffect)->u8{match e{
    StewEffect::Saturation=>0,StewEffect::NightVision=>1,StewEffect::FireResistance=>2,StewEffect::Blindness=>3,
    StewEffect::Weakness=>4,StewEffect::Regeneration=>5,StewEffect::Leaping=>6,StewEffect::Poison=>7,StewEffect::Wither=>8
}}
fn effect(code:u8)->Option<StewEffect>{Some(match code{
    0=>StewEffect::Saturation,1=>StewEffect::NightVision,2=>StewEffect::FireResistance,3=>StewEffect::Blindness,
    4=>StewEffect::Weakness,5=>StewEffect::Regeneration,6=>StewEffect::Leaping,7=>StewEffect::Poison,8=>StewEffect::Wither,
    _=>return None,
})}
fn unsupported_player(p:&PlayerSave)->bool{
    p.survival.armor.iter().flatten().any(|s|real::involves(*s))
        ||p.survival.ender_storage().is_some_and(|chest|chest.slots.iter().flatten().any(|s|real::involves(*s)))
}
fn put(records:&mut Vec<u8>,tag:u8,index:u8,stack:ItemStack,registry:&ItemRegistry)->Result<(),SaveError>{
    if !real::valid(stack,registry){return Err(SaveError::CorruptChunk);}
    let spec=stack.stew_payload.unwrap().spec();
    records.extend_from_slice(&[tag,index,code(spec.kind)]);
    records.extend_from_slice(&spec.ticks.to_le_bytes());
    let name=stack.name.as_ref().map(ItemName::as_str).unwrap_or("");
    records.push(name.len() as u8);records.extend_from_slice(name.as_bytes());Ok(())
}
/// Explicitly creates a scratch empty world from seed; not an arbitrary
/// world save, so no unenumerated block/machine/structure carriers can leak.
pub fn seal(seed:u64,player:&PlayerSave,carriers:&Carriers,unsupported:&[Option<ItemStack>])->Result<Vec<u8>,SaveError>{
    if player.survival.inventory.selected>=9||unsupported.iter().any(Option::is_some)||unsupported_player(player)||carriers.drops.len()>MAX_DROPS{return Err(SaveError::CorruptChunk);}
    let registry=ItemRegistry::suspicious_stew_qa_registry();
    let normal=ItemRegistry::new();
    let mut player=player.clone();let mut records=Vec::new();let mut count=0u16;
    for (index,slot) in player.survival.inventory.slots.iter_mut().enumerate(){
        if let Some(s)=*slot{
            if real::involves(s){put(&mut records,0,index as u8,s,&registry)?;*slot=None;count+=1;}
        }
    }
    if let Some(s)=player.survival.offhand(){
        if real::involves(s){
            put(&mut records,1,0,s,&registry)?;
            player.survival.set_offhand(None,&normal).map_err(|_|SaveError::CorruptChunk)?;count+=1;
        }
    }
    // The standalone cursor/chest/drop containers are explicit QA-only
    // carriers. Ordinary external things are not silently projected away.
    if let Some(s)=carriers.cursor{put(&mut records,2,0,s,&registry)?;count+=1;}
    for (index,slot) in carriers.chest.slots.iter().enumerate(){
        if let Some(s)=*slot{put(&mut records,3,index as u8,s,&registry)?;count+=1;}
    }
    for (index,drop) in carriers.drops.iter().enumerate(){
        if !ground_state_valid(drop.pos,drop.vel,drop.age,drop.pickup_delay){return Err(SaveError::CorruptChunk);}
        put(&mut records,4,index as u8,drop.stack,&registry)?;
        for f in [drop.pos.x,drop.pos.y,drop.pos.z,drop.vel.x,drop.vel.y,drop.vel.z,drop.age,drop.pickup_delay]{
            records.extend_from_slice(&f.to_le_bytes());
        }
        count+=1;
    }
    let inner=game_to_bytes(&World::new(seed),Some(&player),&Default::default());
    if inner.len()>MAX_INNER{return Err(SaveError::CorruptChunk);}
    if count==0{return Ok(inner);}
    let mut out=Vec::with_capacity(PREFIX+inner.len()+records.len()+4);
    out.extend_from_slice(b"DVXL");out.extend_from_slice(&VERSION.to_le_bytes());out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(inner.len() as u32).to_le_bytes());out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&inner);out.extend_from_slice(&records);
    let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());Ok(out)
}

fn canonical_inner(inner:&[u8],g:&SaveGame)->bool{
    g.player.as_ref().is_some_and(|p|!unsupported_player(p)
        &&p.survival.inventory.slots.iter().flatten().all(|s|!real::involves(*s))
        &&!p.survival.offhand().is_some_and(real::involves)
        &&g.world.chunk_count()==0&&g.world.item_frames().is_empty()&&g.world.drop_records().is_empty()
        &&g.others.iter().all(|d|d.world.chunk_count()==0&&d.world.item_frames().is_empty()&&d.world.drop_records().is_empty())
        &&game_to_bytes(&g.world,Some(p),&Default::default())==inner)
}
pub fn open(bytes:&[u8])->Result<Opened,SaveError>{
    if save_version_of(bytes)!=Some(VERSION){
        if bytes.len()>MAX_INNER{return Err(SaveError::CorruptChunk);}
        return Ok(Opened{inner:bytes.to_vec(),game:game_from_bytes(bytes)?,carriers:Carriers::default()});
    }
    if bytes.len()<PREFIX+4||bytes.len()>PREFIX+MAX_INNER+MAX_RECORDS*(6+ITEM_NAME_BYTES+32)+4{return Err(SaveError::CorruptChunk);}
    let (body,tail)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(tail.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    if &body[8..12]!=MAGIC{return Err(SaveError::CorruptChunk);}
    let len=u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    let count=u16::from_le_bytes(body[16..18].try_into().unwrap()) as usize;
    if len>MAX_INNER||count==0||count>MAX_RECORDS{return Err(SaveError::CorruptChunk);}
    let end=PREFIX.checked_add(len).filter(|&e|e<=body.len()).ok_or(SaveError::CorruptChunk)?;
    let inner=body[PREFIX..end].to_vec();let mut game=game_from_bytes(&inner)?;
    if !canonical_inner(&inner,&game){return Err(SaveError::CorruptChunk);}
    let player=game.player.as_mut().ok_or(SaveError::CorruptChunk)?;
    let mut carriers=Carriers::default();let mut offset=end;let mut prev=None;
    let registry=ItemRegistry::suspicious_stew_qa_registry();
    for _ in 0..count{
        let header=body.get(offset..offset+6).ok_or(SaveError::CorruptChunk)?;
        let (tag,index)=(header[0],header[1] as usize);
        let order=(tag,index);
        if prev.is_some_and(|p|p>=order){return Err(SaveError::CorruptChunk);}
        prev=Some(order);
        let spec=StewSpec{kind:effect(header[2]).ok_or(SaveError::CorruptChunk)?,ticks:u16::from_le_bytes(header[3..5].try_into().unwrap())};
        let len=header[5] as usize;offset+=6;
        if len>ITEM_NAME_BYTES{return Err(SaveError::CorruptChunk);}
        let raw=body.get(offset..offset+len).ok_or(SaveError::CorruptChunk)?;offset+=len;
        let name=if raw.is_empty(){None}else{
            let text=std::str::from_utf8(raw).map_err(|_|SaveError::CorruptChunk)?;
            Some(ItemName::new(text).filter(|n|n.as_str()==text).ok_or(SaveError::CorruptChunk)?)
        };
        let stack=StewStack::from_spec(spec,name,&registry).ok_or(SaveError::CorruptChunk)?.into_item();
        if !real::valid(stack,&registry){return Err(SaveError::CorruptChunk);}
        match tag{
            0 if index<INVENTORY_SLOTS&&player.survival.inventory.slots[index].is_none()=>player.survival.inventory.slots[index]=Some(stack),
            1 if index==0&&player.survival.offhand().is_none()=>player.survival.set_offhand(Some(stack),&registry).map_err(|_|SaveError::CorruptChunk)?,
            2 if index==0&&carriers.cursor.is_none()=>carriers.cursor=Some(stack),
            3 if index<CHEST_SLOTS&&carriers.chest.slots[index].is_none()=>carriers.chest.slots[index]=Some(stack),
            4 if index==carriers.drops.len()&&index<MAX_DROPS=>{
                let row=body.get(offset..offset+32).ok_or(SaveError::CorruptChunk)?;offset+=32;
                let mut f=[0.;8];for (i,out) in f.iter_mut().enumerate(){*out=f32::from_le_bytes(row[i*4..i*4+4].try_into().unwrap());}
                let (pos,vel)=(Vec3::new(f[0],f[1],f[2]),Vec3::new(f[3],f[4],f[5]));
                if !ground_state_valid(pos,vel,f[6],f[7]){return Err(SaveError::CorruptChunk);}
                carriers.drops.push(DroppedItem{stack,pos,vel,age:f[6],pickup_delay:f[7]});
            }
            _=>return Err(SaveError::CorruptChunk),
        }
    }
    if offset!=body.len(){return Err(SaveError::CorruptChunk);}
    Ok(Opened{inner,game,carriers})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{survival::SurvivalState,suspicious_stew_core::Flower,suspicious_stew_stack::StewSlots,
        suspicious_stew_effects_core::StewEffects,save::suspicious_stew_stack_profile};
    fn fix_crc(bytes:&mut [u8]){let n=bytes.len()-4;let crc=crc32(&bytes[..n]);bytes[n..].copy_from_slice(&crc.to_le_bytes());}
    #[test]
    fn suspicious_stew_real_profile_wire_refusals_semantic(){
        let registry=ItemRegistry::suspicious_stew_qa_registry();let pos=Vec3::new(4.5,150.,4.5);
        let mut p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        let stew=StewStack::from_spec(Flower::Poppy.spec(),None,&registry).unwrap();
        p.survival.inventory.slots[0]=Some(stew.into_item());
        p.survival.inventory.slots[1]=Some(stew.into_item());
        let bytes=seal(204,&p,&Carriers::default(),&[]).unwrap();
        let inner_len=u32::from_le_bytes(bytes[12..16].try_into().unwrap())as usize;
        let start=PREFIX+inner_len;
        for (at,value) in [(start,9),(start+1,36),(start+2,255),(start+3,99),(start+5,25),(start+7,0),(16,0),(11,b'1')]{
            let mut bad=bytes.clone();bad[at]=value;fix_crc(&mut bad);assert!(open(&bad).is_err());
        }
        // Predecessor STW1 continues to decode its own lab archive, while
        // STW2 refuses it and vice versa. No version-number reinterpretation.
        let mut p1=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        let legacy=game_to_bytes(&World::new(204),Some(&p1),&Default::default());
        let mut slots=StewSlots::default();assert!(slots.insert(0,stew,&p1.survival.inventory));
        let stw1=suspicious_stew_stack_profile::seal(&legacy,&slots,StewEffects::default()).unwrap();
        assert!(suspicious_stew_stack_profile::open(&stw1).is_ok());assert!(open(&stw1).is_err());assert!(suspicious_stew_stack_profile::open(&bytes).is_err());
        p1.survival.inventory.slots[0]=Some(stew.into_item());
        assert!(seal(204,&p1,&Carriers::default(),&[]).is_ok());
        println!("STEW_REAL_WIRE_REFUSALS_OK corrupt=8 predecessor_isolated=1");
    }
}
