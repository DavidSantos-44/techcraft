//! Java 1.21.1 ordinary Overworld monster light predicate only.
//! No placement, entity initialization, or native scheduler activation.
use crate::slime_spawn::NaturalDraws;
#[derive(Clone,Copy,Debug)]
pub(crate) struct Light{pub sky:u8,pub block:u8,pub sky_darken:u8,pub thunder:bool,pub peaceful:bool}
impl Light{
    /// None means unsupported data/draw, distinct from an ordinary refusal.
    /// The sky test consumes a draw even when raw sky is zero, before the
    /// block-light rejection; only survivors consume the uniform 0..7.
    pub(crate) fn natural(self,rng:&mut impl NaturalDraws)->Option<bool>{
        if self.sky>15||self.block>15||self.sky_darken>15{return None;}
        if self.peaceful{return Some(false);}
        let sky=rng.bounded(32)?;if sky>=32{return None;}
        if u32::from(self.sky)>sky||self.block>0{return Some(false);}
        let darken=if self.thunder{10}else{self.sky_darken};
        let light=self.block.max(self.sky.saturating_sub(darken));
        let draw=rng.bounded(8)?;if draw>=8{return None;}
        Some(u32::from(light)<=draw)
    }
}
#[cfg(test)]
struct Draws{values:std::collections::VecDeque<u32>,bounds:Vec<u32>}
#[cfg(test)]
impl Draws{fn new(v:impl IntoIterator<Item=u32>)->Self{Self{values:v.into_iter().collect(),bounds:Vec::new()}}}
#[cfg(test)]
impl NaturalDraws for Draws{
    fn unit(&mut self)->Option<f32>{panic!("monster light never consumes float directly")}
    fn bounded(&mut self,n:u32)->Option<u32>{self.bounds.push(n);self.values.pop_front()}
}
#[test]
fn monster_light_native_exact_draw_order_and_boundaries(){
    let mut rows=0;
    for sky in 0..16{for darken in 0..16{for block in [0,1,15]{for thunder in [false,true]{for first in 0..32{for second in 0..8{
        let context=Light{sky,block,sky_darken:darken,thunder,peaceful:false};let mut r=Draws::new([first,second]);
        let raw=i32::from(sky)-if thunder{10}else{i32::from(darken)};
        let pass=u32::from(sky)<=first&&block==0&&raw.max(0)as u32<=second;
        assert_eq!(context.natural(&mut r),Some(pass));
        if u32::from(sky)>first||block>0{assert_eq!(r.bounds,[32]);assert_eq!(r.values.len(),1);}else{assert_eq!(r.bounds,[32,8]);assert!(r.values.is_empty());}
        rows+=1;
    }}}}}}
    let context=Light{sky:0,block:0,sky_darken:11,thunder:false,peaceful:true};let mut r=Draws::new([]);assert_eq!(context.natural(&mut r),Some(false));assert!(r.bounds.is_empty());
    let context=Light{peaceful:false,..context};assert_eq!(context.natural(&mut Draws::new([32])),None);assert_eq!(context.natural(&mut Draws::new([31,8])),None);
    assert_eq!(rows,393216);println!("MONSTER_LIGHT_NATIVE_DRAW_OK rows={rows} peace_no_draw=1 sky_first=1 block_short_circuit=1 thunder10=1");
}
#[test]
fn monster_light_native_actual_world_light_edits(){
    use crate::{world::World,chunk::{Chunk,ChunkPos},math::IVec3,block::{STONE,GLOWSTONE,AIR}};
    let cp=ChunkPos::new(-1,0);let mut w=World::new(81);w.insert_chunk(Chunk::new(cp));
    let at=IVec3::new(-8,150,8);w.set_block_quiet(at+IVec3::new(0,-1,0),STONE);w.relight_area(cp);
    let input=|w:&World,thunder|{let(sky,block)=w.get_light(at);Light{sky,block,sky_darken:11,thunder,peaceful:false}};
    let old=input(&w,false);assert_eq!((old.sky,old.block),(15,0));
    assert_eq!(old.natural(&mut Draws::new([15,4])),Some(true));assert_eq!(old.natural(&mut Draws::new([14,7])),Some(false));
    assert_eq!(input(&w,true).natural(&mut Draws::new([31,4])),Some(false));assert_eq!(input(&w,true).natural(&mut Draws::new([31,5])),Some(true));
    let lamp=at+IVec3::new(1,0,0);w.set_block(lamp,GLOWSTONE);w.relight_area(cp);let lit=input(&w,false);assert!(lit.block>0);
    let mut rng=Draws::new([31]);assert_eq!(lit.natural(&mut rng),Some(false));assert_eq!(rng.bounds,[32]);
    w.set_block(lamp,AIR);w.relight_area(cp);assert_eq!(input(&w,false).natural(&mut Draws::new([31,4])),Some(true));
    println!("MONSTER_LIGHT_NATIVE_WORLD_OK sky=15 block_zero=1 thunder=1 actual_lamp_refused=1 removed=1");
}
