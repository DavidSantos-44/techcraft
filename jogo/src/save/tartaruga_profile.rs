//! V116: envelope condicional da tartaruga/capacete.
//!
//! A frente reservou blocos/itens 2600..=2609 e o kind 13 do
//! curral (FAR5); executável antigo leria esses ids como lixo ou
//! perderia a tartaruga em silêncio. Este envelope só aparece
//! quando há claim — tartaruga no curral, item novo em pilha
//! alcançável ou bloco ovo/alga em chunk editado — e certifica as
//! contagens/assinatura, no padrão do enfeite (v114). Sem claim,
//! o arquivo sai byte a byte como antes (sem forçar a v116).
//!
//! Ordem dos envelopes (fora -> dentro): câmaras QA (CAM1) ->
//! v116 tartaruga -> v115 vela/corda -> v114 enfeite -> resto ->
//! v113 nativa. A varredura de blocos roda só no save, nos chunks
//! editados residentes; nunca por frame.

use super::*;

const TAG: &[u8; 4] = b"TAR1";
const FOOT: &[u8; 4] = b"TARF";
pub(super) const VERSION: u32 = 116;

fn novo(stack: ItemStack) -> bool {
    (crate::tartaruga::ITEM_SCUTE.0..=crate::tartaruga::ITEM_POTION_LAST.0).contains(&stack.item.0)
}

fn tartarugas(world: &World) -> u32 {
    world
        .farm_records()
        .iter()
        .filter(|r| r.kind == crate::mobs::MobKind::Turtle)
        .count() as u32
}

fn blocos(world: &World) -> u32 {
    let mut total = 0u32;
    for chunk in world.chunks() {
        if !chunk.edited {
            continue;
        }
        for y in 0..crate::chunk::WORLD_HEIGHT {
            for lz in 0..16 {
                for lx in 0..16 {
                    let id = chunk.get(lx, y, lz);
                    if crate::tartaruga::is_egg(id) || id == crate::tartaruga::SEAGRASS {
                        total += 1;
                    }
                }
            }
        }
    }
    total
}

struct Claims {
    stacks: Vec<ItemStack>,
    tartarugas: u32,
    blocos: u32,
}

impl Claims {
    fn vazia(&self) -> bool {
        self.stacks.is_empty() && self.tartarugas == 0 && self.blocos == 0
    }
}

fn live_claims(
    player: Option<&PlayerSave>,
    world: &World,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Claims {
    let worlds = || std::iter::once(world).chain(others.iter().map(|(w, _)| *w));
    Claims {
        stacks: fish_bucket_profile::live_claims(player, world, extras, others, novo),
        tartarugas: worlds().map(tartarugas).sum(),
        blocos: worlds().map(blocos).sum(),
    }
}

fn loaded_claims(game: &SaveGame) -> Claims {
    let worlds = || {
        std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world))
    };
    Claims {
        stacks: fish_bucket_profile::loaded_claims(game, novo),
        tartarugas: worlds().map(tartarugas).sum(),
        blocos: worlds().map(blocos).sum(),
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
    base.extend_from_slice(&claims.tartarugas.to_le_bytes());
    base.extend_from_slice(&claims.blocos.to_le_bytes());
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
    if data.len() < 8 + 20 + 12 + 4 || save_version_of(data) != Some(VERSION) {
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
    if n != 20 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let count = r.u32()?;
    let signature = r.u32()?;
    let tartarugas = r.u32()?;
    let blocos = r.u32()?;
    if count == 0 && tartarugas == 0 && blocos == 0 {
        return Err(SaveError::CorruptChunk);
    }
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna (v115/v114/resto) não passa pela checagem de
    // claim da tartaruga: quem certifica é este envelope.
    let game = game_from_bytes_chain(&base)?;
    let claims = loaded_claims(&game);
    if fish_bucket_profile::claims_signature(&claims.stacks) != (count, signature)
        || claims.tartarugas != tartarugas
        || claims.blocos != blocos
    {
        return Err(SaveError::CorruptChunk);
    }
    let reg = ItemRegistry::new();
    if claims
        .stacks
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
    use crate::math::Vec3;

    #[test]
    fn item_novo_dispara_v116_e_sem_claim_e_legado() {
        let items = ItemRegistry::new();
        let world = World::new(4242);
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        let legacy = game_to_bytes(&world, Some(&plain), &empty);
        assert_ne!(save_version_of(&legacy), Some(VERSION));

        let mut survival = SurvivalState::new();
        let capacete = ItemStack::new(&items, crate::item::ITEM_TURTLE_HELMET, 1);
        survival.armor[0] = Some(capacete);
        survival.inventory.slots[0] =
            Some(ItemStack::new(&items, crate::item::ITEM_TURTLE_SCUTE, 3));
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save v116 abre");
        let inv = &got.player.as_ref().unwrap().survival;
        assert_eq!(inv.armor[0], Some(capacete));
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Envelope removido à mão: recusado, não perde item calado.
        let start = bytes.len() - 4 - 12 - 20;
        let mut stripped = bytes[..start].to_vec();
        let inner =
            u32::from_le_bytes(bytes[bytes.len() - 12..bytes.len() - 8].try_into().unwrap());
        stripped[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc = crc32(&stripped);
        stripped.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
    }

    #[test]
    fn tartaruga_no_curral_dispara_v116_e_persiste() {
        use crate::farm_save::{FarmExtra, FarmRecord};
        use crate::math::IVec3;
        use crate::mobs::MobKind;
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let tartaruga = FarmRecord {
            id: 7,
            kind: MobKind::Turtle,
            pos: Vec3::new(3.5, 64.0, -2.5),
            yaw: 1.0,
            health: 30.0,
            juvenile_ticks: 0,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: Some(FarmExtra::Turtle {
                home: Some(IVec3::new(3, 64, -3)),
                pregnant: true,
            }),
        };
        let mut world = World::new(4242);
        world.set_farm_records(&[tartaruga.clone()]).unwrap();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        let bytes = game_to_bytes(&world, Some(&plain), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("tartaruga abre");
        let records = got.world.farm_records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, MobKind::Turtle);
        assert_eq!(records[0].extra, tartaruga.extra);
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
    }
}
