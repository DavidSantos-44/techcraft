//! Loot tables vanilla externas (etapa v-dados, 2026-12-12).
//!
//! Subconjunto fiel do formato `data/minecraft/loot_table/**` que
//! cobre os nossos blocos/mobs/baús: pools com rolls/bonus_rolls,
//! entradas item/empty/tag/tabela aninhada/alternatives/group/
//! sequence com peso, condições (fortuna/toque suave/saque via
//! `table_bonus`/`random_chance_with_enchanted_bonus`/`match_tool`,
//! `survives_explosion`, `random_chance`, `killed_by_player`,
//! `block_state_property`, `entity_properties` de fogo/ataque,
//! `inverted`/`any_of`/`all_of`) e funções (`set_count`,
//! `apply_bonus` nas 3 fórmulas, `enchanted_count_increase`,
//! `explosion_decay`, `furnace_smelt`, `limit_count`).
//!
//! Regra dura de conversão: a tabela só entra no runtime se
//! converter **inteira** — todo item com equivalente nosso, toda
//! condição/função com semântica nossa. Qualquer pedaço sem
//! equivalente (item que não temos, `location_check`, função de
//! componente...) derruba aquela tabela para o fallback próprio
//! daquele bloco/mob/baú, contado e registrado com o motivo.
//! Nunca convertemos "quase tudo" mudando probabilidade em
//! silêncio. Exceções explícitas (tabela converte, mas o drop
//! próprio é preservado por falta de sistema equivalente):
//! ovelha (lã sem tosquia), funil e blocos tech/cinética/digital
//! (sem equivalente vanilla), caule de melancia (idade 0..7 sem
//! correspondência exata nos nossos 4 estágios).
//!
//! Bake uma vez na abertura; sorteio é evento raro (quebrar,
//! matar, abrir baú, explodir), custo de frame zero. Sorteio
//! determinístico pela seed do contexto (posição/mob/baú), como o
//! resto do jogo: recarregar não muda o resultado daquele evento.

use std::collections::{HashMap, HashSet};

use crate::block::BlockId;
use crate::furnace::SmeltRecipe;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::mobs::MobKind;
use crate::vanilla_data::{parse_json, IdResolver, Json};

// ------------------------------------------------------------------
// Mapa explícito nosso <-> vanilla
// ------------------------------------------------------------------

/// Id vanilla da loot table de bloco do nosso bloco, se houver
/// equivalente claro. Variantes de estado (cama/porta/laje/
/// escada/pistão/bigorna/culturas) apontam para a mesma tabela; o
/// estado vai no contexto (`block_state_props`). Fora do mapa:
/// ar/fluidos/portal/moldura (inquebráveis), tech/cinética/digital
/// (drop próprio preservado), funil (cinética), caule de melancia.
pub fn block_vanilla_id(block: BlockId) -> Option<&'static str> {
    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    if crate::stonecutter_station_qa::state(block).is_some(){return Some("stonecutter");}
    if let Some(s)=crate::cave_vine::State::from_id(block){return Some(s.model());}
    if let Some(name)=crate::cavernas::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::bastiao::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::monumento::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::estruturas_menores::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::mansao::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::estruturas_restantes::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::arqueologia::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::mobs_novos::vanilla_name(block){return Some(name);}
    if let Some(name)=crate::jardim_palido::vanilla_name(block){return Some(name);}
    if block==crate::block::COBWEB{return Some("cobweb");}
    if block==crate::block::CAVE_SPIDER_SPAWNER{return Some("spawner");}
    if crate::sweet_berry::age(block).is_some(){return Some("sweet_berry_bush");}
    if let Some(pot)=crate::flower_pot::Pot::from_id(block){return Some(pot.model());}
    if block==crate::block::CLAY{return Some("clay");}
    if let Some(p)=crate::sign::SignPose::from_id(block){
        if crate::sign::SignPose::is_pale(block){
            return Some(match p{crate::sign::SignPose::Wall(_)=>"pale_oak_wall_sign",_=>"pale_oak_sign"});
        }
        return Some(match p{crate::sign::SignPose::Hanging(crate::hanging_sign::HangingPose::Wall{..})=>"oak_wall_hanging_sign",crate::sign::SignPose::Hanging(_)=>"oak_hanging_sign",crate::sign::SignPose::Wall(_)=>"oak_wall_sign",_=>"oak_sign"});
    }
    if let Some(c)=crate::dye_palette::DyeColor::from_block(block) {return Some(c.art().block_id);}
    if crate::observer::state(block).is_some(){return Some("observer");}
    if crate::cocoa::State::from_id(block).is_some(){return Some("cocoa");}
    if block==crate::block::DANDELION {return Some("dandelion");}
    #[cfg(feature="experimental-jukebox")]
    if block==crate::jukebox::JUKEBOX_BLOCK{return Some("jukebox");}
    use crate::block as b;
    let id = match block {
        b::HONEYCOMB_BLOCK=>"honeycomb_block",
        b::HONEY_BLOCK=>"honey_block",
        b::CHAIN_X|b::CHAIN_Y|b::CHAIN_Z=>"chain",
        b::OAK_LOG_X|b::OAK_LOG_Z=>"oak_log",
        b::STRIPPED_OAK_X|b::STRIPPED_OAK_Y|b::STRIPPED_OAK_Z=>"stripped_oak_log",
        b::GRASS => "grass_block",
        b::DIRT => "dirt",
        b::STONE => "stone",
        b::SAND => "sand",
        b::LOG => "oak_log",
        b::LEAVES => "oak_leaves",
        b::PLANKS => "oak_planks",
        b::GLASS => "glass",
        b::COBBLESTONE => "cobblestone",
        b::DEEPSLATE => "deepslate",
        b::GRAVEL => "gravel",
        b::COAL_ORE => "coal_ore",
        b::COPPER_ORE => "copper_ore",
        b::IRON_ORE => "iron_ore",
        b::GOLD_ORE => "gold_ore",
        b::LAPIS_ORE => "lapis_ore",
        b::REDSTONE_ORE => "redstone_ore",
        b::DIAMOND_ORE => "diamond_ore",
        b::TORCH => "torch",
        b::CRAFTING_TABLE => "crafting_table",
        b::FURNACE => "furnace",
        b::SMOOTH_STONE => "smooth_stone",
        b::FARMLAND => "farmland",
        b::SAPLING => "oak_sapling",
        id if b::is_chest(id) => "chest",
        id if crate::barrel::is_barrel(id) => "barrel",
        id if crate::note_block::is_note(id) => "note_block",
        b::WOOL => "white_wool",
        b::BOOKSHELF => "bookshelf",
        b::ENCHANTING_TABLE => "enchanting_table",
        b::OBSIDIAN => "obsidian",
        b::SUGAR_CANE => "sugar_cane",
        b::IRON_BLOCK => "iron_block",
        b::NETHERRACK => "netherrack",
        b::QUARTZ_ORE => "nether_quartz_ore",
        b::GLOWSTONE => "glowstone",
        b::SOUL_SAND => "soul_sand",
        b::MAGMA => "magma_block",
        b::CRIMSON_STEM => "crimson_stem",
        b::CRIMSON_LEAVES => "nether_wart_block",
        b::INFERNAL_FUNGUS => "crimson_fungus",
        b::QUARTZ_BLOCK => "quartz_block",
        b::COMPOSTER => "composter",
        b::GRINDSTONE => "grindstone",
        b::LECTERN => "lectern",
        b::BREWING_STAND => "brewing_stand",
        b::DIRT_PATH => "dirt_path",
        b::STONE_BRICKS => "stone_bricks",
        b::VOID_STONE => "end_stone",
        b::CHORUS_STEM => "chorus_plant",
        b::CHORUS_FLOWER => "chorus_flower",
        b::INFERNAL_BRICKS => "nether_bricks",
        b::DRAGON_EGG => "dragon_egg",
        b::BLAZE_SPAWNER => "spawner",
        b::SNOW_BLOCK => "snow_block",
        b::SNOW_LAYER => "snow",
        b::ICE => "ice",
        b::CACTUS => "cactus",
        b::DEAD_BUSH => "dead_bush",
        b::SPRUCE_LOG => "spruce_log",
        b::SPRUCE_LEAVES => "spruce_leaves",
        b::DARK_OAK_LOG => "dark_oak_log",
        b::DARK_OAK_LEAVES => "dark_oak_leaves",
        b::JUNGLE_LOG => "jungle_log",
        b::JUNGLE_LEAVES => "jungle_leaves",
        b::ACACIA_LOG => "acacia_log",
        b::ACACIA_LEAVES => "acacia_leaves",
        b::SANDSTONE => "sandstone",
        b::TNT => "tnt",
        b::PRESSURE_PLATE | b::STONE_PLATE_OFF | b::STONE_PLATE_ON => "stone_pressure_plate",
        b::CAULDRON => "cauldron",
        b::CAULDRON_WATER | b::CAULDRON_WATER_1 | b::CAULDRON_WATER_2 => "water_cauldron",
        b::MOSSY_COBBLESTONE => "mossy_cobblestone",
        b::SPRUCE_PLANKS => "spruce_planks",
        b::TALL_GRASS => "tall_grass",
        b::FLOWER => "poppy",
        b::PUMPKIN => "pumpkin",
        id if crate::pumpkin::face(id).is_some_and(|(lit,_)|!lit) => "carved_pumpkin",
        id if crate::pumpkin::face(id).is_some_and(|(lit,_)|lit) => "jack_o_lantern",
        b::MELON_BLOCK => "melon",
        b::WITHER_SKULL => "wither_skeleton_skull",
        b::BEACON => "beacon",
        b::GOLD_BLOCK => "gold_block",
        b::DIAMOND_BLOCK => "diamond_block",
        b::EMERALD_BLOCK => "emerald_block",
        b::REDSTONE_BLOCK if b::qa_redstone_block_enabled() => "redstone_block",
        // Novos minérios: cada variante na sua loot table própria
        // (Toque Suave devolve a variante, não o minério de pedra).
        b::EMERALD_ORE => "emerald_ore",
        b::DEEPSLATE_COAL_ORE => "deepslate_coal_ore",
        b::DEEPSLATE_COPPER_ORE => "deepslate_copper_ore",
        b::DEEPSLATE_IRON_ORE => "deepslate_iron_ore",
        b::DEEPSLATE_GOLD_ORE => "deepslate_gold_ore",
        b::DEEPSLATE_LAPIS_ORE => "deepslate_lapis_ore",
        b::DEEPSLATE_REDSTONE_ORE => "deepslate_redstone_ore",
        b::DEEPSLATE_DIAMOND_ORE => "deepslate_diamond_ore",
        b::DEEPSLATE_EMERALD_ORE => "deepslate_emerald_ore",
        // Blocos faltantes (v12).
        b::OAK_FENCE => "oak_fence",
        b::COBBLESTONE_WALL => "cobblestone_wall",
        b::LANTERN => "lantern",
        b::LANTERN_HANGING => "lantern",
        b::RAIL => "rail",
        b::POWERED_RAIL_OFF | b::POWERED_RAIL_ON => "powered_rail",
        b::DETECTOR_RAIL_OFF | b::DETECTOR_RAIL_ON => "detector_rail",
        b::ACTIVATOR_RAIL_OFF | b::ACTIVATOR_RAIL_ON => "activator_rail",
        b::LADDER_NORTH | b::LADDER_SOUTH | b::LADDER_EAST | b::LADDER_WEST => "ladder",
        crate::endgame::fortaleza::MUSGOSO=>"mossy_stone_bricks",
        crate::endgame::fortaleza::RACHADO=>"cracked_stone_bricks",
        state if crate::endgame::fortaleza::ferro(state)=>"iron_door",
        state if b::door_info(state).is_some() => "oak_door",
        state if b::repeater_state(state).is_some() => "repeater",
        state if b::comparator_state(state).is_some() => "comparator",
        b::CAMPFIRE_LIT | b::CAMPFIRE_UNLIT => "campfire",
        _ if (b::BEETROOT_0.0..=b::BEETROOT_LAST.0).contains(&block.0) => "beetroots",
        _ if (b::POTATO_0.0..=b::POTATO_LAST.0).contains(&block.0) => "potatoes",
        _ => {
            return match block.0 {
                // Trigo/cenoura/verruga: estágios nossos.
                27..=30 => Some("wheat"),
                216..=219 => Some("nether_wart"),
                220..=223 => Some("carrots"),
                // Cama (pé/cabeça x direção), porta, lajes, escadas.
                34..=41 => Some("red_bed"),
                58..=60 => Some("oak_slab"),
                61..=63 => Some("stone_slab"),
                64..=67 => Some("oak_stairs"),
                68..=71 => Some("cobblestone_stairs"),
                // Redstone: fio, tocha, alavanca, botão, lâmpada.
                72..=87 => Some("redstone_wire"),
                88..=89 => Some("redstone_torch"),
                90..=91 => Some("lever"),
                92..=93 => Some("stone_button"),
                94..=95 => Some("redstone_lamp"),
                // Pistão recolhido/estendido (cabeça não tem tabela).
                96..=103 => Some("piston"),
                // Bigorna por desgaste.
                // Portão e alçapão (todas as variantes).
                245..=252 => Some("oak_fence_gate"),
                253..=268 => Some("oak_trapdoor"),
                110 => Some("anvil"),
                111 => Some("chipped_anvil"),
                112 => Some("damaged_anvil"),
                _ => None,
            };
        }
    };
    Some(id)
}

/// Todos os (bloco nosso, id vanilla) mapeados, variantes incluídas.
pub fn block_vanilla_map() -> Vec<(BlockId, &'static str)> {
    let len = crate::block::BlockRegistry::new().len();
    (0..len as u16)
        .filter_map(|id| block_vanilla_id(BlockId(id)).map(|vanilla| (BlockId(id), vanilla)))
        .collect()
}

