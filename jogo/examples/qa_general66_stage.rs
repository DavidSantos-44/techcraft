fn main()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(args.next().ok_or("raiz nova absoluta")?);
    match (args.next(),args.next()){
        (None,None)=>jogo_voxel::render::prepare_general66_stage(&root),
        (Some(mode),None) if mode=="--combined"=>jogo_voxel::render::prepare_general66_combined_stage(&root),
        _=>Err("raiz nova absoluta [--combined]".into())
    }
}
