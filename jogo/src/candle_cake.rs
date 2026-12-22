//! Bolo com uma vela seca, candidato isolado da bancada de velas.
//! Java 1.21.1 CandleCakeBlock: LIT, getCandleCakeFromCandle,
//! isHittingCandle, onUse, onUseWithItem, getComparatorOutput.
//! https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/CandleCakeBlock.html
//! O bolo inteiro no comparator = 14, cada fatia −2 (Mojang).
//! https://www.minecraft.net/en-us/article/taking-inventory--redstone-comparator
use crate::{block::{BlockId,CAKE},world::World,math::IVec3,survival::SurvivalState};

pub const FIRST:u16=811;
pub const LAST:u16=812;
pub const fn id(lit:bool)->BlockId{BlockId(FIRST+lit as u16)}
pub fn lit(block:BlockId)->Option<bool>{match block.0{FIRST=>Some(false),LAST=>Some(true),_=>None}}
pub fn is_candle_cake(block:BlockId)->bool{lit(block).is_some()}
pub fn supported(w:&World,p:IVec3)->bool{let below=p+IVec3::new(0,-1,0);w.is_resident(below)&&w.is_solid(below)}
pub fn decorate(w:&mut World,p:IVec3)->bool{
 if !crate::candle::qa_scope(w)||!w.is_resident(p)||w.get_block(p)!=CAKE||!supported(w,p){return false;}
 w.set_block(p,id(false));true
}
pub fn set_lit(w:&mut World,p:IVec3,want:bool)->bool{
 if !crate::candle::qa_scope(w)||!w.is_resident(p)||lit(w.get_block(p))!=Some(!want){return false;}
 w.set_block(p,id(want));true
}
/// A chamada bem-sucedida representa a primeira fatia e uma única
/// vela recuperável pelo chamador. Bolo mordido nunca ganha outra.
pub fn eat(w:&mut World,player:&mut SurvivalState,p:IVec3)->bool{
 let current=w.get_block(p);
 if !crate::candle::qa_scope(w)||!is_candle_cake(current){return false;}
 crate::cake::consume_slice(w,player,p,current,0)
}
pub fn boxes()->Vec<([f32;3],[f32;3])>{
 // Base de bolo já aprovada. Envelope da vela é aproximado, como
 // o piloto seco, até medir a hitbox Java; modelo visual é local.
 vec![([1./16.,0.,1./16.],[15./16.,0.5,15./16.]),
      ([7./16.,0.5,7./16.],[9./16.,15./16.,9./16.])]
}
/// Compara bolo comum e bolo inteiro com vela só no cenário assinado.
/// A extensão de 14 para o bolo com vela é hipótese QA coerente com
/// a fatia inteira (valor exato de CandleCakeBlock ainda não auditado).
pub fn qa_comparator(w:&World,block:BlockId)->Option<u8>{
 let bites=if is_candle_cake(block){0}else{crate::block::cake_bites(block)?};
 crate::candle::qa_scope(w).then_some((7-bites)*2)
}

#[cfg(test)]
#[test]
fn candle_cake_core_qa_support_first_bite_and_comparator(){
 use crate::{block::{STONE,AIR,cake_block,comparator_block,comparator_state},survival::GameMode,redstone::Redstone};
 let mut w=World::new(crate::candle::QA_SEED);crate::candle::mark_arena(&mut w);
 let p=IVec3::new(8,150,8);let below=p+IVec3::new(0,-1,0);let cmp=p+IVec3::new(1,0,0);
 w.set_block_quiet(below,STONE);assert!(crate::cake::place(&mut w,p));
 w.set_block_quiet(cmp,comparator_block(2,false,0));
 let mut red=Redstone::new();red.notify(p);
 for _ in 0..5{red.tick(&mut w,0.05);}
 assert_eq!(comparator_state(w.get_block(cmp)).unwrap().output,14);
 assert!(decorate(&mut w,p));assert!(!decorate(&mut w,p));assert!(set_lit(&mut w,p,true));assert!(!set_lit(&mut w,p,true));assert_eq!(w.get_light(p).1,3);
 let mut player=SurvivalState::new();player.mode=GameMode::Survival;
 assert!(!eat(&mut w,&mut player,p));assert_eq!(w.get_block(p),id(true));
 player.hunger=14.;player.saturation=2.;assert!(eat(&mut w,&mut player,p));
 assert_eq!(w.get_block(p),cake_block(1).unwrap());assert_eq!(player.hunger,16.);assert!((player.saturation-2.4).abs()<0.001);
 assert_eq!(w.get_light(p).1,0);assert!(!decorate(&mut w,p));assert!(!eat(&mut w,&mut player,p));
 red.notify(p);for _ in 0..5{red.tick(&mut w,0.05);}
 assert_eq!(comparator_state(w.get_block(cmp)).unwrap().output,12);
 let mut ordinary=World::new(1);ordinary.set_block_quiet(below,STONE);ordinary.set_block_quiet(p,CAKE);
 assert!(!decorate(&mut ordinary,p));assert_eq!(ordinary.get_block(p),CAKE);
 w.set_block_quiet(p,AIR);assert!(!decorate(&mut w,p));
 println!("CANDLE_CAKE_CORE_OK attach=1 duplicate=0 light=3 full_hunger_refusal=1 bite=1 hunger=2 saturation=0.4 comparator=14_to_12 remnant=1 normal_refused=1");
}
