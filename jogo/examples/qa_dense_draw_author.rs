#[cfg(not(debug_assertions))]
compile_error!("dense draw fixture author must be built in debug only");
#[cfg(debug_assertions)]
fn main()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let root=args.next().ok_or("informe raiz nova absoluta")?;
    let exe=args.next().ok_or("informe executável dedicado")?;
    if args.next().is_some(){return Err("dois argumentos exatos obrigatórios".into());}
    jogo_voxel::dense_draw_scope::prepare(std::path::Path::new(&root),std::path::Path::new(&exe))
}
