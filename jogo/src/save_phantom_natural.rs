//! Envelope experimental do bando. Nenhum leitor comum aceita v48.
use super::{crc32, split_experimental_timing, timing_body, wrap_experimental_timing, SaveError,
    EXPERIMENTAL_TIMING_VERSION};
use std::path::Path;
use super::{clock_trial_overworld, checked_save_write_in_scope, game_from_bytes, save_version_of, SaveGame};
use crate::phantom_arena::{clock_state, is_clock_save, ArenaState};
use crate::phantom_attempt::{JavaChunkOccupation, JavaWorldClock, NaturalPhantomPlanner};
use crate::phantom_flight::{decode_living_phantoms, encode_living_phantoms, LivingPhantom,
    FLIGHT_CHECKPOINT_SIZE};

const VERSION: u32 = 48;
const TAG: &[u8; 4] = b"PNS2";
const LEGACY_TAG: &[u8; 4] = b"PNS1";
const PLANNER_SIZE: usize = 23;
const MAX_FLOCK_SIZE: usize = 5 + 4 * (FLIGHT_CHECKPOINT_SIZE + 5);

#[derive(Debug)]
pub struct PhantomNaturalSnapshot {
    pub clock: JavaWorldClock,
    pub visual_day_fraction: f32,
    pub occupied: JavaChunkOccupation,
    pub planner: NaturalPhantomPlanner,
    pub flock: Vec<LivingPhantom>,
}

/// Preserva o save convencional e o relógio regional; adiciona somente a
/// cadência e membros ainda vivos. Despojos continuam no save do mundo.
pub fn wrap_natural_phantom(
    base: Vec<u8>, state: &PhantomNaturalSnapshot,
) -> Result<Vec<u8>, SaveError> {
    if !(0.0..1.0).contains(&state.visual_day_fraction) { return Err(SaveError::CorruptChunk); }
    let mut bytes = wrap_experimental_timing(base, state.clock, &state.occupied)?;
    let flock = encode_living_phantoms(&state.flock).ok_or(SaveError::CorruptChunk)?;
    bytes.truncate(bytes.len() - 4);
    bytes[4..8].copy_from_slice(&VERSION.to_le_bytes());
    bytes.extend_from_slice(&state.visual_day_fraction.to_le_bytes());
    bytes.extend_from_slice(&state.planner.checkpoint());
    bytes.extend_from_slice(&flock);
    bytes.extend_from_slice(&(flock.len() as u16).to_le_bytes());
    bytes.extend_from_slice(TAG);
    bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
    Ok(bytes)
}

/// Extrai o save original byte a byte. Um leitor que ignorasse estes
/// campos perderia os phantoms vivos, e por isso v48 precisa opt-in explícito.
pub fn split_natural_phantom(bytes: &[u8]) -> Result<(Vec<u8>, PhantomNaturalSnapshot), SaveError> {
    let (body, outer) = timing_body(bytes)?;
    if outer != VERSION { return Err(SaveError::UnsupportedVersion(outer)); }
    let foot = body.len().checked_sub(6).filter(|&n| n >= 8).ok_or(SaveError::Truncated)?;
    let legacy = match &body[foot + 2..] {
        tag if tag == TAG => false,
        tag if tag == LEGACY_TAG => true,
        _ => return Err(SaveError::CorruptChunk),
    };
    let len = usize::from(u16::from_le_bytes(body[foot..foot + 2].try_into().unwrap()));
    if !(5..=MAX_FLOCK_SIZE).contains(&len) { return Err(SaveError::CorruptChunk); }
    let flock_start = foot.checked_sub(len).ok_or(SaveError::Truncated)?;
    let planner_start = flock_start.checked_sub(PLANNER_SIZE).filter(|&n| n >= 8)
        .ok_or(SaveError::Truncated)?;
    let planner = NaturalPhantomPlanner::restore_checkpoint(&body[planner_start..flock_start])
        .ok_or(SaveError::CorruptChunk)?;
    let flock = decode_living_phantoms(&body[flock_start..foot]).ok_or(SaveError::CorruptChunk)?;
    let timing_end = planner_start.checked_sub(if legacy { 0 } else { 4 })
        .filter(|&n| n >= 8).ok_or(SaveError::Truncated)?;
    let phase = if legacy { None } else {
        let phase = f32::from_le_bytes(body[timing_end..planner_start].try_into().unwrap());
        if !(0.0..1.0).contains(&phase) { return Err(SaveError::CorruptChunk); }
        Some(phase)
    };
    let mut timing = body[..timing_end].to_vec();
    timing[4..8].copy_from_slice(&EXPERIMENTAL_TIMING_VERSION.to_le_bytes());
    timing.extend_from_slice(&crc32(&timing).to_le_bytes());
    let (base, clock, occupied) = split_experimental_timing(&timing)?;
    let visual_day_fraction = phase.unwrap_or_else(|| cycle_fraction(clock));
    Ok((base, PhantomNaturalSnapshot { clock, visual_day_fraction, occupied, planner, flock }))
}

