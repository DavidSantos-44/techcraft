//! Offline-only proof for the name attached to an ordinary horse item.
//! Never linked to World IO, App, saves, or the updater.
use super::{
    crc32, game_from_bytes, save_version_of, SaveError, SaveGame, SAVE_VERSION_PHANTOM_REST,
};
use crate::{
    dimension::Dimension,
    horse::{HorseEquipmentSlot as Slot, HorseRecord, CAP},
    item::{ItemId, ItemName, ITEM_SADDLE},
};

const VERSION_QA: u32 = 44;
const MAGIC: &[u8] = b"HNM1";
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_NAMES: usize = CAP * 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NamedEquipment {
    id: u32,
    slot: Slot,
    item: ItemId,
    name: ItemName,
}

fn key(entry: &NamedEquipment) -> (u32, u8) {
    (
        entry.id,
        match entry.slot {
            Slot::Saddle => 0,
            Slot::Armor => 1,
        },
    )
}

fn inner_version(data: &[u8]) -> Result<u32, SaveError> {
    save_version_of(data)
        .filter(|v| (16..=SAVE_VERSION_PHANTOM_REST).contains(v))
        .ok_or(SaveError::CorruptChunk)
}

fn horse_records(save: &SaveGame) -> &[HorseRecord] {
    if save.world.dimension == Dimension::Overworld {
        save.world.horse_records()
    } else {
        save.others
            .iter()
            .find(|d| d.dimension == Dimension::Overworld)
            .map_or(&[], |d| d.world.horse_records())
    }
}

fn valid(entries: &[NamedEquipment], horses: &[HorseRecord]) -> bool {
    entries.len() <= MAX_NAMES
        && entries.windows(2).all(|pair| key(&pair[0]) < key(&pair[1]))
        && entries.iter().all(|entry| {
            if entry.name.is_empty() {
                return false;
            }
            horses
                .iter()
                .filter(|h| h.tamed && h.health > 0.0)
                .find(|h| h.id == entry.id)
                .and_then(|horse| match entry.slot {
                    Slot::Saddle => horse.saddled.then_some(ITEM_SADDLE),
                    Slot::Armor => horse.armor.map(|a| a.item()),
                })
                == Some(entry.item)
        })
}

fn seal(inner: &[u8], entries: &[NamedEquipment]) -> Result<Vec<u8>, SaveError> {
    let version = inner_version(inner)?;
    if inner.len() > MAX_BYTES || !valid(entries, horse_records(&game_from_bytes(inner)?)) {
        return Err(SaveError::CorruptChunk);
    }
    if entries.is_empty() {
        return Ok(inner.to_vec());
    }
    let before_crc = inner.len().checked_sub(4).ok_or(SaveError::CorruptChunk)?;
    let mut out = inner[..before_crc].to_vec();
    out[4..8].copy_from_slice(&VERSION_QA.to_le_bytes());
    for entry in entries {
        let name = entry.name.as_str().as_bytes();
        out.extend_from_slice(&entry.id.to_le_bytes());
        out.push(key(entry).1);
        out.extend_from_slice(&entry.item.0.to_le_bytes());
        out.push(name.len() as u8);
        out.extend_from_slice(name);
    }
    out.extend_from_slice(&((out.len() - before_crc) as u32).to_le_bytes());
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&crc32(&out).to_le_bytes());
    if out.len() > MAX_BYTES {
        return Err(SaveError::CorruptChunk);
    }
    Ok(out)
}

fn open(data: &[u8]) -> Result<(Vec<u8>, Vec<NamedEquipment>), SaveError> {
    let fail = SaveError::CorruptChunk;
    if data.len() < 24 || data.len() > MAX_BYTES {
        return Err(fail);
    }
    if save_version_of(data) != Some(VERSION_QA) {
        inner_version(data)?;
        let _ = game_from_bytes(data)?;
        return Ok((data.to_vec(), Vec::new()));
    }
    let footer = data.len() - 16;
    let crc_at = data.len() - 4;
    let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    if &data[footer + 8..crc_at] != MAGIC || crc32(&data[..crc_at]) != word(crc_at) {
        return Err(fail);
    }
    let base = word(footer + 4);
    if !(16..=SAVE_VERSION_PHANTOM_REST).contains(&base) {
        return Err(fail);
    }
    let start = footer
        .checked_sub(word(footer) as usize)
        .filter(|&n| n >= 8 && n < footer)
        .ok_or(SaveError::CorruptChunk)?;
    let mut bytes = &data[start..footer];
    let mut entries = Vec::new();
    while !bytes.is_empty() {
        if bytes.len() < 9 || entries.len() == MAX_NAMES {
            return Err(SaveError::CorruptChunk);
        }
        let id = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let slot = match bytes[4] {
            0 => Slot::Saddle,
            1 => Slot::Armor,
            _ => return Err(SaveError::CorruptChunk),
        };
        let item = ItemId(u16::from_le_bytes(bytes[5..7].try_into().unwrap()));
        let n = usize::from(bytes[7]);
        let raw = bytes.get(8..8 + n).ok_or(SaveError::CorruptChunk)?;
        let text = std::str::from_utf8(raw).map_err(|_| SaveError::CorruptChunk)?;
        let name = ItemName::new(text)
            .filter(|name| name.as_str() == text)
            .ok_or(SaveError::CorruptChunk)?;
        entries.push(NamedEquipment {
            id,
            slot,
            item,
            name,
        });
        bytes = &bytes[8 + n..];
    }
    let mut inner = data[..start].to_vec();
    inner[4..8].copy_from_slice(&base.to_le_bytes());
    inner.extend_from_slice(&crc32(&inner).to_le_bytes());
    if !valid(&entries, horse_records(&game_from_bytes(&inner)?)) {
        return Err(SaveError::CorruptChunk);
    }
    Ok((inner, entries))
}

