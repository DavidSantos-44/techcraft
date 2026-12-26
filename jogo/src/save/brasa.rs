//! Optional outer envelope. Only surviving charged bodies persist. Never persist a lit fuse.
use super::*;
pub(super) const VERSION: u32 = u32::from_le_bytes(*b"BRS1");
const RECORD: usize = 1 + 8 + 8 * 4;
pub(super) fn wrap(
    mut out: Vec<u8>,
    world: &World,
    e: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let base = out.len();
    for (w, e) in std::iter::once((world, e)).chain(others.iter().copied()) {
        if let Some(v) = &e.village {
            for m in v
                .mobs
                .iter()
                .filter(|m| m.kind == MobKind::Creeper && m.creeper_charged && m.health > 0.)
            {
                out.push(w.dimension.id());
                out.extend(m.id.to_le_bytes());
                for f in [
                    m.pos.x, m.pos.y, m.pos.z, m.vel.x, m.vel.y, m.vel.z, m.yaw, m.health,
                ] {
                    out.extend(f.to_le_bytes());
                }
            }
        }
    }
    if out.len() == base {
        return out;
    }
    let inner: [u8; 4] = out[4..8].try_into().unwrap();
    out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out.extend((base as u64).to_le_bytes());
    out.extend(inner);
    out.extend(crc32(&out).to_le_bytes());
    out
}
pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    let (body, _) = timing_body(data)?;
    let footer = body
        .len()
        .checked_sub(12)
        .filter(|n| *n >= 12)
        .ok_or(SaveError::CorruptChunk)?;
    let n = usize::try_from(u64::from_le_bytes(
        body[footer..footer + 8].try_into().unwrap(),
    ))
    .map_err(|_| SaveError::CorruptChunk)?;
    let inner = &body[footer + 8..];
    if n < 12 || n >= footer || (footer - n) % RECORD != 0 || inner == b"BRS1" {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = body[..n].to_vec();
    base[4..8].copy_from_slice(inner);
    let mut game = game_from_bytes(&base)?;
    for r in body[n..footer].chunks_exact(RECORD) {
        let target = if game.dimension.id() == r[0] {
            &mut game.village_mobs
        } else {
            &mut game
                .others
                .iter_mut()
                .find(|d| d.world.dimension.id() == r[0])
                .ok_or(SaveError::CorruptChunk)?
                .village_mobs
        };
        let id = u64::from_le_bytes(r[1..9].try_into().unwrap());
        let a: [f32; 8] = std::array::from_fn(|i| {
            f32::from_le_bytes(r[9 + i * 4..13 + i * 4].try_into().unwrap())
        });
        if !a.iter().all(|x| x.is_finite())
            || a[7] <= 0.
            || target
                .iter()
                .any(|m| m.id == id && m.kind == MobKind::Creeper)
        {
            return Err(SaveError::CorruptChunk);
        }
        let mut m = Mob::new(MobKind::Creeper, Vec3::new(a[0], a[1], a[2]), id);
        m.id = id;
        m.creeper_charged = true;
        m.vel = Vec3::new(a[3], a[4], a[5]);
        m.yaw = a[6];
        m.health = a[7];
        target.push(m);
    }
    Ok(game)
}

#[test]
fn old_and_charged_roundtrip() {
    let world = World::new(123);
    let village = crate::village::VillageState::default();
    let encode = |mobs: &[Mob]| {
        let extra = SaveExtras {
            furnaces: &HashMap::new(),
            chests: &HashMap::new(),
            button_timers: &HashMap::new(),
            enchanting: &HashMap::new(),
            anvils: &HashMap::new(),
            tech: None,
            village: Some(VillageSave {
                state: &village,
                mobs,
            }),
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };

        game_to_bytes_extras(&world, None, &extra)
    };
    let mut m = Mob::new(MobKind::Creeper, Vec3::ZERO, 98);
    let old = encode(std::slice::from_ref(&m));
    assert_ne!(save_version_of(&old), Some(VERSION));
    assert!(game_from_bytes(&old).is_ok());
    m.creeper_charged = true;
    m.health = 7.;
    m.vel.x = 1.;
    let mut bytes = encode(std::slice::from_ref(&m));
    assert_eq!(save_version_of(&bytes), Some(VERSION));
    let game = game_from_bytes(&bytes).unwrap();
    assert_eq!(game.village_mobs.len(), 1);
    let saved = &game.village_mobs[0];
    assert!(saved.creeper_charged);
    assert_eq!((saved.id, saved.health, saved.vel.x), (m.id, 7., 1.));
    *bytes.last_mut().unwrap() ^= 1;
    assert!(game_from_bytes(&bytes).is_err());
}
