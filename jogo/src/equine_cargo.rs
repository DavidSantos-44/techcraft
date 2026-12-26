//! Species metadata and optional cargo keyed to the existing horse body ID.
//! Selected QA core only. No second mob, save format, inventory UI or ordinary
//! world registration. Global payload carriers are refused until their archive
//! ownership is connected to this storage.
use crate::horse::{HorseId,HorseRecord};
use crate::item::{self,ItemRegistry,ItemStack};

pub const COLS:usize=5;
pub const ROWS:usize=3;
pub const CARGO:usize=COLS*ROWS;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Species { Donkey,Mule,Skeleton,Zombie }
impl Species{
    pub fn width(self)->f32{1.3964844}
    pub fn height(self)->f32{if self==Self::Donkey{1.5}else{1.6}}
    pub fn supports_chest(self)->bool{matches!(self,Self::Donkey|Self::Mule)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Rejected{WrongBody,Dead,Wild,Young,Unsupported,AlreadyAttached,NotAttached,InvalidStack,Slot,NotDead,Collected}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Variant{
    id:HorseId,
    species:Species,
    cargo:Option<Box<[Option<ItemStack>;CARGO]>>,
    collected:bool,
}
fn stack_ok(s:ItemStack,registry:&ItemRegistry)->bool{
    // These are global, independently persisted carrier identities. No
    // selected cargo can claim ownership before the owner graph is wired.
    crate::save::equine_cargo_slot_valid(s,registry)
}
impl Variant{
    pub fn bind(body:&HorseRecord,species:Species)->Result<Self,Rejected>{
        if body.id==0||body.armor.is_some(){return Err(Rejected::WrongBody)}
        if !body.health.is_finite()||body.health<=0.{return Err(Rejected::Dead)}
        Ok(Self{id:body.id,species,cargo:None,collected:false})
    }
    pub fn id(&self)->HorseId{self.id}
    pub fn species(&self)->Species{self.species}
    pub fn slots(&self)->Option<&[Option<ItemStack>;CARGO]>{self.cargo.as_deref()}
    pub fn inventory_slots(&self)->usize{1+self.cargo.as_ref().map_or(0,|_|CARGO)}
    fn living(&self,b:&HorseRecord)->Result<(),Rejected>{
        if self.id!=b.id||b.armor.is_some(){return Err(Rejected::WrongBody)}
        if !b.health.is_finite()||b.health<=0.||self.collected{return Err(Rejected::Dead)}
        Ok(())
    }
    fn accessible(&self,b:&HorseRecord,adult:bool)->Result<(),Rejected>{
        self.living(b)?;
        if !self.species.supports_chest(){return Err(Rejected::Unsupported)}
        if !b.tamed{return Err(Rejected::Wild)}
        if !adult{return Err(Rejected::Young)}
        Ok(())
    }
    /// Commit after checking the actual held slot. The vanilla chest changes
    /// size once; creative interaction keeps its held stack.
    pub fn attach(&mut self,b:&HorseRecord,adult:bool,held:&mut Option<ItemStack>,creative:bool,r:&ItemRegistry)->Result<(),Rejected>{
        self.accessible(b,adult)?;
        if self.cargo.is_some(){return Err(Rejected::AlreadyAttached)}
        let Some(s)=*held else{return Err(Rejected::InvalidStack)};
        if s.item!=item::ITEM_CHEST||!stack_ok(s,r){return Err(Rejected::InvalidStack)}
        let cargo=Box::new([None;CARGO]);
        if !creative{*held=if s.count==1{None}else{Some(ItemStack{count:s.count-1,..s})}}
        self.cargo=Some(cargo); Ok(())
    }
    /// Uses exactly the existing inventory slot rules. Invalid input is refused
    /// before touching either side of the transaction.
    pub fn click(&mut self,b:&HorseRecord,adult:bool,index:usize,cursor:&mut Option<ItemStack>,right:bool,r:&ItemRegistry)->Result<(),Rejected>{
        self.accessible(b,adult)?;
        if cursor.is_some_and(|s|!stack_ok(s,r)){return Err(Rejected::InvalidStack)}
        let cargo=self.cargo.as_mut().ok_or(Rejected::NotAttached)?;
        let slot=cargo.get_mut(index).ok_or(Rejected::Slot)?;
        if slot.is_some_and(|s|!stack_ok(s,r)){return Err(Rejected::InvalidStack)}
        *cursor=item::click_stack_slot(slot,*cursor,right,r);
        Ok(())
    }
    /// Called only once native HorseFleet has recorded the actual death. The
    /// native receipt still handles the saddle; this one returns only cargo.
    pub fn collect_dead_cargo(&mut self,b:&HorseRecord,r:&ItemRegistry)->Result<Vec<ItemStack>,Rejected>{
        if b.id!=self.id||b.armor.is_some()||b.saddled{return Err(Rejected::WrongBody)}
        if b.health!=0.{return Err(Rejected::NotDead)}
        if self.collected{return Err(Rejected::Collected)}
        let mut returned=Vec::new();
        if let Some(slots)=self.cargo.as_ref(){
            if slots.iter().flatten().any(|s|!stack_ok(*s,r)){return Err(Rejected::InvalidStack)}
            returned.reserve(CARGO+1);
            returned.push(ItemStack::new(r,item::ITEM_CHEST,1));
            returned.extend(slots.iter().flatten().copied());
        }
        self.cargo=None;self.collected=true;Ok(returned)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::math::Vec3;
    fn body()->HorseRecord{HorseRecord{id:42,pos:Vec3::new(1.,65.,1.),yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None}}
    fn stack(r:&ItemRegistry,id:item::ItemId,count:u8)->Option<ItemStack>{Some(ItemStack::new(r,id,count))}
    #[test]fn geometry_and_scope(){
        let b=body();
        for sp in [Species::Donkey,Species::Mule,Species::Skeleton,Species::Zombie]{
            let v=Variant::bind(&b,sp).unwrap();
            assert_eq!(v.id(),42);assert_eq!(v.species(),sp);
            assert_eq!(sp.width(),1.3964844);
            assert_eq!(sp.height(),if sp==Species::Donkey{1.5}else{1.6});
            assert_eq!(v.inventory_slots(),1);assert!(v.slots().is_none());
        }
        assert_eq!(CARGO,15);
    }
    #[test]fn attached_once_actual_debit_and_creative(){
        let r=ItemRegistry::new();let b=body();
        for sp in [Species::Donkey,Species::Mule]{
            let mut v=Variant::bind(&b,sp).unwrap();let mut held=stack(&r,item::ITEM_CHEST,2);
            assert_eq!(v.attach(&b,true,&mut held,false,&r),Ok(()));
            assert_eq!(held.unwrap().count,1);assert_eq!(v.inventory_slots(),16);
            assert!(v.slots().unwrap().iter().all(Option::is_none));
            let before=v.clone();let hand=held;
            assert_eq!(v.attach(&b,true,&mut held,false,&r),Err(Rejected::AlreadyAttached));
            assert_eq!(v,before);assert_eq!(held,hand);
            let mut c=Variant::bind(&b,sp).unwrap();
            assert_eq!(c.attach(&b,true,&mut held,true,&r),Ok(()));assert_eq!(held,hand);
        }
    }
    #[test]fn refuses_wrong_actor_and_stack_atomically(){
        let r=ItemRegistry::new();let b=body();let mut v=Variant::bind(&b,Species::Donkey).unwrap();
        let mut held=stack(&r,item::ITEM_CHEST,1);let copy=held;
        for (candidate,adult,reason) in [(HorseRecord{id:41,..b},true,Rejected::WrongBody),(HorseRecord{tamed:false,..b},true,Rejected::Wild),(b,false,Rejected::Young),(HorseRecord{health:0.,..b},true,Rejected::Dead)]{
            let before=v.clone();assert_eq!(v.attach(&candidate,adult,&mut held,false,&r),Err(reason));assert_eq!(v,before);assert_eq!(held,copy);
        }
        for sp in [Species::Skeleton,Species::Zombie]{
            let mut x=Variant::bind(&b,sp).unwrap();assert_eq!(x.attach(&b,true,&mut held,false,&r),Err(Rejected::Unsupported));assert_eq!(held,copy)
        }
        held=stack(&r,item::ITEM_CHEST,0);assert_eq!(v.attach(&b,true,&mut held,false,&r),Err(Rejected::InvalidStack));
        held=stack(&r,item::ITEM_STONE,1);assert_eq!(v.attach(&b,true,&mut held,false,&r),Err(Rejected::InvalidStack));
        assert!(v.slots().is_none())
    }
    #[test]fn cargo_keeps_metadata_and_real_slot_operations(){
        let r=ItemRegistry::new();let b=body();let mut v=Variant::bind(&b,Species::Mule).unwrap();
        let mut cursor=stack(&r,item::ITEM_CHEST,1);v.attach(&b,true,&mut cursor,false,&r).unwrap();assert!(cursor.is_none());
        cursor=stack(&r,item::ITEM_STONE,10);v.click(&b,true,14,&mut cursor,true,&r).unwrap();assert_eq!(cursor.unwrap().count,9);
        v.click(&b,true,14,&mut cursor,false,&r).unwrap();assert!(cursor.is_none());assert_eq!(v.slots().unwrap()[14].unwrap().count,10);
        v.click(&b,true,14,&mut cursor,true,&r).unwrap();assert_eq!(cursor.unwrap().count,5);assert_eq!(v.slots().unwrap()[14].unwrap().count,5);
        let before=v.clone();let old=cursor;assert_eq!(v.click(&b,true,15,&mut cursor,false,&r),Err(Rejected::Slot));assert_eq!(v,before);assert_eq!(cursor,old);
        let mut tool=ItemStack::new(&r,item::ITEM_IRON_PICKAXE,1);tool.durability=Some(11);cursor=Some(tool);
        v.click(&b,true,0,&mut cursor,false,&r).unwrap();assert_eq!(v.slots().unwrap()[0],Some(tool));assert!(cursor.is_none());
        v.click(&b,true,0,&mut cursor,false,&r).unwrap();assert_eq!(cursor,Some(tool));
    }
    #[test]fn death_receipt_exactly_once_no_saddle_duplication(){
        let r=ItemRegistry::new();let b=body();let mut v=Variant::bind(&b,Species::Donkey).unwrap();
        let mut cursor=stack(&r,item::ITEM_CHEST,1);v.attach(&b,true,&mut cursor,false,&r).unwrap();
        cursor=stack(&r,item::ITEM_DIAMOND,12);v.click(&b,true,8,&mut cursor,false,&r).unwrap();
        let before=v.clone();assert_eq!(v.collect_dead_cargo(&b,&r),Err(Rejected::NotDead));assert_eq!(v,before);
        let dead=HorseRecord{health:0.,..b};let drops=v.collect_dead_cargo(&dead,&r).unwrap();
        assert_eq!(drops,vec![ItemStack::new(&r,item::ITEM_CHEST,1),ItemStack::new(&r,item::ITEM_DIAMOND,12)]);
        assert_eq!(v.collect_dead_cargo(&dead,&r),Err(Rejected::Collected));assert!(v.slots().is_none());
    }
}