/// Propriedades de estado do nosso bloco no vocabulário vanilla,
/// para `block_state_property`. Só o que corresponde exatamente:
/// maturidade de cultura (maduro = idade máxima vanilla), parte da
/// cama, metade da porta, tipo da laje, TNT não instável, camada
/// de neve única, composteira vazia.
pub fn block_state_props(block: BlockId) -> Vec<(&'static str, &'static str)> {
    if let Some(s)=crate::cave_vine::State::from_id(block){return vec![("berries",s.berry_property())];}
    if crate::cavernas::is_cavern_block(block){return crate::cavernas::state_props(block);}
    if let Some(a)=crate::sweet_berry::age(block){return vec![("age",["0","1","2","3"][a as usize])];}
    use crate::block as b;
    if let Some(s)=crate::cocoa::State::from_id(block){return s.properties().to_vec();}
    if let Some(s)=crate::observer::state(block){
        return vec![("facing",match s.facing{0=>"north",1=>"south",2=>"east",3=>"west",4=>"up",_=>"down"}),
            ("powered",if s.powered{"true"}else{"false"})];
    }
    match block.0 {
        27..=29 => vec![("age", "0")],
        30 => vec![("age", "7")],
        216 => vec![("age", "0")],
        217 => vec![("age", "1")],
        218 => vec![("age", "2")],
        219 => vec![("age", "3")],
        220..=222 => vec![("age", "0")],
        // Only equivalent maturity is exposed (four visual stages vs 8 Java ages).
        _ if block==b::POTATO_LAST => vec![("age","7")],
        _ if (b::POTATO_0.0..b::POTATO_LAST.0).contains(&block.0) => vec![("age","0")],
        293 => vec![("age", "0")],
        297 => vec![("facing", "north"),("waterlogged","false")],
        298 => vec![("facing", "south"),("waterlogged","false")],
        299 => vec![("facing", "east"),("waterlogged","false")],
        300 => vec![("facing", "west"),("waterlogged","false")],
        294 => vec![("age", "1")],
        295 => vec![("age", "2")],
        296 => vec![("age", "3")],
        301 => vec![("lit","true"),("waterlogged","false")],
        302 => vec![("lit","false"),("waterlogged","false")],
        223 => vec![("age", "7")],
        34..=37 => vec![("part", "foot")],
        38..=41 => vec![("part", "head")],
        _ if b::door_info(block).is_some_and(|(upper, _, _)| !upper) => vec![("half", "lower")],
        _ if b::door_info(block).is_some() => vec![("half", "upper")],
        58 | 61 => vec![("type", "bottom")],
        59 | 62 => vec![("type", "top")],
        60 | 63 => vec![("type", "double")],
        _ if block == b::TNT => vec![("unstable", "false")],
        _ if block == b::SNOW_LAYER => vec![("layers", "1")],
        _ if block == b::COMPOSTER => vec![("level", "0")],
        _ if block == b::CAULDRON_WATER_1 => vec![("level", "1")],
        _ if block == b::CAULDRON_WATER_2 => vec![("level", "2")],
        _ if block == b::CAULDRON_WATER => vec![("level", "3")],
        _ => Vec::new(),
    }
}

/// Id vanilla da loot table de entidade do nosso mob.
pub fn mob_vanilla_id(kind: MobKind) -> &'static str {
    match kind {
        #[cfg(feature="qa-bat-native")] MobKind::Bat=>"bat",
        #[cfg(feature="qa-endermite-native")] MobKind::Endermite=>"endermite",
        MobKind::Pig => "pig",
        MobKind::Cow => "cow",
        MobKind::MooshroomRed|MobKind::MooshroomBrown=>"mooshroom",
        MobKind::Chicken => "chicken",
        MobKind::Sheep => "sheep",
        MobKind::Zombie => "zombie",
        MobKind::Villager => "villager",
        MobKind::Golem => "iron_golem",
        MobKind::Enderman => "enderman",
        MobKind::Blaze => "blaze",
        MobKind::PigZombie => "zombified_piglin",
        MobKind::Spider => "spider",
        MobKind::Rabbit => "rabbit",
        MobKind::WitherSkeleton => "wither_skeleton",
        MobKind::Skeleton => "skeleton",
        MobKind::Creeper => "creeper",
        MobKind::Ghast => "ghast",
        MobKind::Squid => "squid",
        MobKind::GlowSquid => "glow_squid",
        MobKind::Wolf => "wolf",MobKind::Armadillo=>"armadillo",
        MobKind::Witch => "witch",
        MobKind::Slime=>"slime",MobKind::MagmaCube=>"magma_cube",MobKind::Husk=>"husk",MobKind::CaveSpider=>"cave_spider",MobKind::Stray=>"stray",
        MobKind::Piglin=>"piglin",MobKind::PiglinBrute=>"piglin_brute",
        MobKind::Guardian=>"guardian",MobKind::ElderGuardian=>"elder_guardian",
        MobKind::Pillager=>"pillager",MobKind::Cat=>"cat",
        MobKind::Evoker=>"evoker",MobKind::Vindicator=>"vindicator",MobKind::Vex=>"vex",
        MobKind::Drowned=>"drowned",MobKind::ZombieVillager=>"zombie_villager",
        MobKind::Camel=>"camel",MobKind::Sniffer=>"sniffer",MobKind::Bogged=>"bogged",MobKind::Creaking=>"creaking",MobKind::Allay=>"allay",MobKind::Axolotl=>"axolotl",MobKind::Goat=>"goat",MobKind::Turtle=>"turtle",MobKind::Dolphin=>"dolphin",MobKind::Fox=>"fox",MobKind::PolarBear=>"polar_bear",MobKind::Panda=>"panda",MobKind::Hoglin=>"hoglin",MobKind::Zoglin=>"zoglin",MobKind::Strider=>"strider",MobKind::Ravager=>"ravager",
    }
}

/// Mob nosso de um id vanilla de entidade (tags `entity_type`).
pub fn mob_for_vanilla_id(id: &str) -> Option<MobKind> {
    Some(match id {
        "pig" => MobKind::Pig,
        "cow" => MobKind::Cow,
        "mooshroom"=>MobKind::MooshroomRed,
        "chicken" => MobKind::Chicken,
        "sheep" => MobKind::Sheep,
        "zombie" => MobKind::Zombie,
        "villager" => MobKind::Villager,
        "iron_golem" => MobKind::Golem,
        "enderman" => MobKind::Enderman,
        "blaze" => MobKind::Blaze,
        "zombified_piglin" | "zombie_pigman" => MobKind::PigZombie,
        "spider" => MobKind::Spider,
        "rabbit" => MobKind::Rabbit,
        "wither_skeleton" => MobKind::WitherSkeleton,
        "skeleton" => MobKind::Skeleton,
        "creeper" => MobKind::Creeper,
        "ghast" => MobKind::Ghast,
        "squid" => MobKind::Squid,
        "glow_squid" => MobKind::GlowSquid,
        "wolf" => MobKind::Wolf,"armadillo"=>MobKind::Armadillo,
        "witch" => MobKind::Witch,
        "slime"=>MobKind::Slime,"magma_cube"=>MobKind::MagmaCube,"husk"=>MobKind::Husk,"cave_spider"=>MobKind::CaveSpider,"stray"=>MobKind::Stray,
        "piglin"=>MobKind::Piglin,"piglin_brute"=>MobKind::PiglinBrute,
        "guardian"=>MobKind::Guardian,"elder_guardian"=>MobKind::ElderGuardian,
        "pillager"=>MobKind::Pillager,"cat"=>MobKind::Cat,
        "evoker"=>MobKind::Evoker,"vindicator"=>MobKind::Vindicator,"vex"=>MobKind::Vex,
        "drowned"=>MobKind::Drowned,"zombie_villager"=>MobKind::ZombieVillager,
        "camel"=>MobKind::Camel,"sniffer"=>MobKind::Sniffer,"bogged"=>MobKind::Bogged,"creaking"=>MobKind::Creaking,"allay"=>MobKind::Allay,"axolotl"=>MobKind::Axolotl,"goat"=>MobKind::Goat,
        "turtle" => MobKind::Turtle,
        "dolphin" => MobKind::Dolphin,
        "fox" => MobKind::Fox,
        "polar_bear" => MobKind::PolarBear,
        "panda" => MobKind::Panda,
        "hoglin" => MobKind::Hoglin,
        "zoglin" => MobKind::Zoglin,
        "strider" => MobKind::Strider,
        "ravager" => MobKind::Ravager,
        _ => return None,
    })
}

pub const ALL_MOBS: [MobKind; 54] = [
    MobKind::Pig,
    MobKind::Sheep,
    MobKind::Zombie,
    MobKind::Villager,
    MobKind::Golem,
    MobKind::Enderman,
    MobKind::Blaze,
    MobKind::PigZombie,
    MobKind::Spider,
    MobKind::Rabbit,
    MobKind::WitherSkeleton,
    MobKind::Ghast,
    MobKind::Cow,
    MobKind::Chicken,
    MobKind::Skeleton,
    MobKind::Creeper,
    MobKind::Squid,MobKind::GlowSquid,MobKind::MooshroomRed,MobKind::MooshroomBrown,MobKind::Wolf,MobKind::Armadillo,MobKind::Witch,MobKind::Slime,MobKind::MagmaCube,MobKind::Husk,MobKind::CaveSpider,MobKind::Stray,MobKind::Piglin,MobKind::PiglinBrute,MobKind::Guardian,MobKind::ElderGuardian,MobKind::Pillager,MobKind::Cat,MobKind::Evoker,MobKind::Vindicator,MobKind::Vex,MobKind::Drowned,MobKind::ZombieVillager,MobKind::Camel,MobKind::Sniffer,MobKind::Bogged,MobKind::Creaking,MobKind::Allay,MobKind::Axolotl,MobKind::Goat,MobKind::Dolphin,MobKind::Fox,MobKind::PolarBear,MobKind::Panda,MobKind::Hoglin,MobKind::Zoglin,MobKind::Strider,MobKind::Ravager,
];

/// Baús de estrutura nossos e a tabela vanilla correspondente.
/// A tabela só entra se converter inteira; hoje todas têm item sem
/// equivalente nosso (sela, batata, mapa...), então o saque
/// próprio continua — contado como fallback, sem chute.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChestLootKind {
    DesertTemple,
    ShipwreckSupply,
    ShipwreckTreasure,
    ShipwreckMap,
    VillageHouse,
    OuterIsland,
    Mineshaft,
    BastionOther,
    BastionTreasure,
    WoodlandMansion,
    StrongholdLibrary,
    StrongholdCorridor,
    NetherBridge,
}

impl ChestLootKind {
    pub fn vanilla_id(self) -> &'static str {
        match self {
            ChestLootKind::DesertTemple => "chests/desert_pyramid",
            ChestLootKind::ShipwreckSupply => "chests/shipwreck_supply",
            ChestLootKind::ShipwreckTreasure => "chests/shipwreck_treasure",
            ChestLootKind::ShipwreckMap => "chests/shipwreck_map",
            ChestLootKind::VillageHouse => "chests/village/village_plains_house",
            ChestLootKind::OuterIsland => "chests/end_city_treasure",
            ChestLootKind::Mineshaft => "chests/abandoned_mineshaft",
            ChestLootKind::BastionOther => "chests/bastion_other",
            ChestLootKind::BastionTreasure => "chests/bastion_treasure",
            ChestLootKind::WoodlandMansion => "chests/woodland_mansion",
            ChestLootKind::StrongholdLibrary => "chests/stronghold_library",
            ChestLootKind::StrongholdCorridor => "chests/stronghold_corridor",
            ChestLootKind::NetherBridge => "chests/nether_bridge",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ChestLootKind::DesertTemple => "templo",
            ChestLootKind::ShipwreckSupply => "navio-suprimentos",
            ChestLootKind::ShipwreckTreasure => "navio-tesouro",
            ChestLootKind::ShipwreckMap => "navio-mapa",
            ChestLootKind::VillageHouse => "vila",
            ChestLootKind::OuterIsland => "ilha-externa",
            ChestLootKind::Mineshaft => "mina-abandonada",
            ChestLootKind::BastionOther => "bastiao",
            ChestLootKind::BastionTreasure => "bastiao-tesouro",
            ChestLootKind::WoodlandMansion => "mansao",
            ChestLootKind::StrongholdLibrary => "fortaleza-biblioteca",
            ChestLootKind::StrongholdCorridor => "fortaleza-corredor",
            ChestLootKind::NetherBridge => "fortaleza-infernal",
        }
    }
}

pub const ALL_CHESTS: [ChestLootKind; 13] = [
    ChestLootKind::DesertTemple,
    ChestLootKind::ShipwreckSupply,
    ChestLootKind::ShipwreckTreasure,
    ChestLootKind::ShipwreckMap,
    ChestLootKind::VillageHouse,
    ChestLootKind::OuterIsland,
    ChestLootKind::Mineshaft,
    ChestLootKind::BastionOther,
    ChestLootKind::BastionTreasure,
    ChestLootKind::WoodlandMansion,
    ChestLootKind::StrongholdLibrary,
    ChestLootKind::StrongholdCorridor,
    ChestLootKind::NetherBridge,
];

// ------------------------------------------------------------------
// Contexto e sorteio
// ------------------------------------------------------------------

