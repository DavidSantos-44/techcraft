fn main()->Result<(),String>{
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("raiz nova absoluta")?);
    if std::env::args_os().count()!=2{return Err("raiz nova absoluta".into());}
    jogo_voxel::render::prepare_general56_horse_stage(&root)
}
