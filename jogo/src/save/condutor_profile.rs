//! V126: envelope condicional do condutor oceânico.
//!
//! A frente usa bloco/item 3620 e o efeito Poder do Condutor
//! (id 22), que o codec antigo não conhece. Este envelope só
//! aparece quando há claim — condutor em pilha alcançável, em
//! chunk editado ou efeito ativo no jogador — e certifica
//! assinatura das pilhas, contagem de blocos e o efeito, no
//! padrão do cerco (v125). Sem claim, o arquivo sai byte a byte
//! como antes (sem forçar a v126). O runtime do condutor
//! (nível/relógios) é derivado do mundo e não é gravado: ao
//! reabrir, o registro é reconstruído pela inserção dos chunks.
//!
//! Ordem dos envelopes (fora -> dentro): tridente QA (TRI1) ->
//! masmorra QA (MSR1) -> cidade QA (CTS1) -> câmaras QA (CAM1)
//! -> v126 condutor -> v125 cerco -> v124 fauna infernal -> ...

use super::*;

const TAG: &[u8; 4] = b"CON1";
const FOOT: &[u8; 4] = b"CONF";
pub(super) const VERSION: u32 = 126;
// Corpo exato: tag(4) + contagem/assinatura/blocos(12) + efeito(1).
const BODY_LEN: usize = 17;

fn novo(stack: ItemStack) -> bool {
    crate::condutor::is_new_item(stack.item)
}

fn blocos<'a>(worlds: impl Iterator<Item = &'a World>) -> u32 {
    let mut total = 0u32;
    for world in worlds {
        for chunk in world.chunks() {
            if !chunk.edited {
                continue;
            }
            total += chunk
                .blocks()
                .iter()
                .filter(|&&id| crate::condutor::is_new_block(id))
                .count() as u32;
        }
    }
    total
}

fn efeito(player: Option<&PlayerSave>) -> u8 {
    u8::from(player.is_some_and(|p| {
        p.survival
            .effects
            .has(crate::alchemy::EffectKind::ConduitPower)
    }))
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !fish_bucket_profile::loaded_claims(game, novo).is_empty()
        || blocos(std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world))) > 0
        || efeito(game.player.as_ref()) > 0
}