fn cycle_fraction(clock: JavaWorldClock) -> f32 {
    (clock.day_ticks() % 24_000) as f32 / 24_000.0
}

fn ready_surface(game: &SaveGame) -> Result<&crate::world::World, SaveError> {
    clock_trial_overworld(game).filter(|world| clock_state(world) == Some(ArenaState::Ready))
        .ok_or(SaveError::CorruptChunk)
}

pub fn load_natural_phantom(path: &Path, root: &Path) -> Result<(SaveGame, PhantomNaturalSnapshot), SaveError> {
    if !is_clock_save(path, root) { return Err(SaveError::CorruptChunk); }
    let bytes = std::fs::read(path)?;
    if save_version_of(&bytes) == Some(VERSION) {
        let (base, state) = split_natural_phantom(&bytes)?;
        let game = game_from_bytes(&base)?;
        ready_surface(&game)?;
        return Ok((game, state));
    }
    let (game, clock, occupied) = if save_version_of(&bytes) == Some(EXPERIMENTAL_TIMING_VERSION) {
        let (base, clock, occupied) = split_experimental_timing(&bytes)?;
        (game_from_bytes(&base)?, clock, occupied)
    } else {
        (game_from_bytes(&bytes)?, JavaWorldClock::from_ticks(16_800, 0), JavaChunkOccupation::default())
    };
    let seed = ready_surface(&game)?.seed;
    Ok((game, PhantomNaturalSnapshot {
        clock, visual_day_fraction: cycle_fraction(clock), occupied,
        planner: NaturalPhantomPlanner::seeded(seed), flock: Vec::new(),
    }))
}

