//! Typed QA adapter for the ordinary cartography store. No registered map
//! items, block, GUI, render or save scope; fixture IDs are test-only.
//! The normal save is deliberately refused for live map components, rather
//! than stripping their identity. A future authenticated native carrier must
//! persist the MapStore and every admitted item claim atomically.
use crate::{cartography_core::{self as core,MapId,MapStore,MapStack,Material,MaterialStack,Preview,CartographySlots},item::{ItemId,ItemStack,ItemRegistry,ItemComponents,ITEM_PAPER,persistable_stack}};
use std::num::NonZeroU8;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct MapItemIds {pub(crate) filled:ItemId,pub(crate) empty:ItemId,pub(crate) glass_pane:ItemId}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Error {InvalidRegistry,InvalidMap,InvalidMaterial,InvalidDestination,Core(core::Error)}
impl From<core::Error> for Error {fn from(e:core::Error)->Self{Self::Core(e)}}
impl MapItemIds {
    fn good(self,reg:&ItemRegistry)->bool {
        let ids=[self.filled,self.empty,self.glass_pane,ITEM_PAPER];
        ids.iter().enumerate().all(|(i,id)|!ids[..i].contains(id)&&reg.get(*id).is_some_and(|d|d.max_stack>0&&d.max_durability().is_none()))
            &&reg.get(self.filled).is_some_and(|d|d.places.is_none()&&d.food.is_none())
            &&reg.get(self.empty).is_some_and(|d|d.places.is_none()&&d.food.is_none())
    }
    pub fn filled_stack(self,id:MapId,count:NonZeroU8,store:&MapStore,reg:&ItemRegistry)->Result<ItemStack,Error>{
        if !self.good(reg){return Err(Error::InvalidRegistry);}
        let stack=ItemStack::new(reg,self.filled,count.get());
        let payload=ItemComponents::map_for_id(id).and_then(ItemComponents::map_payload).ok_or(Error::InvalidMap)?;
        ItemComponents::restore_map(stack,payload,self.filled,reg,store).ok_or(Error::InvalidMap)
    }
    fn read_map(self,stack:ItemStack,store:&MapStore,reg:&ItemRegistry)->Result<MapStack,Error>{
        let payload=stack.components.map_payload().ok_or(Error::InvalidMap)?;
        let raw=u32::from_le_bytes([payload[1],payload[2],payload[3],0]);
        let id=store.id_from_value(raw).ok_or(Error::InvalidMap)?;
        let count=NonZeroU8::new(stack.count).ok_or(Error::InvalidMap)?;
        if self.filled_stack(id,count,store,reg)?!=stack{return Err(Error::InvalidMap);}
        Ok(MapStack{id,count})
    }
    fn read_material(self,stack:ItemStack,reg:&ItemRegistry)->Result<MaterialStack,Error>{
        if !persistable_stack(stack,reg)||stack.components!=ItemComponents::EMPTY||stack.name.is_some()||!stack.enchants.is_empty()||stack.durability.is_some()||stack.trim.is_some()||stack.shulker_box.is_some()||stack.hive_payload.is_some()||stack.fish_bucket_health.is_some(){return Err(Error::InvalidMaterial);}
        let kind=if stack.item==self.empty{Material::EmptyMap}else if stack.item==self.glass_pane{Material::GlassPane}else if stack.item==ITEM_PAPER{Material::Paper}else{return Err(Error::InvalidMaterial);};
        Ok(MaterialStack{kind,count:NonZeroU8::new(stack.count).ok_or(Error::InvalidMaterial)?})
    }
}
#[derive(Clone,Copy,Debug,Default,Eq,PartialEq)]
pub(crate) struct NativeTable {pub input:Option<ItemStack>,pub material:Option<ItemStack>}
impl NativeTable {
    fn project(self,store:&MapStore,reg:&ItemRegistry,ids:MapItemIds)->Result<CartographySlots,Error>{
        if !ids.good(reg){return Err(Error::InvalidRegistry);}
        Ok(CartographySlots{input:self.input.map(|s|ids.read_map(s,store,reg)).transpose()?,material:self.material.map(|s|ids.read_material(s,reg)).transpose()?})
    }
    pub fn preview(self,store:&MapStore,reg:&ItemRegistry,ids:MapItemIds)->Result<Preview,Error>{Ok(self.project(store,reg,ids)?.preview(store)?)}
    pub fn take(&mut self,store:&mut MapStore,reg:&ItemRegistry,ids:MapItemIds,expected:Preview,destination:&mut Option<ItemStack>)->Result<(),Error>{
        let mut table=self.project(store,reg,ids)?;
        let old_destination=destination.map(|s|ids.read_map(s,store,reg).map_err(|_|Error::InvalidDestination)).transpose()?;
        let mut dest=old_destination;
        // Precompute the prospective result components before the store is
        // mutated. A lock preview can refer to the next unallocated ID.
        let payload=ItemComponents::map_for_id(expected.result.id).ok_or(Error::InvalidMap)?;
        let cap=NonZeroU8::new(reg.max_stack(ids.filled)).ok_or(Error::InvalidRegistry)?;
        // The pure transaction checks stale previews, capacity, and all
        // input claims before allocating an independent lock snapshot.
        table.take(store,expected,&mut dest,cap)?;
        let result=dest.expect("MapStore transaction always produces output");
        debug_assert_eq!(result.id,expected.result.id);
        self.input=self.input.and_then(|s|table.input.map(|remaining|ItemStack{count:remaining.count.get(),..s}));
        self.material=self.material.and_then(|s|table.material.map(|remaining|ItemStack{count:remaining.count.get(),..s}));
        *destination=Some(ItemStack{components:payload,..ItemStack::new(reg,ids.filled,result.count.get())});
        debug_assert_eq!(ids.read_map(destination.unwrap(),store,reg),Ok(result));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dimension::Dimension,cartography_core::MapSpec,item::{Inventory,ITEM_STONE,click_stack_slot},storage::{ChestState,shift_transfer},world::World,math::Vec3,survival::SurvivalState,save::{self,PlayerSave}};
    fn nz(n:u8)->NonZeroU8{NonZeroU8::new(n).unwrap()}
    fn spec(scale:u8)->MapSpec{MapSpec::from_position(0.,0.,Dimension::Overworld,scale).unwrap()}
    #[test]
    fn cartography_native_component_inventory_chest_and_cursor() {
        let(mut store,(reg,ids))=(MapStore::default(),ItemRegistry::cartography_test_registry());
        assert!(ItemRegistry::new().get(ids.filled).is_none());assert!(ItemRegistry::new().get(ids.empty).is_none());assert!(ItemRegistry::new().get(ids.glass_pane).is_none());
        let a=store.create(spec(0)).unwrap();let b=store.create(spec(1)).unwrap();
        let first=ids.filled_stack(a,nz(5),&store,&reg).unwrap();let second=ids.filled_stack(b,nz(4),&store,&reg).unwrap();
        assert_ne!(first.components,second.components);assert_eq!(std::mem::size_of::<ItemComponents>(),4);
        let mut inv=Inventory::new();assert_eq!(inv.add(first,&reg),None);assert_eq!(inv.add(second,&reg),None);
        assert_eq!(inv.slots[0],Some(first));assert_eq!(inv.slots[1],Some(second));
        let cursor=inv.click_slot(0,None,true,&reg).unwrap();assert_eq!(cursor.count,3);assert_eq!(ids.read_map(cursor,&store,&reg).unwrap().id,a);
        let mut chest=ChestState::new();assert_eq!(chest.click_slot(0,Some(cursor),false,&reg),None);
        assert!(shift_transfer(&mut inv.slots,1,&mut chest.slots,&reg));assert_eq!(chest.slots[0].unwrap().count,3);assert_eq!(chest.slots[1],Some(second));
        let cursor=chest.click_slot(0,None,false,&reg).unwrap();let mut slot=inv.slots[0];
        assert_eq!(click_stack_slot(&mut slot,Some(cursor),false,&reg),None);assert_eq!(slot,Some(first));
        inv.slots[0]=slot;assert_eq!(inv.count_plain_item(ids.filled),0);let before=inv.clone();assert!(!inv.remove_plain_item(ids.filled,1));assert_eq!(inv,before);
        let invalid=[4,255,255,255];let plain=ItemStack::new(&reg,ids.filled,1);
        assert!(ItemComponents::restore_map(plain,invalid,ids.filled,&reg,&store).is_none());
        assert!(ItemComponents::restore_map(plain,[1,0,0,0],ids.filled,&reg,&store).is_none());
        println!("CARTOGRAPHY_NATIVE_COMPONENT_OK distinct_ids=2 split=1 merge=1 chest=1 shift=1 plain_refused=1 invalid_component_refused=2 registry_test_only=1");
    }
    #[test]
    fn cartography_native_item_clone_lock_and_atomic_output() {
        let(reg,ids)=ItemRegistry::cartography_test_registry();let mut store=MapStore::default();let id=store.create(spec(0)).unwrap();
        store.update_color(id,Dimension::Overworld,10,5,77).unwrap();let base=store.encode();
        let input=ids.filled_stack(id,nz(2),&store,&reg).unwrap();
        let mut table=NativeTable{input:Some(input),material:Some(ItemStack::new(&reg,ids.empty,2))};let snapshot=table;
        let p=table.preview(&store,&reg,ids).unwrap();assert_eq!(table,snapshot);assert_eq!(store.encode(),base);
        let mut dest=Some(ids.filled_stack(id,nz(63),&store,&reg).unwrap());let before=dest;
        assert_eq!(table.take(&mut store,&reg,ids,p,&mut dest),Err(Error::Core(core::Error::Capacity)));assert_eq!(dest,before);assert_eq!(table,snapshot);assert_eq!(store.encode(),base);
        dest=None;table.take(&mut store,&reg,ids,p,&mut dest).unwrap();assert_eq!(ids.read_map(dest.unwrap(),&store,&reg).unwrap(),MapStack{id,count:nz(2)});assert_eq!(table.input.unwrap().count,1);assert_eq!(table.material.unwrap().count,1);assert_eq!(store.len(),1);
        let mut lock=NativeTable{input:table.input,material:Some(ItemStack::new(&reg,ids.glass_pane,1))};
        let p=lock.preview(&store,&reg,ids).unwrap();let mut locked=None;lock.take(&mut store,&reg,ids,p,&mut locked).unwrap();
        let lid=ids.read_map(locked.unwrap(),&store,&reg).unwrap().id;assert_ne!(id,lid);assert!(store.get(lid).unwrap().locked());assert!(lock.input.is_none()&&lock.material.is_none());
        store.update_color(id,Dimension::Overworld,10,5,19).unwrap();assert_eq!(store.get(lid).unwrap().color(10,5),Some(77));assert_eq!(store.get(id).unwrap().color(10,5),Some(19));
        let reopened=MapStore::decode(&store.encode()).unwrap();assert_eq!(ids.read_map(locked.unwrap(),&reopened,&reg).unwrap().id,lid);
        let mut invalid=NativeTable{input:dest,material:Some(ItemStack::new(&reg,ITEM_STONE,1))};assert_eq!(invalid.preview(&reopened,&reg,ids),Err(Error::InvalidMaterial));invalid.material=Some(ItemStack::new(&reg,ids.empty,1));
        invalid.input=Some(ItemStack{name:crate::item::ItemName::new("name"),..dest.unwrap()});assert_eq!(invalid.preview(&reopened,&reg,ids),Err(Error::InvalidMap));
        println!("CARTOGRAPHY_NATIVE_TABLE_OK clone=2 lock=1 map_identity_reopen=1 full_rollback=1 input_debit=2 bad_material=1 custom_named_refused=1");
    }
    #[test]
    fn cartography_native_paper_zoom_produces_new_identity(){
        let(reg,ids)=ItemRegistry::cartography_test_registry();let mut store=MapStore::default();
        let id=store.create_empty_map_at(-65,64,Dimension::Overworld).unwrap();store.update_color(id,Dimension::Overworld,0,0,139).unwrap();
        let mut table=NativeTable{input:Some(ids.filled_stack(id,nz(2),&store,&reg).unwrap()),material:Some(ItemStack::new(&reg,ITEM_PAPER,2))};
        let before=table;let bytes=store.encode();let p=table.preview(&store,&reg,ids).unwrap();assert_eq!(p.operation,core::Operation::Zoom);
        assert_eq!(table,before);assert_eq!(store.encode(),bytes);
        let mut out=None;table.take(&mut store,&reg,ids,p,&mut out).unwrap();let result=ids.read_map(out.unwrap(),&store,&reg).unwrap();
        assert_ne!(result.id,id);assert_eq!(result.count,nz(1));assert_eq!(table.input.unwrap().count,1);assert_eq!(table.material.unwrap().count,1);
        let zoom=store.get(result.id).unwrap();assert_eq!(zoom.spec().scale,1);assert_eq!(zoom.spec().center_x,-192);assert_eq!(zoom.spec().center_z,64);
        assert!(zoom.colors().iter().all(|&c|c==0));assert_eq!(store.get(id).unwrap().color(0,0),Some(139));
        // Distinct zoom result cannot merge with the old map despite same ItemId.
        let mut inv=Inventory::new();assert_eq!(inv.add(table.input.unwrap(),&reg),None);assert_eq!(inv.add(out.unwrap(),&reg),None);
        assert!(inv.slots[0].is_some()&&inv.slots[1].is_some());assert_ne!(inv.slots[0].unwrap().components,inv.slots[1].unwrap().components);
        println!("CARTOGRAPHY_NATIVE_ZOOM_OK paper_debit=1 map_debit=1 new_id=1 blank_raster=1 old_map_preserved=1 no_merge=1");
    }
    #[test]
    fn cartography_native_unscoped_save_refuses_without_overwriting() {
        let(reg,ids)=ItemRegistry::cartography_test_registry();let mut store=MapStore::default();let id=store.create(spec(0)).unwrap();
        let typed=ids.filled_stack(id,nz(1),&store,&reg).unwrap();let world=World::new(17);let pos=Vec3::new(2.5,150.,2.5);
        let tmp=std::env::temp_dir().join(format!("tc-cartography-native-{}",std::process::id()));std::fs::create_dir(&tmp).unwrap();
        struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let _clean=Clean(tmp.clone());let path=tmp.join("mundo.dvxl");let mut state=SurvivalState::new();state.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_STONE,1));
        let player=|s|PlayerSave::new(pos,0.,0.,pos,s);
        save::save_game(&world,&player(state.clone()),&Default::default(),&path).unwrap();let initial=std::fs::read(&path).unwrap();
        state.inventory.slots[0]=Some(typed);
        assert!(save::game_to_bytes(&world,Some(&player(state.clone())),&Default::default()).is_empty());
        assert!(save::save_game(&world,&player(state),&Default::default(),&path).is_err());assert_eq!(std::fs::read(&path).unwrap(),initial);
        assert!(save::load_game(&path).is_ok());
        // The same guard covers real chest state, not merely held maps.
        use std::collections::HashMap;
        use crate::{block::CHEST,math::IVec3,save::SaveExtras};
        let mut chest_world=World::new(18);let at=IVec3::new(3,150,3);chest_world.set_block_quiet(at,CHEST);
        let mut chests=HashMap::new();let mut chest=ChestState::new();chest.slots[0]=Some(ItemStack::new(&reg,ITEM_STONE,2));chests.insert(at,chest);
        let path2=tmp.join("chest.dvxl");let p=player(SurvivalState::new());
        let save_chest=|chests:&HashMap<IVec3,ChestState>|{
            let (furnaces,button_timers,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
            let e=SaveExtras{furnaces:&furnaces,chests,button_timers:&button_timers,enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            save::save_game_extras(&chest_world,&p,&e,&path2)
        };
        save_chest(&chests).unwrap();let initial_chest=std::fs::read(&path2).unwrap();assert_eq!(save::load_game(&path2).unwrap().chests.get(&at).unwrap().slots[0].unwrap().count,2);
        chests.get_mut(&at).unwrap().slots[0]=Some(typed);assert!(save_chest(&chests).is_err());assert_eq!(std::fs::read(&path2).unwrap(),initial_chest);
        println!("CARTOGRAPHY_NATIVE_SAVE_GUARD_OK ordinary_refused=1 chest_refused=1 previous_save_unchanged=2 native_reopen=2 map_sidecar_not_enabled=1");
    }
}
