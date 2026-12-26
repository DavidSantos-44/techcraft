//! Consolidated unapproved scenes only, all built by their exact
//! signed disposable generators. No user saves or existing roots touched.
use std::{fs,path::Path};
fn main()->Result<(),String>{
    let mut a=std::env::args_os().skip(1);let root=std::path::PathBuf::from(a.next().ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||a.next().is_some(){return Err("raiz nova absoluta".into());}
    fs::create_dir(&root).map_err(|e|e.to_string())?;
    let old=root.join(".g66-generated");let goat=root.join(".g67-goat-generated");let bird=root.join(".g67-parrot-generated");
    let repeat=root.join(".g68-goat-generated");let natural=root.join(".g68-parrot-generated");
    jogo_voxel::render::prepare_general66_combined_stage(&old)?;
    jogo_voxel::render::prepare_goat_ram_stage(&goat)?;
    jogo_voxel::render::prepare_parrot_stage(&bird)?;
    jogo_voxel::render::prepare_goat_repeat_stage(&repeat)?;
    jogo_voxel::render::prepare_parrot_natural_stage(&natural)?;
    let out=root.join("mundos");fs::create_dir(&out).map_err(|e|e.to_string())?;
    fn take(src:&Path,dst:&Path,names:&[&str],count:usize)->Result<(),String>{
        let root=src.parent().ok_or("stage parent")?;
        for name in names{fs::rename(src.join(name),root.join(name)).map_err(|e|e.to_string())?;}
        let rows=fs::read_dir(src.join("mundos")).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        if rows.len()!=count||rows.iter().any(|d|!d.file_type().is_ok_and(|t|t.is_dir())){return Err("unexpected stage contents".into());}
        for d in rows{fs::rename(d.path(),dst.join(d.file_name())).map_err(|e|e.to_string())?;}
        fs::remove_dir(src.join("mundos")).map_err(|e|e.to_string())?;fs::remove_dir(src).map_err(|e|e.to_string())?;Ok(())
    }
    take(&old,&out,&["goat-horn-bancada.cfg","COORDENADAS.txt"],3)?;
    take(&goat,&out,&["goat-ram-bancada.cfg"],2)?;
    take(&bird,&out,&["parrot-bancada.cfg"],1)?;
    take(&repeat,&out,&["goat-repeat-bancada.cfg"],1)?;
    take(&natural,&out,&["parrot-natural-bancada.cfg","PAPAGAIO-NATURAL.txt"],1)?;
    println!("GENERAL68_STAGE_OK worlds=8 new=2 previous_pending=6 no_external_assets=1");Ok(())
}
