//! Armazenamento: baú de 27 slots (modelo clássico).
//!
//! Lógica pura sobre os slots — a UI é a casca em `hud`/`render` e a
//! persistência é o save v4. Baú duplo fica para depois: dois baús lado
//! a lado continuam separados por enquanto (documentado no README),
//! porque fundir inventário de dois blocos complica quebra/save/UI sem
//! mudar a mecânica central de guardar item.

use crate::item::{add_to_slots, click_stack_slot, ItemRegistry, ItemStack};

pub const CHEST_SLOTS: usize = 27;

#[derive(Clone, Debug, PartialEq)]
pub struct ChestState {
    pub slots: [Option<ItemStack>; CHEST_SLOTS],
}

impl Default for ChestState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChestState {
    pub fn new() -> Self {
        Self { slots: [None; CHEST_SLOTS] }
    }

    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|s| s.is_none())
    }

    /// Adiciona fundindo com pilhas iguais; devolve o que não coube.
    pub fn add(&mut self, stack: ItemStack, registry: &ItemRegistry) -> Option<ItemStack> {
        add_to_slots(&mut self.slots, stack, registry)
    }

    /// Clique num slot do baú com a pilha do cursor (mesma lógica do
    /// inventário). Devolve a nova pilha do cursor.
    pub fn click_slot(
        &mut self,
        slot: usize,
        cursor: Option<ItemStack>,
        right_button: bool,
        registry: &ItemRegistry,
    ) -> Option<ItemStack> {
        if slot >= CHEST_SLOTS {
            return cursor;
        }
        click_stack_slot(&mut self.slots[slot], cursor, right_button, registry)
    }

    /// Tudo que está dentro (quebrar o baú dropa o conteúdo).
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        self.slots.iter_mut().filter_map(|s| s.take()).collect()
    }
}

/// Shift-clique: move a pilha inteira de um conjunto de slots para o
/// outro (inventário ↔ baú). O que não couber fica onde estava —
/// nunca some item. Devolve true se moveu alguma coisa.
pub fn shift_transfer(
    from: &mut [Option<ItemStack>],
    from_slot: usize,
    to: &mut [Option<ItemStack>],
    registry: &ItemRegistry,
) -> bool {
    let Some(stack) = from.get(from_slot).copied().flatten() else {
        return false;
    };
    let leftover = add_to_slots(to, stack, registry);
    match leftover {
        None => {
            from[from_slot] = None;
            true
        }
        Some(left) if left.count < stack.count => {
            from[from_slot] = Some(left);
            true
        }
        Some(_) => false,
    }
}
