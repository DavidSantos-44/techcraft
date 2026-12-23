//! Fogueira comum, quatro preparos independentes, sem combustível.
use std::collections::BTreeMap;

use crate::{
    block::{BlockId, CAMPFIRE_LIT, CAMPFIRE_UNLIT},
    chunk::WORLD_HEIGHT,
    item::{Inventory, ItemId, ItemRegistry, ItemStack},
    math::IVec3,
    survival::GameMode,
    world::World,
};

/// Altura da colisão compartilhada com as consultas de contato.
pub const CONTACT_TOP: f32 = 7.0 / 16.0;

/// Contato dos pés com a fogueira acesa. A física para na face
/// superior da caixa, por isso aceita uma folga submilimétrica.
/// Contém no máximo quatro colunas com o AABB normal do jogador.
pub fn touches_lit_top(world: &World, body: crate::math::Aabb) -> bool {
    touches_lit_top_with(body, |pos| world.get_block(pos))
}

fn touches_lit_top_with(body: crate::math::Aabb, block_at: impl Fn(IVec3) -> BlockId) -> bool {
    const EPS: f32 = 0.001;
    let y = body.min.y.floor();
    if (body.min.y - y - CONTACT_TOP).abs() > EPS {
        return false;
    }
    let x0 = (body.min.x + EPS).floor() as i32;
    let x1 = (body.max.x - EPS).floor() as i32;
    let z0 = (body.min.z + EPS).floor() as i32;
    let z1 = (body.max.z - EPS).floor() as i32;
    for z in z0..=z1 { for x in x0..=x1 {
        if block_at(IVec3::new(x, y as i32, z)) == CAMPFIRE_LIT {
            return true;
        }
    } }
    false
}

