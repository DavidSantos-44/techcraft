//! Saque das fortalezas: baús da fortaleza subterrânea (biblioteca,
//! corredor e altar) e da fortaleza infernal, determinístico por
//! seed e entregue uma única vez por baú (mesmo `StructureState`
//! das outras estruturas, persistido no save).
//!
//! A geração/carimbo das duas estruturas vive em `endgame.rs`
//! (sala do portal, corredores, torres de blaze, canteiros de
//! verruga); aqui ficam só as posições dos baús, as tabelas de
//! saque e a entrega. Quando a tabela vanilla dos arquivos do
//! jogador converte inteira (`stronghold_library`,
//! `stronghold_corridor`, `nether_bridge`), ela manda; senão vale
//! o sorteio próprio nos pesos aproximados do clássico. Os moldes
//! de enfeite olho (10% na biblioteca) e costela (~6,7% na
//! fortaleza infernal) só entram se a tabela vanilla já não os
//! trouxe — sem duplicar.
//!
//! Itens novos da faixa reservada 2400..=2499: conjunto de malha
//! (2400..=2403, saque/comércio, sem receita) e espada de ouro
//! (2404). Tiles placeholders no fim do atlas: 1188..=1192
//! (5 tiles; o coordenador desloca no merge se outra frente
//! ocupar a faixa). Nenhum bloco novo: verruga infernal
//! plantável/colhível e solo de almas já existiam.

use std::collections::HashMap;

use crate::chunk::ChunkPos;
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_APPLE, ITEM_BOOK, ITEM_BREAD, ITEM_CHAINMAIL_BOOTS,
    ITEM_CHAINMAIL_CHESTPLATE, ITEM_CHAINMAIL_HELMET, ITEM_CHAINMAIL_LEGGINGS, ITEM_COAL,
    ITEM_COMPASS, ITEM_DIAMOND, ITEM_DIAMOND_BOOTS, ITEM_DIAMOND_CHESTPLATE, ITEM_DIAMOND_HELMET,
    ITEM_DIAMOND_LEGGINGS, ITEM_ENCHANTED_BOOK, ITEM_ENDER_PEARL, ITEM_EYE_OF_ENDER,
    ITEM_FLINT_AND_STEEL, ITEM_GOLDEN_APPLE, ITEM_GOLDEN_BOOTS, ITEM_GOLDEN_CHESTPLATE,
    ITEM_GOLDEN_HELMET, ITEM_GOLDEN_LEGGINGS, ITEM_GOLDEN_SWORD, ITEM_GOLD_INGOT,
    ITEM_IRON_BOOTS, ITEM_IRON_CHESTPLATE, ITEM_IRON_HELMET, ITEM_IRON_INGOT, ITEM_IRON_LEGGINGS,
    ITEM_IRON_PICKAXE, ITEM_NETHER_WART, ITEM_OBSIDIAN, ITEM_PAPER, ITEM_REDSTONE, ITEM_SADDLE,
    ITEM_TREASURE_MAP, ITEM_TRIM_EYE, ITEM_TRIM_RIB,
};
use crate::math::IVec3;
use crate::storage::ChestState;
use crate::structures::StructureState;
use crate::world::World;

/// Tipo de baú das fortalezas (define a tabela de saque).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FortalezaChest {
    /// Salinha leste da fortaleza, entre as estantes.
    Biblioteca,
    /// Salinhas no fim dos corredores da fortaleza.
    Corredor,
    /// Canto da sala do portal final.
    Altar,
    /// Plataforma central da fortaleza infernal.
    Infernal,
}

impl FortalezaChest {
    fn salt(self) -> u64 {
        match self {
            FortalezaChest::Biblioteca => 0xB1B1_107E,
            FortalezaChest::Corredor => 0xC022_ED02,
            FortalezaChest::Altar => 0xA17A_2026,
            FortalezaChest::Infernal => 0x1AFE_2026,
        }
    }

