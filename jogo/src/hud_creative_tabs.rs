//! Categorias do Criativo conforme o Java, para os itens que existem no jogo.
use super::{creative_offers, CreativeOffer, Rect};
use crate::block::ToolKind;
use crate::item::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CreativeTab {
    #[default]
    Building,
    Colored,
    Natural,
    Functional,
    Redstone,
    Search,
    Tools,
    Combat,
    Food,
    Ingredients,
    #[cfg(feature="qa-spawn-egg-catalog")] SpawnEggs,
    Personal,
}

pub const CREATIVE_TABS: [CreativeTab; 11+cfg!(feature="qa-spawn-egg-catalog") as usize] = [
    CreativeTab::Building, CreativeTab::Colored, CreativeTab::Natural, CreativeTab::Functional,
    CreativeTab::Redstone, CreativeTab::Search, CreativeTab::Tools, CreativeTab::Combat,
    CreativeTab::Food, CreativeTab::Ingredients, #[cfg(feature="qa-spawn-egg-catalog")] CreativeTab::SpawnEggs, CreativeTab::Personal,
];

impl CreativeTab {
    pub fn position(self) -> (usize, usize) {
        match self {
            Self::Building => (0, 0), Self::Colored => (0, 1), Self::Natural => (0, 2),
            Self::Functional => (0, 3), Self::Redstone => (0, 4), Self::Search => (0, 6),
            Self::Tools => (1, 0), Self::Combat => (1, 1), Self::Food => (1, 2),
            Self::Ingredients => (1, 3), #[cfg(feature="qa-spawn-egg-catalog")] Self::SpawnEggs=>(1,4), Self::Personal => (1, 6),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Building => "Blocos de construção", Self::Colored => "Blocos coloridos",
            Self::Natural => "Blocos naturais", Self::Functional => "Blocos funcionais",
            Self::Redstone => "Blocos de redstone", Self::Search => "Buscar itens",
            Self::Tools => "Ferramentas e utilidades", Self::Combat => "Combate",
            Self::Food => "Comidas e bebidas", Self::Ingredients => "Ingredientes",
            #[cfg(feature="qa-spawn-egg-catalog")] Self::SpawnEggs=>"Ovos de geração",
            Self::Personal => "Inventário pessoal",
        }
    }

    pub fn icon(self) -> ItemId {
        match self {
            Self::Building => ITEM_STONE_BRICKS, Self::Colored => ITEM_WOOL,
            Self::Natural => ITEM_GRASS, Self::Functional => ITEM_CRAFTING_TABLE,
            Self::Redstone => ITEM_REDSTONE, Self::Search => ITEM_COMPASS,
            Self::Tools => ITEM_DIAMOND_PICKAXE, Self::Combat => ITEM_DIAMOND_SWORD,
            Self::Food => ITEM_GOLDEN_APPLE, Self::Ingredients => ITEM_IRON_INGOT,
            #[cfg(feature="qa-spawn-egg-catalog")] Self::SpawnEggs=>crate::spawn_egg::PIG,
            Self::Personal => ITEM_CHEST,
        }
    }

    pub fn rect(self, panel: Rect) -> Rect {
        let (row, col) = self.position();
        let pitch = (panel.2 - panel.0) / 7.;
        let x = panel.0 + col as f32 * pitch + pitch * 0.03;
        let h = 0.137_f32.min((1.0 - panel.3).min(panel.1 + 1.0) - 0.006).max(0.0);
        let y = if row == 0 { panel.3 } else { panel.1 - h };
        (x, y, x + pitch * 0.94, y + h)
    }
}

pub fn creative_tab_hit(panel: Rect, point: (f32, f32)) -> Option<CreativeTab> {
    CREATIVE_TABS.into_iter().find(|tab| {
        let r = tab.rect(panel);
        r.3 > r.1 && point.0 >= r.0 && point.0 <= r.2 && point.1 >= r.1 && point.1 <= r.3
    })
}

