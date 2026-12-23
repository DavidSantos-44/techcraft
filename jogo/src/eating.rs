//! Uso contínuo de alimento: o clique começa; só a conclusão altera
//! o inventário ou a fome. Nenhum estado temporário entra no save.

use crate::{
    item::{ItemId, ItemRegistry, ItemStack, ITEM_CHORUS_FRUIT},
    survival::{GameMode, SurvivalState},
};

pub const EAT_TICKS: u32 = 32;
pub const EAT_SECS: f64 = EAT_TICKS as f64 / 20.0;
pub const CHORUS_COOLDOWN_TICKS:u8=20;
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
pub struct EatingUse {
    active:Option<Active>,
    chorus_ticks:u8,
    chorus_fraction:f64,
}

impl EatingUse {
    pub fn begin(&mut self, state: &SurvivalState, registry: &ItemRegistry) -> bool {
        if self.active.is_some() {
            return false;
        }
        let slot = state.inventory.selected;
        let Some(stack) = state.inventory.slots.get(slot).copied().flatten() else {
            return false;
        };
        if !eligible(state, registry, stack)
            || (stack.item==ITEM_CHORUS_FRUIT && self.chorus_ticks!=0)
        {
            return false;
        }
        self.active = Some(Active { slot, stack, mode: state.mode, elapsed: 0.0 });
        true
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn progress(&self) -> f32 {
        self.active.map_or(0.0, |active| (active.elapsed / EAT_SECS) as f32)
    }

    pub fn cancel(&mut self) {
        self.active = None;
    }

    /// O cooldown Java pertence ao tipo do item, não ao slot. Cancelar
    /// o uso, trocar de slot ou modo não apaga o relógio.
    pub fn chorus_remaining_ticks(&self)->u8{self.chorus_ticks}

    /// Altura da decoração de cooldown Java em pixels lógicos do ícone 16x16.
    /// Quantizamos aqui para preservar a chave de cache da hotbar entre passos.
    pub fn chorus_overlay_rows(&self)->u8{
        if self.chorus_ticks==0{return 0;}
        let remaining=(f64::from(self.chorus_ticks)-self.chorus_fraction).max(0.);
        (16.*remaining/f64::from(CHORUS_COOLDOWN_TICKS)).ceil().clamp(0.,16.) as u8
    }

    fn tick_chorus_cooldown(&mut self,dt:f32){
        if self.chorus_ticks==0 || !dt.is_finite() || dt<=0.{return;}
        self.chorus_fraction+=f64::from(dt.min(MAX_STEP_SECS as f32))*20.;
        let whole=(self.chorus_fraction+TIME_EPS).floor() as u8;
        self.chorus_fraction=(self.chorus_fraction-f64::from(whole)).max(0.);
        self.chorus_ticks=self.chorus_ticks.saturating_sub(whole);
        if self.chorus_ticks==0{self.chorus_fraction=0.;}
    }

    /// O resultado é terminal e só sai uma vez. Para comer mais uma
    /// unidade mantendo o botão, a casca inicia uma nova ação.
    pub fn advance(
        &mut self, dt: f32, held_and_allowed: bool,
        state: &mut SurvivalState, registry: &ItemRegistry,
    ) -> Option<EatingCompletion> {
        self.tick_chorus_cooldown(dt);
        let p = self.active.as_mut()?;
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
        if p.elapsed + TIME_EPS < EAT_SECS {
            return None;
        }
        let p = self.active.take()?;
        let consumed = !p.mode.is_creative();
        if consumed && !state.eat_selected(registry) {
            return None;
        }
        if p.stack.item==ITEM_CHORUS_FRUIT{
            self.chorus_ticks=CHORUS_COOLDOWN_TICKS;
            self.chorus_fraction=0.;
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
