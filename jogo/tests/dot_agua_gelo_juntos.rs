use jogo_voxel::{block::{ICE,WATER},chunk::ChunkPos,generation::{generate_chunk,SEA_LEVEL},math::{IVec3,Vec3},meshing::camera_underwater,perf::WaterViewFog,world::World};
#[test]
fn oceano_real_encoberto_e_mar_aberto_selecionam_nevoa_dentro_apenas() {
 for (seed,cp,top) in [
    (10972397103727567392,ChunkPos::new(-16,-24),ICE),
    (0,ChunkPos::new(-64,-64),WATER),
 ] {
   let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
   let (ox,oz)=cp.origin();
   for z in [1,8,14] {for x in [1,8,14] {
     let (wx,wz)=(ox+x,oz+z);
     assert_eq!(w.get_block(IVec3::new(wx,SEA_LEVEL,wz)),top);
     for y in [SEA_LEVEL as f32-0.25,SEA_LEVEL as f32-1.25] {
       let eye=Vec3::new(wx as f32+0.5,y,wz as f32+0.5);
       let cell=eye.block_pos();assert_eq!(w.get_block(cell),WATER);
       assert!(camera_underwater(|[x,y,z]|w.get_block(IVec3::new(x,y,z)),eye));
       let (sky,block)=w.get_light(cell);
       let f=WaterViewFog::from_light(sky,block,1.,false);
       assert!(f.end<=30. && f.color[2]>f.color[0]);
     }
     assert!(!camera_underwater(|[x,y,z]|w.get_block(IVec3::new(x,y,z)),
       Vec3::new(wx as f32+0.5,SEA_LEVEL as f32+1.25,wz as f32+0.5)));
   }}
 }
}
