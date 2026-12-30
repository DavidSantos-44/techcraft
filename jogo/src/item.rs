//! Itens e inventário: registro orientado a dados, pilhas com limite e
//! lógica pura de mover/pegar/largar (sem janela — a UI é só uma casca).
//!
//! Um item é um `ItemId` (u16); o que ele é (limite da pilha, bloco que
//! coloca, ferramenta, comida, cor/tile para o HUD) mora na tabela
//! `ItemRegistry`. Item de bloco antigo usa o mesmo número do bloco;
//! materiais, ferramentas e comida ficam em faixas próprias. IDs são
//! estáveis: fazem parte do save, só acrescentar.
//!
//! Correção de colisão (2026-12-12): os blocos de encantamento/preparo
//! nasceram com IDs de bloco 108..115, mas a faixa de materiais 100..
//! já tinha dono (108 barra de ferro, 109 barra de cobre, 110 barra
//! de ouro, 113 trigo, 114 sementes, 115 muda). Os itens desses blocos
//! foram para a faixa 400..; os materiais — mais antigos — ficaram.
//! Save antigo (v8 ou menos) com 108..115 carrega como o material:
//! é a resolução documentada da ambiguidade em `save.rs`.

use crate::block::{
    BREWING_STAND, COMPOSTER, DIRT_PATH, GRINDSTONE, LECTERN,
    BlockId, ToolKind, ANVIL, BED_FOOT, BOOKSHELF, BUTTON_OFF, CHEST, COAL_ORE, COBBLESTONE,
    COPPER_ORE, CRAFTING_TABLE, DEEPSLATE, DIAMOND_ORE, DIRT, DOOR_LOWER_CLOSED,
    ENCHANTING_TABLE, FURNACE, GLASS, GOLD_ORE, GRASS, GRAVEL, IRON_BLOCK, IRON_ORE, LAPIS_ORE,
    CRIMSON_LEAVES, CRIMSON_STEM, GLOWSTONE, INFERNAL_FUNGUS, LEAVES, LEVER_OFF, LOG, MAGMA,
    NETHERRACK, OBSIDIAN, PISTON, PLANKS, QUARTZ_BLOCK, QUARTZ_ORE, REDSTONE_LAMP_OFF,
    REDSTONE_ORE, REDSTONE_TORCH_ON, REDSTONE_WIRE, SAND, SAPLING, SMOOTH_STONE, SOUL_SAND,
    STONE, STONE_SLAB_BOTTOM, STONE_STAIRS, SUGAR_CANE, TORCH, WOOD_SLAB_BOTTOM, WOOD_STAIRS,
    WOOL, BATTERY, CABLE, COMPRESSOR, CONDUIT, CRUSHER, ELECTRIC_FURNACE, GENERATOR,
    CRAFTING_CPU, STORAGE_CONTROLLER, STORAGE_DRIVE, STORAGE_INTERFACE, STORAGE_TERMINAL,
};
use crate::enchant::{EnchantSet, Enchantment};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub u16);

impl ItemId {
    pub const NONE: Self = Self(0);
    pub fn is_none(self) -> bool {
        self == Self::NONE
    }
}

// Itens de bloco (mesmo número do bloco).
#[cfg(feature="qa-vine-native")]
pub const ITEM_VINE:ItemId=ItemId(3641);
#[cfg(feature="qa-lily-pad")]
pub const ITEM_LILY_PAD:ItemId=ItemId(crate::block::LILY_PAD.0);
pub const ITEM_GRASS: ItemId = ItemId(GRASS.0);
pub const ITEM_DIRT: ItemId = ItemId(DIRT.0);
pub const ITEM_STONE: ItemId = ItemId(STONE.0);
pub const ITEM_SAND: ItemId = ItemId(SAND.0);
pub const ITEM_LOG: ItemId = ItemId(LOG.0);
pub const ITEM_LEAVES: ItemId = ItemId(LEAVES.0);
pub const ITEM_PLANKS: ItemId = ItemId(PLANKS.0);
pub const ITEM_GLASS: ItemId = ItemId(GLASS.0);
pub const ITEM_COBBLESTONE: ItemId = ItemId(COBBLESTONE.0);
pub const ITEM_DEEPSLATE: ItemId = ItemId(DEEPSLATE.0);
pub const ITEM_GRAVEL: ItemId = ItemId(GRAVEL.0);
pub const ITEM_TORCH: ItemId = ItemId(TORCH.0);
pub const ITEM_CRAFTING_TABLE: ItemId = ItemId(CRAFTING_TABLE.0);
pub const ITEM_FURNACE: ItemId = ItemId(FURNACE.0);
pub const ITEM_SMOOTH_STONE: ItemId = ItemId(SMOOTH_STONE.0);
pub const ITEM_CHEST: ItemId = ItemId(CHEST.0);
pub const ITEM_WOOL: ItemId = ItemId(WOOL.0);
/// Cama/porta/laje/escada: o item usa o ID da variante canônica do bloco;
/// a colocação escolhe direção/metade na casca (ver `building.rs`).
pub const ITEM_BED: ItemId = ItemId(BED_FOOT.0);
pub const ITEM_WOODEN_DOOR: ItemId = ItemId(DOOR_LOWER_CLOSED.0);
pub const ITEM_WOOD_SLAB: ItemId = ItemId(WOOD_SLAB_BOTTOM.0);
pub const ITEM_STONE_SLAB: ItemId = ItemId(STONE_SLAB_BOTTOM.0);
pub const ITEM_WOOD_STAIRS: ItemId = ItemId(WOOD_STAIRS.0);
pub const ITEM_STONE_STAIRS: ItemId = ItemId(STONE_STAIRS.0);

// Materiais (drops de minério e crafting).
pub const ITEM_STICK: ItemId = ItemId(100);
pub const ITEM_COAL: ItemId = ItemId(101);
pub const ITEM_RAW_COPPER: ItemId = ItemId(102);
pub const ITEM_RAW_IRON: ItemId = ItemId(103);
pub const ITEM_RAW_GOLD: ItemId = ItemId(104);
pub const ITEM_LAPIS: ItemId = ItemId(105);
pub const ITEM_REDSTONE: ItemId = ItemId(106);
pub const ITEM_DIAMOND: ItemId = ItemId(107);
pub const ITEM_IRON_INGOT: ItemId = ItemId(108);
pub const ITEM_COPPER_INGOT: ItemId = ItemId(109);
pub const ITEM_GOLD_INGOT: ItemId = ItemId(110);
pub const ITEM_FLINT: ItemId = ItemId(111);
pub const ITEM_CHARCOAL: ItemId = ItemId(112);
pub const ITEM_WHEAT: ItemId = ItemId(113);
pub const ITEM_SEEDS: ItemId = ItemId(114);
/// Muda: item próprio que coloca o bloco de muda (IDs diferentes).
pub const ITEM_SAPLING: ItemId = ItemId(115);
pub const ITEM_REDSTONE_TORCH: ItemId = ItemId(116);
pub const ITEM_LEVER: ItemId = ItemId(117);
pub const ITEM_STONE_BUTTON: ItemId = ItemId(118);
pub const ITEM_REDSTONE_LAMP: ItemId = ItemId(119);
pub const ITEM_PISTON: ItemId = ItemId(120);
// Encantamento/preparo: cadeia do livro, balde e blocos novos.
pub const ITEM_PAPER: ItemId = ItemId(121);
pub const ITEM_BOOK: ItemId = ItemId(122);
// 666–679 ficam reservados para as variantes experimentais de poções.
pub const ITEM_ENCHANTED_BOOK: ItemId = ItemId(680);
pub const ITEM_SALMON: ItemId = ItemId(681);
pub const ITEM_COOKED_SALMON: ItemId = ItemId(682);
pub const ITEM_TROPICAL_FISH: ItemId = ItemId(683);
pub const ITEM_HONEYCOMB:ItemId=ItemId(722);
pub const ITEM_HONEY_BOTTLE:ItemId=ItemId(723);
pub const ITEM_BEE_NEST:ItemId=ItemId(724);
pub const ITEM_BEEHIVE:ItemId=ItemId(725);
pub const ITEM_HONEYCOMB_BLOCK:ItemId=ItemId(726);
pub const ITEM_HONEY_BLOCK:ItemId=ItemId(727);
pub const ITEM_CHAIN:ItemId=ItemId(742);
pub const ITEM_STRIPPED_OAK_LOG:ItemId=ItemId(765);
pub const ITEM_OAK_HANGING_SIGN:ItemId=ItemId(crate::hanging_sign::ITEM);
pub const ITEM_ITEM_FRAME: ItemId = ItemId(684);
pub const ITEM_INK_SAC: ItemId = ItemId(685);
pub const ITEM_GLOW_INK_SAC: ItemId = ItemId(686);
pub const ITEM_GLOW_ITEM_FRAME: ItemId=ItemId(687);
pub const ITEM_ARMOR_STAND:ItemId=ItemId(771);
pub const ITEM_OAK_SIGN:ItemId=ItemId(688);
pub const ITEM_OBSERVER:ItemId=ItemId(740);
pub const ITEM_PAINTING:ItemId=ItemId(741);
pub const ITEM_FLOWER_POT:ItemId=ItemId(772);
pub const ITEM_BRICK:ItemId=ItemId(773);
pub const ITEM_CLAY_BALL:ItemId=ItemId(774);
pub const ITEM_CLAY:ItemId=ItemId(775);
pub const ITEM_DROPPER:ItemId=ItemId(766);
pub const ITEM_DISPENSER:ItemId=ItemId(767);
pub const ITEM_BARREL:ItemId=ItemId(776);
pub const ITEM_NOTE_BLOCK:ItemId=ItemId(788);
pub const ITEM_LEATHER: ItemId = ItemId(123);
pub const ITEM_SUGAR: ItemId = ItemId(124);
pub const ITEM_BUCKET: ItemId = ItemId(125);
pub const ITEM_WATER_BUCKET: ItemId = ItemId(126);
pub const ITEM_LAVA_BUCKET: ItemId = ItemId(127);
/// Itens dos blocos de encantamento/preparo: ID próprio na faixa 400..
/// (o número do bloco colidia com material — ver o topo do módulo).
/// O `places` de cada um aponta para o bloco certo no registro.
pub const ITEM_BOOKSHELF: ItemId = ItemId(400);
pub const ITEM_ENCHANTING_TABLE: ItemId = ItemId(401);
pub const ITEM_ANVIL: ItemId = ItemId(402);
pub const ITEM_OBSIDIAN: ItemId = ItemId(403);
pub const ITEM_SUGAR_CANE: ItemId = ItemId(404);
pub const ITEM_IRON_BLOCK: ItemId = ItemId(405);
// Itens de bloco de minério (o Toque Suave dropa o bloco em si).
pub const ITEM_COAL_ORE: ItemId = ItemId(COAL_ORE.0);
pub const ITEM_COPPER_ORE: ItemId = ItemId(COPPER_ORE.0);
pub const ITEM_IRON_ORE: ItemId = ItemId(IRON_ORE.0);
pub const ITEM_GOLD_ORE: ItemId = ItemId(GOLD_ORE.0);
pub const ITEM_LAPIS_ORE: ItemId = ItemId(LAPIS_ORE.0);
pub const ITEM_REDSTONE_ORE: ItemId = ItemId(REDSTONE_ORE.0);
pub const ITEM_DIAMOND_ORE: ItemId = ItemId(DIAMOND_ORE.0);
// Dimensão infernal: itens de bloco (mesmo número) + materiais em 150+.
pub const ITEM_NETHERRACK: ItemId = ItemId(NETHERRACK.0);
pub const ITEM_QUARTZ_ORE: ItemId = ItemId(QUARTZ_ORE.0);
pub const ITEM_GLOWSTONE: ItemId = ItemId(GLOWSTONE.0);
pub const ITEM_SOUL_SAND: ItemId = ItemId(SOUL_SAND.0);
pub const ITEM_MAGMA: ItemId = ItemId(MAGMA.0);
pub const ITEM_CRIMSON_STEM: ItemId = ItemId(CRIMSON_STEM.0);
pub const ITEM_CRIMSON_LEAVES: ItemId = ItemId(CRIMSON_LEAVES.0);
pub const ITEM_INFERNAL_FUNGUS: ItemId = ItemId(INFERNAL_FUNGUS.0);
pub const ITEM_QUARTZ_BLOCK: ItemId = ItemId(QUARTZ_BLOCK.0);
pub const ITEM_QUARTZ: ItemId = ItemId(150);
pub const ITEM_GLOWSTONE_DUST: ItemId = ItemId(151);
pub const ITEM_FLINT_AND_STEEL: ItemId = ItemId(152);
pub const ITEM_GOLD_NUGGET: ItemId = ItemId(153);

// Tech unificada: materiais base (160+) e itens colocáveis (170+).
// O item da máquina/cabo/conduíte usa ID próprio (não o do bloco)
// porque a faixa 150+ já tinha materiais quando a tech entrou.
pub const ITEM_IRON_DUST: ItemId = ItemId(160);
pub const ITEM_COPPER_DUST: ItemId = ItemId(161);
pub const ITEM_GOLD_DUST: ItemId = ItemId(162);
pub const ITEM_IRON_PLATE: ItemId = ItemId(163);
pub const ITEM_COPPER_PLATE: ItemId = ItemId(164);
pub const ITEM_GOLD_PLATE: ItemId = ItemId(165);
pub const ITEM_COPPER_WIRE: ItemId = ItemId(166);
pub const ITEM_BASIC_CIRCUIT: ItemId = ItemId(167);
pub const ITEM_GENERATOR: ItemId = ItemId(170);
pub const ITEM_BATTERY: ItemId = ItemId(171);
pub const ITEM_CRUSHER: ItemId = ItemId(172);
pub const ITEM_ELECTRIC_FURNACE: ItemId = ItemId(173);
pub const ITEM_COMPRESSOR: ItemId = ItemId(174);
pub const ITEM_CABLE_LV: ItemId = ItemId(175);
pub const ITEM_CABLE_MV: ItemId = ItemId(176);
pub const ITEM_CABLE_HV: ItemId = ItemId(177);
pub const ITEM_CONDUIT_BASIC: ItemId = ItemId(178);
pub const ITEM_CONDUIT_ADVANCED: ItemId = ItemId(179);
pub const ITEM_CONDUIT_ELITE: ItemId = ItemId(180);
/// Variantes de média voltagem: colocam o mesmo bloco, mas o estado
/// nasce no tier médio (ver `tech::placed_tier_for_item`).
pub const ITEM_GENERATOR_MV: ItemId = ItemId(181);
pub const ITEM_BATTERY_MV: ItemId = ItemId(182);
pub const ITEM_CRUSHER_MV: ItemId = ItemId(183);
pub const ITEM_ELECTRIC_FURNACE_MV: ItemId = ItemId(184);
pub const ITEM_COMPRESSOR_MV: ItemId = ItemId(185);
/// Armazenamento digital unificado: blocos colocáveis e células.
pub const ITEM_STORAGE_CONTROLLER: ItemId = ItemId(186);
pub const ITEM_STORAGE_DRIVE: ItemId = ItemId(187);
pub const ITEM_STORAGE_TERMINAL: ItemId = ItemId(188);
pub const ITEM_STORAGE_INTERFACE: ItemId = ItemId(189);
pub const ITEM_CRAFTING_CPU: ItemId = ItemId(190);
pub const ITEM_STORAGE_CELL_1K: ItemId = ItemId(191);
pub const ITEM_STORAGE_CELL_4K: ItemId = ItemId(192);
pub const ITEM_STORAGE_CELL_16K: ItemId = ItemId(193);
pub const ITEM_STORAGE_CONTROLLER_MV: ItemId = ItemId(194);
/// Cinética própria: itens colocáveis (410+, faixa livre).
pub const ITEM_SHAFT: ItemId = ItemId(410);
pub const ITEM_GEAR: ItemId = ItemId(411);
pub const ITEM_LARGE_GEAR: ItemId = ItemId(412);
pub const ITEM_GEARBOX: ItemId = ItemId(413);
pub const ITEM_WATERWHEEL: ItemId = ItemId(414);
pub const ITEM_HAND_CRANK: ItemId = ItemId(415);
pub const ITEM_ELECTRIC_MOTOR: ItemId = ItemId(416);
pub const ITEM_MILLSTONE: ItemId = ItemId(417);
pub const ITEM_PRESS: ItemId = ItemId(418);
pub const ITEM_MIXER: ItemId = ItemId(419);
pub const ITEM_SAW: ItemId = ItemId(420);
pub const ITEM_BELT: ItemId = ItemId(421);
pub const ITEM_HOPPER: ItemId = ItemId(422);
// Vila/aldeões (423..): moeda, estações de trabalho, comida especial e
// caminho. Faixa separada dos blocos 180..184, como a cinética.
pub const ITEM_EMERALD: ItemId = ItemId(423);
pub const ITEM_COMPOSTER: ItemId = ItemId(424);
pub const ITEM_GRINDSTONE: ItemId = ItemId(425);
pub const ITEM_LECTERN: ItemId = ItemId(426);
pub const ITEM_BREWING_STAND: ItemId = ItemId(427);
pub const ITEM_GOLDEN_APPLE: ItemId = ItemId(428);
pub const ITEM_ENCHANTED_GOLDEN_APPLE: ItemId = ItemId(797);
pub const ITEM_DIRT_PATH: ItemId = ItemId(429);
// Dimensão final/progressão (430+): pérola/vara/pó/olho/fruta/ovo e
// itens dos blocos novos em 440+ (places explícito, sem colisão).
pub const ITEM_ENDER_PEARL: ItemId = ItemId(430);
pub const ITEM_BLAZE_ROD: ItemId = ItemId(431);
pub const ITEM_BLAZE_POWDER: ItemId = ItemId(432);
pub const ITEM_EYE_OF_ENDER: ItemId = ItemId(433);
pub const ITEM_CHORUS_FRUIT: ItemId = ItemId(434);
pub const ITEM_DRAGON_EGG: ItemId = ItemId(435);
pub const ITEM_STONE_BRICKS: ItemId = ItemId(440);
pub const ITEM_VOID_STONE: ItemId = ItemId(441);
pub const ITEM_INFERNAL_BRICKS: ItemId = ItemId(442);
pub const ITEM_CHORUS_STEM: ItemId = ItemId(443);
pub const ITEM_END_CRYSTAL: ItemId = ItemId(444);
pub const ITEM_FINAL_FRAME: ItemId = ItemId(445);
pub const ITEM_BLAZE_SPAWNER: ItemId = ItemId(446);
// Biomas/clima/estruturas (447+): itens dos blocos 196..216 com
// `places` explícito (faixa separada, sem colisão com bloco/material).
pub const ITEM_SNOW_BLOCK: ItemId = ItemId(447);
pub const ITEM_SNOWBALL: ItemId = ItemId(448);
pub const ITEM_ICE: ItemId = ItemId(449);
pub const ITEM_CACTUS: ItemId = ItemId(450);
pub const ITEM_DEAD_BUSH: ItemId = ItemId(451);
pub const ITEM_SPRUCE_LOG: ItemId = ItemId(452);
pub const ITEM_SPRUCE_LEAVES: ItemId = ItemId(453);
pub const ITEM_JUNGLE_LOG: ItemId = ItemId(454);
pub const ITEM_JUNGLE_LEAVES: ItemId = ItemId(455);
pub const ITEM_ACACIA_LOG: ItemId = ItemId(456);
pub const ITEM_ACACIA_LEAVES: ItemId = ItemId(457);
pub const ITEM_SANDSTONE: ItemId = ItemId(458);
pub const ITEM_TNT: ItemId = ItemId(459);
pub const ITEM_PRESSURE_PLATE: ItemId = ItemId(460);
pub const ITEM_CAULDRON: ItemId = ItemId(461);
pub const ITEM_MOSSY_COBBLESTONE: ItemId = ItemId(462);
pub const ITEM_SPRUCE_PLANKS: ItemId = ItemId(463);
pub const ITEM_TALL_GRASS: ItemId = ItemId(464);
pub const ITEM_FLOWER: ItemId = ItemId(465);
pub const ITEM_GUNPOWDER: ItemId = ItemId(466);
// Alquimia (467+): garrafas, ingredientes e comidas novas. As poções
// em si moram na faixa 500+ (uma variante por ID, ver alchemy.rs).
pub const ITEM_GLASS_BOTTLE: ItemId = ItemId(467);
pub const ITEM_WATER_BOTTLE: ItemId = ItemId(468);
pub const ITEM_NETHER_WART: ItemId = ItemId(469);
pub const ITEM_SPIDER_EYE: ItemId = ItemId(470);
pub const ITEM_FERMENTED_SPIDER_EYE: ItemId = ItemId(471);
pub const ITEM_GHAST_TEAR: ItemId = ItemId(472);
pub const ITEM_GLISTENING_MELON: ItemId = ItemId(473);
pub const ITEM_GOLDEN_CARROT: ItemId = ItemId(474);
pub const ITEM_CARROT_ON_A_STICK:ItemId=ItemId(770);
pub const ITEM_RABBIT_FOOT: ItemId = ItemId(475);
pub const ITEM_RABBIT_HIDE: ItemId = ItemId(768);
pub const ITEM_CARROT: ItemId = ItemId(476);
pub const ITEM_MELON_SLICE: ItemId = ItemId(477);
pub const ITEM_MELON_SEEDS: ItemId = ItemId(478);
pub const ITEM_MAGMA_CREAM: ItemId = ItemId(479);
pub const ITEM_SLIME_BALL: ItemId = ItemId(794);
pub const ITEM_PUFFERFISH: ItemId = ItemId(480);
pub const ITEM_RAW_RABBIT: ItemId = ItemId(481);
pub const ITEM_COOKED_RABBIT: ItemId = ItemId(482);
pub const ITEM_RABBIT_STEW:ItemId=ItemId(783);
pub const ITEM_PUMPKIN_PIE:ItemId=ItemId(784);
pub const ITEM_POISONOUS_POTATO:ItemId=ItemId(785);
pub const ITEM_COOKIE:ItemId=ItemId(787);
pub const ITEM_SWEET_BERRIES:ItemId=ItemId(791);
pub const ITEM_GLOW_BERRIES:ItemId=ItemId(792);
pub const ITEM_STRING: ItemId = ItemId(483);
pub const ITEM_MELON_BLOCK: ItemId = ItemId(484);
// Chefe wither/farol/voo (485..493; poções começam em 500).
pub const ITEM_WITHER_SKULL: ItemId = ItemId(485);
pub const ITEM_NETHER_STAR: ItemId = ItemId(486);
pub const ITEM_BEACON: ItemId = ItemId(487);
pub const ITEM_ELYTRA: ItemId = ItemId(488);
pub const ITEM_FIREWORK_ROCKET: ItemId = ItemId(489);
pub const ITEM_BONE: ItemId = ItemId(490);
pub const ITEM_GOLD_BLOCK: ItemId = ItemId(491);
pub const ITEM_DIAMOND_BLOCK: ItemId = ItemId(492);
pub const ITEM_EMERALD_BLOCK: ItemId = ItemId(493);
pub const ITEM_REDSTONE_BLOCK:ItemId=ItemId(970);
// Cavernas especiais (971..=990): geodo/lush/dripstone. Brotos e
// ametista brotante não têm item no Java (só o aglomerado).
pub const ITEM_AMETHYST_SHARD:ItemId=ItemId(971);
pub const ITEM_SPYGLASS:ItemId=ItemId(972);
pub const ITEM_SMOOTH_BASALT:ItemId=ItemId(973);
pub const ITEM_CALCITE:ItemId=ItemId(974);
pub const ITEM_AMETHYST_BLOCK:ItemId=ItemId(975);
pub const ITEM_TINTED_GLASS:ItemId=ItemId(976);
pub const ITEM_DRIPSTONE_BLOCK:ItemId=ItemId(977);
pub const ITEM_POINTED_DRIPSTONE:ItemId=ItemId(978);
pub const ITEM_MOSS_BLOCK:ItemId=ItemId(979);
pub const ITEM_MOSS_CARPET:ItemId=ItemId(980);
pub const ITEM_ROOTED_DIRT:ItemId=ItemId(981);
pub const ITEM_HANGING_ROOTS:ItemId=ItemId(982);
pub const ITEM_AZALEA:ItemId=ItemId(983);
pub const ITEM_FLOWERING_AZALEA:ItemId=ItemId(984);
pub const ITEM_AZALEA_LEAVES:ItemId=ItemId(985);
pub const ITEM_FLOWERING_AZALEA_LEAVES:ItemId=ItemId(986);
pub const ITEM_BIG_DRIPLEAF:ItemId=ItemId(987);
pub const ITEM_SMALL_DRIPLEAF:ItemId=ItemId(988);
pub const ITEM_SPORE_BLOSSOM:ItemId=ItemId(989);
pub const ITEM_AMETHYST_CLUSTER:ItemId=ItemId(990);
// Bastião (1300..=1307): blocos 1300..=1309 em bastiao.rs; a
// lanterna pendurada compartilha o item da em pé e o gerador de
// magma não tem item (como os demais geradores).
pub const ITEM_BLACKSTONE:ItemId=ItemId(1300);
pub const ITEM_POLISHED_BLACKSTONE:ItemId=ItemId(1301);
pub const ITEM_POLISHED_BLACKSTONE_BRICKS:ItemId=ItemId(1302);
pub const ITEM_CRACKED_POLISHED_BLACKSTONE_BRICKS:ItemId=ItemId(1303);
pub const ITEM_CHISELED_POLISHED_BLACKSTONE:ItemId=ItemId(1304);
pub const ITEM_BASALT:ItemId=ItemId(1305);
pub const ITEM_GILDED_BLACKSTONE:ItemId=ItemId(1306);
pub const ITEM_SOUL_LANTERN:ItemId=ItemId(1307);
// Monumento oceânico: itens a partir de 1400 (outra frente usa 1300).
pub const ITEM_PRISMARINE:ItemId=ItemId(1400);
pub const ITEM_PRISMARINE_BRICKS:ItemId=ItemId(1401);
pub const ITEM_DARK_PRISMARINE:ItemId=ItemId(1402);
pub const ITEM_SEA_LANTERN:ItemId=ItemId(1403);
pub const ITEM_SPONGE:ItemId=ItemId(1404);
pub const ITEM_WET_SPONGE:ItemId=ItemId(1405);
pub const ITEM_PRISMARINE_SHARD:ItemId=ItemId(1406);
pub const ITEM_PRISMARINE_CRYSTALS:ItemId=ItemId(1407);
// Mansão da floresta: itens a partir de 1500.
pub const ITEM_DARK_OAK_PLANKS:ItemId=ItemId(1500);
pub const ITEM_DARK_OAK_STAIRS:ItemId=ItemId(1501);
pub const ITEM_DARK_OAK_SLAB:ItemId=ItemId(1502);
/// Totem da imortalidade: drop garantido do evocador; na mão
/// (principal ou secundária) salva da morte uma vez.
pub const ITEM_TOTEM:ItemId=ItemId(1503);
// Estruturas menores: itens a partir de 1600 (1500s mansão).
// Tábuas têm item próprio aqui (1604) e na mansão (1500): cada
// frente registrou o seu bloco/item, sem renumerar nenhum.
pub const ITEM_IRON_BARS:ItemId=ItemId(1600);
pub const ITEM_CRYING_OBSIDIAN:ItemId=ItemId(1601);
pub const ITEM_MOSSY_STONE_BRICKS:ItemId=ItemId(1602);
pub const ITEM_CHISELED_STONE_BRICKS:ItemId=ItemId(1603);
pub const ITEM_DARK_OAK_PLANKS_MINOR:ItemId=ItemId(1604); // ID legado; não emitir em conteúdo novo.

