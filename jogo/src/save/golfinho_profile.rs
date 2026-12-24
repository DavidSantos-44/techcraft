//! V118: envelope condicional do golfinho.
//!
//! A frente usa o kind 14 do curral (FAR5), o código 15 de corda
//! e o efeito Graça do Golfinho (id 21); executável antigo leria
//! esses ids como lixo ou perderia o golfinho/efeito em silêncio.
//! Este envelope só aparece quando há claim — golfinho persistido
//! no curral (alimentado/amarrado), golfinho no arquivo de cordas
//! ou a graça ativa no jogador — e certifica as contagens, no
//! padrão da tartaruga (v116). Sem claim, o arquivo sai byte a
//! byte como antes (sem forçar a v118; v117 segue reservado).
//!
//! Ordem dos envelopes (fora -> dentro): câmaras QA (CAM1) ->
//! v118 golfinho -> v116 tartaruga -> v115 vela/corda -> v114
//! enfeite -> resto -> v113 nativa.

use super::*;

const TAG: &[u8; 4] = b"GOL1";
const FOOT: &[u8; 4] = b"GOLF";
pub(super) const VERSION: u32 = 118;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Claims {
    golfinhos: u32,
    amarrados: u32,
    graca: u32,
}

impl Claims {
    fn vazia(&self) -> bool {
        self.golfinhos == 0 && self.amarrados == 0 && self.graca == 0
    }
}

fn claims_of<'a>(
    player: Option<&PlayerSave>,
    worlds: impl Iterator<Item = &'a World>,
) -> Claims {
    let mut claims = Claims {
        graca: u32::from(player.is_some_and(|p| {
            p.survival.effects.has(crate::alchemy::EffectKind::DolphinsGrace)
        })),
        ..Claims::default()
    };
    for world in worlds {
        claims.golfinhos += world
            .farm_records()
            .iter()
            .filter(|r| r.kind == crate::mobs::MobKind::Dolphin)
            .count() as u32;
        claims.amarrados += world
            .leash_archive()
            .iter()
            .filter(|r| r.kind == crate::mobs::MobKind::Dolphin)
            .count() as u32;
    }
    claims
}

fn live_claims(
    player: Option<&PlayerSave>,
    world: &World,
    others: &[(&World, &SaveExtras)],
) -> Claims {
    claims_of(
        player,
        std::iter::once(world).chain(others.iter().map(|(w, _)| *w)),
    )
}

fn loaded_claims(game: &SaveGame) -> Claims {
    claims_of(
        game.player.as_ref(),
        std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)),
    )
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !loaded_claims(game).vazia()
}

pub(super) fn wrap(
    mut base: Vec<u8>,
    world: &World,
    player: Option<&PlayerSave>,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let claims = live_claims(player, world, others);
    if claims.vazia() {
        return base;
    }
    let inner = save_version_of(&base).expect("DVXL writer");
    debug_assert!(inner != VERSION && supported_disk_version(inner));
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.extend_from_slice(&claims.golfinhos.to_le_bytes());
    base.extend_from_slice(&claims.amarrados.to_le_bytes());
    base.extend_from_slice(&claims.graca.to_le_bytes());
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
    if data.len() < 8 + 16 + 12 + 4 || save_version_of(data) != Some(VERSION) {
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
        return Err(SaveError::CorruptChunk); // CAM1 é sempre o mais externo
    }
    if n != 16 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let claims = Claims {
        golfinhos: r.u32()?,
        amarrados: r.u32()?,
        graca: r.u32()?,
    };
    if claims.vazia() || claims.graca > 1 {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna (v116/v115/v114/resto) não passa pela
    // checagem de claim do golfinho: quem certifica é este envelope.
    let mut game = game_from_bytes_sem_golfinho(&base)?;
    if loaded_claims(&game) != claims {
        return Err(SaveError::CorruptChunk);
    }
    game.versao = VERSION;
    Ok(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    #[test]
    fn graca_ativa_dispara_v118_e_sem_claim_e_legado() {
        let world = World::new(4242);
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        let legacy = game_to_bytes(&world, Some(&plain), &empty);
        assert_ne!(save_version_of(&legacy), Some(VERSION));

        let mut survival = SurvivalState::new();
        survival.effects.apply(crate::alchemy::EffectKind::DolphinsGrace, 0, 5.0);
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save v118 abre");
        assert!(got
            .player
            .as_ref()
            .unwrap()
            .survival
            .effects
            .has(crate::alchemy::EffectKind::DolphinsGrace));
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Envelope removido à mão: recusado, não perde o efeito calado.
        let start = bytes.len() - 4 - 12 - 16;
        let mut stripped = bytes[..start].to_vec();
        let inner =
            u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap());
        stripped[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc = crc32(&stripped);
        stripped.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
    }

    #[test]
    fn golfinho_no_curral_dispara_v118_e_persiste_guia() {
        use crate::farm_save::{FarmExtra, FarmRecord};
        use crate::math::IVec3;
        use crate::mobs::MobKind;
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let golfinho = FarmRecord {
            id: 9,
            kind: MobKind::Dolphin,
            pos: Vec3::new(3.5, 124.0, -2.5),
            yaw: 1.0,
            health: 10.0,
            juvenile_ticks: 0,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: Some(FarmExtra::Dolphin {
                guide: Some(IVec3::new(300, 110, -200)),
                moist_secs: 90,
            }),
        };
        let mut world = World::new(4242);
        world.set_farm_records(&[golfinho.clone()]).unwrap();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        let bytes = game_to_bytes(&world, Some(&plain), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("golfinho abre");
        let records = got.world.farm_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, MobKind::Dolphin);
        assert_eq!(records[0].extra, golfinho.extra);
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
    }
}
