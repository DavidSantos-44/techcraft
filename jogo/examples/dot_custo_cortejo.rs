use jogo_voxel::{block::GRASS,breeding::{advance,feed},item::ITEM_WHEAT,math::{IVec3,Vec3},mobs::{Mob,MobKind},world::World};
use std::{hint::black_box,time::Instant};
fn main(){
 let mut world=World::new(1);
 for z in 0..16{for x in 0..16{world.set_block_quiet(IVec3::new(x,80,z),GRASS);}}
 for lovers in [0usize,16,64]{
  let demo:Vec<_>=(0..96).map(|i|{
   let mut m=Mob::new(MobKind::Sheep,Vec3::new(1.5+(i%12) as f32,81.,1.5+(i/12) as f32),(i as u64)*2+1);
   if i<lovers{assert!(feed(&mut m,ITEM_WHEAT,0));}
   m
  }).collect();
  let mut samples=Vec::new();
  for _ in 0..192{
   let mut mobs=demo.clone();
   let t=Instant::now();
   black_box(advance(&mut mobs,&world,1,true)); // só aproximação, antes de cruzar
   samples.push(t.elapsed().as_secs_f64()*1e6);
  }
  samples.sort_by(f64::total_cmp);
  println!("{lovers}/96 alimentados, preparação e vizinhos P50 {:.3} P95 {:.3} max {:.3} us / tick VM; {} B/Mob",
   samples[96],samples[182],samples[191],std::mem::size_of::<Mob>());
 }
}
