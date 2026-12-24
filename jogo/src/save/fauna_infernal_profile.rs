//! V124: envelope condicional da fauna infernal (PR #155).
//!
//! A frente usa bloco/item 3500..=3505, kind 18/19 do curral
//! (hoglin/strider; panda é o 17) e código 19/20 de corda
//! (panda é o 18); executável antigo
//! leria esses ids como lixo ou perderia mob/item em silêncio.
//! Este envelope só aparece quando há claim — item novo em
//! pilha alcançável, fungo distorcido em chunk editado,
//! hoglin/strider no curral ou amarrado — e certifica
//! assinatura das pilhas e contagens, no padrão da abelha
//! (v120) + urso (v122). Sem claim, o arquivo sai byte a byte
//! como antes (sem forçar a v124; v123 segue reservado ao
//! panda e v117 segue reservado).
//!
//! Ordem dos envelopes (fora -> dentro): cidade QA (CTS1) ->
//! câmaras QA (CAM1) -> v124 fauna infernal -> v123 panda ->
//! v122 urso ->
//! v121 raposa -> v120 abelha -> v119 cobre -> v118 golfinho
//! -> v116 tartaruga -> v115 vela/corda -> v114 enfeite ->
//! resto -> v113 nativa.

use super::*;

const TAG: &[u8; 4] = b"FIN1";
const FOOT: &[u8; 4] = b"FINF";
pub(super) const VERSION: u32 = 124;

fn novo(stack: ItemStack) -> bool {
    crate::fauna_infernal::is_new_item(stack.item)
}

fn blocos(world: &World) -> u32 {
    let mut total = 0u32;
    for chunk in world.chunks() {
        if !chunk.edited {
            continue;
        }
        for &id in chunk.blocks() {
            if crate::fauna_infernal::is_new_block(id) {
                total += 1;
            }
        }
    }
    total
}

fn especie(kind: crate::mobs::MobKind) -> bool {
    matches!(
        kind,
        crate::mobs::MobKind::Hoglin | crate::mobs::MobKind::Strider
    )
}

struct Claims {
    stacks: Vec<ItemStack>,
    blocos: u32,
    curral: u32,
    amarrados: u32,
}

impl Claims {
    fn vazia(&self) -> bool {
        self.stacks.is_empty()
            && self.blocos == 0
            && self.curral == 0
            && self.amarrados == 0
    }
}

fn contagens<'a>(worlds: impl Iterator<Item = &'a World>) -> (u32, u32, u32) {
    let (mut b, mut c, mut a) = (0u32, 0u32, 0u32);
    for world in worlds {
        b += blocos(world);
        c += world
            .farm_records()
            .iter()
            .filter(|r| especie(r.kind))
            .count() as u32;
        a += world
            .leash_archive()
            .iter()
            .filter(|r| especie(r.kind))
            .count() as u32;
    }
    (b, c, a)
}

fn live_claims(
    player: Option<&PlayerSave>,
    world: &World,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Claims {
    let (blocos, curral, amarrados) =
        contagens(std::iter::once(world).chain(others.iter().map(|(w, _)| *w)));
    Claims {
        stacks: fish_bucket_profile::live_claims(player, world, extras, others, novo),
        blocos,
        curral,
        amarrados,
    }
}

fn loaded_claims(game: &SaveGame) -> Claims {
    let (blocos, curral, amarrados) = contagens(
        std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)),
    );
    Claims {
        stacks: fish_bucket_profile::loaded_claims(game, novo),
        blocos,
        curral,
        amarrados,
    }
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !loaded_claims(game).vazia()
}

pub(super) fn wrap(
    mut base: Vec<u8>,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let claims = live_claims(player, world, extras, others);
    if claims.vazia() {
        return base;
    }
    let (count, signature) = fish_bucket_profile::claims_signature(&claims.stacks);
    let inner = save_version_of(&base).expect("DVXL writer");
    debug_assert!(inner != VERSION && supported_disk_version(inner));
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.extend_from_slice(&count.to_le_bytes());
    base.extend_from_slice(&signature.to_le_bytes());
    base.extend_from_slice(&claims.blocos.to_le_bytes());
    base.extend_from_slice(&claims.curral.to_le_bytes());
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
    if data.len() < 8 + 24 + 12 + 4 || save_version_of(data) != Some(VERSION) {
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
        return Err(SaveError::CorruptChunk); // CAM1 é sempre mais externo
    }
    if n != 24 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna não passa pela checagem de claim da
    // fauna infernal: quem certifica é este envelope.
    let mut game = game_from_bytes_sem_fauna(&base)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let stack_count = r.u32()?;
    let signature = r.u32()?;
    let blocos_gravados = r.u32()?;
    let curral_gravado = r.u32()?;
    let amarrados_gravados = r.u32()?;
    if r.at != r.data.len() {
        return Err(SaveError::CorruptChunk);
    }
    let claims = loaded_claims(&game);
    let (count, sig) = fish_bucket_profile::claims_signature(&claims.stacks);
    if claims.vazia()
        || count != stack_count
        || sig != signature
        || claims.blocos != blocos_gravados
        || claims.curral != curral_gravado
        || claims.amarrados != amarrados_gravados
    {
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
    fn fauna_infernal_v124_condicional_e_sem_claim_e_legado() {
        use crate::farm_save::FarmRecord;
        use crate::mobs::MobKind;
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        // Sem claim: legado, sem forçar a v124.
        let limpo = World::new(4242);
        let legado = game_to_bytes(&limpo, Some(&plain), &empty);
        assert_ne!(save_version_of(&legado), Some(VERSION));
        assert!(game_from_bytes(&legado).is_ok());

        // Hoglin + strider no curral, fungo plantado e item novo.
        let rec = |id, kind, x| FarmRecord {
            id,
            kind,
            pos: Vec3::new(x, 124.0, -2.5),
            yaw: 1.0,
            health: 20.0,
            juvenile_ticks: 0,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: None,
        };
        let mut world = World::new(4242);
        world
            .set_farm_records(&[
                rec(21, MobKind::Hoglin, 3.5),
                rec(22, MobKind::Strider, 5.5),
            ])
            .unwrap();
        let at = IVec3::new(3, 120, 3);
        world.set_block_quiet(at, crate::fauna_infernal::BLOCO_FUNGO_DISTORCIDO);
        let items = ItemRegistry::new();
        let mut survival = SurvivalState::new();
        survival.inventory.slots[0] = Some(ItemStack::new(
            &items,
            crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,
            6,
        ));
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save v124 abre");
        assert_eq!(got.world.farm_records().len(), 2);
        assert_eq!(
            got.world.get_block(at),
            crate::fauna_infernal::BLOCO_FUNGO_DISTORCIDO
        );
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Envelope removido à mão: recusado, não perde a fauna calado.
        let n = u32::from_le_bytes(bytes[bytes.len() - 16..bytes.len() - 12].try_into().unwrap())
            as usize;
        let start = bytes.len() - 16 - n;
        let inner =
            u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap());
        let mut stripped = bytes[..start].to_vec();
        stripped[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc = crc32(&stripped);
        stripped.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
        println!("FAUNA_SAVE_OK v124_condicional=1 legado_sem_claim=1 downgrade_recusado=1");
    }
}
