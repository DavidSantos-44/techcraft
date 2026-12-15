use jogo_voxel::{
    block::{gate_block,OAK_FENCE,COBBLESTONE_WALL},
    chunk::ChunkPos,
    math::IVec3,
    meshing::mesh_chunk_with_models,
    save::{world_from_bytes,world_to_bytes},
    world::World,
};
const Y:i32=80;
// Última coluna do chunk esquerdo, primeiro voxel no direito.
fn p(x:i32,z:i32)->IVec3 { IVec3::new(x,Y,z) }

#[test]
fn vizinho_leste_so_liga_ao_portao_que_cruza_a_costura() {
    for fence in [OAK_FENCE,COBBLESTONE_WALL] {
        let mut w=World::new(42);
        w.set_block_quiet(p(15,8),fence);
        w.set_block_quiet(p(16,8),gate_block(false,2));
        let w=world_from_bytes(&world_to_bytes(&w)).unwrap();
        let c=w.chunk(ChunkPos::new(0,0)).unwrap();
        let mesh=mesh_chunk_with_models(c,&w.registry,|p|w.get_block(p),|_|(15,0),None);
        let x_max=mesh.vertices.iter().map(|v|v.position[0]).fold(f32::NEG_INFINITY,f32::max);
        let collision_border=w.collision_boxes(p(15,8)).iter().any(|b|b.max.x==16.);
        assert!(x_max<16. && !collision_border,
            "portão leste/oeste não recebe braço vindo de oeste: x_max={x_max}, colisão na borda={collision_border}; id={fence:?}");
    }
}

#[test]
fn pontas_ligam_nos_dois_eixos_aberto_ou_fechado_apos_trocar_vizinho() {
    use jogo_voxel::block::{connector_connects,shape_boxes};
    use jogo_voxel::block::facing_offset;
    for open in [false,true] {
        for facing in 0..4 {
            let id=gate_block(open,facing);
            let long=if facing<2 {0}else{2};
            let panel=shape_boxes(id);
            let has_face=|axis,positive|panel.iter().any(|(a,b):&([f32;3],[f32;3])|{
                let exact=if positive {b[axis]==1.} else {a[axis]==0.};
                exact && a[1]==0. && b[1]==1.
            });
            assert!(has_face(long,false) && has_face(long,true));
            assert!(!has_face(2-long,false) && !has_face(2-long,true));
            for dir in 0..4 {
                let expected=(dir>=2)==(facing<2);
                assert_eq!(connector_connects(id,false,dir),expected);
                let (dx,dz)=facing_offset(dir);
                let fx=if dx>0{15}else if dx<0{16}else{7};
                let fz=if dz>0{15}else if dz<0{16}else{7};
                let mut w=World::new(3);
                let fence=p(fx,fz);
                let gate=p(fx+dx,fz+dz);
                w.set_block_quiet(fence,OAK_FENCE);
                w.set_block_quiet(gate,id);
                let chunk=w.chunk(ChunkPos::from_world(fx,fz)).unwrap();
                let reaches_border=|w:&World|{
                    let m=mesh_chunk_with_models(chunk,&w.registry,|p|w.get_block(p),|_|(15,0),None);
                    let edge=(if dir>=2 {fx+(dx>0) as i32}else{fz+(dz>0) as i32}) as f32;
                    m.vertices.iter().any(|v|v.position[if dir>=2 {0}else{2}]==edge)
                };
                assert_eq!(reaches_border(&w),expected);
                let mut back=world_from_bytes(&world_to_bytes(&w)).unwrap();
                let gp=ChunkPos::from_world(gate.x,gate.z);
                let cold=back.remove_chunk(gp).unwrap();
                assert!(!reaches_border(&back));
                back.insert_chunk(cold);
                assert_eq!(reaches_border(&back),expected);
                assert_eq!(back.collision_boxes(gate).is_empty(),open);
            }
        }
    }
}
