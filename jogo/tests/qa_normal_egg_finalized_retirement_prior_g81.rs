use jogo_voxel::save;
#[test]
fn normal_egg_finalized_retirement_b4d_prior_unscoped(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B4D_EXPORT").unwrap());
    for label in ["zero","marked","marked-update","retired"]{for prefix in ["outer","stripped","forged-old"]{
        let raw=std::fs::read(root.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();
        assert!(save::game_from_bytes(&raw).is_err(),"unscoped/old reader accepted actual {prefix}-{label}");
    }}
    assert!(save::game_from_bytes(&std::fs::read(root.join("ordinary-create.dvxl")).unwrap()).is_ok());
    let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_LEGACY_EXPORT").unwrap());
    for label in ["signed-seg1","ordinary-mixed-eco"]{
        assert!(save::game_from_bytes(&std::fs::read(old.join(format!("{label}.dvxl"))).unwrap()).is_ok(),"ordinary/signed positive {label}");
    }
    println!("NORMAL_EGG_B4D_UNSCOPED_OR_G81_OK actual_full_stripped_forged12=1 zero_marked_refused=1 ordinary_signed_positive3=1");
}
