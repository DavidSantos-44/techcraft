//! V114: envelope condicional dos enfeites de armadura.
//!
//! (A frente propôs v113, mas o allay/axolote/cabra já usa a
//! v113 nativa; no merge o envelope do enfeite foi renumerado
//! para v114 e envolve a v113 quando os dois coexistem.)
//!
//! O enfeite em si mora no byte alto livre do campo de
//! encantamentos do slot (ver `ferraria::Trim::code`), então o
//! corpo do save não muda de formato e save antigo (sem enfeite)
//! continua byte a byte igual. Este envelope só aparece quando há
//! alguma peça enfeitada: ele certifica quantas são (assinatura das
//! pilhas) e faz executável antigo recusar o arquivo em vez de
//! abrir e perder os enfeites em silêncio, no mesmo padrão dos
//! perfis de peixe/bloco de pedra vermelha.
//!
//! Cobertura da certificação: inventário/armadura/mão secundária/
//! baú do End do jogador, drops, molduras, fogueiras, baús,
//! fornalhas, bigornas, mesas de encantamento, suporte de poções,
//! máquinas/conduites/terminais/cinética e suportes de armadura,
//! nas três dimensões. Fora dela (conteúdo de caixa de shulker e
//! inventário de aldeão) o enfeite persiste no slot, só não dispara
//! o envelope sozinho.

use super::*;

const TAG: &[u8; 4] = b"TRM1";
const FOOT: &[u8; 4] = b"TRMF";
pub(super) const VERSION: u32 = 114;

fn trimmed(stack: ItemStack) -> bool {
    stack.trim.is_some()
}

fn live_claims(
    player: Option<&PlayerSave>,
    world: &World,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<ItemStack> {
    let mut claims = fish_bucket_profile::live_claims(player, world, extras, others, trimmed);
    for w in std::iter::once(world).chain(others.iter().map(|(w, _)| *w)) {
        for stand in w.armor_stands() {
            for stack in stand.armor.into_iter().flatten() {
                if trimmed(stack) {
                    claims.push(stack);
                }
            }
        }
    }
    claims
}

fn loaded_claims(game: &SaveGame) -> Vec<ItemStack> {
    let mut claims = fish_bucket_profile::loaded_claims(game, trimmed);
    for w in std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)) {
        for stand in w.armor_stands() {
            for stack in stand.armor.into_iter().flatten() {
                if trimmed(stack) {
                    claims.push(stack);
                }
            }
        }
    }
    claims
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !loaded_claims(game).is_empty()
}

pub(super) fn wrap(
    mut base: Vec<u8>,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let claims = live_claims(player, world, extras, others);
    if claims.is_empty() {
        return base;
    }
    let (count, signature) = fish_bucket_profile::claims_signature(&claims);
    let inner = save_version_of(&base).expect("DVXL writer");
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.extend_from_slice(&count.to_le_bytes());
    base.extend_from_slice(&signature.to_le_bytes());
    let n = (base.len() - start) as u32;
    base.extend_from_slice(&n.to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());
    base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    base
}

pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 8 + 12 + 12 + 4 || save_version_of(data) != Some(VERSION) {
        return Err(SaveError::CorruptChunk);
    }
    let (body, check) = data.split_at(data.len() - 4);
    if crc32(body) != u32::from_le_bytes(check.try_into().unwrap()) {
        return Err(SaveError::ChecksumMismatch);
    }
    let f = body.len() - 12;
    if &body[f + 8..] != FOOT {
        return Err(SaveError::CorruptChunk);
    }
    let n = u32::from_le_bytes(body[f..f + 4].try_into().unwrap()) as usize;
    let inner = u32::from_le_bytes(body[f + 4..f + 8].try_into().unwrap());
    if n != 12 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let count = r.u32()?;
    let signature = r.u32()?;
    if count == 0 {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // O corpo interno pode trazer os envelopes de sempre (peixe,
    // tropical etc.); só o nosso fica de fora para não recursar.
    let game = game_from_bytes_without_trim(&base)?;
    if fish_bucket_profile::claims_signature(&loaded_claims(&game)) != (count, signature) {
        return Err(SaveError::CorruptChunk);
    }
    let reg = ItemRegistry::new();
    if loaded_claims(&game)
        .into_iter()
        .any(|s| !crate::item::persistable_stack(s, &reg))
    {
        return Err(SaveError::CorruptChunk);
    }
    let mut game = game;
    game.versao = VERSION;
    Ok(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{ITEM_DIAMOND_CHESTPLATE, ITEM_GOLD_INGOT, ITEM_IRON_HELMET};
    use crate::math::Vec3;

    #[test]
    fn enfeite_persiste_e_save_sem_enfeite_nao_muda() {
        let items = ItemRegistry::new();
        let world = World::new(4242);
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let mut survival = SurvivalState::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, survival.clone());
        let legacy = game_to_bytes(&world, Some(&plain), &empty);

        let mut peitoral = ItemStack::new(&items, ITEM_DIAMOND_CHESTPLATE, 1);
        peitoral.trim = crate::ferraria::Trim::new(13, 2); // sentinela de ouro
        peitoral.enchants.set(crate::enchant::Enchantment::Protection, 4);
        survival.inventory.slots[0] = Some(peitoral);
        let mut capacete = ItemStack::new(&items, ITEM_IRON_HELMET, 1);
        capacete.trim = crate::ferraria::Trim::new(0, 5); // costa de diamante
        survival.armor[0] = Some(capacete);
        survival.inventory.slots[1] = Some(ItemStack::new(&items, ITEM_GOLD_INGOT, 3));
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save com enfeite abre");
        let inv = &got.player.as_ref().unwrap().survival;
        assert_eq!(inv.inventory.slots[0], Some(peitoral));
        assert_eq!(inv.armor[0], Some(capacete));
        // Ida e volta exata.
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Sem enfeite, o arquivo é o legado de sempre.
        let mut limpo = got.player.clone().unwrap();
        limpo.survival.inventory.slots[0] = None;
        limpo.survival.armor[0] = None;
        limpo.survival.inventory.slots[1] = None;
        assert_eq!(game_to_bytes(&got.world, Some(&limpo), &empty), legacy);
        // Envelope removido à mão: recusado, não perde enfeite calado.
        let start = bytes.len() - 4 - 12 - 12;
        let mut stripped = bytes[..start].to_vec();
        let inner = u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap());
        stripped[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc = crc32(&stripped);
        stripped.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
    }

    #[test]
    fn enfeite_com_allay_v114_envolve_v113_e_sem_nenhum_e_legado() {
        use crate::farm_save::{FarmExtra, FarmRecord};
        use crate::item::ITEM_DIRT;
        use crate::mobs::MobKind;
        let items = ItemRegistry::new();
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let allay = FarmRecord {
            id: 3,
            kind: MobKind::Allay,
            pos: Vec3::new(3.0, 64.0, -2.0),
            yaw: 1.0,
            health: 4.0,
            juvenile_ticks: 0,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: Some(FarmExtra::Allay {
                given: Some(ItemStack::new(&items, ITEM_DIRT, 1)),
                carry: Some(ItemStack::new(&items, ITEM_DIRT, 5)),
            }),
        };
        let mut world = World::new(4242);
        world.set_farm_records(&[allay]).unwrap();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        // Allay sozinho: v113 nativa, sem envelope de enfeite.
        let so_allay = game_to_bytes(&world, Some(&plain), &empty);
        assert_eq!(save_version_of(&so_allay), Some(SAVE_VERSION_RESTANTES));
        assert_eq!(SAVE_VERSION_RESTANTES, 113);
        assert_eq!(VERSION, 114);
        // Enfeite + allay: v114 por fora, v113 por dentro.
        let mut survival = SurvivalState::new();
        let mut peitoral = ItemStack::new(&items, ITEM_DIAMOND_CHESTPLATE, 1);
        peitoral.trim = crate::ferraria::Trim::new(13, 2);
        survival.inventory.slots[0] = Some(peitoral);
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let inner = u32::from_le_bytes(
            bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap(),
        );
        assert_eq!(inner, SAVE_VERSION_RESTANTES);
        let got = game_from_bytes(&bytes).expect("enfeite+allay abre");
        assert_eq!(
            got.player.as_ref().unwrap().survival.inventory.slots[0],
            Some(peitoral)
        );
        let records = got.world.farm_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, MobKind::Allay);
        assert_eq!(records[0].extra, allay.extra);
        // Ida e volta exata com os dois.
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Sem enfeite nem allay: legado, nem v113 nem v114.
        let limpo = World::new(4242);
        let legado = game_to_bytes(&limpo, Some(&plain), &empty);
        assert_ne!(save_version_of(&legado), Some(SAVE_VERSION_RESTANTES));
        assert_ne!(save_version_of(&legado), Some(VERSION));
        assert!(game_from_bytes(&legado).is_ok());
    }
}
