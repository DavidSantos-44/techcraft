//! Uso contínuo de alimento: o clique começa; só a conclusão altera
//! o inventário ou a fome. Nenhum estado temporário entra no save.

use crate::{
    item::{ItemId, ItemRegistry, ItemStack, ITEM_CHORUS_FRUIT},
    survival::{GameMode, SurvivalState},
};

pub const EAT_TICKS: u32 = 32;
pub const EAT_SECS: f64 = EAT_TICKS as f64 / 20.0;
fn duration(item:ItemId)->f64 {
    #[cfg(all(feature="experimental-kelp-core",not(feature="render")))]
    if item==crate::item::ITEM_DRIED_KELP {return crate::kelp_core::DRIED_EAT_TICKS as f64/20.;}
    let _=item;
    EAT_SECS
}
// Um frame longo não pode concluir a ação sozinho após pausa, foco
// perdido ou carregamento. O chamador ainda cancela nesses eventos.
const MAX_STEP_SECS: f64 = 0.10;
const TIME_EPS: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EatingCompletion {
    pub item: ItemId,
    /// No Criativo o uso do coro ainda informa o efeito, mas não gasta.
    pub consumed: bool,
}

#[derive(Clone, Copy, Debug)]
struct Active {
    slot: usize,
    stack: ItemStack,
    mode: GameMode,
    elapsed: f64,
}

#[derive(Debug, Default)]
pub struct EatingUse(Option<Active>);

impl EatingUse {
    pub fn begin(&mut self, state: &SurvivalState, registry: &ItemRegistry) -> bool {
        if self.0.is_some() {
            return false;
        }
        let slot = state.inventory.selected;
        let Some(stack) = state.inventory.slots.get(slot).copied().flatten() else {
            return false;
        };
        if !eligible(state, registry, stack) {
            return false;
        }
        self.0 = Some(Active { slot, stack, mode: state.mode, elapsed: 0.0 });
        true
    }

    pub fn is_active(&self) -> bool {
        self.0.is_some()
    }

    pub fn progress(&self) -> f32 {
        self.0.map_or(0.0, |active| (active.elapsed / duration(active.stack.item)) as f32)
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    /// O resultado é terminal e só sai uma vez. Para comer mais uma
    /// unidade mantendo o botão, a casca inicia uma nova ação.
    pub fn advance(
        &mut self, dt: f32, held_and_allowed: bool,
        state: &mut SurvivalState, registry: &ItemRegistry,
    ) -> Option<EatingCompletion> {
        let p = self.0.as_mut()?;
        if !held_and_allowed
            || p.mode != state.mode
            || p.slot != state.inventory.selected
            || state.inventory.slots.get(p.slot).copied().flatten() != Some(p.stack)
            || !eligible(state, registry, p.stack)
        {
            self.cancel();
            return None;
        }
        if dt.is_finite() && dt > 0.0 {
            p.elapsed += f64::from(dt).min(MAX_STEP_SECS);
        }
        if p.elapsed + TIME_EPS < duration(p.stack.item) {
            return None;
        }
        let p = self.0.take()?;
        let consumed = !p.mode.is_creative();
        if consumed && !state.eat_selected(registry) {
            return None;
        }
        Some(EatingCompletion { item: p.stack.item, consumed })
    }
}

fn eligible(state: &SurvivalState, registry: &ItemRegistry, stack: ItemStack) -> bool {
    if state.mode.is_creative() {
        // Exceção que o jogo já tinha: no Criativo pode usar o coro
        // para teleportar sem gastar a fruta nem alterar a fome.
        !state.is_dead() && stack.item == ITEM_CHORUS_FRUIT && stack.count > 0
            && registry.get(stack.item).is_some_and(|d| d.food.is_some())
    } else {
        state.can_eat_selected(registry)
    }
}
