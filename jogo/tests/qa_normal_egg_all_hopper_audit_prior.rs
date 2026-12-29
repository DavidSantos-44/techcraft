use jogo_voxel::{save,item::{ItemId,ItemRegistry},math::IVec3};
#[test]
fn normal_egg_all_hopper_audit_prior_unscoped(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_ALL_HOPPER_AUDIT_EXPORT").expect("actual scratch fixtures"));
    let mode=std::env::var("TC_NORMAL_EGG_ALL_HOPPER_AUDIT_REGISTRY").expect("expected registry on/off");
    let registered=ItemRegistry::new().get(ItemId(5001)).is_some();
    assert_eq!(registered,match mode.as_str(){"on"=>true,"off"=>false,_=>panic!("registry mode")});
    let p=IVec3::new(-33,169,18);
    let mut accepted=0;
    for (name,count,slot) in [("anchorless-tail1",1,1),("anchorless-tail2",1,2),("anchorless-tail3",1,3),("anchorless-tail4",1,4),
        ("anchorless-all64",64,4),("anchorless-all65",65,4)]{
        let raw=std::fs::read(root.join(format!("{name}.dvxl"))).unwrap();
        match save::game_from_bytes(&raw){
            Ok(g)=>{
                assert!(registered,"unregistered Cow admitted");
                let s=g.tech.kinetic.nodes[&p].common_hopper_slots().unwrap();
                assert!(s[0].is_none());assert_eq!(s[slot].unwrap().item,ItemId(5001));
                assert_eq!(s.iter().flatten().filter(|s|s.item==ItemId(5001)).map(|s|u32::from(s.count)).sum::<u32>(),count);
                assert_eq!(g.tech.kinetic.nodes[&p].hopper_cooldown,6);assert!(g.world.farm_records().is_empty());
                accepted+=1;
            }
            Err(e)=>{assert!(!registered,"registered anchorless legacy behavior changed: {name} {e:?}");}
        }
    }
    assert_eq!(accepted,if registered{6}else{0});
    for kind in ["live","zero"]{
        for prefix in ["full","stripped","numeric"]{
            let raw=std::fs::read(root.join(format!("marked-{kind}-{prefix}-negative.dvxl"))).unwrap();
            assert!(save::game_from_bytes(&raw).is_err(),"unscoped marked {kind} {prefix}");
        }
    }
    let slot0=std::fs::read(root.join("slot0-stripped.dvxl")).unwrap();assert!(save::game_from_bytes(&slot0).is_err());
    let raw=std::fs::read(root.join("ordinary-non-egg-native.dvxl")).unwrap();
    let g=save::game_from_bytes(&raw).unwrap();let s=g.tech.kinetic.nodes[&p].common_hopper_slots().unwrap();
    assert!(s[0].is_none()&&s[2].is_none()&&s[4].is_none());assert_eq!(s[1].unwrap().count,7);
    assert!(s[1].unwrap().name.is_some());assert_eq!(s[3].unwrap().durability,Some(22));
    assert_eq!(g.tech.kinetic.nodes[&p].hopper_cooldown,6);
    println!("NORMAL_EGG_ALL_HOPPER_PRIOR_UNSCOPED_OK registry={mode} anchorless_accepted={accepted} marked_full_strip_numeric6_refused=1 slot0_refused=1 ordinary_non_egg=1");
}
