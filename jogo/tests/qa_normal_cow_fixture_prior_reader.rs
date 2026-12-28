use jogo_voxel::save;
#[test]fn actual_cow_fixture_prior_refuses_all_owned_checkpoints(){
    let Some(root)=std::env::var_os("TC_NORMAL_COW_TRANSACTION_EXPORT")else{return};
    let root=std::path::PathBuf::from(root);
    let legacy=std::fs::read(root.join("ordinary.dvxl")).unwrap();
    assert!(save::game_from_bytes(&legacy).is_ok());
    for name in ["zero-initial","live-one","zero-retired","live-two"]{
        for suffix in ["","-stripped"]{
            let raw=std::fs::read(root.join(format!("{name}{suffix}.dvxl"))).unwrap();
            assert!(save::game_from_bytes(&raw).is_err(),"{name}{suffix} silently accepted");
        }
    }
    println!("NORMAL_COW_FIXTURE_PRIOR_OK exact_G81=1 ordinary_positive=1 actual_full4=1 actual_stripped4=1");
}
