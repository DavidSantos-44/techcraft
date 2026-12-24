//! V120: envelope condicional da frente abelha/mel (bétula).
//!
//! A frente usa blocos/itens 3000..=3003 (bétula); executável
//! antigo leria os ids como lixo e perderia tronco/folhas/
//! tábuas/muda em silêncio. Este envelope só aparece quando há
//! claim — bloco novo em chunk editado ou item novo em pilha
//! alcançável — e guarda a assinatura das pilhas e a contagem
//! de blocos, no padrão do cobre (v119). Sem claim, o arquivo
//! sai byte a byte como antes (sem forçar a v120; v117 segue
//! reservado). Abelha/colmeia/mel já tinham save próprio
//! (BEE1/BGR1 e envelopes antigos), sem claim novo.
//!
//! Ordem dos envelopes (fora -> dentro): câmaras QA (CAM1) ->
//! v120 abelha -> v119 cobre -> v118 golfinho -> v116
//! tartaruga -> v115 vela/corda -> v114 enfeite -> resto ->
//! v113 nativa.

use super::*;

const TAG: &[u8; 4] = b"ABE1";
const FOOT: &[u8; 4] = b"ABEF";
pub(super) const VERSION: u32 = 120;

fn novo(stack: ItemStack) -> bool {
    crate::betula::is_new_item(stack.item)
}

fn blocos(world: &World) -> u32 {
    let mut total = 0u32;
    for chunk in world.chunks() {
        if !chunk.edited {
            continue;
        }
        for &id in chunk.blocks() {
            if crate::betula::is_new_block(id) {
                total += 1;
            }
        }
    }
    total
}

struct Claims {
    stacks: Vec<ItemStack>,
    blocos: u32,
}

impl Claims {
    fn vazia(&self) -> bool {
        self.stacks.is_empty() && self.blocos == 0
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
        blocos: worlds().map(blocos).sum(),
    }
}

fn loaded_claims(game: &SaveGame) -> Claims {
    let worlds = || {
        std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world))
    };
    Claims {
        stacks: fish_bucket_profile::loaded_claims(game, novo),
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
    if data.len() < 40 || save_version_of(data) != Some(VERSION) {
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
    if n < 16 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna não passa pela checagem de claim da
    // abelha: quem certifica é este envelope.
    let g = game_from_bytes_sem_abelha(&base)?;
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let stack_count = r.u32()?;
    let signature = r.u32()?;
    let blocos_gravados = r.u32()?;
    if r.at != r.data.len() {
        return Err(SaveError::CorruptChunk);
    }
    let claims = loaded_claims(&g);
    let (count, sig) = fish_bucket_profile::claims_signature(&claims.stacks);
    if claims.vazia()
        || count != stack_count
        || sig != signature
        || claims.blocos != blocos_gravados
    {
        return Err(SaveError::CorruptChunk);
    }
    let mut g = g;
    g.versao = VERSION;
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    #[test]
    fn abelha_v120_condicional_e_sem_claim_e_legado() {
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        // Sem bétula: legado, sem forçar a v120.
        let limpo = World::new(4242);
        let legado = game_to_bytes(&limpo, Some(&plain), &empty);
        assert_ne!(save_version_of(&legado), Some(VERSION));
        assert!(game_from_bytes(&legado).is_ok());

        // Tronco/folhas/tábuas/muda colocados + item no inventário.
        let mut world = World::new(4242);
        let at = IVec3::new(3, 120, 3);
        world.set_block_quiet(at, crate::betula::LOG);
        world.set_block_quiet(at + IVec3::new(1, 0, 0), crate::betula::LEAVES);
        world.set_block_quiet(at + IVec3::new(2, 0, 0), crate::betula::PLANKS);
        world.set_block_quiet(at + IVec3::new(3, 0, 0), crate::betula::SAPLING);
        let items = ItemRegistry::new();
        let mut survival = SurvivalState::new();
        survival.inventory.slots[0] =
            Some(ItemStack::new(&items, crate::betula::ITEM_SAPLING, 5));
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save v120 abre");
        assert_eq!(got.world.get_block(at), crate::betula::LOG);
        assert_eq!(got.world.get_block(at + IVec3::new(3, 0, 0)), crate::betula::SAPLING);
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Envelope removido à mão: recusado, não perde a bétula calado.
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
        println!("ABELHA_SAVE_OK v120_condicional=1 legado_sem_claim=1 downgrade_recusado=1");
    }
}
