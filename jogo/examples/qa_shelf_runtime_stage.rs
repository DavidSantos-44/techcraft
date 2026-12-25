fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("disposable qa-estante-entalhada root required")?);
    let path=jogo_voxel::chiseled_bookshelf_runtime::stage_scene(&root)?;
    println!("SHELF_STAGE_NATIVE_OK {}",path.display());Ok(())
}
