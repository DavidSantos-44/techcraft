
#[test]
fn normal_egg_creative_two_prior_scope(){
    let v2=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_EXPORT").expect("actual V2 exports"));
    let v1=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_V1").expect("actual V1 exports"));
    let old=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_SURVIVAL").expect("actual B4C exports"));
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    let raw=|r:&std::path::Path,prefix:&str,label:&str|std::fs::read(r.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();
    let refused=||{
        let mut n=0;for label in ["two-zero","two-first","two-second"]{
            for prefix in ["outer","stripped","numeric","forged-old"]{
                assert!(game_from_bytes(&raw(&v2,prefix,label)).is_err(),"prior admitted V2 {prefix}-{label}");n+=1;
            }
        }assert_eq!(n,12);
    };
    {
        let _scope=begin_finalized_scope(instance).unwrap();refused();
        for label in ["zero","marked","marked-update"]{
            let b=raw(&old,"outer",label);let c=app_read(&b,instance).unwrap();
            assert_eq!(c.witness.total(),if label=="zero"{65}else{64});
            let (inner,l)=split(&b).unwrap();assert_eq!(raw_wrap(&inner,&l).unwrap(),b);
        }
    }
    #[cfg(feature="qa-normal-egg-creative-app")]
    {
        let _scope=begin_creative_scope(instance).unwrap();refused();
        for label in ["zero","marked","marked-update"]{
            let b=raw(&v1,"outer",label);let c=app_read(&b,instance).unwrap();
            assert_eq!(c.witness.total(),65);assert_eq!(c.body.highwater,if label=="zero"{0}else{1});
            let (inner,l)=split(&b).unwrap();assert_eq!(raw_wrap(&inner,&l).unwrap(),b);
            assert_eq!(game_from_bytes(&b).unwrap().player.unwrap().survival.mode,GameMode::Creative);
        }
        println!("NORMAL_EGG_CREATIVE_TWO_V1_PRIOR_OK V2_refused12_including_zero=1 actual_V1_positive3_exact_reencode=1");
    }
    #[cfg(not(feature="qa-normal-egg-creative-app"))] let _=v1;
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    {
        let h2=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_H2").expect("actual H2 export"));
        let _scope=begin_hopper_scope(instance).unwrap();refused();
        let b=raw(&h2,"outer","h2-slot4");let c=app_read(&b,instance).unwrap();
        assert_eq!(c.body.highwater,1);assert_eq!(c.witness.total(),64);assert!(c.h2_native.is_some());
        let (inner,l)=split(&b).unwrap();assert_eq!(raw_wrap(&inner,&l).unwrap(),b);
        println!("NORMAL_EGG_CREATIVE_TWO_H2_PRIOR_OK V2_refused12_including_zero=1 actual_H2_positive_exact_reencode=1");
    }
    println!("NORMAL_EGG_CREATIVE_TWO_PLAIN_PRIOR_OK V2_refused12_including_zero=1 actual_B4C_positive3_exact_reencode=1");
}
