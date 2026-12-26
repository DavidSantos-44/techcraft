//! Um centro por distrito de 40×40 chunks. Cada trabalhador escreve somente
//! a interseção do plano com seu chunk, sem consultar vizinhos residentes.
use super::*;
use crate::{
    block::{AIR, CHEST, DEEPSLATE, OBSIDIAN, STONE_BRICKS, WOOL},
    chunk::Chunk,
    structures::hash_region,
};

pub fn centro(seed: u64, rx: i32, rz: i32) -> IVec3 {
    let h = hash_region(seed, (rx, rz), 0xa19e_28c4);
    IVec3::new(
        rx * 640 + 104 + 16 * (h % 27) as i32,
        22 + ((h >> 16) % 12) as i32,
        rz * 640 + 104 + 16 * ((h >> 8) % 27) as i32,
    )
}
pub fn distrito(seed: u64, x: i32, z: i32) -> IVec3 {
    centro(seed, x.div_euclid(640), z.div_euclid(640))
}
pub fn trevas_profundas(seed: u64, p: IVec3) -> bool {
    if !(18..=55).contains(&p.y) {
        return false;
    }
    let c = distrito(seed, p.x, p.z);
    let (a, b) = ((p.x - c.x).abs(), (p.z - c.z).abs());
    (a.max(b) <= 40 && (c.y..=c.y + 20).contains(&p.y))
        || (a.max(b) <= 72 && caverna(a, b).is_some_and(|h| (c.y..=c.y + h).contains(&p.y)))
}
// Quatro galerias e bolsões elípticos ligados à cidade. A mesma função
// define o teto na geração e a fronteira do ambiente em tempo de jogo.
fn caverna(a: i32, b: i32) -> Option<i32> {
    let (r, d) = (a.max(b), a.min(b));
    if !(35..=72).contains(&r) || d > 14 {
        return None;
    }
    let corte = 196 - (r - 56).pow(2) - d * d;
    if corte > 0 {
        Some(5 + corte / 28)
    } else if d <= 3 && r <= 70 {
        Some(5)
    } else {
        None
    }
}
pub fn baus(c: IVec3) -> [IVec3; 4] {
    [(-21, -21), (21, -21), (-21, 21), (21, 21)].map(|(x, z)| c + IVec3::new(x, 1, z))
}
pub fn gerar(seed: u64, chunk: &mut Chunk) {
    let (ox, oz) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let c = distrito(seed, ox, oz);
    if (ox + 8 - c.x).abs() > 80 || (oz + 8 - c.z).abs() > 80 {
        return;
    }
    let plano = hash_region(seed, (c.x, c.z), 0xc17a);
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (ox + lx - c.x, oz + lz - c.z);
            let (a, b) = (x.abs(), z.abs());
            let r = a.max(b);
            let galeria = caverna(a, b);
            if r > 42 && galeria.is_none() {
                continue;
            }
            let h = hash_region(plano, (x, z), 47);
            if let Some(teto) = galeria {
                chunk.cidade_qa=true;
                for y in -1..=teto {
                    let id = if y < 0 || y == teto {
                        DEEPSLATE
                    } else if y == 0 {
                        if h % 3 == 0 {
                            VEIA
                        } else {
                            DEEPSLATE
                        }
                    } else if y == 1 && a.min(b) > 3 && h % 31 == 0 {
                        CATALISADOR
                    } else if y == 1 && a.min(b) > 3 && h % 19 == 0 {
                        SENSOR
                    } else if y >= teto - 2 && h % 4 == 0 {
                        VEIA
                    } else {
                        AIR
                    };
                    chunk.set(lx, c.y + y, lz, id);
                }
                if r > 38 {
                    continue;
                }
            }
            let borda = 39 + (h % 4) as i32;
            if r > borda {
                continue;
            }
            chunk.cidade_qa=true;
            let altura = if r <= 30 {
                19
            } else {
                (19 - (r - 30)).max(6) + (h % 3) as i32
            };
            let torre = (a - 21).abs().max((b - 21).abs());
            let teto = 10
                + ((plano >> (if x < 0 { 4 } else { 0 } + if z < 0 { 8 } else { 0 })) & 3) as i32;
            let caminho = a <= 2 || b <= 2 || (r - 21).abs() <= 1;
            for y in -1..=altura {
                let mut id = if y < 0 || y == altura || r == borda {
                    if y > 0 && y < altura && h % 5 == 0 && y < 5 {
                        VEIA
                    } else {
                        DEEPSLATE
                    }
                } else if y == 0 {
                    if (a == 1 && b < 38) || (b == 1 && a < 38) {
                        WOOL
                    } else if caminho || r < 12 {
                        STONE_BRICKS
                    } else if h % 4 == 0 {
                        VEIA
                    } else {
                        DEEPSLATE
                    }
                } else {
                    AIR
                };
                if y > 0 && r < borda && y < altura {
                    // Monumento em três arcos escalonados e passagens suspensas.
                    if b <= 1
                        && a <= 8
                        && (a == 8 && y <= 10
                            || y == 11 && a >= 5
                            || a == 5 && (11..=14).contains(&y)
                            || y == 15 && a <= 5)
                    {
                        id = OBSIDIAN
                    }
                    if b == 1 && a == 8 && y % 3 == 0 && y <= 9 {
                        id = VELA
                    }
                    if torre <= 4 {
                        if torre == 4 && y <= teto && a != 21 && b != 21 || y == teto && torre < 4 {
                            id = STONE_BRICKS
                        }
                        if y == teto + 1 && torre == 3 && h % 3 == 0 {
                            id = VELA
                        }
                        if torre == 0 && y == 1 {
                            id = CHEST
                        }
                        if torre == 2 && a == 21 && y == 1 {
                            id = SENSOR
                        }
                        if torre == 2 && b == 21 && y == 1 {
                            id = GRITADOR
                        }
                    }
                    if ((a - 21).abs() <= 1 && b < 17 || (b - 21).abs() <= 1 && a < 17) && y == 6 {
                        id = STONE_BRICKS
                    }
                    if ((a == 20 || a == 22) && b % 8 == 0 && b < 17
                        || (b == 20 || b == 22) && a % 8 == 0 && a < 17)
                        && y < 6
                    {
                        id = DEEPSLATE
                    }
                    if y == 1 {
                        if (a == 3 && matches!(b, 9 | 30)) || (b == 3 && matches!(a, 9 | 30)) {
                            id = if x + z > 0 { SENSOR } else { GRITADOR }
                        }
                        if a == 3 && b == 30 {
                            id = if x > 0 { SENSOR } else { GRITADOR }
                        }
                        if a == 3 && b == 9 {
                            id = if x > 0 { GRITADOR } else { SENSOR }
                        }
                        if a == 6 && matches!(b, 9 | 30) {
                            id = CATALISADOR
                        }
                        if a == 4 && b % 6 == 0 && b <= 36 || b == 4 && a % 6 == 0 && a <= 36 {
                            id = VELA
                        }
                        if !caminho && r > 27 && a > 7 && b > 7 && h % 31 == 0 {
                            id = SENSOR
                        }
                    }
                    if r > 30 && !caminho && h % 9 == 0 && y >= altura - ((h >> 8) % 5) as i32 {
                        id = VEIA
                    }
                }
                chunk.set(lx, c.y + y, lz, id);
                // Só metadado; a planta/IDs e todos os voxels continuam
                // exatamente como estavam. Recolocar um bloco no mundo
                // não percorre este caminho de geração.
                if id==GRITADOR {chunk.marcar_gritador_natural(lx,c.y+y,lz);}
            }
        }
    }
}
/// Saque do baú da torre: botas com Passo velado e fragmento de
/// disco garantidos (como antes) + 4 rolagens de tabela ponderada
/// determinística por (seed, posição) no espírito da clássica:
/// diamante/maçã/cenoura douradas comuns, enxada/calça de diamante
/// incomuns, moldes silêncio/corado e maçã encantada raros. Sem
/// bússola de recuperação: o item não existe no registro (pendência
/// registrada, não falsificada com outro item).
pub fn saque(seed: u64, pos: IVec3, items: &ItemRegistry) -> Vec<ItemStack> {
    let h = hash_region(seed, (pos.x, pos.z), 0xf871);
    // Prefer a wholly converted local Java table. If unsupported entries
    // prevent it, retain the earlier base loot and only use the locally
    // verified marginal echo count, never substitute a disc fragment.
    #[cfg(feature="qa-recovery-native-items")]
    let local=crate::vanilla_data::global().filter(|_|crate::recovery_native::enabled());
    #[cfg(feature="qa-recovery-native-items")]
    if let Some(rolled)=local.and_then(|data|data.chest_loot_roll(crate::vanilla_loot::ChestLootKind::AncientCity,h^pos.y as u64,items)){return rolled;}
    let mut botas = ItemStack::new(items, ITEM_IRON_BOOTS, 1);
    botas
        .enchants
        .set(crate::enchant::Enchantment::PassoVelado, 1 + (h % 3) as u8);
    let mut saque = vec![
        botas,
        ItemStack::new(items, FRAGMENTO, 1 + ((h >> 8) % 3) as u8),
    ];
    const TABELA: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_DIAMOND, 20, 2, 5),
        (ITEM_GOLDEN_APPLE, 16, 1, 2),
        (ITEM_GOLDEN_CARROT, 14, 2, 4),
        (FRAGMENTO, 10, 1, 2),
        (ITEM_DIAMOND_HOE, 8, 1, 1),
        (ITEM_DIAMOND_LEGGINGS, 6, 1, 1),
        (ITEM_TRIM_WARD, 5, 1, 1),
        (ITEM_TRIM_SILENCE, 3, 1, 1),
        (ITEM_ENCHANTED_GOLDEN_APPLE, 2, 1, 1),
    ];
    let total: u64 = TABELA.iter().map(|t| t.1).sum();
    let mut estado = h;
    let mut proximo = move || {
        estado = estado.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = estado;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    for _ in 0..4 {
        let mut r = proximo() % total;
        let (item, _, min, max) = TABELA
            .iter()
            .find(|t| {
                if r < t.1 {
                    true
                } else {
                    r -= t.1;
                    false
                }
            })
            .copied()
            .unwrap();
        let n = min + (proximo() % u64::from(max - min + 1)) as u8;
        if let Some(e) = saque.iter_mut().find(|e| e.item == item) {
            e.count = e.count.saturating_add(n);
        } else {
            saque.push(ItemStack::new(items, item, n));
        }
    }
    #[cfg(feature="qa-recovery-native-items")]
    if let Some(cat)=local.and_then(|d|d.native_echo_catalog.as_ref()){
        let count=cat.count(hash_region(seed,(pos.x,pos.z),0x4543484f^pos.y as u64));
        crate::recovery_native::append_echo_if_fits(&mut saque,count,items);
    }
    saque
}
