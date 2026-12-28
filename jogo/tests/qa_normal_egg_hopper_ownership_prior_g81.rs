use jogo_voxel::save;
#[test]
fn normal_egg_hopper_ownership_h1_prior_unscoped(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_H1_EXPORT").unwrap());
    for prefix in ["outer","stripped","forged-old"]{
        let raw=std::fs::read(root.join(format!("app-{prefix}-h1-returned.dvxl"))).unwrap();
        assert!(save::game_from_bytes(&raw).is_err());
    }
    assert!(save::game_from_bytes(&std::fs::read(root.join("ordinary-create.dvxl")).unwrap()).is_ok());
    println!("NORMAL_EGG_H1_PRIOR_UNSCOPED_OK returned_private_full_stripped_forged_refused=1 ordinary_positive=1");
}