fn belongs(tab: CreativeTab, def: &ItemDef) -> bool {
    use CreativeTab::*;
    #[cfg(feature="qa-spawn-egg-catalog")] if crate::spawn_egg::catalog_by_item(def.id).is_some(){return matches!(tab,SpawnEggs|Search)}
    #[cfg(feature="qa-spawn-egg-catalog")] if tab==SpawnEggs{return false}
    let possible_keys = crate::vanilla_data::vanilla_keys_for(def.name).unwrap_or_default();
    let has = |f: fn(&str) -> bool| possible_keys.iter().any(|key|
        key.rsplit('.').next().is_some_and(f));
    let id = def.id;
    let is_block = def.places.is_some();
    let colored = matches!(id, ITEM_WOOL | ITEM_GLASS | ITEM_MAGENTA_GLASS | ITEM_BED)
        || is_block && has(|k| k.ends_with("_wool") || k.ends_with("stained_glass")
            || k.ends_with("_carpet") || k.ends_with("_concrete") || k.ends_with("_terracotta")
            || k.ends_with("_banner") || k.ends_with("_bed"));
    let wood = matches!(id, ITEM_LOG | ITEM_SPRUCE_LOG | ITEM_JUNGLE_LOG | ITEM_ACACIA_LOG
        | ITEM_DARK_OAK_LOG | ITEM_CRIMSON_STEM | ITEM_PALE_OAK_LOG);
    let natural = wood || id==crate::dye_palette::COCOA_BEANS_ITEM || id==crate::dye_palette::DANDELION_ITEM || matches!(id, ITEM_GRASS | ITEM_DIRT | ITEM_STONE | ITEM_DEEPSLATE
        | ITEM_SAND | ITEM_GRAVEL | ITEM_OBSIDIAN | ITEM_NETHERRACK | ITEM_SOUL_SAND
        | ITEM_MAGMA | ITEM_VOID_STONE | ITEM_SNOW_BLOCK | ITEM_ICE | ITEM_SNOWBALL
        | ITEM_LEAVES | ITEM_SPRUCE_LEAVES | ITEM_JUNGLE_LEAVES | ITEM_ACACIA_LEAVES
        | ITEM_DARK_OAK_LEAVES | ITEM_CRIMSON_LEAVES | ITEM_SUGAR_CANE | ITEM_CACTUS
        | ITEM_DEAD_BUSH | ITEM_TALL_GRASS | ITEM_FLOWER | ITEM_SAPLING | ITEM_SEEDS
        | ITEM_PUMPKIN_SEEDS | ITEM_MELON_SEEDS | ITEM_BEETROOT_SEEDS | ITEM_NETHER_WART
        | ITEM_INFERNAL_FUNGUS | ITEM_BROWN_MUSHROOM | ITEM_RED_MUSHROOM | ITEM_MELON_BLOCK
        | ITEM_PUMPKIN | ITEM_CHORUS_STEM | ITEM_CHORUS_FLOWER | ITEM_BLAZE_SPAWNER
        | ITEM_SMOOTH_BASALT | ITEM_CALCITE | ITEM_AMETHYST_BLOCK | ITEM_DRIPSTONE_BLOCK
        | ITEM_POINTED_DRIPSTONE | ITEM_MOSS_BLOCK | ITEM_MOSS_CARPET | ITEM_ROOTED_DIRT
        | ITEM_HANGING_ROOTS | ITEM_AZALEA | ITEM_FLOWERING_AZALEA | ITEM_BIG_DRIPLEAF
        | ITEM_BLACKSTONE | ITEM_BASALT | ITEM_GILDED_BLACKSTONE
        | ITEM_SMALL_DRIPLEAF | ITEM_SPORE_BLOSSOM | ITEM_AMETHYST_CLUSTER
        | crate::item::ITEM_SPONGE | crate::item::ITEM_WET_SPONGE
        | ITEM_PALE_OAK_LEAVES | ITEM_PALE_MOSS_BLOCK | ITEM_CREAKING_HEART
        | crate::item::ITEM_PALE_HANGING_MOSS | crate::item::ITEM_PALE_MOSS_CARPET
        | crate::item::ITEM_CLOSED_EYEBLOSSOM | crate::item::ITEM_OPEN_EYEBLOSSOM
        | crate::item::ITEM_PALE_OAK_SAPLING | crate::item::ITEM_RESIN_CLUMP
        | ITEM_SNIFFER_EGG | ITEM_TORCHFLOWER_SEEDS | ITEM_TORCHFLOWER
        | ITEM_PITCHER_POD | ITEM_PITCHER_PLANT)
        || is_block && has(|k| k.ends_with("_ore") || k.ends_with("_leaves")
            || k.ends_with("_sapling") || k.starts_with("raw_") && k.ends_with("_block"));
    let redstone = matches!(id, ITEM_REDSTONE | ITEM_REDSTONE_TORCH | ITEM_LEVER | ITEM_STONE_BUTTON
        | ITEM_REDSTONE_LAMP | ITEM_PISTON | ITEM_REPEATER | ITEM_COMPARATOR | ITEM_OBSERVER | ITEM_DROPPER | ITEM_DISPENSER | ITEM_HOPPER | ITEM_NOTE_BLOCK
        | ITEM_TNT | ITEM_PRESSURE_PLATE | ITEM_POWERED_RAIL | ITEM_DETECTOR_RAIL | ITEM_ACTIVATOR_RAIL
        | ITEM_WOODEN_DOOR | ITEM_OAK_TRAPDOOR | ITEM_OAK_FENCE_GATE | ITEM_RAIL
        | crate::item::ITEM_PALE_OAK_DOOR | crate::item::ITEM_PALE_OAK_TRAPDOOR
        | crate::item::ITEM_PALE_OAK_FENCE_GATE | crate::item::ITEM_PALE_OAK_BUTTON
        | crate::item::ITEM_PALE_OAK_PRESSURE_PLATE)
        || matches!(crate::cobre::item_info(id),
            Some((crate::cobre::Familia::Lampada
                | crate::cobre::Familia::Porta
                | crate::cobre::Familia::Alcapao, _, _)))
        || id == crate::cobre::ITEM_PARA_RAIOS;
    let utility = def.tool.is_some_and(|t| t.kind != ToolKind::Sword)
        || matches!(id, ITEM_BUCKET | ITEM_WATER_BUCKET | ITEM_LAVA_BUCKET | ITEM_COD_BUCKET | ITEM_SALMON_BUCKET | ITEM_PUFFERFISH_BUCKET | ITEM_TROPICAL_FISH_BUCKET
        | ITEM_FISHING_ROD | ITEM_COMPASS | ITEM_ELYTRA | ITEM_FIREWORK_ROCKET | ITEM_SADDLE
        | ITEM_SPYGLASS
        | ITEM_OAK_BOAT | ITEM_MINECART | ITEM_RAIL | ITEM_POWERED_RAIL | ITEM_DETECTOR_RAIL
        | ITEM_ACTIVATOR_RAIL | ITEM_ENDER_PEARL | ITEM_EYE_OF_ENDER);
    let combat = crate::tipped_arrow::definition(id).is_some() || def.armor.is_some() || def.tool.is_some_and(|t| matches!(t.kind, ToolKind::Sword | ToolKind::Axe))
        || matches!(id, ITEM_BOW | ITEM_ARROW | ITEM_SHIELD | ITEM_LEATHER_HORSE_ARMOR
        | ITEM_IRON_HORSE_ARMOR | ITEM_GOLDEN_HORSE_ARMOR | ITEM_DIAMOND_HORSE_ARMOR | ITEM_WOLF_ARMOR
        | ITEM_TNT | ITEM_END_CRYSTAL | ITEM_SNOWBALL | ITEM_FIREWORK_ROCKET
        | crate::item::ITEM_TOTEM);
    let drink = id == ITEM_MILK_BUCKET || crate::alchemy::is_potion(id);
    let food = def.food.is_some() || drink || matches!(id, ITEM_CAKE);
    let function = matches!(id, ITEM_CHEST | ITEM_ENDER_CHEST | ITEM_CRAFTING_TABLE | ITEM_FURNACE
        | ITEM_SMOKER | ITEM_CAMPFIRE | ITEM_TORCH | ITEM_LANTERN | ITEM_SOUL_LANTERN | ITEM_END_ROD | ITEM_BOOKSHELF
        | ITEM_ENCHANTING_TABLE | ITEM_ANVIL | ITEM_LADDER | ITEM_BED | ITEM_BREWING_STAND
        | ITEM_COMPOSTER | ITEM_GRINDSTONE | ITEM_LECTERN | ITEM_CAULDRON | ITEM_HOPPER
        | ITEM_BEACON | crate::condutor::ITEM | ITEM_GLOWSTONE | crate::item::ITEM_SEA_LANTERN | ITEM_CARVED_PUMPKIN | ITEM_JACK_O_LANTERN | ITEM_DRAGON_HEAD | ITEM_PAINTING)
        || is_block && possible_keys.is_empty();
    let building = is_block && !colored && !function && !natural && !redstone && !food
        || wood || matches!(id, ITEM_STONE | ITEM_DEEPSLATE | ITEM_COBBLESTONE | ITEM_NETHERRACK
        | ITEM_MOSSY_COBBLESTONE | ITEM_IRON_BLOCK | ITEM_GOLD_BLOCK | ITEM_DIAMOND_BLOCK
        | ITEM_EMERALD_BLOCK | ITEM_WOODEN_DOOR | ITEM_OAK_TRAPDOOR | ITEM_OAK_FENCE_GATE);
    match tab {
        Building => building,
        Colored => colored,
        Natural => natural,
        Functional => function,
        Redstone => redstone,
        Tools => utility,
        Combat => combat,
        Food => food,
        Ingredients => !(building || colored || natural || function || redstone || utility || combat || food)
            || matches!(id, ITEM_REDSTONE | ITEM_NETHER_WART | ITEM_SPIDER_EYE),
        Search => true,
        #[cfg(feature="qa-spawn-egg-catalog")] SpawnEggs=>false,
        Personal => false,
    }
}

