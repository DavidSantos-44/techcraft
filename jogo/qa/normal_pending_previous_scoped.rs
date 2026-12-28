#[cfg(test)]
mod qa_previous_pending_scope{
    use super::*;
    #[test]
    fn normal_pending_previous_scoped_reader_proof(){
        let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_COW_TRANSACTION_EXPORT").expect("fixture export"));
        let _scope=fixture().unwrap();
        let pending=std::fs::read(root.join("pending-before.dvxl")).unwrap();
        assert!(split(&pending).is_err(),"old scoped ledger silently accepted extended stock");
        assert!(read_owned(&pending).is_err());
        assert!(game_from_bytes(&std::fs::read(root.join("pending-before-stripped.dvxl")).unwrap()).is_err());
        for n in ["pending-after","live-one","zero-retired","zero-initial"]{
            let raw=std::fs::read(root.join(format!("{n}.dvxl"))).unwrap();
            assert!(read_owned(&raw).is_ok(),"old NEO1 valid no-stock schema {n} not preserved");
        }
        println!("NORMAL_EGG_PENDING_PREVIOUS_NEO_OK exact_previous=1 scoped_pending_rejected=1 bare_pending_rejected=1 old_no_stock_positive4=1");
    }
}
