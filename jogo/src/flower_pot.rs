//! Clay -> brick -> flower pot. Official rules:
//! https://www.minecraft.net/en-us/article/taking-inventory-flower-pot
//! https://www.minecraft.net/tr-tr/article/block-week-clay
//! Java 1.21.1 mapped Blocks documents the POTTED_* variants. Only
//! plants already available as distinct TechCraft items are recognized.
//! No worldgen/fluids changed; placement and shape QA is isolated.
use crate::{block::{BlockId,AIR},item::{self,ItemId,ItemRegistry,ItemStack},math::IVec3,world::World,dimension::Dimension};
pub const FIRST:u16=756;
pub const LAST:u16=764;
pub const QA_SEED:u64=75101;
const MARKERS:[(IVec3,BlockId);3]=[
    (IVec3::new(1,140,1),crate::block::GOLD_BLOCK),
    (IVec3::new(2,140,1),crate::block::EMERALD_BLOCK),
    (IVec3::new(3,140,1),crate::block::DIAMOND_BLOCK),
];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for (p,id) in MARKERS{w.set_block_quiet(p,id);}}
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Pot(pub u8);
impl Pot{
 pub const EMPTY:Self=Self(0);
 pub const PLANTS:[ItemId;8]=[item::ITEM_FLOWER,crate::dye_palette::DANDELION_ITEM,item::ITEM_SAPLING,item::ITEM_CACTUS,item::ITEM_DEAD_BUSH,item::ITEM_BROWN_MUSHROOM,item::ITEM_RED_MUSHROOM,item::ITEM_INFERNAL_FUNGUS];
 pub const MODELS:[&'static str;9]=["flower_pot","potted_poppy","potted_dandelion","potted_oak_sapling","potted_cactus","potted_dead_bush","potted_brown_mushroom","potted_red_mushroom","potted_crimson_fungus"];
 pub const TILES:[u16;8]=[crate::texture::TILE_FLOWER,crate::texture::TILE_DANDELION,crate::texture::TILE_SAPLING,crate::texture::TILE_CACTUS_SIDE,crate::texture::TILE_DEAD_BUSH,crate::texture::TILE_BROWN_MUSHROOM,crate::texture::TILE_RED_MUSHROOM,crate::texture::TILE_INFERNAL_FUNGUS];
 pub fn from_id(id:BlockId)->Option<Self>{let n=id.0.checked_sub(FIRST)?;(n<=8).then_some(Self(n as u8))}
 pub fn id(self)->BlockId{assert!(self.0<=8);BlockId(FIRST+self.0 as u16)}
 pub fn plant(self)->Option<ItemId>{self.0.checked_sub(1).and_then(|n|Self::PLANTS.get(n as usize)).copied()}
 pub fn from_item(item:ItemId)->Option<Self>{Self::PLANTS.iter().position(|x|*x==item).map(|i|Self(i as u8+1))}
 pub fn model(self)->&'static str{Self::MODELS[self.0 as usize]}
 pub fn tile(self)->Option<u16>{self.0.checked_sub(1).and_then(|n|Self::TILES.get(n as usize)).copied()}
 pub fn pick(self)->ItemId{self.plant().unwrap_or(item::ITEM_FLOWER_POT)}
 /// Collision/selection fallback QA; installed Java block models override
 /// the visible geometry. A potted cactus is decorative, no damage.
 pub fn bounds_qa(self)->([f32;3],[f32;3]){([5./16.,0.,5./16.],[11./16.,6./16.,11./16.])}
 pub fn support(w:&World,at:IVec3)->bool{
   let below=at+IVec3::new(0,-1,0);w.is_resident(below)&&w.registry.get(w.get_block(below)).solid
 }
 pub fn drops(self,reg:&ItemRegistry)->Vec<ItemStack>{
   let mut v=vec![ItemStack::new(reg,item::ITEM_FLOWER_POT,1)];
   if let Some(plant)=self.plant(){v.push(ItemStack::new(reg,plant,1));}v
 }
}
/// State and one inventory slot are updated together. Non-plant item,
/// full pot and empty pot + empty hand are unchanged. Exact behavior when
/// removing with occupied hand needs a 1.21.1 original comparison.
pub fn interact_qa(w:&mut World,at:IVec3,held:&mut Option<ItemStack>,creative:bool,reg:&ItemRegistry)->bool{
 if !qa_scope(w)||!w.is_resident(at){return false;}
 let Some(pot)=Pot::from_id(w.get_block(at))else{return false;};
 match (pot.plant(),*held){
  (None,Some(mut stack))=>{
   let Some(new)=Pot::from_item(stack.item)else{return false;};
   if stack.count==0{return false;}
   w.set_block(at,new.id());if !creative{stack.count-=1;*held=(stack.count>0).then_some(stack);}true
  }
  (Some(plant),None)=>{w.set_block(at,Pot::EMPTY.id());*held=Some(ItemStack::new(reg,plant,1));true}
  _=>false
 }
}
pub fn place_qa(w:&mut World,at:IVec3)->bool{
 if !qa_scope(w)||!w.is_resident(at)||w.get_block(at)!=AIR||!Pot::support(w,at){return false;}
 w.set_block(at,Pot::EMPTY.id());true
}

#[cfg(test)]
#[test]
fn vaso_qa_argila_receita_transacao_save(){
 use crate::{block::{STONE,CLAY,WATER},item::{ITEM_CLAY,ITEM_CLAY_BALL,ITEM_BRICK,ITEM_FLOWER_POT,ITEM_STONE_BRICKS,ITEM_IRON_SHOVEL},crafting::{CraftingGrid,recipes},save,survival::block_drops_with,enchant::Enchantment};
 let reg=ItemRegistry::new();let mut w=World::new(QA_SEED);mark_arena(&mut w);
 let p=IVec3::new(8,160,8);w.set_block_quiet(p,CLAY);
 let def=w.registry.get(CLAY);let drops=block_drops_with(None,CLAY,def,p,None,&reg,None,true);
 assert_eq!(drops,vec![ItemStack::new(&reg,ITEM_CLAY_BALL,4)]);
 let mut silk=ItemStack::new(&reg,ITEM_IRON_SHOVEL,1);silk.enchants.set(Enchantment::SilkTouch,1);
 assert_eq!(block_drops_with(None,CLAY,def,p,Some(silk),&reg,None,true),vec![ItemStack::new(&reg,ITEM_CLAY,1)]);
 let mut clay=CraftingGrid::new(2,2);clay.cells.fill(Some(ItemStack::new(&reg,ITEM_CLAY_BALL,1)));
 assert_eq!(clay.craft_once(&recipes(),&reg),Some(ItemStack::new(&reg,ITEM_CLAY,1)));
 assert_eq!(crate::furnace::own_smelt_recipe(ITEM_CLAY_BALL).unwrap().output,ITEM_BRICK);
 let mut furnace=crate::furnace::FurnaceState::new();furnace.input=Some(drops[0]);furnace.fuel=Some(ItemStack::new(&reg,crate::item::ITEM_COAL,1));
 assert_eq!(furnace.tick(4.*crate::furnace::COOK_SECS,&reg),4);
 assert_eq!(furnace.output,Some(ItemStack::new(&reg,ITEM_BRICK,4)));assert!(furnace.input.is_none());
 assert!(crate::furnace::FurnaceKind::Smoker.recipe(ITEM_CLAY_BALL).is_none());
 let mut g=CraftingGrid::new(3,3);let mut actual=furnace.output.take().unwrap();for i in [0,2,4]{g.cells[i]=Some(ItemStack{count:1,..actual});actual.count-=1;}assert_eq!(actual.count,1);
 let mut wrong=g.clone();for i in [0,2,4]{wrong.cells[i]=Some(ItemStack::new(&reg,ITEM_STONE_BRICKS,1));}
 assert!(wrong.craft_once(&recipes(),&reg).is_none());
 assert_eq!(g.craft_once(&recipes(),&reg),Some(ItemStack::new(&reg,ITEM_FLOWER_POT,1)));
 for (i,plant) in Pot::PLANTS.into_iter().enumerate(){
  let at=IVec3::new(2+i as i32,162,8);w.set_block_quiet(at+IVec3::new(0,-1,0),STONE);assert!(place_qa(&mut w,at));
  let mut held=Some(ItemStack::new(&reg,plant,2));
  assert!(interact_qa(&mut w,at,&mut held,false,&reg));assert_eq!(held.unwrap().count,1);
  let pot=Pot::from_id(w.get_block(at)).unwrap();assert_eq!(pot.plant(),Some(plant));assert_eq!(reg.pick_item_for_block(pot.id()),Some(plant));
  assert!(!interact_qa(&mut w,at,&mut held,false,&reg));assert_eq!(held.unwrap().count,1);
  assert_eq!(pot.drops(&reg),vec![ItemStack::new(&reg,ITEM_FLOWER_POT,1),ItemStack::new(&reg,plant,1)]);
  held=None;assert!(interact_qa(&mut w,at,&mut held,false,&reg));assert_eq!(held,Some(ItemStack::new(&reg,plant,1)));assert_eq!(w.get_block(at),Pot::EMPTY.id());
  assert!(interact_qa(&mut w,at,&mut held,false,&reg));assert!(held.is_none());
 }
 assert!(Pot::from_id(BlockId(765)).is_none());assert!(Pot::from_id(BlockId(795)).is_none());
 let wet=IVec3::new(12,162,8);w.set_block_quiet(wet+IVec3::new(0,-1,0),STONE);w.set_block_quiet(wet,WATER);assert!(!place_qa(&mut w,wet));
 let mut other=World::new(QA_SEED);other.set_block_quiet(p,STONE);assert!(!place_qa(&mut other,p+IVec3::new(0,1,0)));
 let bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_CLAY_POTS));
 let reopened=save::game_from_bytes(&bytes).unwrap().world;
 for (i,plant) in Pot::PLANTS.into_iter().enumerate(){assert_eq!(Pot::from_id(reopened.get_block(IVec3::new(2+i as i32,162,8))).unwrap().plant(),Some(plant));}
 assert_eq!(save::world_to_bytes(&reopened),bytes);
 let footer=bytes.len()-12;let mut downgrade=bytes[..footer].to_vec();downgrade[4..8].copy_from_slice(&bytes[footer..footer+4]);let crc=crate::texpack::crc32(&downgrade).to_le_bytes();downgrade.extend_from_slice(&crc);assert!(save::game_from_bytes(&downgrade).is_err());
 println!("FLOWER_POT_CORE_QA_OK clay_drop4=1 silk=1 clay_craft=1 brick_smelt=1 recipe=1 wrong_brick=0 plants=8 recover=8 wet=0 ordinary=0 version=75 reopened=1 downgrade_refused=1");
}
