//! Gate isolado: antecipa o planejamento de mundos novos sem ativá-lo
//! no menu. A primeira seed válida também testa saves descartáveis.
use std::{collections::{BTreeMap, HashMap}, fs, path::PathBuf, time::{Instant, SystemTime}};
use jogo_voxel::{dimension::Dimension, end_city::{load_baked_catalog, BakedPiece},
    chunk::ChunkPos,
    end_city_scene::ship_progression::{audit_gateway_walk, audit_gateway_walk_long, audit_new_world_gateway, GatewayWalk, verify_new_world_ship, verify_reachable_new_world_ship, VerifiedShipPlan},
    item_frame::FrameState,
    save::{
        end_city_profile::{CityProfile, NATIVE_VERSION},
        game_to_bytes_dimensions, load_game, save_world, SaveError, SaveExtras,
    },
    world::World,
};

struct Tmp(PathBuf);
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verify_native_save(seed: u64, cat: &BTreeMap<String, [BakedPiece; 4]>, proof: VerifiedShipPlan) -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join(format!(
        "techcraft-end-native-{}-{}", std::process::id(),
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_nanos(),
    ));
    fs::create_dir(&dir)?;
    let dir = Tmp(dir);
    let legacy_dir = dir.0.join("legado");
    let native_dir = dir.0.join("novo");
    fs::create_dir(&legacy_dir)?;
    fs::create_dir(&native_dir)?;
    let legacy_path = legacy_dir.join("mundo.dvxl");
    let native_path = native_dir.join("mundo.dvxl");
    let overworld = World::new(seed);
    let extras = SaveExtras {
        furnaces:&HashMap::new(), chests:&HashMap::new(), button_timers:&HashMap::new(),
        enchanting:&HashMap::new(), anvils:&HashMap::new(), tech:None, village:None,
        endgame:None, structures:None, brewing:None, wither:None, beacons:None,
    };
    let initial = game_to_bytes_dimensions(seed, &overworld, None, &extras, &[]);
    fs::write(&legacy_path, &initial)?;
    assert!(CityProfile::initialize_native(&legacy_dir, &initial, verify_new_world_ship(seed, cat)?).is_err());
    assert_eq!(fs::read(&legacy_path)?, initial);
    assert!(CityProfile::open_native(&legacy_dir).is_err());

    CityProfile::initialize_native(&native_dir, &initial, proof)?;
    let initial_native = fs::read(&native_path)?;
    assert!(CityProfile::open(&native_dir).is_err());
    assert!(matches!(load_game(&native_path), Err(SaveError::UnsupportedVersion(NATIVE_VERSION))));
    assert!(matches!(save_world(&overworld, &native_path), Err(SaveError::UnsupportedVersion(NATIVE_VERSION))));
    assert_eq!(fs::read(&native_path)?, initial_native);

    let (session, loaded) = CityProfile::open_native(&native_dir)?;
    assert_eq!(loaded.dimension, Dimension::Overworld);
    let mut end = World::new_dimension(seed, Dimension::Final);
    session.bind_end_world(&mut end)?;
    // A alt. dimensão nasce vazia; a cidade vem do plano persistido.
    let plan = session.plan();
    for x in -24..=24 {
        for z in -24..=24 {
            let pos = ChunkPos::new(x, z);
            if plan.writes_in(pos) > 0 { end.ensure_chunk(pos); }
        }
    }
    assert_eq!(end.item_frames().len(), 1);
    assert_eq!(end.ship_treasures().len(), 2);
    let frame = end.item_frames()[0].at;
    assert!(end.take_frame_elytra(frame));
    assert!(!end.take_frame_elytra(frame));
    let bytes = game_to_bytes_dimensions(seed, &end, None, &extras, &[(&loaded.world, &extras)]);
    session.save(&bytes)?;
    let (session, mut loaded) = CityProfile::open_native(&native_dir)?;
    assert_eq!(loaded.dimension, Dimension::Final);
    assert_eq!(loaded.others[0].world.dimension, Dimension::Overworld);
    loaded.world.ensure_chunk(ChunkPos::from_world(frame.x, frame.z));
    assert_eq!(loaded.world.item_frames()[0].state, FrameState::Empty);
    assert!(!loaded.world.take_frame_elytra(frame));
    let bytes = game_to_bytes_dimensions(seed, &loaded.others[0].world, None, &extras, &[(&loaded.world, &extras)]);
    session.save(&bytes)?;
    let (_, loaded) = CityProfile::open_native(&native_dir)?;
    assert_eq!(loaded.dimension, Dimension::Overworld);
    assert_eq!(loaded.others[0].world.item_frames()[0].state, FrameState::Empty);

    let mut corrupt = fs::read(&native_path)?;
    let last = corrupt.len()-1;
    corrupt[last] ^= 1;
    fs::write(&native_path, &corrupt)?;
    assert!(CityProfile::open_native(&native_dir).is_err());
    assert!(session.save(&bytes).is_err());
    assert_eq!(fs::read(&native_path)?, corrupt);
    assert_eq!(fs::read(&legacy_path)?, initial);
    println!("END_NATIVE_SAVE_OK seed={seed}");
    Ok(())
}

