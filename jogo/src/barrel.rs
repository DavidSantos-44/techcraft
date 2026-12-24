//! Barril Java: 27 slots, seis orientações, receitas e acesso pela tampa
//! mesmo sob bloco sólido. Ativado somente na bancada assinada; rotação
//! exata e visual OPEN precisam confronto do usuário com o original.
//! https://www.minecraft.net/en-us/article/block-week--barrel
use crate::{block::BlockId,math::{IVec3,Vec3},world::World,dimension::Dimension};
pub const FIRST:u16=797;
pub const LAST:u16=802;
pub const QA_SEED:u64=77101;
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(1,141,1),crate::block::GOLD_BLOCK),(IVec3::new(2,141,1),crate::block::EMERALD_BLOCK),(IVec3::new(3,141,1),crate::block::DIAMOND_BLOCK)];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for(p,id)in MARKERS{w.set_block_quiet(p,id);}}
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Facing(pub u8);
impl Facing{
 pub const NAMES:[&'static str;6]=["north","south","east","west","up","down"];
 pub fn from_id(id:BlockId)->Option<Self>{let i=id.0.checked_sub(FIRST)?;(i<6).then_some(Self(i as u8))}
 pub fn id(self)->BlockId{assert!(self.0<6);BlockId(FIRST+self.0 as u16)}
 pub fn name(self)->&'static str{Self::NAMES[self.0 as usize]}
 pub fn normal(self)->IVec3{match self.0{0=>IVec3::new(0,0,-1),1=>IVec3::new(0,0,1),2=>IVec3::new(1,0,0),3=>IVec3::new(-1,0,0),4=>IVec3::new(0,1,0),_=>IVec3::new(0,-1,0)}}
 pub fn from_look_qa(dir:Vec3)->Option<Self>{
   if !dir.x.is_finite()||!dir.y.is_finite()||!dir.z.is_finite()||dir.dot(dir)<1e-8{return None;}
   let n=if dir.y.abs()>dir.x.abs().max(dir.z.abs()){if dir.y>0.{5}else{4}}else{crate::block::facing_from_look(dir)^1};
   Some(Self(n))
 }
 pub fn tile(self,axis:usize,sign:i32)->u16{
   let p=self.normal();let v=[p.x,p.y,p.z];
   if v[axis]==sign{crate::texture::TILE_BARREL_TOP}else if v[axis]==-sign{crate::texture::TILE_BARREL_BOTTOM}else{crate::texture::TILE_BARREL_SIDE}
 }
}
pub fn is_barrel(id:BlockId)->bool{Facing::from_id(id).is_some()}
pub fn face_tile(id:BlockId,axis:usize,sign:i32)->Option<u16>{Some(Facing::from_id(id)?.tile(axis,sign))}

#[cfg(test)]
#[test]
fn barrel_storage_core_qa(){
 use crate::{block::{AIR,STONE,CHEST,HOPPER,comparator_block,comparator_state},crafting::{CraftingGrid,recipes},
 item::{ItemRegistry,ItemStack,ITEM_BARREL,ITEM_PLANKS,ITEM_WOOD_SLAB,ITEM_DIAMOND},
 storage::{ChestState,world_chest_view,chest_analog_signal},redstone::Redstone,tech::TechState,save::{self,SaveExtras}};
 use std::collections::HashMap;
 let items=ItemRegistry::new();let mut g=CraftingGrid::new(3,3);
 for i in [0,2,3,5,6,8]{g.cells[i]=Some(ItemStack::new(&items,ITEM_PLANKS,1));}
 for i in [1,7]{g.cells[i]=Some(ItemStack::new(&items,ITEM_WOOD_SLAB,1));}
 assert_eq!(g.craft_once(&recipes(),&items),Some(ItemStack::new(&items,ITEM_BARREL,1)));
 for i in 0..6{let f=Facing(i);let p=f.normal();assert_eq!(Facing::from_look_qa(Vec3::new(-p.x as f32,-p.y as f32,-p.z as f32)),Some(f));assert_eq!(Facing::from_id(f.id()),Some(f));assert_eq!(items.item_for_block(f.id()),Some(ITEM_BARREL));assert_eq!(items.pick_item_for_block(f.id()),Some(ITEM_BARREL));}
 assert_eq!(crate::furnace::furnace_fuel_burn_secs(ITEM_BARREL),15.);
 let mut w=World::new(QA_SEED);mark_arena(&mut w);
 let center=IVec3::new(8,150,8);let source=center+IVec3::new(0,2,0);let inlet=center+IVec3::new(0,1,0);
 let outlet=center+IVec3::new(0,-1,0);let sink=center+IVec3::new(0,-2,0);let cmp=center+IVec3::new(1,0,0);
 let adjacent=center+IVec3::new(-1,0,0);
 for (p,id) in [(center,Facing(1).id()),(inlet,STONE),(adjacent,CHEST),(source,CHEST),(sink,CHEST),(cmp,comparator_block(2,false,0))]{w.set_block_quiet(p,id);}
 let view=world_chest_view(&w,center).unwrap();assert_eq!(view.len(),27);assert_eq!(view.halves(),(center,None));assert_eq!(world_chest_view(&w,adjacent).unwrap().len(),27);
 let mut chests=HashMap::new();let mut stock=ChestState::new();stock.slots[0]=Some(ItemStack::new(&items,ITEM_DIAMOND,1));chests.insert(source,stock);
 assert_eq!(chest_analog_signal(&w,center,&chests,&items),0);
 w.set_block_quiet(inlet,HOPPER);w.set_block_quiet(outlet,AIR);
 let mut tech=TechState::new();tech.ensure_kinetic(inlet);
 let mut r=Redstone::new();let mut boxes=crate::shulker_box::ShulkerBoxes::default();let furnaces=HashMap::new();let active=|_|true;let mut seen=false;
 for _ in 0..30{
    let report=tech.tick_shulker_qa(&mut w,&mut chests,&mut boxes,0.05,&items,active);
    for p in report.changed_inventories{r.notify_chest_inventory(&w,p);}
    r.tick_with_shulker_boxes(&mut w,0.05,&furnaces,&chests,&items,None);
    seen|=comparator_state(w.get_block(cmp)).unwrap().output==1;
 }
 assert!(seen);assert_eq!(chests[&center].slots[0].unwrap().count,1);
 assert_eq!(chest_analog_signal(&w,center,&chests,&items),1);
 let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
 let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,
    tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
 let bytes=save::game_to_bytes_extras(&w,None,&extra);let back=save::game_from_bytes(&bytes).unwrap();assert_eq!(back.versao,77);
 assert_eq!(back.chests[&center].slots,chests[&center].slots);assert_eq!(back.world.get_block(center),Facing(1).id());
 // Remove the footer and regenerate CRC through the internal test helper in save.rs.
 let mut w=back.world;let mut chests=back.chests;let mut tech=back.tech;
 w.set_block_quiet(outlet,HOPPER);tech.ensure_kinetic(outlet);
 for _ in 0..30{
    let report=tech.tick_shulker_qa(&mut w,&mut chests,&mut boxes,0.05,&items,active);
    for p in report.changed_inventories{r.notify_chest_inventory(&w,p);}
    r.tick_with_shulker_boxes(&mut w,0.05,&furnaces,&chests,&items,None);
 }
 assert!(chests[&center].is_empty());assert_eq!(chests[&sink].slots[0].unwrap().count,1);
 assert_eq!(comparator_state(w.get_block(cmp)).unwrap().output,0);
 println!("BARREL_CORE_QA_OK recipe=1 faces=6 fuel=15 covered=1 adjacent_single=1 hopper_in=1 hopper_out=1 comparator=1_to_0 version=77 reopened=1");
}
