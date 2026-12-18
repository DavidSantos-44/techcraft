//! Envelope descartável de QA da poção. Não é um formato do escritor
//! normal e não registra o item novo. O leitor normal recusa o envelope
//! em vez de abrir e perder a etapa da bancada.
use super::{crc32, game_from_bytes, save_version_of, SaveError, SaveGame};
use crate::{block::OBSIDIAN, dimension::Dimension, math::IVec3, world::World};

pub const VERSION: u32 = 43;
pub const SEED: u64 = 0x51_0FA_11;
const MAGIC: &[u8; 4] = b"DVXL";
const FOOTER: &[u8; 4] = b"SFL1";
const EXTRA_BYTES: usize = 1 + 4 + FOOTER.len() + 4;
const MAX_INNER: usize = 16 * 1024 * 1024;
const SIG: [IVec3; 2] = [IVec3::new(2, 201, 5), IVec3::new(5, 200, 2)];
pub mod scenario;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Brewed,
    Spent,
}

impl Phase {
    /// Consumes the QA-only prepared output, once. No normal item is made.
    pub fn take_qa_drink(&mut self) -> bool {
        if *self != Self::Brewed { return false; }
        *self = Self::Spent;
        true
    }
}

pub fn stamp_room(world: &mut World) -> bool {
    if world.dimension != Dimension::Overworld
        || world.seed != Dimension::Overworld.seed_for(SEED)
        || !SIG.iter().all(|&p| world.is_resident(p) && world.get_block(p).is_air())
    {
        return false;
    }
    for p in SIG {
        world.set_block_quiet(p, OBSIDIAN);
    }
    true
}

fn require_room(game: &SaveGame) -> Result<(), SaveError> {
    if game.base_seed != SEED
        || game.dimension != Dimension::Overworld
        || game.player.is_none()
        || !SIG.iter().all(|&p| game.world.is_resident(p) && game.world.get_block(p) == OBSIDIAN)
    {
        return Err(SaveError::CorruptChunk);
    }
    Ok(())
}

fn checksum_body(bytes: &[u8]) -> Result<&[u8], SaveError> {
    let tail = bytes.len().checked_sub(4).filter(|&n| n >= 8).ok_or(SaveError::Truncated)?;
    let (body, crc) = bytes.split_at(tail);
    if crc32(body) != u32::from_le_bytes(crc.try_into().unwrap()) {
        return Err(SaveError::ChecksumMismatch);
    }
    Ok(body)
}

/// Usa a projeção normal completa e não reserializa nenhuma pilha.
/// Ready permanece idêntico, logo até um leitor antigo pode abrir
/// a bancada antes de qualquer preparo.
pub fn seal(inner: &[u8], phase: Phase) -> Result<Vec<u8>, SaveError> {
    if inner.len() > MAX_INNER {
        return Err(SaveError::CorruptChunk);
    }
    require_room(&game_from_bytes(inner)?)?;
    let phase = match phase {
        Phase::Ready => return Ok(inner.to_vec()),
        Phase::Brewed => 1,
        Phase::Spent => 2,
    };
    let body = checksum_body(inner)?;
    let mut out = Vec::with_capacity(inner.len() + EXTRA_BYTES);
    out.extend_from_slice(body);
    let version: [u8; 4] = out[4..8].try_into().unwrap();
    out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out.push(phase);
    out.extend_from_slice(&version);
    out.extend_from_slice(FOOTER);
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    Ok(out)
}

