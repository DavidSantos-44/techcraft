use jogo_voxel::{block::{BlockId,LAVA,LAVA_FLOWING,STONE,WATER},dimension::Dimension,math::IVec3,save,world::World};
fn crc32(b:&[u8])->u32{
    let mut c=!0u32;for &x in b{c^=u32::from(x);for _ in 0..8{c=(c>>1)^(0xedb88320&0u32.wrapping_sub(c&1));}}!c
}
#[test]
fn legacy_bytes_and_unknown_ids_never_become_air(){
    let mut w=World::new_dimension(7,Dimension::Infernal);
    for (i,b) in [STONE,LAVA,LAVA_FLOWING,BlockId(125),BlockId(126),WATER].into_iter().enumerate(){
        w.set_block_quiet(IVec3::new(-2+i as i32,100,-1),b);
    }
    let b=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&b),Some(16));
    assert!(save::world_from_bytes(&b).is_ok());
    let crc=u32::from_le_bytes(b[b.len()-4..].try_into().unwrap());
    println!("LAVA_V113_LEGACY_BYTES len={} crc={:08x} version=16",b.len(),crc);
    let mut forged=b.clone();forged.truncate(forged.len()-4);forged[4..8].copy_from_slice(&113u32.to_le_bytes());
    let crc=crc32(&forged);forged.extend_from_slice(&crc.to_le_bytes());assert!(save::world_from_bytes(&forged).is_err());
    let path=std::env::temp_dir().join(format!("tc-qa-lava-legacy-{}.dvxl",std::process::id()));
    let _=std::fs::remove_file(&path);save::save_world(&w,&path).unwrap();let prior=std::fs::read(&path).unwrap();
    for raw in [941,974,975,981,982,65535]{
        w.set_block_quiet(IVec3::new(8,100,8),BlockId(raw));
        assert!(save::world_from_bytes(&save::world_to_bytes(&w)).is_err());
        assert!(save::save_world(&w,&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),prior);
    }
    std::fs::remove_file(path).unwrap();
    println!("LAVA_V113_LEGACY_REJECT_OK unknown=6 malformed113=1 unchanged=1");
}
