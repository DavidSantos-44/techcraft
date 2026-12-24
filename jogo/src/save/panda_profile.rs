//! V123: envelope condicional do panda.
//!
//! A frente usa o kind 17 do curral (FAR5 + extra ALG1 tag 7
//! com os genes) e o código 18 de corda; executável antigo
//! leria esses ids como lixo ou perderia o panda em silêncio.
//! Este envelope só aparece quando há claim — panda persistido
//! no curral (alimentado/amarrado) ou panda no arquivo de
//! cordas — e certifica as contagens, no padrão do urso
//! (v122). Sem claim, o arquivo sai byte a byte como antes
//! (sem forçar a v123; v117 segue reservado). Os blocos/itens
//! 3400+ no chunk/inventário são IDs novos comuns: executável
//! antigo os lê como ar/reserva, sem corromper o arquivo.
//!
//! Ordem dos envelopes (fora -> dentro): câmaras QA (CAM1) ->
//! v123 panda -> v122 urso -> v121 raposa -> v120 abelha ->
//! v119 cobre -> v118 golfinho -> v116 tartaruga ->
//! v115 vela/corda -> v114 enfeite -> resto -> v113 nativa.

use super::*;

const TAG: &[u8; 4] = b"PAN1";
const FOOT: &[u8; 4] = b"PANF";
pub(super) const VERSION: u32 = 123;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Claims {
    pandas: u32,
    amarrados: u32,
}

impl Claims {
    fn vazia(&self) -> bool {
        self.pandas == 0 && self.amarrados == 0
    }
}

fn claims_of<'a>(worlds: impl Iterator<Item = &'a World>) -> Claims {
    let mut claims = Claims::default();
    for world in worlds {
        claims.pandas += world
            .farm_records()
            .iter()
            .filter(|r| r.kind == crate::mobs::MobKind::Panda)
            .count() as u32;
        claims.amarrados += world
            .leash_archive()
            .iter()
            .filter(|r| r.kind == crate::mobs::MobKind::Panda)
            .count() as u32;
    }
    claims
}

fn live_claims(world: &World, others: &[(&World, &SaveExtras)]) -> Claims {
    claims_of(std::iter::once(world).chain(others.iter().map(|(w, _)| *w)))
}

fn loaded_claims(game: &SaveGame) -> Claims {
    claims_of(
        std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)),
    )
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !loaded_claims(game).vazia()
}

pub(super) fn wrap(
    mut base: Vec<u8>,
    world: &World,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let claims = live_claims(world, others);
    if claims.vazia() {
        return base;
    }
    let inner = save_version_of(&base).expect("DVXL writer");
    debug_assert!(inner != VERSION && supported_disk_version(inner));
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.extend_from_slice(&claims.pandas.to_le_bytes());
    base.extend_from_slice(&claims.amarrados.to_le_bytes());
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
    #[cfg(feature = "qa-camaras")]
    if inner == camaras::VERSION {
        return Err(SaveError::CorruptChunk); // CAM1 é sempre o mais externo
    }
    if n != 12 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let claims = Claims {
        pandas: r.u32()?,
        amarrados: r.u32()?,
    };
    if claims.vazia() {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna não passa pela checagem de claim do
    // panda: quem certifica é este envelope.
    let mut game = game_from_bytes_sem_panda(&base)?;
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
    fn panda_no_curral_dispara_v123_e_sem_claim_e_legado() {
        use crate::farm_save::FarmRecord;
        use crate::mobs::MobKind;
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        // Sem panda: legado, sem forçar a v123.
        let limpo = World::new(4242);
        let legado = game_to_bytes(&limpo, Some(&plain), &empty);
        assert_ne!(save_version_of(&legado), Some(VERSION));
        assert!(game_from_bytes(&legado).is_ok());

        // Filhote marrom persiste com idade e genes no curral.
        let panda = FarmRecord {
            id: 11,
            kind: MobKind::Panda,
            pos: Vec3::new(3.5, 124.0, -2.5),
            yaw: 1.0,
            health: 20.0,
            juvenile_ticks: 1200,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: Some(crate::farm_save::FarmExtra::Panda {
                principal: crate::panda::Personalidade::Marrom,
                oculto: crate::panda::Personalidade::Marrom,
            }),
        };
        let mut world = World::new(4242);
        world.set_farm_records(&[panda.clone()]).unwrap();
        let bytes = game_to_bytes(&world, Some(&plain), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save v123 abre");
        let records = got.world.farm_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0], panda);
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Envelope removido à mão: recusado, não perde o panda calado.
        let start = bytes.len() - 4 - 12 - 12;
        let mut stripped = bytes[..start].to_vec();
        let inner =
            u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap());
        stripped[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc = crc32(&stripped);
        stripped.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
        println!("PANDA_SAVE_OK v123_condicional=1 legado_sem_claim=1 downgrade_recusado=1");
    }
}