#[cfg(feature="qa-equine-cargo-profile")]
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Record {
    pub id:HorseId,
    pub species:Species,
    pub cargo:Option<Box<[Option<ItemStack>;CARGO]>>,
}
#[cfg(feature="qa-equine-cargo-profile")]
impl Species{
    pub(crate) fn code(self)->u8{match self{Self::Donkey=>1,Self::Mule=>2,Self::Skeleton=>3,Self::Zombie=>4}}
    pub(crate) fn from_code(c:u8)->Option<Self>{Some(match c{1=>Self::Donkey,2=>Self::Mule,3=>Self::Skeleton,4=>Self::Zombie,_=>return None})}
}
#[cfg(feature="qa-equine-cargo-profile")]
impl Variant{
    pub(crate) fn archive(&self,b:&HorseRecord)->Result<Option<Record>,Rejected>{
        if self.id!=b.id{return Err(Rejected::WrongBody)}
        if b.health==0.{
            if self.collected&&self.cargo.is_none(){return Ok(None)}
            return Err(Rejected::NotDead) // native death receipt not consumed: refuse silent loss
        }
        self.living(b)?;
        Ok(Some(Record{id:self.id,species:self.species,cargo:self.cargo.clone()}))
    }
    pub(crate) fn restore_record(r:&Record,b:&HorseRecord)->Result<Self,Rejected>{
        let mut v=Self::bind(b,r.species)?;
        if r.id!=b.id{return Err(Rejected::WrongBody)}
        v.cargo=r.cargo.clone();Ok(v)
    }
}
#[cfg(feature="qa-equine-cargo-profile")]
pub(crate) fn valid_archive(rows:&[Record],bodies:&[HorseRecord],life:Option<&crate::horse_breeding::Archive>,reg:&ItemRegistry)->bool{
    if rows.is_empty(){return true}
    let Some(life)=life else{return false};
    if rows.len()>crate::horse::CAP||!life.valid(bodies)||rows.windows(2).any(|a|a[0].id>=a[1].id){return false;}
    rows.iter().all(|r|{
        let Some(b)=bodies.iter().find(|b|b.id==r.id)else{return false};
        let Some(l)=life.records.iter().find(|l|l.id==r.id)else{return false};
        b.health>0.&&b.armor.is_none()&&r.id!=0
        &&r.cargo.as_ref().is_none_or(|slots|r.species.supports_chest()&&b.tamed&&l.life.age>=0
            &&slots.iter().flatten().all(|s|stack_ok(*s,reg)))
    })
}

