use jogo_voxel::save;
#[test]
fn pending_stock_exact_g81_reader(){
    let Some(root)=std::env::var_os("TC_NORMAL_COW_TRANSACTION_EXPORT")else{return};
    let root=std::path::PathBuf::from(root);
    assert!(save::game_from_bytes(&std::fs::read(root.join("pending-ordinary.dvxl")).unwrap()).is_ok());
    for n in ["pending-before","pending-after"]{
        for suffix in ["","-stripped"]{
            assert!(save::game_from_bytes(&std::fs::read(root.join(format!("{n}{suffix}.dvxl"))).unwrap()).is_err(),"{n}{suffix} accepted");
        }
    }
    println!("NORMAL_EGG_PENDING_G81_OK exact_G81=1 ordinary_positive=1 actual_pending_spent_outer_stripped4=1");
}
