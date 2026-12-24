//! Defesa das mãos; sem assumir entrada, render ou dano ambiental.
use crate::{
    item::{Inventory, ItemStack, ITEM_SHIELD, SHIELD_MAX_DURABILITY},
    math::Vec3,
    survival::{GameMode, SurvivalState},
};

pub const RAISE_SECS: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldBlock {
    Miss,
    Blocked { broke: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldHand {
    Main,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandSlot {
    Main(usize),
    Off,
}

#[derive(Clone, Copy, Debug)]
struct HeldShield {
    slot: HandSlot,
    stack: ItemStack,
    elapsed: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldUse(Option<HeldShield>);

impl ShieldUse {
    pub fn begin(&mut self, inventory: &Inventory) -> bool {
        self.begin_slot(
            HandSlot::Main(inventory.selected),
            inventory.slots.get(inventory.selected).copied().flatten(),
        )
    }

    /// A casca chama Off somente se a interação na mão principal
    /// não consumiu o clique. A escolha é fixa neste uso.
    pub fn begin_in_hand(&mut self, state: &SurvivalState, hand: ShieldHand) -> bool {
        match hand {
            ShieldHand::Main => self.begin(&state.inventory),
            ShieldHand::Off => self.begin_slot(HandSlot::Off, state.offhand()),
        }
    }

    fn begin_slot(&mut self, slot: HandSlot, stack: Option<ItemStack>) -> bool {
        if self.matches_slot(slot, stack) {
            return true;
        }
        self.cancel();
        let Some(stack) = stack.filter(|&s| valid(s)) else {
            return false;
        };
        self.0 = Some(HeldShield {
            slot,
            stack,
            elapsed: 0.0,
        });
        true
    }

    fn matches_slot(&self, slot: HandSlot, stack: Option<ItemStack>) -> bool {
        self.0
            .is_some_and(|held| held.slot == slot && stack == Some(held.stack))
    }

    pub fn is_active(&self, inventory: &Inventory) -> bool {
        self.matches_slot(
            HandSlot::Main(inventory.selected),
            inventory.slots.get(inventory.selected).copied().flatten(),
        )
    }

    pub fn is_active_in_hands(&self, state: &SurvivalState) -> bool {
        match self.hand() {
            Some(ShieldHand::Off) => self.matches_slot(HandSlot::Off, state.offhand()),
            _ => self.is_active(&state.inventory),
        }
    }

    pub fn hand(&self) -> Option<ShieldHand> {
        self.0.map(|held| match held.slot {
            HandSlot::Main(_) => ShieldHand::Main,
            HandSlot::Off => ShieldHand::Off,
        })
    }

    fn raised(&self) -> bool {
        self.0.is_some_and(|held| held.elapsed + 1e-7 >= RAISE_SECS)
    }

    pub fn is_blocking(&self, inventory: &Inventory) -> bool {
        self.is_active(inventory) && self.raised()
    }

    pub fn is_blocking_in_hands(&self, state: &SurvivalState) -> bool {
        self.is_active_in_hands(state) && self.raised()
    }

    pub fn advance(&mut self, inventory: &Inventory, dt: f32) {
        self.advance_if(self.is_active(inventory), dt);
    }

    pub fn advance_hands(&mut self, state: &SurvivalState, dt: f32) {
        self.advance_if(self.is_active_in_hands(state), dt);
    }

    fn advance_if(&mut self, active: bool, dt: f32) {
        if !active {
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
        if !self.is_blocking(inventory) {
            return ShieldBlock::Miss;
        }
        let slot = &mut inventory.slots[inventory.selected];
        self.block_slot(slot, mode, look, incoming, damage)
    }

    pub fn block_hit_in_hands(
        &mut self,
        state: &mut SurvivalState,
        look: Vec3,
        incoming: Vec3,
        damage: f32,
    ) -> ShieldBlock {
        if !self.is_blocking_in_hands(state) {
            return ShieldBlock::Miss;
        }
        if self.hand() == Some(ShieldHand::Off) {
            let mode = state.mode;
            return self.block_slot(state.offhand_slot_mut(), mode, look, incoming, damage);
        }
        self.block_hit(&mut state.inventory, state.mode, look, incoming, damage)
    }

    fn block_slot(
        &mut self,
        slot: &mut Option<ItemStack>,
        mode: GameMode,
        look: Vec3,
        incoming: Vec3,
        damage: f32,
    ) -> ShieldBlock {
        if !damage.is_finite() || damage <= 0.0 || !is_frontal(look, incoming) {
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
            *slot = None;
            self.cancel();
        } else {
            held.stack.durability = Some(remaining);
            *slot = Some(held.stack);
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
