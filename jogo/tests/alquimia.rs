//! Testes da rodada de alquimia: suporte de poções, receitas e
//! modificadores no modelo clássico contido, efeitos com duração,
//! arremessável em área, ingredientes/mobs novos, agricultura nova e
//! save v14 (efeitos + suporte, inclusive em dimensão inativa).

use std::collections::HashMap;

use jogo_voxel::alchemy::{
    all_potions, apply_potion_to_mob, apply_potion_to_player, brew_step, is_bottle,
    is_brewing_ingredient, potion_item, potion_spec, splash_factor, splash_targets,
    BrewingStandState, EffectKind, EffectSet, PotionKind, PotionSpec, PotionVariant,
    BREWS_PER_BLAZE_POWDER, BREW_SECS, SPLASH_RADIUS,
};
use jogo_voxel::block::{
    crop_stage, AIR, CARROT_0, CARROT_3, DIRT, FARMLAND, GRASS, MELON_BLOCK, MELON_STEM_0,
    MELON_STEM_3, NETHER_WART_0, NETHER_WART_3, SOUL_SAND,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::crafting::{recipes, CraftingGrid};
use jogo_voxel::dimension::Dimension;
use jogo_voxel::endgame::ProjectileKind;
use jogo_voxel::farming::{crop_drops, plant_crop, random_tick, FarmRng};
use jogo_voxel::furnace::smelt_recipe;
use jogo_voxel::generation::generate_chunk_for;
use jogo_voxel::hud::{brewing_hit_test, brewing_layout, build_effect_hud, BrewingHit, EffectView};
use jogo_voxel::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_BLAZE_POWDER, ITEM_BLAZE_ROD, ITEM_BREWING_STAND,
    ITEM_CARROT, ITEM_COBBLESTONE, ITEM_COOKED_RABBIT, ITEM_FERMENTED_SPIDER_EYE,
    ITEM_GHAST_TEAR, ITEM_GLASS, ITEM_GLASS_BOTTLE, ITEM_GLISTENING_MELON, ITEM_GLOWSTONE_DUST,
    ITEM_GOLDEN_CARROT, ITEM_GOLD_NUGGET, ITEM_GUNPOWDER, ITEM_INFERNAL_FUNGUS, ITEM_MAGMA,
    ITEM_MAGMA_CREAM, ITEM_MELON_BLOCK, ITEM_MELON_SEEDS, ITEM_MELON_SLICE, ITEM_NETHER_WART,
    ITEM_PUFFERFISH, ITEM_RABBIT_FOOT, ITEM_RAW_RABBIT, ITEM_REDSTONE, ITEM_SPIDER_EYE,
    ITEM_SUGAR, ITEM_WATER_BOTTLE,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{update_mobs, Mob, MobKind};
use jogo_voxel::save::{
    game_from_bytes, game_to_bytes_dimensions, PlayerSave, SaveExtras, SAVE_VERSION,
};
use jogo_voxel::structures::{chest_loot as structure_chest_loot, chest_loot_role, ChestRole, StructureKind};
use jogo_voxel::survival::SurvivalState;
use jogo_voxel::village::{trade_offers, Profession};
use jogo_voxel::world::World;

const SEED: u64 = 20261212;

fn stack(reg: &ItemRegistry, item: ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

fn spec(kind: PotionKind, variant: PotionVariant, splash: bool) -> PotionSpec {
    PotionSpec { kind, variant, splash }
}

fn effect(kind: EffectKind, variant: PotionVariant) -> ItemId {
    potion_item(spec(PotionKind::Effect(kind), variant, false))
}

#[test]
fn ids_de_pocao_ida_e_volta_e_registro_sem_duplicar() {
    let reg = ItemRegistry::new();
    let potions = all_potions();
    assert!(potions.len() >= 40, "variantes demais de menos: {}", potions.len());
    let mut ids: Vec<u16> = Vec::new();
    for potion in &potions {
        assert!(potion.is_valid());
        let item = potion_item(*potion);
        assert_eq!(potion_spec(item), Some(*potion), "ida e volta de {:?}", potion);
        assert_eq!(reg.max_stack(item), 1, "poção não empilha");
        assert!(reg.get(item).is_some(), "registrada no inventário");
        assert!(!ids.contains(&item.0), "id duplicado {}", item.0);
        ids.push(item.0);
    }
    // Combinações inválidas não existem como item.
    for invalid in [
        spec(PotionKind::Water, PotionVariant::Extended, false),
        spec(PotionKind::Awkward, PotionVariant::Strong, false),
        spec(PotionKind::Effect(EffectKind::Healing), PotionVariant::Extended, false),
        spec(PotionKind::Effect(EffectKind::FireResistance), PotionVariant::Strong, false),
        spec(PotionKind::Effect(EffectKind::Weakness), PotionVariant::Strong, true),
    ] {
        assert!(!invalid.is_valid());
        assert_eq!(potion_spec(invalid.item_id()), None);
    }
    // Garrafa com água de beber é o item 468; a arremessável é do bloco 500+.
    assert_eq!(potion_item(spec(PotionKind::Water, PotionVariant::Base, false)), ITEM_WATER_BOTTLE);
    assert!(is_bottle(ITEM_GLASS_BOTTLE) && is_bottle(ITEM_WATER_BOTTLE));
    assert!(is_brewing_ingredient(ITEM_NETHER_WART));
    assert!(!is_brewing_ingredient(ITEM_GLASS_BOTTLE));
}

#[test]
fn grafo_de_receitas_classico_contido() {
    let awkward = brew_step(ITEM_WATER_BOTTLE, ITEM_NETHER_WART).expect("água + verruga");
    assert_eq!(
        potion_spec(awkward),
        Some(spec(PotionKind::Awkward, PotionVariant::Base, false))
    );
    let cases = [
        (ITEM_SUGAR, EffectKind::Speed),
        (ITEM_SPIDER_EYE, EffectKind::Poison),
        (ITEM_GHAST_TEAR, EffectKind::Regeneration),
        (ITEM_GLISTENING_MELON, EffectKind::Healing),
        (ITEM_GOLDEN_CARROT, EffectKind::NightVision),
        (ITEM_RABBIT_FOOT, EffectKind::Leaping),
        (ITEM_BLAZE_POWDER, EffectKind::Strength),
        (ITEM_MAGMA_CREAM, EffectKind::FireResistance),
        (ITEM_PUFFERFISH, EffectKind::WaterBreathing),
    ];
    for (ingredient, kind) in cases {
        assert_eq!(
            brew_step(awkward, ingredient),
            Some(effect(kind, PotionVariant::Base)),
            "ingrediente {:?}",
            ingredient
        );
        // Direto na água não funciona (precisa da estranha antes).
        assert_eq!(brew_step(ITEM_WATER_BOTTLE, ingredient), None);
    }
    // Corrupção com olho fermentado.
    assert_eq!(
        brew_step(ITEM_WATER_BOTTLE, ITEM_FERMENTED_SPIDER_EYE),
        Some(effect(EffectKind::Weakness, PotionVariant::Base))
    );
    assert_eq!(
        brew_step(effect(EffectKind::Speed, PotionVariant::Extended), ITEM_FERMENTED_SPIDER_EYE),
        Some(effect(EffectKind::Slowness, PotionVariant::Extended))
    );
    assert_eq!(
        brew_step(effect(EffectKind::Healing, PotionVariant::Strong), ITEM_FERMENTED_SPIDER_EYE),
        Some(effect(EffectKind::Harming, PotionVariant::Strong))
    );
    assert_eq!(
        brew_step(effect(EffectKind::Poison, PotionVariant::Base), ITEM_FERMENTED_SPIDER_EYE),
        Some(effect(EffectKind::Harming, PotionVariant::Base))
    );
}

#[test]
fn modificadores_duracao_forca_e_arremessavel() {
    let speed = effect(EffectKind::Speed, PotionVariant::Base);
    assert_eq!(brew_step(speed, ITEM_REDSTONE), Some(effect(EffectKind::Speed, PotionVariant::Extended)));
    assert_eq!(brew_step(speed, ITEM_GLOWSTONE_DUST), Some(effect(EffectKind::Speed, PotionVariant::Strong)));
    // Repetir modificador ou alongar instantânea não faz nada.
    assert_eq!(brew_step(effect(EffectKind::Speed, PotionVariant::Extended), ITEM_REDSTONE), None);
    assert_eq!(brew_step(effect(EffectKind::Speed, PotionVariant::Strong), ITEM_GLOWSTONE_DUST), None);
    assert_eq!(brew_step(effect(EffectKind::Healing, PotionVariant::Base), ITEM_REDSTONE), None);
    assert_eq!(brew_step(effect(EffectKind::FireResistance, PotionVariant::Base), ITEM_GLOWSTONE_DUST), None);
    // Pólvora torna arremessável uma vez só, mantendo a variante.
    let splash = brew_step(effect(EffectKind::Speed, PotionVariant::Extended), ITEM_GUNPOWDER)
        .expect("pólvora");
    assert_eq!(
        potion_spec(splash),
        Some(spec(PotionKind::Effect(EffectKind::Speed), PotionVariant::Extended, true))
    );
    assert_eq!(brew_step(splash, ITEM_GUNPOWDER), None);
    // Durações/níveis do modelo contido.
    let (_, amp, dur) = spec(PotionKind::Effect(EffectKind::Speed), PotionVariant::Base, false)
        .effect()
        .unwrap();
    assert_eq!((amp, dur), (0, 180.0));
    let (_, amp, dur) = spec(PotionKind::Effect(EffectKind::Speed), PotionVariant::Strong, false)
        .effect()
        .unwrap();
    assert_eq!((amp, dur), (1, 90.0));
    let (_, _, dur) = spec(PotionKind::Effect(EffectKind::Speed), PotionVariant::Extended, true)
        .effect()
        .unwrap();
    assert_eq!(dur, 360.0, "arremessável dura 75%");
    assert_eq!(
        spec(PotionKind::Effect(EffectKind::Healing), PotionVariant::Strong, false).instant_amount(),
        8.0
    );
}

#[test]
fn suporte_prepara_tres_garrafas_e_conserva_itens() {
    let reg = ItemRegistry::new();
    let mut stand = BrewingStandState::new();
    stand.ingredient = Some(stack(&reg, ITEM_NETHER_WART, 2));
    stand.fuel = Some(stack(&reg, ITEM_BLAZE_POWDER, 1));
    stand.bottles = [
        Some(stack(&reg, ITEM_WATER_BOTTLE, 1)),
        Some(stack(&reg, ITEM_WATER_BOTTLE, 1)),
        Some(stack(&reg, ITEM_GLASS_BOTTLE, 1)),
    ];
    assert!(stand.can_brew());
    // Meio preparo: nada muda ainda.
    assert!(!stand.tick(BREW_SECS / 2.0));
    assert_eq!(stand.bottles[0].unwrap().item, ITEM_WATER_BOTTLE);
    // Conclui: 2 garrafas transformam, a vazia fica, 1 ingrediente e
    // 1 carga gastos; o pó virou 20 cargas menos a usada.
    assert!(stand.tick(BREW_SECS / 2.0 + 0.1));
    let awkward = potion_item(spec(PotionKind::Awkward, PotionVariant::Base, false));
    assert_eq!(stand.bottles[0].unwrap().item, awkward);
    assert_eq!(stand.bottles[1].unwrap().item, awkward);
    assert_eq!(stand.bottles[2].unwrap().item, ITEM_GLASS_BOTTLE);
    assert_eq!(stand.ingredient.unwrap().count, 1);
    assert_eq!(stand.fuel, None);
    assert_eq!(stand.fuel_charges, BREWS_PER_BLAZE_POWDER - 1);
    // Sem ingrediente que combine, não gasta carga nem ingrediente.
    stand.ingredient = Some(stack(&reg, ITEM_REDSTONE, 1));
    assert!(!stand.can_brew());
    assert!(!stand.tick(BREW_SECS + 1.0));
    assert_eq!(stand.fuel_charges, BREWS_PER_BLAZE_POWDER - 1);
    assert_eq!(stand.ingredient.unwrap().count, 1);
    // Pilha com mais de 1 garrafa nunca transforma (não destrói item).
    let mut stacked = BrewingStandState::new();
    stacked.ingredient = Some(stack(&reg, ITEM_NETHER_WART, 1));
    stacked.fuel_charges = 5;
    stacked.bottles[0] = Some(stack(&reg, ITEM_GLASS_BOTTLE, 3));
    assert!(!stacked.can_brew());
    // Quebrar devolve tudo que estava dentro.
    let contents = stand.take_contents();
    assert_eq!(contents.len(), 4, "ingrediente + 3 garrafas (combustível virou cargas)");
    assert!(stand.bottles.iter().all(|b| b.is_none()));
}

#[test]
fn efeitos_aplicam_expiram_e_nao_rebaixam() {
    let mut effects = EffectSet::new();
    effects.apply(EffectKind::Speed, 0, 180.0);
    effects.apply(EffectKind::Speed, 0, 90.0);
    assert_eq!(effects.get(EffectKind::Speed).unwrap().remaining, 180.0);
    effects.apply(EffectKind::Speed, 1, 90.0);
    assert_eq!(effects.amplifier(EffectKind::Speed), Some(1));
    assert!((effects.speed_multiplier() - 1.4).abs() < 0.001);
    effects.apply(EffectKind::Slowness, 3, 20.0);
    assert!(effects.speed_multiplier() < 0.6, "lentidão IV derruba a velocidade");
    effects.apply(EffectKind::Strength, 0, 180.0);
    effects.apply(EffectKind::Weakness, 0, 90.0);
    assert_eq!(effects.attack_bonus(), -1.0);
    effects.apply(EffectKind::Leaping, 0, 180.0);
    assert!(effects.jump_bonus() > 0.0);
    // Expira e some.
    effects.tick(181.0);
    assert!(effects.is_empty());
    // Instantâneo não fica guardado.
    effects.apply(EffectKind::Healing, 0, 0.0);
    assert!(effects.is_empty());
}

#[test]
fn beber_cura_regenera_e_veneno_nao_mata_jogador() {
    let mut survival = SurvivalState::new();
    survival.health = 10.0;
    apply_potion_to_player(
        &mut survival,
        spec(PotionKind::Effect(EffectKind::Healing), PotionVariant::Strong, false),
        1.0,
    );
    assert_eq!(survival.health, 18.0);
    apply_potion_to_player(
        &mut survival,
        spec(PotionKind::Effect(EffectKind::Harming), PotionVariant::Base, false),
        1.0,
    );
    assert_eq!(survival.health, 12.0);
    // Regeneração pulsa e cura com o tempo.
    apply_potion_to_player(
        &mut survival,
        spec(PotionKind::Effect(EffectKind::Regeneration), PotionVariant::Base, false),
        1.0,
    );
    for _ in 0..100 {
        survival.tick(0.1);
    }
    assert!(survival.health > 12.0, "regenerou: {}", survival.health);
    // Veneno machuca mas para em 1 de vida.
    survival.effects.clear();
    survival.health = 5.0;
    survival.hunger = 0.0;
    survival.saturation = 0.0;
    apply_potion_to_player(
        &mut survival,
        spec(PotionKind::Effect(EffectKind::Poison), PotionVariant::Strong, false),
        1.0,
    );
    for _ in 0..300 {
        survival.tick(0.1);
    }
    assert_eq!(survival.health, 1.0);
    assert!(!survival.is_dead());
}

#[test]
fn resistencia_ao_fogo_e_respiracao_aquatica() {
    let reg = ItemRegistry::new();
    let mut survival = SurvivalState::new();
    apply_potion_to_player(
        &mut survival,
        spec(PotionKind::Effect(EffectKind::FireResistance), PotionVariant::Base, false),
        1.0,
    );
    survival.tick_environment(1.0, false, false, true, &reg);
    assert_eq!(survival.health, 20.0, "lava não machuca com resistência");
    assert_eq!(survival.fire_timer, 0.0);
    apply_potion_to_player(
        &mut survival,
        spec(PotionKind::Effect(EffectKind::WaterBreathing), PotionVariant::Base, false),
        1.0,
    );
    let air_before = survival.air_timer;
    survival.tick_environment(2.0, true, true, false, &reg);
    assert_eq!(survival.air_timer, air_before, "ar não gasta");
    assert_eq!(survival.health, 20.0);
}

#[test]
fn arremessavel_em_area_com_fator_por_distancia() {
    assert_eq!(splash_factor(0.0), 1.0);
    assert_eq!(splash_factor(SPLASH_RADIUS), 0.0);
    assert!(splash_factor(2.0) > 0.4 && splash_factor(2.0) < 0.6);
    let center = Vec3::new(0.5, 41.0, 0.5);
    let mobs = vec![
        Mob::new(MobKind::Zombie, Vec3::new(0.5, 40.0, 0.5), 1),
        Mob::new(MobKind::Zombie, Vec3::new(3.5, 40.0, 0.5), 2),
        Mob::new(MobKind::Zombie, Vec3::new(20.5, 40.0, 0.5), 3),
    ];
    let targets = splash_targets(center, &mobs);
    assert_eq!(targets.len(), 2, "fora do raio não entra");
    assert!(targets[0].1 > targets[1].1, "perto recebe mais");
    // Dano instantâneo em área mata mob fraco; cura não passa do teto.
    let mut rabbit = Mob::new(MobKind::Rabbit, Vec3::ZERO, 7);
    let died = apply_potion_to_mob(
        &mut rabbit,
        spec(PotionKind::Effect(EffectKind::Harming), PotionVariant::Base, true),
        1.0,
    );
    assert!(died);
    let mut pig = Mob::new(MobKind::Pig, Vec3::ZERO, 8);
    pig.health = 5.0;
    apply_potion_to_mob(
        &mut pig,
        spec(PotionKind::Effect(EffectKind::Healing), PotionVariant::Strong, true),
        1.0,
    );
    assert_eq!(pig.health, pig.def().max_health);
    // A tag Java ignores_poison_and_regen exclui mortos-vivos.
    // Veneno de animal normal é testado no ciclo real em dot_efeitos_java.
    let mut zombie = Mob::new(MobKind::Zombie, Vec3::new(8.5, 41.0, 8.5), 9);
    zombie.health = 2.0;
    for kind in [EffectKind::Poison, EffectKind::Regeneration] {
        assert!(!apply_potion_to_mob(&mut zombie, spec(PotionKind::Effect(kind),
            PotionVariant::Strong, true), 1.0));
        assert!(!zombie.effects.has(kind));
        assert_eq!(zombie.health, 2.0);
    }
    println!("JAVA_EFFECT_UNDEAD_IMMUNE_OK poison=1 regen=1");
}

#[test]
fn cura_e_dano_instantaneos_invertem_em_cada_morto_vivo() {
    let heal = spec(PotionKind::Effect(EffectKind::Healing), PotionVariant::Strong, true);
    let harm = spec(PotionKind::Effect(EffectKind::Harming), PotionVariant::Strong, true);
    for kind in [MobKind::Zombie, MobKind::PigZombie, MobKind::Skeleton, MobKind::WitherSkeleton] {
        let mut mob = Mob::new(kind, Vec3::ZERO, 42);
        mob.health = 10.0;
        assert!(!apply_potion_to_mob(&mut mob, heal, 0.5));
        assert_eq!(mob.health, 4.0, "{kind:?}");
        assert!(!apply_potion_to_mob(&mut mob, harm, 0.5));
        assert_eq!(mob.health, 8.0, "{kind:?}");
        assert!(!apply_potion_to_mob(&mut mob, heal, 0.0));
        assert_eq!(mob.health, 8.0, "{kind:?}");
        assert!(apply_potion_to_mob(&mut mob, heal, 1.0));
        assert!(!apply_potion_to_mob(&mut mob, harm, 1.0));
        assert!(mob.health <= 0.0, "não revive entidade morta");
    }
    let mut cow = Mob::new(MobKind::Cow, Vec3::ZERO, 43);
    cow.health = 8.0;
    assert!(!apply_potion_to_mob(&mut cow, harm, 0.5));
    assert_eq!(cow.health, 2.0);
    assert!(!apply_potion_to_mob(&mut cow, heal, 0.5));
    assert_eq!(cow.health, 6.0);
}

#[test]
fn receitas_de_crafting_e_fornalha_da_alquimia() {
    let reg = ItemRegistry::new();
    let recipes = recipes();
    let craft = |cells: [Option<ItemId>; 9]| {
        let mut grid = CraftingGrid::new(3, 3);
        for (i, cell) in cells.iter().enumerate() {
            grid.cells[i] = cell.map(|item| stack(&reg, item, 1));
        }
        grid.preview(&recipes, &reg).map(|s| (s.item, s.count))
    };
    // Suporte: vara de blaze sobre 3 pedregulhos.
    assert_eq!(
        craft([
            None, Some(ITEM_BLAZE_ROD), None,
            Some(ITEM_COBBLESTONE), Some(ITEM_COBBLESTONE), Some(ITEM_COBBLESTONE),
            None, None, None,
        ]),
        Some((ITEM_BREWING_STAND, 1))
    );
    // Garrafas: 3 vidros em V viram 3 garrafas.
    assert_eq!(
        craft([
            Some(ITEM_GLASS), None, Some(ITEM_GLASS),
            None, Some(ITEM_GLASS), None,
            None, None, None,
        ]),
        Some((ITEM_GLASS_BOTTLE, 3))
    );
    // Melancia reluzente e cenoura dourada: 8 pepitas ao redor.
    let surround = |center: ItemId| {
        craft([
            Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET),
            Some(ITEM_GOLD_NUGGET), Some(center), Some(ITEM_GOLD_NUGGET),
            Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET),
        ])
    };
    assert_eq!(surround(ITEM_MELON_SLICE), Some((ITEM_GLISTENING_MELON, 1)));
    assert_eq!(surround(ITEM_CARROT), Some((ITEM_GOLDEN_CARROT, 1)));
    // Olho fermentado (fungo infernal no lugar do cogumelo) e creme
    // de magma (bloco de magma + pó, sem slime nesta fase).
    assert_eq!(
        craft([
            Some(ITEM_SPIDER_EYE), Some(ITEM_SUGAR), Some(ITEM_INFERNAL_FUNGUS),
            None, None, None, None, None, None,
        ]),
        Some((ITEM_FERMENTED_SPIDER_EYE, 1))
    );
    assert_eq!(
        craft([
            Some(ITEM_MAGMA), Some(ITEM_BLAZE_POWDER), None,
            None, None, None, None, None, None,
        ]),
        Some((ITEM_MAGMA_CREAM, 1))
    );
    // Semente de melancia da fatia; bloco de melancia das 9 fatias.
    assert_eq!(
        craft([Some(ITEM_MELON_SLICE), None, None, None, None, None, None, None, None]),
        Some((ITEM_MELON_SEEDS, 1))
    );
    assert_eq!(
        craft([Some(ITEM_MELON_SLICE); 9]),
        Some((ITEM_MELON_BLOCK, 1))
    );
    // Coelho cru assa na fornalha.
    assert_eq!(smelt_recipe(ITEM_RAW_RABBIT).map(|r| r.output), Some(ITEM_COOKED_RABBIT));
}

