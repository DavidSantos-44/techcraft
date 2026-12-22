//! Mecânica do balde de leite, separada da seleção de entidade e do botão.
//! Referência: https://www.minecraft.net/en-us/article/taking-inventory--milk-bucket
use crate::item::{ItemId, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_MILK_BUCKET};
use crate::survival::{GameMode, SurvivalState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketUse {
    Rejected,
    Applied,
    Drop(ItemStack),
}

/// Chamar só depois do raycast confirmar uma vaca adulta viva à frente
/// do bloco. Retira exatamente um balde em Sobrevivência.
pub fn collect(player: &mut SurvivalState, registry: &ItemRegistry) -> BucketUse {
    collect_container(player,registry,ITEM_BUCKET,ITEM_MILK_BUCKET)
}

/// Transação compartilhada de recipientes: uma unidade em Survival,
/// sem consumir/duplicar a pilha de resultado em Creative.
pub(crate) fn collect_container(player:&mut SurvivalState,registry:&ItemRegistry,empty:ItemId,result:ItemId)->BucketUse{
    let inv = &mut player.inventory;
    let slot = inv.selected;
    let Some(held) = inv.held() else { return BucketUse::Rejected; };
    if held.item != empty || held.count == 0 { return BucketUse::Rejected; }
    let filled = ItemStack::new(registry, result, 1);
    match player.mode {
        GameMode::Survival => {
            if !inv.consume_from(slot, 1) { return BucketUse::Rejected; }
            if inv.slots[slot].is_none() {
                inv.slots[slot] = Some(filled);
                BucketUse::Applied
            } else {
                inv.add(filled, registry).map_or(BucketUse::Applied, BucketUse::Drop)
            }
        }
        GameMode::Creative => {
            // Criativo: sem consumir, duplicar leite ou jogar no mundo.
            if !inv.slots.iter().flatten().any(|it| it.item == result) {
                inv.add(filled, registry);
            }
            BucketUse::Applied
        }
    }
}

/// Chamar ao terminar o gole, nunca ao apertar ou repetir o botão.
/// Todos os efeitos somem; saúde e fome não mudam por beber leite.
pub fn finish_drinking(player: &mut SurvivalState, registry: &ItemRegistry) -> BucketUse {
    let inv = &mut player.inventory;
    let slot = inv.selected;
    if !inv.held().is_some_and(|it| it.item == ITEM_MILK_BUCKET && it.count == 1) {
        return BucketUse::Rejected;
    }
    if player.mode == GameMode::Survival {
        inv.slots[slot] = Some(ItemStack::new(registry, ITEM_BUCKET, 1));
    }
    player.clear_effects();
    BucketUse::Applied
}
