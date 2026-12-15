//! Defesa da mão principal; sem assumir entrada, render ou dano ambiental.
use crate::{
    item::{Inventory, ItemStack, ITEM_SHIELD, SHIELD_MAX_DURABILITY},
    math::Vec3,
    survival::GameMode,
};

pub const RAISE_SECS: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldBlock {
    Miss,
    Blocked { broke: bool },
}

#[derive(Clone, Copy, Debug)]
struct HeldShield {
    slot: usize,
    stack: ItemStack,
    elapsed: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldUse(Option<HeldShield>);

impl ShieldUse {
    pub fn begin(&mut self, inventory: &Inventory) -> bool {
        if self.is_active(inventory) {
            return true;
        }
        self.cancel();
        let Some(stack) = inventory.slots.get(inventory.selected).copied().flatten() else {
            return false;
        };
        if !valid(stack) {
            return false;
        }
        self.0 = Some(HeldShield {
            slot: inventory.selected,
            stack,
            elapsed: 0.0,
        });
        true
    }

    pub fn is_active(&self, inventory: &Inventory) -> bool {
        self.0.is_some_and(|held| {
            held.slot == inventory.selected
                && inventory.slots.get(held.slot) == Some(&Some(held.stack))
        })
    }

    pub fn is_blocking(&self, inventory: &Inventory) -> bool {
        self.is_active(inventory) && self.0.is_some_and(|held| held.elapsed + 1e-7 >= RAISE_SECS)
    }

    pub fn advance(&mut self, inventory: &Inventory, dt: f32) {
        if !self.is_active(inventory) {
            self.cancel();
        } else if dt.is_finite() && dt > 0.0 {
            if let Some(held) = &mut self.0 {
                held.elapsed = (held.elapsed + f64::from(dt.min(0.125))).min(RAISE_SECS);
            }
        }
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    /// Use apenas para golpes diretos/flechas. O vetor vai da vítima
    /// em direção à origem (uma flecha chega no sentido contrário).
    pub fn block_hit(
        &mut self,
        inventory: &mut Inventory,
        mode: GameMode,
        look: Vec3,
        incoming: Vec3,
        damage: f32,
    ) -> ShieldBlock {
        if !self.is_blocking(inventory)
            || !damage.is_finite()
            || damage <= 0.0
            || !is_frontal(look, incoming)
        {
            return ShieldBlock::Miss;
        }
        // Hits leves são bloqueados, mas só de 3 pontos em diante
        // desgastam. Criativo preserva estado e o escudo levantado.
        if damage < 3.0 || mode.is_creative() {
            return ShieldBlock::Blocked { broke: false };
        }
        let Some(held) = &mut self.0 else {
            return ShieldBlock::Miss;
        };
        let wear = (damage.floor() as u16).saturating_add(1);
        let remaining = held.stack.durability.unwrap_or(0).saturating_sub(wear);
        let broke = remaining == 0;
        if broke {
            inventory.slots[held.slot] = None;
            self.cancel();
        } else {
            held.stack.durability = Some(remaining);
            inventory.slots[held.slot] = Some(held.stack);
        }
        ShieldBlock::Blocked { broke }
    }
}

fn valid(stack: ItemStack) -> bool {
    stack.item == ITEM_SHIELD
        && stack.count == 1
        && stack
            .durability
            .is_some_and(|n| (1..=SHIELD_MAX_DURABILITY).contains(&n))
}

pub fn is_frontal(look: Vec3, incoming: Vec3) -> bool {
    // Produto escalar horizontal: atrás e exatamente lateral não
    // protegem. Ignora pitch; proteção não é cone vertical.
    let (lx, lz) = (f64::from(look.x), f64::from(look.z));
    let (ix, iz) = (f64::from(incoming.x), f64::from(incoming.z));
    let dot = lx * ix + lz * iz;
    let scale = (lx * lx + lz * lz).sqrt() * (ix * ix + iz * iz).sqrt();
    scale > 0.0 && dot > scale * 1e-7
}