#[cfg(feature="qa-equine-cargo-controls")]
impl Variant{
    /// Shift transfer from the actual player stack. The caller handles the
    /// saddle priority; cargo receives only a valid ordinary item.
    pub(crate) fn shift_in(&mut self,b:&HorseRecord,adult:bool,source:&mut Option<ItemStack>,r:&ItemRegistry)->Result<u8,Rejected>{
        self.accessible(b,adult)?;
        let Some(s)=*source else{return Ok(0)};
        if !stack_ok(s,r){return Err(Rejected::InvalidStack)}
        let slots=self.cargo.as_mut().ok_or(Rejected::NotAttached)?;
        if slots.iter().flatten().any(|s|!stack_ok(*s,r)){return Err(Rejected::InvalidStack)}
        let mut next=slots.clone();
        let left=item::add_to_slots(next.as_mut(),s,r);
        let moved=s.count-left.map_or(0,|s|s.count);
        *source=left;*slots=next;Ok(moved)
    }
    /// Container player order is main inventory then hotbar. Reverse transfer
    /// is hotbar right-to-left, then main right-to-left. Native Inventory
    /// stores hotbar first, so translate indices rather than invent a second bag.
    pub(crate) fn shift_out(&mut self,b:&HorseRecord,adult:bool,index:usize,player:&mut item::Inventory,r:&ItemRegistry)->Result<u8,Rejected>{
        self.accessible(b,adult)?;
        let slots=self.cargo.as_mut().ok_or(Rejected::NotAttached)?;
        let src=slots.get_mut(index).ok_or(Rejected::Slot)?;
        let Some(s)=*src else{return Ok(0)};
        if !stack_ok(s,r){return Err(Rejected::InvalidStack)}
        let order: [usize;item::INVENTORY_SLOTS]=std::array::from_fn(|i|if i<9{8-i}else{44-i});
        let mut ordered=order.map(|i|player.slots[i]);
        let left=item::add_to_slots(&mut ordered,s,r);
        let moved=s.count-left.map_or(0,|s|s.count);
        for (i,v) in order.into_iter().zip(ordered){player.slots[i]=v;}
        *src=left;Ok(moved)
    }
    pub(crate) fn take_drop(&mut self,b:&HorseRecord,adult:bool,index:usize,all:bool,r:&ItemRegistry)->Result<Option<ItemStack>,Rejected>{
        self.accessible(b,adult)?;
        let slots=self.cargo.as_mut().ok_or(Rejected::NotAttached)?;
        let slot=slots.get_mut(index).ok_or(Rejected::Slot)?;
        let Some(s)=*slot else{return Ok(None)};
        if !stack_ok(s,r){return Err(Rejected::InvalidStack)}
        let count=if all{s.count}else{1};
        *slot=if count==s.count{None}else{Some(ItemStack{count:s.count-count,..s})};
        Ok(Some(ItemStack{count,..s}))
    }
}
