use jogo_voxel::{save,item::{ItemId,ItemName,ItemRegistry,ITEM_SEEDS,ITEM_IRON_PICKAXE,ITEM_STONE},math::IVec3,survival::GameMode};
#[test]
fn normal_egg_creative_two_prior_unscoped(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_EXPORT").expect("actual creative export"));
    let control=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_PLAIN").expect("actual H3 non-egg native export"));
    let registry=std::env::var("TC_NORMAL_EGG_CREATIVE_TWO_REGISTRY").expect("registry expectation");
    let decoder=std::env::var("TC_NORMAL_EGG_CREATIVE_TWO_OCC").expect("native OCC1 decoder expectation");
    let profile=std::env::var("TC_NORMAL_EGG_CREATIVE_TWO_PROFILE").expect("exact reader profile name");
    assert!(matches!(registry.as_str(),"on"|"off"));
    assert!(matches!(decoder.as_str(),"positive"|"unsupported"));
    assert_eq!(ItemRegistry::new().get(ItemId(5001)).is_some(),registry=="on");
    // These are independent axes. Authorized main already includes OCC1
    // and NWC1 via main-consolidada despite having no egg catalog.
    assert_eq!(cfg!(feature="qa-slime-occupation-native"),decoder=="positive","{profile} OCC1 capability");
    assert_eq!(cfg!(feature="qa-native-world-clock"),decoder=="positive","{profile} NWC1 capability");
    let mut refused=0;
    for label in ["two-zero","two-first","two-second"]{
        for prefix in ["outer","stripped","numeric","forged-old"]{
            let b=std::fs::read(root.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();
            assert!(save::game_from_bytes(&b).is_err(),"unscoped admitted {prefix}-{label}");refused+=1;
        }
    }
    assert_eq!(refused,12);
    let occ=u32::from_le_bytes(*b"OCC1");
    let source=root.join("ordinary-create.dvxl");let b=std::fs::read(&source).unwrap();
    assert_eq!(save::save_version_of(&b),Some(occ));
    let ordinary=if decoder=="unsupported"{
        assert!(matches!(save::game_from_bytes(&b),Err(save::SaveError::UnsupportedVersion(v)) if v==occ));
        "unsupported_exact_OCC1"
    }else{
        let g=save::game_from_bytes(&b).unwrap();
        let p=g.player.unwrap();assert_eq!(p.survival.mode,GameMode::Creative);assert_eq!(p.survival.use_counter,0);
        assert!(g.world.farm_records().is_empty());
        "positive_OCC1"
    };
    assert_eq!(std::fs::read(&source).unwrap(),b);
    // Exact original native positive produced by the unchanged H3 author:
    // no clock wrapper, no private owner, no egg item or registry needed.
    // Re-encode the decoded native state through that same normal writer.
    let plain_path=control.join("ordinary-non-egg-native.dvxl");
    let plain=std::fs::read(&plain_path).unwrap();
    assert_eq!(save::save_version_of(&plain),Some(u32::from_le_bytes(*b"HPC1")));
    let g=save::game_from_bytes(&plain).unwrap();
    assert_eq!(g.base_seed,73);assert_eq!(g.others.len(),2);
    let p=IVec3::new(-33,169,18);
    let node=&g.tech.kinetic.nodes[&p];let slots=node.common_hopper_slots().unwrap();
    assert!(slots[0].is_none()&&slots[2].is_none()&&slots[4].is_none());
    let seeds=slots[1].unwrap();let pick=slots[3].unwrap();
    assert_eq!((seeds.item,seeds.count,seeds.name),(ITEM_SEEDS,7,ItemName::new("Sementes")));
    assert_eq!((pick.item,pick.count,pick.durability),(ITEM_IRON_PICKAXE,1,Some(22)));
    assert_eq!(node.hopper_cooldown,6);assert_eq!(g.tech.kinetic.nodes.len(),1);
    assert!(g.world.farm_records().is_empty()&&g.others.iter().all(|d|d.world.farm_records().is_empty()));
    assert_eq!(g.world.drop_records().len(),1);
    assert_eq!((g.world.drop_records()[0].stack.item,g.world.drop_records()[0].stack.count),(ITEM_STONE,7));
    let extras=save::SaveExtras{furnaces:&g.furnaces,chests:&g.chests,button_timers:&g.button_timers,enchanting:&g.enchanting,anvils:&g.anvils,
        tech:Some(&g.tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let others:Vec<_>=g.others.iter().map(|d|save::SaveExtras{furnaces:&d.furnaces,chests:&d.chests,button_timers:&d.button_timers,
        enchanting:&d.enchanting,anvils:&d.anvils,tech:Some(&d.tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None}).collect();
    let refs:Vec<_>=g.others.iter().zip(&others).map(|(d,e)|(&d.world,e)).collect();
    let again=save::game_to_bytes_dimensions(g.base_seed,&g.world,g.player.as_ref(),&extras,&refs);
    assert!(again==plain,"ordinary HPC native re-encode changed: sizes {} vs {}, first differing byte {:?}",again.len(),plain.len(),again.iter().zip(&plain).position(|(a,b)|a!=b));
    assert_eq!(std::fs::read(&plain_path).unwrap(),plain);
    println!("NORMAL_EGG_CREATIVE_TWO_PRIOR_UNSCOPED_OK profile={profile} registry={registry} occ={decoder} nwc={decoder} creative_refused12=1 ordinary_create={ordinary} exact_H3_plain_native_fields=1 exact_native_reencode=1 source_unchanged=1");
}