#[test]
fn agricultura_nova_planta_cresce_e_dropa() {
    let reg = ItemRegistry::new();
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::new(0, 0), 1);
    // Fazenda acima do terreno (céu aberto): melancia pede luz.
    let base = IVec3::new(8, 176, 8);
    // Verruga só na areia de almas; cenoura/melancia só na terra arada.
    world.set_block(base, SOUL_SAND);
    world.set_block(IVec3::new(9, 176, 8), FARMLAND);
    world.set_block(IVec3::new(10, 176, 8), FARMLAND);
    world.set_block(IVec3::new(11, 176, 8), DIRT);
    for pos in [base, IVec3::new(9, 176, 8), IVec3::new(10, 176, 8), IVec3::new(11, 176, 8)] {
        world.set_block(IVec3::new(pos.x, 177, pos.z), AIR);
    }
    assert!(plant_crop(&mut world, IVec3::new(8, 177, 8), ITEM_NETHER_WART));
    assert!(plant_crop(&mut world, IVec3::new(9, 177, 8), ITEM_CARROT));
    assert!(plant_crop(&mut world, IVec3::new(10, 177, 8), ITEM_MELON_SEEDS));
    assert!(!plant_crop(&mut world, IVec3::new(11, 177, 8), ITEM_CARROT));
    assert!(!plant_crop(&mut world, IVec3::new(9, 178, 8), ITEM_NETHER_WART));
    assert_eq!(world.get_block(IVec3::new(8, 177, 8)), NETHER_WART_0);
    assert_eq!(world.get_block(IVec3::new(9, 177, 8)), CARROT_0);
    assert_eq!(world.get_block(IVec3::new(10, 177, 8)), MELON_STEM_0);
    // Drops: madura rende 2-4, verde devolve 1, caule devolve semente.
    let mature = crop_drops(NETHER_WART_3, IVec3::new(8, 177, 8), &reg);
    assert_eq!(mature[0].item, ITEM_NETHER_WART);
    assert!((2..=4).contains(&mature[0].count));
    assert_eq!(crop_drops(CARROT_3, IVec3::new(9, 177, 8), &reg)[0].item, ITEM_CARROT);
    assert_eq!(crop_drops(MELON_STEM_3, IVec3::new(10, 177, 8), &reg)[0].item, ITEM_MELON_SEEDS);
    assert_eq!(crop_stage(CARROT_3), Some((CARROT_0, 3)));
    // Caule maduro gera bloco de melancia ao lado com random tick.
    world.set_block(IVec3::new(10, 177, 8), MELON_STEM_3);
    for dx in -1..=1 {
        for dz in -1..=1 {
            world.set_block(IVec3::new(10 + dx, 176, 8 + dz), FARMLAND);
            if dx != 0 || dz != 0 {
                world.set_block(IVec3::new(10 + dx, 177, 8 + dz), AIR);
            }
        }
    }
    let mut rng = FarmRng::new(SEED);
    let mut melon = false;
    for _ in 0..400 {
        random_tick(&mut world, IVec3::new(10, 177, 8), 512, &mut rng);
        for dx in -1..=1 {
            for dz in -1..=1 {
                if world.get_block(IVec3::new(10 + dx, 177, 8 + dz)) == MELON_BLOCK {
                    melon = true;
                }
            }
        }
        if melon {
            break;
        }
    }
    assert!(melon, "caule maduro gerou melancia");
    let _ = GRASS;
}

