//! Proposed stable IDs in the currently unused gap before bookshelf
//! state IDs. Not registered in normal or preview worlds; the future
//! signed state carrier must implement explicit read/write guards.
use super::*;
use crate::block::{BlockId,BlockRegistry,AIR};
const FIRST:u16=3710;
const STEM_COUNT:u16=64;
const FLOWER_COUNT:u16=6;
const LAST:u16=FIRST+STEM_COUNT+FLOWER_COUNT-1;
fn encode(c:Cell)->Option<BlockId>{
    Some(BlockId(match c{
        Cell::Stem(mask @ 0..=63)=>FIRST+u16::from(mask),
        Cell::Flower(age @ 0..=5)=>FIRST+STEM_COUNT+u16::from(age),
        _=>return None,
    }))
}
fn decode(id:BlockId)->Option<Cell>{
    let n=id.0.checked_sub(FIRST)?;
    match n{0..=63=>Some(Cell::Stem(n as u8)),64..=69=>Some(Cell::Flower((n-64)as u8)),_=>None}
}
#[test]
fn end_chorus_proposed_ids_are_disjoint_unregistered(){
    let registry=BlockRegistry::new();let mut seen=std::collections::BTreeSet::new();
    for mask in 0..64{
        let cell=Cell::Stem(mask);let id=encode(cell).unwrap();assert!(seen.insert(id));assert_eq!(decode(id),Some(cell));
        assert!(shape(decode(id).unwrap(),false).is_some());
    }
    for age in 0..6{
        let cell=Cell::Flower(age);let id=encode(cell).unwrap();assert!(seen.insert(id));assert_eq!(decode(id),Some(cell));
        assert!(shape(decode(id).unwrap(),true).is_some());
    }
    assert_eq!((FIRST,LAST,seen.len()),(3710,3779,70));
    for id in seen{
        let def=registry.get(id);
        assert!(!def.solid&&!def.opaque&&def.drop.is_none(),"existing ID collision {}",id.0);
    }
    for outside in [AIR,BlockId(3703),BlockId(3780),BlockId(3800),BlockId(u16::MAX),crate::block::CHORUS_STEM,crate::block::CHORUS_FLOWER]{assert!(decode(outside).is_none());}
    assert!(encode(Cell::Stem(64)).is_none()&&encode(Cell::Flower(6)).is_none());
    println!("END_CHORUS_STATE_ID_PROPOSAL_OK range={FIRST}..={LAST} states=70 existing_unregistered=1 normal_off=1");
}
