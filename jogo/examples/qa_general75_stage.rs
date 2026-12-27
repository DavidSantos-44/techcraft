//! Consolidated unapproved scenes only, all built by their exact
//! signed disposable generators. No user saves or existing roots touched.
use std::{fs,path::Path};
fn main()->Result<(),String>{
    let mut a=std::env::args_os().skip(1);let root=std::path::PathBuf::from(a.next().ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||a.next().is_some(){return Err("raiz nova absoluta".into());}
    fs::create_dir(&root).map_err(|e|e.to_string())?;
    let old=root.join(".g66-generated");let goat=root.join(".g67-goat-generated");let bird=root.join(".g67-parrot-generated");
    let repeat=root.join(".g68-goat-generated");let natural=root.join(".g68-parrot-generated");
    let ocelot=root.join(".g69-ocelot-generated");let wander=root.join(".g69-wander-generated");
    let breed=root.join(".g70-breed-generated");let onat=root.join(".g70-natural-generated");
    let eqcargo=root.join(".g71-cargo-generated");let eqbreed=root.join(".g71-breed-generated");
    let dnat=root.join(".g72-donkey-generated");let ride=root.join(".g72-ride-generated");let trap=root.join(".g74-trap-generated");let eggs=root.join(".g74-eggs-generated");
    jogo_voxel::render::prepare_general66_combined_stage(&old)?;
    jogo_voxel::render::prepare_goat_ram_stage(&goat)?;
    jogo_voxel::render::prepare_parrot_stage(&bird)?;
    jogo_voxel::render::prepare_goat_repeat_stage(&repeat)?;
    jogo_voxel::render::prepare_parrot_natural_stage(&natural)?;
    jogo_voxel::render::prepare_ocelot_stage(&ocelot)?;
    jogo_voxel::render::prepare_wander_stage(&wander)?;
    jogo_voxel::render::prepare_ocelot_breed_stage(&breed)?;
    jogo_voxel::render::prepare_ocelot_natural_stage(&onat)?;
    jogo_voxel::render::prepare_equine_cargo_stage(&eqcargo)?;
    jogo_voxel::render::prepare_equine_breed_stage(&eqbreed)?;
    jogo_voxel::render::prepare_donkey_natural_stage(&dnat)?;
    jogo_voxel::render::prepare_equine_ride_stage(&ride)?;
    jogo_voxel::render::prepare_skeleton_trap_stage(&trap)?;
    jogo_voxel::render::prepare_spawn_egg_stage(&eggs)?;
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
    take(&ocelot,&out,&["ocelot-bancada.cfg"],1)?;
    take(&wander,&out,&["parrot-wander-bancada.cfg"],1)?;
    take(&breed,&out,&["ocelot-breed-bancada.cfg"],1)?;
    take(&onat,&out,&["ocelot-natural-bancada.cfg","JAGUATIRICA-NATURAL.txt"],1)?;
    take(&eqcargo,&out,&["equine-cargo-bancada.cfg"],1)?;
    take(&eqbreed,&out,&["equine-breed-bancada.cfg"],1)?;
    take(&dnat,&out,&["donkey-natural-bancada.cfg","BURRO-NATURAL.txt"],1)?;
    take(&ride,&out,&["equine-ride-bancada.cfg"],1)?;
    take(&trap,&out,&["skeleton-trap-bancada.cfg"],3)?;
    take(&eggs,&out,&["spawn-egg-bancada.cfg","OVOS-COORDENADAS.txt"],1)?;
    println!("GENERAL75_STAGE_OK worlds=20 updated=1 previous_pending=19 no_external_assets=1");Ok(())
}
