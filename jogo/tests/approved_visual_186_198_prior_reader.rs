//! Actual mixed native witness produced by the combined profile, read
//! unchanged by the exact pre-visual G57 feature set.
#![cfg(feature="qa-horse-life-native")]
#[test]
fn approved_visual_186_198_prior_reader_actual_six_envelopes(){
    use jogo_voxel::{save,math::IVec3,block::{oriented_hopper,COMPOSTER},common_hopper::HopperFacing};
    let Some(path)=std::env::var_os("TECHCRAFT_G56_SIX_ENVELOPE_WITNESS")else{return;};
    let path=std::path::Path::new(&path);
    let bytes=std::fs::read(path).unwrap();
    let g=save::load_game(path).unwrap();
    assert_eq!(g.base_seed,73);
    let p=IVec3::new(-33,169,18);
    assert_eq!(g.world.get_block(p),oriented_hopper(HopperFacing::East));
    assert_eq!(g.world.get_block(p+IVec3::new(1,0,0)),COMPOSTER);
    assert_eq!(g.world.horse_records().len(),1);
    assert_eq!(g.world.horse_records()[0].id,1);
    assert_eq!(g.village_mobs.iter().filter(|m|m.id==99&&m.creeper_charged&&m.health==7.&&m.vel.x==1.).count(),1);
    assert_eq!(std::fs::read(path).unwrap(),bytes);
    println!("ASTRA_10_PRIOR_G57_READER_OK actual_six_envelopes=1 horse=1 oriented_hopper=1 charged=1 save_bytes_intact=1");
}
