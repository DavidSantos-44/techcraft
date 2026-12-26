fn main()->Result<(),String>{
    let mut a=std::env::args_os().skip(1);let p=std::path::PathBuf::from(a.next().ok_or("raiz absoluta nova")?);
    if a.next().is_some(){return Err("raiz absoluta nova".into());}
    jogo_voxel::render::prepare_parrot_natural_stage(&p)
}
