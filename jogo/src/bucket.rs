//! Transações dos recipientes em mundo voxel; a casca decide a mira
//! no caldeirão, áudio, malhas, fila de fluido e drops de overflow.

use crate::{
    audio::Sound,
    block::{cauldron_block, cauldron_level, fluid_info, FluidKind},
    fluid::{fill_bucket, pour_bucket, PourOutcome},
    item::{Inventory, ItemId, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_GLASS_BOTTLE,
           ITEM_LAVA_BUCKET, ITEM_WATER_BOTTLE, ITEM_WATER_BUCKET},
    math::{IVec3, Vec3},
    raycast::raycast_fluid_source,
    survival::GameMode,
    world::World,
};

pub const SOURCE_REACH: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidSource {
    pub pos: IVec3,
    pub kind: FluidKind,
}

pub fn source_in_sight(world: &World, eye: Vec3, dir: Vec3) -> Option<FluidSource> {
    if ![eye.x, eye.y, eye.z, dir.x, dir.y, dir.z].iter().all(|v| v.is_finite()) {
        return None;
    }
    let hit = raycast_fluid_source(world, eye, dir, SOURCE_REACH)?;
    let (kind, _, _) = fluid_info(hit.id)?;
    Some(FluidSource { pos: hit.block, kind })
}

pub fn can_fill_water_bottle(world: &World, pos: IVec3) -> bool {
    let id = world.get_block(pos);
    cauldron_level(id).is_some_and(|n| n > 0)
        || fluid_info(id) == Some((FluidKind::Water, 0, false))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketAction {
    Collect(IVec3),
    Pour(IVec3),
    FillBottle(IVec3),
    PourBottle(IVec3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BucketUse {
    pub changed: Option<IVec3>,
    pub evaporated: bool,
    /// Evento posicional único, produzido só após transação aceita.
    pub sound: Option<(Sound, IVec3)>,
    /// No Survival, o recipiente resultante que não coube. A casca
    /// inclui um único drop (persistência DRP1 normal).
    pub overflow: Option<ItemStack>,
}

pub fn use_selected(
    world: &mut World, inventory: &mut Inventory, registry: &ItemRegistry,
    mode: GameMode, action: BucketAction,
) -> Option<BucketUse> {
    let slot = inventory.selected;
    let held = inventory.slots.get(slot).copied().flatten()?;
    let def = registry.get(held.item)?;
    if held.count == 0 || held.count > def.max_stack {
        return None;
    }
    let mut changed = None;
    let mut evaporated = false;
    let mut sound = None;
    let result: ItemId = match action {
        BucketAction::Collect(pos) if held.item == ITEM_BUCKET => {
            let item = fill_bucket(world, pos)?;
            changed = Some(pos);
            let kind = if item == ITEM_LAVA_BUCKET { FluidKind::Lava } else { FluidKind::Water };
            sound = Some((Sound::BucketFill(kind), pos));
            item
        }
        BucketAction::Pour(pos) if matches!(held.item, ITEM_WATER_BUCKET | ITEM_LAVA_BUCKET) => {
            match pour_bucket(world, pos, held.item)? {
                PourOutcome::Placed => {
                    changed = Some(pos);
                    let kind = if held.item == ITEM_LAVA_BUCKET { FluidKind::Lava } else { FluidKind::Water };
                    sound = Some((Sound::BucketEmpty(kind), pos));
                }
                PourOutcome::Evaporated => {
                    evaporated = true;
                    sound = Some((Sound::WaterEvaporate, pos));
                }
            }
            ITEM_BUCKET
        }
        BucketAction::FillBottle(pos) if held.item == ITEM_GLASS_BOTTLE => {
            if !can_fill_water_bottle(world, pos) {
                return None;
            }
            if mode.is_creative() {
                let filled = ItemStack::new(registry, ITEM_WATER_BOTTLE, 1);
                // Rejeite antes de baixar a água do caldeirão. O
                // catálogo não ganha lixo repetido nem drop grátis.
                if inventory.slots.iter().flatten().any(|s| s == &filled)
                    || inventory.room_for(&filled, registry) == 0
                {
                    return None;
                }
            }
            if let Some(level) = cauldron_level(world.get_block(pos)) {
                let next = cauldron_block(level.checked_sub(1)?)?;
                world.set_block(pos, next);
                changed = Some(pos);
            }
            ITEM_WATER_BOTTLE
        }
        BucketAction::PourBottle(pos) if held.item == ITEM_WATER_BOTTLE => {
            let level = cauldron_level(world.get_block(pos))?;
            let next = cauldron_block(level + 1)?;
            world.set_block(pos, next);
            changed = Some(pos);
            ITEM_GLASS_BOTTLE
        }
        _ => return None,
    };
    let output = ItemStack::new(registry, result, 1);
    let overflow = if mode.is_creative() {
        if result == ITEM_WATER_BOTTLE {
            debug_assert!(inventory.room_for(&output, registry) > 0);
            inventory.add(output, registry)
        } else {
            None // não altera o recipiente selecionado no Criativo
        }
    } else if held.count == 1 {
        inventory.slots[slot] = Some(output);
        None
    } else {
        let consumed = inventory.consume_from(slot, 1);
        debug_assert!(consumed, "validado no começo da transação");
        inventory.add(output, registry)
    };
    Some(BucketUse { changed, evaporated, sound, overflow })
}
