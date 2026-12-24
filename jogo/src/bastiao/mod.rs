//! Quatro fortalezas do Nether. A seed recebida já é a da dimensão.
use crate::{
    block::*,
    chunk::Chunk,
    item::*,
    math::{IVec3, Vec3},
    storage::ChestState,
    structures::{hash_region, StructureState},
    world::World,
};
use std::collections::HashMap;
mod fauna;
pub use fauna::*;

pub const TIJOLO: BlockId = BlockId(1200);
pub const RACHADO: BlockId = BlockId(1201);
pub const POLIDO: BlockId = BlockId(1202);
pub const DOURADO: BlockId = BlockId(1203);
pub const BASALTO: BlockId = BlockId(1204);
pub const LANTERNA: BlockId = BlockId(1205);
pub const GERADOR: BlockId = BlockId(1206);
pub const CHOROSA: BlockId = BlockId(1207);
pub const FOGO: BlockId = BlockId(1208);
pub const VARA: ItemId = ItemId(1209);
pub const MACHADO: ItemId = ItemId(1210);
pub const BOTAS: ItemId = ItemId(1211);
pub const ESPECTRAL: ItemId = ItemId(1212);
pub const NOMES: [&str; 13] = [
    "Tijolo negro",
    "Tijolo negro rachado",
    "Tijolo negro polido",
    "Pedra negra dourada",
    "Basalto polido",
    "Lanterna de almas",
    "Gerador de cubos de magma",
    "Obsidiana chorosa",
    "Fogo de almas",
    "Fungo distorcido em vara",
    "Machado de ouro",
    "Botas de ouro",
    "Flecha espectral",
];
pub fn tile(i: u16) -> u16 {
    crate::texture::TILE_REDSTONE_BLOCK + qa_redstone_block_enabled() as u16 + i
}
pub fn texturas(out: &mut Vec<u8>, size: u32) {
    for i in 0..13 {
        for v in 0..size {
            for u in 0..size {
                let (x, y) = (u * 16 / size, v * 16 / size);
                let n = (x * 37 + y * 19 + x * y * 3) % 17;
                let junta = y % 5 == 0 || (x + y / 5 * 4) % 9 == 0;
                let d = if junta { 22 } else { 42 + n as u8 };
                let cor = match i {
                    1 if x == y / 2 + 3 + n % 3 => [9, 7, 14],
                    2 => [d + 12, d + 10, d + 18],
                    3 if n < 3 => [231, 169, 38],
                    4 => {
                        let a = 55 + (x * 7 % 5 * 5 + n / 2) as u8;
                        [a, a, a + 8]
                    }
                    5 if x > 2 && x < 13 && y > 3 && y < 14 => [63, 240, 228],
                    6 if x % 5 != 0 && y % 5 != 0 => [152, 43 + n as u8 * 6, 18],
                    7 if n < 3 => [162, 68, 229],
                    8 if y > n / 2 => [27, 192 + n as u8 * 3, 244],
                    9 if x < 7 && y < 6 => [28, 190, 170],
                    10 if x < 10 && y < 7 => [247, 183, 25],
                    11 if y >= 4 && (x % 8 > 3 || y > 11) => [246, 186, 47],
                    12 if x + y < 10 && x.abs_diff(y) < 5 => [255, 249, 143],
                    9 | 10 | 12 if x.abs_diff(y) < 2 => [162, 93, 44],
                    9..=12 => {
                        out.extend([0; 4]);
                        continue;
                    }
                    _ => [d, d - 3, d + 8],
                };
                out.extend(cor);
                out.push(255);
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variante {
    Pontes,
    Estabulos,
    Tesouro,
    Moradias,
}
pub const TIPOS: [Variante; 4] = [
    Variante::Pontes,
    Variante::Estabulos,
    Variante::Tesouro,
    Variante::Moradias,
];
pub fn centro(seed: u64, t: Variante) -> IVec3 {
    let h = hash_region(seed, (t as i32, 0), 0xb457);
    let q = (seed as u8).wrapping_add(t as u8);
    let eixo =
        |s: u32, b: u8| (if q & b == 0 { 1 } else { -1 }) * (232 + 16 * ((h >> s) % 12) as i32);
    IVec3::new(eixo(0, 1), 132 + ((h >> 20) % 7) as i32, eixo(8, 2))
}
pub fn gerar(seed: u64, ch: &mut Chunk) {
    let (ox, oz) = ch.pos.origin();
    for t in TIPOS {
        let c = centro(seed, t);
        if (ox + 8 - c.x).abs() > 40 || (oz + 8 - c.z).abs() > 40 {
            continue;
        }
        for z in 0..16 {
            for x in 0..16 {
                let (a, b) = (ox + x - c.x, oz + z - c.z);
                let (u, v) = (a.abs(), b.abs());
                let r = u.max(v);
                if r > 31 {
                    continue;
                }
                let h = hash_region(seed, (a, b), 0x91);
                let piso = if h % 19 == 0 {
                    DOURADO
                } else if h % 7 == 0 {
                    RACHADO
                } else {
                    TIJOLO
                };
                let sala = (u - 16).abs().max((v - 14).abs());
                let canal = (a - 12).abs() <= 4 && (b - 21).abs() <= 6;
                let fosso = canal
                    || match t {
                        Variante::Pontes => u > 3 && v > 3 && r < 26,
                        Variante::Tesouro => (7..=11).contains(&r) && u > 2 && v > 2,
                        _ => false,
                    };
                for y in -5..=16 {
                    let mut id = match y {
                        -5 => BASALTO,
                        -4..=0 if fosso => LAVA,
                        -4..=-1 => BASALTO,
                        0 if r % 8 == 0 => POLIDO,
                        0 => piso,
                        16 if r < 29 => TIJOLO,
                        _ => AIR,
                    };
                    if y > 0 {
                        if r >= 29 && y <= 12 && u.min(v) > 3 {
                            id = if y == 12 { POLIDO } else { piso }
                        }
                        if u % 12 == 6 && v % 12 == 6 && !fosso {
                            id = BASALTO
                        }
                        if r == 26 && y == 7 {
                            id = POLIDO
                        }
                        if u == 5 && v % 12 == 0 && y >= 6 && y < 16 {
                            id = if y == 6 { LANTERNA } else { CHAIN_Y }
                        }
                        match t {
                            Variante::Pontes
                                if (u == 4 && v > 4 || v == 4 && u > 4) && y == 1 && r < 25 =>
                            {
                                id = POLIDO
                            }
                            Variante::Estabulos if !canal && sala == 7 && y <= 2 && v != 14 => {
                                id = POLIDO
                            }
                            Variante::Moradias
                                if !canal
                                    && sala <= 6
                                    && (y == 6 || sala == 6 && y < 6 && (v != 14 || y > 3)) =>
                            {
                                id = if y == 6 { POLIDO } else { piso }
                            }
                            Variante::Tesouro if u <= 2 && v <= 2 && y <= 3 - u.max(v) => {
                                id = GOLD_BLOCK
                            }
                            _ => {}
                        }
                        if t == Variante::Tesouro && a == 0 && b == 5 && y == 1 {
                            id = GERADOR
                        }
                        if y == 1 {
                            if u == 4 && b == 0 {
                                id = CHEST
                            }
                            if u == 4 && b == 2 {
                                id = GOLD_BLOCK
                            }
                            if a == -11 && b == 21 {
                                id = FOGO
                            }
                        }
                    }
                    ch.set(x, c.y + y, z, id);
                }
            }
        }
    }
}
pub fn meio(p: IVec3) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5)
}
pub fn baus(
    w: &World,
    t: Variante,
    estado: &mut StructureState,
    caixas: &mut HashMap<IVec3, ChestState>,
    itens: &ItemRegistry,
) -> Vec<IVec3> {
    let c = centro(w.seed, t);
    let mut novos = vec![];
    for x in [-4, 4] {
        let p = c + IVec3::new(x, 1, 0);
        if !w.is_resident(p) || !is_chest(w.get_block(p)) || !estado.delivered.insert(p) {
            continue;
        }
        let h = hash_region(w.seed, (p.x, p.z), 90);
        let caixa = caixas.entry(p).or_default();
        for (id, n) in [
            (ITEM_GOLD_INGOT, 5 + (h % 9) as u8),
            (ITEM_DIAMOND, 2 + (h % 4) as u8),
            (
                if x < 0 {
                    ITEM_DIAMOND_SWORD
                } else {
                    ITEM_ENCHANTED_GOLDEN_APPLE
                },
                1,
            ),
            (VARA, 1),
            (ITEM_SADDLE, 1),
            (BOTAS, 1),
        ] {
            caixa.add(ItemStack::new(itens, id, n), itens);
        }
        novos.push(p);
    }
    novos
}

/// Nomes relativos no pacote local. Nenhuma imagem acompanha o perfil.
pub const CAMINHOS: [&str; 13] = [
    "block/tijolo_negro",
    "block/tijolo_rachado",
    "block/tijolo_polido",
    "block/pedra_dourada",
    "block/basalto_polido",
    "block/lanterna_almas",
    "block/gerador_magma",
    "block/obsidiana_chorosa",
    "block/fogo_almas",
    "item/vara_fungo",
    "item/machado_ouro",
    "item/botas_ouro",
    "item/flecha_espectral",
];