/// Identidade da entidade causadora, distinta do projétil direto.
/// Não inferir tipo a partir de `killed_by_player` ou `has_entity`.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum LootActor { Player, Mob(MobKind), Arrow }
impl LootActor{
    #[cfg(feature="experimental-jukebox-loot")]
    fn vanilla_type(self)->&'static str{
        match self{Self::Player=>"player",Self::Mob(kind)=>mob_vanilla_id(kind),Self::Arrow=>"arrow"}
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct LootDamageCause{
    pub attacker:Option<LootActor>,
    pub direct:Option<LootActor>,
}

/// Arrow attribution from the origin frozen by the projectile producer,
/// not its visual kind or the existence of a shooter near the impact.
#[cfg(feature="experimental-jukebox-loot")]
pub fn arrow_loot_cause(origin:crate::endgame::ProjectileOrigin)->(LootDamageCause,bool){
    use crate::endgame::ProjectileOrigin;
    let attacker=match origin{
        ProjectileOrigin::Player=>Some(LootActor::Player),
        ProjectileOrigin::Mob{kind,..}=>Some(LootActor::Mob(kind)),
        _=>None,
    };
    (LootDamageCause{attacker,direct:Some(LootActor::Arrow)},attacker==Some(LootActor::Player))
}
/// Tudo que uma loot table pode consultar no nosso jogo. Fora
/// daqui (bioma, hora, clima...) não existe no nosso mundo: tabela
/// que pede isso não converte e cai no fallback próprio.
#[derive(Clone, Debug)]
pub struct LootContext {
    pub seed: u64,
    pub fortune: u8,
    /// Um resultado de colheita que recebe as tentativas base de
    /// Fortuna binomial mesmo com nível zero; padrão não muda outras tabelas.
    pub(crate) zero_fortune_binomial_item: Option<ItemId>,
    pub silk_touch: bool,
    /// Saque (looting). Não temos o encantamento: sempre 0 hoje,
    /// mas a semântica está pronta se ele entrar.
    pub looting: u8,
    pub killed_by_player: bool,
    pub damage:LootDamageCause,
    /// Raio da explosão que destruiu, se foi explosão.
    pub explosion_radius: Option<f32>,
    /// Item na mão (ferramenta) de quem causou, se houver.
    pub tool: Option<ItemId>,
    /// Entidade morta pegando fogo (para `furnace_smelt`).
    pub on_fire: bool,
    /// Há uma entidade causadora (jogador/mob) — `entity_properties
    /// this {}`. Explosão e bloco sem suporte não têm.
    pub has_entity: bool,
    pub slime_size:Option<u8>,
    pub block_props: Vec<(&'static str, &'static str)>,
}

impl LootContext {
    pub fn new(seed: u64) -> Self {
        LootContext {
            seed,
            fortune: 0,
            zero_fortune_binomial_item: None,
            silk_touch: false,
            looting: 0,
            killed_by_player: false,
            damage:LootDamageCause::default(),
            explosion_radius: None,
            tool: None,
            on_fire: false,
            has_entity: false,
            slime_size:None,
            block_props: Vec::new(),
        }
    }

    /// Sorteio determinístico próprio (splitmix64), sem estado
    /// global: mesma seed + mesmo contexto = mesmo resultado.
    fn rng(&self) -> LootRng {
        LootRng(self.seed ^ 0x9E37_79B9_7F4A_7C15)
    }
}

struct LootRng(u64);

impl LootRng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// [0, 1) com 53 bits.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn chance(&mut self, p: f64) -> bool {
        p > 0.0 && self.unit() < p.min(1.0)
    }

    /// Inteiro uniforme em [min, max] (inclusive).
    fn range_i64(&mut self, min: i64, max: i64) -> i64 {
        if max <= min {
            return min;
        }
        let span = (max - min + 1) as u64;
        min + (self.next_u64() % span) as i64
    }
}

/// Reserva própria para instalações sem a tabela local. O combate atual
/// não oferece o encantamento Saque; o contexto real sempre é nível zero.
pub(crate) fn shulker_shell_fallback(ctx: &LootContext) -> bool {
    ctx.rng().chance(0.5)
}

// ------------------------------------------------------------------
// Tabela bakeada
// ------------------------------------------------------------------

#[derive(Clone, Debug)]
enum NumberProvider {
    Constant(f64),
    Uniform(f64, f64),
    Binomial(u32, f64),
}

impl NumberProvider {
    fn roll(&self, rng: &mut LootRng) -> f64 {
        match *self {
            NumberProvider::Constant(value) => value,
            NumberProvider::Uniform(min, max) => {
                if max <= min {
                    min
                } else {
                    min + rng.unit() * (max - min)
                }
            }
            NumberProvider::Binomial(n, p) => {
                (0..n).filter(|_| rng.chance(p)).count() as f64
            }
        }
    }

    fn roll_i64(&self, rng: &mut LootRng) -> i64 {
        match *self {
            NumberProvider::Constant(value) => value.round() as i64,
            NumberProvider::Uniform(min, max) => {
                rng.range_i64(min.round() as i64, max.round() as i64)
            }
            NumberProvider::Binomial(_, _) => self.roll(rng).round() as i64,
        }
    }
}