/// A madeira da mansão e a do posto são a mesma espécie vanilla.
/// Mantemos o ID legado em saves, sem expor uma segunda espécie.
pub(crate) const fn canonical_item_id(id: ItemId) -> ItemId {
    #[cfg(feature="qa-camaras")]
    if id.0 == crate::camara_desafio::HASTE.0 { return ITEM_BREEZE_ROD; }
    if id.0 == ITEM_DARK_OAK_PLANKS_MINOR.0 { ITEM_DARK_OAK_PLANKS } else { id }
}
pub const ITEM_OMINOUS_BANNER:ItemId=ItemId(1605);
pub const ITEM_CROSSBOW:ItemId=ItemId(1606);
pub const ITEM_HEART_OF_THE_SEA:ItemId=ItemId(1607);
// Mobs novos + jardim pálido: itens a partir de 1700 (1600s
// estruturas menores). Blocos em mobs_novos.rs, mesma faixa.
pub const ITEM_PALE_OAK_LOG:ItemId=ItemId(1700);
pub const ITEM_PALE_OAK_LEAVES:ItemId=ItemId(1701);
pub const ITEM_PALE_OAK_PLANKS:ItemId=ItemId(1702);
pub const ITEM_PALE_MOSS_BLOCK:ItemId=ItemId(1703);
pub const ITEM_CREAKING_HEART:ItemId=ItemId(1704);
pub const ITEM_SNIFFER_EGG:ItemId=ItemId(1705);
pub const ITEM_TORCHFLOWER_SEEDS:ItemId=ItemId(1706);
pub const ITEM_TORCHFLOWER:ItemId=ItemId(1707);
pub const ITEM_PITCHER_POD:ItemId=ItemId(1708);
pub const ITEM_PITCHER_PLANT:ItemId=ItemId(1709);
// Estruturas restantes (1800s): blocos colocáveis + mapa/concha.
pub const ITEM_CHISELED_SANDSTONE:ItemId=ItemId(1800);
pub const ITEM_CUT_SANDSTONE:ItemId=ItemId(1801);
pub const ITEM_SMOOTH_SANDSTONE:ItemId=ItemId(1802);
pub const ITEM_PACKED_ICE:ItemId=ItemId(1803);
pub const ITEM_RED_CARPET:ItemId=ItemId(1804);
pub const ITEM_BONE_BLOCK:ItemId=ItemId(1805);
pub const ITEM_CRACKED_STONE_BRICKS:ItemId=ItemId(1806);
pub const ITEM_ORANGE_TERRACOTTA:ItemId=ItemId(1807);
pub const ITEM_BLUE_TERRACOTTA:ItemId=ItemId(1808);
pub const ITEM_TREASURE_MAP:ItemId=ItemId(1809);
pub const ITEM_NAUTILUS_SHELL:ItemId=ItemId(1810);
// Arqueologia (1900s): 23 fragmentos de cerâmica (1900..=1922, na
// ordem de arqueologia::SHERDS), vaso decorado e blocos das ruínas
// de trilha, ensopado suspeito, disco Relic, moldes de enfeite de
// armadura, vela e trela (saque comum das ruínas).
pub const ITEM_SHERD_FIRST:ItemId=ItemId(1900);
pub const ITEM_DECORATED_POT:ItemId=ItemId(1923);
pub const ITEM_MUD_BRICKS:ItemId=ItemId(1924);
pub const ITEM_PACKED_MUD:ItemId=ItemId(1925);
pub const ITEM_TERRACOTTA:ItemId=ItemId(1926);
pub const ITEM_COARSE_DIRT:ItemId=ItemId(1927);
pub const ITEM_MUD:ItemId=ItemId(1928);
pub const ITEM_SUSPICIOUS_STEW:ItemId=ItemId(1929);
pub const ITEM_RELIC_DISC:ItemId=ItemId(1930);
pub const ITEM_TRIM_WAYFINDER:ItemId=ItemId(1931);
pub const ITEM_TRIM_RAISER:ItemId=ItemId(1932);
pub const ITEM_TRIM_SHAPER:ItemId=ItemId(1933);
pub const ITEM_TRIM_HOST:ItemId=ItemId(1934);
pub const ITEM_CANDLE:ItemId=ItemId(1935);
pub const ITEM_LEAD:ItemId=ItemId(1936);
// Mobs restantes (allay/axolote/cabra): itens 2000..=2001,
// depois da arqueologia (1900..=1936). Nenhum bloco novo: o allay não
// tem item próprio e a lula brilhante já existia (686).
pub const ITEM_GOAT_HORN:ItemId=ItemId(2000);
pub const ITEM_AXOLOTL_BUCKET:ItemId=ItemId(2001);
// Ferraria/enfeites (2100s, faixa reservada da frente): mesa de
// ferraria, cadeia da netherita, moldes de enfeite que faltavam
// (ala/arvoreta/modelador/hospedeiro já são 1931..=1934) e os
// conjuntos de armadura que faltavam (couro/ouro/diamante/
// netherita; ferro já existia) + ferramentas de netherita.
pub const ITEM_SMITHING_TABLE:ItemId=ItemId(2100);
pub const ITEM_ANCIENT_DEBRIS:ItemId=ItemId(2101);
pub const ITEM_NETHERITE_SCRAP:ItemId=ItemId(2102);
pub const ITEM_NETHERITE_INGOT:ItemId=ItemId(2103);
pub const ITEM_TRIM_NETHERITE_UPGRADE:ItemId=ItemId(2104);
pub const ITEM_TRIM_COAST:ItemId=ItemId(2105);
pub const ITEM_TRIM_DUNE:ItemId=ItemId(2106);
pub const ITEM_TRIM_EYE:ItemId=ItemId(2107);
pub const ITEM_TRIM_SILENCE:ItemId=ItemId(2108);
pub const ITEM_TRIM_TIDE:ItemId=ItemId(2109);
pub const ITEM_TRIM_VEX:ItemId=ItemId(2110);
pub const ITEM_TRIM_WARD:ItemId=ItemId(2111);
pub const ITEM_TRIM_WILD:ItemId=ItemId(2112);
pub const ITEM_TRIM_RIB:ItemId=ItemId(2113);
pub const ITEM_TRIM_SENTRY:ItemId=ItemId(2114);
pub const ITEM_TRIM_SPIRE:ItemId=ItemId(2115);
pub const ITEM_TRIM_FLOW:ItemId=ItemId(2116);
pub const ITEM_TRIM_BOLT:ItemId=ItemId(2117);
pub const ITEM_TRIM_SNOUT:ItemId=ItemId(2118);
pub const ITEM_DIAMOND_HELMET:ItemId=ItemId(2119);
pub const ITEM_DIAMOND_CHESTPLATE:ItemId=ItemId(2120);
pub const ITEM_DIAMOND_LEGGINGS:ItemId=ItemId(2121);
pub const ITEM_DIAMOND_BOOTS:ItemId=ItemId(2122);
pub const ITEM_NETHERITE_HELMET:ItemId=ItemId(2123);
pub const ITEM_NETHERITE_CHESTPLATE:ItemId=ItemId(2124);
pub const ITEM_NETHERITE_LEGGINGS:ItemId=ItemId(2125);
pub const ITEM_NETHERITE_BOOTS:ItemId=ItemId(2126);
pub const ITEM_NETHERITE_PICKAXE:ItemId=ItemId(2127);
pub const ITEM_NETHERITE_AXE:ItemId=ItemId(2128);
pub const ITEM_NETHERITE_SHOVEL:ItemId=ItemId(2129);
pub const ITEM_NETHERITE_SWORD:ItemId=ItemId(2130);
pub const ITEM_NETHERITE_HOE:ItemId=ItemId(2131);
pub const ITEM_LEATHER_HELMET:ItemId=ItemId(2132);
pub const ITEM_LEATHER_CHESTPLATE:ItemId=ItemId(2133);
pub const ITEM_LEATHER_LEGGINGS:ItemId=ItemId(2134);
pub const ITEM_LEATHER_BOOTS:ItemId=ItemId(2135);
pub const ITEM_GOLDEN_HELMET:ItemId=ItemId(2136);
pub const ITEM_GOLDEN_CHESTPLATE:ItemId=ItemId(2137);
pub const ITEM_GOLDEN_LEGGINGS:ItemId=ItemId(2138);
pub const ITEM_GOLDEN_BOOTS:ItemId=ItemId(2139);
pub const ITEM_COPPER_BLOCK:ItemId=ItemId(2140);
pub const ITEM_DEEPSLATE_COBBLED:ItemId=ItemId(2142);
pub const ITEM_BREEZE_ROD:ItemId=ItemId(2143);
// Jardim pálido completo: itens 2300..=2324 (blocos em
// jardim_palido.rs, mesma faixa reservada 2300..=2399).
pub const ITEM_STRIPPED_PALE_OAK_LOG:ItemId=ItemId(2300);
pub const ITEM_PALE_OAK_WOOD:ItemId=ItemId(2301);
pub const ITEM_STRIPPED_PALE_OAK_WOOD:ItemId=ItemId(2302);
pub const ITEM_PALE_OAK_STAIRS:ItemId=ItemId(2303);
pub const ITEM_PALE_OAK_SLAB:ItemId=ItemId(2304);
pub const ITEM_PALE_OAK_FENCE:ItemId=ItemId(2305);
pub const ITEM_PALE_OAK_FENCE_GATE:ItemId=ItemId(2306);
pub const ITEM_PALE_OAK_DOOR:ItemId=ItemId(2307);
pub const ITEM_PALE_OAK_TRAPDOOR:ItemId=ItemId(2308);
pub const ITEM_PALE_OAK_BUTTON:ItemId=ItemId(2309);
pub const ITEM_PALE_OAK_PRESSURE_PLATE:ItemId=ItemId(2310);
pub const ITEM_PALE_OAK_SIGN:ItemId=ItemId(2311);
pub const ITEM_RESIN_CLUMP:ItemId=ItemId(2312);
pub const ITEM_RESIN_BRICK:ItemId=ItemId(2313);
pub const ITEM_RESIN_BRICKS:ItemId=ItemId(2314);
pub const ITEM_RESIN_BRICK_STAIRS:ItemId=ItemId(2315);
pub const ITEM_RESIN_BRICK_SLAB:ItemId=ItemId(2316);
pub const ITEM_RESIN_BRICK_WALL:ItemId=ItemId(2317);
pub const ITEM_RESIN_BLOCK:ItemId=ItemId(2318);
pub const ITEM_PALE_HANGING_MOSS:ItemId=ItemId(2319);
pub const ITEM_PALE_MOSS_CARPET:ItemId=ItemId(2320);
pub const ITEM_CLOSED_EYEBLOSSOM:ItemId=ItemId(2321);
pub const ITEM_OPEN_EYEBLOSSOM:ItemId=ItemId(2322);
pub const ITEM_PALE_OAK_SAPLING:ItemId=ItemId(2323);
// Ensopado suspeito de flor-olho (náusea): item próprio na união
// do merge — o genérico 1929 da vela/corda segue sem efeito e as
// variantes por flor seguem 2227..=2234.
pub const ITEM_EYEBLOSSOM_STEW:ItemId=ItemId(2324);
// Saque das fortalezas (faixa reservada 2400..=2499): conjunto de
// malha (só saque/comércio, sem receita, como no clássico) e a
// espada de ouro dos baús da fortaleza infernal.
pub const ITEM_CHAINMAIL_HELMET:ItemId=ItemId(2400);
pub const ITEM_CHAINMAIL_CHESTPLATE:ItemId=ItemId(2401);
pub const ITEM_CHAINMAIL_LEGGINGS:ItemId=ItemId(2402);
pub const ITEM_CHAINMAIL_BOOTS:ItemId=ItemId(2403);
pub const ITEM_GOLDEN_SWORD:ItemId=ItemId(2404);
// Tartaruga/capacete (faixa reservada 2600..=2699): escama,
// capacete, ovo e alga colocáveis e a poção do mestre tartaruga
// (2604..=2609, variante x arremessável; ver tartaruga.rs).
pub const ITEM_TURTLE_SCUTE:ItemId=crate::tartaruga::ITEM_SCUTE;
pub const ITEM_TURTLE_HELMET:ItemId=crate::tartaruga::ITEM_HELMET;
pub const ITEM_TURTLE_EGG:ItemId=crate::tartaruga::ITEM_EGG;
pub const ITEM_SEAGRASS:ItemId=crate::tartaruga::ITEM_SEAGRASS;
// Novos minérios (584..593): faixa logo após as poções (500..584,
// ver alchemy.rs) — o número do bloco (234..243) colide com
// ferramentas/armadura, então o `places` é explícito, como nos
// blocos de encantamento. Toque Suave dropa estes itens.
pub const ITEM_EMERALD_ORE: ItemId = ItemId(584);
pub const ITEM_DEEPSLATE_COAL_ORE: ItemId = ItemId(585);
pub const ITEM_DEEPSLATE_COPPER_ORE: ItemId = ItemId(586);
pub const ITEM_DEEPSLATE_IRON_ORE: ItemId = ItemId(587);
pub const ITEM_DEEPSLATE_GOLD_ORE: ItemId = ItemId(588);
pub const ITEM_DEEPSLATE_LAPIS_ORE: ItemId = ItemId(589);
pub const ITEM_DEEPSLATE_REDSTONE_ORE: ItemId = ItemId(590);
pub const ITEM_DEEPSLATE_DIAMOND_ORE: ItemId = ItemId(591);
pub const ITEM_DEEPSLATE_EMERALD_ORE: ItemId = ItemId(592);
// Blocos faltantes (593..599, v12): cerca, muro, portão, alçapão,
// lanterna e trilho. `places` explícito na variante canônica
// (portão fechado norte, alçapão de baixo fechado, lanterna em pé);
// a casca escolhe direção/metade/pendurada ao colocar.
pub const ITEM_OAK_FENCE: ItemId = ItemId(593);
pub const ITEM_COBBLESTONE_WALL: ItemId = ItemId(594);
pub const ITEM_OAK_FENCE_GATE: ItemId = ItemId(595);
pub const ITEM_OAK_TRAPDOOR: ItemId = ItemId(596);
pub const ITEM_LANTERN: ItemId = ItemId(597);
pub const ITEM_RAIL: ItemId = ItemId(598);
/// Pepita de ferro: ingrediente da lanterna (clássico).
pub const ITEM_IRON_NUGGET: ItemId = ItemId(599);

// 600/601 são das árvores. IDs novos da pesca não deslocam saves.
pub const ITEM_DARK_OAK_LOG: ItemId = ItemId(600);
pub const ITEM_DARK_OAK_LEAVES: ItemId = ItemId(601);
pub const ITEM_FISHING_ROD: ItemId = ItemId(605);
pub const ITEM_COD: ItemId = ItemId(606);
pub const ITEM_COOKED_COD: ItemId = ItemId(607);
pub const ITEM_ARMADILLO_SCUTE:ItemId=ItemId(777);
pub const ITEM_BRUSH:ItemId=ItemId(778);
pub const ITEM_WOLF_ARMOR:ItemId=ItemId(781);
pub const ITEM_SHEARS: ItemId = ItemId(608);
pub const SHEARS_DURABILITY: u16 = 238;

// Ferramentas: tier 1 madeira, 2 pedra, 3 ferro (modelo clássico).
pub const ITEM_WOODEN_PICKAXE: ItemId = ItemId(200);
pub const ITEM_WOODEN_AXE: ItemId = ItemId(201);
pub const ITEM_WOODEN_SHOVEL: ItemId = ItemId(202);
pub const ITEM_WOODEN_SWORD: ItemId = ItemId(203);
pub const ITEM_WOODEN_HOE: ItemId = ItemId(204);
pub const ITEM_STONE_PICKAXE: ItemId = ItemId(210);
pub const ITEM_STONE_AXE: ItemId = ItemId(211);
pub const ITEM_STONE_SHOVEL: ItemId = ItemId(212);
pub const ITEM_STONE_SWORD: ItemId = ItemId(213);
pub const ITEM_STONE_HOE: ItemId = ItemId(214);
pub const ITEM_IRON_PICKAXE: ItemId = ItemId(220);
pub const ITEM_IRON_AXE: ItemId = ItemId(221);
pub const ITEM_IRON_SHOVEL: ItemId = ItemId(222);
pub const ITEM_IRON_SWORD: ItemId = ItemId(223);
pub const ITEM_IRON_HOE: ItemId = ItemId(224);
// Ferramentas de diamante: tier 4 (obsidiana exige, como no clássico).
pub const ITEM_DIAMOND_PICKAXE: ItemId = ItemId(230);
pub const ITEM_DIAMOND_AXE: ItemId = ItemId(231);
pub const ITEM_DIAMOND_SHOVEL: ItemId = ItemId(232);
pub const ITEM_DIAMOND_SWORD: ItemId = ItemId(233);
pub const ITEM_DIAMOND_HOE: ItemId = ItemId(234);
// Armadura de ferro (a Proteção precisa de onde morar).
pub const ITEM_IRON_HELMET: ItemId = ItemId(240);
pub const ITEM_IRON_CHESTPLATE: ItemId = ItemId(241);
pub const ITEM_IRON_LEGGINGS: ItemId = ItemId(242);
pub const ITEM_IRON_BOOTS: ItemId = ItemId(243);

