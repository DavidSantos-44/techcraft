//! Current-generator coverage only, not universal palette approval.
//! Exact prior 12 seed/chunk corpus; no unknown fallback.
use crate::{cartography_world_sample::{sample_column,SampleError},chunk::ChunkPos,world::World};
#[test]
fn mge_current_generated_coverage_diagnostic(){
    let mut known=0usize;let mut unknown=std::collections::BTreeMap::new();
    for (seed,x,z) in [(7,0,0),(7,9,-17),(91,-11,9),(721,-90,123),(7,-6,-17),(7,11,11),(303,90,-120),(7,-1,0),(7,4,4),(42,-60,24),(99,7,-9),(99,30,30)]{
        let mut w=World::new(seed);w.insert_chunk(crate::generation::generate_chunk(seed,ChunkPos::new(x,z)));
        for lx in 0..16{for lz in 0..16{
            match sample_column(&w,x*16+lx,z*16+lz){
                Ok(_)=>known+=1,
                Err(SampleError::UnknownBlock(b))=>*unknown.entry(b.0).or_insert(0usize)+=1,
                Err(e)=>panic!("unexpected native sample error {e:?}"),
            }
        }}
        assert_eq!(w.chunk_count(),1);
    }
    assert_eq!(known+unknown.values().sum::<usize>(),3072);
    println!("MGE_CURRENT_COVERAGE known={known} total=3072 unknown={unknown:?} no_guess=1 ordinary_coverage={}",u8::from(unknown.is_empty()));
}
