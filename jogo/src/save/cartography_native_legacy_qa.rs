//! Fixture only, independent of the cartography feature.
use super::*;
#[test]
fn cartography_native_legacy_mcq1_refusal(){
    let mut world=World::new(424201);
    world.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
    world.set_block_quiet(IVec3::new(1,149,1),crate::block::GOLD_BLOCK);
    let reg=ItemRegistry::new();assert!((65000..=65002).all(|x|reg.get(ItemId(x)).is_none()));
    let pos=Vec3::new(2.5,150.,2.5);let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,7));
    let native=game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,state)),&Default::default());
    assert!(game_from_bytes(&native).is_ok());
    let mut ordinary_refused=0;
    if let Some(input)=std::env::var_os("TECHCRAFT_QA_MCQ1_INPUT"){
        let input=std::path::PathBuf::from(input);let bytes=std::fs::read(&input).unwrap();assert!(bytes.starts_with(b"MCQ1"));
        assert!(game_from_bytes(&bytes).is_err());assert!(load_game(&input).is_err());ordinary_refused=1;
    }
    println!("CARTOGRAPHY_NATIVE_LEGACY_OK sha={} bytes={} ordinary_refused={ordinary_refused}",crate::updater::sha256_hex(&native),native.len());
}