// Comida placeholder (maçã cai de folhas de vez em quando, como no clássico).
pub const ITEM_APPLE: ItemId = ItemId(300);
pub const ITEM_BREAD: ItemId = ItemId(301);
pub const ITEM_RAW_PORK: ItemId = ItemId(302);
pub const ITEM_COOKED_PORK: ItemId = ItemId(303);
pub const ITEM_ROTTEN_FLESH: ItemId = ItemId(304);
pub const ITEM_RAW_MUTTON: ItemId = ItemId(305);
pub const ITEM_COOKED_MUTTON: ItemId = ItemId(306);
pub const ITEM_RAW_BEEF: ItemId = ItemId(609);
pub const ITEM_COOKED_BEEF: ItemId = ItemId(610);
pub const ITEM_MILK_BUCKET: ItemId = ItemId(611);
pub const ITEM_RAW_CHICKEN: ItemId = ItemId(612);
pub const ITEM_COOKED_CHICKEN: ItemId = ItemId(613);
pub const ITEM_FEATHER: ItemId = ItemId(614);
pub const ITEM_EGG: ItemId = ItemId(615);
pub const ITEM_CAKE: ItemId = ItemId(616);
pub const ITEM_ARROW: ItemId = ItemId(617);
pub const ITEM_BONE_MEAL: ItemId = ItemId(618);
pub const ITEM_BOW: ItemId = ItemId(619);
pub const ITEM_POTATO: ItemId = ItemId(620);
pub const ITEM_BAKED_POTATO: ItemId = ItemId(621);
pub const ITEM_BROWN_MUSHROOM: ItemId = ItemId(622);
pub const ITEM_RED_MUSHROOM: ItemId = ItemId(623);
pub const ITEM_BOWL: ItemId = ItemId(624);
pub const ITEM_MUSHROOM_STEW: ItemId = ItemId(625);
pub const ITEM_OAK_BOAT: ItemId = ItemId(627);
pub const ITEM_SHIELD: ItemId = ItemId(628);
pub const ITEM_MINECART: ItemId = ItemId(629);
pub const ITEM_POWERED_RAIL: ItemId = ItemId(630);
pub const ITEM_DETECTOR_RAIL: ItemId = ItemId(631);
pub const ITEM_ACTIVATOR_RAIL: ItemId = ItemId(632);
pub const ITEM_BEETROOT_SEEDS: ItemId = ItemId(633);
pub const ITEM_BEETROOT: ItemId = ItemId(634);
pub const ITEM_BEETROOT_SOUP: ItemId = ItemId(635);
pub const ITEM_SADDLE: ItemId = ItemId(636);
pub const ITEM_LADDER: ItemId = ItemId(637);
pub const ITEM_CAMPFIRE: ItemId = ItemId(638);
pub const ITEM_COD_BUCKET: ItemId = ItemId(639);
pub const ITEM_SALMON_BUCKET:ItemId=ItemId(789);
pub const ITEM_PUFFERFISH_BUCKET:ItemId=ItemId(793);
pub const ITEM_TROPICAL_FISH_BUCKET:ItemId=ItemId(796);
pub const ITEM_PUMPKIN_SEEDS: ItemId = ItemId(640);
pub const ITEM_PUMPKIN: ItemId = ItemId(641);
pub const ITEM_CARVED_PUMPKIN: ItemId = ItemId(642);
pub const ITEM_JACK_O_LANTERN: ItemId = ItemId(643);
pub const ITEM_REPEATER: ItemId = ItemId(644);
pub const ITEM_COMPARATOR: ItemId = ItemId(645);
pub const ITEM_SMOKER: ItemId = ItemId(646);
pub const ITEM_DRAGON_BREATH: ItemId = ItemId(647);
pub const ITEM_END_STONE_BRICKS: ItemId = ItemId(648);
pub const ITEM_PURPUR_BLOCK: ItemId = ItemId(649);
pub const ITEM_PURPUR_PILLAR: ItemId = ItemId(650);
pub const ITEM_PURPUR_SLAB: ItemId = ItemId(651);
pub const ITEM_PURPUR_STAIRS: ItemId = ItemId(652);
pub const ITEM_END_ROD: ItemId = ItemId(653);
pub const ITEM_MAGENTA_GLASS: ItemId = ItemId(654);
pub const ITEM_SHULKER_SHELL: ItemId = ItemId(655);
pub const ITEM_LEATHER_HORSE_ARMOR: ItemId = ItemId(656);
pub const ITEM_IRON_HORSE_ARMOR: ItemId = ItemId(657);
pub const ITEM_GOLDEN_HORSE_ARMOR: ItemId = ItemId(658);
pub const ITEM_DIAMOND_HORSE_ARMOR: ItemId = ItemId(659);
pub const ITEM_POPPED_CHORUS_FRUIT: ItemId = ItemId(660);
pub const ITEM_SHULKER_BOX: ItemId = ItemId(661);
pub const ITEM_ENDER_CHEST: ItemId = ItemId(662);
pub const ITEM_DRAGON_HEAD: ItemId = ItemId(663);
pub const ITEM_CHORUS_FLOWER: ItemId = ItemId(664);
pub const ITEM_PHANTOM_MEMBRANE: ItemId = ItemId(665);
pub const ITEM_COMPASS: ItemId = ItemId(626);
pub const BOW_MAX_DURABILITY: u16 = 384;
pub const SHIELD_MAX_DURABILITY: u16 = 336;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolDef {
    pub kind: ToolKind,
    /// 1 madeira, 2 pedra, 3 ferro. Decide quais minérios dão drop.
    pub tier: u8,
    /// Multiplicador de velocidade de quebra no bloco certo.
    pub speed: f32,
    pub max_durability: u16,
    /// Dano corpo a corpo (espada/machado batem forte; resto é mão).
    pub attack_damage: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorSlot {
    Helmet = 0,
    Chestplate = 1,
    Leggings = 2,
    Boots = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorDef {
    pub slot: ArmorSlot,
    /// Pontos de armadura (clássico: ferro 2/6/5/2 = 15 no total).
    pub points: u8,
    pub max_durability: u16,
    /// Robustez clássica por peça (diamante 2, netherita 3, resto 0):
    /// segura a redução contra golpes grandes.
    pub toughness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoodDef {
    /// Pontos de fome restaurados (barra tem 20).
    pub hunger: u8,
    /// Saturação restaurada (atrasa a próxima drenagem).
    pub saturation: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDef {
    pub id: ItemId,
    pub name: &'static str,
    pub max_stack: u8,
    /// Bloco colocado ao usar com o botão direito, se for item de bloco.
    pub places: Option<BlockId>,
    pub tool: Option<ToolDef>,
    pub armor: Option<ArmorDef>,
    pub food: Option<FoodDef>,
    /// Cor média para HUD/drop no mundo.
    pub color: [f32; 3],
    /// Tile procedural para desenhar o drop como cubo pequeno.
    pub tile: u16,
}

impl ItemDef {
    /// Capacidade de desgaste compartilhada entre pilhas, save de
    /// drops e HUD. Arco não vira ferramenta de mineração.
    pub fn max_durability(&self) -> Option<u16> {
        match self.id {
            ITEM_FISHING_ROD => return Some(64),
            ITEM_BOW => return Some(BOW_MAX_DURABILITY),
            ITEM_SHIELD => return Some(SHIELD_MAX_DURABILITY),
            ITEM_WOLF_ARMOR => return Some(crate::wolf::ARMOR_DURABILITY),
            _ => {}
        }
        self.tool.map(|t| t.max_durability).or_else(|| self.armor.map(|a| a.max_durability))
    }
}

pub struct ItemRegistry {
    defs: Vec<ItemDef>,
}

impl Default for ItemRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemRegistry {
    /// Recipiente devolvido após ingerir uma comida de recipiente único.
    pub fn food_remainder(&self, item: ItemId) -> Option<ItemId> {
        match item {
            ITEM_MUSHROOM_STEW | ITEM_BEETROOT_SOUP | ITEM_RABBIT_STEW | ITEM_SUSPICIOUS_STEW | ITEM_EYEBLOSSOM_STEW => Some(ITEM_BOWL),
            _ if crate::vela_corda::stew_effect(item).is_some() => Some(ITEM_BOWL),
            _ => None,
        }
    }

    /// Container restante de um ingrediente, independente do tipo de receita.
    pub fn crafting_remainder(&self, ingredient: ItemId) -> Option<ItemId> {
        match ingredient {
            ITEM_MILK_BUCKET | ITEM_WATER_BUCKET => Some(ITEM_BUCKET),
            ITEM_HONEY_BOTTLE|ITEM_DRAGON_BREATH=>Some(ITEM_GLASS_BOTTLE),
            _ => None,
        }
    }

    pub fn new() -> Self {
        use crate::texture as tex;
        let mut defs: Vec<ItemDef> = Vec::new();
        let mut add = |d: ItemDef| defs.push(d);

        // Itens de bloco: cor/tile espelham o bloco (a tabela de blocos
        // continua sendo a fonte do visual no mundo).
        let block_item = |id: ItemId, name: &'static str, color: [f32; 3], tile: u16| ItemDef {
            id,
            name,
            max_stack: 64,
            places: Some(BlockId(id.0)),
            tool: None,
            armor: None,
            food: None,
            color,
            tile,
        };
        for (id, name, places, color, tile) in [
            (ITEM_END_STONE_BRICKS, "tijolos de pedra do End", crate::block::END_STONE_BRICKS, [0.85, 0.83, 0.60], tex::TILE_END_STONE_BRICKS),
            (ITEM_PURPUR_BLOCK, "bloco de purpur", crate::block::PURPUR_BLOCK, [0.67, 0.48, 0.67], tex::TILE_PURPUR),
            (ITEM_PURPUR_PILLAR, "pilar de purpur", crate::block::PURPUR_PILLAR_Y, [0.67, 0.48, 0.67], tex::TILE_PURPUR_PILLAR),
            (ITEM_PURPUR_SLAB, "laje de purpur", crate::block::PURPUR_SLAB, [0.67, 0.48, 0.67], tex::TILE_PURPUR),
            (ITEM_PURPUR_STAIRS, "escadas de purpur", crate::block::PURPUR_STAIRS, [0.67, 0.48, 0.67], tex::TILE_PURPUR),
            (ITEM_END_ROD, "vara do End", BlockId(crate::block::END_ROD.0 + 4), [0.89, 0.83, 0.91], tex::TILE_END_ROD),
            (ITEM_MAGENTA_GLASS, "vidro magenta", crate::block::MAGENTA_GLASS, [0.70, 0.24, 0.61], tex::TILE_MAGENTA_GLASS),
        ] {
            add(ItemDef { places: Some(places), ..block_item(id, name, color, tile) });
        }
        #[cfg(feature="qa-vine-native")]
        add(ItemDef{places:None,..block_item(ITEM_VINE,"trepadeira",[0.32,0.64,0.22],tex::TILE_VINE)});
        #[cfg(feature="qa-lily-pad")]
        add(block_item(ITEM_LILY_PAD,"nenufar",[0.28,0.53,0.16],tex::TILE_LILY_PAD));
        add(block_item(ITEM_GRASS, "bloco de grama", [0.36, 0.72, 0.25], tex::TILE_GRASS_SIDE));
        add(block_item(ITEM_DIRT, "terra", [0.55, 0.38, 0.22], tex::TILE_DIRT));
        add(block_item(ITEM_STONE, "pedra", [0.52, 0.52, 0.55], tex::TILE_STONE));
        add(block_item(ITEM_SAND, "areia", [0.86, 0.80, 0.55], tex::TILE_SAND));
        add(block_item(ITEM_LOG, "tronco", [0.42, 0.32, 0.18], tex::TILE_LOG_SIDE));
        add(block_item(ITEM_LEAVES, "folhas", [0.20, 0.50, 0.16], tex::TILE_LEAVES));
        add(block_item(ITEM_PLANKS, "tabuas", [0.72, 0.58, 0.34], tex::TILE_PLANKS));
        add(block_item(ITEM_GLASS, "vidro", [0.80, 0.92, 0.95], tex::TILE_GLASS));
        add(block_item(ITEM_COBBLESTONE, "pedregulho", [0.45, 0.45, 0.47], tex::TILE_COBBLESTONE));
        add(block_item(ITEM_DEEPSLATE, "ardosia profunda", [0.30, 0.30, 0.34], tex::TILE_DEEPSLATE));
        add(block_item(ITEM_GRAVEL, "cascalho", [0.52, 0.48, 0.46], tex::TILE_GRAVEL));
        add(block_item(ITEM_TORCH, "tocha", [0.95, 0.75, 0.35], tex::TILE_TORCH));
        add(block_item(
            ITEM_CRAFTING_TABLE,
            "bancada de trabalho",
            [0.65, 0.50, 0.30],
            tex::TILE_CRAFTING_TABLE,
        ));
        add(block_item(ITEM_FURNACE, "fornalha", [0.42, 0.42, 0.45], tex::TILE_FURNACE));
        add(ItemDef {
            places: Some(crate::block::SMOKER),
            ..block_item(ITEM_SMOKER, "defumador", [0.42, 0.36, 0.31], tex::TILE_SMOKER_SIDE)
        });
        add(block_item(ITEM_SMOOTH_STONE, "pedra lisa", [0.58, 0.58, 0.61], tex::TILE_SMOOTH_STONE));
        add(block_item(ITEM_CHEST, "bau", [0.62, 0.44, 0.24], tex::TILE_CHEST_SIDE));
        add(block_item(ITEM_WOOL, "la", [0.92, 0.92, 0.90], tex::TILE_WOOL));
        add(block_item(ITEM_BED, "cama", [0.78, 0.20, 0.20], tex::TILE_BED_SIDE));
        add(block_item(ITEM_WOODEN_DOOR, "porta de madeira", [0.72, 0.58, 0.34], tex::TILE_DOOR_LOWER));
        add(block_item(ITEM_WOOD_SLAB, "laje de madeira", [0.72, 0.58, 0.34], tex::TILE_PLANKS));
        add(block_item(ITEM_STONE_SLAB, "laje de pedra", [0.58, 0.58, 0.61], tex::TILE_SMOOTH_STONE));
        add(block_item(ITEM_WOOD_STAIRS, "escada de madeira", [0.72, 0.58, 0.34], tex::TILE_PLANKS));
        add(block_item(ITEM_STONE_STAIRS, "escada de pedra", [0.45, 0.45, 0.47], tex::TILE_COBBLESTONE));
        // Faixa 400..: item e bloco têm números diferentes (colisão
        // antiga com material), então o `places` é explícito.
        for (id, name, places, color, tile) in [
            (ITEM_BOOKSHELF, "estante de livros", BOOKSHELF, [0.62, 0.44, 0.24], tex::TILE_BOOKSHELF),
            (ITEM_ENCHANTING_TABLE, "mesa de encantamento", ENCHANTING_TABLE, [0.30, 0.16, 0.42], tex::TILE_ENCHANTING_TABLE),
            (ITEM_ANVIL, "bigorna", ANVIL, [0.32, 0.32, 0.36], tex::TILE_ANVIL),
            (ITEM_OBSIDIAN, "obsidiana", OBSIDIAN, [0.16, 0.10, 0.28], tex::TILE_OBSIDIAN),
            (ITEM_SUGAR_CANE, "cana-de-acucar", SUGAR_CANE, [0.55, 0.78, 0.32], tex::TILE_SUGAR_CANE),
            (ITEM_IRON_BLOCK, "bloco de ferro", IRON_BLOCK, [0.86, 0.87, 0.90], tex::TILE_IRON_BLOCK),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 64,
                places: Some(places),
                tool: None,
                armor: None,
                food: None,
                color,
                tile,
            });
        }
        add(block_item(ITEM_COAL_ORE, "minerio de carvao", [0.35, 0.35, 0.37], tex::TILE_COAL_ORE));
        add(block_item(ITEM_COPPER_ORE, "minerio de cobre", [0.55, 0.42, 0.35], tex::TILE_COPPER_ORE));
        add(block_item(ITEM_IRON_ORE, "minerio de ferro", [0.58, 0.50, 0.44], tex::TILE_IRON_ORE));
        add(block_item(ITEM_GOLD_ORE, "minerio de ouro", [0.62, 0.55, 0.30], tex::TILE_GOLD_ORE));
        add(block_item(ITEM_LAPIS_ORE, "minerio de lapis", [0.35, 0.40, 0.62], tex::TILE_LAPIS_ORE));
        add(block_item(ITEM_REDSTONE_ORE, "minerio de redstone", [0.55, 0.30, 0.28], tex::TILE_REDSTONE_ORE));
        add(block_item(ITEM_DIAMOND_ORE, "minerio de diamante", [0.45, 0.65, 0.66], tex::TILE_DIAMOND_ORE));
        add(block_item(ITEM_NETHERRACK, "rocha infernal", [0.42, 0.14, 0.11], tex::TILE_NETHERRACK));
        add(block_item(ITEM_QUARTZ_ORE, "minerio de quartzo", [0.62, 0.34, 0.28], tex::TILE_QUARTZ_ORE));
        add(block_item(ITEM_GLOWSTONE, "pedra luminosa", [0.98, 0.72, 0.30], tex::TILE_GLOWSTONE));
        add(block_item(ITEM_SOUL_SAND, "areia de almas", [0.42, 0.34, 0.27], tex::TILE_SOUL_SAND));
        add(block_item(ITEM_MAGMA, "magma", [0.55, 0.24, 0.12], tex::TILE_MAGMA));
        add(block_item(ITEM_CRIMSON_STEM, "tronco carmesim", [0.48, 0.16, 0.20], tex::TILE_CRIMSON_STEM));
        add(block_item(ITEM_CRIMSON_LEAVES, "folhas carmesim", [0.55, 0.14, 0.18], tex::TILE_CRIMSON_LEAVES));
        add(block_item(ITEM_INFERNAL_FUNGUS, "fungo infernal", [0.72, 0.20, 0.22], tex::TILE_INFERNAL_FUNGUS));
        add(block_item(ITEM_QUARTZ_BLOCK, "bloco de quartzo", [0.94, 0.90, 0.84], tex::TILE_QUARTZ_BLOCK));

        let material = |id: ItemId, name: &'static str, color: [f32; 3], tile: u16| ItemDef {
            id,
            name,
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: None,
            color,
            tile,
        };
        add(material(ITEM_STICK, "graveto", [0.55, 0.42, 0.25], tex::TILE_PLANKS));
        add(ItemDef {
            max_stack: 1,
            ..material(ITEM_OAK_BOAT, "barco de carvalho", [0.63, 0.43, 0.24], tex::TILE_OAK_BOAT)
        });
        add(ItemDef {
            max_stack: 1,
            ..material(ITEM_SHIELD, "escudo", [0.66, 0.55, 0.43], tex::TILE_SHIELD)
        });
        add(ItemDef {
            max_stack: 1,
            ..material(ITEM_MINECART, "carrinho de mina", [0.54, 0.56, 0.59], tex::TILE_MINECART)
        });
        add(ItemDef {
            places: Some(crate::block::POWERED_RAIL_OFF),
            ..material(ITEM_POWERED_RAIL, "trilho energizado", [0.74,0.52,0.25], tex::TILE_POWERED_RAIL_OFF)
        });
        add(ItemDef {
            places: Some(crate::block::DETECTOR_RAIL_OFF),
            ..material(ITEM_DETECTOR_RAIL, "trilho detector", [0.59,0.51,0.47], tex::TILE_DETECTOR_RAIL_OFF)
        });
        add(ItemDef {
            places: Some(crate::block::ACTIVATOR_RAIL_OFF),
            ..material(ITEM_ACTIVATOR_RAIL, "trilho ativador", [0.58,0.46,0.42], tex::TILE_ACTIVATOR_RAIL_OFF)
        });
        add(material(ITEM_BEETROOT_SEEDS,"sementes de beterraba",[0.53,0.35,0.22],tex::TILE_BEETROOT_SEEDS));
        add(ItemDef {
            id: ITEM_BEETROOT_SOUP, name: "sopa de beterraba", max_stack: 1,
            places: None, tool: None, armor: None,
            food: Some(FoodDef{hunger:6,saturation:7.2}),
            color: [0.68,0.20,0.25], tile: tex::TILE_BEETROOT_SOUP,
        });
        add(ItemDef { max_stack: 1, ..material(ITEM_SADDLE,"sela",[0.58,0.33,0.16],tex::TILE_SADDLE) });
        add(ItemDef { max_stack:1, ..material(ITEM_COD_BUCKET,"balde de bacalhau",[0.55,0.66,0.70],tex::TILE_COD_BUCKET) });
        add(ItemDef {max_stack:1,..material(ITEM_SALMON_BUCKET,"balde de salmão",[0.65,0.48,0.42],tex::TILE_SALMON_BUCKET)});
        add(ItemDef{max_stack:1,..material(ITEM_PUFFERFISH_BUCKET,"balde de baiacu",[0.75,0.62,0.34],tex::TILE_PUFFERFISH_BUCKET)});
        add(ItemDef{max_stack:1,..material(ITEM_TROPICAL_FISH_BUCKET,"balde de peixe tropical",[0.9,0.45,0.2],tex::TILE_TROPICAL_FISH_BUCKET)});
        add(material(ITEM_LADDER,"escada de mao",[0.63,0.45,0.24],tex::TILE_LADDER));
        add(ItemDef {
            places: Some(crate::block::CAMPFIRE_LIT),
            ..material(ITEM_CAMPFIRE,"fogueira",[0.71,0.41,0.23],tex::TILE_CAMPFIRE_LIT)
        });
        add(material(ITEM_COMPASS, "bussola", [0.72, 0.72, 0.77], tex::TILE_COMPASS_FIRST));
        add(material(ITEM_BOWL, "tigela", [0.55, 0.34, 0.20], tex::TILE_BOWL));
        for (id, name, block, color, tile) in [
            (ITEM_BROWN_MUSHROOM, "cogumelo marrom", crate::block::BROWN_MUSHROOM, [0.54, 0.38, 0.24], tex::TILE_BROWN_MUSHROOM),
            (ITEM_RED_MUSHROOM, "cogumelo vermelho", crate::block::RED_MUSHROOM, [0.72, 0.25, 0.19], tex::TILE_RED_MUSHROOM),
        ] {
            add(ItemDef {
                id, name, max_stack: 64, places: Some(block), tool: None, armor: None, food: None, color, tile,
            });
        }
        // Vanilla Java 1.21.1 item components: one bowl, nutrition 10,
        // saturation 12.0, consuming it returns the same empty bowl.
        add(ItemDef{id:ITEM_RABBIT_STEW,name:"ensopado de coelho",max_stack:1,
            places:None,tool:None,armor:None,food:Some(FoodDef{hunger:10,saturation:12.}),
            color:[0.76,0.48,0.27],tile:tex::TILE_RABBIT_STEW});
        add(ItemDef{id:ITEM_PUMPKIN_PIE,name:"torta de abobora",max_stack:64,
            places:None,tool:None,armor:None,food:Some(FoodDef{hunger:8,saturation:4.8}),
            color:[0.86,0.48,0.16],tile:tex::TILE_PUMPKIN_PIE});
        add(ItemDef{id:ITEM_POISONOUS_POTATO,name:"batata venenosa",max_stack:64,
            places:None,tool:None,armor:None,food:Some(FoodDef{hunger:2,saturation:1.2}),
            color:[0.55,0.68,0.26],tile:tex::TILE_POISONOUS_POTATO});
        add(ItemDef{id:ITEM_COOKIE,name:"biscoito",max_stack:64,
            places:None,tool:None,armor:None,food:Some(FoodDef{hunger:2,saturation:0.4}),
            color:[0.72,0.47,0.23],tile:tex::TILE_COOKIE});
        add(ItemDef{id:ITEM_SWEET_BERRIES,name:"bagas doces",max_stack:64,
            places:Some(crate::sweet_berry::FIRST),tool:None,armor:None,food:Some(FoodDef{hunger:2,saturation:0.4}),
            color:[0.72,0.11,0.20],tile:tex::TILE_SWEET_BERRIES});
        add(ItemDef{id:ITEM_GLOW_BERRIES,name:"bagas luminosas",max_stack:64,
            places:None,tool:None,armor:None,food:Some(FoodDef{hunger:2,saturation:0.4}),
            color:[0.95,0.75,0.17],tile:tex::TILE_GLOW_BERRIES});


        add(ItemDef {
            id: ITEM_MUSHROOM_STEW, name: "ensopado de cogumelos", max_stack: 1,
            places: None, tool: None, armor: None,
            food: Some(FoodDef { hunger: 6, saturation: 7.2 }),
            color: [0.69, 0.42, 0.24], tile: tex::TILE_MUSHROOM_STEW,
        });
        add(material(ITEM_COAL, "carvao", [0.16, 0.16, 0.18], tex::TILE_COAL_ORE));
        add(material(ITEM_RAW_COPPER, "cobre bruto", [0.85, 0.48, 0.30], tex::TILE_COPPER_ORE));
        add(material(ITEM_RAW_IRON, "ferro bruto", [0.82, 0.66, 0.52], tex::TILE_IRON_ORE));
        add(material(ITEM_RAW_GOLD, "ouro bruto", [0.98, 0.80, 0.22], tex::TILE_GOLD_ORE));
        add(material(ITEM_LAPIS, "lapis-lazuli", [0.20, 0.32, 0.92], tex::TILE_LAPIS_ORE));
        add(ItemDef {
            id: ITEM_REDSTONE,
            name: "po de redstone",
            max_stack: 64,
            places: Some(REDSTONE_WIRE),
            tool: None,
            armor: None,
            food: None,
            color: [0.92, 0.16, 0.12],
            tile: tex::TILE_REDSTONE_WIRE,
        });
        add(material(ITEM_DIAMOND, "diamante", [0.45, 0.92, 0.94], tex::TILE_DIAMOND_ORE));
        add(material(ITEM_EMERALD, "esmeralda", [0.10, 0.85, 0.42], tex::TILE_EMERALD));
        add(material(ITEM_IRON_INGOT, "barra de ferro", [0.85, 0.85, 0.88], tex::TILE_STONE));
        add(material(ITEM_COPPER_INGOT, "barra de cobre", [0.88, 0.52, 0.34], tex::TILE_COPPER_ORE));
        add(material(ITEM_GOLD_INGOT, "barra de ouro", [0.99, 0.84, 0.25], tex::TILE_GOLD_ORE));
        add(material(ITEM_FLINT, "silex", [0.25, 0.25, 0.28], tex::TILE_GRAVEL));
        add(material(ITEM_CHARCOAL, "carvao vegetal", [0.22, 0.20, 0.20], tex::TILE_COAL_ORE));
        add(material(ITEM_WHEAT, "trigo", [0.88, 0.70, 0.28], tex::TILE_WHEAT_3));
        add(material(ITEM_SEEDS, "sementes", [0.55, 0.72, 0.32], tex::TILE_WHEAT_0));
        for (id, name, places, color, tile) in [
            (ITEM_REDSTONE_TORCH, "tocha de redstone", REDSTONE_TORCH_ON, [0.92, 0.16, 0.12], tex::TILE_REDSTONE_TORCH),
            (ITEM_LEVER, "alavanca", LEVER_OFF, [0.60, 0.48, 0.32], tex::TILE_LEVER),
            (ITEM_STONE_BUTTON, "botao de pedra", BUTTON_OFF, [0.55, 0.55, 0.58], tex::TILE_BUTTON),
            (ITEM_REDSTONE_LAMP, "lampada de redstone", REDSTONE_LAMP_OFF, [0.98, 0.80, 0.42], tex::TILE_LAMP_ON),
            (ITEM_PISTON, "pistao", PISTON, [0.60, 0.55, 0.45], tex::TILE_PISTON_SIDE),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 64,
                places: Some(places),
                tool: None,
            armor: None,
                food: None,
                color,
                tile,
            });
        }
        add(ItemDef {
            id: ITEM_SAPLING,
            name: "muda",
            max_stack: 64,
            places: Some(SAPLING),
            tool: None,
            armor: None,
            food: None,
            color: [0.30, 0.60, 0.24],
            tile: tex::TILE_SAPLING,
        });

        add(material(ITEM_PAPER, "papel", [0.94, 0.92, 0.84], tex::TILE_WOOL));
        add(material(ITEM_BOOK, "livro", [0.62, 0.30, 0.24], tex::TILE_BOOKSHELF));
        add(ItemDef {
            max_stack: 1,
            ..material(ITEM_ENCHANTED_BOOK, "livro encantado", [0.74, 0.30, 0.53], tex::TILE_BOOKSHELF)
        });
        add(material(ITEM_LEATHER, "couro", [0.58, 0.38, 0.24], tex::TILE_PLANKS));
        add(material(ITEM_HONEYCOMB,"favo de mel",[0.93,0.62,0.10],tex::TILE_HONEYCOMB));
        add(ItemDef{max_stack:16,food:Some(FoodDef{hunger:6,saturation:1.2}),..material(ITEM_HONEY_BOTTLE,"garrafa de mel",[0.94,0.55,0.08],tex::TILE_HONEY_BOTTLE)});
        add(ItemDef{places:Some(crate::bee::HIVE_FIRST),..material(ITEM_BEE_NEST,"ninho de abelhas",[0.85,0.65,0.36],tex::TILE_BEE_NEST_FRONT)});
        add(ItemDef{places:Some(crate::bee::HivePose{nest:false,facing:0,full:false}.id()),..material(ITEM_BEEHIVE,"colmeia",[0.83,0.58,0.24],tex::TILE_BEEHIVE_FRONT)});
        add(ItemDef{places:Some(crate::block::HONEYCOMB_BLOCK),..material(ITEM_HONEYCOMB_BLOCK,"bloco de favo de mel",[0.93,0.62,0.12],tex::TILE_HONEYCOMB_BLOCK)});
        add(ItemDef{places:Some(crate::block::HONEY_BLOCK),..material(ITEM_HONEY_BLOCK,"bloco de mel",[0.95,0.62,0.10],tex::TILE_HONEY_BLOCK_SIDE)});
        add(ItemDef{places:Some(crate::block::CHAIN_Y),..material(ITEM_CHAIN,"corrente de ferro",[0.35,0.37,0.39],tex::TILE_CHAIN_ITEM)});
        add(ItemDef{places:Some(crate::block::STRIPPED_OAK_Y),..material(ITEM_STRIPPED_OAK_LOG,"tronco de carvalho descascado",[0.72,0.58,0.34],tex::TILE_STRIPPED_OAK_SIDE)});
        add(material(ITEM_ITEM_FRAME, "moldura de item", [0.68,0.48,0.28], tex::TILE_ITEM_FRAME));
        add(material(ITEM_INK_SAC,"bolsa de tinta",[0.12,0.13,0.19],tex::TILE_INK_SAC));
        add(material(ITEM_GLOW_INK_SAC,"bolsa de tinta brilhante",[0.25,0.87,0.74],tex::TILE_GLOW_INK_SAC));
        add(material(ITEM_GLOW_ITEM_FRAME,"moldura brilhante",[0.76,0.68,0.38],tex::TILE_GLOW_ITEM_FRAME));
        add(ItemDef{max_stack:16,places:Some(crate::block::HANGING_OAK_FIRST),..material(ITEM_OAK_HANGING_SIGN,"placa suspensa de carvalho",[0.68,0.50,0.29],tex::TILE_HANGING_OAK_ITEM)});
        add(ItemDef{max_stack:16,..material(ITEM_ARMOR_STAND,"suporte de armadura",[0.66,0.48,0.25],tex::TILE_ARMOR_STAND_ITEM)});
        add(ItemDef{places:Some(crate::block::FLOWER_POT),..material(ITEM_FLOWER_POT,"vaso de flor",[0.70,0.40,0.25],tex::TILE_FLOWER_POT_ITEM)});
        add(material(ITEM_BRICK,"tijolo",[0.70,0.34,0.20],tex::TILE_BRICK_ITEM));
        add(material(ITEM_CLAY_BALL,"bola de argila",[0.65,0.68,0.70],tex::TILE_CLAY_BALL));
        add(ItemDef{places:Some(crate::block::CLAY),..material(ITEM_CLAY,"argila",[0.62,0.66,0.70],tex::TILE_CLAY)});
        add(ItemDef{places:Some(crate::block::BARREL),..material(ITEM_BARREL,"barril",[0.64,0.49,0.27],tex::TILE_BARREL_SIDE)});
        add(ItemDef{places:Some(crate::block::NOTE_BLOCK),..material(ITEM_NOTE_BLOCK,"bloco musical",[0.63,0.47,0.31],tex::TILE_NOTE_BLOCK)});
        add(ItemDef{max_stack:16,places:Some(crate::block::OAK_SIGN_FIRST),..material(ITEM_OAK_SIGN,"placa de carvalho",[0.68,0.50,0.29],tex::TILE_OAK_SIGN)});
        add(material(ITEM_SUGAR, "acucar", [0.96, 0.96, 0.94], tex::TILE_WOOL));
        add(material(ITEM_QUARTZ, "quartzo", [0.94, 0.90, 0.84], tex::TILE_QUARTZ_BLOCK));
        add(material(ITEM_GLOWSTONE_DUST, "po luminoso", [0.98, 0.78, 0.34], tex::TILE_GLOWSTONE));
        add(material(ITEM_GOLD_NUGGET, "pepita de ouro", [0.99, 0.84, 0.25], tex::TILE_GOLD_ORE));
        // Materiais base da tech unificada.
        add(material(ITEM_IRON_DUST, "po de ferro", [0.82, 0.74, 0.66], tex::TILE_IRON_DUST));
        add(material(ITEM_COPPER_DUST, "po de cobre", [0.88, 0.52, 0.34], tex::TILE_COPPER_DUST));
        add(material(ITEM_GOLD_DUST, "po de ouro", [0.98, 0.80, 0.25], tex::TILE_GOLD_DUST));
        add(material(ITEM_IRON_PLATE, "placa de ferro", [0.85, 0.86, 0.90], tex::TILE_PLATE));
        add(material(ITEM_COPPER_PLATE, "placa de cobre", [0.88, 0.55, 0.36], tex::TILE_PLATE));
        add(material(ITEM_GOLD_PLATE, "placa de ouro", [0.99, 0.84, 0.28], tex::TILE_PLATE));
        add(material(ITEM_COPPER_WIRE, "fio de cobre", [0.92, 0.52, 0.28], tex::TILE_COPPER_WIRE));
        add(material(ITEM_BASIC_CIRCUIT, "circuito basico", [0.20, 0.62, 0.34], tex::TILE_CIRCUIT));
        // Itens colocáveis da tech: máquina/cabo/conduíte por tier.
        for (id, name, places, color, tile) in [
            (ITEM_GENERATOR, "gerador a carvao", GENERATOR, [0.98, 0.55, 0.14], tex::TILE_GENERATOR),
            (ITEM_GENERATOR_MV, "gerador a carvao (media voltagem)", GENERATOR, [0.98, 0.55, 0.14], tex::TILE_GENERATOR),
            (ITEM_BATTERY, "bateria", BATTERY, [0.25, 0.85, 0.35], tex::TILE_BATTERY),
            (ITEM_BATTERY_MV, "bateria (media voltagem)", BATTERY, [0.25, 0.85, 0.35], tex::TILE_BATTERY),
            (ITEM_CRUSHER, "triturador eletrico", CRUSHER, [0.25, 0.55, 0.95], tex::TILE_CRUSHER),
            (ITEM_CRUSHER_MV, "triturador eletrico (media voltagem)", CRUSHER, [0.25, 0.55, 0.95], tex::TILE_CRUSHER),
            (ITEM_ELECTRIC_FURNACE, "fornalha eletrica", ELECTRIC_FURNACE, [0.95, 0.25, 0.18], tex::TILE_ELECTRIC_FURNACE),
            (ITEM_ELECTRIC_FURNACE_MV, "fornalha eletrica (media voltagem)", ELECTRIC_FURNACE, [0.95, 0.25, 0.18], tex::TILE_ELECTRIC_FURNACE),
            (ITEM_COMPRESSOR, "compressor", COMPRESSOR, [0.62, 0.35, 0.92], tex::TILE_COMPRESSOR),
            (ITEM_COMPRESSOR_MV, "compressor (media voltagem)", COMPRESSOR, [0.62, 0.35, 0.92], tex::TILE_COMPRESSOR),
            (ITEM_CABLE_LV, "cabo de baixa voltagem", CABLE, [0.30, 0.30, 0.34], tex::TILE_CABLE),
            (ITEM_CABLE_MV, "cabo de media voltagem", crate::block::cable_block(1), [0.30, 0.30, 0.34], tex::TILE_CABLE),
            (ITEM_CABLE_HV, "cabo de alta voltagem", crate::block::cable_block(2), [0.30, 0.30, 0.34], tex::TILE_CABLE),
            (ITEM_CONDUIT_BASIC, "conduite basico", CONDUIT, [0.58, 0.62, 0.70], tex::TILE_CONDUIT),
            (ITEM_CONDUIT_ADVANCED, "conduite avancado", crate::block::conduit_block(1), [0.58, 0.62, 0.70], tex::TILE_CONDUIT),
            (ITEM_CONDUIT_ELITE, "conduite elite", crate::block::conduit_block(2), [0.58, 0.62, 0.70], tex::TILE_CONDUIT),
            (ITEM_STORAGE_CONTROLLER, "controlador de armazenamento", STORAGE_CONTROLLER, [0.20, 0.85, 0.95], tex::TILE_STORAGE_CONTROLLER),
            (ITEM_STORAGE_CONTROLLER_MV, "controlador de armazenamento (media voltagem)", STORAGE_CONTROLLER, [0.20, 0.85, 0.95], tex::TILE_STORAGE_CONTROLLER),
            (ITEM_STORAGE_DRIVE, "drive de celulas", STORAGE_DRIVE, [0.25, 0.45, 0.98], tex::TILE_STORAGE_DRIVE),
            (ITEM_STORAGE_TERMINAL, "terminal de armazenamento", STORAGE_TERMINAL, [0.30, 0.95, 0.55], tex::TILE_STORAGE_TERMINAL),
            (ITEM_STORAGE_INTERFACE, "interface de armazenamento", STORAGE_INTERFACE, [0.98, 0.80, 0.25], tex::TILE_STORAGE_INTERFACE),
            (ITEM_CRAFTING_CPU, "cpu de crafting", CRAFTING_CPU, [0.85, 0.35, 0.98], tex::TILE_CRAFTING_CPU),
            (ITEM_SHAFT, "eixo", crate::block::SHAFT, [0.72, 0.55, 0.32], tex::TILE_SHAFT),
            (ITEM_GEAR, "engrenagem", crate::block::GEAR, [0.78, 0.60, 0.34], tex::TILE_GEAR),
            (ITEM_LARGE_GEAR, "engrenagem grande", crate::block::LARGE_GEAR, [0.70, 0.52, 0.28], tex::TILE_LARGE_GEAR),
            (ITEM_GEARBOX, "caixa de transmissao", crate::block::GEARBOX, [0.85, 0.62, 0.25], tex::TILE_GEARBOX),
            (ITEM_WATERWHEEL, "roda dagua", crate::block::WATERWHEEL, [0.55, 0.38, 0.20], tex::TILE_WATERWHEEL),
            (ITEM_HAND_CRANK, "manivela", crate::block::HAND_CRANK, [0.72, 0.55, 0.32], tex::TILE_HAND_CRANK),
            (ITEM_ELECTRIC_MOTOR, "motor eletrico", crate::block::ELECTRIC_MOTOR, [0.25, 0.70, 0.95], tex::TILE_ELECTRIC_MOTOR),
            (ITEM_MILLSTONE, "moedor cinetico", crate::block::MILLSTONE, [0.72, 0.72, 0.75], tex::TILE_MILLSTONE),
            (ITEM_PRESS, "prensa mecanica", crate::block::PRESS, [0.95, 0.45, 0.20], tex::TILE_PRESS),
            (ITEM_MIXER, "misturador cinetico", crate::block::MIXER, [0.35, 0.85, 0.55], tex::TILE_MIXER),
            (ITEM_SAW, "serraria cinetica", crate::block::SAW, [0.90, 0.85, 0.80], tex::TILE_SAW),
            (ITEM_BELT, "correia transportadora", crate::block::BELT, [0.92, 0.78, 0.35], tex::TILE_BELT),
            (ITEM_HOPPER, "funil", crate::block::HOPPER, [0.42, 0.44, 0.50], tex::TILE_HOPPER),
            (ITEM_COMPOSTER, "composteira", COMPOSTER, [0.52, 0.40, 0.24], tex::TILE_COMPOSTER),
            (ITEM_GRINDSTONE, "rebolo", GRINDSTONE, [0.55, 0.56, 0.60], tex::TILE_GRINDSTONE),
            (ITEM_LECTERN, "atril", LECTERN, [0.62, 0.46, 0.28], tex::TILE_LECTERN),
            (ITEM_BREWING_STAND, "suporte de pocoes", BREWING_STAND, [0.40, 0.36, 0.44], tex::TILE_BREWING_STAND),
            (ITEM_DIRT_PATH, "caminho de terra", DIRT_PATH, [0.72, 0.58, 0.38], tex::TILE_DIRT_PATH),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 64,
                places: Some(places),
                tool: None,
                armor: None,
                food: None,
                color,
                tile,
            });
        }
        // Células de armazenamento (vazias como item; o conteúdo mora
        // no drive — célula com conteúdo não sai do drive, ver digital.rs).
        for (id, name, color) in [
            (ITEM_STORAGE_CELL_1K, "celula de armazenamento 1k", [0.55, 0.90, 0.98]),
            (ITEM_STORAGE_CELL_4K, "celula de armazenamento 4k", [0.35, 0.75, 0.98]),
            (ITEM_STORAGE_CELL_16K, "celula de armazenamento 16k", [0.85, 0.55, 0.98]),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 16,
                places: None,
                tool: None,
                armor: None,
                food: None,
                color,
                tile: tex::TILE_STORAGE_CELL,
            });
        }
        // Isqueiro: ferramenta de acender (durabilidade clássica 64).
        add(ItemDef {
            id: ITEM_FLINT_AND_STEEL,
            name: "isqueiro",
            max_stack: 1,
            places: None,
            tool: Some(ToolDef {
                kind: ToolKind::Igniter,
                tier: 0,
                speed: 1.0,
                max_durability: 64,
                attack_damage: 1.0,
            }),
            armor: None,
            food: None,
            color: [0.72, 0.73, 0.77],
            tile: tex::TILE_IRON_BLOCK,
        });
        add(ItemDef {
            id: ITEM_SHEARS,
            name: "tesoura",
            max_stack: 1,
            places: None,
            tool: Some(ToolDef {
                kind: ToolKind::Shears,
                tier: 0,
                speed: 1.0,
                max_durability: SHEARS_DURABILITY,
                attack_damage: 1.0,
            }),
            armor: None,
            food: None,
            color: [0.72, 0.73, 0.77],
            tile: tex::TILE_IRON_BLOCK,
        });
        add(material(ITEM_ARMADILLO_SCUTE,"escama de tatu",[0.58,0.39,0.28],tex::TILE_ARMADILLO_SCUTE));
        add(ItemDef{id:ITEM_BRUSH,name:"pincel",max_stack:1,places:None,
            tool:Some(ToolDef{kind:ToolKind::Brush,tier:0,speed:1.,max_durability:crate::armadillo::BRUSH_DURABILITY,attack_damage:1.}),
            armor:None,food:None,color:[0.68,0.44,0.24],tile:tex::TILE_BRUSH});
        add(ItemDef{id:ITEM_WOLF_ARMOR,name:"armadura de lobo",max_stack:1,places:None,tool:None,armor:None,food:None,color:[0.62,0.43,0.31],tile:tex::TILE_WOLF_ARMOR_ITEM});
        // Baldes não empilham (clássico: balde cheio é 1; vazio empilha
        // 16 — aqui 16 também, para a troca na mão ser simples).
        for (id, name, max_stack, color, tile) in [
            (ITEM_BUCKET, "balde", 16, [0.72, 0.73, 0.77], tex::TILE_IRON_BLOCK),
            (ITEM_WATER_BUCKET, "balde de agua", 1, [0.25, 0.45, 0.92], tex::TILE_WATER),
            (ITEM_MILK_BUCKET, "balde de leite", 1, [0.90, 0.91, 0.92], tex::TILE_WOOL),
            (ITEM_LAVA_BUCKET, "balde de lava", 1, [0.95, 0.45, 0.12], tex::TILE_LAVA),
        ] {
            add(ItemDef { id, name, max_stack, places: None, tool: None, armor: None, food: None, color, tile });
        }

        // Ferramentas não empilham e têm durabilidade (modelo clássico:
        // madeira 59, pedra 131, ferro 250; velocidade 2/4/6).
        let tool = |id: ItemId,
                    name: &'static str,
                    kind: ToolKind,
                    tier: u8,
                    color: [f32; 3],
                    tile: u16| {
            let (speed, max_durability) = match tier {
                1 => (2.0, 59),
                2 => (4.0, 131),
                3 => (6.0, 250),
                5 => (9.0, 2031), // netherita
                _ => (8.0, 1561), // diamante
            };
            // Dano clássico aproximado: espada 4/5/6, machado 7/9/9,
            // picareta/pá/enxada batem pouco acima da mão (1).
            let attack_damage = match (kind, tier) {
                (ToolKind::Sword, 1) => 4.0,
                (ToolKind::Sword, 2) => 5.0,
                (ToolKind::Sword, 3) => 6.0,
                (ToolKind::Sword, 5) => 8.0,
                (ToolKind::Sword, _) => 7.0,
                (ToolKind::Axe, 1) => 7.0,
                (ToolKind::Axe, 5) => 10.0,
                (ToolKind::Axe, _) => 9.0,
                _ => 2.0,
            };
            ItemDef {
                id,
                name,
                max_stack: 1,
                places: None,
                tool: Some(ToolDef { kind, tier, speed, max_durability, attack_damage }),
            armor: None,
                food: None,
                color,
                tile,
            }
        };
        add(tool(ITEM_WOODEN_PICKAXE, "picareta de madeira", ToolKind::Pickaxe, 1, [0.62, 0.48, 0.28], tex::TILE_PLANKS));
        add(tool(ITEM_WOODEN_AXE, "machado de madeira", ToolKind::Axe, 1, [0.62, 0.48, 0.28], tex::TILE_PLANKS));
        add(tool(ITEM_WOODEN_SHOVEL, "pa de madeira", ToolKind::Shovel, 1, [0.62, 0.48, 0.28], tex::TILE_PLANKS));
        add(tool(ITEM_WOODEN_SWORD, "espada de madeira", ToolKind::Sword, 1, [0.68, 0.54, 0.32], tex::TILE_PLANKS));
        add(tool(ITEM_WOODEN_HOE, "enxada de madeira", ToolKind::Hoe, 1, [0.62, 0.48, 0.28], tex::TILE_PLANKS));
        add(tool(ITEM_STONE_PICKAXE, "picareta de pedra", ToolKind::Pickaxe, 2, [0.52, 0.52, 0.55], tex::TILE_COBBLESTONE));
        add(tool(ITEM_STONE_AXE, "machado de pedra", ToolKind::Axe, 2, [0.52, 0.52, 0.55], tex::TILE_COBBLESTONE));
        add(tool(ITEM_STONE_SHOVEL, "pa de pedra", ToolKind::Shovel, 2, [0.52, 0.52, 0.55], tex::TILE_COBBLESTONE));
        add(tool(ITEM_STONE_SWORD, "espada de pedra", ToolKind::Sword, 2, [0.58, 0.58, 0.62], tex::TILE_COBBLESTONE));
        add(tool(ITEM_STONE_HOE, "enxada de pedra", ToolKind::Hoe, 2, [0.52, 0.52, 0.55], tex::TILE_COBBLESTONE));
        add(tool(ITEM_IRON_PICKAXE, "picareta de ferro", ToolKind::Pickaxe, 3, [0.85, 0.85, 0.88], tex::TILE_STONE));
        add(tool(ITEM_IRON_AXE, "machado de ferro", ToolKind::Axe, 3, [0.85, 0.85, 0.88], tex::TILE_STONE));
        add(tool(ITEM_IRON_SHOVEL, "pa de ferro", ToolKind::Shovel, 3, [0.85, 0.85, 0.88], tex::TILE_STONE));
        add(tool(ITEM_IRON_SWORD, "espada de ferro", ToolKind::Sword, 3, [0.90, 0.90, 0.94], tex::TILE_STONE));
        add(tool(ITEM_IRON_HOE, "enxada de ferro", ToolKind::Hoe, 3, [0.85, 0.85, 0.88], tex::TILE_STONE));
        add(tool(ITEM_DIAMOND_PICKAXE, "picareta de diamante", ToolKind::Pickaxe, 4, [0.45, 0.92, 0.94], tex::TILE_DIAMOND_ORE));
        add(tool(ITEM_DIAMOND_AXE, "machado de diamante", ToolKind::Axe, 4, [0.45, 0.92, 0.94], tex::TILE_DIAMOND_ORE));
        add(tool(ITEM_DIAMOND_SHOVEL, "pa de diamante", ToolKind::Shovel, 4, [0.45, 0.92, 0.94], tex::TILE_DIAMOND_ORE));
        add(tool(ITEM_DIAMOND_SWORD, "espada de diamante", ToolKind::Sword, 4, [0.50, 0.95, 0.96], tex::TILE_DIAMOND_ORE));
        add(tool(ITEM_DIAMOND_HOE, "enxada de diamante", ToolKind::Hoe, 4, [0.45, 0.92, 0.94], tex::TILE_DIAMOND_ORE));

        // Ferramentas de netherita: tier 5 (só via melhoria na mesa
        // de ferraria, sem receita de bancada, como no clássico).
        add(tool(ITEM_NETHERITE_PICKAXE, "picareta de netherita", ToolKind::Pickaxe, 5, [0.35,0.28,0.30], tex::TILE_NETHERITE_PICKAXE));
        add(tool(ITEM_NETHERITE_AXE, "machado de netherita", ToolKind::Axe, 5, [0.35,0.28,0.30], tex::TILE_NETHERITE_AXE));
        add(tool(ITEM_NETHERITE_SHOVEL, "pa de netherita", ToolKind::Shovel, 5, [0.35,0.28,0.30], tex::TILE_NETHERITE_SHOVEL));
        add(tool(ITEM_NETHERITE_SWORD, "espada de netherita", ToolKind::Sword, 5, [0.40,0.32,0.34], tex::TILE_NETHERITE_SWORD));
        add(tool(ITEM_NETHERITE_HOE, "enxada de netherita", ToolKind::Hoe, 5, [0.35,0.28,0.30], tex::TILE_NETHERITE_HOE));

        // Armaduras: pontos, durabilidade e robustez clássicos.
        // (id, nome, slot, pontos, durabilidade, robustez, cor, tile)
        for (id, name, slot, points, max_durability, toughness, color, tile) in [
            (ITEM_IRON_HELMET, "capacete de ferro", ArmorSlot::Helmet, 2, 165, 0.0, [0.85,0.86,0.90], tex::TILE_IRON_BLOCK),
            (ITEM_IRON_CHESTPLATE, "peitoral de ferro", ArmorSlot::Chestplate, 6, 240, 0.0, [0.85,0.86,0.90], tex::TILE_IRON_BLOCK),
            (ITEM_IRON_LEGGINGS, "calca de ferro", ArmorSlot::Leggings, 5, 225, 0.0, [0.85,0.86,0.90], tex::TILE_IRON_BLOCK),
            (ITEM_IRON_BOOTS, "botas de ferro", ArmorSlot::Boots, 2, 195, 0.0, [0.85,0.86,0.90], tex::TILE_IRON_BLOCK),
            // Malha: pontos 2/5/4/1 e durabilidade do ferro (clássico).
            (ITEM_CHAINMAIL_HELMET, "capacete de malha", ArmorSlot::Helmet, 2, 165, 0.0, [0.62,0.64,0.68], tex::TILE_CHAINMAIL_HELMET),
            (ITEM_CHAINMAIL_CHESTPLATE, "peitoral de malha", ArmorSlot::Chestplate, 5, 240, 0.0, [0.62,0.64,0.68], tex::TILE_CHAINMAIL_CHESTPLATE),
            (ITEM_CHAINMAIL_LEGGINGS, "calca de malha", ArmorSlot::Leggings, 4, 225, 0.0, [0.62,0.64,0.68], tex::TILE_CHAINMAIL_LEGGINGS),
            (ITEM_CHAINMAIL_BOOTS, "botas de malha", ArmorSlot::Boots, 1, 195, 0.0, [0.62,0.64,0.68], tex::TILE_CHAINMAIL_BOOTS),
            (ITEM_LEATHER_HELMET, "capuz de couro", ArmorSlot::Helmet, 1, 55, 0.0, [0.62,0.44,0.30], tex::TILE_LEATHER_HELMET),
            (ITEM_LEATHER_CHESTPLATE, "tunica de couro", ArmorSlot::Chestplate, 3, 80, 0.0, [0.62,0.44,0.30], tex::TILE_LEATHER_CHESTPLATE),
            (ITEM_LEATHER_LEGGINGS, "calca de couro", ArmorSlot::Leggings, 2, 75, 0.0, [0.62,0.44,0.30], tex::TILE_LEATHER_LEGGINGS),
            (ITEM_LEATHER_BOOTS, "botas de couro", ArmorSlot::Boots, 1, 65, 0.0, [0.62,0.44,0.30], tex::TILE_LEATHER_BOOTS),
            (ITEM_GOLDEN_HELMET, "capacete de ouro", ArmorSlot::Helmet, 2, 77, 0.0, [0.98,0.85,0.25], tex::TILE_GOLDEN_HELMET),
            (ITEM_GOLDEN_CHESTPLATE, "peitoral de ouro", ArmorSlot::Chestplate, 5, 112, 0.0, [0.98,0.85,0.25], tex::TILE_GOLDEN_CHESTPLATE),
            (ITEM_GOLDEN_LEGGINGS, "calca de ouro", ArmorSlot::Leggings, 3, 105, 0.0, [0.98,0.85,0.25], tex::TILE_GOLDEN_LEGGINGS),
            (ITEM_GOLDEN_BOOTS, "botas de ouro", ArmorSlot::Boots, 1, 91, 0.0, [0.98,0.85,0.25], tex::TILE_GOLDEN_BOOTS),
            (ITEM_DIAMOND_HELMET, "capacete de diamante", ArmorSlot::Helmet, 3, 363, 2.0, [0.35,0.92,0.90], tex::TILE_DIAMOND_HELMET),
            (ITEM_DIAMOND_CHESTPLATE, "peitoral de diamante", ArmorSlot::Chestplate, 8, 528, 2.0, [0.35,0.92,0.90], tex::TILE_DIAMOND_CHESTPLATE),
            (ITEM_DIAMOND_LEGGINGS, "calca de diamante", ArmorSlot::Leggings, 6, 495, 2.0, [0.35,0.92,0.90], tex::TILE_DIAMOND_LEGGINGS),
            (ITEM_DIAMOND_BOOTS, "botas de diamante", ArmorSlot::Boots, 3, 429, 2.0, [0.35,0.92,0.90], tex::TILE_DIAMOND_BOOTS),
            (ITEM_NETHERITE_HELMET, "capacete de netherita", ArmorSlot::Helmet, 3, 407, 3.0, [0.35,0.28,0.30], tex::TILE_NETHERITE_HELMET),
            (ITEM_NETHERITE_CHESTPLATE, "peitoral de netherita", ArmorSlot::Chestplate, 8, 592, 3.0, [0.35,0.28,0.30], tex::TILE_NETHERITE_CHESTPLATE),
            (ITEM_NETHERITE_LEGGINGS, "calca de netherita", ArmorSlot::Leggings, 6, 555, 3.0, [0.35,0.28,0.30], tex::TILE_NETHERITE_LEGGINGS),
            (ITEM_NETHERITE_BOOTS, "botas de netherita", ArmorSlot::Boots, 3, 481, 3.0, [0.35,0.28,0.30], tex::TILE_NETHERITE_BOOTS),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 1,
                places: None,
                tool: None,
                armor: Some(ArmorDef { slot, points, max_durability, toughness }),
                food: None,
                color,
                tile,
            });
        }

        // Espada de ouro: dano da de madeira, durabilidade curta do
        // clássico (32) e velocidade alta; reparo com lingote de ouro.
        add(ItemDef {
            id: ITEM_GOLDEN_SWORD,
            name: "espada de ouro",
            max_stack: 1,
            places: None,
            tool: Some(ToolDef { kind: ToolKind::Sword, tier: 1, speed: 12.0, max_durability: 32, attack_damage: 4.0 }),
            armor: None,
            food: None,
            color: [0.98, 0.85, 0.25],
            tile: tex::TILE_GOLDEN_SWORD,
        });

        add(ItemDef {
            id: ITEM_APPLE,
            name: "maca",
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: Some(FoodDef { hunger: 4, saturation: 2.4 }),
            color: [0.85, 0.18, 0.16],
            tile: tex::TILE_LEAVES,
        });
        add(ItemDef {
            id: ITEM_BREAD,
            name: "pao",
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: Some(FoodDef { hunger: 5, saturation: 6.0 }),
            color: [0.82, 0.62, 0.32],
            tile: tex::TILE_PLANKS,
        });
        let food = |id: ItemId, name: &'static str, hunger: u8, saturation: f32, color: [f32; 3]| ItemDef {
            id,
            name,
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: Some(FoodDef { hunger, saturation }),
            color,
            tile: tex::TILE_PIG,
        };
        add(food(ITEM_RAW_PORK, "porco cru", 3, 1.8, [0.94, 0.62, 0.64]));
        add(food(ITEM_COOKED_PORK, "porco assado", 8, 12.8, [0.72, 0.42, 0.30]));
        add(food(ITEM_ROTTEN_FLESH, "carne podre", 4, 0.8, [0.45, 0.42, 0.28]));
        add(food(ITEM_RAW_CHICKEN, "frango cru", 2, 1.2, [0.91, 0.67, 0.61]));
        add(food(ITEM_COOKED_CHICKEN, "frango assado", 6, 7.2, [0.67, 0.42, 0.25]));
        add(material(ITEM_FEATHER, "pena", [0.92, 0.92, 0.88], tex::TILE_WOOL));
        add(ItemDef {
            id: ITEM_EGG,
            name: "ovo",
            max_stack: 16,
            places: None,
            tool: None,
            armor: None,
            food: None,
            color: [0.96, 0.91, 0.79],
            tile: tex::TILE_WOOL,
        });
        add(ItemDef {
            id: ITEM_CAKE,
            name: "bolo",
            max_stack: 1,
            places: Some(crate::block::CAKE),
            tool: None,
            armor: None,
            food: None, // O bolo só é comido colocado no mundo.
            color: [0.92, 0.78, 0.62],
            tile: tex::TILE_CAKE_TOP,
        });
        add(food(ITEM_RAW_BEEF, "carne bovina crua", 3, 1.8, [0.84, 0.31, 0.30]));
        add(food(ITEM_COOKED_BEEF, "bife", 8, 12.8, [0.59, 0.32, 0.21]));
        add(food(ITEM_RAW_MUTTON, "carneiro cru", 2, 1.2, [0.85, 0.55, 0.52]));
        add(food(ITEM_COOKED_MUTTON, "carneiro assado", 6, 9.6, [0.65, 0.40, 0.30]));
        // Progressão final: pilha de 16 para pérola/olho (clássico),
        // fruta do coro com tile próprio e blocos com places explícito.
        for (id, name, max_stack, color, tile) in [
            (ITEM_LEATHER_HORSE_ARMOR, "armadura de couro para cavalo", 1, [0.61, 0.43, 0.25], tex::TILE_LEATHER_HORSE_ARMOR),
            (ITEM_IRON_HORSE_ARMOR, "armadura de ferro para cavalo", 1, [0.82, 0.84, 0.84], tex::TILE_IRON_HORSE_ARMOR),
            (ITEM_GOLDEN_HORSE_ARMOR, "armadura de ouro para cavalo", 1, [0.88, 0.69, 0.22], tex::TILE_GOLDEN_HORSE_ARMOR),
            (ITEM_DIAMOND_HORSE_ARMOR, "armadura de diamante para cavalo", 1, [0.33, 0.83, 0.81], tex::TILE_DIAMOND_HORSE_ARMOR),
            (ITEM_SHULKER_SHELL, "casco de shulker", 64, [0.65, 0.44, 0.68], tex::TILE_SHULKER_SHELL),
            (ITEM_SHULKER_BOX, "caixa de shulker", 1, [0.62, 0.43, 0.64], tex::TILE_SHULKER_SHELL),
            (ITEM_ENDER_PEARL, "perola do vazio", 16, [0.08, 0.55, 0.50], tex::TILE_ENDER_PEARL),
            (ITEM_BLAZE_ROD, "vara de blaze", 64, [0.98, 0.72, 0.16], tex::TILE_BLAZE_ROD),
            (ITEM_POPPED_CHORUS_FRUIT, "fruta do coro estourada", 64, [0.81, 0.64, 0.76], tex::TILE_POPPED_CHORUS_FRUIT),
            (ITEM_BLAZE_POWDER, "po de blaze", 64, [0.98, 0.62, 0.14], tex::TILE_BLAZE_POWDER),
            (ITEM_EYE_OF_ENDER, "olho do vazio", 16, [0.12, 0.72, 0.60], tex::TILE_EYE_OF_ENDER),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack,
                places: None,
                tool: None,
                armor: None,
                food: None,
                color,
                tile,
            });
        }
        add(ItemDef {
            id: ITEM_CHORUS_FRUIT,
            name: "fruta do coro",
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: Some(FoodDef { hunger: 4, saturation: 2.4 }),
            color: [0.68, 0.44, 0.86],
            tile: tex::TILE_CHORUS_FRUIT,
        });
        for (id, name, max_stack, places, color, tile) in [
            (ITEM_DRAGON_EGG, "ovo do dragao do vazio", 1, crate::block::DRAGON_EGG, [0.12, 0.08, 0.18], tex::TILE_DRAGON_EGG),
            (ITEM_STONE_BRICKS, "tijolos de pedra", 64, crate::block::STONE_BRICKS, [0.48, 0.48, 0.51], tex::TILE_STONE_BRICKS),
            (ITEM_VOID_STONE, "pedra do vazio", 64, crate::block::VOID_STONE, [0.86, 0.84, 0.62], tex::TILE_VOID_STONE),
            (ITEM_INFERNAL_BRICKS, "tijolos infernais", 64, crate::block::INFERNAL_BRICKS, [0.34, 0.16, 0.15], tex::TILE_INFERNAL_BRICKS),
            (ITEM_CHORUS_STEM, "caule do coro", 64, crate::block::CHORUS_STEM, [0.56, 0.42, 0.68], tex::TILE_CHORUS_STEM),
            (ITEM_END_CRYSTAL, "cristal do vazio", 64, crate::block::END_CRYSTAL, [0.82, 0.36, 0.95], tex::TILE_CRYSTAL),
            (ITEM_FINAL_FRAME, "moldura do portal final", 64, crate::block::FINAL_FRAME, [0.28, 0.52, 0.48], tex::TILE_FINAL_FRAME),
            (ITEM_BLAZE_SPAWNER, "gerador de blaze", 64, crate::block::BLAZE_SPAWNER, [0.36, 0.38, 0.44], tex::TILE_BLAZE_SPAWNER),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack,
                places: Some(places),
                tool: None,
                armor: None,
                food: None,
                color,
                tile,
            });
        }
        add(ItemDef {
            id: ITEM_GOLDEN_APPLE,
            name: "maca dourada",
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: Some(FoodDef { hunger: 4, saturation: 9.6 }),
            color: [0.98, 0.78, 0.18],
            tile: tex::TILE_GOLDEN_APPLE,
        });

        add(ItemDef {
            id: ITEM_ENCHANTED_GOLDEN_APPLE,
            name: "maca dourada encantada",
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: Some(FoodDef { hunger: 4, saturation: 9.6 }),
            color: [0.98, 0.78, 0.18],
            // O desenho local do item é resolvido por nome, sem deslocar tiles do mundo.
            tile: tex::TILE_GOLDEN_APPLE,
        });

        // Biomas/clima/estruturas: bloco colocável com places explícito;
        // bola de neve é material (empilha 16, como no clássico).
        for (id, name, places, color, tile) in [
            (ITEM_SNOW_BLOCK, "bloco de neve", crate::block::SNOW_BLOCK, [0.94, 0.96, 0.99], tex::TILE_SNOW),
            (ITEM_ICE, "gelo", crate::block::ICE, [0.62, 0.80, 0.94], tex::TILE_ICE),
            (ITEM_CACTUS, "cacto", crate::block::CACTUS, [0.20, 0.56, 0.22], tex::TILE_CACTUS_SIDE),
            (ITEM_DEAD_BUSH, "arbusto seco", crate::block::DEAD_BUSH, [0.52, 0.40, 0.24], tex::TILE_DEAD_BUSH),
            (ITEM_SPRUCE_LOG, "tronco de pinheiro", crate::block::SPRUCE_LOG, [0.30, 0.22, 0.14], tex::TILE_SPRUCE_LOG_SIDE),
            (ITEM_SPRUCE_LEAVES, "folhas de pinheiro", crate::block::SPRUCE_LEAVES, [0.14, 0.40, 0.22], tex::TILE_SPRUCE_LEAVES),
            (ITEM_DARK_OAK_LOG, "tronco de carvalho escuro", crate::block::DARK_OAK_LOG, [0.27, 0.19, 0.11], tex::TILE_DARK_OAK_LOG_SIDE),
            (ITEM_DARK_OAK_LEAVES, "folhas de carvalho escuro", crate::block::DARK_OAK_LEAVES, [0.19, 0.34, 0.14], tex::TILE_DARK_OAK_LEAVES),
            (ITEM_JUNGLE_LOG, "tronco de selva", crate::block::JUNGLE_LOG, [0.38, 0.28, 0.16], tex::TILE_JUNGLE_LOG_SIDE),
            (ITEM_JUNGLE_LEAVES, "folhas de selva", crate::block::JUNGLE_LEAVES, [0.18, 0.58, 0.18], tex::TILE_JUNGLE_LEAVES),
            (ITEM_ACACIA_LOG, "tronco de acacia", crate::block::ACACIA_LOG, [0.48, 0.38, 0.28], tex::TILE_ACACIA_LOG_SIDE),
            (ITEM_ACACIA_LEAVES, "folhas de acacia", crate::block::ACACIA_LEAVES, [0.42, 0.56, 0.20], tex::TILE_ACACIA_LEAVES),
            (ITEM_SANDSTONE, "arenito", crate::block::SANDSTONE, [0.86, 0.78, 0.56], tex::TILE_SANDSTONE_SIDE),
            (ITEM_TNT, "tnt", crate::block::TNT, [0.86, 0.24, 0.14], tex::TILE_TNT_SIDE),
            (ITEM_PRESSURE_PLATE, "placa de pressao de pedra", crate::block::STONE_PLATE_OFF, [0.58, 0.58, 0.61], tex::TILE_PRESSURE_PLATE),
            (ITEM_CAULDRON, "caldeirao", crate::block::CAULDRON, [0.36, 0.36, 0.39], tex::TILE_CAULDRON_SIDE),
            (ITEM_MOSSY_COBBLESTONE, "pedregulho musgoso", crate::block::MOSSY_COBBLESTONE, [0.40, 0.48, 0.38], tex::TILE_MOSSY_COBBLESTONE),
            (ITEM_SPRUCE_PLANKS, "tabuas de pinheiro", crate::block::SPRUCE_PLANKS, [0.54, 0.40, 0.24], tex::TILE_SPRUCE_PLANKS),
            (ITEM_TALL_GRASS, "grama alta", crate::block::TALL_GRASS, [0.30, 0.62, 0.22], tex::TILE_TALL_GRASS),
            (ITEM_FLOWER, "flor", crate::block::FLOWER, [0.92, 0.30, 0.36], tex::TILE_FLOWER),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 64,
                places: Some(places),
                tool: None,
                armor: None,
                food: None,
                color,
                tile,
            });
        }
        add(ItemDef {
            id: ITEM_SNOWBALL,
            name: "bola de neve",
            max_stack: 16,
            places: None,
            tool: None,
            armor: None,
            food: None,
            color: [0.94, 0.96, 0.99],
            tile: tex::TILE_SNOW,
        });
        add(ItemDef {
            id: ITEM_GUNPOWDER,
            name: "polvora",
            max_stack: 64,
            places: None,
            tool: None,
            armor: None,
            food: None,
            color: [0.32, 0.32, 0.34],
            tile: tex::TILE_GRAVEL,
        });

        // Alquimia: garrafas (vidro empilha, cheia não), ingredientes
        // e comidas da agricultura nova.
        for (id, name, max_stack, color, tile) in [
            (ITEM_GLASS_BOTTLE, "garrafa de vidro", 64, [0.80, 0.92, 0.95], tex::TILE_GLASS_BOTTLE),
            (ITEM_DRAGON_BREATH, "bafo de dragão", 64, [0.72, 0.20, 0.88], tex::TILE_DRAGON_BREATH),
            (ITEM_WATER_BOTTLE, "garrafa com agua", 1, [0.25, 0.45, 0.92], tex::TILE_WATER_BOTTLE),
            (ITEM_NETHER_WART, "verruga infernal", 64, [0.74, 0.16, 0.18], tex::TILE_NETHER_WART_ITEM),
            (ITEM_SPIDER_EYE, "olho de aranha", 64, [0.78, 0.14, 0.16], tex::TILE_SPIDER_EYE),
            (ITEM_FERMENTED_SPIDER_EYE, "olho de aranha fermentado", 64, [0.55, 0.30, 0.55], tex::TILE_FERMENTED_SPIDER_EYE),
            (ITEM_GHAST_TEAR, "lagrima de ghast", 64, [0.88, 0.94, 0.98], tex::TILE_GHAST_TEAR),
            (ITEM_GLISTENING_MELON, "fatia de melancia reluzente", 64, [0.92, 0.40, 0.30], tex::TILE_GLISTENING_MELON),
            (ITEM_CARROT_ON_A_STICK, "cenoura no graveto", 1, [0.75,0.45,0.16], tex::TILE_CARROT_ON_A_STICK),
            (ITEM_RABBIT_FOOT, "pe de coelho", 64, [0.88, 0.82, 0.74], tex::TILE_RABBIT_FOOT),
            (ITEM_RABBIT_HIDE, "pele de coelho", 64, [0.68, 0.48, 0.35], tex::TILE_RABBIT_HIDE),
            (ITEM_PUMPKIN_SEEDS, "sementes de abobora", 64, [0.66, 0.60, 0.36], tex::TILE_PUMPKIN_SEEDS),
            (ITEM_MELON_SEEDS, "sementes de melancia", 64, [0.22, 0.18, 0.12], tex::TILE_MELON_SEEDS),
            (ITEM_MAGMA_CREAM, "creme de magma", 64, [0.92, 0.44, 0.14], tex::TILE_MAGMA_CREAM),
            (ITEM_SLIME_BALL,"bola de slime",64,[0.47,0.77,0.36],tex::TILE_SLIME_BALL),
            (ITEM_PUFFERFISH, "baiacu", 64, [0.85, 0.68, 0.28], tex::TILE_PUFFERFISH),
            (ITEM_STRING, "linha", 64, [0.90, 0.90, 0.88], tex::TILE_STRING),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack,
                places: None,
                tool: None,
                armor: None,
                food: match id {
                    ITEM_SPIDER_EYE => Some(FoodDef { hunger: 2, saturation: 3.2 }),
                    ITEM_PUFFERFISH => Some(FoodDef { hunger: 1, saturation: 0.2 }),
                    _ => None,
                },
                color,
                tile,
            });
        }
        add(ItemDef {
            id: ITEM_FISHING_ROD, name: "vara de pesca", max_stack: 1,
            places: None, tool: None, armor: None, food: None,
            color: [0.55, 0.37, 0.19], tile: tex::TILE_PLANKS,
        });
        for (id, name, hunger, saturation, color, tile) in [
            (ITEM_COD, "bacalhau cru", 2, 0.4, [0.62, 0.66, 0.7], tex::TILE_PUFFERFISH),
            (ITEM_COOKED_COD, "bacalhau assado", 5, 6.0, [0.76, 0.57, 0.38], tex::TILE_COOKED_COD),
            (ITEM_SALMON, "salmão cru", 2, 0.4, [0.72, 0.34, 0.32], tex::TILE_SALMON),
            (ITEM_COOKED_SALMON, "salmão assado", 6, 9.6, [0.77, 0.46, 0.31], tex::TILE_COOKED_SALMON),
            (ITEM_TROPICAL_FISH, "peixe tropical", 1, 0.2, [0.87, 0.42, 0.18], tex::TILE_TROPICAL_FISH),
            (ITEM_CARROT, "cenoura", 3, 3.6, [0.95, 0.52, 0.14], tex::TILE_CARROT_ITEM),
            (ITEM_BEETROOT, "beterraba", 1, 1.2, [0.58,0.17,0.25], tex::TILE_BEETROOT_ITEM),
            (ITEM_POTATO, "batata", 1, 0.6, [0.82, 0.63, 0.37], tex::TILE_POTATO_ITEM),
            (ITEM_BAKED_POTATO, "batata assada", 5, 6.0, [0.80, 0.50, 0.22], tex::TILE_BAKED_POTATO),
            (ITEM_GOLDEN_CARROT, "cenoura dourada", 6, 14.4, [0.98, 0.78, 0.20], tex::TILE_GOLDEN_CARROT),
            (ITEM_MELON_SLICE, "fatia de melancia", 2, 1.2, [0.92, 0.28, 0.32], tex::TILE_MELON_SLICE),
            (ITEM_RAW_RABBIT, "coelho cru", 3, 1.8, [0.88, 0.58, 0.52], tex::TILE_RAW_RABBIT),
            (ITEM_COOKED_RABBIT, "coelho assado", 5, 6.0, [0.62, 0.38, 0.20], tex::TILE_COOKED_RABBIT),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 64,
                places: None,
                tool: None,
                armor: None,
                food: Some(FoodDef { hunger, saturation }),
                color,
                tile,
            });
        }
        for (id, name, block, tile) in [
            (ITEM_PUMPKIN,"abobora",crate::block::PUMPKIN,tex::TILE_PUMPKIN_SIDE),
            (ITEM_CARVED_PUMPKIN,"abobora esculpida",crate::block::CARVED_PUMPKIN_FIRST,tex::TILE_CARVED_PUMPKIN_FACE),
            (ITEM_REPEATER,"repetidor de redstone",crate::block::REPEATER_FIRST,tex::TILE_REDSTONE_TORCH),
            (ITEM_COMPARATOR,"comparador de redstone",crate::block::COMPARATOR_FIRST,tex::TILE_REDSTONE_TORCH),
            (ITEM_JACK_O_LANTERN,"lanterna de abobora",crate::block::JACK_O_LANTERN_FIRST,tex::TILE_JACK_FACE),
        ] {
            add(ItemDef{id,name,max_stack:64,places:Some(block),tool:None,armor:None,food:None,
                color:[0.85,0.48,0.15],tile});
        }
        add(ItemDef {
            id: ITEM_MELON_BLOCK,
            name: "melancia",
            max_stack: 64,
            places: Some(crate::block::MELON_BLOCK),
            tool: None,
            armor: None,
            food: None,
            color: [0.32, 0.64, 0.28],
            tile: tex::TILE_MELON_SIDE,
        });
        // Chefe wither/farol/voo.
        for (id, name, places, color, tile) in [
            (ITEM_WITHER_SKULL, "cranio de wither", Some(crate::block::WITHER_SKULL), [0.16, 0.15, 0.17], tex::TILE_WITHER_SKULL),
            (ITEM_BEACON, "farol", Some(crate::block::BEACON), [0.55, 0.85, 0.92], tex::TILE_BEACON_SIDE),
            (ITEM_GOLD_BLOCK, "bloco de ouro", Some(crate::block::GOLD_BLOCK), [0.98, 0.80, 0.22], tex::TILE_GOLD_BLOCK),
            (ITEM_DIAMOND_BLOCK, "bloco de diamante", Some(crate::block::DIAMOND_BLOCK), [0.45, 0.90, 0.92], tex::TILE_DIAMOND_BLOCK),
            (ITEM_EMERALD_BLOCK, "bloco de esmeralda", Some(crate::block::EMERALD_BLOCK), [0.12, 0.82, 0.42], tex::TILE_EMERALD_BLOCK),
        ] {
            add(ItemDef { id, name, max_stack: 64, places, tool: None, armor: None, food: None, color, tile });
        }
        add(ItemDef { id: ITEM_ENDER_CHEST, name: "baú do Ender", max_stack: 64,
            places: Some(crate::block::ENDER_CHEST), tool: None, armor: None, food: None,
            color: [0.17, 0.25, 0.24], tile: tex::TILE_OBSIDIAN });
        add(ItemDef { id: ITEM_DRAGON_HEAD, name: "cabeça de dragão", max_stack: 64,
            places: Some(crate::block::DRAGON_HEAD), tool: None, armor: None, food: None,
            color: [0.23,0.16,0.28], tile: tex::TILE_DRAGON_FACE });
        add(ItemDef { id: ITEM_CHORUS_FLOWER, name: "flor do coro", max_stack: 64,
            places: Some(crate::block::CHORUS_FLOWER), tool: None, armor: None, food: None,
            color: [0.72, 0.56, 0.86], tile: tex::TILE_CHORUS_FLOWER });
        add(material(ITEM_PHANTOM_MEMBRANE, "membrana de phantom", [0.76, 0.75, 0.61], tex::TILE_BONE_MEAL));
        add(material(ITEM_NETHER_STAR, "estrela do vazio", [0.72, 0.98, 1.0], tex::TILE_NETHER_STAR));
        add(material(ITEM_FIREWORK_ROCKET, "foguete de papel", [0.88, 0.30, 0.24], tex::TILE_FIREWORK));
        add(material(ITEM_BONE, "osso", [0.92, 0.90, 0.82], tex::TILE_BONE));
        add(material(ITEM_ARROW, "flecha", [0.76, 0.64, 0.47], tex::TILE_ARROW));
        add(material(ITEM_BONE_MEAL, "farinha de osso", [0.89, 0.87, 0.82], tex::TILE_BONE_MEAL));
        add(ItemDef {
            id: ITEM_BOW, name: "arco", max_stack: 1, places: None,
            tool: None, armor: None, food: None,
            color: [0.55, 0.35, 0.21], tile: tex::TILE_BOW,
        });
        // Élitros: peça de peito sem pontos de armadura, durabilidade
        // clássica aproximada; o desgaste é por segundo planando.
        add(ItemDef {
            id: ITEM_ELYTRA,
            name: "elitros",
            max_stack: 1,
            places: None,
            tool: None,
            armor: Some(ArmorDef { slot: ArmorSlot::Chestplate, points: 0, max_durability: 432, toughness: 0.0 }),
            food: None,
            color: [0.62, 0.68, 0.78],
            tile: tex::TILE_ELYTRA,
        });
        // Poções (faixa 500+): uma variante por ID, sem empilhar. O
        // nome da tabela é o tipo; variante/arremessável aparecem no
        // nome completo de `alchemy::PotionSpec::name` na interface.
        const POTION_NAMES: [&str; 14] = [
            "garrafa com agua", "pocao estranha", "pocao de cura", "pocao de dano",
            "pocao de regeneracao", "pocao de forca", "pocao de velocidade",
            "pocao de resistencia ao fogo", "pocao de visao noturna",
            "pocao de respiracao aquatica", "pocao de fraqueza", "pocao de veneno",
            "pocao de lentidao", "pocao de salto",
        ];
        const SPLASH_NAMES: [&str; 14] = [
            "garrafa arremessavel com agua", "pocao arremessavel estranha",
            "pocao arremessavel de cura", "pocao arremessavel de dano",
            "pocao arremessavel de regeneracao", "pocao arremessavel de forca",
            "pocao arremessavel de velocidade", "pocao arremessavel de resistencia ao fogo",
            "pocao arremessavel de visao noturna", "pocao arremessavel de respiracao aquatica",
            "pocao arremessavel de fraqueza", "pocao arremessavel de veneno",
            "pocao arremessavel de lentidao", "pocao arremessavel de salto",
        ];
        for spec in crate::alchemy::all_potions() {
            let id = crate::alchemy::potion_item(spec);
            if id == ITEM_WATER_BOTTLE {
                continue; // já registrada acima
            }
            // Mestre tartaruga mora na faixa 2604..=2609 (tile e
            // nome próprios); o resto segue a grade 500+.
            let (tile, name) = if spec.kind == crate::alchemy::PotionKind::MestreTartaruga {
                (if spec.splash { tex::TILE_TURTLE_POTION_SPLASH } else { tex::TILE_TURTLE_POTION },
                 if spec.splash { "pocao arremessavel do mestre tartaruga" }
                 else { "pocao do mestre tartaruga" })
            } else {
                let kind_idx = ((spec.item_id().0 - crate::alchemy::POTION_ID_BASE) / 6) as usize;
                (tex::TILE_POTION_BASE + kind_idx as u16 + if spec.splash { 14 } else { 0 },
                 if spec.splash { SPLASH_NAMES[kind_idx] } else { POTION_NAMES[kind_idx] })
            };
            add(ItemDef {
                id,
                name,
                max_stack: 1,
                places: None,
                tool: None,
                armor: None,
                food: None,
                color: spec.color(),
                tile,
            });
        }
        // Novos minérios (584..593, append-only): cor/tile espelham o
        // bloco; `places` explícito (número do item != do bloco).
        for (id, name, places, color, tile) in [
            (ITEM_EMERALD_ORE, "minerio de esmeralda", crate::block::EMERALD_ORE, [0.42, 0.62, 0.48], tex::TILE_EMERALD_ORE),
            (ITEM_DEEPSLATE_COAL_ORE, "minerio de carvao de ardosia", crate::block::DEEPSLATE_COAL_ORE, [0.24, 0.24, 0.27], tex::TILE_DEEPSLATE_COAL_ORE),
            (ITEM_DEEPSLATE_COPPER_ORE, "minerio de cobre de ardosia", crate::block::DEEPSLATE_COPPER_ORE, [0.42, 0.34, 0.30], tex::TILE_DEEPSLATE_COPPER_ORE),
            (ITEM_DEEPSLATE_IRON_ORE, "minerio de ferro de ardosia", crate::block::DEEPSLATE_IRON_ORE, [0.45, 0.40, 0.37], tex::TILE_DEEPSLATE_IRON_ORE),
            (ITEM_DEEPSLATE_GOLD_ORE, "minerio de ouro de ardosia", crate::block::DEEPSLATE_GOLD_ORE, [0.50, 0.44, 0.26], tex::TILE_DEEPSLATE_GOLD_ORE),
            (ITEM_DEEPSLATE_LAPIS_ORE, "minerio de lapis de ardosia", crate::block::DEEPSLATE_LAPIS_ORE, [0.28, 0.32, 0.52], tex::TILE_DEEPSLATE_LAPIS_ORE),
            (ITEM_DEEPSLATE_REDSTONE_ORE, "minerio de redstone de ardosia", crate::block::DEEPSLATE_REDSTONE_ORE, [0.45, 0.24, 0.24], tex::TILE_DEEPSLATE_REDSTONE_ORE),
            (ITEM_DEEPSLATE_DIAMOND_ORE, "minerio de diamante de ardosia", crate::block::DEEPSLATE_DIAMOND_ORE, [0.36, 0.54, 0.55], tex::TILE_DEEPSLATE_DIAMOND_ORE),
            (ITEM_DEEPSLATE_EMERALD_ORE, "minerio de esmeralda de ardosia", crate::block::DEEPSLATE_EMERALD_ORE, [0.30, 0.52, 0.38], tex::TILE_DEEPSLATE_EMERALD_ORE),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 64,
                places: Some(places),
                tool: None,
                armor: None,
                food: None,
                color,
                tile,
            });
        }

        // Blocos faltantes (593..599, v12): cor/tile espelham o
        // bloco; `places` na variante canônica.
        for (id, name, places, color, tile) in [
            (ITEM_OAK_FENCE, "cerca de carvalho", crate::block::OAK_FENCE, [0.72, 0.58, 0.34], tex::TILE_PLANKS),
            (ITEM_COBBLESTONE_WALL, "muro de pedregulho", crate::block::COBBLESTONE_WALL, [0.45, 0.45, 0.47], tex::TILE_COBBLESTONE),
            (ITEM_OAK_FENCE_GATE, "portao de carvalho", crate::block::FENCE_GATE_CLOSED, [0.72, 0.58, 0.34], tex::TILE_PLANKS),
            (ITEM_OAK_TRAPDOOR, "alcapao de carvalho", crate::block::TRAPDOOR_BOTTOM_CLOSED, [0.66, 0.50, 0.28], tex::TILE_OAK_TRAPDOOR),
            (ITEM_LANTERN, "lanterna", crate::block::LANTERN, [0.95, 0.72, 0.35], tex::TILE_LANTERN),
            (ITEM_RAIL, "trilho", crate::block::RAIL, [0.55, 0.52, 0.50], tex::TILE_RAIL),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 64,
                places: Some(places),
                tool: None,
                armor: None,
                food: None,
                color,
                tile,
            });
        }

        add(material(ITEM_IRON_NUGGET, "pepita de ferro", [0.85, 0.85, 0.88], tex::TILE_STONE));

        for color in crate::dye_palette::DyeColor::ALL {
            let art=color.art();
            add(material(color.dye(),art.dye_name,color.rgb(),color.tile()));
            if color!=crate::dye_palette::DyeColor::White {
                add(ItemDef{places:Some(color.block()),..material(color.wool(),art.wool_name,color.rgb(),color.tile())});
            }
        }
        add(ItemDef{places:Some(crate::block::DANDELION),..material(crate::dye_palette::DANDELION_ITEM,
            "dente-de-leao",[0.82,0.74,0.16],tex::TILE_DANDELION)});
        add(material(crate::dye_palette::COCOA_BEANS_ITEM,"graos de cacau",[0.48,0.28,0.12],tex::TILE_COCOA_BEANS));
        #[cfg(feature="experimental-jukebox")]
        {
            add(ItemDef{places:Some(crate::jukebox::JUKEBOX_BLOCK),..material(
                crate::jukebox::JUKEBOX_ITEM,"toca-discos",[0.55,0.43,0.33],tex::TILE_JUKEBOX_TOP)});
            for (i,&label) in crate::jukebox::DISC_LABELS.iter().enumerate(){
                add(ItemDef{max_stack:1,..material(ItemId(crate::jukebox::DISC_FIRST+i as u16),
                    label,[0.25,0.25,0.25],tex::TILE_JUKEBOX_DISC_FIRST+i as u16)});
            }
        }

        for (kind,name,tile) in [(crate::dispenser::Kind::Dropper,"ejetor",tex::TILE_DROPPER_FRONT),(crate::dispenser::Kind::Dispenser,"dispensador",tex::TILE_DISPENSER_FRONT)]{
            add(ItemDef{places:Some(crate::dispenser::block(crate::dispenser::State{kind,facing:0,triggered:false})),..material(crate::dispenser::item(kind),name,[0.5;3],tile)});
        }
        add(ItemDef{places:Some(crate::observer::FIRST),..material(ITEM_OBSERVER,"observador",[0.48,0.48,0.49],tex::TILE_OBSERVER_FRONT)});
        add(material(ITEM_PAINTING,"quadro",[0.67,0.49,0.31],tex::TILE_PAINTING_ITEM));
        for (i,d) in crate::tipped_arrow::DEFS.iter().enumerate(){
            if d.kind.is_instant(){continue;}
            let color=crate::tipped_arrow::color_index(d.kind).unwrap();
            add(material(ItemId(crate::tipped_arrow::FIRST+i as u16),d.name,crate::tipped_arrow::color(d.kind).unwrap().map(|v|v as f32/255.),tex::TILE_TIPPED_ARROW_FIRST+color));
        }
        for id in crate::lingering::ids(){
            let d=crate::lingering::definition(id).unwrap();let name=crate::lingering::name(id).unwrap();
            add(ItemDef{max_stack:1,..material(id,name,crate::tipped_arrow::color(d.kind).unwrap().map(|v|v as f32/255.),tex::TILE_LINGERING_FIRST+crate::tipped_arrow::color_index(d.kind).unwrap())});
        }
        #[cfg(feature="qa-masmorra")]
        {
            use crate::masmorra as m;
            for (i,&name) in m::NOMES.iter().enumerate(){
                let id=m::infestada(i);
                add(block_item(ItemId(id.0),name,[0.5;3],m::textura(i)));
            }
            add(material(m::ETIQUETA,"Etiqueta",[0.9,0.75,0.4],m::tile(3)));
        }
        #[cfg(feature="qa-tridente")]
        add(ItemDef{id:crate::tridente::ITEM_TRIDENTE,name:"tridente",max_stack:1,
            places:None,tool:Some(ToolDef{kind:ToolKind::Sword,tier:4,speed:1.,
                max_durability:crate::tridente::DURABILIDADE,
                attack_damage:crate::tridente::DANO_MELEE}),
            armor:None,food:None,color:[0.22,0.83,0.78],tile:crate::tridente::tile()});
        if crate::block::qa_redstone_block_enabled(){
            add(ItemDef{places:Some(crate::block::REDSTONE_BLOCK),..material(ITEM_REDSTONE_BLOCK,"bloco de redstone",[0.68,0.06,0.08],tex::TILE_REDSTONE_BLOCK)});
        }
        #[cfg(feature="qa-camaras")]
        {
            use crate::camara_desafio as cd;
            for i in (0..83).filter(|&i| cd::fechado(i) == i) {
                add(ItemDef { places: Some(crate::block::BlockId(cd::BASE + i)),
                    ..material(ItemId(cd::BASE + i), cd::nome(i), [0.55;3], cd::tile(i)) });
            }
            for (i, name) in cd::ITENS.into_iter().enumerate() {
                let id = ItemId(cd::CHAVE.0 + i as u16);
                // ID CAM1 legado continua legível, mas usa a mesma
                // identidade/material/arte local da vara de brisa nativa.
                if id == cd::HASTE {
                    add(material(id,"vara de brisa",[0.78,0.84,0.92],tex::TILE_BREEZE_ROD));
                    continue;
                }
                add(ItemDef {
                    tool: (id == cd::MACA).then_some(ToolDef {
                        kind: ToolKind::Sword, tier: 3, speed: 1., max_durability: 500, attack_damage: 6.,
                    }),
                    max_stack: if id == cd::MACA { 1 } else { 64 },
                    ..material(id, name, [0.7;3], cd::tile(86 + i as u16)) });
            }
        }
        // Cavernas especiais: fragmento/luneta e blocos colocáveis.
        add(material(ITEM_AMETHYST_SHARD,"fragmento de ametista",[0.66,0.48,0.95],tex::TILE_AMETHYST_SHARD));
        add(ItemDef{max_stack:1,..material(ITEM_SPYGLASS,"luneta",[0.62,0.44,0.72],tex::TILE_SPYGLASS)});
        for (id,name,places,color,tile) in [
            (ITEM_SMOOTH_BASALT,"basalto liso",crate::cavernas::SMOOTH_BASALT,[0.30,0.29,0.33],tex::TILE_SMOOTH_BASALT_SIDE),
            (ITEM_CALCITE,"calcita",crate::cavernas::CALCITE,[0.90,0.88,0.84],tex::TILE_CALCITE),
            (ITEM_AMETHYST_BLOCK,"bloco de ametista",crate::cavernas::AMETHYST_BLOCK,[0.52,0.36,0.78],tex::TILE_AMETHYST_BLOCK),
            (ITEM_TINTED_GLASS,"vidro fume",crate::cavernas::TINTED_GLASS,[0.16,0.12,0.22],tex::TILE_TINTED_GLASS),
            (ITEM_DRIPSTONE_BLOCK,"bloco de gotejamento",crate::cavernas::DRIPSTONE_BLOCK,[0.55,0.44,0.36],tex::TILE_DRIPSTONE_BLOCK),
            (ITEM_POINTED_DRIPSTONE,"gotejamento pontiagudo",crate::cavernas::Pointed{up:true,thickness:crate::cavernas::Thickness::Tip}.id(),[0.58,0.47,0.38],tex::TILE_POINTED_FIRST),
            (ITEM_MOSS_BLOCK,"bloco de musgo",crate::cavernas::MOSS_BLOCK,[0.30,0.52,0.18],tex::TILE_MOSS_BLOCK),
            (ITEM_MOSS_CARPET,"tapete de musgo",crate::cavernas::MOSS_CARPET,[0.30,0.52,0.18],tex::TILE_MOSS_CARPET),
            (ITEM_ROOTED_DIRT,"terra enraizada",crate::cavernas::ROOTED_DIRT,[0.50,0.38,0.26],tex::TILE_ROOTED_DIRT),
            (ITEM_HANGING_ROOTS,"raizes pendentes",crate::cavernas::HANGING_ROOTS,[0.45,0.38,0.26],tex::TILE_HANGING_ROOTS),
            (ITEM_AZALEA,"azaleia",crate::cavernas::AZALEA,[0.32,0.55,0.24],tex::TILE_AZALEA_TOP),
            (ITEM_FLOWERING_AZALEA,"azaleia florida",crate::cavernas::FLOWERING_AZALEA,[0.70,0.42,0.52],tex::TILE_FLOWERING_AZALEA_TOP),
            (ITEM_AZALEA_LEAVES,"folhas de azaleia",crate::cavernas::AZALEA_LEAVES,[0.32,0.55,0.24],tex::TILE_AZALEA_LEAVES),
            (ITEM_FLOWERING_AZALEA_LEAVES,"folhas de azaleia florida",crate::cavernas::FLOWERING_AZALEA_LEAVES,[0.70,0.42,0.52],tex::TILE_FLOWERING_AZALEA_LEAVES),
            (ITEM_BIG_DRIPLEAF,"folha grande",crate::cavernas::BigDripleaf{facing:0,tilt:0}.id(),[0.28,0.55,0.20],tex::TILE_BIG_DRIPLEAF_TOP),
            (ITEM_SMALL_DRIPLEAF,"folha pequena",crate::cavernas::SmallDripleaf{facing:0,upper:false}.id(),[0.28,0.55,0.20],tex::TILE_SMALL_DRIPLEAF_TOP),
            (ITEM_SPORE_BLOSSOM,"flor de esporos",crate::cavernas::SPORE_BLOSSOM,[0.80,0.45,0.62],tex::TILE_SPORE_BLOSSOM),
            (ITEM_AMETHYST_CLUSTER,"aglomerado de ametista",crate::cavernas::Bud{stage:3,facing:4}.id(),[0.66,0.48,0.95],tex::TILE_AMETHYST_BUD_FIRST+3),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        // Bastião: blocos colocáveis de pedra negra/basalto e a
        // lanterna de alma (em pé; a casca pendura ao clicar embaixo).
        for (id,name,places,color,tile) in [
            (ITEM_BLACKSTONE,"pedra negra",crate::bastiao::BLACKSTONE,[0.14,0.13,0.16],tex::TILE_BLACKSTONE),
            (ITEM_POLISHED_BLACKSTONE,"pedra negra polida",crate::bastiao::POLISHED_BLACKSTONE,[0.19,0.18,0.22],tex::TILE_POLISHED_BLACKSTONE),
            (ITEM_POLISHED_BLACKSTONE_BRICKS,"tijolos de pedra negra polida",crate::bastiao::POLISHED_BLACKSTONE_BRICKS,[0.19,0.18,0.22],tex::TILE_POLISHED_BLACKSTONE_BRICKS),
            (ITEM_CRACKED_POLISHED_BLACKSTONE_BRICKS,"tijolos lascados de pedra negra polida",crate::bastiao::CRACKED_POLISHED_BLACKSTONE_BRICKS,[0.17,0.16,0.20],tex::TILE_CRACKED_POLISHED_BLACKSTONE_BRICKS),
            (ITEM_CHISELED_POLISHED_BLACKSTONE,"pedra negra polida entalhada",crate::bastiao::CHISELED_POLISHED_BLACKSTONE,[0.18,0.17,0.21],tex::TILE_CHISELED_POLISHED_BLACKSTONE),
            (ITEM_BASALT,"basalto",crate::bastiao::BASALT,[0.21,0.20,0.24],tex::TILE_BASALT_SIDE),
            (ITEM_GILDED_BLACKSTONE,"pedra negra dourada",crate::bastiao::GILDED_BLACKSTONE,[0.30,0.24,0.14],tex::TILE_GILDED_BLACKSTONE),
            (ITEM_SOUL_LANTERN,"lanterna de alma",crate::bastiao::SOUL_LANTERN,[0.35,0.85,0.85],tex::TILE_SOUL_LANTERN),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        // Monumento oceânico: blocos colocáveis + fragmento/cristais.
        for (id,name,places,color,tile) in [
            (ITEM_PRISMARINE,"prismarina",crate::monumento::PRISMARINE,[0.36,0.62,0.58],tex::TILE_PRISMARINE),
            (ITEM_PRISMARINE_BRICKS,"tijolos de prismarina",crate::monumento::PRISMARINE_BRICKS,[0.30,0.58,0.54],tex::TILE_PRISMARINE_BRICKS),
            (ITEM_DARK_PRISMARINE,"prismarina escura",crate::monumento::DARK_PRISMARINE,[0.20,0.42,0.40],tex::TILE_DARK_PRISMARINE),
            (ITEM_SEA_LANTERN,"lanterna do mar",crate::monumento::SEA_LANTERN,[0.72,0.88,0.86],tex::TILE_SEA_LANTERN),
            (ITEM_SPONGE,"esponja",crate::monumento::SPONGE,[0.82,0.78,0.36],tex::TILE_SPONGE),
            (ITEM_WET_SPONGE,"esponja molhada",crate::monumento::WET_SPONGE,[0.62,0.60,0.30],tex::TILE_WET_SPONGE),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(material(ITEM_PRISMARINE_SHARD,"fragmento de prismarina",[0.42,0.70,0.64],tex::TILE_PRISMARINE_SHARD));
        add(material(ITEM_PRISMARINE_CRYSTALS,"cristais de prismarina",[0.62,0.88,0.84],tex::TILE_PRISMARINE_CRYSTALS));
        // Mansão da floresta: madeira escura colocável + totem.
        for (id,name,places,color,tile) in [
            (ITEM_DARK_OAK_PLANKS,"tabuas de carvalho escuro",crate::mansao::DARK_OAK_PLANKS,[0.29,0.19,0.10],tex::TILE_DARK_OAK_PLANKS_MANSION),
            (ITEM_DARK_OAK_STAIRS,"escada de carvalho escuro",crate::mansao::dark_oak_stairs(0),[0.29,0.19,0.10],tex::TILE_DARK_OAK_PLANKS_MANSION),
            (ITEM_DARK_OAK_SLAB,"laje de carvalho escuro",crate::mansao::dark_oak_slab(0),[0.29,0.19,0.10],tex::TILE_DARK_OAK_PLANKS_MANSION),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(ItemDef{max_stack:1,..material(ITEM_TOTEM,"totem da imortalidade",[0.85,0.68,0.25],tex::TILE_TOTEM)});
        // Estruturas menores: blocos colocáveis + besta/coração do mar.
        for (id,name,places,color,tile) in [
            (ITEM_IRON_BARS,"grades de ferro",crate::estruturas_menores::IRON_BARS,[0.55,0.57,0.60],tex::TILE_IRON_BARS),
            (ITEM_CRYING_OBSIDIAN,"obsidiana chorosa",crate::estruturas_menores::CRYING_OBSIDIAN,[0.16,0.10,0.30],tex::TILE_CRYING_OBSIDIAN),
            (ITEM_MOSSY_STONE_BRICKS,"tijolos de pedra musgosos",crate::estruturas_menores::MOSSY_STONE_BRICKS,[0.42,0.50,0.40],tex::TILE_MOSSY_STONE_BRICKS),
            (ITEM_CHISELED_STONE_BRICKS,"tijolos de pedra entalhados",crate::estruturas_menores::CHISELED_STONE_BRICKS,[0.48,0.48,0.48],tex::TILE_CHISELED_STONE_BRICKS),
            (ITEM_DARK_OAK_PLANKS_MINOR,"tabuas de carvalho escuro",crate::mansao::DARK_OAK_PLANKS,[0.29,0.19,0.10],tex::TILE_DARK_OAK_PLANKS_MANSION),
            (ITEM_OMINOUS_BANNER,"estandarte dos saqueadores",crate::estruturas_menores::OMINOUS_BANNER,[0.75,0.72,0.66],tex::TILE_OMINOUS_BANNER),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(material(ITEM_CROSSBOW,"besta",[0.45,0.34,0.22],tex::TILE_CROSSBOW));
        add(material(ITEM_HEART_OF_THE_SEA,"coracao do mar",[0.20,0.55,0.85],tex::TILE_HEART_OF_THE_SEA));
        // Mobs novos + jardim pálido: blocos colocáveis e sementes
        // antigas que o farejador escava (plantam em terra arada).
        for (id,name,places,color,tile) in [
            (ITEM_PALE_OAK_LOG,"tronco de carvalho palido",crate::mobs_novos::PALE_OAK_LOG,[0.72,0.69,0.64],tex::TILE_PALE_OAK_LOG_SIDE),
            (ITEM_PALE_OAK_LEAVES,"folhas de carvalho palido",crate::mobs_novos::PALE_OAK_LEAVES,[0.58,0.64,0.55],tex::TILE_PALE_OAK_LEAVES),
            (ITEM_PALE_OAK_PLANKS,"tabuas de carvalho palido",crate::mobs_novos::PALE_OAK_PLANKS,[0.76,0.71,0.62],tex::TILE_PALE_OAK_PLANKS),
            (ITEM_PALE_MOSS_BLOCK,"bloco de musgo palido",crate::mobs_novos::PALE_MOSS_BLOCK,[0.55,0.62,0.50],tex::TILE_PALE_MOSS),
            (ITEM_CREAKING_HEART,"coracao de creaking",crate::mobs_novos::CREAKING_HEART,[0.85,0.55,0.18],tex::TILE_CREAKING_HEART),
            (ITEM_SNIFFER_EGG,"ovo de farejador",crate::mobs_novos::sniffer_egg(0),[0.42,0.72,0.62],tex::TILE_SNIFFER_EGG),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(material(ITEM_TORCHFLOWER_SEEDS,"sementes de flor-tocha",[0.85,0.45,0.18],tex::TILE_TORCHFLOWER_SEEDS));
        add(material(ITEM_TORCHFLOWER,"flor-tocha",[0.92,0.48,0.16],tex::TILE_TORCHFLOWER));
        add(material(ITEM_PITCHER_POD,"vagem de jarro",[0.35,0.62,0.55],tex::TILE_PITCHER_POD));
        add(material(ITEM_PITCHER_PLANT,"planta-jarro",[0.40,0.68,0.62],tex::TILE_PITCHER_PLANT));
        // Estruturas restantes: blocos colocáveis + mapa do tesouro
        // (item do baú de mapa do naufrágio; sem renderização de
        // mapa ainda) e concha de náutilo (ruínas/afogado).
        for (id,name,places,color,tile) in [
            (ITEM_CHISELED_SANDSTONE,"arenito entalhado",crate::estruturas_restantes::CHISELED_SANDSTONE,[0.85,0.76,0.55],tex::TILE_CHISELED_SANDSTONE),
            (ITEM_CUT_SANDSTONE,"arenito cortado",crate::estruturas_restantes::CUT_SANDSTONE,[0.85,0.76,0.55],tex::TILE_CUT_SANDSTONE),
            (ITEM_SMOOTH_SANDSTONE,"arenito liso",crate::estruturas_restantes::SMOOTH_SANDSTONE,[0.88,0.79,0.58],tex::TILE_SMOOTH_SANDSTONE),
            (ITEM_PACKED_ICE,"gelo compactado",crate::estruturas_restantes::PACKED_ICE,[0.55,0.72,0.92],tex::TILE_PACKED_ICE),
            (ITEM_RED_CARPET,"tapete vermelho",crate::estruturas_restantes::RED_CARPET,[0.68,0.14,0.12],tex::TILE_RED_CARPET),
            (ITEM_BONE_BLOCK,"bloco de ossos",crate::estruturas_restantes::BONE_BLOCK,[0.90,0.86,0.72],tex::TILE_BONE_BLOCK),
            (ITEM_CRACKED_STONE_BRICKS,"tijolos de pedra lascados",crate::estruturas_restantes::CRACKED_STONE_BRICKS,[0.50,0.50,0.52],tex::TILE_CRACKED_STONE_BRICKS),
            (ITEM_ORANGE_TERRACOTTA,"terracota laranja",crate::estruturas_restantes::ORANGE_TERRACOTTA,[0.72,0.42,0.22],tex::TILE_ORANGE_TERRACOTTA),
            (ITEM_BLUE_TERRACOTTA,"terracota azul",crate::estruturas_restantes::BLUE_TERRACOTTA,[0.30,0.34,0.52],tex::TILE_BLUE_TERRACOTTA),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(ItemDef{max_stack:1,..material(ITEM_TREASURE_MAP,"mapa do tesouro",[0.88,0.80,0.60],tex::TILE_TREASURE_MAP)});
        add(material(ITEM_NAUTILUS_SHELL,"concha de nautilo",[0.92,0.86,0.74],tex::TILE_NAUTILUS_SHELL));
        // Arqueologia: fragmentos (motivo próprio por tile), vaso
        // decorado e blocos de lama/terracota colocáveis, e o resto
        // do saque (ensopado, disco, moldes, vela, trela).
        for (i,(name,_)) in crate::arqueologia::SHERDS.iter().enumerate() {
            add(material(ItemId(ITEM_SHERD_FIRST.0+i as u16),name,
                [0.72,0.48,0.34],tex::TILE_SHERD_FIRST+i as u16));
        }
        for (id,name,places,color,tile) in [
            (ITEM_DECORATED_POT,"vaso decorado",crate::arqueologia::DECORATED_POT,[0.72,0.48,0.34],tex::TILE_DECORATED_POT_SIDE),
            (ITEM_MUD_BRICKS,"tijolos de lama",crate::arqueologia::MUD_BRICKS,[0.55,0.44,0.36],tex::TILE_MUD_BRICKS),
            (ITEM_PACKED_MUD,"lama compactada",crate::arqueologia::PACKED_MUD,[0.52,0.42,0.34],tex::TILE_PACKED_MUD),
            (ITEM_TERRACOTTA,"terracota",crate::arqueologia::TERRACOTTA,[0.60,0.42,0.34],tex::TILE_TERRACOTTA),
            (ITEM_COARSE_DIRT,"terra grossa",crate::arqueologia::COARSE_DIRT,[0.50,0.38,0.26],tex::TILE_COARSE_DIRT),
            (ITEM_MUD,"lama",crate::arqueologia::MUD,[0.42,0.34,0.28],tex::TILE_MUD),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(ItemDef{max_stack:1,food:Some(FoodDef{hunger:6,saturation:7.2}),..material(ITEM_SUSPICIOUS_STEW,"ensopado suspeito",[0.62,0.48,0.30],tex::TILE_SUSPICIOUS_STEW)});
        add(ItemDef{max_stack:1,..material(ITEM_RELIC_DISC,"disco relic",[0.30,0.55,0.62],tex::TILE_RELIC_DISC)});
        for (i,(id,name)) in [
            (ITEM_TRIM_WAYFINDER,"molde de enfeite desbravador"),
            (ITEM_TRIM_RAISER,"molde de enfeite criador"),
            (ITEM_TRIM_SHAPER,"molde de enfeite moldador"),
            (ITEM_TRIM_HOST,"molde de enfeite anfitriao"),
        ].into_iter().enumerate() {
            add(ItemDef{max_stack:1,..material(id,name,[0.78,0.72,0.62],tex::TILE_TRIM_FIRST+i as u16)});
        }
        add(ItemDef{places:Some(crate::vela_corda::candle_block(1,false)),
            ..material(ITEM_CANDLE,"vela",[0.92,0.86,0.72],tex::TILE_CANDLE)});
        add(material(ITEM_LEAD,"trela",[0.62,0.50,0.36],tex::TILE_LEAD));
        // Mobs restantes: chifre que a cabra perde batendo na
        // pedra (toca com botão direito) e balde de axolote.
        add(ItemDef{max_stack:1,..material(ITEM_GOAT_HORN,"chifre de cabra",[0.82,0.76,0.62],tex::TILE_GOAT_HORN)});
        add(ItemDef{max_stack:1,..material(ITEM_AXOLOTL_BUCKET,"balde de axolote",[0.92,0.62,0.72],tex::TILE_AXOLOTL_BUCKET)});
        // Ferraria (2100s): mesa, cadeia da netherita e moldes.
        // Armadura/ferramentas de netherita e conjuntos novos estão
        // junto das outras armaduras/ferramentas acima.
        for (id,name,places,color,tile) in [
            (ITEM_SMITHING_TABLE,"mesa de ferraria",crate::ferraria::SMITHING_TABLE,[0.42,0.34,0.30],tex::TILE_SMITHING_TABLE_FRONT),
            (ITEM_ANCIENT_DEBRIS,"detritos antigos",crate::ferraria::ANCIENT_DEBRIS,[0.42,0.30,0.26],tex::TILE_ANCIENT_DEBRIS),
            (ITEM_COPPER_BLOCK,"bloco de cobre",crate::cobre::bloco(0),[0.85,0.48,0.32],tex::TILE_COPPER_BLOCK),
            (ITEM_DEEPSLATE_COBBLED,"pedra profunda lascada",crate::ferraria::DEEPSLATE_COBBLED,[0.30,0.30,0.34],tex::TILE_DEEPSLATE_COBBLED),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(material(ITEM_NETHERITE_SCRAP,"fragmento de netherita",[0.45,0.34,0.30],tex::TILE_NETHERITE_SCRAP));
        add(material(ITEM_NETHERITE_INGOT,"lingote de netherita",[0.35,0.28,0.30],tex::TILE_NETHERITE_INGOT));
        add(material(ITEM_BREEZE_ROD,"vara de brisa",[0.78,0.84,0.92],tex::TILE_BREEZE_ROD));
        // Moldes: melhoria + os 14 padrões que faltavam (os outros 4
        // são os das ruínas de trilha, registrados acima).
        for (i,(id,name)) in [
            (ITEM_TRIM_NETHERITE_UPGRADE,"molde de melhoria de netherita"),
            (ITEM_TRIM_COAST,"molde de enfeite costa"),
            (ITEM_TRIM_DUNE,"molde de enfeite dunas"),
            (ITEM_TRIM_EYE,"molde de enfeite olho"),
            (ITEM_TRIM_SILENCE,"molde de enfeite silencio"),
            (ITEM_TRIM_TIDE,"molde de enfeite mare"),
            (ITEM_TRIM_VEX,"molde de enfeite vex"),
            (ITEM_TRIM_WARD,"molde de enfeite corado"),
            (ITEM_TRIM_WILD,"molde de enfeite selvagem"),
            (ITEM_TRIM_RIB,"molde de enfeite costela"),
            (ITEM_TRIM_SENTRY,"molde de enfeite sentinela"),
            (ITEM_TRIM_SPIRE,"molde de enfeite espiga"),
            (ITEM_TRIM_FLOW,"molde de enfeite fluxo"),
            (ITEM_TRIM_BOLT,"molde de enfeite parafuso"),
            (ITEM_TRIM_SNOUT,"molde de enfeite focinho"),
        ].into_iter().enumerate() {
            add(ItemDef{max_stack:1,..material(id,name,[0.78,0.72,0.62],tex::TILE_TRIM2_FIRST+i as u16)});
        }
        // Vela/corda/ensopado (itens 2200..=2234): velas coloridas
        // colocam a vela de 1 apagada (a cor vai ao mapa por
        // posicao), flores novas colocam o bloco da flor, variantes
        // de ensopado sao comida com efeito oculto.
        for color in crate::dye_palette::DyeColor::ALL {
            add(ItemDef{places:Some(crate::vela_corda::candle_block(1,false)),
                ..material(crate::vela_corda::candle_item(Some(color)),
                    crate::vela_corda::candle_name(color),color.rgb(),
                    tex::TILE_CANDLE_COLORED_FIRST+color as u16)});
        }
        for (i,flor) in crate::vela_corda::FLOWERS.iter().enumerate() {
            add(ItemDef{places:Some(crate::vela_corda::flower_block(i)),
                ..material(crate::vela_corda::flower_item(i),flor.name,flor.color,
                    tex::TILE_FLOWER_FIRST+i as u16)});
        }
        for i in 0..crate::vela_corda::STEW_VARIANTS.len() {
            add(ItemDef{max_stack:1,food:Some(FoodDef{hunger:6,saturation:7.2}),
                ..material(ItemId(crate::vela_corda::ITEM_STEW_FIRST.0+i as u16),
                    "ensopado suspeito",[0.62,0.48,0.30],tex::TILE_SUSPICIOUS_STEW)});
        }
        // Jardim pálido completo: madeira pálida colocável (variante
        // canônica; a casca escolhe direção/metade ao colocar),
        // resina, musgo, flor-olho e muda.
        for (id,name,places,color,tile) in [
            (ITEM_STRIPPED_PALE_OAK_LOG,"tronco de carvalho palido descascado",crate::jardim_palido::log_block(true,1),[0.80,0.75,0.66],tex::TILE_PALE_STRIPPED_SIDE),
            (ITEM_PALE_OAK_WOOD,"lenha de carvalho palido",crate::jardim_palido::PALE_WOOD,[0.72,0.69,0.64],tex::TILE_PALE_OAK_LOG_SIDE),
            (ITEM_STRIPPED_PALE_OAK_WOOD,"lenha de carvalho palido descascada",crate::jardim_palido::STRIPPED_WOOD,[0.80,0.75,0.66],tex::TILE_PALE_STRIPPED_SIDE),
            (ITEM_PALE_OAK_STAIRS,"escada de carvalho palido",crate::jardim_palido::stairs(0),[0.76,0.71,0.62],tex::TILE_PALE_OAK_PLANKS),
            (ITEM_PALE_OAK_SLAB,"laje de carvalho palido",crate::jardim_palido::slab(0),[0.76,0.71,0.62],tex::TILE_PALE_OAK_PLANKS),
            (ITEM_PALE_OAK_FENCE,"cerca de carvalho palido",crate::jardim_palido::FENCE,[0.76,0.71,0.62],tex::TILE_PALE_OAK_PLANKS),
            (ITEM_PALE_OAK_FENCE_GATE,"portao de carvalho palido",crate::jardim_palido::gate(false,0),[0.76,0.71,0.62],tex::TILE_PALE_OAK_PLANKS),
            (ITEM_PALE_OAK_DOOR,"porta de carvalho palido",crate::jardim_palido::door(false,false,0),[0.76,0.71,0.62],tex::TILE_PALE_DOOR_ITEM),
            (ITEM_PALE_OAK_TRAPDOOR,"alcapao de carvalho palido",crate::jardim_palido::trapdoor(false,false,0),[0.76,0.71,0.62],tex::TILE_PALE_TRAPDOOR),
            (ITEM_PALE_OAK_BUTTON,"botao de carvalho palido",crate::jardim_palido::BUTTON_OFF,[0.76,0.71,0.62],tex::TILE_PALE_OAK_PLANKS),
            (ITEM_PALE_OAK_PRESSURE_PLATE,"placa de pressao de carvalho palido",crate::jardim_palido::PLATE_OFF,[0.76,0.71,0.62],tex::TILE_PALE_OAK_PLANKS),
            (ITEM_PALE_OAK_SIGN,"placa de carvalho palido",crate::jardim_palido::SIGN_FIRST,[0.76,0.71,0.62],tex::TILE_PALE_SIGN_ITEM),
            (ITEM_RESIN_CLUMP,"aglomerado de resina",crate::jardim_palido::resin_clump(0),[0.85,0.52,0.16],tex::TILE_RESIN_CLUMP),
            (ITEM_RESIN_BRICKS,"tijolos de resina",crate::jardim_palido::RESIN_BRICKS,[0.82,0.53,0.18],tex::TILE_RESIN_BRICKS),
            (ITEM_RESIN_BRICK_STAIRS,"escada de tijolos de resina",crate::jardim_palido::resin_brick_stairs(0),[0.82,0.53,0.18],tex::TILE_RESIN_BRICKS),
            (ITEM_RESIN_BRICK_SLAB,"laje de tijolos de resina",crate::jardim_palido::resin_brick_slab(0),[0.82,0.53,0.18],tex::TILE_RESIN_BRICKS),
            (ITEM_RESIN_BRICK_WALL,"muro de tijolos de resina",crate::jardim_palido::RESIN_BRICK_WALL,[0.82,0.53,0.18],tex::TILE_RESIN_BRICKS),
            (ITEM_RESIN_BLOCK,"bloco de resina",crate::jardim_palido::RESIN_BLOCK,[0.82,0.53,0.18],tex::TILE_RESIN_BLOCK),
            (ITEM_PALE_HANGING_MOSS,"musgo palido pendurado",crate::jardim_palido::HANGING_MOSS,[0.58,0.66,0.52],tex::TILE_PALE_HANGING_MOSS),
            (ITEM_PALE_MOSS_CARPET,"tapete de musgo palido",crate::jardim_palido::MOSS_CARPET,[0.57,0.64,0.52],tex::TILE_PALE_MOSS_CARPET),
            (ITEM_CLOSED_EYEBLOSSOM,"flor olho fechada",crate::jardim_palido::EYEBLOSSOM_CLOSED,[0.88,0.85,0.76],tex::TILE_EYEBLOSSOM_CLOSED),
            (ITEM_OPEN_EYEBLOSSOM,"flor olho aberta",crate::jardim_palido::EYEBLOSSOM_OPEN,[0.90,0.80,0.60],tex::TILE_EYEBLOSSOM_OPEN),
            (ITEM_PALE_OAK_SAPLING,"muda de carvalho palido",crate::jardim_palido::SAPLING,[0.58,0.64,0.55],tex::TILE_PALE_SAPLING),
        ] {
            add(ItemDef{places:Some(places),..material(id,name,color,tile)});
        }
        add(material(ITEM_RESIN_BRICK,"tijolo de resina",[0.82,0.53,0.18],tex::TILE_RESIN_BRICK_ITEM));
        add(ItemDef{max_stack:1,food:Some(FoodDef{hunger:6,saturation:7.2}),
            ..material(ITEM_EYEBLOSSOM_STEW,"ensopado suspeito",[0.62,0.48,0.30],tex::TILE_SUSPICIOUS_STEW)});
        // Tartaruga/capacete (2600..=2603; poções 2604..=2609 vêm
        // do laço de poções via alchemy::all_potions).
        add(material(ITEM_TURTLE_SCUTE,"escama de tartaruga",[0.32,0.52,0.30],tex::TILE_TURTLE_SCUTE));
        add(ItemDef{max_stack:1,armor:Some(ArmorDef{slot:ArmorSlot::Helmet,
            points:crate::tartaruga::HELMET_POINTS,
            max_durability:crate::tartaruga::HELMET_DURABILITY,toughness:0.0}),
            ..material(ITEM_TURTLE_HELMET,"capacete de tartaruga",[0.32,0.52,0.30],tex::TILE_TURTLE_HELMET)});
        add(ItemDef{places:Some(crate::tartaruga::egg_block(1,0)),
            ..material(ITEM_TURTLE_EGG,"ovo de tartaruga",[0.90,0.84,0.68],tex::TILE_TURTLE_EGG_FIRST)});
        add(ItemDef{places:Some(crate::tartaruga::SEAGRASS),
            ..material(ITEM_SEAGRASS,"alga marinha",[0.24,0.62,0.30],tex::TILE_SEAGRASS)});
        // Cobre completo (itens 2900..=2965): família x estágio x
        // cera; bloco estágio 0 sem cera é o ITEM_COPPER_BLOCK
        // antigo. `places` canônico; a casca aplica direção,
        // metade, estágio da porta/alçapão e cera ao colocar.
        for familia in crate::cobre::Familia::ALL {
            for waxed in [false,true] {
                for stage in 0..4u8 {
                    if familia==crate::cobre::Familia::Bloco && stage==0 && !waxed { continue; }
                    let id=crate::cobre::item(familia,stage,waxed);
                    let tile=match familia {
                        crate::cobre::Familia::Bloco=>crate::cobre::tile_bloco(stage),
                        crate::cobre::Familia::Cortado|crate::cobre::Familia::Escada
                        |crate::cobre::Familia::Laje=>crate::cobre::tile_cortado(stage),
                        crate::cobre::Familia::Grade=>crate::cobre::tile_grade(stage),
                        crate::cobre::Familia::Lampada=>crate::cobre::tile_lampada(stage,false),
                        crate::cobre::Familia::Porta=>crate::cobre::tile_porta_item(stage),
                        crate::cobre::Familia::Alcapao=>crate::cobre::tile_alcapao(stage),
                    };
                    add(ItemDef{places:crate::cobre::places(id),
                        ..material(id,crate::cobre::nome(familia,stage,waxed),
                            crate::cobre::CORES[stage as usize],tile)});
                }
            }
        }
        add(ItemDef{places:Some(crate::cobre::PARA_RAIOS),
            ..material(crate::cobre::ITEM_PARA_RAIOS,"para-raios",crate::cobre::CORES[0],
                tex::TILE_COBRE_PARA_RAIOS)});
        add(ItemDef{places:Some(crate::cobre::BLOCO_BRUTO),
            ..material(crate::cobre::ITEM_BLOCO_BRUTO,"bloco de cobre bruto",[0.72,0.44,0.32],
                tex::TILE_COBRE_BLOCO_BRUTO)});
        // Betula minima (itens 3000..=3003, frente abelha/mel).
        add(ItemDef{places:Some(crate::betula::LOG),
            ..material(crate::betula::ITEM_LOG,"tronco de betula",[0.86,0.83,0.76],tex::TILE_BETULA_LOG_SIDE)});
        add(ItemDef{places:Some(crate::betula::LEAVES),
            ..material(crate::betula::ITEM_LEAVES,"folhas de betula",[0.38,0.58,0.26],tex::TILE_BETULA_LEAVES)});
        add(ItemDef{places:Some(crate::betula::PLANKS),
            ..material(crate::betula::ITEM_PLANKS,"tabuas de betula",[0.80,0.72,0.52],tex::TILE_BETULA_PLANKS)});
        add(ItemDef{places:Some(crate::betula::SAPLING),
            ..material(crate::betula::ITEM_SAPLING,"muda de betula",[0.42,0.62,0.28],tex::TILE_BETULA_SAPLING)});
        // Fauna infernal (porte PR #155): itens 3500..=3505.
        {
            use crate::fauna_infernal as fi;
            add(ItemDef{places:Some(fi::BLOCO_FUNGO_DISTORCIDO),
                ..material(fi::ITEM_FUNGO_DISTORCIDO,"fungo distorcido",[0.16,0.55,0.55],tex::TILE_FUNGO_DISTORCIDO)});
            add(ItemDef{max_stack:1,
                ..material(fi::ITEM_VARA_FUNGO_DISTORCIDO,"vara de fungo distorcido",[0.16,0.58,0.58],tex::TILE_VARA_FUNGO)});
            // Machado de ouro: dano alto, durabilidade curta do
            // clássico (32), como a espada de ouro.
            add(ItemDef{id:fi::ITEM_MACHADO_OURO,name:"machado de ouro",max_stack:1,
                places:None,
                tool:Some(ToolDef{kind:ToolKind::Axe,tier:1,speed:12.0,max_durability:32,attack_damage:7.0}),
                armor:None,food:None,color:[0.99,0.84,0.25],tile:tex::TILE_MACHADO_OURO});
            add(material(fi::ITEM_FLECHA_ESPECTRAL,"flecha espectral",[0.98,0.90,0.45],tex::TILE_FLECHA_ESPECTRAL));
            add(material(fi::ITEM_CARGA_FOGO,"carga de fogo",[0.92,0.42,0.12],tex::TILE_CARGA_FOGO));
            add(material(fi::ITEM_TIJOLO_NETHER,"tijolo do nether",[0.42,0.20,0.18],tex::TILE_TIJOLO_NETHER));
        }
        // Cerco a vila (porte PR #156): sino 3600 (sem receita,
        // como no classico: nasce na praca, quebra e recoloca).
        add(ItemDef{places:Some(crate::cerco::BLOCO_SINO),
            ..material(crate::cerco::ITEM_SINO,"sino da vila",[0.91,0.70,0.25],tex::TILE_SINO)});
        // Condutor oceanico 3620 (receita em crafting.rs).
        add(ItemDef{places:Some(crate::condutor::BLOCO),
            ..material(crate::condutor::ITEM,"condutor oceanico",[0.25,0.75,0.72],tex::TILE_CONDUTOR_NUCLEO)});
        // Cidade Ancestral QA (PR #154): itens 3100..=3105, so com
        // a feature. O item que coloca cada bloco vem da tabela
        // BLOCOS/ITENS, sem assumir id de bloco igual ao de item;
        // o fragmento (ultimo) nao coloca bloco.
        // Panda/bambu (itens 3400/3403/3410..=3413).
        add(ItemDef{places:Some(crate::panda::BROTO),
            ..material(crate::panda::ITEM_BAMBU,"bambu",[0.50,0.72,0.28],tex::TILE_BAMBU_ITEM)});
        add(ItemDef{places:Some(crate::panda::ANDAIME_FIRST),
            ..material(crate::panda::ITEM_ANDAIME,"andaime",[0.76,0.66,0.38],tex::TILE_ANDAIME_LADO)});
        add(ItemDef{places:Some(crate::panda::TABUAS),
            ..material(crate::panda::ITEM_TABUAS,"tabuas de bambu",[0.80,0.74,0.44],tex::TILE_BAMBU_TABUAS)});
        add(ItemDef{places:Some(crate::panda::MOSAICO),
            ..material(crate::panda::ITEM_MOSAICO,"mosaico de bambu",[0.82,0.76,0.46],tex::TILE_BAMBU_MOSAICO)});
        add(ItemDef{places:Some(crate::panda::BLOCO_BAMBU),
            ..material(crate::panda::ITEM_BLOCO_BAMBU,"bloco de bambu",[0.42,0.66,0.24],tex::TILE_BAMBU_BLOCO)});
        add(ItemDef{places:Some(crate::panda::PODZOL),
            ..material(crate::panda::ITEM_PODZOL,"podzol",[0.52,0.34,0.18],tex::TILE_PODZOL_TOPO)});
        #[cfg(feature="qa-cidade-ancestral")]
        for (i,nome) in crate::cidade_ancestral::NOMES.into_iter().enumerate() {
            use crate::cidade_ancestral as cidade;
            let places = cidade::BLOCOS.get(i).copied();
            add(ItemDef { places,
                ..material(cidade::ITENS[i],nome,[0.12,0.51,0.48],cidade::tile(i as u16)) });
        }
        #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
        if crate::stonecutter_station_qa::active(){ defs.push(crate::stonecutter_station_qa::item_def()); }
        #[cfg(feature="qa-recovery-compass-runtime")]
        if crate::recovery_qa::active(){defs.extend(crate::recovery_qa::item_defs());}
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if let Some(def)=crate::chiseled_bookshelf_runtime::item_def(){defs.push(def);}
        #[cfg(feature="qa-stonecutter-native")]
        {assert!(defs.iter().all(|d|d.id!=crate::stonecutter_native::ITEM));defs.push(crate::stonecutter_native::item_def());}
        #[cfg(feature="qa-recovery-native-items")]
        if crate::recovery_native::enabled(){for d in crate::recovery_native::item_defs(){assert!(defs.iter().all(|old|old.id!=d.id));defs.push(d);}}
        #[cfg(feature="qa-hay-native")]
        {assert!(defs.iter().all(|d|d.id!=crate::hay_native::ITEM));defs.push(crate::hay_native::item_def());}
        #[cfg(feature="qa-mycelium-native")]
        {assert!(defs.iter().all(|d|d.id!=crate::mycelium_native::ITEM));defs.push(crate::mycelium_native::item_def());}
        #[cfg(feature="qa-spawn-egg-catalog")]
        for e in crate::spawn_egg::catalog(){assert!(defs.iter().all(|d|d.id!=e.item),"spawn egg ItemId collision");defs.push(e.definition());}
        Self { defs }
    }

    #[cfg(feature="qa-cartography-table-native-app")]
    pub(crate) fn mct_private(_permit:&crate::launch_root::cartography_table_native::Permit)->Result<Self,String>{
        let mut r=Self::new();let id=crate::cartography_table_native::ITEM;
        if id.0!=4206||r.get(id).is_some(){return Err("MCT item reservation".into());}
        r.defs.push(crate::cartography_table_native::item_def());Ok(r)
    }

    #[cfg(feature="qa-cartography-table-native-zoom")]
    pub(crate) fn mcz_private(permit:&crate::launch_root::cartography_table_native::Permit)->Result<(Self,crate::cartography_item_carrier::MapItemIds),String>{
        let mut r=Self::mct_private(permit)?;let template=*r.get(ITEM_PAPER).ok_or("MCZ paper template")?;
        let ids=crate::cartography_item_carrier::MapItemIds{filled:ItemId(65000),empty:ItemId(65001),glass_pane:None};
        for(id,name)in [(ids.filled,"QA native filled map"),(ids.empty,"QA native blank map")]{if r.get(id).is_some(){return Err("MCZ map reservation".into());}r.defs.push(ItemDef{id,name,..template});}
        Ok((r,ids))
    }
    pub fn get(&self, id: ItemId) -> Option<&ItemDef> {
        self.defs.iter().find(|d| d.id == id)
    }

    /// Todos os IDs registrados (teste de regressão confere que não
    /// há dois itens com o mesmo número — foi assim que o 108 quebrou).
    pub fn ids(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.defs.iter().map(|d| d.id)
    }

    /// Test fixture only: not in ItemRegistry::new, not in any executable.
    #[cfg(all(test,feature="qa-cartography-map2-app"))]
    pub(crate) fn cartography_test_registry(table:bool)->(Self,crate::cartography_item_carrier::MapItemIds){
        let mut r=Self::new();let template=*r.get(ITEM_PAPER).unwrap();
        let ids=crate::cartography_item_carrier::MapItemIds{filled:ItemId(65000),empty:ItemId(65001),glass_pane:table.then_some(ItemId(65002))};
        for(id,name)in [(ids.filled,"TEST filled map"),(ids.empty,"TEST empty map")]{assert!(r.get(id).is_none());r.defs.push(ItemDef{id,name,..template});}
        if let Some(id)=ids.glass_pane{assert!(r.get(id).is_none());r.defs.push(ItemDef{id,name:"TEST transient pane",..template});}
        (r,ids)
    }

    /// Exclusive MGR private fixture registry, never ItemRegistry::new.
    /// Permit minted only after launch identity preflight or disposable author.
    #[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft"))]
    pub(crate) fn cartography_runtime_registry(_permit:&crate::launch_root::map_runtime::RegistryPermit)->(Self,crate::cartography_item_carrier::MapItemIds){
        let mut r=Self::new();let template=*r.get(ITEM_PAPER).unwrap();
        let ids=crate::cartography_item_carrier::MapItemIds{filled:ItemId(65000),empty:ItemId(65001),glass_pane:None};
        for(id,name)in [(ids.filled,"QA native filled map"),(ids.empty,"QA native blank map")]{assert!(r.get(id).is_none());r.defs.push(ItemDef{id,name,..template});}
        (r,ids)
    }

    /// Item canônico que coloca este bloco (Toque Suave, drop do bloco
    /// em si). Vários itens podem colocar o mesmo bloco (variantes de
    /// voltagem); o canônico é o de menor ID, que é o comum.
    pub fn item_for_block(&self, block: BlockId) -> Option<ItemId> {
        #[cfg(feature="qa-stonecutter-native")]
        if crate::stonecutter_native::state(block).is_some(){return Some(crate::stonecutter_native::ITEM);}
        #[cfg(feature="qa-hay-native")]
        if crate::hay_native::axis(block).is_some(){return Some(crate::hay_native::ITEM);}
        #[cfg(feature="qa-mycelium-native")]
        if crate::mycelium_native::snowy(block).is_some(){return Some(crate::mycelium_native::ITEM);}
        #[cfg(feature="qa-vine-native")]
        if crate::vine_native::Vine::from_block(block).is_some(){return Some(ITEM_VINE);}
        if block == crate::estruturas_menores::DARK_OAK_PLANKS { return Some(ITEM_DARK_OAK_PLANKS); }
        if crate::vela_corda::is_candle(block) { return Some(ITEM_CANDLE); }
        if crate::vela_corda::is_cake_candle(block) { return Some(ITEM_CAKE); }
        if let Some(i) = crate::vela_corda::flower_index_of_block(block) {
            return Some(crate::vela_corda::flower_item(i));
        }
        if crate::tartaruga::is_egg(block){return Some(ITEM_TURTLE_EGG);}
        if crate::panda::eh_andaime(block){return Some(crate::panda::ITEM_ANDAIME);}
        if crate::panda::eh_bambu(block){return Some(crate::panda::ITEM_BAMBU);}
        if block==crate::tartaruga::SEAGRASS{return Some(ITEM_SEAGRASS);}
        if let Some(id)=crate::jardim_palido::item_for_block(block){return Some(id);}
        if let Some(id)=crate::cobre::item_for_block(block){return Some(id);}
        if crate::cavernas::Pointed::from_id(block).is_some(){return Some(ITEM_POINTED_DRIPSTONE);}
        if let Some(b)=crate::cavernas::Bud::from_id(block){return (b.stage==3).then_some(ITEM_AMETHYST_CLUSTER);}
        if crate::cavernas::BigDripleaf::from_id(block).is_some()||crate::cavernas::stem_facing(block).is_some(){return Some(ITEM_BIG_DRIPLEAF);}
        if crate::cavernas::SmallDripleaf::from_id(block).is_some(){return Some(ITEM_SMALL_DRIPLEAF);}
        if crate::block::chain_axis(block).is_some(){return Some(ITEM_CHAIN);}
        if let Some((stripped,_))=crate::block::oak_log_state(block){return Some(if stripped{ITEM_STRIPPED_OAK_LOG}else{ITEM_LOG});}
        if crate::barrel::is_barrel(block){return Some(ITEM_BARREL);}
        if crate::note_block::is_note(block){return Some(ITEM_NOTE_BLOCK);}
        if let Some(pose)=crate::bee::HivePose::from_id(block){return Some(if pose.nest{ITEM_BEE_NEST}else{ITEM_BEEHIVE});}
        if crate::block::is_ender_chest(block) { return Some(ITEM_ENDER_CHEST); }
        if crate::block::dragon_head_pose(block).is_some() { return Some(ITEM_DRAGON_HEAD); }
        if crate::hanging_sign::HangingPose::from_raw(block.0).is_some(){return Some(ITEM_OAK_HANGING_SIGN);}
        if crate::sign::SignPose::from_id(block).is_some(){return Some(ITEM_OAK_SIGN);}
        if let Some(s)=crate::dispenser::state(block){return Some(crate::dispenser::item(s.kind));}
        if crate::observer::state(block).is_some(){return Some(ITEM_OBSERVER);}
        self.defs
            .iter()
            .filter(|d| d.places == Some(block))
            .map(|d| d.id)
            .min()
    }

    /// Item pegável de um bloco mirado. Estados de colocação que não
    /// têm um item próprio resolvem para a família, e não para o drop.
    pub fn pick_item_for_block(&self, block: BlockId) -> Option<ItemId> {
        use crate::block as b;
        if block.is_air() || b::fluid_info(block).is_some() { return None; }
        if let Some(pot)=crate::flower_pot::Pot::from_id(block){return Some(pot.pick());}
        if crate::cave_vine::State::from_id(block).is_some(){return Some(ITEM_GLOW_BERRIES);}
        if crate::sweet_berry::age(block).is_some(){return Some(ITEM_SWEET_BERRIES);}
        if crate::cocoa::State::from_id(block).is_some(){return Some(crate::dye_palette::COCOA_BEANS_ITEM);}
        if let Some(id)=self.item_for_block(block) { return Some(id); }
        if b::is_chest(block) { return Some(ITEM_CHEST); }
        if crate::barrel::is_barrel(block){return Some(ITEM_BARREL);}
        if crate::note_block::is_note(block){return Some(ITEM_NOTE_BLOCK);}
        if b::is_bed(block) { return Some(ITEM_BED); }
        if b::is_anvil(block) { return Some(ITEM_ANVIL); }
        if b::door_info(block).is_some() { return Some(ITEM_WOODEN_DOOR); }
        if b::trapdoor_info(block).is_some() { return Some(ITEM_OAK_TRAPDOOR); }
        if b::gate_info(block).is_some() { return Some(ITEM_OAK_FENCE_GATE); }
        if (crate::mansao::DARK_OAK_STAIRS_FIRST.0..crate::mansao::DARK_OAK_STAIRS_FIRST.0+4).contains(&block.0) {
            return Some(ITEM_DARK_OAK_STAIRS);
        }
        if (crate::mansao::DARK_OAK_SLAB_FIRST.0..=crate::mansao::LAST.0).contains(&block.0) {
            return Some(ITEM_DARK_OAK_SLAB);
        }
        if let Some((stone,_))=b::stairs_info(block) {
            return Some(if stone { ITEM_STONE_STAIRS } else { ITEM_WOOD_STAIRS });
        }
        if let Some((stone,_))=b::slab_info(block) {
            return Some(if stone { ITEM_STONE_SLAB } else { ITEM_WOOD_SLAB });
        }
        match block {
            b::PURPUR_SLAB_TOP | b::PURPUR_SLAB_DOUBLE => Some(ITEM_PURPUR_SLAB),
            b::REDSTONE_TORCH_OFF => Some(ITEM_REDSTONE_TORCH),
            _ => None,
        }
    }

    pub fn max_stack(&self, id: ItemId) -> u8 {
        self.get(id).map(|d| d.max_stack).unwrap_or(64)
    }

    /// Todas as definições registradas (atlas de sprites/viewmodel).
    #[cfg(all(test,feature="qa-general80-equine-combined"))]
    pub(crate) fn without_typed_equine_egg_qa(&self)->Self{Self{defs:self.defs.iter().copied().filter(|d|d.id!=crate::spawn_egg::SKELETON_HORSE).collect()}}
    pub fn all(&self) -> &[ItemDef] {
        &self.defs
    }

    pub fn len(&self) -> usize {
        self.defs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}

/// Dano corpo a corpo do item na mão (mão vazia = 1, modelo clássico).
/// Afiação soma 0,5 × nível + 0,5 (clássico: I = +1, V = +3).
pub fn attack_damage(held: Option<ItemStack>, registry: &ItemRegistry) -> f32 {
    let base = held
        .and_then(|s| registry.get(s.item))
        .and_then(|d| d.tool)
        .map(|t| t.attack_damage)
        .unwrap_or(1.0);
    let sharp = held.map(|s| s.enchants.level(Enchantment::Sharpness)).unwrap_or(0);
    if sharp > 0 {
        base + 0.5 * sharp as f32 + 0.5
    } else {
        base
    }
}

pub(crate) const ITEM_NAME_BYTES: usize = 24;

fn item_name_chars(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter(|&c| {
        c.is_ascii_graphic() || c == ' ' ||
        matches!(c, 'Á'|'À'|'Â'|'Ã'|'Ä'|'É'|'Ê'|'Í'|'Ó'|'Ô'|'Õ'|'Ö'|'Ú'|'Ü'|'Ç'|'Ñ'
                    |'á'|'à'|'â'|'ã'|'ä'|'é'|'ê'|'í'|'ó'|'ô'|'õ'|'ö'|'ú'|'ü'|'ç'|'ñ')
    })
}

pub(crate) fn append_item_name(target: &mut String, text: &str) {
    for c in item_name_chars(text) {
        if target.len() + c.len_utf8() > ITEM_NAME_BYTES { break; }
        target.push(c);
    }
}

pub(crate) fn item_name_prefix(text: &str) -> &str {
    let mut end = text.len().min(ITEM_NAME_BYTES);
    while !text.is_char_boundary(end) { end -= 1; }
    &text[..end]
}

/// Nome da bigorna em UTF-8, com os acentos que a fonte da UI cobre.
/// O orçamento continua em 24 bytes para preservar o tamanho da pilha
/// e o mesmo formato DVXL. Sem alocação ao calcular a prévia.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ItemName {
    bytes: [u8; ITEM_NAME_BYTES],
    len: u8,
}

impl ItemName {
    pub fn new(text: &str) -> Option<Self> {
        let mut buffer = [0; ITEM_NAME_BYTES];
        let mut len = 0;
        for c in item_name_chars(text) {
            let end = len + c.len_utf8();
            if end > buffer.len() { break; }
            c.encode_utf8(&mut buffer[len..end]);
            len = end;
        }
        let clean = std::str::from_utf8(&buffer[..len]).ok()?.trim();
        if clean.is_empty() { return None; }
        let mut name = Self::default();
        name.bytes[..clean.len()].copy_from_slice(clean.as_bytes());
        name.len = clean.len() as u8;
        Some(name)
    }
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("")
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Four-byte QA component carrier. No field in the ordinary build.
#[cfg(feature="qa-item-components-live")]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct ItemComponents([u8;4]);
#[cfg(feature="qa-item-components-live")]
impl ItemComponents{
    pub const EMPTY:Self=Self([0;4]);
    pub fn is_empty(self)->bool{self==Self::EMPTY}
    #[cfg(any(feature="qa-feather-runtime-room",feature="qa-skeleton-trap-items"))]
    pub(crate) fn bytes(self)->[u8;4]{self.0}
    #[cfg(feature="qa-skeleton-trap-items")]
    pub(crate) fn restore_skeleton_gear(core:ItemStack,b:[u8;4],items:&ItemRegistry)->Option<ItemStack>{
        let(kind,_)=crate::horse::skeleton_equipment::decode_gear_component(b)?;
        if !core.components.is_empty()||!persistable_stack(core,items)||core.item!=kind.item()||core.count!=1||core.durability.is_none()
            ||!core.enchants.is_empty()||core.shulker_box.is_some()||core.hive_payload.is_some()||core.fish_bucket_health.is_some(){return None}
        if b[3]==1&&core.durability!=Some(1){return None}
        Some(ItemStack{components:Self(b),durability:if b[3]==1{Some(0)}else{core.durability},..core})
    }
    #[cfg(feature="qa-skeleton-trap-items")]
    pub(crate) fn skeleton_gear(self)->Option<(crate::horse::skeleton_equipment::Gear,crate::horse::skeleton_equipment::Levels)>{crate::horse::skeleton_equipment::decode_gear_component(self.0)}
    /// Map2 tag6 exists only in the detached test fixture. Tag4 and tag5
    /// stay owned by skeleton gear. Never a production item payload.
    #[cfg(any(all(test,feature="qa-cartography-map2-app"),feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-zoom"))]
    pub(crate) fn map_for_id(id:crate::cartography_core::MapId)->Option<Self>{
        let raw=id.value().to_le_bytes();(raw[3]==0).then(||Self([6,raw[0],raw[1],raw[2]]))
    }
    #[cfg(any(all(test,feature="qa-cartography-map2-app"),feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-zoom"))]
    pub(crate) fn map_payload(self)->Option<[u8;4]>{(self.0[0]==6).then_some(self.0)}
    #[cfg(any(all(test,feature="qa-cartography-map2-app"),feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-zoom"))]
    pub(crate) fn restore_map(core:ItemStack,b:[u8;4],filled:ItemId,items:&ItemRegistry,store:&crate::cartography_core::MapStore)->Option<ItemStack>{
        if b[0]!=6||core.item!=filled||!persistable_stack(core,items)||core.durability.is_some()||!core.enchants.is_empty()
            ||core.name.is_some()||core.trim.is_some()||core.shulker_box.is_some()||core.hive_payload.is_some()||core.fish_bucket_health.is_some(){return None;}
        let id=store.id_from_value(u32::from_le_bytes([b[1],b[2],b[3],0]))?;
        Some(ItemStack{components:Self::map_for_id(id)?,..core})
    }
    /// Only Feather is admitted by this runtime room, never Rod/Omen.
    #[cfg(feature="qa-feather-runtime-room")]
    pub(crate) fn restore_feather(core:ItemStack,b:[u8;4],items:&ItemRegistry)->Option<ItemStack>{
        if b[0]!=1||!(1..=4).contains(&b[1])||b[2]!=0||b[3]!=0
            ||!persistable_stack(core,items)||core.count!=1||core.durability.is_none()
            ||core.trim.is_some()||core.shulker_box.is_some()||core.hive_payload.is_some()||core.fish_bucket_health.is_some()
            ||items.get(core.item).and_then(|d|d.armor).is_none_or(|a|a.slot!=ArmorSlot::Boots)
            ||!core.enchants.iter().all(|(e,_)|matches!(e,crate::enchant::Enchantment::Protection|crate::enchant::Enchantment::Unbreaking)){return None;}
        Some(ItemStack{components:Self(b),..core})
    }
    #[cfg(feature="qa-rod-runtime-room")]
    pub(crate) fn restore_rod(core:ItemStack,b:[u8;4],items:&ItemRegistry)->Option<ItemStack>{
        if b[0]!=2||b[1]>3||b[2]>3||(b[1]==0&&b[2]==0)||b[3]!=0
            ||!persistable_stack(core,items)||core.item!=ITEM_FISHING_ROD||core.count!=1||core.durability.is_none()
            ||core.trim.is_some()||core.shulker_box.is_some()||core.hive_payload.is_some()||core.fish_bucket_health.is_some()
            ||!core.enchants.iter().all(|(e,_)|e==crate::enchant::Enchantment::Unbreaking){return None;}
        Some(ItemStack{components:Self(b),..core})
    }
}
/// Uma pilha de itens num slot. `durability` só existe para ferramenta
/// (None = item comum; a pilha de ferramenta é sempre de 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u8,
    pub durability: Option<u16>,
    /// Encantamentos aplicados ao equipamento ou armazenados no livro.
    pub enchants: EnchantSet,
    /// Nome dado na bigorna, se houver.
    pub name: Option<ItemName>,
    /// Enfeite de armadura aplicado na mesa de ferraria, se houver.
    pub trim: Option<crate::ferraria::Trim>,
    pub shulker_box: Option<crate::shulker_box::BoxId>,
    pub hive_payload:Option<crate::hive_bundle::HiveBundleId>,
    pub fish_bucket_health:Option<crate::cod::BucketFishHealth>,
    #[cfg(feature="qa-item-components-live")]
    pub components:ItemComponents,
}

impl ItemStack {
    pub fn new(registry: &ItemRegistry, item: ItemId, count: u8) -> Self {
        let durability = registry.get(item).and_then(ItemDef::max_durability);
        Self { item, count, durability, enchants: EnchantSet::new(), name: None, trim: None, shulker_box: None, hive_payload:None, fish_bucket_health:None, #[cfg(feature="qa-item-components-live")] components:ItemComponents::EMPTY }
    }

    /// Mesmos dados do item, sem comparar quantidade ou espaço disponível.
    fn stackable_with(&self, other: &Self) -> bool {
        #[cfg(feature="qa-item-components-live")]
        if self.components!=other.components{return false;}
        canonical_item_id(self.item) == canonical_item_id(other.item)
            && self.item != ITEM_SHULKER_BOX
            && self.shulker_box.is_none() && other.shulker_box.is_none()
            && self.hive_payload.is_none()&&other.hive_payload.is_none()
            && self.fish_bucket_health==other.fish_bucket_health
            && self.durability.is_none()
            && other.durability.is_none()
            && self.enchants == other.enchants
            && self.trim == other.trim
            && self.name == other.name
    }

    /// Pilha com dados idênticos e espaço para mais (ferramenta não funde).
    pub fn can_merge(&self, other: &ItemStack, registry: &ItemRegistry) -> bool {
        self.stackable_with(other) && self.count < registry.max_stack(self.item)
    }

}


/// Regra comum dos slots persistidos fora do inventário legado.
pub(crate) fn persistable_stack(stack: ItemStack, registry: &ItemRegistry) -> bool {
    #[cfg(feature="qa-item-components-live")]
    if !stack.components.is_empty(){return false;}
    let Some(def) = registry.get(stack.item) else { return false; };
    let durable = match stack.durability {
        None => true, // preserva pilhas legadas sem desgaste explícito
        Some(d) => stack.count == 1 && d > 0 && d < u16::MAX
            && def.max_durability().is_some_and(|max| d <= max),
    };
    (1..=def.max_stack).contains(&stack.count)
        && (stack.shulker_box.is_none() || (stack.item == ITEM_SHULKER_BOX
            && stack.count == 1 && stack.durability.is_none() && stack.enchants.is_empty()))
        && (stack.hive_payload.is_none()||(crate::hive_bundle::hive_item(stack.item)&&stack.count==1
            &&stack.durability.is_none()&&stack.shulker_box.is_none()&&stack.enchants.is_empty()))
        && (stack.fish_bucket_health.is_none()||(stack.fish_bucket_health.is_some_and(|h|h.compatible(stack.item))&&stack.count==1
            &&stack.durability.is_none()&&stack.shulker_box.is_none()&&stack.hive_payload.is_none()&&stack.enchants.is_empty()))
        && !stack.name.is_some_and(|name| name.is_empty())
        && (stack.trim.is_none() || (stack.count == 1
            && crate::ferraria::is_trimmable_item(stack.item)))
        && durable
}

/// Clique num slot solto qualquer (inventário, baú, grade, fornalha):
/// mesma lógica clássica de pegar/largar/metade/fundir/trocar.
/// Devolve a nova pilha do cursor.
pub fn click_stack_slot(
    slot: &mut Option<ItemStack>,
    cursor: Option<ItemStack>,
    right_button: bool,
    registry: &ItemRegistry,
) -> Option<ItemStack> {
    match (*slot, cursor) {
        (None, None) => None,
        (Some(stack), None) => {
            if right_button && stack.count > 1 {
                let half = stack.count.div_ceil(2);
                *slot = Some(ItemStack { count: stack.count - half, ..stack });
                Some(ItemStack { count: half, ..stack })
            } else {
                *slot = None;
                Some(stack)
            }
        }
        (None, Some(mut held)) => {
            if right_button {
                *slot = Some(ItemStack { count: 1, ..held });
                held.count -= 1;
                if held.count == 0 { None } else { Some(held) }
            } else {
                *slot = Some(held);
                None
            }
        }
        (Some(mut existing), Some(mut held)) => {
            if existing.stackable_with(&held) {
                let max = registry.max_stack(existing.item);
                let want = if right_button { 1 } else { held.count };
                let moved = max.saturating_sub(existing.count).min(want);
                existing.count += moved;
                held.count -= moved;
                *slot = Some(existing);
                if held.count == 0 { None } else { Some(held) }
            } else {
                *slot = Some(held);
                Some(existing)
            }
        }
    }
}

/// Slot de resultado só permite retirar. Cursor ocupado pode juntar a
/// saída se os componentes coincidirem e couber mais; nunca deposita.
pub fn take_result_slot(
    slot: &mut Option<ItemStack>,
    cursor: Option<ItemStack>,
    right_button: bool,
    registry: &ItemRegistry,
) -> Option<ItemStack> {
    let Some(mut held) = cursor else {
        return click_stack_slot(slot, None, right_button, registry);
    };
    if let Some(out) = slot.as_mut() {
        if held.can_merge(out, registry) {
            let moved = (registry.max_stack(held.item) - held.count).min(out.count);
            held.count += moved;
            out.count -= moved;
            if out.count == 0 {
                *slot = None;
            }
        }
    }
    Some(held)
}

/// Adiciona a pilha a um conjunto de slots (inventário ou baú): funde com
/// pilhas iguais primeiro, depois ocupa vazios. Devolve o que não coube.
pub fn add_to_slots(
    slots: &mut [Option<ItemStack>],
    mut stack: ItemStack,
    registry: &ItemRegistry,
) -> Option<ItemStack> {
    if stack.count == 0 {
        return None;
    }
    if stack.hive_payload.is_some()&&stack.count!=1{return Some(stack);}
    let max = registry.max_stack(stack.item);
    for slot in slots.iter_mut() {
        if stack.count == 0 {
            break;
        }
        if let Some(existing) = slot {
            if existing.can_merge(&stack, registry) {
                let moved = (max - existing.count).min(stack.count);
                existing.count += moved;
                stack.count -= moved;
            }
        }
    }
    for slot in slots.iter_mut() {
        if stack.count == 0 {
            break;
        }
        if slot.is_none() {
            let moved = max.min(stack.count);
            *slot = Some(ItemStack { count: moved, ..stack });
            stack.count -= moved;
        }
    }
    if stack.count > 0 { Some(stack) } else { None }
}

pub const HOTBAR_SLOTS: usize = 9;
pub const INVENTORY_SLOTS: usize = 36; // 9 hotbar + 27 principal

/// Inventário do jogador: slots 0..9 são a hotbar, 9..36 o principal.
/// Lógica pura: a UI chama `click_slot`/`add` e desenha o resultado.
#[derive(Clone, Debug, PartialEq)]
pub struct Inventory {
    pub slots: [Option<ItemStack>; INVENTORY_SLOTS],
    pub selected: usize,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}

impl Inventory {
    pub fn new() -> Self {
        Self { slots: [None; INVENTORY_SLOTS], selected: 0 }
    }

    pub fn held(&self) -> Option<ItemStack> {
        self.slots[self.selected]
    }

    pub fn set_selected(&mut self, slot: usize) {
        if slot < HOTBAR_SLOTS {
            self.selected = slot;
        }
    }

    /// Seleciona a pilha existente ou a traz do inventário. Só o
    /// Criativo pode obter um bloco que ainda não carrega.
    pub fn pick_block(&mut self, desired: ItemStack, creative: bool) -> bool {
        let found=self.slots.iter().position(|slot| {
            slot.is_some_and(|stack| ItemStack { count:desired.count, ..stack }==desired)
        });
        if let Some(i)=found.filter(|i| *i<HOTBAR_SLOTS) {
            self.selected=i;
            return true;
        }
        if found.is_none() && (!creative || desired.item == ITEM_SHULKER_BOX
            || desired.shulker_box.is_some()||desired.hive_payload.is_some()||desired.fish_bucket_health.is_some()) { return false; }
        let current=self.selected.min(HOTBAR_SLOTS-1);
        let ordered=|| (0..HOTBAR_SLOTS).map(move |step|(current+step)%HOTBAR_SLOTS);
        let target=ordered().find(|i|self.slots[*i].is_none()).or_else(||
            ordered().find(|i| self.slots[*i].is_some_and(|s|s.enchants.is_empty()))
        ).unwrap_or(current);
        if let Some(i)=found {
            self.slots.swap(target,i);
        } else {
            if let Some(previous)=self.slots[target] {
                let Some(empty)=self.slots[HOTBAR_SLOTS..].iter_mut().find(|s|s.is_none())
                    else { return false; };
                *empty=Some(previous);
            }
            self.slots[target]=Some(desired);
        }
        self.selected=target;
        true
    }

    /// Adiciona a pilha fundindo com pilhas iguais (hotbar primeiro, como
    /// no clássico) e depois ocupando slots vazios. Devolve o que não
    /// coube (None se coube tudo).
    pub fn add(&mut self, stack: ItemStack, registry: &ItemRegistry) -> Option<ItemStack> {
        add_to_slots(&mut self.slots, stack, registry)
    }

    /// Quanto de `stack` caberia (para coleta parcial de drop).
    pub fn room_for(&self, stack: &ItemStack, registry: &ItemRegistry) -> u8 {
        let max = registry.max_stack(stack.item);
        let mut room = 0u16;
        for slot in self.slots.iter() {
            match slot {
                None => room += max as u16,
                Some(existing) if existing.can_merge(stack, registry) => {
                    room += (max - existing.count) as u16
                }
                _ => {}
            }
        }
        room.min(stack.count as u16) as u8
    }

    /// Consome `count` do slot (colocar bloco, comer). True se consumiu.
    pub fn consume_from(&mut self, slot: usize, count: u8) -> bool {
        match self.slots.get_mut(slot) {
            Some(Some(stack)) if stack.count >= count => {
                stack.count -= count;
                if stack.count == 0 {
                    self.slots[slot] = None;
                }
                true
            }
            _ => false,
        }
    }

    pub fn count_item(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count as u32)
            .sum()
    }

    /// Quantidade em pilhas "limpas" (sem durabilidade/encantamento/
    /// nome): é o que comércio pode consumir sem comer ferramenta
    /// encantada do jogador por engano.
    pub fn count_plain_item(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| {
                #[cfg(feature="qa-item-components-live")]
                if !s.components.is_empty(){return false;}
                s.item == item && s.durability.is_none() && s.enchants.is_empty() && s.name.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()
            })
            .map(|s| s.count as u32)
            .sum()
    }

    /// Remove `count` do item de pilhas limpas, tudo ou nada: se não
    /// tiver o bastante, não mexe em nada e devolve false. Base do
    /// comércio atômico (sem duplicar nem sumir item).
    pub fn remove_plain_item(&mut self, item: ItemId, count: u32) -> bool {
        if count == 0 {
            return true;
        }
        if self.count_plain_item(item) < count {
            return false;
        }
        let mut left = count;
        for slot in self.slots.iter_mut() {
            if left == 0 {
                break;
            }
            if let Some(stack) = slot {
                #[cfg(feature="qa-item-components-live")]
                if !stack.components.is_empty(){continue;}
                if stack.item == item
                    && stack.durability.is_none()
                    && stack.enchants.is_empty()
                    && stack.name.is_none()
                    && stack.hive_payload.is_none()&&stack.fish_bucket_health.is_none()
                {
                    let take = (stack.count as u32).min(left);
                    stack.count -= take as u8;
                    left -= take;
                    if stack.count == 0 {
                        *slot = None;
                    }
                }
            }
        }
        left == 0
    }

    /// Clique num slot com a pilha do cursor (modelo clássico):
    /// - cursor vazio: pega a pilha do slot (botão direito pega metade);
    /// - cursor cheio e slot vazio: larga (direito larga 1);
    /// - mesmos componentes: funde até o limite (direito move 1);
    /// - pilha diferente: troca as pilhas.
    /// Devolve a nova pilha do cursor.
    pub fn click_slot(
        &mut self,
        slot: usize,
        cursor: Option<ItemStack>,
        right_button: bool,
        registry: &ItemRegistry,
    ) -> Option<ItemStack> {
        if slot >= INVENTORY_SLOTS {
            return cursor;
        }
        click_stack_slot(&mut self.slots[slot], cursor, right_button, registry)
    }

    /// Esvazia o inventário devolvendo todas as pilhas (morte: cai tudo).
    pub fn take_all(&mut self) -> Vec<ItemStack> {
        let mut out = Vec::new();
        for slot in self.slots.iter_mut() {
            if let Some(stack) = slot.take() {
                out.push(stack);
            }
        }
        out
    }
}


/// Peso analógico de um slot: os limites atuais (1, 16, 64) dividem 64.
pub(crate) fn analog_stack_weight(stack: ItemStack, items: &ItemRegistry) -> u32 {
    let cap = u32::from(items.max_stack(stack.item)).max(1);
    u32::from(stack.count).min(cap) * 64 / cap
}

pub(crate) fn inventory_analog_signal(weight: u32, slots: u32) -> u8 {
    if weight == 0 { 0 } else { (1 + 14 * weight / (slots * 64)) as u8 }
}

#[cfg(test)]
mod dark_oak_legacy_alias_tests {
    use super::*;
    use crate::{block::BlockRegistry, crafting::{self, CraftingGrid}, math::{IVec3, Vec3}, save, survival::SurvivalState, world::World};
    use std::collections::HashMap;
    const OLD_BLOCK: BlockId = crate::estruturas_menores::DARK_OAK_PLANKS;
    const NEW_BLOCK: BlockId = crate::mansao::DARK_OAK_PLANKS;
    const OLD: ItemId = ITEM_DARK_OAK_PLANKS_MINOR;
    const NEW: ItemId = ITEM_DARK_OAK_PLANKS;

    #[test]
    fn dark_oak_alias_registry_creative_pick_and_stack() {
        let items=ItemRegistry::new();let blocks=BlockRegistry::new();
        assert_ne!(OLD,NEW);assert_ne!(OLD_BLOCK,NEW_BLOCK);
        assert_eq!(blocks.get(OLD_BLOCK),blocks.get(NEW_BLOCK));
        assert_eq!(blocks.get(OLD_BLOCK).drop,Some((NEW,1,1)));
        assert_eq!(items.get(OLD).copied(),Some(ItemDef{id:OLD,..*items.get(NEW).unwrap()}));
        for id in [OLD_BLOCK,NEW_BLOCK] {
            assert_eq!(items.item_for_block(id),Some(NEW));
            assert_eq!(items.pick_item_for_block(id),Some(NEW));
        }
        let catalog=crate::hud::creative_catalog(&items);
        assert_eq!(catalog.iter().filter(|&&v|v==NEW).count(),1);
        assert!(!catalog.contains(&OLD));
        let old=ItemStack::new(&items,OLD,3);let new=ItemStack::new(&items,NEW,4);
        assert!(old.can_merge(&new,&items)&&new.can_merge(&old,&items));
        let mut named=old;named.name=ItemName::new("Legado");
        assert!(!named.can_merge(&new,&items));
        let mut inv=Inventory::new();inv.slots[0]=Some(old);
        assert!(inv.add(new,&items).is_none());
        assert_eq!(inv.slots[0],Some(ItemStack{count:7,..old}));
        assert_eq!(inv.slots.iter().flatten().count(),1);
    }

    #[test]
    fn dark_oak_alias_recipe_book_and_grid() {
        let items=ItemRegistry::new();let recipes=crafting::recipes();
        let recipes_by_id:Vec<_>=recipes.iter().enumerate().filter(|(_,r)|r.output==NEW && r.ingredients==[ITEM_DARK_OAK_LOG]).map(|(i,_)|i).collect();
        assert_eq!(recipes_by_id.len(),2); // IDs legados intactos.
        assert_eq!(recipes[recipes_by_id[0]],recipes[recipes_by_id[1]]);
        let mut inv=Inventory::new();let mut grid=CraftingGrid::new(3,3);
        inv.slots[0]=Some(ItemStack::new(&items,OLD,2));inv.slots[1]=Some(ItemStack::new(&items,NEW,1));
        let slab=recipes.iter().find(|r|r.output==ITEM_DARK_OAK_SLAB).unwrap();
        crafting::book::place_once(slab,&mut grid,&mut inv,&items).unwrap();
        assert_eq!(inv.slots.iter().flatten().count(),0);
        assert_eq!(grid.craft_once(&recipes,&items),Some(ItemStack::new(&items,ITEM_DARK_OAK_SLAB,6)));
        assert!(grid.cells.iter().all(Option::is_none));
        let mut session=crafting::book::BookSession::default();
        session.only_craftable=false;
        session.refresh(&recipes,&inv,&grid,&items,None);
        assert_eq!(session.available.iter().filter(|i|recipes_by_id.contains(i)).count(),1);
        let mut allowed=vec![false;recipes.len()];allowed[recipes_by_id[1]]=true;
        session.invalidate();session.refresh(&recipes,&inv,&grid,&items,Some(&allowed));
        assert_eq!(session.available,vec![recipes_by_id[1]]);
    }

    #[test]
    fn dark_oak_alias_legacy_save_raw_ids_and_bytes_unchanged() {
        let items=ItemRegistry::new();let mut world=World::new(42);
        let a=IVec3::new(4,121,4);let b=IVec3::new(5,121,4);
        world.set_block(a,OLD_BLOCK);world.set_block(b,NEW_BLOCK);
        let pos=Vec3::new(4.,125.,4.);let mut player=save::PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        let mut old=ItemStack::new(&items,OLD,7);old.name=ItemName::new("Legado");
        player.survival.inventory.slots[0]=Some(old);player.survival.inventory.slots[1]=Some(ItemStack::new(&items,NEW,5));
        let bytes=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        let loaded=save::game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.world.get_block(a),OLD_BLOCK);assert_eq!(loaded.world.get_block(b),NEW_BLOCK);
        assert_eq!(loaded.player.as_ref().unwrap().survival.inventory,player.survival.inventory);
        assert_eq!(save::game_to_bytes(&loaded.world,loaded.player.as_ref(),&HashMap::new()),bytes);
    }
}

#[cfg(test)]
mod breeze_rod_alias_tests {
    use super::*;
    #[test]
    fn breeze_rod_alias_normal_identity_is_canonical() {
        let items=ItemRegistry::new();
        let id=ItemId(1102); // legacy CAM1 slot, never a normal item.
        let resolver=crate::vanilla_data::IdResolver::new();
        assert_eq!(resolver.item("breeze_rod"),Some(ITEM_BREEZE_ROD));
        assert_eq!(crate::hud::creative_catalog(&items).iter().filter(|&&id|id==ITEM_BREEZE_ROD).count(),1);
        assert!(!crate::hud::creative_catalog(&items).contains(&id));
        if !cfg!(feature="qa-camaras"){assert!(items.get(id).is_none());assert_eq!(canonical_item_id(id),id);}
    }
    #[cfg(feature="qa-camaras")]
    #[test]
    fn breeze_rod_alias_native_icon_recipes_and_raw_cam1_reopen() {
        use crate::{camara_desafio as cd, crafting::{self,CraftingGrid}, math::Vec3, save, survival::SurvivalState, world::World};
        let items=ItemRegistry::new();let recipes=crafting::recipes();
        assert_eq!(items.get(cd::HASTE).copied(),Some(ItemDef{id:cd::HASTE,..*items.get(ITEM_BREEZE_ROD).unwrap()}));
        let legacy=ItemStack::new(&items,cd::HASTE,2);let canonical=ItemStack::new(&items,ITEM_BREEZE_ROD,3);
        assert!(legacy.can_merge(&canonical,&items)&&canonical.can_merge(&legacy,&items));
        let mace=recipes.iter().find(|r|r.output==cd::MACA).unwrap();
        assert!(mace.pattern.contains(&Some(ITEM_BREEZE_ROD))&&!mace.pattern.contains(&Some(cd::HASTE)));
        for rod in [cd::HASTE,ITEM_BREEZE_ROD] {
            let mut grid=CraftingGrid::new(2,2);grid.cells[0]=Some(ItemStack::new(&items,cd::NUCLEO,1));grid.cells[2]=Some(ItemStack::new(&items,rod,1));
            assert_eq!(grid.craft_once(&recipes,&items),Some(ItemStack::new(&items,cd::MACA,1)));
            let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&items,rod,1));inv.slots[1]=Some(ItemStack::new(&items,ITEM_TRIM_FLOW,1));inv.slots[2]=Some(ItemStack::new(&items,ITEM_DIAMOND,7));
            let flow=recipes.iter().find(|r|r.output==ITEM_TRIM_FLOW && r.output_count==2).unwrap();
            let mut grid=CraftingGrid::new(3,3);crafting::book::place_once(flow,&mut grid,&mut inv,&items).unwrap();
            assert_eq!(grid.craft_once(&recipes,&items),Some(ItemStack::new(&items,ITEM_TRIM_FLOW,2)));
            assert!(inv.slots.iter().all(Option::is_none));
        }
        let mut world=World::new(7);world.camaras.pressagio=true;
        let pos=Vec3::new(4.,125.,4.);let mut player=save::PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        player.survival.inventory.slots[0]=Some(legacy);player.survival.inventory.slots[1]=Some(canonical);
        let bytes=save::game_to_bytes(&world,Some(&player),&std::collections::HashMap::new());
        let opened=save::game_from_bytes(&bytes).unwrap();
        assert_eq!(opened.player.as_ref().unwrap().survival.inventory,player.survival.inventory);
        assert_eq!(save::game_to_bytes(&opened.world,opened.player.as_ref(),&std::collections::HashMap::new()),bytes);
        println!("BREEZE_ROD_ALIAS_OK native2143=1 legacy1102=1 icon=1 mace=2 flow=2 raw_reopen=1 bytes_exact=1");
    }
}
