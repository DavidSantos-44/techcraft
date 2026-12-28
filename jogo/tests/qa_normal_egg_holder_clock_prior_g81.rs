use jogo_voxel::save;
#[test]fn normal_egg_holder_b2c_prior_g81(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_CLOCK_PRIOR").unwrap());
    for label in ["active","inactive","zero"]{for prefix in ["outer","stripped"]{
        let raw=std::fs::read(root.join(format!("clock-{prefix}-{label}.dvxl"))).unwrap();
        assert!(save::game_from_bytes(&raw).is_err(),"G81 accepted {prefix}-{label}");
    }}
    let legacy=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_CLOCK_LEGACY_OUT").unwrap());
    for n in ["legacy-nwc.dvxl","legacy-nwc-hpc.dvxl"]{
        assert!(save::game_from_bytes(&std::fs::read(legacy.join(n)).unwrap()).is_ok(),"{n}");
    }
    println!("NORMAL_EGG_HOLDER_B2C_PRIOR_G81_OK full_stripped6=1 zero_anchor_refused=1 ordinary_NWC_HPC_positive=2");
}
