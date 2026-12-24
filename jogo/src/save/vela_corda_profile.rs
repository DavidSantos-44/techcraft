//! V115 outer profile: cor da vela/bolo com vela por posicao e
//! cordas (trela) arquivadas por dimensao. Sem cor nem corda o
//! arquivo sai identico ao formato anterior (sem forcar a V115).
//! A frente propos V113 na base b7ca52e, mas V113 e a nativa do
//! allay/axolote/cabra e V114 a do enfeite de armadura; no merge
//! o envelope foi renumerado para V115, como os tiles do atlas.
//! Ordem dos envelopes (fora -> dentro): camaras QA (CAM1) ->
//! V115 vela/corda -> V114 enfeite -> ... -> V113 nativa.
use super::*;
use crate::vela_corda::{LeashAnchor, LeashRecord};

const TAG: &[u8; 4] = b"VCD1";
const FOOT: &[u8; 4] = b"VCF1";
const MAX_CANDLES: usize = 1_000_000;
const MAX_LEASHES: usize = 4096;

fn world_has_data(w: &World) -> bool {
    !w.candle_colors().is_empty() || !w.leash_archive().is_empty()
}

pub(super) fn has_claims(g: &SaveGame) -> bool {
    world_has_data(&g.world) || g.others.iter().any(|d| world_has_data(&d.world))
}

pub(super) fn wrap_game(
    mut base: Vec<u8>,
    world: &World,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let worlds: Vec<&World> = std::iter::once(world)
        .chain(others.iter().map(|(w, _)| *w))
        .collect();
    if !worlds.iter().any(|w| world_has_data(w)) {
        return base;
    }
    let inner = save_version_of(&base).expect("DVXL writer");
    debug_assert!(inner != SAVE_VERSION_VELA_CORDA && supported_disk_version(inner));
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.push(worlds.len() as u8);
    for w in &worlds {
        base.push(w.dimension.id());
        let mut candles: Vec<(IVec3, u8)> =
            w.candle_colors().iter().map(|(at, c)| (*at, *c)).collect();
        candles.sort_unstable_by_key(|(at, _)| (at.x, at.y, at.z));
        base.extend_from_slice(&(candles.len() as u32).to_le_bytes());
        for (at, color) in candles {
            for n in [at.x, at.y, at.z] {
                base.extend_from_slice(&n.to_le_bytes());
            }
            base.push(color);
        }
        let mut leashes: Vec<LeashRecord> = w.leash_archive().to_vec();
        leashes.sort_unstable_by_key(|r| r.mob_id);
        base.extend_from_slice(&(leashes.len() as u32).to_le_bytes());
        for r in leashes {
            base.extend_from_slice(&r.mob_id.to_le_bytes());
            let code = crate::vela_corda::leash_kind_code(r.kind)
                .expect("so especie amarrável entra no arquivo");
            base.extend_from_slice(&code.to_le_bytes());
            for v in [r.pos.x, r.pos.y, r.pos.z, r.yaw, r.health] {
                base.extend_from_slice(&v.to_bits().to_le_bytes());
            }
            match r.anchor {
                LeashAnchor::Player => base.push(0),
                LeashAnchor::Fence(at) => {
                    base.push(1);
                    for n in [at.x, at.y, at.z] {
                        base.extend_from_slice(&n.to_le_bytes());
                    }
                }
            }
        }
    }
    let n = (base.len() - start) as u32;
    base.extend_from_slice(&n.to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());
    base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&SAVE_VERSION_VELA_CORDA.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    base
}

pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 40 || save_version_of(data) != Some(SAVE_VERSION_VELA_CORDA) {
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
    #[cfg(feature = "qa-camaras")]
    if inner == camaras::VERSION {
        return Err(SaveError::CorruptChunk); // CAM1 é sempre o envelope mais externo
    }
    if n < 5 || inner == SAVE_VERSION_VELA_CORDA || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    let mut g = game_from_bytes_chain(&base)?;
    if has_claims(&g) {
        return Err(SaveError::CorruptChunk);
    }
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let world_count = r.u8()? as usize;
    // Secoes precisam casar exatamente com as dimensoes do save.
    let mut expected: Vec<u8> = std::iter::once(g.world.dimension.id())
        .chain(g.others.iter().map(|d| d.world.dimension.id()))
        .collect();
    expected.sort_unstable();
    if world_count != expected.len() || world_count == 0 || world_count > 8 {
        return Err(SaveError::CorruptChunk);
    }
    let mut seen_dims: Vec<u8> = Vec::new();
    let mut any_data = false;
    for _ in 0..world_count {
        let dim = r.u8()?;
        if seen_dims.contains(&dim) || !expected.contains(&dim) {
            return Err(SaveError::CorruptChunk);
        }
        seen_dims.push(dim);
        let candle_count = r.u32()? as usize;
        if candle_count > MAX_CANDLES {
            return Err(SaveError::CorruptChunk);
        }
        let mut candles: std::collections::HashMap<IVec3, u8> =
            std::collections::HashMap::with_capacity(candle_count);
        let mut previous: Option<(i32, i32, i32)> = None;
        for _ in 0..candle_count {
            let at = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
            let color = r.u8()?;
            let key = (at.x, at.y, at.z);
            if color >= 16
                || !(0..crate::chunk::WORLD_HEIGHT).contains(&at.y)
                || previous.is_some_and(|p| p >= key)
            {
                return Err(SaveError::CorruptChunk);
            }
            previous = Some(key);
            candles.insert(at, color);
        }
        let leash_count = r.u32()? as usize;
        if leash_count > MAX_LEASHES {
            return Err(SaveError::CorruptChunk);
        }
        let mut leashes: Vec<LeashRecord> = Vec::with_capacity(leash_count);
        let mut previous_id: Option<u64> = None;
        for _ in 0..leash_count {
            let mob_id = r.u64()?;
            let kind = crate::vela_corda::leash_kind_from_code(r.u16()?)
                .ok_or(SaveError::CorruptChunk)?;
            let pos = crate::math::Vec3::new(
                f32::from_bits(r.u32()?),
                f32::from_bits(r.u32()?),
                f32::from_bits(r.u32()?),
            );
            let yaw = f32::from_bits(r.u32()?);
            let health = f32::from_bits(r.u32()?);
            let anchor = match r.u8()? {
                0 => LeashAnchor::Player,
                1 => {
                    let at = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
                    if !(0..crate::chunk::WORLD_HEIGHT).contains(&at.y) {
                        return Err(SaveError::CorruptChunk);
                    }
                    LeashAnchor::Fence(at)
                }
                _ => return Err(SaveError::CorruptChunk),
            };
            if mob_id == 0
                || previous_id.is_some_and(|p| p >= mob_id)
                || !pos.x.is_finite() || !pos.y.is_finite() || !pos.z.is_finite()
                || !yaw.is_finite()
                || !health.is_finite() || health <= 0.0
                || health > crate::mobs::mob_def(kind).max_health
            {
                return Err(SaveError::CorruptChunk);
            }
            previous_id = Some(mob_id);
            leashes.push(LeashRecord { mob_id, kind, pos, yaw, health, anchor });
        }
        any_data |= candle_count > 0 || leash_count > 0;
        // Aplica na dimensao correspondente, validando a vela no bloco.
        let world = if g.world.dimension.id() == dim {
            &mut g.world
        } else {
            &mut g.others.iter_mut()
                .find(|d| d.world.dimension.id() == dim)
                .ok_or(SaveError::CorruptChunk)?
                .world
        };
        for at in candles.keys() {
            if !world.is_resident(*at)
                || !crate::vela_corda::has_candle_color(world.get_block(*at))
            {
                return Err(SaveError::CorruptChunk);
            }
        }
        world.restore_candle_colors(candles);
        if world.candle_colors().len() != candle_count {
            return Err(SaveError::CorruptChunk);
        }
        world.set_leash_archive(leashes);
    }
    if r.at != r.data.len() || !any_data {
        return Err(SaveError::CorruptChunk);
    }
    g.versao = SAVE_VERSION_VELA_CORDA;
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farm_save::{FarmExtra, FarmRecord};
    use crate::item::{ITEM_DIAMOND_CHESTPLATE, ITEM_DIRT};
    use crate::math::Vec3;
    use crate::mobs::MobKind;

    /// Versão interna gravada no rodapé de um envelope condicional
    /// (tamanho u32 | versão interna u32 | marca 4B | crc u32).
    fn inner_version(bytes: &[u8]) -> u32 {
        u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap())
    }

    /// Remove o envelope condicional externo, devolvendo o arquivo
    /// interno byte a byte (versão restaurada + crc refeito).
    fn strip_envelope(bytes: &[u8]) -> Vec<u8> {
        let n = u32::from_le_bytes(bytes[bytes.len() - 16..bytes.len() - 12].try_into().unwrap())
            as usize;
        let start = bytes.len() - 16 - n;
        let mut base = bytes[..start].to_vec();
        base[4..8].copy_from_slice(&inner_version(bytes).to_le_bytes());
        let crc = crc32(&base);
        base.extend_from_slice(&crc.to_le_bytes());
        base
    }

    /// Sob qa-camaras o CAM1 envolve tudo; devolve o arquivo de
    /// dentro dele (sem a feature, o próprio arquivo).
    fn sem_camaras(bytes: &[u8]) -> Vec<u8> {
        #[cfg(feature = "qa-camaras")]
        {
            assert_eq!(save_version_of(bytes), Some(u32::from_le_bytes(*b"CAM1")));
            let n = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
            return bytes[16..16 + n].to_vec();
        }
        #[cfg(not(feature = "qa-camaras"))]
        bytes.to_vec()
    }

    #[test]
    fn vela_corda_enfeite_allay_v115_envolve_v114_e_v113_e_sem_nenhum_e_legado() {
        let items = ItemRegistry::new();
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());

        // Sem cor/corda, sem enfeite e sem allay: legado, nenhum
        // envelope novo (nem v113, nem v114, nem v115).
        let limpo = World::new(4242);
        let legado = sem_camaras(&game_to_bytes(&limpo, Some(&plain), &empty));
        for v in [SAVE_VERSION_RESTANTES, trim_profile::VERSION, SAVE_VERSION_VELA_CORDA] {
            assert_ne!(save_version_of(&legado), Some(v), "legado sem v{v}");
        }
        assert_eq!(SAVE_VERSION_RESTANTES, 113);
        assert_eq!(trim_profile::VERSION, 114);
        assert_eq!(SAVE_VERSION_VELA_CORDA, 115);
        assert!(game_from_bytes(&legado).is_ok());

        // Com os três: cor de vela + corda arquivada, peça
        // enfeitada e allay no curral.
        let mut world = World::new(4242);
        let at = IVec3::new(3, 120, 3);
        world.set_block_quiet(at, crate::vela_corda::candle_block(2, true));
        world.set_candle_color(at, Some(crate::dye_palette::DyeColor::Purple));
        world.set_leash_archive(vec![LeashRecord {
            mob_id: 12345,
            kind: MobKind::Cat,
            pos: Vec3::new(3.5, 121.0, 3.5),
            yaw: 1.25,
            health: 8.0,
            anchor: LeashAnchor::Fence(IVec3::new(4, 120, 3)),
        }]);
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
        world.set_farm_records(&[allay.clone()]).unwrap();
        let mut survival = SurvivalState::new();
        let mut peitoral = ItemStack::new(&items, ITEM_DIAMOND_CHESTPLATE, 1);
        peitoral.trim = crate::ferraria::Trim::new(13, 2);
        survival.inventory.slots[0] = Some(peitoral);
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);

        let bytes = game_to_bytes(&world, Some(&player), &empty);
        // Ordem fora -> dentro: (CAM1) -> v115 -> v114 -> v113.
        let sem_cam = sem_camaras(&bytes);
        assert_eq!(save_version_of(&sem_cam), Some(SAVE_VERSION_VELA_CORDA));
        assert_eq!(inner_version(&sem_cam), trim_profile::VERSION);
        let sem_vela = strip_envelope(&sem_cam);
        assert_eq!(save_version_of(&sem_vela), Some(trim_profile::VERSION));
        assert_eq!(inner_version(&sem_vela), SAVE_VERSION_RESTANTES);

        // Lê de volta com os três intactos e re-codifica igual.
        let got = game_from_bytes(&bytes).expect("vela+enfeite+allay abre");
        assert_eq!(got.world.candle_color(at), Some(crate::dye_palette::DyeColor::Purple));
        assert_eq!(got.world.leash_archive().len(), 1);
        assert_eq!(got.world.leash_archive()[0].mob_id, 12345);
        assert_eq!(
            got.player.as_ref().unwrap().survival.inventory.slots[0],
            Some(peitoral)
        );
        let records = got.world.farm_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, MobKind::Allay);
        assert_eq!(records[0].extra, allay.extra);
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
    }
}
