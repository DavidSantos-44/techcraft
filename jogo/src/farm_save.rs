//! Codec opcional de curral. Não grava animais selvagens nem o modo amor.
use crate::{
    chunk::WORLD_HEIGHT,
    math::Vec3,
    mobs::{mob_def, MobKind},
};
pub(crate) const CAP: usize = 4096;
const ROW_BYTES: usize = 33;
const MAGIC: &[u8; 4] = b"FAR1";
const MAGIC_FUR: &[u8; 4] = b"FAR2";
pub(crate) const MAGIC_COLOR: &[u8; 4] = b"FAR3";
pub(crate) const MAGIC_MOOSHROOM: &[u8;4]=b"FAR4";

/// Consulta no payload já validado: FAR4 pode conter lã colorida junto
/// das duas espécies novas. Não muda o significado do envelope v58.
pub(crate) fn has_sheep_color(data:&[u8])->bool{
    if data.starts_with(MAGIC_COLOR){return true;}
    if !data.starts_with(MAGIC_MOOSHROOM){return false;}
    let Some(count)=data.get(4..6).map(|v|u16::from_le_bytes(v.try_into().unwrap())as usize)else{return false;};
    data.get(6..6+count*ROW_BYTES).is_some_and(|rows|
        rows.chunks_exact(ROW_BYTES).any(|row|row[0]&7==1&&row[0]&0x78!=0))
}
use crate::dye_palette::DyeColor;
const SHORN: u8 = 0x80;
const LAYING: &[u8; 4] = b"LAY1";
const LAYING_ROW_BYTES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FarmRecord {
    pub id: u64,
    pub kind: MobKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub juvenile_ticks: u16,
    pub cooldown_ticks: u16,
    pub sheared: bool,
    pub wool_color: DyeColor,
    /// Segundos de mundo ativo até a próxima postura, ou o fallback legado.
    pub egg_seconds_left: Option<f64>,
}

fn encode_kind(kind: MobKind) -> Option<u8> {
    Some(match kind {
        MobKind::Sheep => 1,
        MobKind::Pig => 2,
        MobKind::Rabbit => 3,
        MobKind::Cow => 4,
        MobKind::Chicken => 5,
        MobKind::MooshroomRed=>6,
        MobKind::MooshroomBrown=>7,
        _ => return None,
    })
}
fn decode_kind(tag: u8) -> Option<MobKind> {
    Some(match tag {
        1 => MobKind::Sheep,
        2 => MobKind::Pig,
        3 => MobKind::Rabbit,
        4 => MobKind::Cow,
        5 => MobKind::Chicken,
        6=>MobKind::MooshroomRed,
        7=>MobKind::MooshroomBrown,
        _ => return None,
    })
}
fn valid(r: FarmRecord) -> bool {
    r.id != 0
        && encode_kind(r.kind).is_some()
        && r.pos.x.abs() < 30_000_000.0
        && r.pos.z.abs() < 30_000_000.0
        && (0.0..WORLD_HEIGHT as f32).contains(&r.pos.y)
        && r.yaw.is_finite()
        && (0.0..=mob_def(r.kind).max_health).contains(&r.health)
        && r.health > 0.0
        && (r.kind == MobKind::Sheep || r.wool_color == DyeColor::White)
        && (!r.sheared || (r.kind == MobKind::Sheep && r.juvenile_ticks == 0))
        && r.egg_seconds_left.is_none_or(|s| r.kind == MobKind::Chicken
            && s > 0.0 && s <= crate::mobs::CHICKEN_EGG_MAX_SECS)
        && !(r.juvenile_ticks > 0 && r.cooldown_ticks > 0)
        && u64::from(r.juvenile_ticks) <= crate::breeding::GROW_TICKS
        && u64::from(r.cooldown_ticks) <= crate::breeding::COOLDOWN_TICKS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FarmCodecError {
    BadMagic,
    Truncated,
    InvalidRecord,
    TooMany,
    Duplicate,
}

pub fn encode(rows: &[FarmRecord]) -> Result<Vec<u8>, FarmCodecError> {
    if rows.len() > CAP {
        return Err(FarmCodecError::TooMany);
    }
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let mut ordered = rows.to_vec();
    ordered.sort_unstable_by_key(|r| r.id);
    if ordered.windows(2).any(|w| w[0].id == w[1].id) {
        return Err(FarmCodecError::Duplicate);
    }
    let mut out = Vec::with_capacity(6 + ordered.len() * ROW_BYTES);
    let color_format = ordered.iter().any(|r| r.wool_color != DyeColor::White);
    let mooshroom=ordered.iter().any(|r|r.kind.is_mooshroom());
    out.extend_from_slice(if mooshroom{MAGIC_MOOSHROOM}else if color_format { MAGIC_COLOR } else if ordered.iter().any(|r| r.sheared) { MAGIC_FUR } else { MAGIC });
    out.extend_from_slice(&(ordered.len() as u16).to_le_bytes());
    for &r in &ordered {
        if !valid(r) {
            return Err(FarmCodecError::InvalidRecord);
        }
        out.push(encode_kind(r.kind).unwrap() | (r.wool_color as u8) << 3 | if r.sheared { SHORN } else { 0 });
        out.extend_from_slice(&r.id.to_le_bytes());
        for v in [r.pos.x, r.pos.y, r.pos.z, r.yaw, r.health] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&r.juvenile_ticks.to_le_bytes());
        out.extend_from_slice(&r.cooldown_ticks.to_le_bytes());
    }
    // Sufixo opcional: 6 B de cabeçalho + 10 B só por galinha gravada.
    // Registros sem relógio mantêm os bytes antigos.
    let timers = ordered.iter().filter(|r| r.egg_seconds_left.is_some()).count();
    if timers > 0 {
        out.extend_from_slice(LAYING);
        out.extend_from_slice(&(timers as u16).to_le_bytes());
        for (index, r) in ordered.iter().enumerate() {
            if let Some(left) = r.egg_seconds_left {
                out.extend_from_slice(&(index as u16).to_le_bytes());
                out.extend_from_slice(&left.to_le_bytes());
            }
        }
    }
    Ok(out)
}