pub fn creative_tab_offers(
    items: &ItemRegistry, tab: CreativeTab, query: &str,
    display_name: &dyn for<'a> Fn(&'a str) -> &'a str,
) -> Vec<CreativeOffer> {
    if tab == CreativeTab::Search {
        return creative_offers(items, query, display_name);
    }
    creative_offers(items, "", display_name).into_iter().filter(|offer| match *offer {
        CreativeOffer::Book(..) => tab == CreativeTab::Ingredients,
        CreativeOffer::Item(id) => items.get(id).is_some_and(|def| belongs(tab, def)),
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn criativo_abas_particionam_catalogo_sem_perder_itens_e_permitem_sobreposicao() {
        use CreativeTab::*;
        let items = ItemRegistry::new();
        let has = |tab, id| creative_tab_offers(&items, tab, "", &str::trim).contains(&CreativeOffer::Item(id));
        for (tab, representative) in [(Building, ITEM_PLANKS), (Colored, ITEM_MAGENTA_GLASS),
            (Natural, ITEM_COAL_ORE), (Functional, ITEM_FURNACE), (Redstone, ITEM_PISTON),
            (Tools, ITEM_DIAMOND_PICKAXE), (Combat, ITEM_IRON_SWORD), (Food, ITEM_BREAD),
            (Ingredients, ITEM_DIAMOND)] {
            assert!(has(tab, representative), "{tab:?}");
        }
        assert!(has(Building, ITEM_LOG) && has(Natural, ITEM_LOG));
        assert!(!has(Building, ITEM_BREAD) && !has(Food, ITEM_PISTON));
        assert!(crate::alchemy::all_potions().into_iter()
            .all(|potion| has(Food, crate::alchemy::potion_item(potion))));
        assert!(has(Search, ITEM_DIAMOND) && !has(Personal, ITEM_DIAMOND));
        assert!(has(Combat,ITEM_WOLF_ARMOR)&&!has(Ingredients,ITEM_WOLF_ARMOR)&&has(Tools,ITEM_BRUSH)&&has(Ingredients,ITEM_ARMADILLO_SCUTE));
        let all = creative_offers(&items, "", &str::trim);
        let shown: Vec<_> = CREATIVE_TABS.into_iter().filter(|&tab| tab != Search)
            .flat_map(|tab| creative_tab_offers(&items, tab, "", &str::trim)).collect();
        assert!(all.iter().all(|offer| shown.contains(offer)), "todo item continua acessível");
        assert_eq!(creative_tab_offers(&items, Search, "afiacao iv", &str::trim).len(), 1);
    }

    #[test]
    fn criativo_alvos_das_abas_cabem_na_janela_sem_invocar_slots() {
        for aspect in [0.8, 1.33, 16. / 9., 2.35] {
            for panel in [super::super::creative_layout(aspect).panel,
                super::super::creative_personal_layout((aspect * 720.) as u32, 720).items.panel] {
                for tab in CREATIVE_TABS {
                    let r = tab.rect(panel);
                    assert!(r.0 >= -1. && r.1 >= -1. && r.2 <= 1. && r.3 <= 1.);
                    assert_eq!(creative_tab_hit(panel,((r.0+r.2)*0.5,(r.1+r.3)*0.5)), Some(tab));
                }
                assert_eq!(creative_tab_hit(panel,(0.,0.)), None);
            }
        }
    }
}