#[derive(Clone, Debug)]
enum ToolPredicate {
    /// Item exato (resolvido) ou id cru sem equivalente nosso
    /// (tesoura etc.): nunca casa, sem derrubar a tabela.
    Item(Option<ItemId>),
    /// Tag de item resolvida por completo.
    Tag(HashSet<ItemId>),
    /// Encantamento: toque suave/fortuna/saque nossos, ou
    /// encantamento que não temos (nunca casa).
    Enchant { kind: EnchantKind, min_level: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnchantKind {
    SilkTouch,
    Fortune,
    Looting,
    Unknown,
}

#[derive(Clone, Debug)]
enum EnchantedChance {
    Table(Vec<f64>),
    Linear { base: f64, per_extra: f64 },
}

impl EnchantedChance {
    fn for_level(&self, level: u8, base_chance: f64) -> f64 {
        if level == 0 { return base_chance; }
        let extra = usize::from(level - 1);
        match self {
            Self::Table(rows) => rows.get(extra).or_else(|| rows.last()).copied().unwrap_or(base_chance),
            Self::Linear { base, per_extra } => base + extra as f64 * per_extra,
        }
    }
}

#[cfg(feature="experimental-jukebox-loot")]
#[derive(Clone,Copy,Debug)]
enum EntitySubject{Attacker,DirectAttacker}

#[derive(Clone, Debug)]
enum Condition {
    SurvivesExplosion,
    RandomChance(f64),
    RandomChanceWithEnchantedBonus {
        unenchanted: f64,
        enchanted: Option<EnchantedChance>,
        enchantment: EnchantKind,
    },
    TableBonus { enchantment: EnchantKind, chances: Vec<f64> },
    MatchTool(Vec<ToolPredicate>),
    KilledByPlayer,
    Inverted(Box<Condition>),
    AnyOf(Vec<Condition>),
    AllOf(Vec<Condition>),
    BlockStateProperty(Vec<(String, String)>),
    /// `entity_properties` reduzido ao que sabemos responder.
    Entity { on_fire: Option<bool>, is_attacker: bool },
    SlimeSize{min:u8,max:u8},
    #[cfg(feature="experimental-jukebox-loot")]
    EntityType{subject:EntitySubject,types:Vec<String>},
    /// Nunca verdadeiro no nosso universo (ex.: dano de fogo de
    /// encantamento que não temos), sem derrubar a tabela.
    Never,
}

impl Condition {
    fn test(&self, ctx: &LootContext, rng: &mut LootRng) -> bool {
        match self {
            Condition::SurvivesExplosion => match ctx.explosion_radius {
                None => true,
                Some(radius) if radius > 0.0 => rng.chance(1.0 / radius as f64),
                Some(_) => true,
            },
            Condition::RandomChance(p) => rng.chance(*p),
            Condition::RandomChanceWithEnchantedBonus { unenchanted, enchanted, enchantment } => {
                let level = enchant_level(ctx, *enchantment);
                rng.chance(enchanted.as_ref().map_or(*unenchanted,
                    |curve| curve.for_level(level, *unenchanted)))
            }
            Condition::TableBonus { enchantment, chances } => {
                let level = enchant_level(ctx, *enchantment) as usize;
                let p = chances
                    .get(level)
                    .copied()
                    .unwrap_or_else(|| chances.last().copied().unwrap_or(0.0));
                rng.chance(p)
            }
            Condition::MatchTool(predicates) => predicates.iter().all(|predicate| {
                match predicate {
                    ToolPredicate::Item(Some(item)) => ctx.tool == Some(*item),
                    ToolPredicate::Item(None) => false,
                    ToolPredicate::Tag(items) => ctx.tool.map(|t| items.contains(&t)).unwrap_or(false),
                    ToolPredicate::Enchant { kind, min_level } => {
                        enchant_level(ctx, *kind) >= *min_level
                    }
                }
            }),
            Condition::KilledByPlayer => ctx.killed_by_player,
            Condition::Inverted(inner) => !inner.test(ctx, rng),
            Condition::AnyOf(terms) => terms.iter().any(|term| term.test(ctx, rng)),
            Condition::AllOf(terms) => terms.iter().all(|term| term.test(ctx, rng)),
            Condition::BlockStateProperty(props) => props.iter().all(|(key, value)| {
                ctx.block_props
                    .iter()
                    .any(|(k, v)| k == key && v == value)
            }),
            Condition::SlimeSize{min,max}=>ctx.slime_size.is_some_and(|n|n>=*min&&n<=*max),
            Condition::Entity { on_fire, is_attacker } => {
                if *is_attacker && !ctx.has_entity {
                    return false;
                }
                match on_fire {
                    Some(expected) => ctx.on_fire == *expected,
                    None => ctx.has_entity,
                }
            }
            #[cfg(feature="experimental-jukebox-loot")]
            Condition::EntityType{subject,types}=>{
                let actor=match subject{
                    EntitySubject::Attacker=>ctx.damage.attacker,
                    EntitySubject::DirectAttacker=>ctx.damage.direct,
                };
                actor.is_some_and(|a|types.binary_search_by(|s|s.as_str().cmp(a.vanilla_type())).is_ok())
            }
            Condition::Never => false,
        }
    }
}

fn enchant_level(ctx: &LootContext, kind: EnchantKind) -> u8 {
    match kind {
        EnchantKind::SilkTouch => u8::from(ctx.silk_touch),
        EnchantKind::Fortune => ctx.fortune,
        EnchantKind::Looting => ctx.looting,
        EnchantKind::Unknown => 0,
    }
}

fn enchant_kind(id: &str) -> EnchantKind {
    match id.rsplit(':').next().unwrap_or(id) {
        "silk_touch" => EnchantKind::SilkTouch,
        "fortune" => EnchantKind::Fortune,
        "looting" => EnchantKind::Looting,
        _ => EnchantKind::Unknown,
    }
}

/// A native rolled stack retains count independently from item metadata.
/// The optional wear field is absent in the legacy feature-off build.
#[derive(Clone, Copy, Debug)]
struct RolledStack {
    item: ItemId,
    count: i64,
    #[cfg(feature="qa-typed-loot-damage")]
    remaining: Option<u16>,
    #[cfg(feature="qa-typed-loot-swift-book")]
    swift_book:Option<u8>,
}
impl RolledStack {
    fn plain(item:ItemId,count:i64)->Self{
        Self{item,count,#[cfg(feature="qa-typed-loot-damage")] remaining:None,#[cfg(feature="qa-typed-loot-swift-book")] swift_book:None}
    }
    fn materialize(self,registry:&ItemRegistry,count:u8)->ItemStack{
        let stack=ItemStack::new(registry,self.item,count);
        #[cfg(feature="qa-typed-loot-damage")]
        let stack=if let Some(remaining)=self.remaining{ItemStack{durability:Some(remaining),..stack}}else{stack};
        #[cfg(feature="qa-typed-loot-swift-book")]
        let stack=if let Some(level)=self.swift_book{
            let mut stack=stack;stack.enchants.set(crate::enchant::Enchantment::PassoVelado,level);stack
        }else{stack};
        stack
    }
    #[cfg(feature="qa-typed-loot-swift-book")]
    fn specific_swift_book(rng:&mut LootRng)->Self{
        let n=loop{let n=rng.next_u64();if n>=1{break n;}}; // exact unbiased three-way level, engine RNG sequence
        Self{swift_book:Some(1+(n%3)as u8),..Self::plain(crate::item::ITEM_ENCHANTED_BOOK,1)}
    }
}
#[cfg(feature="qa-typed-loot-damage")]
#[derive(Clone, Copy, Debug)]
struct RemainingRange(f32,f32);
#[cfg(feature="qa-typed-loot-damage")]
impl RemainingRange {
    // Java 1.21.1 SetItemDamageFunction computes floor((1-f)*maxDamage)
    // in f32. Functions that could create nonpersistable zero durability
    // are refused at conversion rather than clamping, forging or deleting.
    // Official server SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c.
    fn parse(j:&Json)->Result<Self,String>{
        fn bounded(v:&Json)->Result<f32,String>{
            v.as_f64().filter(|v|v.is_finite()&&(1./65536. ..=1.).contains(v)).map(|v|v as f32)
                .ok_or("unsupported remaining-durability fraction".into())
        }
        let (lo,hi)=if j.as_f64().is_some(){let v=bounded(j)?;(v,v)}else{
            strict_damage_fields(j,&["type","min","max"])?;
            if j.get("type").and_then(Json::as_str)!=Some("minecraft:uniform"){return Err("unsupported damage number provider".into());}
            (bounded(j.get("min").ok_or("damage min missing")?)?,bounded(j.get("max").ok_or("damage max missing")?)?)
        };
        if lo>hi{return Err("reversed damage interval".into());}
        Ok(Self(lo,hi))
    }
    fn roll(self,rng:&mut LootRng)->f32{
        if self.0==self.1{return self.0;}
        self.0+((rng.next_u64()>>40)as f32)*(1./16777216.)*(self.1-self.0)
    }
    fn remaining(max:u16,fraction:f32)->u16{
        let damage=((1.-fraction.clamp(0.,1.))*f32::from(max)).floor() as u16;
        max-damage
    }
}
#[cfg(feature="qa-typed-loot-damage")]
fn strict_damage_fields(j:&Json,expected:&[&str])->Result<(),String>{
    let rows=j.as_obj().ok_or("damage object required")?;
    for (i,(key,_)) in rows.iter().enumerate(){
        if !expected.contains(&key.as_str())||rows[..i].iter().any(|(old,_)|old==key){return Err(format!("unsupported/duplicate damage field {key}"));}
    }
    Ok(())
}

#[derive(Clone, Debug)]
enum LootFunction {
    SetCount(NumberProvider, bool), // provider, add
    #[cfg(feature="qa-typed-loot-damage")]
    SetDamage(RemainingRange),
    ApplyBonus { enchantment: EnchantKind, formula: BonusFormula },
    EnchantedCountIncrease { enchantment: EnchantKind, count: NumberProvider, limit:Option<i64> },
    ExplosionDecay,
    FurnaceSmelt,
    LimitCount { min: Option<i64>, max: Option<i64> },
}

#[derive(Clone, Debug)]
enum BonusFormula {
    OreDrops,
    UniformBonusCount(i64),
    BinomialWithBonusCount { extra: u32, probability: f64 },
}

/// Função com condições próprias (ex.: `furnace_smelt` só se
/// pegando fogo) — condição falsa, função não aplica.
type ConditionedFunction = (LootFunction, Vec<Condition>);

#[derive(Clone, Debug)]
enum EntryKind {
    Item(ItemId),
    #[cfg(feature="qa-typed-loot-swift-book")]
    SpecificSwiftBook,
    Empty,
    /// Tag resolvida por completo: escolhe um membro uniforme.
    Tag(Vec<ItemId>),
    #[cfg(feature="experimental-jukebox-loot")]
    TagExpanded(Vec<ItemId>),
    #[cfg(feature="experimental-jukebox-loot")]
    TagAll(Vec<ItemId>),
    Nested(Box<LootTable>),
    Alternatives(Vec<LootEntry>),
    Group(Vec<LootEntry>),
    Sequence(Vec<LootEntry>),
}

#[derive(Clone, Debug)]
struct LootEntry {
    kind: EntryKind,
    weight: i64,
    quality: i64,
    conditions: Vec<Condition>,
    functions: Vec<ConditionedFunction>,
}

#[derive(Clone, Debug)]
struct LootPool {
    rolls: NumberProvider,
    bonus_rolls: NumberProvider,
    entries: Vec<LootEntry>,
    conditions: Vec<Condition>,
    functions: Vec<ConditionedFunction>,
}

/// Tabela bakeada pronta para sorteio (sem JSON, sem nomes).
#[derive(Clone, Debug, Default)]
pub struct LootTable {
    pools: Vec<LootPool>,
    functions: Vec<ConditionedFunction>,
}

impl LootTable {
    pub fn is_empty(&self) -> bool {
        self.pools.is_empty()
    }
    #[cfg(feature="qa-typed-loot-damage")]
    fn typed_function_flags(&self)->(bool,bool){
        fn flags(f:&[ConditionedFunction])->(bool,bool){
            (f.iter().any(|(v,_)|matches!(v,LootFunction::SetDamage(_))),f.iter().any(|(v,_)|matches!(v,LootFunction::FurnaceSmelt)))
        }
        fn union(a:(bool,bool),b:(bool,bool))->(bool,bool){(a.0||b.0,a.1||b.1)}
        fn entry(e:&LootEntry)->(bool,bool){
            let nested=match &e.kind{
                EntryKind::Nested(t)=>t.typed_function_flags(),
                EntryKind::Alternatives(v)|EntryKind::Group(v)|EntryKind::Sequence(v)=>v.iter().map(entry).fold((false,false),union),
                _=>(false,false)
            };
            union(flags(&e.functions),nested)
        }
        self.pools.iter().fold(flags(&self.functions),|acc,p|union(acc,union(flags(&p.functions),p.entries.iter().map(entry).fold((false,false),union))))
    }

    /// Sorteia as pilhas. `smelt` resolve `furnace_smelt` pela
    /// fundição mesclada (própria + vanilla) de quem chama.
    pub fn roll(
        &self,
        ctx: &LootContext,
        registry: &ItemRegistry,
        smelt: &dyn Fn(ItemId) -> Option<SmeltRecipe>,
    ) -> Vec<ItemStack> {
        let mut rng = ctx.rng();
        let mut out: Vec<RolledStack> = Vec::new();
        self.roll_into(ctx, &mut rng, registry, smelt, &mut out);
        // Junta iguais e divide pelo teto da pilha.
        let mut merged: Vec<ItemStack> = Vec::new();
        for raw in out {
            let item=raw.item;let count=raw.count;
            if count <= 0 {
                continue;
            }
            let max = registry.max_stack(item).max(1) as i64;
            let mut left = count;
            while left > 0 {
                let take = left.min(max) as u8;
                match merged.iter_mut().find(|s| s.item == item && s.count < max as u8 && {
                    #[cfg(feature="qa-typed-loot-damage")]
                    {raw.remaining.is_none()}
                    #[cfg(not(feature="qa-typed-loot-damage"))]
                    {true}
                }) {
                    Some(stack) => {
                        let room = max as u8 - stack.count;
                        let add = take.min(room);
                        stack.count += add;
                        left -= add as i64;
                    }
                    None => {
                        merged.push(raw.materialize(registry,take));
                        left -= take as i64;
                    }
                }
            }
        }
        merged
    }

    fn roll_into(
        &self,
        ctx: &LootContext,
        rng: &mut LootRng,
        registry: &ItemRegistry,
        smelt: &dyn Fn(ItemId) -> Option<SmeltRecipe>,
        out: &mut Vec<RolledStack>,
    ) {
        for pool in &self.pools {
            if !pool.conditions.iter().all(|c| c.test(ctx, rng)) {
                continue;
            }
            let mut rolls = pool.rolls.roll_i64(rng);
            let luck = enchant_level(ctx, EnchantKind::Looting) as f64;
            rolls += (pool.bonus_rolls.roll(rng) * luck).floor() as i64;
            for _ in 0..rolls.max(0) {
                // Entradas elegíveis: condições da entrada passam.
                let eligible: Vec<&LootEntry> = pool
                    .entries
                    .iter()
                    .filter(|entry| entry.conditions.iter().all(|c| c.test(ctx, rng)))
                    .collect();
                if eligible.is_empty() {
                    continue;
                }
                let total_weight: i64 = eligible
                    .iter()
                    .map(|entry| entry.effective_weight(ctx))
                    .fold(0,i64::saturating_add);
                if total_weight <= 0 {
                    continue;
                }
                let mut pick = rng.range_i64(0, total_weight - 1);
                for entry in eligible {
                    let weight = entry.effective_weight(ctx);
                    if pick < weight {
                        let mut stacks = Vec::new();
                        entry.produce(ctx, rng, registry, smelt, &mut stacks);
                        apply_functions(&pool.functions, ctx, rng, registry, smelt, &mut stacks);
                        apply_functions(&self.functions, ctx, rng, registry, smelt, &mut stacks);
                        out.extend(stacks);
                        break;
                    }
                    pick -= weight;
                }
            }
        }
    }
}

impl LootEntry {
    fn effective_weight(&self, ctx: &LootContext) -> i64 {
        let luck = enchant_level(ctx, EnchantKind::Looting) as i64;
        let base=self.weight.saturating_add(self.quality.saturating_mul(luck)).max(0);
        #[cfg(feature="experimental-jukebox-loot")]
        if let EntryKind::TagExpanded(items)=&self.kind{return base.saturating_mul(items.len() as i64);}
        base
    }

    fn produce(
        &self,
        ctx: &LootContext,
        rng: &mut LootRng,
        registry: &ItemRegistry,
        smelt: &dyn Fn(ItemId) -> Option<SmeltRecipe>,
        out: &mut Vec<RolledStack>,
    ) {
        let mut stacks: Vec<RolledStack> = Vec::new();
        match &self.kind {
            EntryKind::Item(item) => stacks.push(RolledStack::plain(*item,1)),
            #[cfg(feature="qa-typed-loot-swift-book")]
            EntryKind::SpecificSwiftBook=>stacks.push(RolledStack::specific_swift_book(rng)),
            EntryKind::Empty => {}
            EntryKind::Tag(items) => {
                if !items.is_empty() {
                    let index = rng.range_i64(0, items.len() as i64 - 1) as usize;
                    stacks.push(RolledStack::plain(items[index],1));
                }
            }
            #[cfg(feature="experimental-jukebox-loot")]
            EntryKind::TagExpanded(items)=>{
                if !items.is_empty(){
                    let index=rng.range_i64(0,items.len() as i64-1) as usize;
                    stacks.push(RolledStack::plain(items[index],1));
                }
            }
            #[cfg(feature="experimental-jukebox-loot")]
            EntryKind::TagAll(items)=>stacks.extend(items.iter().map(|&id|RolledStack::plain(id,1))),
            EntryKind::Nested(table) => table.roll_into(ctx, rng, registry, smelt, &mut stacks),
            EntryKind::Alternatives(children) => {
                for child in children {
                    if child.conditions.iter().all(|c| c.test(ctx, rng)) {
                        child.produce(ctx, rng, registry, smelt, &mut stacks);
                        break;
                    }
                }
            }
            EntryKind::Group(children) => {
                for child in children {
                    if child.conditions.iter().all(|c| c.test(ctx, rng)) {
                        child.produce(ctx, rng, registry, smelt, &mut stacks);
                    }
                }
            }
            EntryKind::Sequence(children) => {
                for child in children {
                    if !child.conditions.iter().all(|c| c.test(ctx, rng)) {
                        break;
                    }
                    child.produce(ctx, rng, registry, smelt, &mut stacks);
                }
            }
        }
        apply_functions(&self.functions, ctx, rng, registry, smelt, &mut stacks);
        out.extend(stacks);
    }
}

fn apply_functions(
    functions: &[ConditionedFunction],
    ctx: &LootContext,
    rng: &mut LootRng,
    registry: &ItemRegistry,
    smelt: &dyn Fn(ItemId) -> Option<SmeltRecipe>,
    stacks: &mut Vec<RolledStack>,
) {
    #[cfg(not(feature="qa-typed-loot-damage"))]
    let _=registry;
    for (function, conditions) in functions {
        if !conditions.iter().all(|c| c.test(ctx, rng)) {
            continue;
        }
        match function {
            LootFunction::SetCount(provider, add) => {
                for stack in stacks.iter_mut() {
                    let value = provider.roll_i64(rng);
                    stack.count = if *add { stack.count + value } else { value };
                }
            }
            #[cfg(feature="qa-typed-loot-damage")]
            LootFunction::SetDamage(range)=>{
                for stack in stacks.iter_mut(){
                    if let Some(max)=registry.get(stack.item).and_then(crate::item::ItemDef::max_durability){
                        stack.remaining=Some(RemainingRange::remaining(max,range.roll(rng)));
                    }
                }
            }
            LootFunction::ApplyBonus { enchantment, formula } => {
                let level = enchant_level(ctx, *enchantment) as i64;
                let allow_base = if *enchantment == EnchantKind::Fortune
                    && matches!(formula, BonusFormula::BinomialWithBonusCount { .. })
                {
                    ctx.zero_fortune_binomial_item
                } else {
                    None
                };
                if level == 0 && allow_base.is_none() {
                    continue;
                }
                for stack in stacks.iter_mut() {
                    if level == 0 && allow_base != Some(stack.item) {
                        continue;
                    }
                    stack.count = match formula {
                        BonusFormula::OreDrops => {
                            // Vanilla: multiplicador 1 com p=2/(L+2),
                            // cada 2..=L+1 com p=1/(L+2).
                            let roll = rng.range_i64(0, level + 1);
                            let multiplier = if roll < 2 { 1 } else { roll };
                            stack.count * multiplier
                        }
                        BonusFormula::UniformBonusCount(multiplier) => {
                            stack.count + rng.range_i64(0, level * multiplier)
                        }
                        BonusFormula::BinomialWithBonusCount { extra, probability } => {
                            let trials = (level as u32).saturating_add(*extra);
                            let bonus =
                                (0..trials).filter(|_| rng.chance(*probability)).count() as i64;
                            stack.count + bonus
                        }
                    };
                }
            }
            LootFunction::EnchantedCountIncrease { enchantment, count, limit } => {
                let level = enchant_level(ctx, *enchantment) as f64;
                if level <= 0.0 {
                    continue;
                }
                for stack in stacks.iter_mut() {
                    stack.count += (count.roll(rng) * level).round() as i64;
                    if let Some(limit)=limit{stack.count=stack.count.min(*limit);}
                }
            }
            LootFunction::ExplosionDecay => {
                if let Some(radius) = ctx.explosion_radius {
                    if radius > 0.0 {
                        for stack in stacks.iter_mut() {
                            stack.count = (0..stack.count.max(0))
                                .filter(|_| rng.chance(1.0 / radius as f64))
                                .count() as i64;
                        }
                    }
                }
            }
            LootFunction::FurnaceSmelt => {
                for stack in stacks.iter_mut() {
                    if let Some(recipe) = smelt(stack.item) {
                        stack.item = recipe.output;
                        #[cfg(feature="qa-typed-loot-damage")]
                        {stack.remaining=None;}
                        #[cfg(feature="qa-typed-loot-swift-book")]
                        {stack.swift_book=None;}
                    }
                }
            }
            LootFunction::LimitCount { min, max } => {
                for stack in stacks.iter_mut() {
                    if let Some(min) = min {
                        stack.count = stack.count.max(*min);
                    }
                    if let Some(max) = max {
                        stack.count = stack.count.min(*max);
                    }
                }
            }
        }
    }
    stacks.retain(|stack| stack.count > 0);
}

// ------------------------------------------------------------------
// Conversão JSON -> tabela bakeada (inteira ou nada)
// ------------------------------------------------------------------

const MAX_LOOT_DEPTH: usize = 8;

struct Converter<'a> {
    resolver: &'a IdResolver,
    /// Todas as tabelas cruas por chave (`blocks/diamond_ore`),
    /// para entrada aninhada.
    raw: &'a HashMap<String, Json>,
    stack: Vec<String>,
}

fn strip_namespace(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}

impl Converter<'_> {
    fn number(&self, json: Option<&Json>) -> Result<NumberProvider, String> {
        match json {
            Some(Json::Num(value)) => Ok(NumberProvider::Constant(*value)),
            Some(obj @ Json::Obj(_)) => {
                let kind = obj
                    .get("type")
                    .and_then(|v| v.as_str())
                    .map(strip_namespace)
                    .unwrap_or("constant");
                match kind {
                    "constant" => Ok(NumberProvider::Constant(
                        obj.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    )),
                    "uniform" => Ok(NumberProvider::Uniform(
                        self.number(obj.get("min"))?.constant()?,
                        self.number(obj.get("max"))?.constant()?,
                    )),
                    "binomial" => Ok(NumberProvider::Binomial(
                        self.number(obj.get("n"))?.constant()?.round().max(0.0) as u32,
                        self.number(obj.get("p"))?.constant()?,
                    )),
                    other => Err(format!("number provider {other} sem equivalente")),
                }
            }
            _ => Err("number provider ausente".into()),
        }
    }

    fn conditions(&self, json: Option<&Json>) -> Result<Vec<Condition>, String> {
        let mut out = Vec::new();
        if let Some(Json::Arr(items)) = json {
            for item in items {
                out.push(self.condition(item)?);
            }
        }
        Ok(out)
    }

    fn condition(&self, json: &Json) -> Result<Condition, String> {
        let kind = json
            .get("condition")
            .and_then(|v| v.as_str())
            .map(strip_namespace)
            .ok_or("condição sem tipo")?;
        Ok(match kind {
            "survives_explosion" => Condition::SurvivesExplosion,
            "random_chance" => Condition::RandomChance(
                json.get("chance").and_then(|v| v.as_f64()).unwrap_or(0.0),
            ),
            "random_chance_with_enchanted_bonus" => {
                let enchanted = match json.get("enchanted_chance") {
                    Some(Json::Arr(values)) => Some(EnchantedChance::Table(
                        values.iter().map(|v| v.as_f64().filter(|v| v.is_finite())
                            .ok_or("chance encantada inválida")).collect::<Result<_, _>>()?,
                    )),
                    Some(value) if value.get("type").and_then(|v| v.as_str())
                        .map(strip_namespace) == Some("linear") => {
                        let number = |key| value.get(key).and_then(|v| v.as_f64())
                            .filter(|v| v.is_finite()).ok_or("chance linear inválida");
                        Some(EnchantedChance::Linear {
                            base: number("base")?, per_extra: number("per_level_above_first")?,
                        })
                    }
                    Some(_) => return Err("chance encantada sem conversor".into()),
                    None => None,
                };
                Condition::RandomChanceWithEnchantedBonus {
                    unenchanted: json.get("unenchanted_chance").and_then(|v| v.as_f64())
                        .filter(|v| v.is_finite()).ok_or("chance sem encantamento inválida")?,
                    enchanted,
                    enchantment: enchant_kind(
                        json.get("enchantment").and_then(|v| v.as_str()).unwrap_or(""),
                    ),
                }
            }
            "table_bonus" => Condition::TableBonus {
                enchantment: enchant_kind(
                    json.get("enchantment").and_then(|v| v.as_str()).unwrap_or(""),
                ),
                chances: match json.get("chances") {
                    Some(Json::Arr(values)) => {
                        values.iter().filter_map(|v| v.as_f64()).collect()
                    }
                    _ => Vec::new(),
                },
            },
            "match_tool" => Condition::MatchTool(self.tool_predicates(json.get("predicate"))?),
            "killed_by_player" => Condition::KilledByPlayer,
            "inverted" => Condition::Inverted(Box::new(
                self.condition(json.get("term").ok_or("inverted sem term")?)?,
            )),
            "any_of" => Condition::AnyOf(self.condition_list(json.get("terms"))?),
            "all_of" => Condition::AllOf(self.condition_list(json.get("terms"))?),
            "block_state_property" => {
                let mut props = Vec::new();
                if let Some(Json::Obj(map)) = json.get("properties") {
                    for (key, value) in map {
                        let value = match value {
                            Json::Str(text) => text.clone(),
                            Json::Bool(flag) => flag.to_string(),
                            Json::Num(number) => format!("{}", *number as i64),
                            _ => return Err("propriedade de estado não escalar".into()),
                        };
                        props.push((key.clone(), value));
                    }
                }
                Condition::BlockStateProperty(props)
            }
            "entity_properties" => self.entity_condition(json)?,
            "damage_source_properties" => self.damage_condition(json)?,
            other => return Err(format!("condição {other} sem equivalente")),
        })
    }

    fn condition_list(&self, json: Option<&Json>) -> Result<Vec<Condition>, String> {
        match json {
            Some(Json::Arr(items)) => items.iter().map(|item| self.condition(item)).collect(),
            _ => Err("terms ausente".into()),
        }
    }

    #[cfg(feature="experimental-jukebox-loot")]
    fn entity_type_condition(&self,subject:EntitySubject,value:&Json)->Result<Condition,String>{
        fn canonical(s:&str)->Option<&str>{
            let s=s.strip_prefix("minecraft:").unwrap_or(s);
            (!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-'|b'.'|b'/'))
                &&!s.split('/').any(|p|p.is_empty()||p==".."||p==".")).then_some(s)
        }
        let ids:Vec<&str>=match value{
            Json::Str(id)=>vec![id.as_str()],
            Json::Arr(ids)=>ids.iter().map(|v|v.as_str().ok_or("tipo de entidade inválido".to_string())).collect::<Result<_,_>>()?,
            _=>return Err("tipo de entidade não é id/tag/lista".into()),
        };
        if ids.is_empty()||ids.len()>128{return Err("lista de tipos de entidade vazia/grande".into());}
        let mut types=Vec::new();
        for id in ids{
            if let Some(tag)=id.strip_prefix('#'){
                let tag=canonical(tag).ok_or("tag de entidade inválida")?;
                let resolved=self.resolver.tags.as_ref().and_then(|t|t.get("entity_type",tag))
                    .ok_or_else(||format!("tag entity_type/{tag} ausente"))?;
                if resolved.incomplete{return Err(format!("tag entity_type/{tag} incompleta"));}
                if types.len().saturating_add(resolved.raw_ids.len())>1024{return Err("expansão de entidades acima do teto".into());}
                for raw in &resolved.raw_ids{
                    types.push(canonical(raw).ok_or("id cru de entidade inválido")?.to_owned());
                }
            }else{
                types.push(canonical(id).ok_or("id de entidade inválido")?.to_owned());
            }
        }
        types.sort();types.dedup();
        if types.is_empty(){return Err("tag de entidade vazia".into());}
        Ok(Condition::EntityType{subject,types})
    }
    /// `entity_properties`: só aceitamos o que sabemos responder —
    /// presença de entidade (`this {}`) e `flags.is_on_fire`.
    /// Qualquer outra chave (equipamento, efeito, localização...)
    /// derruba a tabela para o fallback.
    fn entity_condition(&self, json: &Json) -> Result<Condition, String> {
        let entity = json.get("entity").and_then(|v| v.as_str()).unwrap_or("this");
        let predicate = json.get("predicate");
        #[cfg(feature="experimental-jukebox-loot")]
        if predicate.is_some_and(|p|!matches!(p,Json::Obj(_))){return Err("predicado de entidade inválido".into());}
        if entity=="this"{
            if let Some(Json::Obj(fields))=predicate{
                if fields.len()==1&&fields[0].0=="type_specific"{
                    let Json::Obj(parts)=&fields[0].1 else{return Err("type_specific inválido".into());};
                    if parts.len()!=2||fields[0].1.get("type").and_then(Json::as_str)!=Some("minecraft:slime"){return Err("type_specific sem equivalente".into());}
                    let n=|j:&Json|j.as_f64().filter(|x|x.is_finite()&&x.fract()==0.&&(1. ..=127.).contains(x)).map(|x|x as u8).ok_or("tamanho slime inválido");
                    let (min,max)=match fields[0].1.get("size"){
                        Some(Json::Num(_))=>{let x=n(fields[0].1.get("size").unwrap())?;(x,x)},
                        Some(Json::Obj(bounds))=>{
                            if bounds.is_empty()||bounds.iter().any(|(k,_)|k!="min"&&k!="max")||bounds.len()>2{return Err("faixa slime inválida".into());}
                            let min=fields[0].1.get("size").unwrap().get("min").map(n).transpose()?.unwrap_or(1);
                            let max=fields[0].1.get("size").unwrap().get("max").map(n).transpose()?.unwrap_or(127);
                            (min,max)
                        },
                        _=>return Err("size slime ausente".into()),
                    };
                    if min>max{return Err("faixa slime invertida".into());}
                    return Ok(Condition::SlimeSize{min,max});
                }
            }
        }
        let mut on_fire = None;
        #[cfg(feature="experimental-jukebox-loot")]
        let mut type_predicate=None;
        if let Some(Json::Obj(map)) = predicate {
            #[cfg(feature="experimental-jukebox-loot")]
            if map.iter().any(|(k,_)|k=="type")&&map.iter().map(|(k,_)|k).collect::<HashSet<_>>().len()!=map.len(){return Err("predicado de entidade duplicado".into());}
            for (key, value) in map {
                match key.as_str() {
                    #[cfg(feature="experimental-jukebox-loot")]
                    "type"=>{
                        let subject=match entity{
                            "attacker"=>EntitySubject::Attacker,
                            "direct_attacker"=>EntitySubject::DirectAttacker,
                            _=>return Err(format!("entidade {entity} sem equivalente")),
                        };
                        type_predicate=Some(self.entity_type_condition(subject,value)?);
                    }
                    "flags" => {
                        if let Json::Obj(flags) = value {
                            for (flag, flag_value) in flags {
                                if flag == "is_on_fire" {
                                    on_fire = flag_value.as_bool();
                                    #[cfg(feature="experimental-jukebox-loot")]
                                    if on_fire.is_none(){return Err("flag is_on_fire inválida".into());}
                                } else {
                                    return Err(format!("flag de entidade {flag} sem equivalente"));
                                }
                            }
                        }else{
                            #[cfg(feature="experimental-jukebox-loot")]
                            return Err("flags de entidade inválidas".into());
                        }
                    }
                    // Equipamento com encantamento que não temos
                    // (ex.: aspecto flamejante fundindo o loot):
                    // nunca verdadeiro no nosso jogo. Mob nosso
                    // também não veste nada.
                    "equipment" => {
                        let text = format!("{value:?}");
                        if text.contains("enchantments") || entity == "this" {
                            return Ok(Condition::Never);
                        }
                        return Err("predicado de equipamento sem equivalente".into());
                    }
                    other => {
                        return Err(format!("predicado de entidade {other} sem equivalente"));
                    }
                }
            }
        }
        #[cfg(feature="experimental-jukebox-loot")]
        if let Some(typed)=type_predicate{
            if on_fire.is_some(){return Err("fogo do atacante sem equivalente".into());}
            return Ok(typed);
        }
        match entity {
            // `this` na tabela de mob é o morto; em bloco, quem
            // quebrou. Nos dois casos `is_on_fire` é o nosso sinal.
            "this" => Ok(Condition::Entity { on_fire, is_attacker: on_fire.is_none() }),
            "attacker" | "direct_attacker" => {
                if on_fire.is_some() {
                    // Não rastreamos fogo do atacante.
                    return Err("fogo do atacante sem equivalente".into());
                }
                Ok(Condition::Entity { on_fire: None, is_attacker: true })
            }
            other => Err(format!("entidade {other} sem equivalente")),
        }
    }

    /// `damage_source_properties`: o único uso nas tabelas que nos
    /// interessam é "atacante com encantamento que funde o loot"
    /// (fire_aspect) — encantamento que não temos, logo nunca.
    /// Qualquer outra forma derruba a tabela.
    fn damage_condition(&self, json: &Json) -> Result<Condition, String> {
        let Some(predicate) = json.get("predicate") else {
            return Err("damage_source_properties sem predicate".into());
        };
        // Frog is not a modeled source yet. Official slime/magma loot
        // contains a frog-only branch; refuse unknown fields and only mark
        // precisely the absent frog/variant predicate as impossible.
        if let Json::Obj(root)=predicate{
            if root.len()==1&&root[0].0=="source_entity"{
                let entity=&root[0].1;
                if entity.get("type").and_then(Json::as_str)==Some("minecraft:frog"){
                    if let Json::Obj(fields)=entity{
                        if fields.len()==1{return Ok(Condition::Never);}
                        if fields.len()==2&&entity.get("type_specific").is_some_and(|v|
                            matches!(v,Json::Obj(p)if p.len()==2&&v.get("type").and_then(Json::as_str)==Some("minecraft:frog")
                            &&matches!(v.get("variant").and_then(Json::as_str),Some("minecraft:warm"|"minecraft:cold"|"minecraft:temperate")))){
                            return Ok(Condition::Never);
                        }
                    }
                }
            }
        }
        #[cfg(feature="experimental-jukebox-loot")]
        if let Json::Obj(map)=predicate{
            // Suporta somente causa efetivamente modelada. Outras
            // propriedades do dano não viram equivalentes aproximados.
            if !map.is_empty()&&map.iter().all(|(k,_)|matches!(k.as_str(),"source_entity"|"direct_entity")){
                if map.len()>2||map.iter().map(|(k,_)|k).collect::<HashSet<_>>().len()!=map.len(){return Err("causa duplicada".into());}
                let mut terms=Vec::new();
                for (key,value) in map{
                    let Json::Obj(entity)=value else{return Err("predicado da causa inválido".into());};
                    if entity.len()!=1{return Err("predicado da causa sem equivalente".into());}
                    let typed=value.get("type").ok_or("causa sem tipo")?;
                    let subject=if key=="source_entity"{EntitySubject::Attacker}else{EntitySubject::DirectAttacker};
                    terms.push(self.entity_type_condition(subject,typed)?);
                }
                return Ok(Condition::AllOf(terms));
            }
        }
        let text = format!("{predicate:?}");
        if text.contains("fire_aspect") || text.contains("smelts_loot") {
            Ok(Condition::Never)
        } else {
            Err("damage_source_properties sem equivalente".into())
        }
    }

    fn tool_predicates(&self, json: Option<&Json>) -> Result<Vec<ToolPredicate>, String> {
        let mut out = Vec::new();
        let Some(predicate) = json else { return Ok(out) };
        if let Some(items) = predicate.get("items") {
            match items {
                Json::Str(id) => {
                    if let Some(tag) = id.strip_prefix('#') {
                        out.push(ToolPredicate::Tag(self.tag_items(tag)?));
                    } else {
                        // Item sem equivalente (tesoura): nunca casa.
                        out.push(ToolPredicate::Item(self.resolver.item(id)));
                    }
                }
                Json::Arr(list) => {
                    let mut set = HashSet::new();
                    for entry in list {
                        if let Some(id) = entry.as_str() {
                            if let Some(tag) = id.strip_prefix('#') {
                                set.extend(self.tag_items(tag)?);
                            } else if let Some(item) = self.resolver.item(id) {
                                set.insert(item);
                            }
                        }
                    }
                    out.push(ToolPredicate::Tag(set));
                }
                _ => return Err("predicate.items inválido".into()),
            }
        }
        if let Some(Json::Obj(predicates)) = predicate.get("predicates") {
            for (key, value) in predicates {
                if strip_namespace(key) == "enchantments" {
                    if let Json::Arr(list) = value {
                        for entry in list {
                            let id = entry
                                .get("enchantments")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let min_level = entry
                                .get("levels")
                                .and_then(|levels| levels.get("min"))
                                .and_then(|v| v.as_f64())
                                .unwrap_or(1.0)
                                .round()
                                .max(1.0) as u8;
                            out.push(ToolPredicate::Enchant {
                                kind: enchant_kind(id),
                                min_level,
                            });
                        }
                    }
                } else {
                    return Err(format!("predicado de ferramenta {key} sem equivalente"));
                }
            }
        }
        Ok(out)
    }

    /// Tag de itens resolvida por completo: se algum valor não tem
    /// equivalente nosso, a probabilidade mudaria — erro (a tabela
    /// inteira cai no fallback).
    fn tag_items(&self, tag: &str) -> Result<HashSet<ItemId>, String> {
        let name = strip_namespace(tag);
        #[cfg(feature="experimental-jukebox-loot")]
        if tag.contains(':')&&!tag.starts_with("minecraft:"){return Err("namespace da tag item não suportado".into());}
        let bake = self
            .resolver
            .tags
            .as_ref()
            .ok_or_else(|| format!("tag {name} sem fonte de tags"))?;
        let resolved = bake
            .get("item", name)
            .ok_or_else(|| format!("tag item/{name} ausente"))?;
        #[cfg(feature="experimental-jukebox-loot")]
        if resolved.incomplete{return Err(format!("tag item/{name} incompleta"));}
        if resolved.unmapped > 0 {
            return Err(format!(
                "tag item/{name} tem {} valores sem equivalente",
                resolved.unmapped
            ));
        }
        Ok(resolved.items.clone())
    }

    fn functions(&self, json: Option<&Json>) -> Result<Vec<ConditionedFunction>, String> {
        let mut out = Vec::new();
        if let Some(Json::Arr(items)) = json {
            for item in items {
                if let Some(function) = self.function(item)? {
                    let conditions = self.conditions(item.get("conditions"))?;
                    out.push((function, conditions));
                }
            }
        }
        Ok(out)
    }

    fn function(&self, json: &Json) -> Result<Option<LootFunction>, String> {
        let kind = json
            .get("function")
            .and_then(|v| v.as_str())
            .map(strip_namespace)
            .ok_or("função sem tipo")?;
        Ok(Some(match kind {
            "set_count" => LootFunction::SetCount(
                self.number(json.get("count"))?,
                json.get("add").and_then(|v| v.as_bool()).unwrap_or(false),
            ),
            #[cfg(feature="qa-typed-loot-damage")]
            "set_damage"=>{
                strict_damage_fields(json,&["function","damage","add","conditions"])?;
                if json.get("function").and_then(Json::as_str)!=Some("minecraft:set_damage")
                    ||json.get("add").is_some_and(|j|j.as_bool()!=Some(false))
                    ||json.get("conditions").is_some_and(|j|j.as_arr().is_none_or(|a|!a.is_empty())){
                    return Err("unsupported additive/conditional damage".into());
                }
                LootFunction::SetDamage(RemainingRange::parse(json.get("damage").ok_or("damage missing")?)?)
            }
            "apply_bonus" => {
                let formula = match json
                    .get("formula")
                    .and_then(|v| v.as_str())
                    .map(strip_namespace)
                    .unwrap_or("")
                {
                    "ore_drops" => BonusFormula::OreDrops,
                    "uniform_bonus_count" => BonusFormula::UniformBonusCount(
                        json.get("parameters")
                            .and_then(|p| p.get("bonusMultiplier"))
                            .and_then(|v| v.as_f64())
                            .unwrap_or(1.0)
                            .round() as i64,
                    ),
                    "binomial_with_bonus_count" => BonusFormula::BinomialWithBonusCount {
                        extra: json
                            .get("parameters")
                            .and_then(|p| p.get("extra"))
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0)
                            .round()
                            .max(0.0) as u32,
                        probability: json
                            .get("parameters")
                            .and_then(|p| p.get("probability"))
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0),
                    },
                    other => return Err(format!("fórmula apply_bonus {other} sem equivalente")),
                };
                LootFunction::ApplyBonus {
                    enchantment: enchant_kind(
                        json.get("enchantment").and_then(|v| v.as_str()).unwrap_or(""),
                    ),
                    formula,
                }
            }
            "enchanted_count_increase" => LootFunction::EnchantedCountIncrease {
                enchantment: enchant_kind(
                    json.get("enchantment").and_then(|v| v.as_str()).unwrap_or(""),
                ),
                count: self.number(json.get("count"))?,
                limit:json.get("limit").and_then(|v|v.as_f64()).map(|v|v.round()as i64).filter(|&v|v>0),
            },
            "explosion_decay" => LootFunction::ExplosionDecay,
            "furnace_smelt" => LootFunction::FurnaceSmelt,
            "limit_count" => {
                let limit = json.get("limit");
                let bound = |key: &str| -> Option<i64> {
                    match limit.and_then(|l| l.get(key)) {
                        Some(Json::Num(value)) => Some(value.round() as i64),
                        Some(obj) => obj
                            .get("value")
                            .and_then(|v| v.as_f64())
                            .map(|v| v.round() as i64),
                        None => None,
                    }
                };
                LootFunction::LimitCount { min: bound("min"), max: bound("max") }
            }
            // Nome customizado de block entity: não guardamos nome
            // em bloco colocado, então é no-op exato no nosso jogo.
            "copy_components" | "copy_name" => {
                let text = format!("{json:?}");
                if text.contains("custom_name") && !text.contains("block_state") {
                    return Ok(None);
                }
                return Err(format!("função {kind} sem equivalente"));
            }
            other => return Err(format!("função {other} sem equivalente")),
        }))
    }

    fn entry(&mut self, json: &Json, depth: usize) -> Result<LootEntry, String> {
        if depth > MAX_LOOT_DEPTH {
            return Err("entrada aninhada fundo demais".into());
        }
        let kind_id = json
            .get("type")
            .and_then(|v| v.as_str())
            .map(strip_namespace)
            .ok_or("entrada sem tipo")?;
        #[cfg(feature="qa-typed-loot-swift-book")]
        if kind_id=="item"&&json.get("name").and_then(Json::as_str)==Some("minecraft:book"){
            if let Some(funcs)=json.get("functions").and_then(Json::as_arr){
                if funcs.iter().any(|f|f.get("function").and_then(Json::as_str).is_some_and(|id|strip_namespace(id)=="enchant_randomly")){
                    strict_damage_fields(json,&["type","name","weight","quality","conditions","functions"])?;
                    let [f]=funcs else{return Err("specific enchanted book must have exactly one function".into());};
                    strict_damage_fields(f,&["function","options"])?;
                    if f.get("function").and_then(Json::as_str)!=Some("minecraft:enchant_randomly")
                        ||f.get("options").and_then(Json::as_str)!=Some("minecraft:swift_sneak"){
                        return Err("unverified random book enchant set".into());
                    }
                    let integer=|name:&str,default:i64,lo:f64|->Result<i64,String>{
                        match json.get(name){
                            None=>Ok(default),
                            Some(j)=>j.as_f64().filter(|v|v.is_finite()&&v.fract()==0.&&(lo..=1_000_000.).contains(v)).map(|v|v as i64).ok_or(format!("invalid book {name}"))
                        }
                    };
                    if json.get("conditions").is_some_and(|j|j.as_arr().is_none_or(|a|!a.is_empty())){return Err("unverified conditional random book".into());}
                    return Ok(LootEntry{kind:EntryKind::SpecificSwiftBook,weight:integer("weight",1,0.)?,quality:integer("quality",0,-1_000_000.)?,
                        conditions:Vec::new(),functions:Vec::new()});
                }
            }
        }
        // Resolve constant, unconditional PotionContents at bake time.
        // Unknown/custom/conditional tipped arrows remain unsupported rather
        // than silently becoming a regular arrow or losing their metadata.
        let tipped=kind_id=="item"&&json.get("name").and_then(Json::as_str).is_some_and(|id|strip_namespace(id)=="tipped_arrow");
        #[cfg(feature="qa-typed-loot-potion")]
        let ordinary_potion=kind_id=="item"&&json.get("name").and_then(Json::as_str)==Some("minecraft:potion");
        #[cfg(not(feature="qa-typed-loot-potion"))]
        let ordinary_potion=false;
        let mut tipped_functions=None;
        let tipped_item=if tipped||ordinary_potion{
            #[cfg(feature="qa-typed-loot-potion")]
            if ordinary_potion{strict_damage_fields(json,&["type","name","weight","quality","conditions","functions"])?;}
            let Some(Json::Arr(functions))=json.get("functions")else{return Err("tipped_arrow sem set_potion".into());};
            let mut potion=None;let mut other=Vec::new();
            for f in functions{
                if f.get("function").and_then(Json::as_str).is_some_and(|id|strip_namespace(id)=="set_potion"){
                    if potion.is_some()||f.get("conditions").is_some(){return Err("set_potion dinamica/duplicada".into());}
                    #[cfg(feature="qa-typed-loot-potion")]
                    if ordinary_potion{
                        strict_damage_fields(f,&["function","id"])?;
                        if f.get("function").and_then(Json::as_str)!=Some("minecraft:set_potion"){return Err("unsupported potion namespace".into());}
                        // Only the exact drinkable content required by the
                        // Ancient City table is admitted here. Other potion
                        // IDs must have their own verified native duration.
                        potion=match f.get("id").and_then(Json::as_str){
                            Some("minecraft:strong_regeneration")=>Some(crate::alchemy::PotionSpec{kind:crate::alchemy::PotionKind::Effect(crate::alchemy::EffectKind::Regeneration),variant:crate::alchemy::PotionVariant::Strong,splash:false}.item_id()),
                            _=>None
                        };
                    }else{potion=f.get("id").and_then(Json::as_str).and_then(crate::tipped_arrow::item_for_key);}
                    #[cfg(not(feature="qa-typed-loot-potion"))]
                    {potion=f.get("id").and_then(Json::as_str).and_then(crate::tipped_arrow::item_for_key);}
                    if potion.is_none(){return Err("pocao tipped desconhecida".into());}
                }else{other.push(f.clone());}
            }
            tipped_functions=Some(Json::Arr(other));
            Some(potion.ok_or("tipped_arrow sem conteudo")?)
        }else{None};
        let kind = match kind_id {
            "item" => {
                let id = json.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if let Some(item)=tipped_item.or_else(||self.resolver.item(id)){EntryKind::Item(item)}
                else{
                    // In the local magma cube table, frog-only lamps are
                    // unreachable until frog actors/variants exist. Leave
                    // their exact Never condition attached, not an
                    // equivalent item or a dropped condition.
                    let expected=match strip_namespace(id){
                        "pearlescent_froglight"=>Some("minecraft:warm"),
                        "verdant_froglight"=>Some("minecraft:cold"),
                        "ochre_froglight"=>Some("minecraft:temperate"),_=>None,
                    };
                    let frog_only=expected.is_some_and(|variant| matches!(json.get("conditions"),Some(Json::Arr(terms)) if terms.iter().any(|t|{
                        let Some(p)=t.get("predicate")else{return false;};
                        let Some(source)=p.get("source_entity")else{return false;};
                        t.get("condition").and_then(Json::as_str)==Some("minecraft:damage_source_properties")
                            &&matches!(p,Json::Obj(entries)if entries.len()==1)
                            &&matches!(source,Json::Obj(entries)if entries.len()==2)
                            &&source.get("type").and_then(Json::as_str)==Some("minecraft:frog")
                            &&source.get("type_specific").is_some_and(|v|matches!(v,Json::Obj(entries)if entries.len()==2)
                                &&v.get("type").and_then(Json::as_str)==Some("minecraft:frog")
                                &&v.get("variant").and_then(Json::as_str)==Some(variant))
                    })));
                    if !frog_only{return Err(format!("item {} sem equivalente",strip_namespace(id)));}
                    EntryKind::Empty
                }
            }
            "empty" => EntryKind::Empty,
            "tag" => {
                let name = json.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let mut items: Vec<ItemId> = self.tag_items(name)?.into_iter().collect();
                items.sort_by_key(|item| item.0);
                if items.is_empty() {
                    return Err(format!("tag {} vazia para nós", strip_namespace(name)));
                }
                #[cfg(feature="experimental-jukebox-loot")]
                {
                    match json.get("expand"){
                        Some(Json::Bool(true))=>EntryKind::TagExpanded(items),
                        Some(Json::Bool(false))=>EntryKind::TagAll(items),
                        Some(_)=>return Err("expand de tag inválido".into()),
                        None=>EntryKind::Tag(items),
                    }
                }
                #[cfg(not(feature="experimental-jukebox-loot"))]
                EntryKind::Tag(items)
            }
            "loot_table" => {
                let name = json.get("value").and_then(|v| v.as_str()).unwrap_or("");
                let key = strip_namespace(name).to_string();
                if self.stack.contains(&key) {
                    return Err(format!("tabela aninhada em ciclo: {key}"));
                }
                let raw = self
                    .raw
                    .get(&key)
                    .ok_or_else(|| format!("tabela aninhada {key} ausente"))?
                    .clone();
                self.stack.push(key);
                let table = self.table(&raw, depth + 1);
                self.stack.pop();
                EntryKind::Nested(Box::new(table?))
            }
            "alternatives" | "group" | "sequence" => {
                let children = match json.get("children") {
                    Some(Json::Arr(list)) => list
                        .iter()
                        .map(|child| self.entry(child, depth + 1))
                        .collect::<Result<Vec<LootEntry>, String>>()?,
                    _ => return Err(format!("{kind_id} sem children")),
                };
                match kind_id {
                    "alternatives" => EntryKind::Alternatives(children),
                    "group" => EntryKind::Group(children),
                    _ => EntryKind::Sequence(children),
                }
            }
            other => return Err(format!("entrada {other} sem equivalente")),
        };
        Ok(LootEntry {
            kind,
            weight: json
                .get("weight")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .round() as i64,
            quality: json
                .get("quality")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .round() as i64,
            conditions: self.conditions(json.get("conditions"))?,
            functions: self.functions(tipped_functions.as_ref().or_else(||json.get("functions")))?,
        })
    }

    fn table(&mut self, json: &Json, depth: usize) -> Result<LootTable, String> {
        if depth > MAX_LOOT_DEPTH {
            return Err("tabela aninhada fundo demais".into());
        }
        let mut pools = Vec::new();
        if let Some(Json::Arr(list)) = json.get("pools") {
            for pool in list {
                let entries = match pool.get("entries") {
                    Some(Json::Arr(entries)) => entries
                        .iter()
                        .map(|entry| self.entry(entry, depth + 1))
                        .collect::<Result<Vec<LootEntry>, String>>()?,
                    _ => Vec::new(),
                };
                pools.push(LootPool {
                    rolls: self.number(pool.get("rolls"))?,
                    bonus_rolls: match pool.get("bonus_rolls") {
                        Some(value) => self.number(Some(value))?,
                        None => NumberProvider::Constant(0.0),
                    },
                    entries,
                    conditions: self.conditions(pool.get("conditions"))?,
                    functions: self.functions(pool.get("functions"))?,
                });
            }
        }
        let table=LootTable { pools, functions: self.functions(json.get("functions"))? };
        #[cfg(feature="qa-typed-loot-damage")]
        if table.typed_function_flags()==(true,true){return Err("damage and smelting combination not verified".into());}
        Ok(table)
    }
}

