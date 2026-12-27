//! Internal brown mooshroom flower transaction and bounded persistence witness.
//! Sources: https://www.minecraft.net/en-us/article/mooshroom (flower -> stew,
//! oxeye daisy -> regeneration), Java 1.21.1 Yarn MooshroomEntity
//! (nullable SuspiciousStewEffectsComponent, stew_effects NBT key), and
//! https://www.minecraft.net/en-us/article/trails-tales-update-out-today-java
//! (MC-260020 flower state must survive reload).
//! Reuses TechCraft's existing supported flower/item effect table. Exact Java
//! durations, interaction branches, particle/sound timing and App save
//! envelope are NOT certified by the core alone. The separate App feature
//! binds the receipt to Mob/FAR6; neither is enabled by default.
use crate::{
    dimension::Dimension, item::{ItemId,ItemRegistry,ItemStack,ITEM_BOWL},
    milk::{collect_container,BucketUse}, mobs::{Mob,MobKind},
    survival::{GameMode,SurvivalState}, vela_corda, world::World,
};
use std::collections::{BTreeMap,BTreeSet};
const CAP:usize=4096;
const MAGIC:&[u8;4]=b"MST1";
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub(crate) struct Pending(BTreeMap<u64,ItemId>);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Invalid{Scope,Record,Length,Checksum}
fn adult_brown(m:&Mob)->bool{
    m.id!=0&&m.kind==MobKind::MooshroomBrown&&m.eco_id.is_none()
        &&!m.is_juvenile()&&m.health.is_finite()&&m.health>0.
}
pub(crate) fn valid_stew(item:ItemId)->bool{vela_corda::stew_effect(item).is_some()}
impl Pending{
    pub(crate) fn get(&self,id:u64)->Option<ItemId>{self.0.get(&id).copied()}
    /// Positive result means exactly one flower was accepted. A second
    /// flower cannot replace pending metadata; preserve old input atomically.
    pub(crate) fn feed(&mut self,m:&mut Mob,p:&mut SurvivalState,r:&ItemRegistry)->bool{
        if !adult_brown(m)||self.0.contains_key(&m.id)||self.0.len()>=CAP{return false;}
        let Some(held)=p.inventory.held()else{return false;};
        if held.count==0{return false;}
        let Some(item)=vela_corda::stew_from_flower(held.item).filter(|i|valid_stew(*i)&&r.get(*i).is_some())else{return false;};
        if p.mode==GameMode::Survival&&!p.inventory.consume_from(p.inventory.selected,1){return false;}
        self.0.insert(m.id,item);m.farm_kept=true;true
    }
    /// Use same existing container transaction and exact effect-item ID.
    /// Do not clear the pending receipt unless an actual result is admitted.
    pub(crate) fn bowl(&mut self,m:&Mob,p:&mut SurvivalState,r:&ItemRegistry)->BucketUse{
        let Some(item)=self.get(m.id)else{return crate::mooshroom::stew(m,p,r);};
        if !adult_brown(m)||!valid_stew(item)||r.get(item).is_none(){return BucketUse::Rejected;}
        let result=collect_container(p,r,ITEM_BOWL,item);
        if matches!(result,BucketUse::Rejected){return result;}
        if p.mode==GameMode::Creative&&!p.inventory.slots.iter().flatten().any(|s|s.item==item){
            // Existing Creative container policy does not drop a result or
            // create duplicates. Do not lose pending state in a full bag.
            return BucketUse::Rejected;
        }
        self.0.remove(&m.id);result
    }
    pub(crate) fn shear(&mut self,m:&mut Mob,p:&mut SurvivalState,r:&ItemRegistry)->Option<ItemStack>{
        let stack=crate::mooshroom::shear(m,p,r)?;
        self.0.remove(&m.id);Some(stack)
    }
    /// Scope witness binds each stored effect to one actual live kept adult.
    /// Missing or duplicated body IDs are refused rather than dropping state.
    fn validate(&self,w:&World,mobs:&[Mob])->Result<(),Invalid>{
        if w.dimension!=Dimension::Overworld{return Err(Invalid::Scope);}
        if self.0.len()>CAP||self.0.values().copied().any(|v|!valid_stew(v)){return Err(Invalid::Record);}
        let mut seen=BTreeSet::new();
        for m in mobs{
            if self.0.contains_key(&m.id)&&(!adult_brown(m)||!m.farm_kept||!seen.insert(m.id)){return Err(Invalid::Record);}
        }
        if seen.len()!=self.0.len(){return Err(Invalid::Record);}Ok(())
    }
    /// Standalone typed witness for subsequent App-specific envelope work;
    /// deliberately not consumed by the current ordinary save dispatcher.
    pub(crate) fn encode(&self,w:&World,mobs:&[Mob])->Result<Vec<u8>,Invalid>{
        self.validate(w,mobs)?;
        if self.0.is_empty(){return Ok(Vec::new());}
        let mut v=Vec::with_capacity(18+self.0.len()*10);
        v.extend(MAGIC);v.extend(w.seed.to_le_bytes());v.extend((self.0.len()as u16).to_le_bytes());
        for (&id,&item) in &self.0{v.extend(id.to_le_bytes());v.extend(item.0.to_le_bytes());}
        v.extend(crc(&v).to_le_bytes());Ok(v)
    }
    pub(crate) fn decode(w:&World,mobs:&[Mob],v:&[u8])->Result<Self,Invalid>{
        if v.is_empty(){let p=Self::default();p.validate(w,mobs)?;return Ok(p);}
        if v.len()<18||v.get(..4)!=Some(&MAGIC[..]){return Err(Invalid::Length);}
        let seed=u64::from_le_bytes(v[4..12].try_into().unwrap());
        if seed!=w.seed||w.dimension!=Dimension::Overworld{return Err(Invalid::Scope);}
        let count=u16::from_le_bytes(v[12..14].try_into().unwrap())as usize;
        if count==0||count>CAP||v.len()!=18+count*10{return Err(Invalid::Length);}
        let end=v.len()-4;if v[end..]!=crc(&v[..end]).to_le_bytes(){return Err(Invalid::Checksum);}
        let mut map=BTreeMap::new();let mut last=0;
        for row in v[14..end].chunks_exact(10){
            let id=u64::from_le_bytes(row[..8].try_into().unwrap());let item=ItemId(u16::from_le_bytes(row[8..].try_into().unwrap()));
            if id<=last||!valid_stew(item){return Err(Invalid::Record);}
            last=id;map.insert(id,item);
        }
        let p=Self(map);p.validate(w,mobs)?;Ok(p)
    }
}
// Actual App carrier uses Mob + FAR6. Keep the earlier transaction and
// test-only standalone witness independent of the ordinary save parser.
#[cfg(feature="qa-mooshroom-stew-app")]
fn mob_receipt(m:&Mob)->Pending{
    let mut q=Pending::default();
    if let Some(v)=m.mooshroom_stew{q.0.insert(m.id,v);}
    q
}
#[cfg(feature="qa-mooshroom-stew-app")]
pub(crate) fn feed_mob(m:&mut Mob,p:&mut SurvivalState,r:&ItemRegistry)->bool{
    // Spawn-egg ownership is a different archive scope. Until its composite
    // marker is implemented, do not silently lose that origin to FAR6.
    #[cfg(feature="qa-spawn-egg-farm")] if m.egg_spawned(){return false;}
    let mut q=mob_receipt(m);let ok=q.feed(m,p,r);m.mooshroom_stew=q.get(m.id);ok
}
/// Only the App's actual signed egg path may call this endpoint. The
/// farm row retains egg origin independently of the pending effect.
#[cfg(feature="qa-mooshroom-egg-stew")]
pub(crate) fn feed_signed_egg_mob(m:&mut Mob,p:&mut SurvivalState,r:&ItemRegistry)->bool{
    if !m.egg_spawned(){return false;}
    let mut q=mob_receipt(m);let ok=q.feed(m,p,r);m.mooshroom_stew=q.get(m.id);ok
}
#[cfg(feature="qa-mooshroom-stew-app")]
pub(crate) fn bowl_mob(m:&mut Mob,p:&mut SurvivalState,r:&ItemRegistry)->BucketUse{
    let mut q=mob_receipt(m);let result=q.bowl(m,p,r);m.mooshroom_stew=q.get(m.id);result
}
#[cfg(feature="qa-mooshroom-stew-app")]
pub(crate) fn shear_mob(m:&mut Mob,p:&mut SurvivalState,r:&ItemRegistry)->Option<ItemStack>{
    let mut q=mob_receipt(m);let result=q.shear(m,p,r);m.mooshroom_stew=q.get(m.id);result
}
fn crc(bytes:&[u8])->u32{
    let mut c=!0u32;for b in bytes{c^=u32::from(*b);for _ in 0..8{c=(c>>1)^if c&1!=0{0xedb88320}else{0};}}!c
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{alchemy::EffectKind,breeding::AnimalAge,item::{ITEM_MUSHROOM_STEW,ITEM_SHEARS,ITEM_WHEAT},math::Vec3};
    fn m(seed:u64)->Mob{Mob::new(MobKind::MooshroomBrown,Vec3::new(3.5,100.,5.5),seed)}
    fn held(p:&mut SurvivalState,r:&ItemRegistry,item:ItemId,count:u8){p.inventory.selected=0;p.inventory.slots[0]=Some(ItemStack::new(r,item,count));}
    fn daisy()->ItemId{vela_corda::flower_item(6)}
    #[test]
    fn mooshroom_stew_native_transaction_and_real_farm_cold(){
        let r=ItemRegistry::new();let mut p=SurvivalState::new();let w=World::new(73);
        let mut a=m(11);let mut b=m(17);let mut pending=Pending::default();
        held(&mut p,&r,ITEM_WHEAT,2);assert!(!pending.feed(&mut a,&mut p,&r));
        let mut red=a;red.kind=MobKind::MooshroomRed;held(&mut p,&r,daisy(),3);assert!(!pending.feed(&mut red,&mut p,&r));
        let mut baby=a;baby.breeding=AnimalAge::Juvenile{until:24000};assert!(!pending.feed(&mut baby,&mut p,&r));
        let mut dead=a;dead.health=0.;assert!(!pending.feed(&mut dead,&mut p,&r));
        assert_eq!(p.inventory.held().unwrap().count,3);
        assert!(pending.feed(&mut a,&mut p,&r));assert!(a.farm_kept);assert_eq!(p.inventory.held().unwrap().count,2);
        let stew=pending.get(a.id).unwrap();assert_eq!(vela_corda::stew_effect(stew).unwrap().0,EffectKind::Regeneration);
        assert!(!pending.feed(&mut a,&mut p,&r));assert_eq!(p.inventory.held().unwrap().count,2);
        assert!(pending.feed(&mut b,&mut p,&r));assert_eq!(p.inventory.held().unwrap().count,1);
        let saved=pending.encode(&w,&[b,a]).unwrap();assert_eq!(pending.encode(&w,&[a,b]).unwrap(),saved);
        let farm=crate::farm_save::snapshot(&[a,b],0);let farm_bytes=crate::farm_save::encode(&farm).unwrap();
        let (rows,n)=crate::farm_save::decode(&farm_bytes).unwrap();assert_eq!(n,farm_bytes.len());
        let mut cold=vec![];crate::farm_save::restore(&mut cold,&rows,0);
        let mut pending=Pending::decode(&w,&cold,&saved).unwrap();assert_eq!(pending.encode(&w,&cold).unwrap(),saved);
        assert_eq!(Pending::decode(&World::new(74),&cold,&saved),Err(Invalid::Scope));
        assert_eq!(Pending::decode(&World::new_dimension(73,Dimension::Infernal),&cold,&saved),Err(Invalid::Scope));
        assert_eq!(Pending::decode(&w,&cold[..1],&saved),Err(Invalid::Record));
        let mut duplicate=cold.clone();duplicate.push(cold[0]);assert_eq!(Pending::decode(&w,&duplicate,&saved),Err(Invalid::Record));
        let mut corrupt=saved.clone();corrupt[14]^=1;assert_eq!(Pending::decode(&w,&cold,&corrupt),Err(Invalid::Checksum));
        let mut changed=saved.clone();let end=changed.len()-4;
        let id=changed[14..22].to_vec();changed[24..32].copy_from_slice(&id);
        let checksum=crc(&changed[..end]);changed[end..].copy_from_slice(&checksum.to_le_bytes());
        assert_eq!(Pending::decode(&w,&cold,&changed),Err(Invalid::Record));
        let first=cold.iter().copied().find(|m|m.id==a.id).unwrap();let mut second=cold.iter().copied().find(|m|m.id==b.id).unwrap();
        held(&mut p,&r,ITEM_BOWL,2);assert_eq!(pending.bowl(&first,&mut p,&r),BucketUse::Applied);
        assert_eq!(p.inventory.count_item(stew),1);assert_eq!(p.inventory.held().unwrap().count,1);assert_eq!(pending.get(first.id),None);
        assert_eq!(pending.bowl(&first,&mut p,&r),BucketUse::Applied);assert_eq!(p.inventory.count_item(ITEM_MUSHROOM_STEW),1);
        held(&mut p,&r,ITEM_SHEARS,1);assert!(pending.shear(&mut second,&mut p,&r).is_some());assert_eq!(second.kind,MobKind::Cow);
        assert_eq!(pending.get(second.id),None);assert!(pending.encode(&w,&[first,second]).unwrap().is_empty());
        println!("MOOSHROOM_STEW_NATIVE_CORE_OK actual_mobs=2 survival_debit=2 daisy_regeneration=1 duplicate_feed_refused=1 real_farm_cold=1 exact_witness=1 wrong_scope=2 tampered_refused=2 no_replay=1 shear_clears=1");
    }
    #[test]
    fn mooshroom_stew_native_full_inventory_and_creative(){
        use crate::item::ITEM_STONE;
        let r=ItemRegistry::new();let mut p=SurvivalState::new();let mut a=m(15);let mut q=Pending::default();
        held(&mut p,&r,daisy(),1);assert!(q.feed(&mut a,&mut p,&r));let item=q.get(a.id).unwrap();
        p.inventory.slots.fill(Some(ItemStack::new(&r,ITEM_STONE,64)));held(&mut p,&r,ITEM_BOWL,2);
        assert_eq!(q.bowl(&a,&mut p,&r),BucketUse::Drop(ItemStack::new(&r,item,1)));
        assert_eq!(p.inventory.held().unwrap().count,1);assert_eq!(q.get(a.id),None);
        p.mode=GameMode::Creative;held(&mut p,&r,daisy(),2);assert!(q.feed(&mut a,&mut p,&r));assert_eq!(p.inventory.held().unwrap().count,2);
        held(&mut p,&r,ITEM_BOWL,2);assert_eq!(q.bowl(&a,&mut p,&r),BucketUse::Rejected);assert_eq!(q.get(a.id),Some(item));
        p.inventory.slots[1]=None;assert_eq!(q.bowl(&a,&mut p,&r),BucketUse::Applied);assert_eq!(p.inventory.held().unwrap().count,2);
        assert_eq!(p.inventory.count_item(item),1);assert_eq!(q.get(a.id),None);
        println!("MOOSHROOM_STEW_NATIVE_CONTAINER_OK full_survival_drop=1 creative_full_preserves=1 creative_debit=0 exact_output=1");
    }
}
