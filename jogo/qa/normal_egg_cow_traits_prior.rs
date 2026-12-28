// Appended to exact older private readers. No modifications to their decoder.
#[test]
fn normal_egg_finalized_b4b_prior_scope(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B4B_EXPORT").unwrap());
    #[cfg(feature="qa-normal-egg-stock-checkpoint")]
    let _scope=b3b_scope(0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128).unwrap();
    #[cfg(not(feature="qa-normal-egg-stock-checkpoint"))]
    let _scope=fixture().unwrap();
    for label in ["zero","marked","retired"]{for prefix in ["outer","stripped","forged-old"]{
        let raw=std::fs::read(root.join(format!("finalized-{prefix}-{label}.dvxl"))).unwrap();
        assert!(game_from_bytes(&raw).is_err(),"old private reader accepted {prefix}-{label}");
    }}
    #[cfg(feature="qa-normal-egg-stock-checkpoint")]
    {
        let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3B_EXPORT").unwrap());
        for (label,total,rows) in [("first",65,4),("second",65,2),("zero",0,0)]{
            let raw=std::fs::read(old.join(format!("stock-outer-{label}.dvxl"))).unwrap();
            let(witness,_)=b3b_read(&raw,0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5).unwrap();
            assert_eq!(witness.total(),total);
            if label!="second"{assert_eq!(witness.len(),rows);}else{assert!(witness.len()>=rows);}
        }
        println!("NORMAL_EGG_B4B_PRIOR_B3B_OK new_full_stripped_forged9=1 old_stock_positive3=1");
    }
    #[cfg(not(feature="qa-normal-egg-stock-checkpoint"))]
    {
        let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_LEGACY_EXPORT").unwrap());
        for label in ["neo1-zero","neo1-pending","signed-seg1","ordinary-mixed-eco"]{
            assert!(game_from_bytes(&std::fs::read(old.join(format!("{label}.dvxl"))).unwrap()).is_ok(),"old positive {label}");
        }
        println!("NORMAL_EGG_B4B_PRIOR_COW_OK new_full_stripped_forged9=1 old_neo1_signed_ordinary_positive4=1");
    }
}
