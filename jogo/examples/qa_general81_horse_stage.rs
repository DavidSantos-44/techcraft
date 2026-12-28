#[cfg(not(debug_assertions))]
compile_error!("fixture authoring must be built in debug, never in the shipped release");
#[cfg(debug_assertions)]
fn main()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let path=args.next().ok_or("pasta absoluta nova obrigatória")?;
    if args.next().is_some(){return Err("informe somente a pasta nova".into());}
    jogo_voxel::qa_general81_horse_stage::prepare(std::path::Path::new(&path))
}
