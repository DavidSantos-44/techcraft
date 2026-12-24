//! QA-only: assert the precise POT1 wrapper when natural clay is persisted
//! by an edited generated chunk. Do not weaken header to ">= expected".
use jogo_voxel::{block::CLAY,chunk::{Chunk,ChunkPos},save::{game_from_bytes,save_version_of,SaveError,SAVE_VERSION_CLAY_POTS},texpack::crc32,world::World};
use std::path::Path;

pub fn clay_cells(chunk: &Chunk) -> Vec<usize> {
    chunk.blocks().iter().enumerate().filter_map(|(i,&id)|(id==CLAY).then_some(i)).collect()
}
pub fn assert_pot1_legacy(
    path: &Path, inner: u32, cp:ChunkPos, generated_clay:&[usize], source:&World, reopened:&World
) -> Result<(),Box<dyn std::error::Error>> {
    assert!(generated_clay.len()>0,"natural clay expected in this seed");
    let src=source.chunk(cp).expect("edited generated chunk");
    assert!(src.edited);
    let retained=clay_cells(src);
    assert!(!retained.is_empty());
    assert!(retained.iter().all(|i|generated_clay.binary_search(i).is_ok()),"unexpected placed clay");
    let loaded=reopened.chunk(cp).expect("serialized edited chunk");
    assert!(loaded.edited);
    assert_eq!(clay_cells(loaded),retained);
    assert_eq!(loaded.blocks(),src.blocks(),"edited chunk bytes changed");
    let b=std::fs::read(path)?;
    assert_eq!(save_version_of(&b),Some(SAVE_VERSION_CLAY_POTS));
    let n=b.len();assert!(n>=20);
    assert_eq!(&b[n-8..n-4],b"POT1");
    assert_eq!(u32::from_le_bytes(b[n-12..n-8].try_into().unwrap()),inner);
    assert_eq!(crc32(&b[..n-4]).to_le_bytes(),b[n-4..]);
    // Alter only checksum; a valid outer header must still be refused.
    let mut bad=b.clone();bad[n-1]^=1;
    assert!(matches!(game_from_bytes(&bad),Err(SaveError::ChecksumMismatch)));
    // Genuine persisted clay requires the outer claim. Removing POT1,
    // restoring exact inner header and recomputing CRC must not pass.
    let mut stripped=b[..n-12].to_vec();
    stripped[4..8].copy_from_slice(&inner.to_le_bytes());
    stripped.extend_from_slice(&crc32(&stripped).to_le_bytes());
    assert_eq!(save_version_of(&stripped),Some(inner));
    assert!(matches!(game_from_bytes(&stripped),Err(SaveError::CorruptChunk)));
    println!("POT1_LEGACY_PREPARE_OK outer=75 inner={inner} generated_clay={} retained_clay={} exact_chunk=1 crc=1 no_claim_refused=1 bad_crc_refused=1",generated_clay.len(),retained.len());
    Ok(())
}
