//! Only new disposable worlds from the validated stage generators.
use std::{fs,path::Path};
fn main()->Result<(),String>{
    let mut a=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(a.next().ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||a.next().is_some(){return Err("raiz nova absoluta".into());}
    fs::create_dir(&root).map_err(|e|e.to_string())?;
    let goat=root.join(".goat-generated");let parrot=root.join(".parrot-generated");
    jogo_voxel::render::prepare_goat_ram_stage(&goat)?;
    jogo_voxel::render::prepare_parrot_stage(&parrot)?;
    let out=root.join("mundos");fs::create_dir(&out).map_err(|e|e.to_string())?;
    fn take(src:&Path,dst:&Path,marker:&str,count:usize)->Result<(),String>{
        let root=src.parent().ok_or("stage parent")?;
        fs::rename(src.join(marker),root.join(marker)).map_err(|e|e.to_string())?;
        let rows=fs::read_dir(src.join("mundos")).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        if rows.len()!=count||rows.iter().any(|d|!d.file_type().is_ok_and(|t|t.is_dir())){return Err("unexpected stage contents".into());}
        for d in rows{fs::rename(d.path(),dst.join(d.file_name())).map_err(|e|e.to_string())?;}
        fs::remove_dir(src.join("mundos")).map_err(|e|e.to_string())?;fs::remove_dir(src).map_err(|e|e.to_string())?;Ok(())
    }
    take(&goat,&out,"goat-ram-bancada.cfg",2)?;take(&parrot,&out,"parrot-bancada.cfg",1)?;
    println!("GENERAL67_STAGE_OK worlds=3 goat=2 parrot=1 no_external_assets=1");Ok(())
}
