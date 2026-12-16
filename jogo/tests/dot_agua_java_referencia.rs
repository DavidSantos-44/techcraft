use jogo_voxel::{
    block::{AIR, BlockId, FluidKind, STONE, WATER, fluid_info},
    chunk::{Chunk, ChunkPos}, fluid::FluidSystem, math::IVec3, world::World,
};

fn fixture(holes: &[(i32, i32)]) -> (World, FluidSystem, IVec3) {
    let mut world = World::new(0);
    world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    let src = IVec3::new(8, 34, 8);
    for z in 2..=14 {
        for x in 2..=14 {
            world.set_block_quiet(IVec3::new(x, 33, z), STONE);
            world.set_block_quiet(IVec3::new(x, 29, z), STONE);
        }
    }
    for &(x,z) in holes { world.set_block_quiet(IVec3::new(x, 33, z), AIR); }
    world.set_block_quiet(src, WATER);
    let mut f = FluidSystem::new();
    f.notify(src);
    (world, f, src)
}
fn tick(world: &mut World, f: &mut FluidSystem, count: usize) {
    for _ in 0..count { let _ = f.tick(world, 0.05); }
}
fn sides(world: &World, p: IVec3) -> [BlockId; 4] {
    [IVec3::new(-1,0,0),IVec3::new(1,0,0),IVec3::new(0,0,-1),IVec3::new(0,0,1)].map(|d| world.get_block(p+d))
}

#[test]
fn abertura_imediata_tem_prioridade_e_coluna_chega_ao_piso() {
    let (mut world, mut f, p) = fixture(&[(9,8),(8,10)]);
    tick(&mut world, &mut f, 6);
    let [w,e,n,s] = sides(&world,p);
    assert_eq!([w,n,s],[AIR;3]);
    assert_eq!(fluid_info(e),Some((FluidKind::Water,1,false)));
    tick(&mut world, &mut f, 31);
    for y in 30..=33 {
        assert_eq!(fluid_info(world.get_block(IVec3::new(9,y,8))), Some((FluidKind::Water,1,true)));
    }
}

#[test]
fn empates_e_piso_plano_nao_escolhem_lado_arbitrario() {
    let (mut world, mut f, p) = fixture(&[(6,8),(10,8)]);
    tick(&mut world, &mut f, 6);
    let [w,e,n,s] = sides(&world,p);
    assert_eq!([n,s],[AIR;2]);
    assert_eq!(fluid_info(w),Some((FluidKind::Water,1,false)));
    assert_eq!(w,e);
    let (mut world, mut f, p) = fixture(&[]);
    tick(&mut world, &mut f, 6);
    assert!(sides(&world,p).iter().all(|&b| fluid_info(b)==Some((FluidKind::Water,1,false))));
}

#[test]
fn cachoeira_gerada_nao_carimba_agua_caindo_avulsa_nas_margens() {
    use jogo_voxel::generation::generate_chunk;
    const SEED: u64 = 10972397103727567392;
    // Seis células de margem sem qualquer contato de face na #150.
    // Inclui X=368, cuja direção oeste cruza um chunk.
    for (x,y,z) in [(389,179,-232),(388,178,-232),(387,177,-232),
                    (386,176,-232),(370,152,-224),(368,149,-223)] {
        let chunk = generate_chunk(SEED, ChunkPos::from_world(x,z));
        assert_eq!(chunk.get(x.rem_euclid(16),y,z.rem_euclid(16)), AIR,"margem {x},{y},{z}");
    }
    // A faixa central da cachoeira atravessa a costura materialmente.
    let west = generate_chunk(SEED, ChunkPos::from_world(383,-232));
    let east = generate_chunk(SEED, ChunkPos::from_world(384,-232));
    assert!((129..=220).any(|y|
        jogo_voxel::block::is_water(west.get(15,y,8))
        && jogo_voxel::block::is_water(east.get(0,y,8))));
}

#[test]
fn janela_de_descida_igual_a_rotina_original() {
    // Medido no FlowingFluid Minecraft Java 1.21.1 com piso idêntico:
    // uma abertura a 2, 5 e 6 voxels da fonte custa 1, 4 e 1000 (ausente).
    let (mut world, mut f, p) = fixture(&[(13,8)]);
    tick(&mut world, &mut f, 6);
    let [w,e,n,s] = sides(&world,p);
    assert_eq!([w,n,s],[AIR;3]);
    assert_eq!(fluid_info(e),Some((FluidKind::Water,1,false)));
    let (mut world, mut f, p) = fixture(&[(14,8)]);
    tick(&mut world, &mut f, 6);
    assert!(sides(&world,p).iter().all(|&b| fluid_info(b)==Some((FluidKind::Water,1,false))));
}
