fn main()->Result<(),String>{let p=std::env::args_os().nth(1).ok_or("raiz absoluta nova")?;jogo_voxel::render::prepare_donkey_natural_stage(std::path::Path::new(&p))}