#[test]
fn mobs_novos_drops_e_ghast_atirando() {
    let reg = ItemRegistry::new();
    let mut spider = Mob::new(MobKind::Spider, Vec3::ZERO, 11);
    let (loot, _) = spider.death_loot_all(&reg);
    assert!(loot.iter().any(|s| s.item == ITEM_SPIDER_EYE && s.count == 1));
    let mut ghast = Mob::new(MobKind::Ghast, Vec3::ZERO, 12);
    let (loot, _) = ghast.death_loot_all(&reg);
    assert!(loot.iter().any(|s| s.item == ITEM_GHAST_TEAR && s.count == 1));
    // O pé raro exige morte atribuída ao jogador. O ensaio antigo
    // chamava death_loot_all, cujo contexto é explicitamente não-jogador.
    // Testar ambos os contextos e manter o limite original de raridade.
    let (mut feet,mut environmental) = (0,0);
    for seed in 0..200u64 {
        let mut rabbit = Mob::new(MobKind::Rabbit, Vec3::ZERO, seed * 7919 + 1);
        let mut natural=rabbit.clone();
        let (loot, _) = rabbit.death_loot_with(None,&reg,true);
        if loot.iter().any(|s| s.item == ITEM_RABBIT_FOOT) {feet+=1;}
        let (loot, _)=natural.death_loot_with(None,&reg,false);
        if loot.iter().any(|s|s.item==ITEM_RABBIT_FOOT){environmental+=1;}
    }
    assert!(feet > 0 && feet < 60, "pé de coelho raro: {feet}/200");
    assert_eq!(environmental,0,"pé não é drop de morte ambiental");
    println!("RABBIT_FOOT_CAUSE_REGRESSION_OK player={feet} environmental=0 samples=200");
    // Ghast voa e atira bola de fogo no jogador.
    let mut world = World::new_dimension(SEED, Dimension::Infernal);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let player = Vec3::new(8.5, 50.0, 8.5);
    let mut mobs = vec![Mob::new(MobKind::Ghast, Vec3::new(24.5, 56.0, 8.5), 13)];
    let mut shot = false;
    for _ in 0..200 {
        let outcome = update_mobs(&mut mobs, &world, player, true, 0.0, 0.1);
        if outcome
            .projectiles
            .iter()
            .any(|p| p.kind == ProjectileKind::GhastFireball)
        {
            shot = true;
            break;
        }
    }
    assert!(shot, "ghast atirou bola de fogo");
    assert!(mobs[0].pos.y > 45.0, "ghast continua voando: {}", mobs[0].pos.y);
}

