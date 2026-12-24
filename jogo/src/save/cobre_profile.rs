//! V119: envelope condicional do cobre completo.
//!
//! A frente usa blocos/itens 2900..=2999 e um mapa por posição
//! (cera + oxidação da porta/alçapão) que não cabe no chunk;
//! executável antigo leria os ids como lixo e perderia a cera/
//! estágio em silêncio. Este envelope só aparece quando há
//! claim — bloco novo em chunk editado, item novo em pilha
//! alcançável ou estado no mapa — e guarda o mapa por dimensão
//! mais a assinatura das pilhas/contagem de blocos, no padrão da
//! vela/corda (v115) e da tartaruga (v116). Sem claim, o arquivo
//! sai byte a byte como antes (sem forçar a v119; v117 segue
//! reservado).
//!
//! Ordem dos envelopes (fora -> dentro): câmaras QA (CAM1) ->
//! v119 cobre -> v118 golfinho -> v116 tartaruga -> v115
//! vela/corda -> v114 enfeite -> resto -> v113 nativa.

use super::*;

const TAG: &[u8; 4] = b"COB1";
const FOOT: &[u8; 4] = b"COBF";
pub(super) const VERSION: u32 = 119;
const MAX_ESTADOS: usize = 1_000_000;

fn novo(stack: ItemStack) -> bool {
    (2900..=crate::cobre::ITEM_LAST.0).contains(&stack.item.0)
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
                    if (crate::cobre::BLOCO_FIRST.0..=crate::cobre::LAST.0).contains(&id.0) {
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
    blocos: u32,
    estados: u32,
}

impl Claims {
    fn vazia(&self) -> bool {
        self.stacks.is_empty() && self.blocos == 0 && self.estados == 0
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
        estados: worlds().map(|w| w.cobre_estados().len() as u32).sum(),
    }
}

fn loaded_claims(game: &SaveGame) -> Claims {
    let worlds = || {
        std::iter::once(&game.world).chain(game.others.iter().map(|d| &d.world))
    };
    Claims {
        stacks: fish_bucket_profile::loaded_claims(game, novo),
        blocos: worlds().map(blocos).sum(),
        estados: worlds().map(|w| w.cobre_estados().len() as u32).sum(),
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
    let worlds: Vec<&World> = std::iter::once(world)
        .chain(others.iter().map(|(w, _)| *w))
        .collect();
    base.push(worlds.len() as u8);
    for w in &worlds {
        base.push(w.dimension.id());
        let mut estados: Vec<(IVec3, u8)> =
            w.cobre_estados().iter().map(|(at, b)| (*at, *b)).collect();
        estados.sort_unstable_by_key(|(at, _)| (at.x, at.y, at.z));
        base.extend_from_slice(&(estados.len() as u32).to_le_bytes());
        for (at, byte) in estados {
            for n in [at.x, at.y, at.z] {
                base.extend_from_slice(&n.to_le_bytes());
            }
            base.push(byte);
        }
    }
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
    if n < 5 || inner == VERSION || !supported_disk_version(inner) {
        return Err(SaveError::CorruptChunk);
    }
    let start = f.checked_sub(n).filter(|&i| i >= 8).ok_or(SaveError::CorruptChunk)?;
    let mut base = body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc = crc32(&base);
    base.extend_from_slice(&crc.to_le_bytes());
    // A cadeia interna não passa pela checagem de claim do cobre:
    // quem certifica é este envelope.
    let mut g = game_from_bytes_sem_cobre(&base)?;
    if !g.world.cobre_estados().is_empty()
        || g.others.iter().any(|d| !d.world.cobre_estados().is_empty())
    {
        return Err(SaveError::CorruptChunk);
    }
    let mut r = Reader { data: &body[start..f], at: 0 };
    if r.take(4)? != TAG {
        return Err(SaveError::CorruptChunk);
    }
    let world_count = r.u8()? as usize;
    let mut expected: Vec<u8> = std::iter::once(g.world.dimension.id())
        .chain(g.others.iter().map(|d| d.world.dimension.id()))
        .collect();
    expected.sort_unstable();
    if world_count != expected.len() || world_count == 0 || world_count > 8 {
        return Err(SaveError::CorruptChunk);
    }
    let mut seen_dims: Vec<u8> = Vec::new();
    let mut estados_total = 0u32;
    for _ in 0..world_count {
        let dim = r.u8()?;
        if seen_dims.contains(&dim) || !expected.contains(&dim) {
            return Err(SaveError::CorruptChunk);
        }
        seen_dims.push(dim);
        let count = r.u32()? as usize;
        if count > MAX_ESTADOS {
            return Err(SaveError::CorruptChunk);
        }
        let mut estados: HashMap<IVec3, u8> = HashMap::with_capacity(count);
        let mut previous: Option<(i32, i32, i32)> = None;
        for _ in 0..count {
            let at = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
            let byte = r.u8()?;
            let key = (at.x, at.y, at.z);
            if byte == 0 || byte >= 8
                || !(0..crate::chunk::WORLD_HEIGHT).contains(&at.y)
                || previous.is_some_and(|p| p >= key)
            {
                return Err(SaveError::CorruptChunk);
            }
            previous = Some(key);
            estados.insert(at, byte);
        }
        estados_total += count as u32;
        let world = if g.world.dimension.id() == dim {
            &mut g.world
        } else {
            &mut g.others.iter_mut()
                .find(|d| d.world.dimension.id() == dim)
                .ok_or(SaveError::CorruptChunk)?
                .world
        };
        if world.restore_cobre_estados(estados) != count {
            return Err(SaveError::CorruptChunk);
        }
        world.rebuild_para_raios();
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
        || claims.estados != estados_total
    {
        return Err(SaveError::CorruptChunk);
    }
    g.versao = VERSION;
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    #[test]
    fn cobre_v119_condicional_e_sem_claim_e_legado() {
        let eye = Vec3::new(7.5, 151.0, 8.5);
        let empty = HashMap::new();
        let plain = PlayerSave::new(eye, 0.0, 0.0, eye, SurvivalState::new());
        // Sem cobre novo: legado, sem forçar a v119.
        let limpo = World::new(4242);
        let legado = game_to_bytes(&limpo, Some(&plain), &empty);
        assert_ne!(save_version_of(&legado), Some(VERSION));
        assert!(game_from_bytes(&legado).is_ok());

        // Porta oxidada encerada + lâmpada + item no inventário.
        let mut world = World::new(4242);
        let at = IVec3::new(3, 120, 3);
        world.set_block_quiet(at, crate::cobre::porta(false, false, 0));
        world.set_block_quiet(at + IVec3::new(0, 1, 0), crate::cobre::porta(true, false, 0));
        crate::cobre::definir(&mut world, at, 3, true);
        world.set_block_quiet(at + IVec3::new(2, 0, 0), crate::cobre::lampada(2, true));
        world.set_block_quiet(at + IVec3::new(4, 0, 0), crate::cobre::PARA_RAIOS);
        let items = ItemRegistry::new();
        let mut survival = SurvivalState::new();
        survival.inventory.slots[0] = Some(ItemStack::new(
            &items, crate::cobre::item(crate::cobre::Familia::Grade, 1, true), 5));
        let player = PlayerSave::new(eye, 0.0, 0.0, eye, survival);
        let bytes = game_to_bytes(&world, Some(&player), &empty);
        assert_eq!(save_version_of(&bytes), Some(VERSION));
        let got = game_from_bytes(&bytes).expect("save v119 abre");
        assert_eq!(
            crate::cobre::estado(&got.world, at),
            Some(crate::cobre::Estado {
                familia: crate::cobre::Familia::Porta, stage: 3, waxed: true
            })
        );
        assert_eq!(got.world.get_block(at + IVec3::new(2, 0, 0)), crate::cobre::lampada(2, true));
        assert!(got.world.para_raios.contains(&(at + IVec3::new(4, 0, 0))));
        assert_eq!(game_to_bytes(&got.world, got.player.as_ref(), &empty), bytes);
        // Envelope removido à mão: recusado, não perde o cobre calado.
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
    }
}