/// Devolve a quantidade consumida para o save continuar lendo seções
/// irmãs, como os metadados de correnteza RIV1.
pub fn decode(data: &[u8]) -> Result<(Vec<FarmRecord>, usize), FarmCodecError> {
    let (fur_format,color_format,mooshroom_format) = match data.get(..4) {
        Some(magic) if magic == MAGIC => (false,false,false),
        Some(magic) if magic == MAGIC_FUR => (true,false,false),
        Some(magic) if magic == MAGIC_COLOR => (true,true,false),
        Some(magic) if magic == MAGIC_MOOSHROOM => (true,true,true),
        _ => return Err(FarmCodecError::BadMagic),
    };
    let count = u16::from_le_bytes(
        data.get(4..6)
            .ok_or(FarmCodecError::Truncated)?
            .try_into()
            .unwrap(),
    ) as usize;
    if count > CAP {
        return Err(FarmCodecError::TooMany);
    }
    let len = 6 + count * ROW_BYTES;
    let body = data.get(6..len).ok_or(FarmCodecError::Truncated)?;
    let mut out = Vec::with_capacity(count);
    let mut prev = 0;
    for row in body.chunks_exact(ROW_BYTES) {
        let tag = if color_format { row[0] & 7 } else if fur_format { row[0] & !SHORN } else { row[0] };
        let kind = decode_kind(tag).ok_or(FarmCodecError::InvalidRecord)?;
        if kind.is_mooshroom()&&!mooshroom_format{return Err(FarmCodecError::InvalidRecord);}
        let id = u64::from_le_bytes(row[1..9].try_into().unwrap());
        let f32_at = |i: usize| f32::from_le_bytes(row[i..i + 4].try_into().unwrap());
        let u16_at = |i: usize| u16::from_le_bytes(row[i..i + 2].try_into().unwrap());
        let r = FarmRecord {
            id,
            kind,
            pos: Vec3::new(f32_at(9), f32_at(13), f32_at(17)),
            yaw: f32_at(21),
            health: f32_at(25),
            juvenile_ticks: u16_at(29),
            cooldown_ticks: u16_at(31),
            sheared: fur_format && row[0] & SHORN != 0,
            wool_color: if color_format { DyeColor::ALL[((row[0] >> 3) & 15) as usize] } else { DyeColor::White },
            egg_seconds_left: None,
        };
        if !valid(r) {
            return Err(FarmCodecError::InvalidRecord);
        }
        if id <= prev {
            return Err(FarmCodecError::Duplicate);
        }
        prev = id;
        out.push(r);
    }
    if mooshroom_format && !out.iter().any(|r|r.kind.is_mooshroom()){return Err(FarmCodecError::InvalidRecord);}
    if color_format && !mooshroom_format && !out.iter().any(|r|r.wool_color!=DyeColor::White) { return Err(FarmCodecError::InvalidRecord); }
    let suffix = &data[len..];
    if !suffix.starts_with(LAYING) {
        return Ok((out, len));
    }
    let timers = u16::from_le_bytes(
        suffix.get(4..6).ok_or(FarmCodecError::Truncated)?.try_into().unwrap()
    ) as usize;
    if timers == 0 || timers > out.len() {
        return Err(FarmCodecError::InvalidRecord);
    }
    let suffix_len = 6 + timers * LAYING_ROW_BYTES;
    let body = suffix.get(6..suffix_len).ok_or(FarmCodecError::Truncated)?;
    let mut previous = None;
    for row in body.chunks_exact(LAYING_ROW_BYTES) {
        let index = u16::from_le_bytes(row[..2].try_into().unwrap()) as usize;
        if previous.is_some_and(|p| p >= index) {
            return Err(FarmCodecError::Duplicate);
        }
        previous = Some(index);
        let record = out.get_mut(index).ok_or(FarmCodecError::InvalidRecord)?;
        record.egg_seconds_left = Some(f64::from_le_bytes(row[2..].try_into().unwrap()));
        if !valid(*record) {
            return Err(FarmCodecError::InvalidRecord);
        }
    }
    Ok((out, len + suffix_len))
}

