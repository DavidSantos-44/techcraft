use jogo_voxel::{
    block::{fluid_block, FluidKind, STONE, WATER, WATER_FALLING},
    chunk::{Chunk,ChunkPos},
    math::IVec3,
    meshing::{mesh_snapshot_sections,ChunkSnapshot,Vertex},
    texture::{TILE_WATER,WATER_FLOW_FACE_FLAG},
    world::World,
};

#[test]
fn queda_real_na_costura_usa_sprite_adequado_sem_face_dupla() {
    let west=ChunkPos::new(0,0);
    let east=ChunkPos::new(1,0);
    let mut world=World::new(0);
    world.insert_chunks_batch(vec![Chunk::new(west),Chunk::new(east)]);
    for (x,y,z,id) in [
        (15,53,8,STONE), (15,54,8,WATER),
        (16,54,8,fluid_block(FluidKind::Water,1,false)),
        (16,53,8,WATER_FALLING),(16,52,8,WATER_FALLING),
        (16,51,8,STONE),(17,52,8,fluid_block(FluidKind::Water,1,false)),
    ] { world.set_block_quiet(IVec3::new(x,y,z),id); }
    let mesh = |pos| {
        let chunk = world.chunk(pos).unwrap();
        let snap = ChunkSnapshot::capture_world(chunk,&world,None);
        mesh_snapshot_sections(&snap,&world.registry)
    };
    let m1=mesh(west); let m2=mesh(east);
    let is_water=|v:&Vertex| v.tile & 65535 == u32::from(TILE_WATER);
    let edge = |ms:&[jogo_voxel::meshing::Mesh]| {
        let mut edge:Vec<_>=ms.iter().flat_map(|m|&m.transparent_vertices).filter(|v|
            is_water(v) && v.normal[1] > 0.0 && v.position[0] == 16.0 &&
            (54.0..55.1).contains(&v.position[1]))
            .map(|v|(v.position[2],v.position[1])).collect();
        edge.sort_by(|x,y|x.0.total_cmp(&y.0));
        edge
    };
    let a=edge(&m1); let b=edge(&m2);
    assert_eq!(a,b,"rampa descontínua na divisa: {a:?} {b:?}");
    assert_eq!(a.len(),2);
    let faces=m1.iter().chain(&m2).flat_map(|m|m.transparent_vertices.chunks_exact(4)).collect::<Vec<_>>();
    assert!(!faces.iter().any(|quad| quad.iter().all(|v|
        is_water(v) && v.position[0]==16.0 && v.normal[0].abs()==1.0 && v.position[1] >=54.0
    )),"face d'água escondida naquela junta");
    assert!(faces.iter().any(|quad| quad.iter().all(|v|
        is_water(v) && v.normal == [0.0,0.0,-1.0] && v.position[2] == 8.0 &&
        (53.0..=54.0).contains(&v.position[1]) &&
        v.tile & WATER_FLOW_FACE_FLAG != 0 && v.uv.iter().all(|value| (0.0..=0.5).contains(value))
    )),"a lateral da queda deve usar water_flow de cima para baixo");
}
