fn main(){
    #[cfg(feature="qa-composter-runtime")]
    {
        let path=std::env::args_os().nth(1).map(std::path::PathBuf::from).expect("stage root");
        #[cfg(feature="qa-composter-dual-runtime")]
        {let [a,b]=jogo_voxel::composter_runtime::stage_dual_scene(&path).expect("dual stage sealed");println!("COMPOSTER_DUAL_STAGE_OK {} {}",a.display(),b.display());}
        #[cfg(all(feature="qa-composter-hopper-runtime",not(feature="qa-composter-dual-runtime")))]
        println!("COMPOSTER_CPS3_STAGE_OK {}",jogo_voxel::composter_runtime::stage_hopper_scene(&path).expect("CPS3 stage sealed").display());
        #[cfg(not(feature="qa-composter-hopper-runtime"))]
        println!("COMPOSTER_STAGE_OK {}",jogo_voxel::composter_runtime::stage_scene(&path).expect("stage sealed").display());
    }
    #[cfg(not(feature="qa-composter-runtime"))]
    panic!("dedicated feature required");
}
