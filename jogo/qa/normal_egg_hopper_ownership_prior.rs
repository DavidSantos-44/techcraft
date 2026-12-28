// Appended only to exact prior B4B/B4D private finalized readers.
// H1 introduces no persistent Hopper locator: returned stock is old format.
#[test]
fn normal_egg_hopper_ownership_h1_prior_scope(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_H1_EXPORT").unwrap());
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128;
    let full=std::fs::read(root.join("app-outer-h1-returned.dvxl")).unwrap();
    assert!(game_from_bytes(&full).is_err());
    let _scope=begin_finalized_scope(instance).unwrap();
    let(g,l)=read_owned(&full).unwrap();assert_eq!(l.body.highwater,1);assert_eq!(l.body.claims.len(),1);assert_eq!(l.rows.len(),4);
    assert_eq!(l.rows.iter().map(|r|u32::from(r.stack.count)).sum::<u32>(),64);
    let nodes:Vec<_>=g.tech.kinetic.nodes.values().filter(|n|n.common_hopper_slots().is_some()).collect();
    assert!(nodes.len()>=2);
    assert!(nodes.iter().all(|n|n.common_hopper_slots().unwrap().into_iter().flatten().all(|s|spawn_egg::catalog_by_item(s.item).is_none())));
    assert!(nodes.iter().any(|n|n.hopper_cooldown==8&&n.common_hopper_slots()==Some([None;5])));
    assert!(nodes.iter().any(|n|matches!(n.hopper_cooldown,0|6)&&n.common_hopper_slots().unwrap().iter().all(Option::is_some)));
    #[cfg(feature="qa-normal-egg-finalized-app")]
    {let c=app_read(&full,instance).unwrap();assert_eq!(c.witness.total(),64);assert_eq!(c.body.highwater,1);assert_eq!(c.body.live.len(),1);}
    for prefix in ["stripped","forged-old"]{
        let raw=std::fs::read(root.join(format!("app-{prefix}-h1-returned.dvxl"))).unwrap();
        assert!(game_from_bytes(&raw).is_err());
    }
    println!("NORMAL_EGG_H1_PRIOR_OWNED_OK old_nohopper_profile_positive=1 native_HPC_non_egg_and_old_anchor_refusals=1");
}
