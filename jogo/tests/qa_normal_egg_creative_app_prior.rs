use jogo_voxel::{save,item::{ItemId,ItemRegistry},survival::GameMode};
#[test]
fn normal_egg_creative_app_prior_unscoped(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_EXPORT").expect("actual creative export"));
    let mode=std::env::var("TC_NORMAL_EGG_CREATIVE_REGISTRY").expect("registry expectation");
    assert_eq!(ItemRegistry::new().get(ItemId(5001)).is_some(),mode=="on");
    let mut refused=0;
    for label in ["zero","marked","marked-update"]{
        for prefix in ["outer","stripped","numeric","forged-old"]{
            let b=std::fs::read(root.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();
            assert!(save::game_from_bytes(&b).is_err(),"unscoped admitted {prefix}-{label}");refused+=1;
        }
    }
    assert_eq!(refused,12);
    let b=std::fs::read(root.join("ordinary-create.dvxl")).unwrap();let g=save::game_from_bytes(&b).unwrap();
    assert_eq!(g.player.unwrap().survival.mode,GameMode::Creative);
    assert!(g.world.farm_records().is_empty());
    println!("NORMAL_EGG_CREATIVE_PRIOR_UNSCOPED_OK registry={mode} creative_refused12=1 exact_ordinary_create_positive=1");
}
