use jogo_voxel::save;
#[test]
fn normal_egg_stock_checkpoint_b3b_prior_g81(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3B_EXPORT").unwrap());
    for label in ["first","second","zero"]{for prefix in ["outer","stripped"]{
        let raw=std::fs::read(root.join(format!("stock-{prefix}-{label}.dvxl"))).unwrap();
        assert!(save::game_from_bytes(&raw).is_err(),"G81 accepted {prefix}-{label}");
    }}
    assert!(save::game_from_bytes(&std::fs::read(root.join("ordinary-create.dvxl")).unwrap()).is_ok());
    let b3=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3_EXPORT").unwrap());
    let b3a=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3A_EXPORT").unwrap());
    for p in [b3.join("ordinary-create.dvxl"),b3.join("ordinary-clean.dvxl"),b3a.join("ordinary-clean-digital.dvxl")]{
        assert!(save::game_from_bytes(&std::fs::read(p).unwrap()).is_ok());
    }
    println!("NORMAL_EGG_B3B_PRIOR_G81_OK full_stripped6=1 zero_anchor_refused=1 ordinary_actual4_positive=1");
}
