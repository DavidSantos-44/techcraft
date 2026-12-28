
// Appended unchanged to exact older scoped reader modules in B3B CI.
#[test]
fn normal_egg_stock_checkpoint_b3b_prior_scope(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3B_EXPORT").unwrap());
    #[cfg(feature="qa-normal-egg-holder-clock")]
    let _scope=begin_clock_scope(0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128).unwrap();
    #[cfg(not(feature="qa-normal-egg-holder-clock"))]
    let _scope=fixture().unwrap();
    for label in ["first","second","zero"]{for prefix in ["outer","stripped"]{
        let raw=std::fs::read(root.join(format!("stock-{prefix}-{label}.dvxl"))).unwrap();
        assert!(game_from_bytes(&raw).is_err(),"prior scoped reader accepted {prefix}-{label}");
    }}
    assert!(game_from_bytes(&std::fs::read(root.join("ordinary-create.dvxl")).unwrap()).is_ok());
    let b3=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3_EXPORT").unwrap());
    for n in ["ordinary-create.dvxl","ordinary-clean.dvxl"]{
        assert!(game_from_bytes(&std::fs::read(b3.join(n)).unwrap()).is_ok());
    }
    println!("NORMAL_EGG_B3B_PRIOR_SCOPE_OK full_stripped6=1 zero_anchor_refused=1 ordinary_actual3_positive=1");
}