    fn vanilla_kind(self) -> crate::vanilla_loot::ChestLootKind {
        use crate::vanilla_loot::ChestLootKind;
        match self {
            FortalezaChest::Biblioteca => ChestLootKind::StrongholdLibrary,
            // O baú do altar usa a tabela de corredor no clássico.
            FortalezaChest::Corredor | FortalezaChest::Altar => {
                ChestLootKind::StrongholdCorridor
            }
            FortalezaChest::Infernal => ChestLootKind::NetherBridge,
        }
    }
}

/// Baús da fortaleza subterrânea em coordenadas de mundo, na
/// mesma ordem do carimbo de `endgame::stronghold_placements`.
pub fn stronghold_chests(center: IVec3) -> [(IVec3, FortalezaChest); 5] {
    // Posições do carimbo expandido (endgame::fortaleza::baus);
    // o depósito sul usa a tabela de corredor.
    let at = |x: i32, y: i32, z: i32| IVec3::new(center.x + x, center.y + y, center.z + z);
    [
        (at(21, 1, 0), FortalezaChest::Biblioteca),
        (at(25, 1, 4), FortalezaChest::Biblioteca),
        (at(-24, 3, 0), FortalezaChest::Altar),
        (at(4, 1, 23), FortalezaChest::Corredor),
        (at(1, 1, -12), FortalezaChest::Corredor),
    ]
}

/// Baús da fortaleza infernal em coordenadas de mundo.
pub fn infernal_fortress_chests(center: IVec3) -> [(IVec3, FortalezaChest); 2] {
    [
        (IVec3::new(center.x, center.y + 1, center.z + 5), FortalezaChest::Infernal),
        (IVec3::new(center.x, center.y + 1, center.z - 5), FortalezaChest::Infernal),
    ]
}

fn splitmix(mut h: u64) -> u64 {
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Hash do baú: seed da dimensão + posição + tipo. É a única
/// fonte de aleatoriedade do saque (determinístico por seed).
fn chest_hash(seed: u64, kind: FortalezaChest, pos: IVec3) -> u64 {
    splitmix(
        seed ^ kind.salt().wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (pos.x as i64 as u64).wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ (pos.y as i64 as u64).wrapping_mul(0x8CB9_2C2D_33E4_7A5B)
            ^ (pos.z as i64 as u64).wrapping_mul(0x1656_6B61_9E37_79F9),
    )
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = splitmix(self.0.wrapping_add(0x9E37_79B9_7F4A_7C15));
        self.0
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo + 1) as u64) as i32
    }
}

/// Molde do baú, se o sorteio clássico cair: olho 10% na
/// biblioteca, costela ~6,7% na fortaleza infernal. Bits altos
/// do hash, como `ferraria::template_roll`, para não
/// correlacionar com os sorteios da tabela.
fn template_for(kind: FortalezaChest, hash: u64) -> Option<ItemId> {
    match kind {
        FortalezaChest::Biblioteca if crate::ferraria::template_roll(hash, 10) => {
            Some(ITEM_TRIM_EYE)
        }
        // 6,7% não cabe no percent inteiro do template_roll.
        FortalezaChest::Infernal if (hash >> 40) % 1000 < 67 => Some(ITEM_TRIM_RIB),
        _ => None,
    }
}

/// Saque de um baú das fortalezas: tabela vanilla dos arquivos
/// do jogador quando converte inteira e não vem vazia; senão
/// sorteio próprio. O molde clássico entra por cima nos dois
/// caminhos, só se ainda não estiver no saque.
pub fn chest_loot(
    seed: u64,
    kind: FortalezaChest,
    pos: IVec3,
    registry: &ItemRegistry,
) -> Vec<ItemStack> {
    let hash = chest_hash(seed, kind, pos);
    let mut loot = vanilla_loot(kind, hash, registry)
        .unwrap_or_else(|| own_loot(kind, hash, registry));
    if let Some(template) = template_for(kind, hash) {
        if !loot.iter().any(|stack| stack.item == template) {
            loot.push(ItemStack::new(registry, template, 1));
        }
    }
    loot.truncate(27);
    loot
}

