//! New disposable preview contains only pending failures, never old
//! approved worlds. Existing exact signed generators supply each world.
use std::{fs,path::Path};
fn main()->Result<(),String>{
    let mut a=std::env::args_os().skip(1);let root=std::path::PathBuf::from(a.next().ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||a.next().is_some(){return Err("raiz nova absoluta".into())}
    fs::create_dir(&root).map_err(|e|e.to_string())?;
    let out=root.join("mundos");fs::create_dir(&out).map_err(|e|e.to_string())?;
    let slime=root.join(".slime");let parrot=root.join(".parrot");let bird=root.join(".bird-natural");let wander=root.join(".wander");
    let cat=root.join(".ocelot");let breed=root.join(".breed");let natural=root.join(".natural");
    let trap=root.join(".trap");let eggs=root.join(".eggs");
    jogo_voxel::render::prepare_general66_stage(&slime)?;
    jogo_voxel::render::prepare_parrot_stage(&parrot)?;
    jogo_voxel::render::prepare_parrot_natural_stage(&bird)?;
    jogo_voxel::render::prepare_wander_stage(&wander)?;
    jogo_voxel::render::prepare_ocelot_stage(&cat)?;
    jogo_voxel::render::prepare_ocelot_breed_stage(&breed)?;
    jogo_voxel::render::prepare_ocelot_natural_stage(&natural)?;
    jogo_voxel::render::prepare_skeleton_trap_stage(&trap)?;
    jogo_voxel::render::prepare_station_focus_stage(&eggs)?;
    fn take(src:&Path,dst:&Path,files:&[&str],count:usize,exclude_arrow:bool)->Result<(),String>{
        let root=src.parent().ok_or("stage parent")?;
        for name in files{fs::rename(src.join(name),root.join(name)).map_err(|e|e.to_string())?;}
        let rows=fs::read_dir(src.join("mundos")).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        if rows.len()!=count||rows.iter().any(|d|!d.file_type().is_ok_and(|t|t.is_dir())){return Err("unexpected stage contents".into())}
        let mut excluded=0;
        for d in rows{
            if exclude_arrow&&d.file_name().to_string_lossy()==jogo_voxel::shell::sanitize_world_name("Flechas - parede e recuperação"){
                // Generated in this brand-new disposable root solely to
                // retain existing stage semantics. Never a user's save.
                fs::remove_dir_all(d.path()).map_err(|e|e.to_string())?;excluded+=1;
            }else{fs::rename(d.path(),dst.join(d.file_name())).map_err(|e|e.to_string())?;}
        }
        if excluded!=usize::from(exclude_arrow){return Err("unexpected arrow fixture".into())}
        fs::remove_dir(src.join("mundos")).map_err(|e|e.to_string())?;fs::remove_dir(src).map_err(|e|e.to_string())?;Ok(())
    }
    take(&slime,&out,&["COORDENADAS.txt"],1,false)?;
    let guide=root.join("COORDENADAS.txt");let old=fs::read_to_string(&guide).map_err(|e|e.to_string())?;
    fs::write(&guide,old.lines().take(2).collect::<Vec<_>>().join("\n")+"\n").map_err(|e|e.to_string())?;
    take(&parrot,&out,&["parrot-bancada.cfg"],1,false)?;
    take(&bird,&out,&["parrot-natural-bancada.cfg","PAPAGAIO-NATURAL.txt"],1,false)?;
    take(&wander,&out,&["parrot-wander-bancada.cfg"],1,false)?;
    take(&cat,&out,&["ocelot-bancada.cfg"],1,false)?;
    take(&breed,&out,&["ocelot-breed-bancada.cfg"],1,false)?;
    take(&natural,&out,&["ocelot-natural-bancada.cfg","JAGUATIRICA-NATURAL.txt"],1,false)?;
    take(&trap,&out,&["skeleton-trap-bancada.cfg"],3,true)?;
    take(&eggs,&out,&["spawn-egg-bancada.cfg","OVOS-COORDENADAS.txt","ESTACOES-NOVAS.txt"],1,false)?;
    fs::write(root.join("feedback77-bancada.cfg"),b"TECHCRAFT FEEDBACK 77 PENDING 1\n").map_err(|e|e.to_string())?;
    let worlds=jogo_voxel::shell::list_worlds(&out);if worlds.len()!=10{return Err("unexpected pending count".into())}
    println!("GENERAL78_STAGE_OK worlds=10 approved_old=0 one_egg_room=1 two_cages=1 no_external_assets=1");Ok(())
}
