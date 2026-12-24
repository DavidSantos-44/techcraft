use jogo_voxel::{
    block::{fluid_block,FluidKind,STONE,WATER,WATER_FALLING},
    chunk::{Chunk,ChunkPos},
    math::IVec3,
    meshing::{mesh_snapshot_sections,ChunkSnapshot},
    texture::{self,TILE_WATER,WATER_FLOW_FACE_FLAG},
    world::World,
};

// Coordenadas e níveis da bancada do tesselator original: fonte, bordo,
// queda vertical de três blocos com água acima, saída em leque.
#[test]
fn lamina_na_queda_nao_espelha_o_sprite_nos_quatro_lados() {
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(0);
    w.insert_chunk(Chunk::new(cp));
    for x in 5..=7 {for z in 7..=9 {w.set_block_quiet(IVec3::new(x,8,z),STONE);}}
    for x in 8..=10 {for z in 7..=9 {w.set_block_quiet(IVec3::new(x,5,z),STONE);}}
    let water = |level| fluid_block(FluidKind::Water,level,false);
    for (x,y,z,id) in [
        (6,9,8,WATER),(7,9,8,water(1)),(8,9,8,water(2)),(8,8,8,WATER_FALLING),
        (8,7,8,WATER_FALLING),(8,6,8,WATER_FALLING),(9,6,8,water(1)),
        (10,6,8,water(2)),(9,6,9,water(2)),
    ] {
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }
    let snap=ChunkSnapshot::capture_world(w.chunk(cp).unwrap(),&w,None);
    let m=mesh_snapshot_sections(&snap,&w.registry);
    let faces:Vec<_>=m.iter().flat_map(|s|s.transparent_vertices.chunks_exact(4))
        .filter(|q|q[0].tile&65535 == u32::from(TILE_WATER)).collect();
    assert_eq!(faces.len(),31,"31 faces distintas da água, sem duplicar as costas");
    let mut side_count=0;
    for q in faces {
        let [nx,ny,nz]=q[0].normal;
        if ny!=0. {continue;}
        side_count+=1;
        let axis=if nx==0.{0}else{2};
        let u0=q.iter().map(|v|v.position[axis]).fold(f32::MAX,f32::min);
        let u1=q.iter().map(|v|v.position[axis]).fold(f32::MIN,f32::max);
        assert_eq!(u1-u0,1.);
        for v in q {
            // No envelope original a +X e -Z o U cresce com Z/X,
            // e nos lados contrários decresce.
            let t=v.position[axis]-u0;
            let expected=0.5*if nx<0.||nz>0.{1.-t}else{t};
            assert_eq!(v.uv[0],expected,"posição {:?}, normal {:?}",v.position,v.normal);
            assert_ne!(v.tile&WATER_FLOW_FACE_FLAG,0);
        }
    }
    assert_eq!(side_count,25);
}

#[test]
fn shader_da_lamina_usa_alpha_original_e_nao_fresnel_do_lago() {
    let s=jogo_voxel::shaders::world_shader();
    let g=naga::front::wgsl::parse_str(s).unwrap();
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(),naga::valid::Capabilities::all())
        .validate(&g).unwrap();
    assert!(s.contains("tex.a * select(in.color.a, 1.0, tile == 11u && flowing_water)"));
    assert!(s.contains("in.normal.y > 0.5 && !flowing_water"));
    assert!(s.contains("vec3<f32>(0.0, 1.0, 0.0), flowing_top"));
    assert!(s.contains("in.normal.x < -0.5 || in.normal.z > 0.5"));
    assert!(s.contains("grad_x.x = -grad_x.x;") && s.contains("grad_y.x = -grad_y.x;"));
    let atlas=texture::generate_atlas();
    let start=|l| l as usize * (texture::TILE_SIZE*texture::TILE_SIZE*4) as usize;
    let x=start(texture::TILE_WATER_FLOW_BASE);
    let y=start(texture::TILE_WATER);
    assert_eq!(&atlas[x..x+3],&atlas[y..y+3],"mesmo pixel procedural no quadro 0");
    assert_eq!(atlas[x+3],(u16::from(atlas[y+3])*4/5) as u8,"alpha residual somente no fallback");
    let still=start(texture::TILE_WATER_STILL_BASE);
    assert_eq!(&atlas[still..still+4],&atlas[y..y+4],"água parada sem mudança");
}