pub const SLOTS: usize = 4;
pub const MAX_FIRES: usize = 128;
pub const COOK_TICKS: u16 = 600;
pub const MAX_RECIPE_TICKS: u16 = 12_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CookRecipe {
    pub output: ItemId,
    pub ticks: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoodSlot {
    pub input: ItemStack,
    pub recipe: CookRecipe,
    pub elapsed: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampfireRecord {
    pub pos: IVec3,
    pub slots: [Option<FoodSlot>; SLOTS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CookedFood {
    pub pos: IVec3,
    pub slot: usize,
    pub stack: ItemStack,
}

pub const fn is_campfire(block: BlockId) -> bool {
    matches!(block.0, 301 | 302)
}

/// Fogueira sempre equivale a um bloco aceso/apagado, sem propagar fogo.
pub fn set_lit(world: &mut World, pos: IVec3, on: bool) -> bool {
    let old = world.get_block(pos);
    let next = if on { CAMPFIRE_LIT } else { CAMPFIRE_UNLIT };
    if !world.is_resident(pos) || !is_campfire(old) || old == next {
        return false;
    }
    world.set_block(pos, next);
    true
}

pub fn own_recipe(input: ItemId) -> Option<CookRecipe> {
    use crate::item::{
        ITEM_POTATO, ITEM_RAW_BEEF, ITEM_RAW_CHICKEN, ITEM_RAW_MUTTON, ITEM_RAW_PORK,
        ITEM_RAW_RABBIT, ITEM_COD, ITEM_SALMON,
    };
    if !matches!(
        input,
        ITEM_POTATO
            | ITEM_RAW_BEEF
            | ITEM_RAW_CHICKEN
            | ITEM_RAW_MUTTON
            | ITEM_RAW_PORK
            | ITEM_RAW_RABBIT
            | ITEM_COD
            | ITEM_SALMON
    ) {
        return None;
    }
    Some(CookRecipe {
        output: crate::furnace::own_smelt_recipe(input)?.output,
        ticks: COOK_TICKS,
    })
}

pub(crate) fn recipe_valid(input: ItemId, recipe: CookRecipe, registry: &ItemRegistry) -> bool {
    #[cfg(all(feature="experimental-kelp-core",not(feature="render")))]
    if input==crate::item::ITEM_KELP || recipe.output==crate::item::ITEM_DRIED_KELP {
        return registry.get(input).is_some() && registry.get(recipe.output).is_some()
            && crate::kelp_core::valid_cooking(crate::kelp_core::Machine::Campfire,input,recipe.output,1,f64::from(recipe.ticks),None);
    }
    input != recipe.output
        && (1..=MAX_RECIPE_TICKS).contains(&recipe.ticks)
        && registry.get(input).is_some_and(|d| d.food.is_some())
        && registry
            .get(recipe.output)
            .is_some_and(|d| d.food.is_some())
        && registry.food_remainder(input).is_none()
        && registry.food_remainder(recipe.output).is_none()
}

pub fn recipe_for(input: ItemId, registry: &ItemRegistry) -> Option<CookRecipe> {
    let recipe = crate::vanilla_data::global()
        .and_then(|data| data.campfire_recipe(input))
        .filter(|recipe| recipe_valid(input, *recipe, registry))
        .or_else(|| own_recipe(input))?;
    recipe_valid(input, recipe, registry).then_some(recipe)
}

pub fn validate_records(rows: &[CampfireRecord], registry: &ItemRegistry) -> bool {
    rows.len() <= MAX_FIRES
        && rows.iter().enumerate().all(|(i, row)| {
            let p = row.pos;
            (-30_000_000..=30_000_000).contains(&p.x)
                && (-30_000_000..=30_000_000).contains(&p.z)
                && (0..WORLD_HEIGHT).contains(&p.y)
                && !rows[..i].iter().any(|other| other.pos == p)
                && row.slots.iter().any(Option::is_some)
                && row.slots.iter().flatten().all(|slot| {
                    slot.input.count == 1
                        && crate::item::persistable_stack(slot.input, registry)
                        && slot.elapsed < slot.recipe.ticks
                        && recipe_valid(slot.input.item, slot.recipe, registry)
                })
        })
}

fn key(p: IVec3) -> (i32, i32, i32) {
    (p.x, p.y, p.z)
}
fn pos((x, y, z): (i32, i32, i32)) -> IVec3 {
    IVec3::new(x, y, z)
}

#[derive(Default, Debug)]
pub struct Campfires {
    active: BTreeMap<(i32, i32, i32), [Option<FoodSlot>; SLOTS]>,
    elapsed_ticks: f64,
}

impl Campfires {
    pub fn slots_at(&self, pos: IVec3) -> Option<&[Option<FoodSlot>; SLOTS]> {
        self.active.get(&key(pos))
    }

    pub fn records(&self) -> impl ExactSizeIterator<Item = CampfireRecord> + '_ {
        self.active.iter().map(|(&at, &slots)| CampfireRecord {
            pos: pos(at),
            slots,
        })
    }

    pub fn restore(&mut self, rows: &[CampfireRecord], registry: &ItemRegistry) -> bool {
        if !validate_records(rows, registry) {
            return false;
        }
        self.active = rows.iter().map(|row| (key(row.pos), row.slots)).collect();
        self.elapsed_ticks = 0.;
        true
    }

    /// Coloca uma unidade da mão principal; erros não consomem nada.
    pub fn insert(
        &mut self,
        world: &World,
        pos: IVec3,
        inventory: &mut Inventory,
        mode: GameMode,
        registry: &ItemRegistry,
    ) -> Option<usize> {
        if !world.is_resident(pos) || world.get_block(pos) != CAMPFIRE_LIT {
            return None;
        }
        let held = inventory.slots.get(inventory.selected).copied().flatten()?;
        if !crate::item::persistable_stack(held, registry) {
            return None;
        }
        let recipe = recipe_for(held.item, registry)?;
        let at = key(pos);
        if !self.active.contains_key(&at) && self.active.len() >= MAX_FIRES {
            return None;
        }
        let slot = self
            .active
            .get(&at)
            .map_or(Some(0), |slots| slots.iter().position(Option::is_none))?;
        if !mode.is_creative() && !inventory.consume_from(inventory.selected, 1) {
            return None;
        }
        self.active.entry(at).or_insert([None; SLOTS])[slot] = Some(FoodSlot {
            input: ItemStack { count: 1, ..held },
            recipe,
            elapsed: 0,
        });
        Some(slot)
    }

    /// Quebra/retirada da fogueira: nunca deixa cópia do alimento cru.
    pub fn take_contents(&mut self, pos: IVec3) -> Vec<ItemStack> {
        self.active
            .remove(&key(pos))
            .into_iter()
            .flatten()
            .flatten()
            .map(|slot| slot.input)
            .collect()
    }

    /// 20 Hz, até 128×4 slots por passo. Sem ocupação retorna sem
    /// consultar mundo; descarregamento congela preparo e preserva item.
    pub fn tick(&mut self, world: &World, dt: f32, registry: &ItemRegistry) -> Vec<CookedFood> {
        if self.active.is_empty() {
            self.elapsed_ticks = 0.;
            return Vec::new();
        }
        if !dt.is_finite() || dt <= 0. {
            return Vec::new();
        }
        self.elapsed_ticks += f64::from(dt.min(0.1)) * 20.;
        let ticks = (self.elapsed_ticks + 1e-6).floor() as u16;
        if ticks == 0 {
            return Vec::new();
        }
        self.elapsed_ticks = (self.elapsed_ticks - f64::from(ticks)).max(0.);
        let mut drops = Vec::new();
        self.active.retain(|&at, slots| {
            let pos = pos(at);
            if !world.is_resident(pos) {
                return true;
            }
            let block = world.get_block(pos);
            for (index, slot) in slots.iter_mut().enumerate() {
                let Some(progress) = slot else {
                    continue;
                };
                if block == CAMPFIRE_UNLIT {
                    progress.elapsed = progress.elapsed.saturating_sub(ticks.saturating_mul(2));
                } else if block == CAMPFIRE_LIT {
                    progress.elapsed += ticks;
                    if progress.elapsed >= progress.recipe.ticks {
                        drops.push(CookedFood {
                            pos,
                            slot: index,
                            stack: ItemStack::new(registry, progress.recipe.output, 1),
                        });
                        *slot = None;
                    }
                } else {
                    // Rede de segurança: se outra edição destruiu o
                    // bloco, devolve cru em vez de evaporar conteúdo.
                    drops.push(CookedFood {
                        pos,
                        slot: index,
                        stack: progress.input,
                    });
                    *slot = None;
                }
            }
            slots.iter().any(Option::is_some)
        });
        drops
    }
}


#[cfg(test)]
mod contact_tests {
    use super::*;
    use crate::math::{Aabb, Vec3};
    use std::cell::Cell;

    #[test]
    fn contato_de_topo_nao_consulta_piso_inteiro_nem_pe_dentro_do_bloco() {
        let sample = |y| Aabb {
            min: Vec3::new(-0.3,y,-0.3),
            max: Vec3::new(0.3,y+1.8,0.3),
        };
        for y in [90.0, 90.2, 90.7, -1.0, 0.0] {
            assert!(!touches_lit_top_with(sample(y), |_| panic!("pé fora da face consultou bloco em y={y}")));
        }
        let reads = Cell::new(0);
        assert!(!touches_lit_top_with(sample(90.0 + CONTACT_TOP), |_| {
            reads.set(reads.get()+1);
            CAMPFIRE_UNLIT
        }));
        assert_eq!(reads.get(), 4);
        assert!(touches_lit_top_with(sample(90.0 + CONTACT_TOP), |_| CAMPFIRE_LIT));
    }
}
