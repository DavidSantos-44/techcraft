//! Vela seca comum, bancada QA isolada. Sem água/bolo/corantes/partículas.
//! Mojang: https://www.minecraft.net/en-us/article/taking-inventory--candle
//! Java 1.17 changelog: exige suporte ao colocar, conserva após removê-lo.
//! https://feedback.minecraft.net/hc/en-us/articles/4402626897165-Minecraft-Caves-Cliffs-Part-1-1-17-Java
//! Yarn 1.21.1 CandleBlock: CANDLES, LIT, WATERLOGGED, STATE_TO_LUMINANCE.
//! A geometria visível usa o modelo local; hitbox/apoio parcial são
//! candidatos conservadores até auditoria das formas Java sem JAR.
use crate::{block::{BlockId,AIR},world::World,math::IVec3,dimension::Dimension};
pub const FIRST:u16=803;
pub const LAST:u16=810;
pub const QA_SEED:u64=87001;
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(1,141,1),crate::block::GOLD_BLOCK),(IVec3::new(2,141,1),crate::block::EMERALD_BLOCK),(IVec3::new(3,141,1),crate::block::DIAMOND_BLOCK)];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for(p,id)in MARKERS{w.set_block_quiet(p,id);}}
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{pub count:u8,pub lit:bool}
impl State{
 pub fn from_id(id:BlockId)->Option<Self>{let n=id.0.checked_sub(FIRST)?;(n<8).then_some(Self{count:(n/2+1)as u8,lit:n%2!=0})}
 pub fn id(self)->BlockId{assert!((1..=4).contains(&self.count));BlockId(FIRST+(self.count as u16-1)*2+self.lit as u16)}
 pub fn emission(self)->u8{if self.lit{self.count*3}else{0}}
 pub fn props(self)->Vec<(&'static str,&'static str)>{vec![("candles",["1","2","3","4"][self.count as usize-1]),("lit",if self.lit{"true"}else{"false"}),("waterlogged","false")]}
 pub fn selection(self)->([f32;3],[f32;3]){
  // Envelope conservador da bancada, não alegado como hitbox vanilla.
  let (a,b)=if self.count==1{(7.,9.)}else{(4.,12.)};
  ([a/16.,0.,a/16.],[b/16.,7./16.,b/16.])
 }
}
pub fn is_candle(id:BlockId)->bool{State::from_id(id).is_some()}
pub fn supported(w:&World,p:IVec3)->bool{
 let below=p+IVec3::new(0,-1,0);
 if !w.is_resident(below)||!w.is_solid(below){return false;}
 let id=w.get_block(below);
 // Superfícies plenas, incluindo laje superior; apoios centrais
 // estreitos (cerca/muro) ficam fora do piloto até prova Java.
 crate::block::is_full_cube(id)||crate::block::shape_boxes(id).into_iter().any(|(lo,hi)|lo[0]==0.&&lo[2]==0.&&hi==[1.;3])
}
pub fn place(w:&mut World,p:IVec3)->bool{
 if !qa_scope(w)||!w.is_resident(p)||!supported(w,p){return false;}
 let id=w.get_block(p);
 let state=if id==AIR{State{count:1,lit:false}}else if let Some(mut s)=State::from_id(id){if s.count>=4{return false;}s.count+=1;s}else{return false;};
 w.set_block(p,state.id());
 true
}
pub fn light(w:&mut World,p:IVec3,lit:bool)->bool{
 // CanBeLit recebe apenas BlockState na Java 1.21.1; apoio é regra de colocação.
 if !qa_scope(w)||!w.is_resident(p){return false;}
 let Some(mut s)=State::from_id(w.get_block(p))else{return false;};
 if s.lit==lit{return false;}s.lit=lit;w.set_block(p,s.id());true
}

#[cfg(test)]
#[test]
fn candle_core_qa_recipe_stack_light_relight_support_drops(){
 use crate::{block::{STONE,WOOD_SLAB_TOP,WOOD_SLAB_BOTTOM,GLOWSTONE},item::{ItemRegistry,ItemStack,ITEM_CANDLE,ITEM_HONEYCOMB,ITEM_STRING},crafting::{CraftingGrid,recipes},survival::block_drops_with};
 let items=ItemRegistry::new();let mut g=CraftingGrid::new(2,2);
 g.cells[0]=Some(ItemStack::new(&items,ITEM_STRING,1));g.cells[2]=Some(ItemStack::new(&items,ITEM_HONEYCOMB,1));
 assert_eq!(g.craft_once(&recipes(),&items),Some(ItemStack::new(&items,ITEM_CANDLE,1)));assert!(g.cells.iter().all(Option::is_none));
 let mut w=World::new(QA_SEED);mark_arena(&mut w);let p=IVec3::new(8,150,8);
 let below=p+IVec3::new(0,-1,0);let neighbor=p+IVec3::new(1,0,0);
 assert!(!place(&mut w,p));w.set_block_quiet(below,WOOD_SLAB_BOTTOM);assert!(!place(&mut w,p));
 w.set_block_quiet(below,WOOD_SLAB_TOP);assert!(supported(&w,p));w.set_block_quiet(below,STONE);
 for count in 1..=4{
   assert!(place(&mut w,p));let s=State{count,lit:false};assert_eq!(w.get_block(p),s.id());
   assert!(light(&mut w,p,true));let lit=State{count,lit:true};assert_eq!(w.registry.get(lit.id()).emission,count*3);
   assert_eq!(w.get_light(p).1,count*3);assert_eq!(w.get_light(neighbor).1,count*3-1);
   assert!(!light(&mut w,p,true));assert!(light(&mut w,p,false));assert_eq!(w.get_light(neighbor).1,0);
   let stacks=block_drops_with(None,s.id(),w.registry.get(s.id()),p,None,&items,None,false);
   assert_eq!(stacks,vec![ItemStack::new(&items,ITEM_CANDLE,count)]);
   assert_eq!(items.item_for_block(lit.id()),Some(ITEM_CANDLE));
 }
 assert!(!place(&mut w,p));assert!(light(&mut w,p,true));
 let glow=p+IVec3::new(4,0,0);w.set_block(glow,GLOWSTONE);let control=w.get_light(glow).1;
 assert!(light(&mut w,p,false));assert_eq!(w.get_light(glow).1,control);assert_eq!(control,15);
 let mut ordinary=World::new(1);ordinary.set_block_quiet(below,STONE);assert!(!place(&mut ordinary,p));
 println!("CANDLE_CORE_QA_OK recipe=1 count=4 light=3,6,9,12 ray_neighbor=2,5,8,11 off=0 glow=15 support=3 ordinary_refused=1");
}
