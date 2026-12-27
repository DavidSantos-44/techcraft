//! Optional outer envelope. Only surviving charged bodies persist. Never persist a lit fuse.
use super::*;
pub(super) const VERSION: u32 = u32::from_le_bytes(*b"BRS1");
const RECORD: usize = 1 + 8 + 8 * 4;
const MAX_RECORDS:usize=768;
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn valid(dim:Dimension,id:u64,a:&[f32;8])->bool{
    id!=0&&a.iter().all(|v|v.is_finite())&&a[0].abs()<=dim.coord_limit()as f32&&a[2].abs()<=dim.coord_limit()as f32
        &&a[1].abs()<=1_000_000.&&a[7]>0.&&a[7]<=crate::mobs::mob_def(MobKind::Creeper).max_health
}
pub(super) fn wrap(
    mut out: Vec<u8>,
    world: &World,
    e: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    if out.len()<12{return Vec::new();}
    let base = out.len();
    let mut ids=std::collections::HashSet::new();let mut count=0;
    let mut dims=std::collections::HashSet::new();
    for (w, e) in std::iter::once((world, e)).chain(others.iter().copied()) {
        if !dims.insert(w.dimension.id()){return Vec::new();}
        if let Some(v) = &e.village {
            if v.mobs.iter().any(|m|m.kind==MobKind::Creeper&&m.creeper_charged&&!m.health.is_finite()){return Vec::new();}
            for m in v
                .mobs
                .iter()
                .filter(|m| m.kind == MobKind::Creeper && m.creeper_charged && m.health > 0.)
            {
                #[cfg(feature="qa-creeper-archive-native")] if crate::creeper_native_archive::confirmed(m){continue;}
                // Direct egg native origin is not a natural census
                // receipt, but NCR1 still owns its charged body exactly.
                #[cfg(feature="qa-creeper-egg-direct")] if m.creeper_egg_body(){continue;}
                let a=[m.pos.x,m.pos.y,m.pos.z,m.vel.x,m.vel.y,m.vel.z,m.yaw,m.health];
                if !valid(w.dimension,m.id,&a)||!ids.insert((w.dimension.id(),m.id))
                    ||v.mobs.iter().filter(|other|other.id==m.id).count()!=1||count>=MAX_RECORDS{return Vec::new();}
                count+=1;out.push(w.dimension.id());out.extend(m.id.to_le_bytes());
                for f in a{out.extend(f.to_le_bytes());}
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
    if READING.with(|v|v.get()){return Err(SaveError::CorruptChunk);}
    let (body, version) = timing_body(data)?;
    if version!=VERSION{return Err(SaveError::CorruptChunk);}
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
    if n < 12 || n >= footer || (footer - n) % RECORD != 0 || (footer-n)/RECORD>MAX_RECORDS
        || inner == b"BRS1" || !supported_disk_version(u32::from_le_bytes(inner.try_into().unwrap())) {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = body[..n].to_vec();
    base[4..8].copy_from_slice(inner);
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;
    let mut game = game_from_bytes(&base)?;
    for r in body[n..footer].chunks_exact(RECORD) {
        let dim=Dimension::from_id(r[0]).ok_or(SaveError::CorruptChunk)?;
        let (world,target)=if game.dimension==dim{(&game.world,&mut game.village_mobs)}else{
            let other=game.others.iter_mut().find(|d|d.world.dimension==dim).ok_or(SaveError::CorruptChunk)?;
            (&other.world,&mut other.village_mobs)
        };
        let id = u64::from_le_bytes(r[1..9].try_into().unwrap());
        let a: [f32; 8] = std::array::from_fn(|i| {
            f32::from_le_bytes(r[9 + i * 4..13 + i * 4].try_into().unwrap())
        });
        if !valid(dim,id,&a)||target.iter().any(|m|m.id==id)
            ||world.farm_records().iter().any(|m|m.id==id)||world.squid_records().iter().any(|m|m.id==id)
            ||world.wolf_records().iter().any(|m|m.id==id)||world.armadillo_records().iter().any(|m|m.id==id)
            ||world.witch_records().iter().any(|m|m.id==id)||world.slime_records().iter().any(|m|m.id==id)
            ||world.husk_records().iter().any(|m|m.id==id)||world.cave_spider_records().iter().any(|m|m.id==id)
            ||world.stray_records().iter().any(|m|m.body.id==id)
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
    game.versao=VERSION;Ok(game)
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
    assert_eq!(game.versao,VERSION);
    let end=bytes.len()-4;let footer=end-12;let start=u64::from_le_bytes(bytes[footer..footer+8].try_into().unwrap())as usize;
    let mut plain=bytes[..start].to_vec();plain[4..8].copy_from_slice(&bytes[footer+8..end]);assert_eq!(plain,old);
    for (offset,patch) in [(start,vec![7]),(start+1,0u64.to_le_bytes().to_vec()),(start+9+7*4,21f32.to_le_bytes().to_vec())]{
        let mut malformed=bytes.clone();malformed[offset..offset+patch.len()].copy_from_slice(&patch);
        let crc=crc32(&malformed[..end]).to_le_bytes();malformed[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&malformed).is_err());
    }
    *bytes.last_mut().unwrap() ^= 1;
    assert!(game_from_bytes(&bytes).is_err());
    println!("BRASA_ARCHIVE_COMPAT_OK previous_exact=1 health_identity_dimension_invalid=3 crc=1");
}