fn vanilla_loot(
    kind: FortalezaChest,
    hash: u64,
    registry: &ItemRegistry,
) -> Option<Vec<ItemStack>> {
    let data = crate::vanilla_data::global()?;
    let loot = data.chest_loot_roll(kind.vanilla_kind(), hash, registry)?;
    (!loot.is_empty()).then_some(loot)
}

/// Sorteio próprio: (item, peso, min, max) por tipo de baú,
/// pesos aproximados das tabelas clássicas com os itens que o
/// jogo tem. Equipamento repetido na tabela = peça sorteada.
fn own_loot(kind: FortalezaChest, hash: u64, registry: &ItemRegistry) -> Vec<ItemStack> {
    const BIBLIOTECA: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_PAPER, 20, 2, 7),
        (ITEM_BOOK, 20, 1, 3),
        (ITEM_ENCHANTED_BOOK, 10, 1, 1),
        (ITEM_COMPASS, 5, 1, 1),
        (ITEM_TREASURE_MAP, 5, 1, 1),
        (ITEM_APPLE, 5, 1, 3),
        (ITEM_BREAD, 5, 1, 3),
    ];
    const CORREDOR: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_APPLE, 15, 1, 3),
        (ITEM_BREAD, 15, 1, 3),
        (ITEM_COAL, 10, 3, 8),
        (ITEM_REDSTONE, 10, 4, 9),
        (ITEM_IRON_INGOT, 10, 1, 5),
        (ITEM_GOLD_INGOT, 5, 1, 3),
        (ITEM_IRON_PICKAXE, 5, 1, 1),
        (ITEM_IRON_HELMET, 5, 1, 1),
        (ITEM_IRON_CHESTPLATE, 5, 1, 1),
        (ITEM_IRON_LEGGINGS, 5, 1, 1),
        (ITEM_IRON_BOOTS, 5, 1, 1),
        (ITEM_CHAINMAIL_HELMET, 3, 1, 1),
        (ITEM_CHAINMAIL_CHESTPLATE, 3, 1, 1),
        (ITEM_CHAINMAIL_LEGGINGS, 3, 1, 1),
        (ITEM_CHAINMAIL_BOOTS, 3, 1, 1),
        (ITEM_ENDER_PEARL, 3, 1, 2),
        (ITEM_EYE_OF_ENDER, 1, 1, 1),
    ];
    const ALTAR: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_ENDER_PEARL, 10, 1, 2),
        (ITEM_EYE_OF_ENDER, 2, 1, 1),
        (ITEM_ENCHANTED_BOOK, 5, 1, 1),
        (ITEM_IRON_CHESTPLATE, 5, 1, 1),
        (ITEM_CHAINMAIL_CHESTPLATE, 3, 1, 1),
        (ITEM_GOLDEN_APPLE, 2, 1, 1),
        (ITEM_APPLE, 10, 1, 3),
        (ITEM_BREAD, 10, 1, 3),
        (ITEM_REDSTONE, 10, 4, 9),
        (ITEM_IRON_INGOT, 10, 1, 5),
    ];
    const INFERNAL: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_SADDLE, 10, 1, 1),
        (ITEM_GOLDEN_HELMET, 5, 1, 1),
        (ITEM_GOLDEN_CHESTPLATE, 5, 1, 1),
        (ITEM_GOLDEN_LEGGINGS, 5, 1, 1),
        (ITEM_GOLDEN_BOOTS, 5, 1, 1),
        (ITEM_DIAMOND_HELMET, 2, 1, 1),
        (ITEM_DIAMOND_CHESTPLATE, 2, 1, 1),
        (ITEM_DIAMOND_LEGGINGS, 2, 1, 1),
        (ITEM_DIAMOND_BOOTS, 2, 1, 1),
        (ITEM_GOLDEN_SWORD, 5, 1, 1),
        (ITEM_FLINT_AND_STEEL, 5, 1, 1),
        (ITEM_NETHER_WART, 5, 3, 7),
        (ITEM_GOLD_INGOT, 10, 1, 3),
        (ITEM_IRON_INGOT, 10, 1, 5),
        (ITEM_OBSIDIAN, 5, 2, 4),
        (ITEM_DIAMOND, 2, 1, 3),
    ];
    let (table, rolls_lo, rolls_hi) = match kind {
        FortalezaChest::Biblioteca => (BIBLIOTECA, 4, 7),
        FortalezaChest::Corredor => (CORREDOR, 2, 5),
        FortalezaChest::Altar => (ALTAR, 2, 4),
        FortalezaChest::Infernal => (INFERNAL, 2, 5),
    };
    let total: u64 = table.iter().map(|entry| entry.1).sum();
    let mut rng = Rng(hash);
    let rolls = rng.range(rolls_lo, rolls_hi);
    let mut loot = Vec::new();
    for _ in 0..rolls {
        let mut pick = rng.next() % total;
        for &(item, weight, lo, hi) in table {
            if pick < weight {
                let count = lo + (rng.next() % (hi - lo + 1) as u64) as u8;
                loot.push(ItemStack::new(registry, item, count));
                break;
            }
            pick -= weight;
        }
    }
    loot
}

