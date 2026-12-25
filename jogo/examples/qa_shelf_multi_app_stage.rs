fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("fresh disposable qa-estante-entalhada root required")?);
    let path=jogo_voxel::chiseled_bookshelf_runtime::stage_multi_scene(&root)?;
    println!("SHELF_MULTI_APP_STAGE_OK {}",path.display());Ok(())
}
