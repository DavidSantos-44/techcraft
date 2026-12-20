//! Envelope experimental do bando. Nenhum leitor comum aceita v48.
use super::{crc32, split_experimental_timing, timing_body, wrap_experimental_timing, SaveError,
    EXPERIMENTAL_TIMING_VERSION};
use crate::phantom_attempt::{JavaChunkOccupation, JavaWorldClock, NaturalPhantomPlanner};
use crate::phantom_flight::{decode_living_phantoms, encode_living_phantoms, LivingPhantom,
    FLIGHT_CHECKPOINT_SIZE};

const VERSION: u32 = 48;
const TAG: &[u8; 4] = b"PNS1";
const PLANNER_SIZE: usize = 23;
const MAX_FLOCK_SIZE: usize = 5 + 4 * (FLIGHT_CHECKPOINT_SIZE + 5);

#[derive(Debug)]
pub struct PhantomNaturalSnapshot {
    pub clock: JavaWorldClock,
    pub occupied: JavaChunkOccupation,
    pub planner: NaturalPhantomPlanner,
    pub flock: Vec<LivingPhantom>,
}

/// Preserva o save convencional e o relógio regional; adiciona somente a
/// cadência e membros ainda vivos. Despojos continuam no save do mundo.
pub fn wrap_natural_phantom(
    base: Vec<u8>, state: &PhantomNaturalSnapshot,
) -> Result<Vec<u8>, SaveError> {
    let mut bytes = wrap_experimental_timing(base, state.clock, &state.occupied)?;
    let flock = encode_living_phantoms(&state.flock).ok_or(SaveError::CorruptChunk)?;
    bytes.truncate(bytes.len() - 4);
    bytes[4..8].copy_from_slice(&VERSION.to_le_bytes());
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
    if &body[foot + 2..] != TAG { return Err(SaveError::CorruptChunk); }
    let len = usize::from(u16::from_le_bytes(body[foot..foot + 2].try_into().unwrap()));
    if !(5..=MAX_FLOCK_SIZE).contains(&len) { return Err(SaveError::CorruptChunk); }
    let flock_start = foot.checked_sub(len).ok_or(SaveError::Truncated)?;
    let planner_start = flock_start.checked_sub(PLANNER_SIZE).filter(|&n| n >= 8)
        .ok_or(SaveError::Truncated)?;
    let planner = NaturalPhantomPlanner::restore_checkpoint(&body[planner_start..flock_start])
        .ok_or(SaveError::CorruptChunk)?;
    let flock = decode_living_phantoms(&body[flock_start..foot]).ok_or(SaveError::CorruptChunk)?;
    let mut timing = body[..planner_start].to_vec();
    timing[4..8].copy_from_slice(&EXPERIMENTAL_TIMING_VERSION.to_le_bytes());
    timing.extend_from_slice(&crc32(&timing).to_le_bytes());
    let (base, clock, occupied) = split_experimental_timing(&timing)?;
    Ok((base, PhantomNaturalSnapshot { clock, occupied, planner, flock }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chunk::{Chunk, ChunkPos}, math::Vec3, phantom_flight::Flight, world::World};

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
            clock: JavaWorldClock::from_ticks(90_000, 23),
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
