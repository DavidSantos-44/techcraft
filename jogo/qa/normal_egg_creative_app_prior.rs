
#[test]
fn normal_egg_creative_app_prior_scope(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_EXPORT").expect("actual creative export"));
    let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_SURVIVAL").expect("actual old Survival export"));
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    let raw=|r:&std::path::Path,prefix:&str,label:&str|std::fs::read(r.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();
    let mut refused=0;
    {
        let _scope=begin_finalized_scope(instance).unwrap();
        for label in ["zero","marked","marked-update"]{
            for prefix in ["outer","stripped","numeric","forged-old"]{
                let b=raw(&root,prefix,label);assert!(game_from_bytes(&b).is_err(),"prior scope admitted {prefix}-{label}");refused+=1;
            }
            let b=raw(&old,"outer",label);let c=app_read(&b,instance).unwrap();
            assert_eq!(c.witness.total(),if label=="zero"{65}else{64});
            assert_eq!(c.body.highwater,if label=="zero"{0}else{1});
            let (base,l)=split(&b).unwrap();assert_eq!(raw_wrap(&base,&l).unwrap(),b);
            assert_eq!(game_from_bytes(&b).unwrap().player.unwrap().survival.mode,GameMode::Survival);
        }
    }
    assert_eq!(refused,12);
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    {
        let h2=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_H2").expect("actual H2 export"));
        let _scope=begin_hopper_scope(instance).unwrap();
        for label in ["zero","marked","marked-update"]{for prefix in ["outer","stripped","numeric","forged-old"]{
            assert!(game_from_bytes(&raw(&root,prefix,label)).is_err());
        }}
        let b=raw(&h2,"outer","h2-slot4");let c=app_read(&b,instance).unwrap();
        assert_eq!(c.body.highwater,1);assert_eq!(c.witness.total(),64);assert!(c.h2_native.is_some());
        let (base,l)=split(&b).unwrap();assert_eq!(raw_wrap(&base,&l).unwrap(),b);
        println!("NORMAL_EGG_CREATIVE_H2_PRIOR_OK creative_refused12=1 actual_h2_slot4_positive=1 exact_native_reencode=1");
    }
    println!("NORMAL_EGG_CREATIVE_PRIOR_SCOPE_OK creative_refused12=1 old_actual_zero_live64_update64_positive3=1 exact_reencode3=1");
}