/// Só é chamado por uma futura rota que já verificou o caminho QA.
/// Confere assinatura da sala mesmo depois de o CRC ser validado.
pub fn open(bytes: &[u8]) -> Result<(SaveGame, Phase), SaveError> {
    if bytes.len() > MAX_INNER + EXTRA_BYTES {
        return Err(SaveError::CorruptChunk);
    }
    let body = checksum_body(bytes)?;
    let version = save_version_of(body).ok_or(SaveError::BadMagic)?;
    if version != VERSION {
        if bytes.len() > MAX_INNER {
            return Err(SaveError::CorruptChunk);
        }
        let game = game_from_bytes(bytes)?;
        require_room(&game)?;
        return Ok((game, Phase::Ready));
    }
    let end = body.len();
    let footer = end.checked_sub(9).filter(|&n| n >= 8).ok_or(SaveError::Truncated)?;
    if &body[end - 4..] != FOOTER || footer + 4 > MAX_INNER || body.get(..4) != Some(MAGIC) {
        return Err(SaveError::CorruptChunk);
    }
    let phase = match body[footer] {
        1 => Phase::Brewed,
        2 => Phase::Spent,
        _ => return Err(SaveError::CorruptChunk),
    };
    let inner_version = u32::from_le_bytes(body[footer + 1..end - 4].try_into().unwrap());
    if !super::supported_save_version(inner_version) {
        return Err(SaveError::UnsupportedVersion(inner_version));
    }
    let mut inner = Vec::with_capacity(footer + 4);
    inner.extend_from_slice(&body[..footer]);
    inner[4..8].copy_from_slice(&inner_version.to_le_bytes());
    let crc = crc32(&inner);
    inner.extend_from_slice(&crc.to_le_bytes());
    let game = game_from_bytes(&inner)?;
    require_room(&game)?;
    Ok((game, phase))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::STONE, item::{ItemRegistry, ItemStack, ITEM_DIAMOND}, math::Vec3,
        save::{game_to_bytes, PlayerSave, SAVE_VERSION_PHANTOM_REST}, survival::SurvivalState,
    };
    use std::collections::HashMap;

    fn fixture(seed: u64, signed: bool, rest: bool) -> Vec<u8> {
        let mut world = World::new(seed);
        for p in SIG {
            world.set_block_quiet(p + IVec3::new(0, -1, 0), STONE);
        }
        if signed { assert!(stamp_room(&mut world)); }
        let mut state = SurvivalState::new();
        if rest { state.phantom_rest.advance(3600.); }
        let items = ItemRegistry::new();
        state.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_DIAMOND, 3));
        let at = Vec3::new(4.5, 204., 4.5);
        let player = PlayerSave::new(at, 0., 0., at, state);
        game_to_bytes(&world, Some(&player), &HashMap::new())
    }

    fn rewrite_crc(data: &mut [u8]) {
        let n = data.len() - 4;
        let crc = crc32(&data[..n]);
        data[n..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn bancada_intocada_byte_a_byte_e_envelope_recusado_pelo_leitor_normal() {
        for rest in [false, true] {
            let bytes = fixture(SEED, true, rest);
            assert_eq!(seal(&bytes, Phase::Ready).unwrap(), bytes);
            assert_eq!(open(&bytes).unwrap().1, Phase::Ready);
            for phase in [Phase::Brewed, Phase::Spent] {
                let outer = seal(&bytes, phase).unwrap();
                assert_eq!(save_version_of(&outer), Some(VERSION));
                assert!(matches!(game_from_bytes(&outer), Err(SaveError::UnsupportedVersion(VERSION))));
                let (game, restored) = open(&outer).unwrap();
                assert_eq!(restored, phase);
                if rest { assert_eq!(game.versao, SAVE_VERSION_PHANTOM_REST); }
                assert_eq!(game.player.unwrap().survival.inventory.slots[0].unwrap().count, 3);
            }
        }
    }

    #[test]
    fn envelope_recusa_mundo_comum_crc_invalido_fase_e_versao_forjadas() {
        for raw in [fixture(SEED, false, false), fixture(7, false, false)] {
            assert!(seal(&raw, Phase::Brewed).is_err());
            assert!(open(&raw).is_err());
            assert!(game_from_bytes(&raw).is_ok());
        }
        let outer = seal(&fixture(SEED, true, false), Phase::Brewed).unwrap();
        let n = outer.len();
        assert!(open(&outer[..n - 1]).is_err());
        let mut wrong = outer.clone();
        wrong[n - 13] = 0;
        assert!(matches!(open(&wrong), Err(SaveError::ChecksumMismatch)));
        rewrite_crc(&mut wrong);
        assert!(open(&wrong).is_err());
        let mut wrong = outer;
        wrong[n - 12..n - 8].copy_from_slice(&VERSION.to_le_bytes());
        rewrite_crc(&mut wrong);
        assert!(matches!(open(&wrong), Err(SaveError::UnsupportedVersion(VERSION))));
    }
}