#[test]
fn fontes_de_ingredientes_vila_navio_e_infernal() {
    // Trocas: fazendeiro vende cenoura/melancia, clérigo garrafa e baiacu.
    let farmer = trade_offers(Profession::Farmer);
    assert!(farmer.iter().any(|o| o.result_item == ITEM_CARROT));
    assert!(farmer.iter().any(|o| o.result_item == ITEM_MELON_SLICE));
    let cleric = trade_offers(Profession::Cleric);
    assert!(cleric.iter().any(|o| o.result_item == ITEM_GLASS_BOTTLE));
    assert!(cleric.iter().any(|o| o.result_item == ITEM_PUFFERFISH));
    // Na subdivisão em três papéis, a fonte procedural legada do
    // baiacu é o baú de suprimentos, não o de metais/tesouro.
    let reg = ItemRegistry::new();
    let mut found_puffer = false;
    for x in (0..4000).step_by(37) {
        let at=IVec3::new(x,40,x/3);
        let loot = chest_loot_role(SEED,ChestRole::ShipSupply,at,&reg);
        assert!(!structure_chest_loot(SEED,StructureKind::Shipwreck,at,&reg).iter().any(|s|s.item==ITEM_PUFFERFISH));
        if loot.iter().any(|s| s.item == ITEM_PUFFERFISH) {
            found_puffer = true;
            break;
        }
    }
    assert!(found_puffer, "baiacu aparece em baú de estrutura");
    // Verruga madura nasce na areia de almas da dimensão infernal.
    let mut found_wart = false;
    for cx in -4..=4 {
        for cz in -4..=4 {
            let chunk = generate_chunk_for(Dimension::Infernal, SEED, ChunkPos::new(cx, cz));
            for x in 0..16 {
                for z in 0..16 {
                    for y in 1..127 {
                        if chunk.get(x, y, z) == NETHER_WART_3
                            && chunk.get(x, y - 1, z) == SOUL_SAND
                        {
                            found_wart = true;
                        }
                    }
                }
            }
        }
    }
    assert!(found_wart, "verruga natural no infernal");
}

