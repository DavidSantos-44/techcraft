use std::path::Path;
fn main(){
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    if args.len()!=1{std::process::exit(1);}
    if let Err(e)=jogo_voxel::composter_scene::prepare(Path::new(&args[0])){eprintln!("COMPOSTER_STAGE_REFUSED {e}");std::process::exit(1);}
}
