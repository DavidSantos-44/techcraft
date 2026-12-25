fn main(){
    #[cfg(feature="qa-composter-runtime")]
    {
        let path=std::env::args_os().nth(1).map(std::path::PathBuf::from).expect("stage root");
        println!("COMPOSTER_STAGE_OK {}",jogo_voxel::composter_runtime::stage_scene(&path).expect("stage sealed").display());
    }
    #[cfg(not(feature="qa-composter-runtime"))]
    panic!("dedicated feature required");
}
