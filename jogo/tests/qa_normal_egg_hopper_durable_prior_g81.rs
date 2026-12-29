use jogo_voxel::save;
#[test]
fn normal_egg_hopper_durable_unscoped(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_H2_EXPORT").expect("actual H2 exports"));
    for label in ["h2-split","h2-slot0","h2-slot1","h2-slot2","h2-slot3","h2-slot4","h2-tail-pull","h2-tail-full"]{
        for prefix in ["outer","stripped","numeric","forged-old"]{
            let b=std::fs::read(root.join(format!("app-{prefix}-{label}.dvxl"))).unwrap();
            assert!(save::game_from_bytes(&b).is_err(),"unscoped {label} {prefix}");
        }
    }
    assert!(save::game_from_bytes(&std::fs::read(root.join("ordinary-create.dvxl")).unwrap()).is_ok());
    println!("NORMAL_EGG_H2_UNSCOPED_OK actual_new_tag_full_strip_numeric_forge32=1 ordinary_positive=1");
}