pub fn save_natural_phantom(
    path: &Path, root: &Path, base: Vec<u8>, state: &PhantomNaturalSnapshot,
) -> Result<(), SaveError> {
    let new_game = game_from_bytes(&base)?;
    let new_surface = ready_surface(&new_game)?;
    let (previous, _) = load_natural_phantom(path, root)?;
    if ready_surface(&previous)?.seed != new_surface.seed { return Err(SaveError::CorruptChunk); }
    let encoded = wrap_natural_phantom(base, state)?;
    checked_save_write_in_scope(path, &encoded, &[EXPERIMENTAL_TIMING_VERSION, VERSION])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chunk::{Chunk, ChunkPos}, math::Vec3, phantom_flight::Flight, world::World};

    #[test]
    fn phantom_natural_disco_migra_so_bancada_e_mantem_backup_v47() {
        use crate::phantom_arena::{stamp_clock_signature, CLOCK_SEED, CLOCK_SLUG, PLAYER_FEET};
        let root = std::env::temp_dir().join(format!("techcraft-natural-io-{}", std::process::id()));
        let dir = root.join("mundos").join(CLOCK_SLUG);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mundo.dvxl");
        let mut world = World::new(CLOCK_SEED);
        let mark = crate::phantom_arena::MARK;
        world.insert_chunk(Chunk::new(ChunkPos::from_world(mark.x,mark.z)));
        assert!(stamp_clock_signature(&mut world));
        let player = super::super::PlayerSave::new(PLAYER_FEET,0.,0.,PLAYER_FEET,crate::survival::SurvivalState::new());
        let base = super::super::game_to_bytes(&world, Some(&player), &std::collections::HashMap::new());
        let old_clock = JavaWorldClock::from_ticks(17_300, 500);
        let old = wrap_experimental_timing(base.clone(), old_clock, &JavaChunkOccupation::default()).unwrap();
        std::fs::write(&path, &old).unwrap();
        let (game, state) = load_natural_phantom(&path, &root).unwrap();
        assert_eq!(game.world.seed, CLOCK_SEED);
        assert_eq!(state.clock, old_clock);
        assert!(state.flock.is_empty());
        save_natural_phantom(&path, &root, base.clone(), &state).unwrap();
        assert_eq!(std::fs::read(super::super::version_backup_path(&path,47)).unwrap(), old);
        let first = std::fs::read(&path).unwrap();
        assert_eq!(save_version_of(&first),Some(48));
        assert!(super::super::load_clock_trial_timing(&path,&root).is_err());
        assert!(super::super::save_clock_trial_timing(&path,&root,base.clone(),old_clock,&state.occupied).is_err());
        assert!(super::super::save_game(&world,&player,&std::collections::HashMap::new(),&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),first);
        let foreign = root.join("mundo.dvxl");
        std::fs::write(&foreign,&old).unwrap();
        assert!(save_natural_phantom(&foreign,&root,base.clone(),&state).is_err());
        assert_eq!(std::fs::read(&foreign).unwrap(),old);
        let mut corrupt=first;
        corrupt[10] ^= 1;
        std::fs::write(&path,&corrupt).unwrap();
        assert!(save_natural_phantom(&path,&root,base,&state).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),corrupt);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn phantom_envelope_preserva_base_bando_relogio_e_bloqueia_leitores_antigos() {
        let mut world = World::new(30);
        let chunk = ChunkPos::new(0, 0);
        world.insert_chunk(Chunk::new(chunk));
        let center = Vec3::new(7.5, 150.5, 7.5);
        let member = LivingPhantom { flight: Flight::new(&world, center, 913).unwrap(), health: 5.75, burn_ticks: 3 };
        let mut occupied = JavaChunkOccupation::default();
        occupied.record(5, chunk, true, true, [[7.5, 7.5]]);
        let state = PhantomNaturalSnapshot {
            clock: JavaWorldClock::from_ticks(90_000, 23), visual_day_fraction: 0.72,
            occupied,
            planner: NaturalPhantomPlanner::seeded(30),
            flock: vec![member],
        };
        let base = super::super::world_to_bytes(&world);
        let encoded = wrap_natural_phantom(base.clone(), &state).unwrap();
        assert!(super::super::world_from_bytes(&encoded).is_err());
        assert!(split_experimental_timing(&encoded).is_err());
        let (original, loaded) = split_natural_phantom(&encoded).unwrap();
        assert_eq!(original, base);
        assert_eq!(loaded.clock, state.clock);
        assert_eq!(loaded.visual_day_fraction, 0.72);
        assert_eq!(loaded.occupied, state.occupied);
        assert_eq!(loaded.planner, state.planner);
        assert_eq!(loaded.flock, [member]);
        assert_eq!(wrap_natural_phantom(original, &loaded).unwrap(), encoded);
        let (plain, mut loaded) = split_natural_phantom(&encoded).unwrap();
        loaded.flock.clear();
        let no_survivors = wrap_natural_phantom(plain, &loaded).unwrap();
        assert!(split_natural_phantom(&no_survivors).unwrap().1.flock.is_empty());
        let mut damaged = encoded;
        damaged.truncate(damaged.len() - 4);
        let count = damaged.len() - 6;
        damaged[count..count + 2].copy_from_slice(&u16::MAX.to_le_bytes());
        damaged.extend_from_slice(&crc32(&damaged).to_le_bytes());
        assert!(split_natural_phantom(&damaged).is_err());
    }
}
