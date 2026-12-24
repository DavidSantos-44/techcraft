#![cfg(not(feature="qa-camaras"))]
#[test]
fn omen_stage_normal_recusa(){
    let Some(path)=std::env::var_os("TECHCRAFT_TEST_OMEN_STAGE_NATIVE")else{return;};
    let raw=std::fs::read(path).unwrap();assert!(jogo_voxel::save::game_from_bytes(&raw).is_err());
    let items=jogo_voxel::item::ItemRegistry::new();assert!(items.get(jogo_voxel::item::ItemId(1105)).is_none());
    println!("OMEN_STAGE_NORMAL_OFF_OK save_refused=1 item_absent=1");
}
