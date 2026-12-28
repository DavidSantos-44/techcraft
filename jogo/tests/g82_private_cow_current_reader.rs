#![cfg(feature="qa-general82-package")]
use jogo_voxel::save;
#[test]fn g82_normal_reader_refuses_extracted_private_cow(){
    let Some(root)=std::env::var_os("TC_NORMAL_COW_PLAYABLE_EXPORT")else{return};
    let root=std::path::PathBuf::from(root);
    assert!(save::game_from_bytes(&std::fs::read(root.join("playable-ordinary.dvxl")).unwrap()).is_ok());
    for n in ["playable-pending","playable-spent","playable-retired"]{for suffix in ["","-stripped"]{
        let raw=std::fs::read(root.join(format!("{n}{suffix}.dvxl"))).unwrap();assert!(save::game_from_bytes(&raw).is_err(),"{n}{suffix} accepted");
    }}
    let tmp=std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap());
    for n in ["cow-gui-pending.dvxl","cow-gui-spent.dvxl"]{assert!(save::game_from_bytes(&std::fs::read(tmp.join(n)).unwrap()).is_err(),"{n} accepted");}
    println!("G82_NORMAL_COW_CURRENT_READER_REFUSED ordinary_positive=1 exact_full_stripped6_refused=1 gui2_refused=1");
}
