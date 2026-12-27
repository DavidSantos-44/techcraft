#[cfg(feature="qa-general78-candidate")]
fn main()->Result<(),String>{
    let root=std::env::args_os().nth(1).ok_or("Informe uma pasta absoluta nova")?;
    jogo_voxel::render::prepare_station_focus_stage(std::path::Path::new(&root))
}
#[cfg(not(feature="qa-general78-candidate"))]
fn main(){eprintln!("Requer qa-general78-candidate");std::process::exit(1);}
