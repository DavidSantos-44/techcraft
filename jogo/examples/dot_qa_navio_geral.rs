//! Prepara a bancada do navio uma vez a partir do JAR local.
use std::{collections::HashMap, fs, path::{Path, PathBuf}};
use jogo_voxel::{
    end_city::load_baked_catalog,
    end_city_scene::ship_progression::verify_new_world_ship,
    generation::find_dry_spawn,
    math::Vec3,
    save::{end_city_profile::CityProfile, game_to_bytes_dimensions, PlayerSave, SaveExtras},
    shell::{create_world_entry, WORLD_SAVE_FILE},
    survival::{GameMode, SurvivalState},
    world::World,
};

const NAME: &str = "QA Navio do End";
const SLUG: &str = "qa-navio-do-end";

fn plain_dir(path: &Path) -> Result<(), String> {
    if !fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("A bancada precisa ser uma pasta real, não um atalho.".into());
    }
    Ok(())
}

fn prepare(jar: &Path, root: &Path) -> Result<u64, String> {
    plain_dir(root)?;
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    if root.file_name().and_then(|x| x.to_str()) != Some("qa-end-nativo") {
        return Err("Pasta da bancada geral inválida.".into());
    }
    let worlds = root.join("mundos");
    plain_dir(&worlds)?;
    let dir = worlds.join(SLUG);
    match fs::symlink_metadata(&dir) {
        Ok(_) => {
            plain_dir(&dir)?;
            if !fs::symlink_metadata(dir.join(WORLD_SAVE_FILE)).map_err(|e| e.to_string())?
                .file_type().is_file() {
                return Err("O save existente não é um arquivo normal.".into());
            }
            let (profile, game) = CityProfile::open_native(&dir).map_err(|e| e.to_string())?;
            if !profile.plan().ship_rewards_only() ||
                !game.player.is_some_and(|p| p.survival.mode.is_creative()) {
                return Err("O mundo do navio não é uma bancada de teste válida.".into());
            }
            return Ok(game.base_seed);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }

    let catalog = load_baked_catalog(jar)?;
    for seed in 81..=104 {
        let Some((x,y,z)) = find_dry_spawn(seed) else { continue; };
        let Ok(proof) = verify_new_world_ship(seed,&catalog) else { continue; };
        let entry = create_world_entry(&worlds, NAME, seed, GameMode::Creative.name())
            .map_err(|e| e.to_string())?;
        if entry.slug != SLUG { return Err("Já existe uma bancada com este nome.".into()); }
        let world = World::new(seed);
        let pos = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        let mut state = SurvivalState::new();
        state.mode = GameMode::Creative;
        let player = PlayerSave::new(pos,0.,0.,pos,state);
        let extras = SaveExtras {
            furnaces:&HashMap::new(), chests:&HashMap::new(), button_timers:&HashMap::new(),
            enchanting:&HashMap::new(), anvils:&HashMap::new(), tech:None, village:None,
            endgame:None, structures:None, brewing:None, wither:None, beacons:None,
        };
        let bytes = game_to_bytes_dimensions(seed, &world, Some(&player), &extras, &[]);
        if let Err(error) = CityProfile::initialize_native(&entry.dir, &bytes, proof) {
            return Err(format!("Não deu para criar o navio: {error}"));
        }
        return Ok(seed);
    }
    Err("Nenhuma seed da bancada tem um navio confirmado neste Java local.".into())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let jar = PathBuf::from(args.next().ok_or("Informe o JAR local do Minecraft Java")?);
    let root = PathBuf::from(args.next().ok_or("Informe a pasta da bancada geral")?);
    if args.next().is_some() { return Err("Argumentos a mais.".into()); }
    let seed = prepare(&jar, &root)?;
    println!("END_GENERAL_READY seed={seed}");
    Ok(())
}
