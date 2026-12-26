fn main()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);let root=std::path::PathBuf::from(args.next().ok_or("raiz nova absoluta")?);
    if args.next().is_some(){return Err("raiz nova absoluta".into());}
    jogo_voxel::render::prepare_goat_ram_stage(&root)
}
