use jogo_voxel::save;
#[test]fn normal_cow_playable_g81_old_reader(){
    let Some(root)=std::env::var_os("TC_NORMAL_COW_PLAYABLE_EXPORT")else{return};
    let root=std::path::PathBuf::from(root);
    assert!(save::game_from_bytes(&std::fs::read(root.join("playable-ordinary.dvxl")).unwrap()).is_ok());
    for n in ["playable-pending","playable-spent","playable-retired"]{for suffix in ["","-stripped"]{
        let raw=std::fs::read(root.join(format!("{n}{suffix}.dvxl"))).unwrap();assert!(save::game_from_bytes(&raw).is_err(),"{n}{suffix} accepted");
    }}
    let mut gui=0;
    if std::env::var("RUNNER_OS").ok().as_deref()==Some("Windows"){
        let tmp=std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap());
        for n in ["cow-gui-pending.dvxl","cow-gui-spent.dvxl"]{
            assert!(save::game_from_bytes(&std::fs::read(tmp.join(n)).unwrap()).is_err(),"{n} accepted");gui+=1;
        }
    }
    println!("NORMAL_COW_PLAYABLE_PRIOR_G81_OK ordinary_positive=1 exact_full_stripped6_refused=1 gui_full_refused={gui}");
}
