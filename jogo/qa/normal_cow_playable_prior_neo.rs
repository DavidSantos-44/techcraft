#[cfg(test)]
mod qa_playable_prior_neo{
    use super::*;
    #[test]
    fn normal_cow_prior_playable_neo_proof(){
        let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_COW_PLAYABLE_EXPORT").unwrap());
        let _scope=fixture().unwrap();
        for n in ["playable-pending","playable-spent","playable-retired"]{
            let raw=std::fs::read(root.join(format!("{n}.dvxl"))).unwrap();
            let (_,l)=read_owned(&raw).unwrap_or_else(|e|panic!("{n}: {e}"));
            assert_eq!(l.pending.is_some(),n=="playable-pending");
            let stripped=std::fs::read(root.join(format!("{n}-stripped.dvxl"))).unwrap();
            assert!(game_from_bytes(&stripped).is_err());
        }
        println!("NORMAL_COW_PLAYABLE_PRIOR_NEO_OK exact_pending_aware=1 owned3=1 stripped3_refused=1");
    }
}
