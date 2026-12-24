//! Tridente + afogado equipado (porte isolado do PR #158 do Astra,
//! só esta frente; monumento/guardiões/prismarina/esponja do #158
//! já existiam na G33 e foram descartados, condutor não veio).
//!
//! Perfil QA `qa-tridente`, igual à masmorra (#157): sem a feature
//! nada muda; com ela, o item 3618 (depois da etiqueta 3617), o
//! tile após a reserva da masmorra e o envelope de save `TRI1`
//! entram juntos. Promoção ao jogo normal é decisão posterior.
//!
//! Números clássicos (Java): dano corpo a corpo 9, arremesso 8,
//! durabilidade 250, afogado nasce com tridente em 6,25% dos
//! casos e o equipamento cai em 8,5% das mortes pelo jogador.
//! Empalação +2,5/nível contra aquáticos; Lealdade devolve;
//! Correnteza impulsiona na água/chuva; Canalização chama o raio
//! em tempestade sob céu aberto. Sem assets Mojang: o ícone é
//! procedural próprio e o pacote local pode mapear `item/trident`.

use crate::{
    enchant::Enchantment,
    item::{ItemId, ItemStack},
    math::Vec3,
    mobs::{Mob, MobKind},
    world::World,
};

/// Depois dos blocos da masmorra (3610..=3616) e da etiqueta (3617).
pub const ITEM_TRIDENTE: ItemId = ItemId(3618);
pub const DURABILIDADE: u16 = 250;
pub const DANO_MELEE: f32 = 9.0;
pub const DANO_ARREMESSO: f32 = 8.0;
/// Afogado equipado percebe e arremessa até aqui (blocos).
pub const ALCANCE_AFOGADO: f32 = 16.0;
/// Recarga entre arremessos do afogado, segundos.
pub const RECARGA_AFOGADO: f32 = 3.0;
/// Velocidade inicial do arremesso do jogador (blocos/s).
pub const VELOCIDADE_JOGADOR: f32 = 30.0;
pub const CAMINHO: &str = "item/trident";

/// Tile próprio depois da reserva da masmorra QA (ATLAS+4..=+7) e
/// do cortador QA (ATLAS..=+3): posição fixa com ou sem elas.
pub fn tile() -> u16 {
    crate::texture::ATLAS_LAYERS as u16 + 8
}

/// Ícone procedural próprio (fallback sem pacote local).
pub fn textura(out: &mut Vec<u8>, n: u32) {
    for v in 0..n {
        for u in 0..n {
            let (x, y) = ((u * 16 / n) as i32, (v * 16 / n) as i32);
            // Três pontas em cima, travessa e haste central.
            let ponta = (x == 3 || x == 12) && (1..=6).contains(&y)
                || (7..=8).contains(&x) && y <= 6
                || (x == 4 || x == 11) && (2..=6).contains(&y);
            let travessa = (3..=12).contains(&x) && (6..=7).contains(&y);
            let haste = (7..=8).contains(&x) && y >= 7;
            let vis = ponta || travessa || haste;
            let escuro = x == 8 || y == 7 || x == 4 || x == 12;
            let cor = if escuro { [24, 110, 108] } else { [55, 212, 199] };
            out.extend(cor);
            out.push(if vis { 255 } else { 0 });
        }
    }
}

/// O afogado nasce equipado? Determinístico pelo id estável do
/// mob (6,25% = 1/16, clássico): não precisa de campo no save,
/// o mesmo afogado continua equipado ao reabrir o mundo.
pub fn equipado(id: u64) -> bool {
    let mut h = id ^ 0x7472_6964_656e_7465;
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (h ^ (h >> 31)) % 16 == 0
}

/// Alvo aquático da Empalação (clássico: mobs aquáticos).
pub fn aquatico(kind: MobKind) -> bool {
    kind.is_guardian()
        || kind.is_squid()
        || matches!(
            kind,
            MobKind::Drowned | MobKind::Axolotl | MobKind::Turtle | MobKind::Dolphin
        )
}