pub(super) fn wrap(
    mut base: Vec<u8>,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    let stacks = fish_bucket_profile::live_claims(player, world, extras, others, novo);
    let blocos = blocos(std::iter::once(world).chain(others.iter().map(|(w, _)| *w)));
    let efeito = efeito(player);
    if stacks.is_empty() && blocos == 0 && efeito == 0 {
        return base;
    }
    let (count, signature) = fish_bucket_profile::claims_signature(&stacks);
    let inner = save_version_of(&base).expect("DVXL writer");
    debug_assert!(inner != VERSION && supported_disk_version(inner));
    base.truncate(base.len() - 4);
    let start = base.len();
    base.extend_from_slice(TAG);
    base.extend_from_slice(&count.to_le_bytes());
    base.extend_from_slice(&signature.to_le_bytes());
    base.extend_from_slice(&blocos.to_le_bytes());
    base.push(efeito);
    debug_assert_eq!(base.len() - start, BODY_LEN);
    base.extend_from_slice(&(BODY_LEN as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());
    base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    base
}

pub(super) fn open(data: &[u8]) -> Result<SaveGame, SaveError> {
    if data.len() < 8 + BODY_LEN + 12 + 4 || save_version_of(data) != Some(VERSION) {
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
    if n != BODY_LEN || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna não passa pela checagem de claim do
    // condutor: quem certifica é este envelope.
    let mut game = game_from_bytes_sem_condutor(&base)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let stack_count = r.u32()?;
    let signature = r.u32()?;
    let blocos_gravados = r.u32()?;
    let efeito_gravado = r.u8()?;
    if r.at != r.data.len() || efeito_gravado > 1 {
        return Err(SaveError::CorruptChunk);
    }
    let stacks = fish_bucket_profile::loaded_claims(&game, novo);
    let (count, sig) = fish_bucket_profile::claims_signature(&stacks);
    let blocos = blocos(std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world)));
    if count != stack_count
        || sig != signature
        || blocos != blocos_gravados
        || efeito(game.player.as_ref()) != efeito_gravado
        || (stacks.is_empty() && blocos == 0 && efeito_gravado == 0)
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

    fn extras<'a>(
        f: &'a HashMap<IVec3, FurnaceState>,
        c: &'a HashMap<IVec3, ChestState>,
        t: &'a HashMap<IVec3, f32>,
        e: &'a HashMap<IVec3, EnchantingState>,
        a: &'a HashMap<IVec3, AnvilState>,
    ) -> SaveExtras<'a> {
        SaveExtras {
            furnaces: f,
            chests: c,
            button_timers: t,
            enchanting: e,
            anvils: a,
            tech: None,
            village: None,
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        }
    }

    #[test]
    fn condutor_salva_reabre_e_sem_claim_nao_forca_v126() {
        let reg = crate::item::ItemRegistry::new();
        let (f, c, t, e, a) = (
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
        );
        let extras = extras(&f, &c, &t, &e, &a);
        let weather = crate::weather::Weather::new(7);
        // Sem claim: versão não é a v126.
        let world = World::new(7);
        let bytes = game_to_bytes_dimensions_weather(7, &world, None, &extras, &[], &weather);
        assert_ne!(save_version_of(&bytes), Some(VERSION));
        assert!(game_from_bytes(&bytes).is_ok());
        // Com bloco colocado + item + efeito: v126 e reabre com
        // bloco, item, efeito e registro reconstruído.
        let mut world = World::new(7);
        world.generate_area(crate::chunk::ChunkPos::new(0, 0), 0);
        let pos = IVec3::new(8, 64, 8);
        world.set_block_quiet(pos, crate::condutor::BLOCO);
        let mut survival = crate::survival::SurvivalState::new();
        survival.inventory.slots[0] = Some(ItemStack::new(&reg, crate::condutor::ITEM, 1));
        survival.effects.apply(crate::alchemy::EffectKind::ConduitPower, 0, 12.0);
        let player = PlayerSave::new(
            Vec3::new(8.5, 65.0, 8.5),
            0.0,
            0.0,
            Vec3::new(8.5, 65.0, 8.5),
            survival,
        );
        let bytes =
            game_to_bytes_dimensions_weather(7, &world, Some(&player), &extras, &[], &weather);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let game = game_from_bytes(&bytes).expect("v126 reabre");
        assert_eq!(game.world.get_block(pos), crate::condutor::BLOCO);
        assert!(game.world.condutores.mapa.contains_key(&pos), "registro reconstruído");
        let player = game.player.expect("jogador");
        assert_eq!(
            player.survival.inventory.slots[0].map(|s| s.item),
            Some(crate::condutor::ITEM)
        );
        assert!(player
            .survival
            .effects
            .has(crate::alchemy::EffectKind::ConduitPower));
        // Claim sem envelope (versão rebaixada à mão) é recusado:
        // troca a versão externa pela interna e refaz o CRC.
        let mut adulterado = bytes.clone();
        let inner = u32::from_le_bytes(
            adulterado[adulterado.len() - 12..adulterado.len() - 8]
                .try_into()
                .unwrap(),
        );
        // inner fica no rodapé; a versão do cabeçalho vira a do
        // cerco para cair na cadeia comum com claim presente.
        let _ = inner;
        adulterado[4..8].copy_from_slice(&cerco_profile::VERSION.to_le_bytes());
        let crc = crc32(&adulterado[..adulterado.len() - 4]);
        let n = adulterado.len();
        adulterado[n - 4..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&adulterado).is_err());
    }
}
