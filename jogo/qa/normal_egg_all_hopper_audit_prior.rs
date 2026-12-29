// Appended into exact H1 prior finalized checkout only. No native code changes.
#[test]
fn normal_egg_all_hopper_audit_h1_prior_plain(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_ALL_HOPPER_AUDIT_EXPORT").expect("actual audit exports"));
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128;
    let _scope=begin_finalized_scope(instance).unwrap();
    for kind in ["live","zero"]{
        for prefix in ["full","stripped","numeric"]{
            let raw=std::fs::read(root.join(format!("marked-{kind}-{prefix}-negative.dvxl"))).unwrap();
            assert!(game_from_bytes(&raw).is_err(),"old Plain marked {kind} {prefix}");
        }
    }
    let zero=std::fs::read(root.join("marked-zero-actual-source.dvxl")).unwrap();
    let(g,l)=read_owned(&zero).unwrap();assert_eq!(l.body.highwater,0);assert_eq!(l.rows.iter().map(|r|u32::from(r.stack.count)).sum::<u32>(),65);
    assert!(g.world.farm_archive().starts_with(b"FAR8"));
    // The actual live source has new Hopper tag5, which H1 has never owned.
    let live=std::fs::read(root.join("marked-live-actual-source.dvxl")).unwrap();assert!(game_from_bytes(&live).is_err());
    // Ordinary anchorless HPC data is not an H1 finalized owner; its
    // legacy generic behavior is intentionally tested elsewhere, not
    // promoted into this scope.
    println!("NORMAL_EGG_ALL_HOPPER_H1_PLAIN_OK marked_negative6=1 actual_old_zero_positive=1 actual_H2_tag5_refused=1");
}