/// Bônus de Empalação da pilha contra este mob (0 sem tridente).
pub fn bonus_empalacao(stack: Option<ItemStack>, kind: MobKind) -> f32 {
    stack
        .filter(|s| s.item == ITEM_TRIDENTE && aquatico(kind))
        .map_or(0.0, |s| {
            s.enchants.level(Enchantment::Empalacao) as f32 * 2.5
        })
}

/// Tridente do jogador em voo (ida ou volta da Lealdade).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiro {
    pub pos: Vec3,
    pub vel: Vec3,
    pub voltando: bool,
    pub idade: f32,
    /// Arremesso criativo volta sempre e não vira drop duplicado.
    pub criativo: bool,
}

/// Estado da frente num mundo (um lançamento por vez, como #158).
#[derive(Default)]
pub struct Estado {
    pub lancado: Option<(ItemStack, Tiro)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evento {
    Voando,
    /// Acertou o mob; `cai` = sem Lealdade, a pilha vira drop.
    AcertouMob { indice: usize, cai: bool },
    /// Bateu em bloco/expirou sem Lealdade: a pilha vira drop aqui.
    Cair,
    /// Voltou à mão do jogador.
    Recuperar,
}

/// Avança o tridente lançado um passo. Sem varredura global: um
/// raio contra blocos e os mobs vivos (teto já existente da IA).
pub fn passo(
    tiro: &mut Tiro,
    stack: ItemStack,
    world: &World,
    mobs: &[Mob],
    olho: Vec3,
    dt: f32,
) -> Evento {
    let lealdade = stack.enchants.level(Enchantment::Lealdade);
    tiro.idade += dt;
    if tiro.voltando {
        let v = olho - tiro.pos;
        let passo = (12.0 + 6.0 * lealdade as f32) * dt;
        if v.length() <= passo + 0.5 {
            return Evento::Recuperar;
        }
        tiro.pos = tiro.pos + v.normalized() * passo;
        return Evento::Voando;
    }
    tiro.vel.y -= 12.0 * dt;
    let delta = tiro.vel * dt;
    let dist = delta.length();
    if dist <= 1e-6 {
        return Evento::Voando;
    }
    let dir = delta * (1.0 / dist);
    let bloco = crate::raycast::raycast_solid(world, tiro.pos, dir, dist);
    let limite = bloco.map_or(dist, |h| h.distance);
    let alvo = mobs
        .iter()
        .enumerate()
        .filter(|(_, m)| m.health > 0.0 && world.is_resident(m.pos.block_pos()))
        .filter_map(|(i, m)| {
            crate::endgame::ray_hit_aabb(m.aabb(), tiro.pos, dir, limite).map(|d| (i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let volta = lealdade > 0 || tiro.criativo;
    if let Some((indice, d)) = alvo {
        tiro.pos = tiro.pos + dir * d;
        tiro.voltando = volta;
        return Evento::AcertouMob {
            indice,
            cai: !volta,
        };
    }
    if let Some(hit) = bloco {
        // Recua um pouco da face: o drop nao nasce dentro do bloco.
        tiro.pos = tiro.pos + dir * (hit.distance - 0.1).max(0.0);
        tiro.voltando = volta;
        return if volta { Evento::Voando } else { Evento::Cair };
    }
    tiro.pos = tiro.pos + delta;
    if tiro.idade > 2.5 {
        tiro.voltando = volta;
        return if volta { Evento::Voando } else { Evento::Cair };
    }
    Evento::Voando
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block::STONE, item::ItemRegistry, math::IVec3};

    fn pilha(lealdade: u8, empalacao: u8) -> ItemStack {
        let reg = ItemRegistry::new();
        let mut s = ItemStack::new(&reg, ITEM_TRIDENTE, 1);
        s.enchants.set(Enchantment::Lealdade, lealdade);
        s.enchants.set(Enchantment::Empalacao, empalacao);
        s
    }

    #[test]
    fn tridente_item_tile_e_equipamento() {
        let reg = ItemRegistry::new();
        let def = reg.get(ITEM_TRIDENTE).expect("tridente no registro");
        assert_eq!(def.name, "tridente");
        assert_eq!(def.max_stack, 1);
        assert_eq!(def.tile, tile());
        let tool = def.tool.expect("tridente é arma");
        assert_eq!(tool.attack_damage, DANO_MELEE);
        assert_eq!(tool.max_durability, DURABILIDADE);
        // Tile depois da reserva da masmorra; atlas comporta.
        assert_eq!(tile() as u32, crate::texture::ATLAS_LAYERS + 8);
        assert!(crate::texture::atlas_layers() > tile() as u32);
        // Equipamento determinístico ~6,25% dos ids.
        let n = (1..=16_000u64).filter(|&id| equipado(id)).count();
        assert!((800..=1_200).contains(&n), "equipados {n}/16000");
        assert_eq!(equipado(42), equipado(42));
        // Textura própria: um tile inteiro, com pixels visíveis.
        let mut out = Vec::new();
        textura(&mut out, 64);
        assert_eq!(out.len(), 64 * 64 * 4);
        assert!(out.chunks(4).any(|p| p[3] == 255));
        assert!(out.chunks(4).any(|p| p[3] == 0));
    }

    #[test]
    fn tridente_empalacao_so_aquatico() {
        let s = pilha(0, 5);
        assert_eq!(bonus_empalacao(Some(s), MobKind::Guardian), 12.5);
        assert_eq!(bonus_empalacao(Some(s), MobKind::Drowned), 12.5);
        assert_eq!(bonus_empalacao(Some(s), MobKind::Zombie), 0.0);
        assert_eq!(bonus_empalacao(None, MobKind::Guardian), 0.0);
    }

    #[test]
    fn tridente_voo_acerta_e_volta_com_lealdade() {
        let mut world = World::new(7);
        world.set_block_quiet(IVec3::new(8, 99, 8), STONE);
        let mob = Mob::new(MobKind::Drowned, Vec3::new(8.5, 100.0, 14.5), 11);
        let olho = Vec3::new(8.5, 101.6, 8.5);
        let stack = pilha(3, 0);
        let mut tiro = Tiro {
            pos: olho,
            vel: Vec3::new(0.0, 0.5, VELOCIDADE_JOGADOR),
            voltando: false,
            idade: 0.0,
            criativo: false,
        };
        let mut acertou = false;
        for _ in 0..200 {
            match passo(&mut tiro, stack, &world, &[mob], olho, 0.05) {
                Evento::AcertouMob { indice: 0, cai: false } => acertou = true,
                Evento::Recuperar => break,
                Evento::Voando => {}
                outro => panic!("evento inesperado {outro:?}"),
            }
        }
        assert!(acertou, "tridente não acertou o afogado");
        assert!(tiro.voltando, "lealdade não iniciou a volta");
    }

    #[test]
    fn tridente_sem_lealdade_cai_no_bloco() {
        let mut world = World::new(7);
        for y in 100..104 {
            world.set_block_quiet(IVec3::new(8, y, 14), STONE);
        }
        let olho = Vec3::new(8.5, 101.6, 8.5);
        let stack = pilha(0, 0);
        let mut tiro = Tiro {
            pos: olho,
            vel: Vec3::new(0.0, 0.5, VELOCIDADE_JOGADOR),
            voltando: false,
            idade: 0.0,
            criativo: false,
        };
        let mut caiu = false;
        for _ in 0..100 {
            match passo(&mut tiro, stack, &world, &[], olho, 0.05) {
                Evento::Cair => {
                    caiu = true;
                    break;
                }
                Evento::Voando => {}
                outro => panic!("evento inesperado {outro:?}"),
            }
        }
        assert!(caiu, "sem lealdade devia cair");
        assert!(tiro.pos.z < 14.0, "caiu dentro do bloco: {:?}", tiro.pos);
    }
}
