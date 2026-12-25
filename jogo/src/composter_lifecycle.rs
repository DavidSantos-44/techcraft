//! Signed P-only placement and admitted mining transaction. Source audit:
//! Java1.21.1 hardness/resistance .6, axe tag, no required correct tool,
//! default level0, composter loot1 and bone meal1 only level8. Native
//! nominal 20 Hz local mining; no Java multiplayer STOP/network timing.
use std::path::Path;
use crate::{block::{AIR,COMPOSTER,STONE},composter_rack::Rack,drops::{DroppedItem,DROP_ARCHIVE_LIMIT},item::{ItemRegistry,ItemStack,ITEM_COMPOSTER,ITEM_BONE_MEAL,ITEM_IRON_AXE,persistable_stack},math::{IVec3,Aabb},survival::{GameMode,SurvivalState},world::World};
pub const POINTS:[IVec3;2]=[IVec3::new(5,150,11),IVec3::new(10,150,11)];
pub const MARKER:&[u8]=b"TECHCRAFT CPS2 LIFECYCLE ROOM 1\n";
pub fn matches(root:&Path,path:&Path)->bool{
    crate::composter_clock::matches(root,path)&&path.parent().is_some_and(|d|{
        let f=d.join("qa-compoteira-lifecycle-world.txt");
        f.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink()&&m.len()==MARKER.len()as u64)&&std::fs::read(f).ok().as_deref()==Some(MARKER)
    })
}
pub fn place(rack:&mut Rack,w:&mut World,p:IVec3,slot:&mut Option<ItemStack>,reg:&ItemRegistry,creative:bool,clear:impl FnOnce(&[Aabb])->bool)->bool{
    if !POINTS.contains(&p)||!rack.may_place_empty(w,p)||w.get_block(p+IVec3::new(0,-1,0))!=STONE{return false;}
    let Some(s)=*slot else{return false;};if s.item!=ITEM_COMPOSTER||!persistable_stack(s,reg){return false;}
    if !clear(&crate::composter_shape::collision(p)){return false;}
    w.set_block_quiet(p,COMPOSTER);
    // Admission checked the absence of any stale metadata claim.
    debug_assert_eq!(rack.analog(w,p),Some(0));
    if !creative{*slot=if s.count==1{None}else{Some(ItemStack{count:s.count-1,..s})};}
    true
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Target{p:IVec3,slot:usize,tool:Option<ItemStack>,nominal:u8}
#[derive(Debug,Default)]
pub struct Mining{target:Option<Target>,elapsed:u8,phase:f64}
impl Mining{
    pub fn reset(&mut self){*self=Self::default();}
    pub fn nominal(tool:Option<ItemStack>,reg:&ItemRegistry)->Option<u8>{
        match tool{
            None=>Some(18),
            Some(s)if s.item==ITEM_IRON_AXE&&persistable_stack(s,reg)&&s.count==1&&s.durability.is_some_and(|d|d>0)&&s.enchants.is_empty()=>Some(3),
            _=>None
        }
    }
    pub fn advance(&mut self,p:IVec3,slot:usize,tool:Option<ItemStack>,reg:&ItemRegistry,dt:f32)->Option<f32>{
        if !dt.is_finite()||!(0.0..=0.25).contains(&dt){self.reset();return None;}
        let Some(nominal)=Self::nominal(tool,reg)else{self.reset();return None;};
        let next=Target{p,slot,tool,nominal};
        if self.target!=Some(next){self.reset();self.target=Some(next);}
        let step=f64::from(0.05f32);self.phase+=f64::from(dt);
        while self.phase>=step&&self.elapsed<nominal{self.phase-=step;self.elapsed+=1;}
        Some(f32::from(self.elapsed)/f32::from(nominal))
    }
}
pub fn break_admitted(rack:&mut Rack,w:&mut World,p:IVec3,sv:&mut SurvivalState,drops:&mut Vec<DroppedItem>,reg:&ItemRegistry)->bool{
    if !POINTS.contains(&p)||!w.is_resident(p)||w.get_block(p)!=COMPOSTER{return false;}
    let Some(level)=rack.analog(w,p)else{return false;};let creative=sv.mode==GameMode::Creative;
    let selected=sv.inventory.selected;let tool=sv.inventory.held();
    if !creative&&Mining::nominal(tool,reg).is_none(){return false;}
    let count=if creative{0}else{1+usize::from(level==8)};
    if drops.len().checked_add(count).is_none_or(|n|n>DROP_ARCHIVE_LIMIT)||crate::drops::validate_archive(drops,reg).is_err(){return false;}
    let mut proposed=Vec::with_capacity(count);
    if !creative{
        let block=ItemStack::new(reg,ITEM_COMPOSTER,1);if !persistable_stack(block,reg){return false;}
        proposed.push(DroppedItem::from_block(block,p));
        if level==8{let meal=ItemStack::new(reg,ITEM_BONE_MEAL,1);if !persistable_stack(meal,reg){return false;}proposed.push(DroppedItem::from_block(meal,p));}
    }
    if crate::drops::validate_archive(&proposed,reg).is_err(){return false;}
    rack.removed(w,p);w.set_block_quiet(p,AIR);
    if !creative{if let Some(t)=tool{let d=t.durability.expect("admitted axe");sv.inventory.slots[selected]=if d==1{None}else{Some(ItemStack{durability:Some(d-1),..t})};}}
    drops.extend(proposed);true
}
#[cfg(test)]
#[test]
fn composter_lifecycle_native_place_mine_drop_and_reset(){
    use crate::{composter::PlayerUse,item::ITEM_PUMPKIN_PIE};
    let mut w=World::new(crate::composter_rack::SEED);let reg=ItemRegistry::new();let p=POINTS[0];let q=POINTS[1];
    for at in POINTS{w.set_block_quiet(at+IVec3::new(0,-1,0),STONE);w.set_block_quiet(at,AIR);}
    let mut rack=Rack::default();let mut slot=Some(ItemStack::new(&reg,ITEM_COMPOSTER,2));
    assert!(!place(&mut rack,&mut w,p,&mut slot,&reg,false,|_|false));assert_eq!(slot.unwrap().count,2);
    assert!(place(&mut rack,&mut w,p,&mut slot,&reg,false,|_|true));assert_eq!(slot.unwrap().count,1);assert_eq!(rack.analog(&w,p),Some(0));
    assert!(place(&mut rack,&mut w,q,&mut slot,&reg,true,|_|true));assert_eq!(slot.unwrap().count,1);
    let mut fill=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,16));for _ in 0..7{assert!(matches!(rack.use_item(&w,p,&mut fill,&reg,false,false,||0.),PlayerUse::Success{..}));}
    for _ in 0..20{rack.tick(&w);}assert_eq!(rack.analog(&w,p),Some(8));
    let mut sv=SurvivalState::new();let mut drops=Vec::new();sv.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_IRON_AXE,1));
    let initial=sv.inventory.held().unwrap();let mut mine=Mining::default();assert_eq!(mine.advance(p,0,Some(initial),&reg,0.05),Some(1./3.));
    assert_eq!(mine.advance(q,0,Some(initial),&reg,0.05),Some(1./3.));mine.reset();
    for _ in 0..2{assert!(mine.advance(p,0,Some(initial),&reg,0.05).unwrap()<1.);}
    assert_eq!(mine.advance(p,0,Some(initial),&reg,0.05),Some(1.));
    let bad=DroppedItem::from_block(ItemStack::new(&reg,crate::item::ITEM_STONE,1),p);drops.resize(DROP_ARCHIVE_LIMIT,bad);
    assert!(!break_admitted(&mut rack,&mut w,p,&mut sv,&mut drops,&reg));assert_eq!(rack.analog(&w,p),Some(8));assert_eq!(sv.inventory.held(),Some(initial));drops.clear();
    assert!(break_admitted(&mut rack,&mut w,p,&mut sv,&mut drops,&reg));assert_eq!(w.get_block(p),AIR);assert_eq!(drops.len(),2);assert_eq!(drops[0].stack.item,ITEM_COMPOSTER);assert_eq!(drops[1].stack.item,ITEM_BONE_MEAL);assert_eq!(sv.inventory.held().unwrap().durability,Some(initial.durability.unwrap()-1));
    assert!(place(&mut rack,&mut w,p,&mut slot,&reg,false,|_|true));assert_eq!(rack.analog(&w,p),Some(0));assert!(slot.is_none());
    sv.mode=GameMode::Creative;assert!(break_admitted(&mut rack,&mut w,q,&mut sv,&mut drops,&reg));assert_eq!(drops.len(),2);assert_eq!(w.get_block(q),AIR);
    println!("COMPOSTER_LIFECYCLE_NATIVE_OK place_debit=2 creative_free=1 collision_refused=1 ready_drops=2 overflow_atomic=1 wear1=1 new_empty=1 creative_no_drop=1");
}