impl NumberProvider {
    fn constant(&self) -> Result<f64, String> {
        match self {
            NumberProvider::Constant(value) => Ok(*value),
            _ => Err("provider aninhado não constante".into()),
        }
    }
}

// ------------------------------------------------------------------
// Bake: tabelas por bloco/mob/baú + cobertura
// ------------------------------------------------------------------

/// Resultado do bake de loot: só tabelas convertidas inteiras.
/// Quem não está aqui usa o drop próprio (fallback), contado.
#[derive(Clone, Debug, Default)]
pub struct LootBake {
    pub fishing_fish: Option<crate::fishing::FishWeights>,
    pub by_block: HashMap<BlockId, LootTable>,
    pub by_mob: HashMap<MobKind, LootTable>,
    pub shulker: Option<LootTable>,
    pub by_chest: HashMap<ChestLootKind, LootTable>,
    pub files_seen: usize,
    pub blocks_mapped: usize,
    pub blocks_converted: usize,
    pub blocks_fallback: usize,
    pub mobs_mapped: usize,
    pub mobs_converted: usize,
    pub mobs_fallback: usize,
    pub chests_mapped: usize,
    pub chests_converted: usize,
    pub chests_fallback: usize,
    /// Diagnóstico específico do baú, mesmo quando a amostra global lota.
    pub chest_fallback_reasons: HashMap<ChestLootKind, String>,
    /// Amostra de motivos de fallback (`diamond_ore: ...`), para o
    /// log dizer exatamente o que ficou próprio e por quê.
    pub fallback_reasons: Vec<String>,
}

