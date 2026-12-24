//! Envelope QA do tridente (porte PR #158): `TRI1` mais externo.
//!
//! Só aparece quando há claim — pilha de tridente ou livro com
//! encantamento dele em qualquer slot alcançável — ou tridente
//! do jogador em voo. Sem claim, o arquivo sai byte a byte como
//! antes; com claim, executável sem `qa-tridente` recusa a
//! versão em vez de perder o item em silêncio. A assinatura das
//! pilhas segue o padrão do cerco (claims do peixe-balde).

use super::*;
use crate::tridente::{Estado, Tiro, ITEM_TRIDENTE};

pub(super) const VERSAO: u32 = u32::from_le_bytes(*b"TRI1");
const TAG: &[u8; 4] = b"TRI1";
const FOOT: &[u8; 4] = b"TRIF";

fn claim(stack: ItemStack) -> bool {
    stack.item == ITEM_TRIDENTE
        || [
            crate::enchant::Enchantment::Lealdade,
            crate::enchant::Enchantment::Empalacao,
            crate::enchant::Enchantment::Canalizacao,
            crate::enchant::Enchantment::Correnteza,
        ]
        .iter()
        .any(|&e| stack.enchants.level(e) > 0)
}

pub(super) fn has_claims(game: &SaveGame) -> bool {
    !fish_bucket_profile::loaded_claims(game, claim).is_empty()
}

pub(super) fn gravar(
    mut b: Vec<u8>,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras<'_>,
    others: &[(&World, &SaveExtras<'_>)],
) -> Vec<u8> {
    let claims = fish_bucket_profile::live_claims(player, world, extras, others, claim);
    let lancados: Vec<(u8, &(ItemStack, Tiro))> = std::iter::once(world)
        .chain(others.iter().map(|p| p.0))
        .filter_map(|w| w.tridente.lancado.as_ref().map(|l| (w.dimension.id(), l)))
        .collect();
    if claims.is_empty() && lancados.is_empty() {
        return b;
    }
    let inner: [u8; 4] = b[4..8].try_into().unwrap();
    b.truncate(b.len() - 4);
    let inicio = b.len();
    b.extend_from_slice(TAG);
    let (count, signature) = fish_bucket_profile::claims_signature(&claims);
    b.extend(count.to_le_bytes());
    b.extend(signature.to_le_bytes());
    b.push(lancados.len() as u8);
    for (dim, (stack, tiro)) in lancados {
        b.push(dim);
        write_slot(&mut b, Some(*stack));
        for v in [tiro.pos.x, tiro.pos.y, tiro.pos.z, tiro.vel.x, tiro.vel.y, tiro.vel.z, tiro.idade] {
            b.extend(v.to_le_bytes());
        }
        b.push(u8::from(tiro.voltando) | u8::from(tiro.criativo) << 1);
    }
    b.extend(((b.len() - inicio) as u32).to_le_bytes());
    b.extend_from_slice(&inner);
    b.extend_from_slice(FOOT);
    b[4..8].copy_from_slice(&VERSAO.to_le_bytes());
    b.extend(crc32(&b).to_le_bytes());
    b
}

pub(super) fn ler(b: &[u8]) -> Result<SaveGame, SaveError> {
    let erro = || SaveError::CorruptChunk;
    if b.len() < 8 + 13 + 12 + 4 || crc32(&b[..b.len() - 4]).to_le_bytes() != b[b.len() - 4..] {
        return Err(erro());
    }
    let fim = b.len() - 16;
    if &b[fim + 8..fim + 12] != FOOT {
        return Err(erro());
    }
    let tam = u32::from_le_bytes(b[fim..fim + 4].try_into().unwrap()) as usize;
    let n = fim.checked_sub(tam).filter(|&v| v >= 8).ok_or_else(erro)?;
    let anterior = u32::from_le_bytes(b[fim + 4..fim + 8].try_into().unwrap());
    if anterior == VERSAO || !supported_disk_version(anterior) {
        return Err(erro());
    }
    let mut r = Reader { data: &b[n..fim], at: 0 };
    if r.take(4)? != TAG {
        return Err(erro());
    }
    let count = r.u32()?;
    let signature = r.u32()?;
    let num = r.u8()? as usize;
    if num > 3 {
        return Err(erro());
    }
    let mut lancados: Vec<(Dimension, ItemStack, Tiro)> = Vec::new();
    for _ in 0..num {
        let dim = Dimension::from_id(r.u8()?).ok_or_else(erro)?;
        if lancados.iter().any(|(d, _, _)| *d == dim) {
            return Err(erro());
        }
        let stack = r.slot(5)?.ok_or_else(erro)?;
        if stack.item != ITEM_TRIDENTE || stack.count != 1 {
            return Err(erro());
        }
        let pos = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let vel = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let idade = r.f32()?;
        let flags = r.u8()?;
        if flags > 3
            || ![pos.x, pos.y, pos.z, vel.x, vel.y, vel.z, idade]
                .iter()
                .all(|v| v.is_finite())
            || pos.x.abs() > 30_000_010.0
            || pos.z.abs() > 30_000_010.0
            || !(0.0..=10.0).contains(&idade)
        {
            return Err(erro());
        }
        lancados.push((
            dim,
            stack,
            Tiro {
                pos,
                vel,
                voltando: flags & 1 != 0,
                criativo: flags & 2 != 0,
                idade,
            },
        ));
    }
    if r.at != r.data.len() {
        return Err(erro());
    }
    let mut base = b[..n].to_vec();
    base[4..8].copy_from_slice(&anterior.to_le_bytes());
    base.extend(crc32(&base).to_le_bytes());
    // Cadeia sem a checagem de claim do tridente: este envelope
    // ja certificou por fora (assinatura conferida abaixo).
    let mut jogo = game_from_bytes_sem_tridente(&base)?;
    let claims = fish_bucket_profile::loaded_claims(&jogo, claim);
    if fish_bucket_profile::claims_signature(&claims) != (count, signature) {
        return Err(erro());
    }
    for (dim, stack, tiro) in lancados {
        let estado: &mut Estado = if jogo.world.dimension == dim {
            &mut jogo.world.tridente
        } else if let Some(d) = jogo.others.iter_mut().find(|d| d.world.dimension == dim) {
            &mut d.world.tridente
        } else {
            return Err(erro());
        };
        estado.lancado = Some((stack, tiro));
    }
    Ok(jogo)
}

#[cfg(all(test, feature = "qa-masmorra"))]
#[test]
fn tridente_com_masmorra_salva_e_reabre() {
    // TRI1 por fora do MSR1: a leitura da masmorra nao pode
    // disparar a checagem de claim do tridente no meio.
    let reg = crate::item::ItemRegistry::new();
    let mut world = World::new(7);
    world.masmorra.perfil = true;
    let mut survival = crate::survival::SurvivalState::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_TRIDENTE, 1));
    let player = PlayerSave::new(
        Vec3::new(8.5, 100.0, 8.5),
        0.0,
        0.0,
        Vec3::new(8.5, 100.0, 8.5),
        survival,
    );
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let bytes = game_to_bytes_dimensions_weather(
        7,
        &world,
        Some(&player),
        &extras,
        &[],
        &crate::weather::Weather::new(7),
    );
    assert_eq!(save_version_of(&bytes), Some(VERSAO));
    let jogo = game_from_bytes(&bytes).expect("TRI1+MSR1 reabre");
    assert!(jogo.world.masmorra.perfil);
    assert_eq!(
        jogo.player.unwrap().survival.inventory.slots[0].map(|s| s.item),
        Some(ITEM_TRIDENTE)
    );
}
