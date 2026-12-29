// Append-only test in exact older finalized checkouts, also runs current Plain.
#[test]
fn normal_egg_hopper_durable_prior_scope(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_H2_EXPORT").expect("actual H2 exports"));
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128;
    let labels=["h2-split","h2-slot0","h2-slot1","h2-slot2","h2-slot3","h2-slot4","h2-tail-pull","h2-tail-full"];
    let prefixes=["outer","stripped","numeric","forged-old"];
    for label in labels{for prefix in prefixes{let b=std::fs::read(root.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();assert!(game_from_bytes(&b).is_err(),"unscoped {label} {prefix}");}}
    let _scope=begin_finalized_scope(instance).unwrap();
    for (label,total,high) in [("zero",65,0),("marked-update",64,1),("h2-merged",64,1),("h2-returned",64,1)]{
        let full=std::fs::read(root.join(format!("app-outer-{label}.dvxl"))).unwrap();
        let(g,l)=read_owned(&full).unwrap();assert_eq!(l.body.highwater,high);assert_eq!(l.body.claims.len(),high as usize);
        assert_eq!(l.rows.len(),4);assert_eq!(l.rows.iter().map(|r|u32::from(r.stack.count)).sum::<u32>(),total);
        assert!(g.tech.kinetic.nodes.values().filter_map(|n|n.common_hopper_slots()).flatten().flatten().all(|s|!crate::spawn_egg::catalog_by_item(s.item).is_some()));
        #[cfg(feature="qa-normal-egg-finalized-app")]
        {let c=app_read(&full,instance).unwrap();assert_eq!(c.witness.total(),total);assert_eq!(c.body.highwater,high);}
    }
    for label in labels{for prefix in prefixes{let b=std::fs::read(root.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();assert!(game_from_bytes(&b).is_err(),"Plain scope {label} {prefix}");}}
    println!("NORMAL_EGG_H2_PRIOR_OWNED_OK actual_new_tag_full_strip_numeric_forge32=1 unscoped32=1 old_nohopper_zero_live4=1");
}
