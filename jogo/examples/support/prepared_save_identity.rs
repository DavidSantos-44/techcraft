//! Exact legacy preparer identity, including one *proven* conditional
//! outer profile. A generated chunk edited by a fixture is serialized
//! in full; the new natural seagrass claim must not be hidden by deleting
//! it or comparing "version >= expected".
use jogo_voxel::{save::{game_from_bytes,save_version_of},tartaruga::{is_egg,SEAGRASS},texpack::crc32,world::World};

pub fn assert_legacy_or_persisted_seagrass(bytes:&[u8],expected:u32,world:&World,loaded_version:u32){
    assert_eq!(save_version_of(bytes),Some(loaded_version),"loaded profile and serialized header");
    let mut seagrass=0u32;
    for chunk in world.chunks().filter(|c|c.edited){
        for &id in chunk.blocks(){
            assert!(!is_egg(id),"fixture unexpectedly claims turtle eggs");
            if id==SEAGRASS{seagrass+=1;}
        }
    }
    if seagrass==0 {
        assert_eq!(save_version_of(bytes),Some(expected),"no seagrass: exact original profile");
        return;
    }
    // V116 has a precisely sized TAR1/footer, not an arbitrary wrapper.
    assert_eq!(save_version_of(bytes),Some(116));
    assert!(bytes.len()>=8+20+12+4);
    let n=bytes.len();
    assert_eq!(crc32(&bytes[..n-4]).to_le_bytes(),bytes[n-4..]);
    assert_eq!(&bytes[n-8..n-4],b"TARF");
    assert_eq!(&bytes[n-16..n-12],&20u32.to_le_bytes());
    assert_eq!(&bytes[n-12..n-8],&expected.to_le_bytes(),"exact underlying legacy profile");
    let start=n-36;
    assert_eq!(&bytes[start..start+4],b"TAR1");
    assert_eq!(&bytes[start+4..start+8],&0u32.to_le_bytes(),"no turtle item claims");
    assert_eq!(&bytes[start+8..start+12],&crc32(&[]).to_le_bytes());
    assert_eq!(&bytes[start+12..start+16],&0u32.to_le_bytes(),"no turtle entity claims");
    assert_eq!(&bytes[start+16..start+20],&seagrass.to_le_bytes(),"precise edited seagrass claim");
    // A genuinely old-reader-shaped body is refused, not silently
    // accepted as the old format despite the new block IDs.
    let mut bare=bytes[..start].to_vec();
    bare[4..8].copy_from_slice(&expected.to_le_bytes());
    bare.extend_from_slice(&crc32(&bare).to_le_bytes());
    assert!(game_from_bytes(&bare).is_err(),"legacy body without seagrass certificate accepted");
    println!("PREPARED_SEAGRASS_SCOPE_OK outer=116 inner={expected} seagrass={seagrass} bare_refused=1");
}