impl LootBake {
    pub fn block_table(&self, block: BlockId) -> Option<&LootTable> {
        self.by_block.get(&block)
    }

    pub fn mob_table(&self, kind: MobKind) -> Option<&LootTable> {
        self.by_mob.get(&kind)
    }

    pub fn chest_table(&self, kind: ChestLootKind) -> Option<&LootTable> {
        self.by_chest.get(&kind)
    }

    pub fn is_empty(&self) -> bool {
        self.fishing_fish.is_none() && self.by_block.is_empty() && self.by_mob.is_empty() && self.by_chest.is_empty() && self.shulker.is_none()
    }
}

/// Converte uma tabela JSON isolada (fixtures de teste e tabelas
/// aninhadas já resolvidas pelo bake). `raw` traz as tabelas
/// aninhadas por chave, se houver.
pub(crate) fn convert_table(
    json: &Json,
    resolver: &IdResolver,
    raw: &HashMap<String, Json>,
) -> Result<LootTable, String> {
    let mut converter = Converter { resolver, raw, stack: Vec::new() };
    converter.table(json, 0)
}

/// Bakeia as tabelas dos nossos blocos/mobs/baús a partir dos
/// arquivos crus (`chave -> bytes`, chave sem `.json`). Arquivo
/// quebrado/sem equivalente vira fallback contado, nunca erro.
pub(crate) fn bake_loot(files: &[(String, Vec<u8>)], resolver: &IdResolver) -> LootBake {
    let mut raw: HashMap<String, Json> = HashMap::new();
    for (key, bytes) in files {
        if let Ok(json) = parse_json(bytes) {
            raw.insert(key.clone(), json);
        }
    }
    let mut bake = LootBake { files_seen: files.len(), ..LootBake::default() };
    let reason = |bake: &mut LootBake, label: &str, why: String| {
        if bake.fallback_reasons.len() < 24 {
            bake.fallback_reasons.push(format!("{label}: {why}"));
        }
    };

    if let Some(json) = raw.get("gameplay/fishing/fish") {
        bake.fishing_fish = crate::fishing::FishWeights::from_local_table(json);
        if bake.fishing_fish.is_none() {
            reason(&mut bake, "gameplay/fishing/fish", "formato de espécies incompatível".into());
        }
    }

    // Blocos: variantes do mesmo id compartilham a conversão.
    let mut converted_by_id: HashMap<&'static str, Option<LootTable>> = HashMap::new();
    for (block, vanilla) in block_vanilla_map() {
        bake.blocks_mapped += 1;
        let entry = converted_by_id.entry(vanilla).or_insert_with(|| {
            let key = format!("blocks/{vanilla}");
            match raw.get(&key) {
                Some(json) => match convert_table(json, resolver, &raw) {
                    Ok(table) => Some(table),
                    Err(why) => {
                        reason(&mut bake, &key, why);
                        None
                    }
                },
                None => {
                    reason(&mut bake, &key, "sem arquivo de loot".into());
                    None
                }
            }
        });
        match entry {
            Some(table) => {
                bake.by_block.insert(block, table.clone());
                bake.blocks_converted += 1;
            }
            None => bake.blocks_fallback += 1,
        }
    }

    // Mobs. Exceção explícita: ovelha — sem tosquia, a tabela
    // vanilla (só carne) removeria a única fonte prática de lã
    // para a cama; o drop próprio (lã + carne) é preservado e
    // contado como fallback/preservado, mesmo convertendo.
    for kind in ALL_MOBS {
        bake.mobs_mapped += 1;
        let vanilla = mob_vanilla_id(kind);
        let key = format!("entities/{vanilla}");
        let converted = match raw.get(&key) {
            Some(json) => match convert_table(json, resolver, &raw) {
                Ok(table) => Some(table),
                Err(why) => {
                    reason(&mut bake, &key, why);
                    None
                }
            },
            None => {
                reason(&mut bake, &key, "sem arquivo de loot".into());
                None
            }
        };
        match converted {
            Some(table) if kind != MobKind::Sheep => {
                bake.by_mob.insert(kind, table);
                bake.mobs_converted += 1;
            }
            Some(_) => {
                reason(&mut bake, &key, "preservado: lã sem tosquia".into());
                bake.mobs_fallback += 1;
            }
            None => bake.mobs_fallback += 1,
        }
    }

    // A sentinela é ancorada e não pertence ao enum de mobs móveis.
    const SHULKER: &str = "entities/shulker";
    bake.mobs_mapped += 1;
    match raw.get(SHULKER).ok_or_else(|| "sem arquivo de loot".into())
        .and_then(|json| convert_table(json, resolver, &raw)) {
        Ok(table) => {
            bake.shulker = Some(table);
            bake.mobs_converted += 1;
        }
        Err(why) => {
            reason(&mut bake, SHULKER, why);
            bake.mobs_fallback += 1;
        }
    }

    for chest in ALL_CHESTS {
        bake.chests_mapped += 1;
        let key = chest.vanilla_id().to_string();
        match raw.get(&key) {
            Some(json) => match convert_table(json, resolver, &raw) {
                Ok(table) => {
                    bake.by_chest.insert(chest, table);
                    bake.chests_converted += 1;
                }
                Err(why) => {
                    bake.chest_fallback_reasons.insert(chest, why.clone());
                    reason(&mut bake, &key, why);
                    bake.chests_fallback += 1;
                }
            },
            None => {
                bake.chest_fallback_reasons.insert(chest, "sem arquivo de loot".into());
                reason(&mut bake, &key, "sem arquivo de loot".into());
                bake.chests_fallback += 1;
            }
        }
    }
    bake
}

