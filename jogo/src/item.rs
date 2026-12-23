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
            ITEM_MUSHROOM_STEW | ITEM_BEETROOT_SOUP | ITEM_RABBIT_STEW => Some(ITEM_BOWL),
            _ => None,
        }
    }

    /// Container restante de um ingrediente, independente do tipo de receita.
    pub fn crafting_remainder(&self, ingredient: ItemId) -> Option<ItemId> {
        match ingredient {
            ITEM_MILK_BUCKET => Some(ITEM_BUCKET),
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
                _ => (8.0, 1561), // diamante
            };
            // Dano clássico aproximado: espada 4/5/6, machado 7/9/9,
            // picareta/pá/enxada batem pouco acima da mão (1).
            let attack_damage = match (kind, tier) {
                (ToolKind::Sword, 1) => 4.0,
                (ToolKind::Sword, 2) => 5.0,
                (ToolKind::Sword, 3) => 6.0,
                (ToolKind::Sword, _) => 7.0,
                (ToolKind::Axe, 1) => 7.0,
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

        // Armadura de ferro: pontos e durabilidade clássicos.
        for (id, name, slot, points, max_durability) in [
            (ITEM_IRON_HELMET, "capacete de ferro", ArmorSlot::Helmet, 2, 165),
            (ITEM_IRON_CHESTPLATE, "peitoral de ferro", ArmorSlot::Chestplate, 6, 240),
            (ITEM_IRON_LEGGINGS, "calca de ferro", ArmorSlot::Leggings, 5, 225),
            (ITEM_IRON_BOOTS, "botas de ferro", ArmorSlot::Boots, 2, 195),
        ] {
            add(ItemDef {
                id,
                name,
                max_stack: 1,
                places: None,
                tool: None,
                armor: Some(ArmorDef { slot, points, max_durability }),
                food: None,
                color: [0.85, 0.86, 0.90],
                tile: tex::TILE_IRON_BLOCK,
            });
        }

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
            armor: Some(ArmorDef { slot: ArmorSlot::Chestplate, points: 0, max_durability: 432 }),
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
            let kind_idx = ((spec.item_id().0 - crate::alchemy::POTION_ID_BASE) / 6) as usize;
            let tile = tex::TILE_POTION_BASE + kind_idx as u16 + if spec.splash { 14 } else { 0 };
            add(ItemDef {
                id,
                name: if spec.splash { SPLASH_NAMES[kind_idx] } else { POTION_NAMES[kind_idx] },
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
        Self { defs }
    }

    #[cfg(all(feature="experimental-suspicious-stew-stack",not(feature="render")))]
    pub fn suspicious_stew_qa_registry()->Self{
        let mut registry=Self::new();
        let id=crate::suspicious_stew_stack::ITEM_SUSPICIOUS_STEW;
        assert!(registry.get(id).is_none());
        // Food remains deliberately unregistered in the ordinary consumption
        // route: only the validated QA carrier has its required component.
        registry.defs.push(ItemDef{id,name:"ensopado suspeito",max_stack:1,
            places:None,tool:None,armor:None,food:None,color:[0.69,0.42,0.24],
            tile:crate::texture::TILE_SUSPICIOUS_STEW_QA});
        registry
    }

    pub fn get(&self, id: ItemId) -> Option<&ItemDef> {
        self.defs.iter().find(|d| d.id == id)
    }

    /// Todos os IDs registrados (teste de regressão confere que não
    /// há dois itens com o mesmo número — foi assim que o 108 quebrou).
    pub fn ids(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.defs.iter().map(|d| d.id)
    }

    /// Item canônico que coloca este bloco (Toque Suave, drop do bloco
    /// em si). Vários itens podem colocar o mesmo bloco (variantes de
    /// voltagem); o canônico é o de menor ID, que é o comum.
    pub fn item_for_block(&self, block: BlockId) -> Option<ItemId> {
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
    pub shulker_box: Option<crate::shulker_box::BoxId>,
    pub hive_payload:Option<crate::hive_bundle::HiveBundleId>,
    pub fish_bucket_health:Option<crate::cod::BucketFishHealth>,
    #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
    pub stew_payload:Option<crate::suspicious_stew_real_stack::StewPayload>,
}

impl ItemStack {
    pub fn new(registry: &ItemRegistry, item: ItemId, count: u8) -> Self {
        let durability = registry.get(item).and_then(ItemDef::max_durability);
        Self { item, count, durability, enchants: EnchantSet::new(), name: None, shulker_box: None, hive_payload:None, fish_bucket_health:None, #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))] stew_payload:None }
    }

    /// Mesmos dados do item, sem comparar quantidade ou espaço disponível.
    fn stackable_with(&self, other: &Self) -> bool {
        #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
        if crate::suspicious_stew_real_stack::involves(*self)||crate::suspicious_stew_real_stack::involves(*other){
            return crate::suspicious_stew_real_stack::same_components(*self,*other);
        }
        self.item == other.item
            && self.item != ITEM_SHULKER_BOX
            && self.shulker_box.is_none() && other.shulker_box.is_none()
            && self.hive_payload.is_none()&&other.hive_payload.is_none()
            && self.fish_bucket_health==other.fish_bucket_health
            && self.durability.is_none()
            && other.durability.is_none()
            && self.enchants == other.enchants
            && self.name == other.name
    }

    /// Pilha com dados idênticos e espaço para mais (ferramenta não funde).
    pub fn can_merge(&self, other: &ItemStack, registry: &ItemRegistry) -> bool {
        #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
        if crate::suspicious_stew_real_stack::involves(*self)||crate::suspicious_stew_real_stack::involves(*other){return false;}
        self.stackable_with(other) && self.count < registry.max_stack(self.item)
    }

}


/// Regra comum dos slots persistidos fora do inventário legado.
pub(crate) fn persistable_stack(stack: ItemStack, registry: &ItemRegistry) -> bool {
    #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
    if crate::suspicious_stew_real_stack::involves(stack){
        return crate::suspicious_stew_real_stack::valid(stack,registry);
    }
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
    #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
    if [*slot,cursor].into_iter().flatten().any(|s|crate::suspicious_stew_real_stack::involves(s)&&!crate::suspicious_stew_real_stack::valid(s,registry)){return cursor;}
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
    #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
    if crate::suspicious_stew_real_stack::involves(stack)&&!crate::suspicious_stew_real_stack::valid(stack,registry){return Some(stack);}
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
        #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
        if crate::suspicious_stew_real_stack::involves(desired){return false;}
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
        #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
        if crate::suspicious_stew_real_stack::involves(*stack)&&!crate::suspicious_stew_real_stack::valid(*stack,registry){return 0;}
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
        #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
        if self.slots.get(slot).copied().flatten().is_some_and(crate::suspicious_stew_real_stack::involves){return false;}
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
        #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
        if item==crate::suspicious_stew_stack::ITEM_SUSPICIOUS_STEW{return 0;}
        self.slots
            .iter()
            .flatten()
            .filter(|s| {
                #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
                if crate::suspicious_stew_real_stack::involves(**s){return false;}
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
                #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
                if crate::suspicious_stew_real_stack::involves(*stack){continue;}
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
