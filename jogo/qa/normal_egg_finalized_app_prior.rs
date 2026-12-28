// Appended unchanged to exact older private readers; actual B4C saves.
#[test]
fn normal_egg_finalized_app_b4c_prior_scope(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B4C_EXPORT").unwrap());
    #[cfg(feature="qa-normal-egg-stock-checkpoint")]
    let _scope=b3b_scope(0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128).unwrap();
    #[cfg(not(feature="qa-normal-egg-stock-checkpoint"))]
    let _scope=fixture().unwrap();
    for label in ["zero","marked","marked-update"]{for prefix in ["outer","stripped","forged-old"]{
        let raw=std::fs::read(root.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();
        assert!(game_from_bytes(&raw).is_err(),"old private reader accepted actual {prefix}-{label}");
    }}
    assert!(game_from_bytes(&std::fs::read(root.join("ordinary-create.dvxl")).unwrap()).is_ok());
    #[cfg(feature="qa-normal-egg-stock-checkpoint")]
    {
        let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3B_EXPORT").unwrap());
        for (label,total) in [("first",65),("second",65),("zero",0)]{
            let raw=std::fs::read(old.join(format!("stock-outer-{label}.dvxl"))).unwrap();
            assert_eq!(b3b_read(&raw,0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5).unwrap().0.total(),total);
        }
        println!("NORMAL_EGG_B4C_PRIOR_B3B_OK actual_full_stripped_forged9=1 old_stock3_and_ordinary_positive=1");
    }
    #[cfg(not(feature="qa-normal-egg-stock-checkpoint"))]
    {
        let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_LEGACY_EXPORT").unwrap());
        for label in ["neo1-zero","neo1-pending","signed-seg1","ordinary-mixed-eco"]{
            assert!(game_from_bytes(&std::fs::read(old.join(format!("{label}.dvxl"))).unwrap()).is_ok(),"old positive {label}");
        }
        println!("NORMAL_EGG_B4C_PRIOR_COW_OK actual_full_stripped_forged9=1 old_neo1_signed_ordinary_positive4=1");
    }
}
