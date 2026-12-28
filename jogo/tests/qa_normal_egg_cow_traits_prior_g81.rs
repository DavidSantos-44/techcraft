use jogo_voxel::save;
#[test]
fn normal_egg_finalized_b4b_prior_unscoped(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B4B_EXPORT").unwrap());
    for label in ["zero","marked","retired"]{for prefix in ["outer","stripped","forged-old"]{
        let raw=std::fs::read(root.join(format!("finalized-{prefix}-{label}.dvxl"))).unwrap();
        assert!(save::game_from_bytes(&raw).is_err(),"unscoped/old reader accepted {prefix}-{label}");
    }}
    let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_LEGACY_EXPORT").unwrap());
    for label in ["signed-seg1","ordinary-mixed-eco"]{
        assert!(save::game_from_bytes(&std::fs::read(old.join(format!("{label}.dvxl"))).unwrap()).is_ok(),"ordinary/signed positive {label}");
    }
    let b3=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3_EXPORT").unwrap());
    for name in ["ordinary-create.dvxl","ordinary-clean.dvxl"]{
        assert!(save::game_from_bytes(&std::fs::read(b3.join(name)).unwrap()).is_ok());
    }
    println!("NORMAL_EGG_B4B_UNSCOPED_OR_G81_OK full_stripped_forged9=1 zero_refused=1 ordinary_signed_positive4=1");
}