fn require_complete_sample(requested: usize, planned: usize, safe_arrivals: usize) -> Result<(), String> {
    if requested != 0 && planned == requested && safe_arrivals == requested {
        Ok(())
    } else {
        Err(format!(
            "END_AUDIT_INCOMPLETE amostra={requested} planos={planned} chegadas={safe_arrivals}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::require_complete_sample;

    #[test]
    fn complete_sample_passes() {
        assert!(require_complete_sample(24, 24, 24).is_ok());
    }

    #[test]
    fn one_unsafe_arrival_fails_even_when_every_plan_exists() {
        assert_eq!(
            require_complete_sample(24, 24, 23).unwrap_err(),
            "END_AUDIT_INCOMPLETE amostra=24 planos=24 chegadas=23"
        );
    }

    #[test]
    fn partial_plan_and_empty_sample_fail() {
        assert!(require_complete_sample(24, 23, 23).is_err());
        assert!(require_complete_sample(0, 0, 0).is_err());
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let local = PathBuf::from(args.next().ok_or("use <JAR local> <seed inicial> <quantidade até 64> [--menu|--trilha|--trilha-longa]")?);
    let from: u64 = args.next().ok_or("seed inicial ausente")?.to_string_lossy().parse()?;
    let count: u64 = args.next().ok_or("quantidade ausente")?.to_string_lossy().parse()?;
    let (menu, trail, long) = match args.next() {
        None => (false, false, false),
        Some(flag) if flag == "--menu" => (true, false, false),
        Some(flag) if flag == "--trilha" => (true, true, false),
        Some(flag) if flag == "--trilha-longa" => (true, true, true),
        _ => return Err("argumentos inválidos".into()),
    };
    if !(1..=64).contains(&count) || args.next().is_some() { return Err("argumentos inválidos".into()); }
    if menu { println!("END_MENU_AUDIT_AT_CREATION"); }
    let catalog_started = Instant::now();
    let cat = load_baked_catalog(&local)?;
    let catalog_ms = catalog_started.elapsed().as_millis();
    let mut elapsed_us = Vec::with_capacity(count as usize);
    let mut passed = 0;
    let mut walk_counts = [0; 4];
    let mut distances = Vec::with_capacity(count as usize);
    for seed in from..from.checked_add(count).ok_or("overflow da seed")? {
        let started = Instant::now();
        let outcome = if menu {
            verify_reachable_new_world_ship(seed, &cat).map(|(proof, d)| (proof, Some(d)))
        } else {
            verify_new_world_ship(seed, &cat).map(|proof| (proof, None))
        };
        let micros = started.elapsed().as_micros();
        match outcome {
            Ok((proof, checked_distance)) => {
                elapsed_us.push(micros);
                assert!(proof.plan().ship_rewards_only());
                match audit_new_world_gateway(seed, &proof) {
                    Ok(distance) if checked_distance.is_none_or(|d| d == distance) => distances.push(distance),
                    Ok(distance) => eprintln!("END_GATEWAY_UNSAFE seed={seed}: distância divergente: {checked_distance:?} / {distance}"),
                    Err(reason) => eprintln!("END_GATEWAY_UNSAFE seed={seed}: {reason}"),
                }
                if trail {
                    let before = Instant::now();
                    let result = if long { audit_gateway_walk_long(seed, &proof)? } else { audit_gateway_walk(seed, &proof)? };
                    walk_counts[match result {
                        GatewayWalk::Proven { .. } => 0,
                        GatewayWalk::OutsideSearch { .. } => 1,
                        GatewayWalk::NoPath => 2,
                        GatewayWalk::ReplayRejected => 3,
                    }] += 1;
                    println!("END_TRAIL seed={seed} check_ms={} resultado={result:?}", before.elapsed().as_millis());
                }
                if passed == 0 { verify_native_save(seed, &cat, proof)?; }
                passed += 1;
                println!("END_PLAN_OK seed={seed}");
            }
            Err(err) => eprintln!("END_KEEP_LEGACY seed={seed}: {err}"),
        }
    }
    println!("END_PLAN_SUMMARY verificados={passed} amostra={count}");
    distances.sort_unstable();
    println!("END_GATEWAY_AUDIT chegadas={} amostra={count} min={:?} max={:?}",
        distances.len(), distances.first(), distances.last());
    require_complete_sample(count as usize, passed, distances.len())?;
    if trail {
        let [proven, outside, no_path, replay] = walk_counts;
        println!("END_TRAIL_SUMMARY pe={proven} fora={outside} sem_rota={no_path} replay_recusado={replay} amostra={count}");
    }
    elapsed_us.sort_unstable();
    // Nearest rank; a validação adicional de save não entra na medição.
    let pick = |percent: usize| elapsed_us[(elapsed_us.len()*percent).div_ceil(100)-1];
    println!("END_PLAN_COST catalog_ms={catalog_ms} mediana_us={} p95_us={} max_us={} aceitas={passed}",
        pick(50), pick(95), elapsed_us.last().unwrap());
    Ok(())
}
