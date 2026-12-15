use jogo_voxel::{
    alchemy::EffectKind,
    item::{ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_DIRT, ITEM_MILK_BUCKET},
    milk::{collect, finish_drinking, BucketUse},
    survival::{GameMode, SurvivalState},
};

#[test]
fn ordenha_balde_unitario_e_pilha_preservam_itens() {
    let items = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_BUCKET, 1));
    assert_eq!(collect(&mut player, &items), BucketUse::Applied);
    assert_eq!(player.inventory.slots[0].unwrap().item, ITEM_MILK_BUCKET);
    assert_eq!(collect(&mut player, &items), BucketUse::Rejected);
    player.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_BUCKET, 8));
    assert_eq!(collect(&mut player, &items), BucketUse::Applied);
    assert_eq!(player.inventory.slots[0].unwrap().count, 7);
    assert_eq!(player.inventory.slots[1].unwrap().item, ITEM_MILK_BUCKET);
    player.inventory.slots[1..].fill(Some(ItemStack::new(&items, ITEM_DIRT, 64)));
    assert_eq!(collect(&mut player, &items), BucketUse::Drop(ItemStack::new(&items, ITEM_MILK_BUCKET, 1)));
    assert_eq!(player.inventory.slots[0].unwrap().count, 6);
}

#[test]
fn leite_limpa_efeitos_bons_e_ruins_sem_curacao_ou_fome() {
    let items = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_MILK_BUCKET, 1));
    player.effects.apply(EffectKind::Poison, 1, 15.0);
    player.effects.apply(EffectKind::Speed, 0, 30.0);
    player.health = 6.0;
    let hunger = player.hunger;
    assert_eq!(finish_drinking(&mut player, &items), BucketUse::Applied);
    assert_eq!(player.inventory.slots[0].unwrap().item, ITEM_BUCKET);
    assert_eq!(player.health, 6.0);
    assert_eq!(player.hunger, hunger);
    assert!(player.effects.iter().next().is_none());
    assert_eq!(finish_drinking(&mut player, &items), BucketUse::Rejected);
}

#[test]
fn criativo_nao_gasta_ou_duplica_leite() {
    let items = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.mode = GameMode::Creative;
    player.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_BUCKET, 4));
    assert_eq!(collect(&mut player, &items), BucketUse::Applied);
    assert_eq!(collect(&mut player, &items), BucketUse::Applied);
    assert_eq!(player.inventory.slots[0].unwrap().count, 4);
    assert_eq!(player.inventory.slots.iter().flatten().filter(|s| s.item == ITEM_MILK_BUCKET).count(), 1);
    player.inventory.selected = 1;
    assert_eq!(finish_drinking(&mut player, &items), BucketUse::Applied);
    assert_eq!(player.inventory.slots[1].unwrap().item, ITEM_MILK_BUCKET);
}