/// Entrega o saque dos baús listados perto do jogador, uma
/// única vez por baú. Baú quebrado antes de abrir marca como
/// entregue (não reenche); chunk não carregado não marca.
#[allow(clippy::too_many_arguments)]
fn deliver(
    seed: u64,
    chests_list: &[(IVec3, FortalezaChest)],
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_x: f32,
    player_z: f32,
    chest_changed: &mut impl FnMut(IVec3),
) -> usize {
    let mut delivered_now = 0;
    for &(pos, kind) in chests_list {
        if state.delivered.contains(&pos) {
            continue;
        }
        let dx = pos.x as f32 - player_x;
        let dz = pos.z as f32 - player_z;
        if dx * dx + dz * dz > 64.0 * 64.0 {
            continue;
        }
        if world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_none() {
            continue;
        }
        state.delivered.insert(pos);
        if crate::block::is_chest(world.get_block(pos)) {
            let entry = chests.entry(pos).or_default();
            for (slot, stack) in entry
                .slots
                .iter_mut()
                .zip(chest_loot(seed, kind, pos, registry))
            {
                *slot = Some(stack);
            }
            delivered_now += 1;
            chest_changed(pos);
        }
    }
    delivered_now
}

/// Saque dos baús das 18 fortalezas subterrâneas perto do
/// jogador (seed base, dimensão principal).
#[allow(clippy::too_many_arguments)]
pub fn activate_stronghold_chests(
    base_seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_x: f32,
    player_z: f32,
    mut chest_changed: impl FnMut(IVec3),
) -> usize {
    let mut delivered_now = 0;
    for center in crate::endgame::fortaleza::centros(base_seed) {
        delivered_now += deliver(
            base_seed,
            &stronghold_chests(center),
            world,
            chests,
            state,
            registry,
            player_x,
            player_z,
            &mut chest_changed,
        );
    }
    delivered_now
}

