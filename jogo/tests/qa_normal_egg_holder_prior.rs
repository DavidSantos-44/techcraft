use jogo_voxel::save;
#[test]fn normal_egg_holder_b1_prior_g81(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_EXPORT").unwrap());
    let ordinary=std::fs::read(root.join("holder-ordinary.dvxl")).unwrap();
    let signed=std::fs::read(root.join("holder-signed.dvxl")).unwrap();
    let stripped=std::fs::read(root.join("holder-signed-stripped.dvxl")).unwrap();
    assert!(save::game_from_bytes(&ordinary).is_ok());assert!(save::game_from_bytes(&signed).is_ok());assert!(save::game_from_bytes(&stripped).is_err());
    println!("NORMAL_EGG_HOLDER_B1_PRIOR_G81_OK ordinary_positive=1 signed_positive=1 stripped_refused=1");
}