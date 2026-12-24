//! Bétula mínima (frente abelha/mel): tronco, folhas, tábuas e
//! muda. Não existia espécie nenhuma de bétula; sem ela o ninho
//! natural só nasceria em carvalho. Família de madeira completa
//! (escada, laje, cerca, porta, tronco descascado) fica fora —
//! ids reservados da frente são 3000..=3099, usamos 3000..=3003
//! em blocos e itens. Tiles placeholders 1246..=1250 no fim do
//! atlas; o pacote externo do David sobrescreve em runtime
//! (texpack) e o fallback procedural abaixo é desenho próprio.
use crate::{block::BlockId, item::ItemId};

pub const LOG: BlockId = BlockId(3000);
pub const LEAVES: BlockId = BlockId(3001);
pub const PLANKS: BlockId = BlockId(3002);
pub const SAPLING: BlockId = BlockId(3003);
pub const LAST: BlockId = SAPLING;

pub const ITEM_LOG: ItemId = ItemId(3000);
pub const ITEM_LEAVES: ItemId = ItemId(3001);
pub const ITEM_PLANKS: ItemId = ItemId(3002);
pub const ITEM_SAPLING: ItemId = ItemId(3003);
pub const ITEM_LAST: ItemId = ITEM_SAPLING;

/// Claim do envelope v120: bloco ou item novo da frente.
pub fn is_new_block(id: BlockId) -> bool {
    (LOG.0..=LAST.0).contains(&id.0)
}
pub fn is_new_item(id: ItemId) -> bool {
    (ITEM_LOG.0..=ITEM_LAST.0).contains(&id.0)
}

/// Fallback procedural 32×32 dos tiles 1246..=1250: casca clara
/// com riscos escuros horizontais, topo em anéis pálidos, folhas
/// claras, tábuas claras e muda em cruz (alpha fora do desenho).
pub fn pixel(t: u16, x: i32, y: i32) -> [u8; 4] {
    use crate::texture as tex;
    let hash = |salt: u64| -> f32 {
        let mut h = (t as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (x as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ (y as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
            ^ salt.wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((h ^ (h >> 31)) % 10_000) as f32 / 10_000.0
    };
    let grain = |base: [f32; 3], salt: u64| -> [u8; 4] {
        let f = 0.88 + hash(salt) * 0.24;
        [
            (base[0] * f * 255.0).min(255.0) as u8,
            (base[1] * f * 255.0).min(255.0) as u8,
            (base[2] * f * 255.0).min(255.0) as u8,
            255,
        ]
    };
    match t {
        tex::TILE_BETULA_LOG_SIDE => {
            // Casca branca com traços escuros curtos e horizontais.
            let dash = hash(7) > 0.93 || (y % 7 == 3 && hash(8) > 0.82);
            if dash {
                grain([0.23, 0.20, 0.17], 9)
            } else {
                grain([0.86, 0.83, 0.76], 10)
            }
        }
        tex::TILE_BETULA_LOG_TOP => {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let ring = ((dx * dx + dy * dy).sqrt() as i32) % 3 == 0;
            if dx.abs() > 14.0 || dy.abs() > 14.0 {
                grain([0.86, 0.83, 0.76], 11)
            } else if ring {
                grain([0.76, 0.68, 0.50], 12)
            } else {
                grain([0.85, 0.78, 0.60], 13)
            }
        }
        tex::TILE_BETULA_LEAVES => {
            if hash(14) > 0.90 {
                grain([0.20, 0.38, 0.16], 15)
            } else {
                grain([0.38, 0.58, 0.26], 16)
            }
        }
        tex::TILE_BETULA_PLANKS => {
            if y % 8 == 7 {
                grain([0.62, 0.54, 0.38], 17)
            } else {
                grain([0.80, 0.72, 0.52], 18)
            }
        }
        _ => {
            // Muda: caule claro e copa pequena, resto transparente.
            let stem = (14..=17).contains(&x) && y >= 16;
            let crown = (6..=25).contains(&x) && (2..=17).contains(&y)
                && (x - 15).abs() + (y - 9).abs() <= 11 && hash(19) > 0.18;
            if stem {
                grain([0.84, 0.81, 0.74], 20)
            } else if crown {
                grain([0.42, 0.62, 0.28], 21)
            } else {
                [0, 0, 0, 0]
            }
        }
    }
}
