#![cfg(not(feature="qa-nether-lava-save"))]
//! A lib is compiled as a normal dependency of this integration test:
//! even a mistaken feature selection must not admit the diagnostic IDs.
use jogo_voxel::{
    block::{fluid_info, BlockId, BlockRegistry, LAVA},
    dimension::Dimension,
    fluid::FluidSystem,
    math::IVec3,
    world::World,
};

#[test]
fn diagnostic_lava_ids_not_present_in_runtime_library() {
    let reg = BlockRegistry::new();
    assert_eq!(reg.len(),941);
    for raw in 975..=981 { assert_eq!(fluid_info(BlockId(raw)),None); }
    let mut world=World::new_dimension(7,Dimension::Infernal);
    let source=IVec3::new(8,100,8);
    for x in 0..=16 { for z in 0..=16 {
        world.set_block_quiet(IVec3::new(x,99,z),jogo_voxel::block::STONE);
    }}
    world.set_block_quiet(source,LAVA);
    let mut f=FluidSystem::new();
    f.notify(source);
    for _ in 0..180 {f.tick(&mut world,0.05);}
    assert!(jogo_voxel::block::is_lava(world.get_block(source+IVec3::new(3,0,0))));
    assert!(world.get_block(source+IVec3::new(4,0,0)).is_air());
    println!("LAVA_LEVELS_RUNTIME_OFF_OK registry=941 ids_absent=7 nether_legacy=3");
}