/// Saque dos baús da fortaleza infernal perto do jogador
/// (seed derivada da dimensão infernal).
#[allow(clippy::too_many_arguments)]
pub fn activate_infernal_fortress_chests(
    infernal_seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_x: f32,
    player_z: f32,
    mut chest_changed: impl FnMut(IVec3),
) -> usize {
    let center = crate::endgame::infernal_fortress_center(infernal_seed);
    deliver(
        infernal_seed,
        &infernal_fortress_chests(center),
        world,
        chests,
        state,
        registry,
        player_x,
        player_z,
        &mut chest_changed,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{CHEST, NETHER_WART_3, SOUL_SAND};
    use crate::dimension::Dimension;
    use crate::item::ArmorSlot;

    fn has(loot: &[ItemStack], item: ItemId) -> bool {
        loot.iter().any(|stack| stack.item == item)
    }

    #[test]
    fn saque_deterministico_e_nao_vazio() {
        let registry = ItemRegistry::new();
        for kind in [
            FortalezaChest::Biblioteca,
            FortalezaChest::Corredor,
            FortalezaChest::Altar,
            FortalezaChest::Infernal,
        ] {
            for seed in 0..60u64 {
                let pos = IVec3::new(seed as i32 * 37 - 500, 45, seed as i32 * 91 - 900);
                let a = chest_loot(seed, kind, pos, &registry);
                let b = chest_loot(seed, kind, pos, &registry);
                assert_eq!(a, b, "{kind:?} seed {seed}: saque não determinístico");
                assert!(!a.is_empty() && a.len() <= 27, "{kind:?} seed {seed}");
                for stack in &a {
                    assert!(registry.get(stack.item).is_some());
                    assert!(stack.count >= 1);
                }
            }
        }
        // Seeds diferentes mudam o saque (não é tabela fixa).
        let pos = IVec3::new(21, 45, 0);
        let variants: std::collections::HashSet<Vec<(u16, u8)>> = (0..40u64)
            .map(|seed| {
                chest_loot(seed, FortalezaChest::Corredor, pos, &registry)
                    .iter()
                    .map(|s| (s.item.0, s.count))
                    .collect()
            })
            .collect();
        assert!(variants.len() > 20, "saque quase fixo: {} variantes", variants.len());
    }

    #[test]
    fn moldes_nas_faixas_classicas() {
        let registry = ItemRegistry::new();
        // Olho ~10% só na biblioteca; costela ~6,7% só na infernal.
        let olho = (0..1000u64)
            .filter(|&seed| {
                has(
                    &chest_loot(seed, FortalezaChest::Biblioteca, IVec3::new(21, 45, 0), &registry),
                    ITEM_TRIM_EYE,
                )
            })
            .count();
        assert!((60..=150).contains(&olho), "molde olho fora da faixa ~10%: {olho}/1000");
        let costela = (0..1000u64)
            .filter(|&seed| {
                has(
                    &chest_loot(seed, FortalezaChest::Infernal, IVec3::new(0, 141, 5), &registry),
                    ITEM_TRIM_RIB,
                )
            })
            .count();
        assert!((35..=110).contains(&costela), "molde costela fora da faixa ~6,7%: {costela}/1000");
        // Corredor/altar não têm molde próprio.
        for seed in 0..200u64 {
            for kind in [FortalezaChest::Corredor, FortalezaChest::Altar] {
                let loot = chest_loot(seed, kind, IVec3::new(2, 45, -22), &registry);
                assert!(!has(&loot, ITEM_TRIM_EYE) && !has(&loot, ITEM_TRIM_RIB));
            }
        }
        // Nunca dois moldes iguais no mesmo baú (sem duplicar).
        for seed in 0..1000u64 {
            let loot = chest_loot(seed, FortalezaChest::Biblioteca, IVec3::new(21, 45, 0), &registry);
            assert!(loot.iter().filter(|s| s.item == ITEM_TRIM_EYE).count() <= 1);
            let loot = chest_loot(seed, FortalezaChest::Infernal, IVec3::new(0, 141, 5), &registry);
            assert!(loot.iter().filter(|s| s.item == ITEM_TRIM_RIB).count() <= 1);
        }
    }

    #[test]
    fn itens_classicos_aparecem_nas_tabelas() {
        let registry = ItemRegistry::new();
        let seen = |kind: FortalezaChest, pos: IVec3| {
            let mut items = std::collections::HashSet::new();
            for seed in 0..400u64 {
                for stack in chest_loot(seed, kind, pos, &registry) {
                    items.insert(stack.item);
                }
            }
            items
        };
        let biblioteca = seen(FortalezaChest::Biblioteca, IVec3::new(21, 45, 0));
        for item in [ITEM_ENCHANTED_BOOK, ITEM_PAPER, ITEM_COMPASS, ITEM_TREASURE_MAP] {
            assert!(biblioteca.contains(&item), "biblioteca sem {item:?}");
        }
        let corredor = seen(FortalezaChest::Corredor, IVec3::new(2, 45, -22));
        for item in [
            ITEM_APPLE,
            ITEM_BREAD,
            ITEM_IRON_PICKAXE,
            ITEM_IRON_CHESTPLATE,
            ITEM_CHAINMAIL_CHESTPLATE,
            ITEM_ENDER_PEARL,
            ITEM_EYE_OF_ENDER,
        ] {
            assert!(corredor.contains(&item), "corredor sem {item:?}");
        }
        let infernal = seen(FortalezaChest::Infernal, IVec3::new(0, 141, 5));
        for item in [
            ITEM_SADDLE,
            ITEM_GOLDEN_CHESTPLATE,
            ITEM_DIAMOND_CHESTPLATE,
            ITEM_GOLDEN_SWORD,
            ITEM_FLINT_AND_STEEL,
            ITEM_NETHER_WART,
            ITEM_GOLD_INGOT,
            ITEM_IRON_INGOT,
            ITEM_OBSIDIAN,
            ITEM_DIAMOND,
        ] {
            assert!(infernal.contains(&item), "infernal sem {item:?}");
        }
    }

    #[test]
    fn conjunto_de_malha_e_espada_de_ouro_registrados() {
        let registry = ItemRegistry::new();
        let esperado = [
            (ITEM_CHAINMAIL_HELMET, ArmorSlot::Helmet, 2, 165),
            (ITEM_CHAINMAIL_CHESTPLATE, ArmorSlot::Chestplate, 5, 240),
            (ITEM_CHAINMAIL_LEGGINGS, ArmorSlot::Leggings, 4, 225),
            (ITEM_CHAINMAIL_BOOTS, ArmorSlot::Boots, 1, 195),
        ];
        for (id, slot, points, durability) in esperado {
            let def = registry.get(id).expect("peça de malha registrada");
            let armor = def.armor.expect("malha é armadura");
            assert_eq!((armor.slot, armor.points, armor.max_durability), (slot, points, durability));
            assert!(crate::ferraria::is_trimmable_item(id), "malha aceita enfeite");
            // Reparo clássico da malha: lingote de ferro.
            let stack = ItemStack::new(&registry, id, 1);
            assert_eq!(
                crate::enchant::repair_material(stack, &registry),
                Some(ITEM_IRON_INGOT)
            );
        }
        let sword = registry.get(ITEM_GOLDEN_SWORD).expect("espada de ouro registrada");
        let tool = sword.tool.expect("espada é ferramenta");
        assert_eq!(tool.max_durability, 32);
        assert_eq!(tool.attack_damage, 4.0);
        assert_eq!(
            crate::enchant::repair_material(ItemStack::new(&registry, ITEM_GOLDEN_SWORD, 1), &registry),
            Some(ITEM_GOLD_INGOT)
        );
        // IDs na faixa reservada e tiles no fim do atlas da base.
        assert_eq!(ITEM_CHAINMAIL_HELMET.0, 2400);
        assert_eq!(ITEM_GOLDEN_SWORD.0, 2404);
        assert_eq!(crate::texture::TILE_CHAINMAIL_HELMET, (1188+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::TILE_FORTALEZAS_LAST, (1192+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258)
    }

    #[test]
    fn carimbo_tem_baus_e_canteiro_de_verruga() {
        let seed = 42u64;
        let center = crate::endgame::stronghold_centers(seed)[0];
        let placements: HashMap<IVec3, crate::block::BlockId> =
            crate::endgame::stronghold_placements(seed, center).into_iter().collect();
        for (pos, _) in stronghold_chests(center) {
            assert_eq!(placements.get(&pos), Some(&CHEST), "baú {pos:?} fora do carimbo");
        }
        let infernal_seed = Dimension::Infernal.seed_for(seed);
        let center = crate::endgame::infernal_fortress_center(infernal_seed);
        let placements: HashMap<IVec3, crate::block::BlockId> =
            crate::endgame::infernal_fortress_placements(center).into_iter().collect();
        for (pos, _) in infernal_fortress_chests(center) {
            assert_eq!(placements.get(&pos), Some(&CHEST), "baú {pos:?} fora do carimbo");
        }
        // Canteiros: 14 solos de almas com verruga, parte madura.
        let soul = placements.values().filter(|&&b| b == SOUL_SAND).count();
        let mature = placements.values().filter(|&&b| b == NETHER_WART_3).count();
        assert_eq!(soul, 14);
        assert!(mature >= 6, "verruga madura no canteiro: {mature}");
    }

    #[test]
    fn ativacao_entrega_uma_vez_sem_duplicar() {
        let registry = ItemRegistry::new();
        // Fortaleza subterrânea: mundo com o carimbo aplicado.
        let seed = 42u64;
        let center = crate::endgame::stronghold_centers(seed)[0];
        let mut world = World::new(seed);
        for (pos, id) in crate::endgame::stronghold_placements(seed, center) {
            world.ensure_chunk(ChunkPos::from_world(pos.x, pos.z));
            world.set_block_quiet(pos, id);
        }
        let mut chests: HashMap<IVec3, ChestState> = HashMap::new();
        let mut state = StructureState::default();
        let delivered = activate_stronghold_chests(
            seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            center.x as f32,
            center.z as f32,
            |_| {},
        );
        assert_eq!(delivered, 5, "5 baús da fortaleza perto do centro");
        for (pos, kind) in stronghold_chests(center) {
            let entry = chests.get(&pos).expect("baú com saque");
            let filled: Vec<ItemStack> = entry.slots.iter().flatten().copied().collect();
            assert_eq!(filled, chest_loot(seed, kind, pos, &registry));
        }
        // Segunda ativação não duplica nem reenche.
        let snapshot = chests.clone();
        let again = activate_stronghold_chests(
            seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            center.x as f32,
            center.z as f32,
            |_| {},
        );
        assert_eq!(again, 0);
        assert_eq!(chests.len(), snapshot.len());
        for (pos, entry) in &snapshot {
            assert_eq!(chests[pos].slots, entry.slots);
        }

        // Fortaleza infernal: idem, 2 baús.
        let infernal_seed = Dimension::Infernal.seed_for(seed);
        let center = crate::endgame::infernal_fortress_center(infernal_seed);
        let mut world = World::new(infernal_seed);
        for (pos, id) in crate::endgame::infernal_fortress_placements(center) {
            world.ensure_chunk(ChunkPos::from_world(pos.x, pos.z));
            world.set_block_quiet(pos, id);
        }
        let mut chests: HashMap<IVec3, ChestState> = HashMap::new();
        let mut state = StructureState::default();
        let delivered = activate_infernal_fortress_chests(
            infernal_seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            center.x as f32,
            center.z as f32,
            |_| {},
        );
        assert_eq!(delivered, 2);
        let again = activate_infernal_fortress_chests(
            infernal_seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            center.x as f32,
            center.z as f32,
            |_| {},
        );
        assert_eq!(again, 0);
        for (pos, kind) in infernal_fortress_chests(center) {
            let filled: Vec<ItemStack> =
                chests[&pos].slots.iter().flatten().copied().collect();
            assert_eq!(filled, chest_loot(infernal_seed, kind, pos, &registry));
        }
    }

    #[test]
    fn bau_quebrado_antes_de_abrir_nao_reenche() {
        let registry = ItemRegistry::new();
        let seed = 7u64;
        let center = crate::endgame::stronghold_centers(seed)[0];
        let mut world = World::new(seed);
        for (pos, id) in crate::endgame::stronghold_placements(seed, center) {
            world.ensure_chunk(ChunkPos::from_world(pos.x, pos.z));
            world.set_block_quiet(pos, id);
        }
        // Quebra o baú da biblioteca antes da entrega.
        let (library, _) = stronghold_chests(center)[0];
        world.set_block_quiet(library, crate::block::AIR);
        let mut chests: HashMap<IVec3, ChestState> = HashMap::new();
        let mut state = StructureState::default();
        let delivered = activate_stronghold_chests(
            seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            center.x as f32,
            center.z as f32,
            |_| {},
        );
        assert_eq!(delivered, 4);
        assert!(!chests.contains_key(&library));
        // Recolocar baú no mesmo lugar não reenche.
        world.set_block_quiet(library, CHEST);
        let again = activate_stronghold_chests(
            seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            center.x as f32,
            center.z as f32,
            |_| {},
        );
        assert_eq!(again, 0);
        assert!(!chests.contains_key(&library));
    }
    #[test]
    fn verruga_do_canteiro_colhe_replanta_e_cresce() {
        // A verruga já era plantável/colhível (farming.rs); o
        // canteiro da fortaleza infernal fecha o ciclo no local.
        let registry = ItemRegistry::new();
        let infernal_seed = Dimension::Infernal.seed_for(42);
        let center = crate::endgame::infernal_fortress_center(infernal_seed);
        let mut world = World::new(infernal_seed);
        for (pos, id) in crate::endgame::infernal_fortress_placements(center) {
            world.ensure_chunk(ChunkPos::from_world(pos.x, pos.z));
            world.set_block_quiet(pos, id);
        }
        // Colhe uma madura do canteiro: rende 2-4 verrugas.
        let mature = IVec3::new(center.x - 3, center.y + 1, center.z + 6);
        assert_eq!(world.get_block(mature), NETHER_WART_3);
        let drops = crate::farming::crop_drops(NETHER_WART_3, mature, &registry);
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].item, ITEM_NETHER_WART);
        assert!((2..=4).contains(&drops[0].count), "colheita madura: {}", drops[0].count);
        world.set_block_quiet(mature, crate::block::AIR);
        // Replanta sobre o solo de almas e cresce sem luz.
        assert!(crate::farming::plant_crop(&mut world, mature, ITEM_NETHER_WART));
        assert_eq!(world.get_block(mature), crate::block::NETHER_WART_0);
        let mut rng = crate::farming::FarmRng::new(1234);
        for _ in 0..20000 {
            crate::farming::random_tick(&mut world, mature, 64, &mut rng);
            if world.get_block(mature) == NETHER_WART_3 {
                break;
            }
        }
        assert_eq!(world.get_block(mature), NETHER_WART_3, "verruga replantada amadurece");
        // Sem solo de almas não planta.
        let fora = IVec3::new(center.x, center.y + 1, center.z + 3);
        world.set_block_quiet(fora, crate::block::AIR);
        assert!(!crate::farming::plant_crop(&mut world, fora, ITEM_NETHER_WART));
    }
    #[test]
    fn malha_e_espada_de_ouro_sobrevivem_ao_save() {
        use crate::save::{self, SaveExtras};
        let registry = ItemRegistry::new();
        let mut world = World::new(99);
        let pos = IVec3::new(8, 160, 8);
        world.ensure_chunk(ChunkPos::from_world(pos.x, pos.z));
        world.set_block_quiet(pos, CHEST);
        let mut chest = ChestState::new();
        chest.slots[0] = Some(ItemStack::new(&registry, ITEM_CHAINMAIL_CHESTPLATE, 1));
        chest.slots[1] = Some(ItemStack::new(&registry, ITEM_GOLDEN_SWORD, 1));
        chest.slots[2] = Some(ItemStack::new(&registry, ITEM_TRIM_EYE, 1));
        let chests = HashMap::from([(pos, chest)]);
        let (furnaces, buttons, enchanting, anvils) =
            (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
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
            brewing: None,
            wither: None,
            beacons: None,
        };
        let bytes = save::game_to_bytes_dimensions(99, &world, None, &extras, &[]);
        let back = save::game_from_bytes(&bytes).expect("save reabre");
        let entry = &back.chests[&pos];
        assert_eq!(entry.slots[0].map(|s| s.item), Some(ITEM_CHAINMAIL_CHESTPLATE));
        assert_eq!(entry.slots[1].map(|s| s.item), Some(ITEM_GOLDEN_SWORD));
        assert_eq!(entry.slots[2].map(|s| s.item), Some(ITEM_TRIM_EYE));
    }
}
