//! Salva um cenário descartável na saída real do gateway, sem F7.
use jogo_voxel::{
    dimension::Dimension,
    end_city::load_baked_catalog,
    end_city_scene::ship_progression::{prepare_gateway_arrival_qa, verify_reachable_new_world_ship},
    endgame::EndgameState,
    generation::find_dry_spawn,
    math::{IVec3, Vec3},
    save::{end_city_profile::CityProfile, game_to_bytes_dimensions, PlayerSave, SaveExtras},
    shell::{write_world_meta, WorldEntry, WORLD_META_FILE, WORLD_SAVE_FILE},
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

const SEED: u64 = 6;
const NAME: &str = "QA Travessia do End";
const SLUG: &str = "qa-travessia-do-end";

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn plain_dir(path: &Path) -> Result<(), String> {
    if !fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("Use uma pasta de QA real, não um atalho.".into());
    }
    Ok(())
}

fn existing(dir: &Path) -> Result<(), String> {
    plain_dir(dir)?;
    if !fs::symlink_metadata(dir.join(WORLD_SAVE_FILE)).map_err(|e| e.to_string())?
        .file_type().is_file()
    {
        return Err("O save existente não é um arquivo normal.".into());
    }
    let (profile, game) = CityProfile::open_native(dir).map_err(|e| e.to_string())?;
    if game.base_seed != SEED || !profile.plan().ship_rewards_only() ||
        !game.player.is_some_and(|p| p.survival.mode == GameMode::Survival)
    {
        return Err("A bancada existente não será substituída.".into());
    }
    Ok(())
}

fn prepare(jar: &Path, root: &Path) -> Result<bool, String> {
    plain_dir(root)?;
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    if root.file_name().and_then(|x| x.to_str()) != Some("qa-end-nativo") {
        return Err("Pasta da bancada geral inválida.".into());
    }
    let worlds = root.join("mundos");
    plain_dir(&worlds)?;
    let dir = worlds.join(SLUG);
    match fs::symlink_metadata(&dir) {
        Ok(_) => { existing(&dir)?; return Ok(false); }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err.to_string()),
    }

    // Só cria a bancada se o catálogo local realmente tiver uma rota.
    let catalog = load_baked_catalog(jar)?;
    let (proof, _) = verify_reachable_new_world_ship(SEED, &catalog)?;
    let (end, arrival, entry) = prepare_gateway_arrival_qa(SEED, &proof)?;
    let (x, y, z) = find_dry_spawn(SEED).ok_or("Spawn principal inválido")?;
    let spawn = Vec3::new(x as f32+0.5, y as f32, z as f32+0.5);
    let overworld = World::new(SEED);
    let mut survival = SurvivalState::new();
    survival.mode = GameMode::Survival;
    let before = PlayerSave::new(spawn, 0., 0., spawn, survival.clone());
    let IVec3 { x, z, .. } = entry;
    let yaw = (arrival.x-x as f32-0.5).atan2(arrival.z-z as f32-0.5);
    let after = PlayerSave::new(arrival, yaw, 0., spawn, survival);
    let extras = SaveExtras {
        furnaces: &HashMap::new(), chests: &HashMap::new(), button_timers: &HashMap::new(),
        enchanting: &HashMap::new(), anvils: &HashMap::new(), tech: None, village: None,
        endgame: None, structures: None, brewing: None, wither: None, beacons: None,
    };
    let endgame = EndgameState { boss_defeated: true, exit_portal_built: true, crystal_mask: 0,
        ..EndgameState::default() };
    let end_extras = SaveExtras { endgame: Some(&endgame), village: None, ..extras };
    let initial = game_to_bytes_dimensions(SEED, &overworld, Some(&before), &extras, &[]);
    let arrived = game_to_bytes_dimensions(SEED, &end, Some(&after), &end_extras, &[(&overworld, &extras)]);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let staged = root.join(format!(".travessia-{}-{stamp}", std::process::id()));
    fs::create_dir(&staged).map_err(|e| e.to_string())?;
    let staged = Stage(staged);
    let profile = CityProfile::initialize_native(&staged.0, &initial, proof).map_err(|e| e.to_string())?;
    profile.save(&arrived).map_err(|e| e.to_string())?;
    let (_, reopened) = CityProfile::open_native(&staged.0).map_err(|e| e.to_string())?;
    if reopened.dimension != Dimension::Final || !reopened.endgame.boss_defeated ||
        !reopened.player.is_some_and(|p| p.pos == arrival)
    {
        return Err("A chegada não sobreviveu à reabertura.".into());
    }
    let meta = WorldEntry { name: NAME.into(), slug: SLUG.into(), dir: staged.0.clone(),
        save_path: staged.0.join(WORLD_SAVE_FILE), seed: Some(SEED), mode: Some(GameMode::Survival.name().into()),
        size_bytes: 0, modified_unix: None };
    write_world_meta(&meta).map_err(|e| e.to_string())?;

    // Reserva só o slug novo, e publica com hard links que não sobrescrevem.
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let save_path = dir.join(WORLD_SAVE_FILE);
    let meta_path = dir.join(WORLD_META_FILE);
    if let Err(err) = fs::hard_link(&staged.0.join(WORLD_META_FILE), &meta_path) {
        let _ = fs::remove_dir(&dir);
        return Err(err.to_string());
    }
    if let Err(err) = fs::hard_link(&meta.save_path, &save_path) {
        let _ = fs::remove_file(&meta_path);
        let _ = fs::remove_dir(&dir);
        return Err(err.to_string());
    }
    Ok(true)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let jar = PathBuf::from(args.next().ok_or("Informe o JAR local do Minecraft Java")?);
    let root = PathBuf::from(args.next().ok_or("Informe a pasta da bancada geral")?);
    if args.next().is_some() { return Err("Argumentos a mais.".into()); }
    let fresh = prepare(&jar, &root)?;
    println!("END_TRAIL_QA_READY seed={SEED} fresh={fresh}");
    Ok(())
}