#[cfg(test)]
mod shulker_loot_tests {
    use super::*;
    use crate::item::ITEM_SHULKER_SHELL;

    #[test]
    fn shulker_casco_registrado_e_fallback_sem_saque() {
        let registry = ItemRegistry::new();
        assert_eq!(registry.get(ITEM_SHULKER_SHELL).unwrap().max_stack, 64);
        let count = (0..8192).filter(|&seed| shulker_shell_fallback(&LootContext::new(seed))).count();
        assert!((3890..4302).contains(&count), "{count}");
    }

    #[test]
    fn shulker_bake_aceita_curva_linear_sem_ignorar_nivel() {
        // Fixture original de teste, com probabilidades extremas
        // para mostrar comportamento sem depender de amostra aleatória.
        let fixture = |provider: &str| format!(r#"{{
            "pools": [{{
                "rolls": 1,
                "conditions": [{{
                    "condition": "minecraft:random_chance_with_enchanted_bonus",
                    "enchantment": "minecraft:looting", "unenchanted_chance": 0,
                    "enchanted_chance": {provider}
                }}],
                "entries": [{{ "type": "minecraft:item", "name": "minecraft:shulker_shell" }}]
            }}]
        }}"#);
        let data = |p| bake_loot(&[("entities/shulker".into(), fixture(p).into_bytes())], &IdResolver::new());
        let linear = data(r#"{"type":"minecraft:linear","base":0,"per_level_above_first":1}"#);
        let table = linear.shulker.as_ref().unwrap();
        let registry = ItemRegistry::new();
        let mut ctx = LootContext::new(7);
        for level in [0, 1] {
            ctx.looting = level;
            assert!(table.roll(&ctx, &registry, &|_| None).is_empty());
        }
        ctx.looting = 2;
        let rolled = table.roll(&ctx, &registry, &|_| None);
        assert_eq!(rolled.len(), 1);
        assert_eq!((rolled[0].item, rolled[0].count), (ITEM_SHULKER_SHELL, 1));
        assert!(data(r#"{"type":"minecraft:unsupported","base":1}"#).shulker.is_none());
        assert!(data(r#"{"type":"minecraft:linear","base":1}"#).shulker.is_none());
    }
}

#[cfg(test)]
#[test]
#[ignore = "requer o JAR local original; nenhum dado externo é embutido"]
fn shulker_audita_probabilidade_no_jar_local() {
    use crate::item::ITEM_SHULKER_SHELL;
    let path = std::env::var_os("TECHCRAFT_JAVA_REF").expect("caminho local do JAR");
    let data = crate::vanilla_data::load_from_path(std::path::Path::new(&path)).unwrap();
    let table = data.loot.shulker.as_ref().expect("tabela inteira convertida");
    let registry = ItemRegistry::new();
    const N: u64 = 65536;
    let mut counts = [0u64; 4];
    for (level, count) in counts.iter_mut().enumerate() {
        for seed in 0..N {
            let mut ctx = LootContext::new(seed);
            ctx.looting = level as u8;
            let rolled = data.roll_loot(table, &ctx, &registry);
            assert!(rolled.len() <= 1);
            if let Some(stack) = rolled.first() {
                assert_eq!((stack.item, stack.count), (ITEM_SHULKER_SHELL, 1));
                *count += 1;
            }
            if level == 0 {
                assert_eq!(!rolled.is_empty(), shulker_shell_fallback(&ctx));
            }
        }
    }
    let probs = [0.5, 0.5625, 0.625, 0.6875];
    for (n, p) in counts.into_iter().zip(probs) {
        assert!((n as f64 / N as f64 - p).abs() < 0.012);
    }
    println!("amostra de {N} sementes por nível: {counts:?}");
}

#[cfg(test)]
#[test]
fn enchanted_golden_apple_local_loot_only_no_invented_fallback(){
    use crate::item::ITEM_ENCHANTED_GOLDEN_APPLE;
    let fixture=br#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:enchanted_golden_apple"}]}]}"#;
    let registry=ItemRegistry::new();
    let absent=bake_loot(&[],&IdResolver::new());assert!(absent.chest_table(ChestLootKind::DesertTemple).is_none());
    let raw=[("chests/desert_pyramid".into(),fixture.to_vec())];
    let mut resolver=IdResolver::new();
    assert!(bake_loot(&raw,&resolver).chest_table(ChestLootKind::DesertTemple).is_none());
    // Injeção explícita somente no teste; nunca no resolvedor de mundos comuns.
    resolver.by_vanilla_id.insert("enchanted_golden_apple".into(),"maca dourada encantada");
    let baked=bake_loot(&raw,&resolver);
    let table=baked.chest_table(ChestLootKind::DesertTemple).unwrap();
    for seed in 0..32{
        assert_eq!(table.roll(&LootContext::new(seed),&registry,&|_|None),vec![ItemStack::new(&registry,ITEM_ENCHANTED_GOLDEN_APPLE,1)]);
    }
    assert!(baked.chest_table(ChestLootKind::ShipwreckSupply).is_none());
    println!("ENCHANTED_GOLDEN_APPLE_LOOT_OK fixture=32 absent=2 normal_disabled=1 no_fallback=1");
}


#[cfg(test)]
#[test]
fn typed_loot_legacy_exact_witness(){
    // Authored fixture: mixed weighting, count, repeat and merging.
    let r=ItemRegistry::new();let mut resolver=IdResolver::new();
    resolver.by_vanilla_id.insert("diamond_hoe".into(),"enxada de diamante");
    resolver.by_vanilla_id.insert("diamond".into(),"diamante");
    let fixture=br#"{"pools":[{"rolls":{"type":"minecraft:uniform","min":2,"max":7},"entries":[{"type":"minecraft:item","name":"minecraft:diamond_hoe","weight":2},{"type":"minecraft:item","name":"minecraft:diamond","weight":5,"functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":1,"max":4}}]},{"type":"minecraft:empty","weight":3}]}]}"#;
    let table=convert_table(&parse_json(fixture).unwrap(),&resolver,&HashMap::new()).unwrap();
    let mut bytes=Vec::new();
    for seed in 0..16384{
        let out=table.roll(&LootContext::new(seed),&r,&|_|None);
        bytes.extend((out.len()as u32).to_le_bytes());
        for s in out{bytes.extend(s.item.0.to_le_bytes());bytes.push(s.count);bytes.extend(s.durability.unwrap_or(0).to_le_bytes());assert!(s.enchants.is_empty());}
    }
    let hash=crate::updater::sha256_hex(&bytes);
    assert_eq!(bytes.len(),214306);
    assert_eq!(hash,"70ef9ca10802e2ddbb416d805e070d6a721d962b34d64f5db90232ce05a5fec5");
    println!("TYPED_LOOT_LEGACY_WITNESS seeds=16384 bytes={} sha={hash}",bytes.len());
}
#[cfg(all(test,feature="qa-typed-loot-damage"))]
#[test]
fn typed_loot_damage_real_roll_native_chest_and_refusals(){
    use crate::{item::{ITEM_DIAMOND_HOE,ITEM_DIAMOND},math::IVec3,world::World,storage::ChestState};
    let r=ItemRegistry::new();let mut resolver=IdResolver::new();
    resolver.by_vanilla_id.insert("diamond_hoe".into(),"enxada de diamante");
    resolver.by_vanilla_id.insert("diamond".into(),"diamante");
    let f=|provider:&str,add:&str|format!(r#"{{"pools":[{{"rolls":2,"entries":[{{"type":"minecraft:item","name":"minecraft:diamond_hoe","functions":[{{"function":"minecraft:set_damage","add":{add},"damage":{provider}}}]}}]}}]}}"#);
    let convert=|s:&str|convert_table(&parse_json(s.as_bytes()).unwrap(),&resolver,&HashMap::new());
    let t=convert(&f(r#"{"type":"minecraft:uniform","min":0.8,"max":1}"#,"false")).unwrap();
    let max=r.get(ITEM_DIAMOND_HOE).unwrap().max_durability().unwrap();
    assert_eq!(max,1561);
    let min=RemainingRange::remaining(max,0.8);
    let mut values=std::collections::BTreeSet::new();
    for seed in 0..65536{
        let out=t.roll(&LootContext::new(seed),&r,&|_|None);
        assert_eq!(out.len(),2);for s in out{
            assert_eq!((s.item,s.count),(ITEM_DIAMOND_HOE,1));let rem=s.durability.unwrap();assert!((min..=max).contains(&rem));
            assert!(crate::item::persistable_stack(s,&r));values.insert(rem);
        }
    }
    assert_eq!(min,1249);assert_eq!(values.len(),313);
    for (value,remaining) in [(0.8,1249u16),(1.,1561),(0.5,781)]{
        let t=convert(&f(&value.to_string(),"false")).unwrap();assert!(t.roll(&LootContext::new(7),&r,&|_|None).iter().all(|s|s.durability==Some(remaining)));
    }
    for bad in [f("0","false"),f("0.000000001","false"),f("1.1","false"),f("0.8","true"),f("0.8","2"),f(r#"{"type":"minecraft:uniform","min":0.9,"max":0.8}"#,"false"),f(r#"{"type":"minecraft:uniform","min":0.8,"min":0.9,"max":1}"#,"false"),f("0.8","false").replace("minecraft:set_damage","custom:set_damage"),f("0.8","false").replace(r#""damage":0.8}"#,r#""damage":0.8},{"function":"minecraft:furnace_smelt"}"#)]{
        assert!(convert(&bad).is_err(),"unsupported damage admitted");
    }
    let nd=f("0.8","false").replace("diamond_hoe","diamond");
    let nd=convert(&nd).unwrap().roll(&LootContext::new(1),&r,&|_|None);
    assert_eq!(nd,vec![ItemStack::new(&r,ITEM_DIAMOND,2)]);
    let a=t.roll(&LootContext::new(77),&r,&|_|None);assert_ne!(a[0].durability,a[1].durability);
    let p=IVec3::new(3,150,9);let mut w=World::new(7);w.set_block_quiet(p,crate::block::CHEST);
    let mut chest=ChestState::new();for &s in &a{chest.add(s,&r);}
    let chests=HashMap::from([(p,chest)]);
    let (fu,bt,en,an)=(Default::default(),Default::default(),Default::default(),Default::default());
    let e=crate::save::SaveExtras{furnaces:&fu,chests:&chests,button_timers:&bt,enchanting:&en,anvils:&an,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=crate::save::game_to_bytes_extras(&w,None,&e);
    let loaded=crate::save::game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.chests[&p].slots.iter().flatten().copied().collect::<Vec<_>>(),a);
    println!("TYPED_LOOT_DAMAGE_OK seeds=65536 max={max} min={min} distinct_wear={} native_chest_reopen=1 strict_refusals=9",values.len());
}


#[cfg(all(test,feature="qa-typed-loot-potion"))]
#[test]
fn typed_loot_potion_strong_regeneration_native_content(){
    use crate::alchemy::{EffectKind,PotionKind,PotionVariant,PotionSpec};
    let spec=PotionSpec{kind:PotionKind::Effect(EffectKind::Regeneration),variant:PotionVariant::Strong,splash:false};
    let r=ItemRegistry::new();let resolver=IdResolver::new();
    let fixture=r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:potion","functions":[{"function":"minecraft:set_count","count":3},{"function":"minecraft:set_potion","id":"minecraft:strong_regeneration"}]}]}]}"#;
    let convert=|s:&str|convert_table(&parse_json(s.as_bytes()).unwrap(),&resolver,&HashMap::new());
    let table=convert(fixture).unwrap();
    for seed in 0..64{
        let out=table.roll(&LootContext::new(seed),&r,&|_|None);
        assert_eq!(out,vec![ItemStack::new(&r,spec.item_id(),1);3]);
        for s in out{assert_eq!(crate::alchemy::potion_spec(s.item),Some(spec));assert!(crate::item::persistable_stack(s,&r));}
    }
    assert_eq!(spec.effect(),Some((EffectKind::Regeneration,1,22.5)));
    for bad in [fixture.replace("minecraft:strong_regeneration","minecraft:healing"),fixture.replace("minecraft:strong_regeneration","custom:strong_regeneration"),fixture.replace("minecraft:set_potion","custom:set_potion"),fixture.replace(r#""id":"minecraft:strong_regeneration""#,r#""id":"minecraft:strong_regeneration","id":"minecraft:strong_regeneration""#),fixture.replace(r#""id":"minecraft:strong_regeneration""#,r#""id":"minecraft:strong_regeneration","conditions":[]"#),fixture.replace(r#""id":"minecraft:strong_regeneration"}"#,r#""id":"minecraft:strong_regeneration"},{"function":"minecraft:set_potion","id":"minecraft:strong_regeneration"}"#)]{assert!(convert(&bad).is_err());}
    println!("TYPED_LOOT_POTION_OK seeds=64 drinkable=1 ticks=450 level=2 quantity=3 strict_refusals=6");
}


#[cfg(all(test,feature="qa-typed-loot-swift-book"))]
#[test]
fn typed_loot_swift_book_exact_native_levels_anvil_and_refusals(){
    use crate::{enchant::{Enchantment,anvil_preview},item::{ITEM_ENCHANTED_BOOK,ITEM_IRON_LEGGINGS,ITEM_IRON_BOOTS}};
    let r=ItemRegistry::new();let resolver=IdResolver::new();
    let fixture=r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:book","functions":[{"function":"minecraft:enchant_randomly","options":"minecraft:swift_sneak"}]}]}]}"#;
    let convert=|s:&str|convert_table(&parse_json(s.as_bytes()).unwrap(),&resolver,&HashMap::new());let table=convert(fixture).unwrap();
    let mut levels=[0usize;3];
    for seed in 0..65536{
        let out=table.roll(&LootContext::new(seed),&r,&|_|None);let [book]=out.as_slice()else{panic!()};
        assert_eq!((book.item,book.count,book.durability),(ITEM_ENCHANTED_BOOK,1,None));assert_eq!(book.enchants.iter().count(),1);
        let level=book.enchants.level(Enchantment::PassoVelado);levels[(level-1)as usize]+=1;
        assert!(crate::item::persistable_stack(*book,&r));
        let leggings=anvil_preview(ItemStack::new(&r,ITEM_IRON_LEGGINGS,1),Some(*book),"",&r).unwrap();
        assert_eq!(leggings.output.enchants,book.enchants);assert_eq!(leggings.level_cost,u32::from(level)*4);
        assert!(anvil_preview(ItemStack::new(&r,ITEM_IRON_BOOTS,1),Some(*book),"",&r).is_none());
    }
    for n in levels{assert!((21100..=22500).contains(&n),"{levels:?}");}
    for bad in [fixture.replace("minecraft:swift_sneak","#minecraft:on_random_loot"),fixture.replace("minecraft:swift_sneak","minecraft:unbreaking"),fixture.replace("minecraft:swift_sneak","custom:swift_sneak"),fixture.replace("minecraft:enchant_randomly","custom:enchant_randomly"),fixture.replace(r#""options":"minecraft:swift_sneak""#,r#""options":"minecraft:swift_sneak","options":"minecraft:swift_sneak""#),fixture.replace(r#""options":"minecraft:swift_sneak"}"#,r#""options":"minecraft:swift_sneak"},{"function":"minecraft:set_count","count":2}"#),fixture.replace(r#""name":"minecraft:book""#,r#""name":"minecraft:book","weight":-1"#),fixture.replace(r#""name":"minecraft:book""#,r#""name":"minecraft:book","conditions":[{}]"#)]{assert!(convert(&bad).is_err());}
    println!("TYPED_LOOT_SWIFT_BOOK_OK seeds=65536 levels={levels:?} real_anvil_legs=1 boots_refused=1 unsupported=8");
}

#[cfg(all(test,not(feature="qa-typed-loot-swift-book")))]
#[test]
fn typed_loot_swift_book_feature_off_refused(){
    let fixture=br#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:book","functions":[{"function":"minecraft:enchant_randomly","options":"minecraft:swift_sneak"}]}]}]}"#;
    assert!(convert_table(&parse_json(fixture).unwrap(),&IdResolver::new(),&HashMap::new()).is_err());
}
