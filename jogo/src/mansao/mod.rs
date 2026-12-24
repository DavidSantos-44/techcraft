//! Distrito da mata. Todo o terreno é produzido antes da iluminação inicial.
use crate::{
    biome::{biome_from, climate_at_height, Biome},
    block::*,
    chunk::Chunk,
    generation::{terrain_height, SEA_LEVEL},
    item::*,
    math::{IVec3, Vec3},
    storage::ChestState,
    structures::{hash_region, StructureState},
    world::World,
};
use std::collections::HashMap;
mod cerco;
pub use cerco::*;
pub const SINO: BlockId = BlockId(1250);
pub const TOTEM: ItemId = ItemId(1251);
pub fn tile(i: u16) -> u16 {
    crate::texture::TILE_REDSTONE_BLOCK + qa_redstone_block_enabled() as u16 + i
}
pub fn texturas(out: &mut Vec<u8>, size: u32) {
    for i in 0..2 {
        for v in 0..size {
            for u in 0..size {
                let (x, y) = (u * 16 / size, v * 16 / size);
                let a = x.min(15 - x);
                let rgba = if i == 0 {
                    if y == 1 || y == 13 || a == 1 {
                        [93, 52, 24, 255]
                    } else if a + y / 4 >= 5 && y > 2 && y < 13 {
                        [254, 191, 52, 255]
                    } else {
                        [68, 42, 32, 255]
                    }
                } else if a == 6 && y == 4 {
                    [34, 226, 148, 255]
                } else if a >= 5 && (2..7).contains(&y)
                    || a >= 6 && y >= 7
                    || a + y >= 8 && y <= 9 && y >= 7
                {
                    [246, 174 + (a * 9) as u8, 46, 255]
                } else {
                    [0; 4]
                };
                out.extend(rgba);
            }
        }
    }
}
pub fn plantacao(id: BlockId) -> bool {
    is_crop(id) || wheat_stage(id).is_some()
}
pub fn sino(c: IVec3) -> IVec3 {
    c + IVec3::new(3, 1, 3)
}
pub fn meio(p: IVec3) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5)
}
pub fn preco(n: u8, heroi: bool) -> u8 {
    if heroi {
        n.saturating_sub((n / 3).max(1)).max(1)
    } else {
        n
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plano {
    pub casa: Option<IVec3>,
    pub posto: IVec3,
    pub andares: i32,
}
use std::sync::{Arc, Mutex, OnceLock};
type Entrada = Arc<OnceLock<Plano>>;
static PLANOS: OnceLock<Mutex<HashMap<u64, Entrada>>> = OnceLock::new();

/// A simulação pode adiar a ativação até o próximo ciclo da vila.
/// Nunca aguarda a busca de terreno de um trabalhador de geração.
pub fn disponivel(seed: u64) -> Option<Plano> {
    PLANOS.get()?.try_lock().ok()?.get(&seed)?.get().copied()
}
pub fn plano(seed: u64) -> Plano {
    let entrada = {
        let mut mapa = PLANOS.get_or_init(Default::default).lock().unwrap();
        if mapa.len() >= 128 && !mapa.contains_key(&seed) {
            mapa.retain(|_, valor| valor.get().is_none());
        }
        mapa.entry(seed).or_default().clone()
    };
    *entrada.get_or_init(|| buscar(seed))
}
fn buscar(seed: u64) -> Plano {
    let vila = crate::village::village_center(seed, (0, 0));
    let mut casa = None;
    let mut posto = None;
    for i in 0..8192 {
        let h = hash_region(seed, (i, 1), 0x341);
        let (x, z) = if let (0, Some(c)) = (i, vila) {
            (c.x, c.z - 66)
        } else {
            let raio = if i < 512 { 1000 } else { 4500 };
            let largura = (raio * 2 + 1) as u64;
            (
                (h % largura) as i32 - raio,
                ((h >> 24) % largura) as i32 - raio,
            )
        };
        // Depois de escolher o posto, rejeite candidatos secos antes de
        // calcular terreno e rios. Y=200 fornece o maior valor de umidade
        // e a menor temperatura possíveis na faixa aceita.
        if posto.is_some() {
            let clima = crate::biome::climate_at_height(seed, x, z, 200);
            if clima.humidity < 0.73 || clima.weirdness >= 0.16 || clima.temperature >= 0.57 {
                continue;
            }
        }
        let y = terrain_height(seed, x, z);
        if y <= SEA_LEVEL || y > 200 || crate::generation::water_body_at(seed, x, z).is_some() {
            continue;
        }
        let c = IVec3::new(x, y, z);
        let floresta = biome_from(climate_at_height(seed, x, z, y), y) == Biome::DarkForest;
        if (!floresta || casa.is_some()) && posto.is_some() {
            continue;
        }
        if crate::village::village_near(seed, x, z) || crate::structures::structure_near(seed, x, z)
        {
            continue;
        }
        if floresta && casa.is_none() && posto.is_none_or(|p| (meio(p) - meio(c)).length() > 70.) {
            casa = Some(c)
        } else if posto.is_none() && casa.is_none_or(|p| (meio(p) - meio(c)).length() > 70.) {
            posto = Some(c)
        }
        if posto.is_some() && casa.is_some() {
            break;
        }
    }
    Plano {
        casa,
        posto: posto.unwrap_or_else(|| IVec3::new(1200, terrain_height(seed, 1200, 0), 0)),
        andares: 2 + (seed % 2) as i32,
    }
}
pub fn gerar(seed: u64, ch: &mut Chunk) {
    let plano = plano(seed);
    let (ox, oz) = ch.pos.origin();
    for c in plano.casa.into_iter().chain([plano.posto]) {
        let torre = c == plano.posto;
        if (ox + 8 - c.x).abs() > 30 || (oz + 8 - c.z).abs() > 29 {
            continue;
        }
        for x in 0..16 {
            for z in 0..16 {
                let (a, b) = (ox + x - c.x, oz + z - c.z);
                let (u, v) = (a.abs(), b.abs());
                if u > 22 || v > 21 || torre && u.max(v) > 13 {
                    continue;
                }
                let topo = if torre { 18 } else { plano.andares * 6 + 4 };
                for y in -10..=topo + 3 {
                    let mut id = if y < 0 {
                        STONE_BRICKS
                    } else if y == 0 {
                        SPRUCE_PLANKS
                    } else {
                        AIR
                    };
                    if y > 0 && torre {
                        let r = u.max(v);
                        if u == 4 && v == 4 && y <= 16 {
                            id = DARK_OAK_LOG
                        }
                        if (y == 6 || y == 12) && r <= 5 {
                            id = SPRUCE_PLANKS
                        }
                        if y == 13 && r == 5 {
                            id = OAK_FENCE
                        }
                        if r <= 6 && y == 16 + (6 - r) / 3 {
                            id = DARK_OAK_LOG
                        }
                        if a == 0 && b == 0 && y <= 13 {
                            id = DARK_OAK_LOG
                        }
                        if a == 0 && b == 1 && y <= 12 {
                            id = LADDER_SOUTH
                        }
                        if (a - 9).abs().max(v) == 2 && y <= 4 {
                            id = OAK_FENCE
                        }
                        if (a - 9).abs().max(v) <= 2 && y == 5 {
                            id = SPRUCE_PLANKS
                        }
                        if a == 2 && b == 2 && y == 13 {
                            id = CHEST
                        }
                    } else if y > 0 {
                        let teto = plano.andares * 6;
                        let h = y % 6;
                        if u <= 20 && v <= 16 && y <= teto {
                            if h == 0 {
                                id = SPRUCE_PLANKS
                            } else if u == 20 || v == 16 {
                                id = if u % 5 == 0 || v % 4 == 0 {
                                    DARK_OAK_LOG
                                } else if (2..=4).contains(&h) {
                                    GLASS
                                } else {
                                    SPRUCE_PLANKS
                                };
                                if b == 16 && u <= 2 && y <= 4 {
                                    id = AIR
                                }
                            } else if (u == 4 && v != 8 && v > 2) || (v == 2 && u > 4 && u != 12) {
                                id = if h == 4 { DARK_OAK_LOG } else { SPRUCE_PLANKS }
                            } else if u <= 1 && h == 1 && v > 9 {
                                id = AIR
                            } else if a < -4 && b < -3 && (a == -18 || b == -14) && h <= 3 {
                                id = BOOKSHELF
                            } else if a > 4
                                && b < -3
                                && (a - 12).abs() <= 3
                                && (b + 9).abs() <= 3
                                && h == 1
                            {
                                id = if (a + b) % 3 == 0 {
                                    WOOL
                                } else {
                                    CRAFTING_TABLE
                                }
                            } else if a < -4
                                && b > 3
                                && (a + 12).abs().max((b - 9).abs()) == 5
                                && u != 12
                                && h == 1
                            {
                                id = STONE_BRICKS
                            } else if a == 13 && b == 10 && h == 1 {
                                id = CHEST
                            } else if h == 5 && u % 6 == 0 && v % 6 == 0 {
                                id = GLOWSTONE
                            }
                            // Dois lances paralelos, com vão de três blocos acima dos degraus.
                            for andar in 0..plano.andares - 1 {
                                let lateral = if andar == 0 { -2 } else { 2 };
                                if (a - lateral).abs() <= 1 && (-9..=-4).contains(&b) {
                                    let degrau = andar * 6 - b - 3;
                                    if y == degrau {
                                        id = SPRUCE_PLANKS
                                    } else if y > degrau && y <= degrau + 4 {
                                        id = AIR
                                    }
                                }
                            }
                        }
                        if y == teto + 1 + (21 - u).max(0) / 6 && v <= 17 && u <= 21 {
                            id = DARK_OAK_LOG
                        }
                    }
                    ch.set(x, c.y + y, z, id);
                }
            }
        }
    }
}
pub fn tesouros(
    w: &World,
    estado: &mut StructureState,
    caixas: &mut HashMap<IVec3, ChestState>,
    reg: &ItemRegistry,
) -> Vec<IVec3> {
    let Some(plano) = disponivel(w.seed) else {
        return Vec::new();
    };
    let mut pontos = vec![plano.posto + IVec3::new(2, 13, 2)];
    if let Some(c) = plano.casa {
        for i in 0..plano.andares {
            pontos.push(c + IVec3::new(13, 1 + i * 6, 10));
        }
    }
    pontos.retain(|&p| {
        if !w.is_resident(p) || !is_chest(w.get_block(p)) || !estado.delivered.insert(p) {
            return false;
        }
        let h = hash_region(w.seed, (p.x, p.z), p.y as u64);
        for (id, n) in [
            (ITEM_EMERALD, 4 + (h % 9) as u8),
            (ITEM_DIAMOND, 1 + (h % 4) as u8),
            (ITEM_GOLDEN_APPLE, 2),
            (
                if h % 2 == 0 {
                    ITEM_DIAMOND_AXE
                } else {
                    ITEM_DIAMOND_SWORD
                },
                1,
            ),
        ] {
            caixas
                .entry(p)
                .or_default()
                .add(ItemStack::new(reg, id, n), reg);
        }
        true
    });
    pontos
}