#[test]
fn hud_do_suporte_e_dos_efeitos() {
    let layout = brewing_layout(16.0 / 9.0);
    let center = |r: (f32, f32, f32, f32)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    assert_eq!(brewing_hit_test(&layout, center(layout.ingredient)), Some(BrewingHit::Ingredient));
    assert_eq!(brewing_hit_test(&layout, center(layout.fuel)), Some(BrewingHit::Fuel));
    for i in 0..3 {
        assert_eq!(
            brewing_hit_test(&layout, center(layout.bottles[i])),
            Some(BrewingHit::Bottle(i))
        );
    }
    assert_eq!(
        brewing_hit_test(&layout, center(layout.inventory[0])),
        Some(BrewingHit::Inventory(0))
    );
    let views = [EffectView {
        color: EffectKind::Speed.color(),
        amplifier: 1,
        remaining_secs: 95.0,
        name: EffectKind::Speed.name(),
    }];
    assert!(!build_effect_hud(16.0 / 9.0, &views, true).is_empty());
    assert!(build_effect_hud(16.0 / 9.0, &[], true).is_empty());
}

#[test]
fn save_v14_efeitos_e_suporte_nas_dimensoes() {
    assert_eq!(SAVE_VERSION, 16);
    let reg = ItemRegistry::new();
    let mut survival = SurvivalState::new();
    survival.effects.restore(EffectKind::Speed, 1, 73.5, 0.0);
    survival.effects.restore(EffectKind::Regeneration, 0, 30.0, 1.25);
    let player = PlayerSave::new(
        Vec3::new(8.5, 41.0, 8.5),
        0.0,
        0.0,
        Vec3::new(8.5, 41.0, 8.5),
        survival,
    );
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let mut brewing = HashMap::new();
    let mut stand = BrewingStandState::new();
    stand.ingredient = Some(stack(&reg, ITEM_SUGAR, 3));
    stand.fuel = Some(stack(&reg, ITEM_BLAZE_POWDER, 2));
    stand.bottles[0] = Some(stack(&reg, effect(EffectKind::Speed, PotionVariant::Base), 1));
    stand.fuel_charges = 17;
    stand.brew_remaining = 12.5;
    brewing.insert(IVec3::new(8, 41, 8), stand);
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: Some(&brewing),
        wither: None,
        beacons: None,
    };
    // Dimensão inativa também guarda o suporte dela.
    let infernal = World::new_dimension(SEED, Dimension::Infernal);
    let mut infernal_brewing = HashMap::new();
    let mut infernal_stand = BrewingStandState::new();
    infernal_stand.bottles[2] = Some(stack(&reg, ITEM_WATER_BOTTLE, 1));
    infernal_brewing.insert(IVec3::new(1, 50, 1), infernal_stand);
    let infernal_extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: Some(&infernal_brewing),
        wither: None,
        beacons: None,
    };
    let bytes = game_to_bytes_dimensions(
        SEED,
        &world,
        Some(&player),
        &extras,
        &[(&infernal, &infernal_extras)],
    );
    let loaded = game_from_bytes(&bytes).expect("save v14 carrega");
    let loaded_player = loaded.player.expect("jogador persiste");
    let speed = loaded_player
        .survival
        .effects
        .get(EffectKind::Speed)
        .expect("velocidade persiste");
    assert_eq!(speed.amplifier, 1);
    assert!((speed.remaining - 73.5).abs() < 0.01);
    let regen = loaded_player
        .survival
        .effects
        .get(EffectKind::Regeneration)
        .expect("regeneração persiste");
    assert!((regen.tick_accum - 1.25).abs() < 0.01, "resto do pulso persiste");
    let loaded_stand = loaded.brewing.get(&IVec3::new(8, 41, 8)).expect("suporte persiste");
    assert_eq!(loaded_stand.ingredient.unwrap().item, ITEM_SUGAR);
    assert_eq!(loaded_stand.fuel_charges, 17);
    assert!((loaded_stand.brew_remaining - 12.5).abs() < 0.01);
    assert_eq!(
        loaded_stand.bottles[0].unwrap().item,
        effect(EffectKind::Speed, PotionVariant::Base)
    );
    let other = loaded
        .others
        .iter()
        .find(|o| o.dimension == Dimension::Infernal)
        .expect("infernal inativo");
    assert!(other.brewing.contains_key(&IVec3::new(1, 50, 1)));
}
