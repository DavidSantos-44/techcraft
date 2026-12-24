use jogo_voxel::{block::{self,BlockId,STONE},dimension::Dimension,math::IVec3,save,world::World};
#[test]
fn no_binding_never_accepts_v113(){
    let mut w=World::new_dimension(113975981,Dimension::Infernal);
    assert_eq!(w.registry.len(),941);
    for raw in 975..=981{assert!(block::fluid_info(BlockId(raw)).is_none());}
    #[cfg(feature="qa-nether-lava-save")]
    {
        assert!(!w.enable_nether_lava_qa());
        let p=IVec3::new(2,20,2);
        assert_eq!(w.set_block_quiet(p,BlockId(975)),BlockId::AIR);
        assert_eq!(w.chunk_count(),0);
    }
    w.set_block_quiet(IVec3::new(1,20,1),STONE);
    let mut bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(16));
    assert!(save::game_from_bytes(&bytes).is_ok());let tail=bytes.len()-4;
    bytes[4..8].copy_from_slice(&113u32.to_le_bytes());
    let crc=jogo_voxel::texpack::crc32(&bytes[..tail]);
    bytes[tail..].copy_from_slice(&crc.to_le_bytes());assert!(save::game_from_bytes(&bytes).is_err());
    println!("LAVA_RUNTIME_LIBRARY_OFF_OK registry=941 v113=refused ids=7");
}