#[test]
fn cavalo_nome_qa_reabre_sem_mudar_bytes_da_base_ou_codigo_hor2() {
    use crate::{horse::HorseArmor, item::ITEM_GOLDEN_HORSE_ARMOR, math::Vec3, world::World};
    let mut world = World::new(61);
    assert!(world.set_horse_records(&[HorseRecord {
        id: 42,
        pos: Vec3::new(8.5, 80.0, 8.5),
        yaw: 0.0,
        tamed: true,
        saddled: true,
        temper: 100,
        health: 20.0,
        armor: Some(HorseArmor::Gold),
    }]));
    let inner = super::world_to_bytes(&world);
    assert_eq!(
        save_version_of(&inner),
        Some(super::SAVE_VERSION_HORSE_ARMOR)
    );
    assert_eq!(seal(&inner, &[]).unwrap(), inner);
    let saddle = NamedEquipment {
        id: 42,
        slot: Slot::Saddle,
        item: ITEM_SADDLE,
        name: ItemName::new("Vento do Norte").unwrap(),
    };
    let armor = NamedEquipment {
        id: 42,
        slot: Slot::Armor,
        item: ITEM_GOLDEN_HORSE_ARMOR,
        name: ItemName::new("Sol").unwrap(),
    };
    let data = seal(&inner, &[saddle, armor]).unwrap();
    assert_eq!(save_version_of(&data), Some(VERSION_QA));
    assert!(game_from_bytes(&data).is_err());
    assert_eq!(open(&data).unwrap(), (inner.clone(), vec![saddle, armor]));
    assert_eq!(open(&inner).unwrap(), (inner.clone(), Vec::new()));
    assert!(seal(&inner, &[saddle, saddle]).is_err());
    assert!(seal(&inner, &[armor, saddle]).is_err());
    assert!(seal(&inner, &[NamedEquipment { id: 43, ..saddle }]).is_err());
    assert!(seal(
        &inner,
        &[NamedEquipment {
            item: ITEM_SADDLE,
            ..armor
        }]
    )
    .is_err());
    assert!(open(&data[..data.len() - 2]).is_err());

    // A packet with a recomputed CRC still cannot bind to another horse.
    let mut altered = data;
    altered[inner.len() - 4..inner.len()].copy_from_slice(&99u32.to_le_bytes());
    let crc_at = altered.len() - 4;
    let checksum = crc32(&altered[..crc_at]);
    altered[crc_at..].copy_from_slice(&checksum.to_le_bytes());
    assert!(open(&altered).is_err());
}

#[test]
fn cavalo_nome_qa_preserva_hor2_em_dimensao_inativa_e_envelope_41() {
    use crate::{
        horse::HorseArmor,
        item::{ItemRegistry, ItemStack, ITEM_DIAMOND_HORSE_ARMOR, ITEM_PHANTOM_MEMBRANE},
        math::Vec3,
        survival::SurvivalState,
        world::World,
    };
    use std::collections::HashMap;
    let seed = 61;
    let world = World::new_dimension(seed, Dimension::Final);
    let mut overworld = World::new(seed);
    assert!(overworld.set_horse_records(&[HorseRecord {
        id: 8,
        pos: Vec3::new(8.5, 80.0, 8.5),
        yaw: 0.0,
        tamed: true,
        saddled: false,
        temper: 100,
        health: 15.5,
        armor: Some(HorseArmor::Diamond),
    }]));
    let (furnaces, chests, timers, enchanting, anvils) = (
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
    );
    let extras = super::SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &timers,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(
        &ItemRegistry::new(),
        ITEM_PHANTOM_MEMBRANE,
        1,
    ));
    let pos = Vec3::new(0.5, 110.0, 0.5);
    let player = super::PlayerSave::new(pos, 0.0, 0.0, pos, player);
    let inner = super::game_to_bytes_dimensions(
        seed,
        &world,
        Some(&player),
        &extras,
        &[(&overworld, &extras)],
    );
    assert_eq!(
        save_version_of(&inner),
        Some(super::SAVE_VERSION_ELYTRA_REPAIR)
    );
    let armor = NamedEquipment {
        id: 8,
        slot: Slot::Armor,
        item: ITEM_DIAMOND_HORSE_ARMOR,
        name: ItemName::new("Estrela").unwrap(),
    };
    let data = seal(&inner, &[armor]).unwrap();
    assert!(seal(&data, &[armor]).is_err(), "envelope recursivo");
    let (unwrapped, names) = open(&data).unwrap();
    assert_eq!(unwrapped, inner);
    assert_eq!(names, vec![armor]);
    let restored = game_from_bytes(&unwrapped).unwrap();
    assert_eq!(restored.player, Some(player));
    assert_eq!(restored.world.dimension, Dimension::Final);
    assert_eq!(horse_records(&restored)[0].health, 15.5);
}

mod lifecycle;