pub fn snapshot(mobs: &[crate::mobs::Mob], now: u64) -> Vec<FarmRecord> {
    use crate::breeding::{age, AnimalAge};
    mobs.iter()
        .filter_map(|mob| {
            if !mob.farm_kept || mob.health <= 0.0 || mob.eco_id.is_some() {
                return None;
            }
            encode_kind(mob.kind)?;
            let left = |until: u64| until.saturating_sub(now).min(u16::MAX as u64) as u16;
            let (juvenile_ticks, cooldown_ticks) = match age(mob, now) {
                AnimalAge::Juvenile { until } => (left(until), 0),
                AnimalAge::Cooldown { until } => (0, left(until)),
                _ => (0, 0), // amor não persiste
            };
            Some(FarmRecord {
                id: mob.id,
                kind: mob.kind,
                pos: mob.pos,
                yaw: mob.yaw,
                health: mob.health,
                juvenile_ticks,
                cooldown_ticks,
                sheared: mob.is_sheared(),
                wool_color: mob.wool_color(),
                egg_seconds_left: mob.egg_remaining_secs(),
            })
        })
        .collect()
}

pub fn restore(mobs: &mut Vec<crate::mobs::Mob>, records: &[FarmRecord], now: u64) {
    use crate::breeding::AnimalAge;
    let mut used = mobs
        .iter()
        .map(|m| m.id)
        .collect::<std::collections::HashSet<_>>();
    for &r in records {
        if !valid(r) || !used.insert(r.id) {
            continue;
        }
        let mut mob = crate::mobs::Mob::new(r.kind, r.pos, r.id);
        mob.id = r.id;
        mob.farm_kept = true;
        mob.restore_sheared(r.sheared);
        mob.restore_wool_color(r.wool_color);
        mob.yaw = r.yaw;
        mob.health = r.health;
        if let Some(left) = r.egg_seconds_left { mob.restore_egg_remaining(left); }
        mob.breeding = if r.juvenile_ticks > 0 {
            AnimalAge::Juvenile {
                until: now.saturating_add(r.juvenile_ticks as u64),
            }
        } else if r.cooldown_ticks > 0 {
            AnimalAge::Cooldown {
                until: now.saturating_add(r.cooldown_ticks as u64),
            }
        } else {
            AnimalAge::Adult
        };
        mobs.push(mob);
    }
}
