//! Texturas procedurais próprias, geradas por código.
//!
//! Nada de asset de terceiros: cada tile 64×64 é desenhado aqui (desenho 32×32 + detalhe fino de 1px por material) com ruído
//! determinístico em duas escalas (aglomerado grande + grão fino) e
//! paleta natural dessaturada — grama verde médio, folhas com furos de
//! alpha, casca de tronco com sulcos, veios de minério encravados.
//! O resultado é um atlas em camadas
//! (texture array na GPU): um tile por camada, UV repetindo por bloco —
//! assim o greedy meshing pode fundir faces sem esticar a textura, e não
//! há vazamento de cor entre tiles vizinhos como num atlas 2D comum.
//!
//! Os mipmaps também são gerados aqui (média 2×2), para o horizonte não
//! cintilar sem custar nada em tempo de execução.

pub const TILE_SIZE: u32 = 64;
pub const MIP_LEVELS: u32 = 7; // 64, 32, 16, 8, 4, 2, 1

// Índices de tile estáveis (referenciados em `block.rs`). Só acrescentar.
pub const TILE_GRASS_TOP: u16 = 0;
pub const TILE_GRASS_SIDE: u16 = 1;
pub const TILE_DIRT: u16 = 2;
pub const TILE_STONE: u16 = 3;
pub const TILE_SAND: u16 = 4;
pub const TILE_LOG_SIDE: u16 = 5;
pub const TILE_LOG_TOP: u16 = 6;
pub const TILE_LEAVES: u16 = 7;
pub const TILE_PLANKS: u16 = 8;
pub const TILE_GLASS: u16 = 9;
pub const TILE_BEDROCK: u16 = 10;
pub const TILE_WATER: u16 = 11;
pub const TILE_COBBLESTONE: u16 = 12;
pub const TILE_DEEPSLATE: u16 = 13;
pub const TILE_GRAVEL: u16 = 14;
pub const TILE_COAL_ORE: u16 = 15;
pub const TILE_COPPER_ORE: u16 = 16;
pub const TILE_IRON_ORE: u16 = 17;
pub const TILE_GOLD_ORE: u16 = 18;
pub const TILE_LAPIS_ORE: u16 = 19;
pub const TILE_REDSTONE_ORE: u16 = 20;
pub const TILE_DIAMOND_ORE: u16 = 21;
pub const TILE_TORCH: u16 = 22;
pub const TILE_LAVA: u16 = 23;
// Survival: bancada e fornalha.
pub const TILE_CRAFTING_TABLE: u16 = 24;
pub const TILE_CRAFTING_TABLE_TOP: u16 = 25;
pub const TILE_FURNACE: u16 = 26;
pub const TILE_FURNACE_TOP: u16 = 27;
// Progressão: pedra lisa, agricultura, mobs e orbe de XP.
pub const TILE_SMOOTH_STONE: u16 = 28;
pub const TILE_FARMLAND_TOP: u16 = 29;
pub const TILE_FARMLAND_SIDE: u16 = 30;
pub const TILE_WHEAT_0: u16 = 31;
pub const TILE_WHEAT_1: u16 = 32;
pub const TILE_WHEAT_2: u16 = 33;
pub const TILE_WHEAT_3: u16 = 34;
pub const TILE_SAPLING: u16 = 35;
pub const TILE_PIG: u16 = 36;
pub const TILE_PIG_FACE: u16 = 37;
pub const TILE_ZOMBIE_SKIN: u16 = 38;
pub const TILE_ZOMBIE_SHIRT: u16 = 39;
pub const TILE_ZOMBIE_PANTS: u16 = 40;
pub const TILE_XP_ORB: u16 = 41;
// Construção/armazenamento/redstone.
pub const TILE_CHEST_SIDE: u16 = 42;
pub const TILE_CHEST_TOP: u16 = 43;
pub const TILE_WOOL: u16 = 44;
pub const TILE_BED_TOP: u16 = 45;
pub const TILE_BED_SIDE: u16 = 46;
pub const TILE_DOOR_LOWER: u16 = 47;
pub const TILE_DOOR_UPPER: u16 = 48;
pub const TILE_REDSTONE_WIRE: u16 = 49;
pub const TILE_REDSTONE_TORCH: u16 = 50;
pub const TILE_LEVER: u16 = 51;
pub const TILE_LAMP_OFF: u16 = 52;
pub const TILE_LAMP_ON: u16 = 53;
pub const TILE_PISTON_SIDE: u16 = 54;
pub const TILE_PISTON_FRONT: u16 = 55;
pub const TILE_PISTON_HEAD: u16 = 56;
pub const TILE_BUTTON: u16 = 57;
pub const TILE_SHEEP_FACE: u16 = 58;
// Encantamento/preparo: estante, mesa, bigorna, obsidiana, cana, ferro.
pub const TILE_BOOKSHELF: u16 = 59;
pub const TILE_ENCHANTING_TABLE: u16 = 60;
pub const TILE_ENCHANTING_TABLE_TOP: u16 = 61;
pub const TILE_ANVIL: u16 = 62;
pub const TILE_ANVIL_TOP: u16 = 63;
pub const TILE_OBSIDIAN: u16 = 64;
pub const TILE_SUGAR_CANE: u16 = 65;
pub const TILE_IRON_BLOCK: u16 = 66;
// Dimensão infernal: rocha, quartzo, pedra luminosa, areia de almas,
// magma, árvore/fungo carmesim, portal e porco-zumbi.
pub const TILE_NETHERRACK: u16 = 67;
pub const TILE_QUARTZ_ORE: u16 = 68;
pub const TILE_GLOWSTONE: u16 = 69;
pub const TILE_SOUL_SAND: u16 = 70;
pub const TILE_MAGMA: u16 = 71;
pub const TILE_CRIMSON_STEM: u16 = 72;
pub const TILE_CRIMSON_STEM_TOP: u16 = 73;
pub const TILE_CRIMSON_LEAVES: u16 = 74;
pub const TILE_INFERNAL_FUNGUS: u16 = 75;
pub const TILE_PORTAL: u16 = 76;
pub const TILE_QUARTZ_BLOCK: u16 = 77;
pub const TILE_PIG_ZOMBIE: u16 = 78;
pub const TILE_PIG_ZOMBIE_FACE: u16 = 79;
// Tech unificada: máquinas, cabo, conduíte e materiais base.
pub const TILE_GENERATOR: u16 = 80;
pub const TILE_BATTERY: u16 = 81;
pub const TILE_CRUSHER: u16 = 82;
pub const TILE_ELECTRIC_FURNACE: u16 = 83;
pub const TILE_COMPRESSOR: u16 = 84;
pub const TILE_CABLE: u16 = 85;
pub const TILE_CONDUIT: u16 = 86;
pub const TILE_IRON_DUST: u16 = 87;
pub const TILE_COPPER_DUST: u16 = 88;
pub const TILE_GOLD_DUST: u16 = 89;
pub const TILE_PLATE: u16 = 90;
pub const TILE_COPPER_WIRE: u16 = 91;
pub const TILE_CIRCUIT: u16 = 92;
// Armazenamento digital unificado: controlador, drive, terminal,
// interface, CPU de crafting e celula de armazenamento.
pub const TILE_STORAGE_CONTROLLER: u16 = 93;
pub const TILE_STORAGE_DRIVE: u16 = 94;
pub const TILE_STORAGE_TERMINAL: u16 = 95;
pub const TILE_STORAGE_INTERFACE: u16 = 96;
pub const TILE_CRAFTING_CPU: u16 = 97;
pub const TILE_STORAGE_CELL: u16 = 98;
// Cinética própria: eixo, engrenagens, fontes, máquinas, correia, funil.
pub const TILE_SHAFT: u16 = 99;
pub const TILE_GEAR: u16 = 100;
pub const TILE_LARGE_GEAR: u16 = 101;
pub const TILE_GEARBOX: u16 = 102;
pub const TILE_WATERWHEEL: u16 = 103;
pub const TILE_HAND_CRANK: u16 = 104;
pub const TILE_ELECTRIC_MOTOR: u16 = 105;
pub const TILE_MILLSTONE: u16 = 106;
pub const TILE_PRESS: u16 = 107;
pub const TILE_MIXER: u16 = 108;
pub const TILE_SAW: u16 = 109;
pub const TILE_BELT: u16 = 110;
pub const TILE_HOPPER: u16 = 111;
// Vila/aldeões: estações de trabalho, caminho, moeda, comida especial,
// rosto/roupas por profissão e golem (desenho próprio por código).
pub const TILE_COMPOSTER: u16 = 112;
pub const TILE_GRINDSTONE: u16 = 113;
pub const TILE_LECTERN: u16 = 114;
pub const TILE_BREWING_STAND: u16 = 115;
pub const TILE_DIRT_PATH: u16 = 116;
pub const TILE_EMERALD: u16 = 117;
pub const TILE_GOLDEN_APPLE: u16 = 118;
pub const TILE_VILLAGER_FACE: u16 = 119;
pub const TILE_VILLAGER_FARMER: u16 = 120;
pub const TILE_VILLAGER_SMITH: u16 = 121;
pub const TILE_VILLAGER_LIBRARIAN: u16 = 122;
pub const TILE_VILLAGER_CLERIC: u16 = 123;
pub const TILE_GOLEM: u16 = 124;
pub const TILE_GOLEM_FACE: u16 = 125;
// Dimensão final/progressão: fortaleza, ilha do vazio, portal final,
// cristal, coro, itens de olho/perola/blaze e modelos próprios.
pub const TILE_STONE_BRICKS: u16 = 126;
pub const TILE_VOID_STONE: u16 = 127;
pub const TILE_FINAL_FRAME: u16 = 128;
pub const TILE_FINAL_FRAME_EYE: u16 = 129;
pub const TILE_FINAL_PORTAL: u16 = 130;
pub const TILE_CRYSTAL: u16 = 131;
pub const TILE_CHORUS_STEM: u16 = 132;
pub const TILE_CHORUS_FLOWER: u16 = 133;
pub const TILE_INFERNAL_BRICKS: u16 = 134;
pub const TILE_DRAGON_EGG: u16 = 135;
pub const TILE_BLAZE_SPAWNER: u16 = 136;
pub const TILE_ENDER_PEARL: u16 = 137;
pub const TILE_BLAZE_ROD: u16 = 138;
pub const TILE_BLAZE_POWDER: u16 = 139;
pub const TILE_EYE_OF_ENDER: u16 = 140;
pub const TILE_CHORUS_FRUIT: u16 = 141;
pub const TILE_ENDERMAN: u16 = 142;
pub const TILE_ENDERMAN_FACE: u16 = 143;
pub const TILE_BLAZE: u16 = 144;
pub const TILE_BLAZE_FACE: u16 = 145;
pub const TILE_DRAGON: u16 = 146;
pub const TILE_DRAGON_FACE: u16 = 147;
pub const TILE_STAR: u16 = 148;
// Biomas/clima/estruturas (tiles 149..172): neve/gelo, plantas de
// bioma, madeiras próprias, arenito, TNT, placa, caldeirão e musgo.
pub const TILE_SNOW: u16 = 149;
pub const TILE_ICE: u16 = 150;
pub const TILE_CACTUS_SIDE: u16 = 151;
pub const TILE_CACTUS_TOP: u16 = 152;
pub const TILE_DEAD_BUSH: u16 = 153;
pub const TILE_SPRUCE_LOG_SIDE: u16 = 154;
pub const TILE_SPRUCE_LOG_TOP: u16 = 155;
pub const TILE_SPRUCE_LEAVES: u16 = 156;
pub const TILE_JUNGLE_LOG_SIDE: u16 = 157;
pub const TILE_JUNGLE_LEAVES: u16 = 158;
pub const TILE_ACACIA_LOG_SIDE: u16 = 159;
pub const TILE_ACACIA_LEAVES: u16 = 160;
pub const TILE_SANDSTONE_SIDE: u16 = 161;
pub const TILE_SANDSTONE_TOP: u16 = 162;
pub const TILE_TNT_SIDE: u16 = 163;
pub const TILE_TNT_TOP: u16 = 164;
pub const TILE_PRESSURE_PLATE: u16 = 165;
pub const TILE_CAULDRON_SIDE: u16 = 166;
pub const TILE_CAULDRON_TOP: u16 = 167;
pub const TILE_MOSSY_COBBLESTONE: u16 = 168;
pub const TILE_SPRUCE_PLANKS: u16 = 169;
pub const TILE_TALL_GRASS: u16 = 170;
pub const TILE_FLOWER: u16 = 171;
// Alquimia (tiles 172..231): verruga infernal, cenoura e melancia em
// estágios, garrafas por tipo de poção (14 de beber + 14 arremessáveis,
// na ordem de `alchemy::POTION_KINDS`) e ingredientes.
pub const TILE_NETHER_WART_0: u16 = 172;
pub const TILE_NETHER_WART_1: u16 = 173;
pub const TILE_NETHER_WART_2: u16 = 174;
pub const TILE_NETHER_WART_3: u16 = 175;
pub const TILE_CARROT_0: u16 = 176;
pub const TILE_CARROT_1: u16 = 177;
pub const TILE_CARROT_2: u16 = 178;
pub const TILE_CARROT_3: u16 = 179;
pub const TILE_MELON_STEM_0: u16 = 180;
pub const TILE_MELON_STEM_1: u16 = 181;
pub const TILE_MELON_STEM_2: u16 = 182;
pub const TILE_MELON_STEM_3: u16 = 183;
pub const TILE_MELON_SIDE: u16 = 184;
pub const TILE_MELON_TOP: u16 = 185;
pub const TILE_GLASS_BOTTLE: u16 = 186;
pub const TILE_WATER_BOTTLE: u16 = 187;
pub const TILE_POTION_BASE: u16 = 188;
pub const TILE_SPLASH_POTION_BASE: u16 = 202;
pub const TILE_NETHER_WART_ITEM: u16 = 216;
pub const TILE_SPIDER_EYE: u16 = 217;
pub const TILE_FERMENTED_SPIDER_EYE: u16 = 218;
pub const TILE_GHAST_TEAR: u16 = 219;
pub const TILE_GLISTENING_MELON: u16 = 220;
pub const TILE_GOLDEN_CARROT: u16 = 221;
pub const TILE_RABBIT_FOOT: u16 = 222;
pub const TILE_CARROT_ITEM: u16 = 223;
pub const TILE_MELON_SLICE: u16 = 224;
pub const TILE_MELON_SEEDS: u16 = 225;
pub const TILE_MAGMA_CREAM: u16 = 226;
pub const TILE_PUFFERFISH: u16 = 227;
pub const TILE_RAW_RABBIT: u16 = 228;
pub const TILE_COOKED_RABBIT: u16 = 229;
pub const TILE_STRING: u16 = 230;
// Chefe wither/farol/voo: crânio, farol, estrela, élitros, foguete,
// osso, blocos minerais da pirâmide e modelos escuros próprios.
pub const TILE_WITHER_SKULL: u16 = 231;
pub const TILE_BEACON_SIDE: u16 = 232;
pub const TILE_BEACON_TOP: u16 = 233;
pub const TILE_NETHER_STAR: u16 = 234;
pub const TILE_ELYTRA: u16 = 235;
pub const TILE_FIREWORK: u16 = 236;
pub const TILE_BONE: u16 = 237;
pub const TILE_GOLD_BLOCK: u16 = 238;
pub const TILE_DIAMOND_BLOCK: u16 = 239;
pub const TILE_EMERALD_BLOCK: u16 = 240;
pub const TILE_WITHER_SKELETON: u16 = 241;
pub const TILE_WITHER_SKELETON_FACE: u16 = 242;
pub const TILE_WITHER_BOSS: u16 = 243;
pub const TILE_WITHER_BOSS_FACE: u16 = 244;
// Vila refinada (foto do David 2026-12-12): pele lateral do aldeão
// (rosto só na frente), calça/sapato, topo da composteira com composto.
pub const TILE_VILLAGER_SKIN: u16 = 245;
pub const TILE_VILLAGER_LEGS: u16 = 246;
pub const TILE_COMPOSTER_TOP: u16 = 247;
pub const TILE_STRAW: u16 = 248;
// Rachadura de quebra (overlay transparente p/ compor sobre a face
// do bloco): 4 estágios, do trinco fino à rachadura densa.
pub const TILE_CRACK_0: u16 = 249;
pub const TILE_CRACK_1: u16 = 250;
pub const TILE_CRACK_2: u16 = 251;
pub const TILE_CRACK_3: u16 = 252;
// Mobs com corpo/rosto próprios (antes reusavam tile de outro mob ou
// de item: aranha com pele de enderman + olho-item, coelho com lã +
// rosto de ovelha, ghast com neve + lágrima-item, zumbi sem rosto).
// Desenho procedural próprio aqui; com pacote externo, o texpack
// recorta as folhas entity/... correspondentes.
pub const TILE_SPIDER: u16 = 253;
pub const TILE_SPIDER_FACE: u16 = 254;
pub const TILE_RABBIT: u16 = 255;
pub const TILE_RABBIT_FACE: u16 = 256;
pub const TILE_GHAST: u16 = 257;
pub const TILE_GHAST_FACE: u16 = 258;
pub const TILE_ZOMBIE_FACE: u16 = 259;
pub const TILE_SHEEP_BODY: u16 = 260;
pub const TILE_SHEEP_LEG: u16 = 261;
pub const TILE_PIG_ZOMBIE_TORSO: u16 = 262;
pub const TILE_PIG_ZOMBIE_LEGS: u16 = 263;
pub const TILE_VILLAGER_ROBE: u16 = 264;
// Pele da ovelha (cabeça/corpo sob a lã): sem ela a cabeça usava o
// tile de lã nas laterais e virava um cubo de lã engolindo o rosto
// (foto do David, 2026-12-12).
pub const TILE_SHEEP_SKIN: u16 = 265;
// Faces de modelo de bloco (v-modelos-bloco): texturas que os models
// JSON reais referenciam e que antes não tinham tile (lateral da
// fornalha, frente da bancada, interior do funil/caldeirão...). Com
// pacote externo o texpack sobrescreve; sem pacote, desenho
// procedural próprio abaixo — a geometria do modelo continua valendo.
pub const TILE_FURNACE_SIDE: u16 = 266;
pub const TILE_CRAFTING_TABLE_FRONT: u16 = 267;
pub const TILE_PISTON_BOTTOM: u16 = 268;
pub const TILE_PISTON_INNER: u16 = 269;
pub const TILE_COMPOSTER_BOTTOM: u16 = 270;
pub const TILE_COMPOSTER_COMPOST: u16 = 271;
pub const TILE_HOPPER_TOP: u16 = 272;
pub const TILE_HOPPER_INSIDE: u16 = 273;
pub const TILE_CAULDRON_INNER: u16 = 274;
pub const TILE_CAULDRON_BOTTOM: u16 = 275;
pub const TILE_LECTERN_FRONT: u16 = 276;
pub const TILE_LECTERN_TOP: u16 = 277;
pub const TILE_LECTERN_BASE: u16 = 278;
pub const TILE_GRINDSTONE_PIVOT: u16 = 279;
pub const TILE_GRINDSTONE_ROUND: u16 = 280;
pub const TILE_BREWING_STAND_SIDE: u16 = 281;
pub const TILE_ENCHANTING_TABLE_BOTTOM: u16 = 282;
pub const TILE_CACTUS_BOTTOM: u16 = 283;
pub const TILE_DIRT_PATH_SIDE: u16 = 284;
pub const TILE_FARMLAND_DRY: u16 = 285;
pub const TILE_REDSTONE_TORCH_OFF: u16 = 286;
pub const TILE_CHIPPED_ANVIL_TOP: u16 = 287;
pub const TILE_DAMAGED_ANVIL_TOP: u16 = 288;
pub const TILE_END_PORTAL_FRAME_TOP: u16 = 289;
pub const TILE_REDSTONE_DUST_LINE: u16 = 290;
pub const TILE_REDSTONE_DUST_OVERLAY: u16 = 291;
pub const TILE_DARK_OAK_LOG_SIDE: u16 = 292;
// Novos minérios: esmeralda em pedra + variantes de ardósia
// profunda (fundo estratificado escuro, veio na cor do mineral).
pub const TILE_EMERALD_ORE: u16 = 293;
pub const TILE_DEEPSLATE_COAL_ORE: u16 = 294;
pub const TILE_DEEPSLATE_COPPER_ORE: u16 = 295;
pub const TILE_DEEPSLATE_IRON_ORE: u16 = 296;
pub const TILE_DEEPSLATE_GOLD_ORE: u16 = 297;
pub const TILE_DEEPSLATE_LAPIS_ORE: u16 = 298;
pub const TILE_DEEPSLATE_REDSTONE_ORE: u16 = 299;
pub const TILE_DEEPSLATE_DIAMOND_ORE: u16 = 300;
pub const TILE_DEEPSLATE_EMERALD_ORE: u16 = 301;
// Blocos faltantes (v12): alçapão, lanterna e trilho (reto/curva).
// Cerca/portão reusam tábuas e muro reusa pedregulho, como no
// clássico (a forma é que muda, não a textura).
pub const TILE_OAK_TRAPDOOR: u16 = 302;
pub const TILE_LANTERN: u16 = 303;
pub const TILE_RAIL: u16 = 304;
pub const TILE_RAIL_CORNER: u16 = 305;
// Quatro faces próprias do bolo (incluindo o miolo exposto).
pub const TILE_CAKE_TOP: u16 = 306;
pub const TILE_CAKE_SIDE: u16 = 307;
pub const TILE_CAKE_BOTTOM: u16 = 308;
pub const TILE_CAKE_INNER: u16 = 309;
/// Tiles-base (índices TILE_* estáveis): 0..TILE_BASE_COUNT.
pub const TILE_DRAGON_BREATH: u16 = 310;
pub const TILE_PURPUR: u16 = 311;
pub const TILE_PURPUR_PILLAR: u16 = 312;
pub const TILE_PURPUR_PILLAR_TOP: u16 = 313;
pub const TILE_END_STONE_BRICKS: u16 = 314;
pub const TILE_END_ROD: u16 = 315;
pub const TILE_MAGENTA_GLASS: u16 = 316;
pub const TILE_SHULKER_SHELL: u16 = 317;
pub const TILE_LEATHER_HORSE_ARMOR: u16 = 318;
pub const TILE_IRON_HORSE_ARMOR: u16 = 319;
pub const TILE_GOLDEN_HORSE_ARMOR: u16 = 320;
pub const TILE_DIAMOND_HORSE_ARMOR: u16 = 321;
pub const TILE_POPPED_CHORUS_FRUIT: u16 = 322;
pub const TILE_BASE_COUNT: u32 = 323;

/// Tiles naturais mais repetidos no mundo, com 4 variantes de desenho
/// cada (mesma paleta, ruído diferente) para o mesmo bloco não repetir
/// o desenho idêntico em toda posição. A variante 0 é a camada do
/// próprio tile; as variantes 1..=3 ficam em camadas extras no fim do
/// atlas, a partir de `VARIANT_BASE`, 3 por tile nesta ordem.
pub const VARIANT_TILES: &[u16] = &[
    TILE_GRASS_TOP, TILE_GRASS_SIDE, TILE_DIRT, TILE_STONE, TILE_SAND,
    TILE_LOG_SIDE, TILE_LOG_TOP, TILE_LEAVES, TILE_PLANKS, TILE_BEDROCK,
    TILE_COBBLESTONE, TILE_DEEPSLATE, TILE_GRAVEL, TILE_NETHERRACK,
    TILE_VOID_STONE, TILE_SNOW, TILE_ICE, TILE_SPRUCE_LOG_SIDE,
    TILE_SPRUCE_LEAVES, TILE_JUNGLE_LEAVES, TILE_ACACIA_LEAVES,
    TILE_CRIMSON_LEAVES, TILE_SANDSTONE_SIDE, TILE_DIRT_PATH,
    TILE_FARMLAND_TOP, TILE_MOSSY_COBBLESTONE, TILE_SPRUCE_PLANKS,
    TILE_OBSIDIAN,
];
/// Primeira camada de variante no atlas (= TILE_BASE_COUNT).
pub const VARIANT_BASE: u32 = TILE_BASE_COUNT;
/// Total de camadas do atlas (tiles-base + 3 variantes por tile da lista).
pub const TILE_COUNT: u32 = TILE_BASE_COUNT + VARIANT_TILES.len() as u32 * 3;
/// Sprite de efeito após as folhas de entidade anteriores ao esqueleto.
/// Não desloca índices nem variantes anteriores.
pub const TILE_HEART_PARTICLE: u16 =
    (TILE_COUNT + crate::mob_model::EntitySheet::Skeleton as u32) as u16;
/// Atlas: tiles/variantes, folhas de entidade e sprite de efeito.
pub const TILE_ARROW: u16 = TILE_HEART_PARTICLE + 2;
pub const TILE_BONE_MEAL: u16 = TILE_ARROW + 1;
pub const TILE_BOW: u16 = TILE_BONE_MEAL + 2;
pub const TILE_POTATO_CROP_0: u16 = TILE_BOW + 1;
pub const TILE_POTATO_CROP_LAST: u16 = TILE_POTATO_CROP_0 + 3;
pub const TILE_POTATO_ITEM: u16 = TILE_POTATO_CROP_LAST + 1;
pub const TILE_BAKED_POTATO: u16 = TILE_POTATO_ITEM + 1;
pub const TILE_BROWN_MUSHROOM: u16 = TILE_BAKED_POTATO + 1;
pub const TILE_RED_MUSHROOM: u16 = TILE_BROWN_MUSHROOM + 1;
pub const TILE_BOWL: u16 = TILE_RED_MUSHROOM + 1;
pub const TILE_MUSHROOM_STEW: u16 = TILE_BOWL + 1;
pub const TILE_COMPASS_FIRST: u16 = TILE_MUSHROOM_STEW + 1;
pub const TILE_OAK_BOAT: u16 = TILE_COMPASS_FIRST + crate::compass::FRAMES as u16;
pub const TILE_SHIELD: u16 = TILE_OAK_BOAT + 1;
pub const TILE_MINECART: u16 = TILE_SHIELD + 1;
pub const TILE_POWERED_RAIL_OFF: u16 = TILE_MINECART + 1;
pub const TILE_POWERED_RAIL_ON: u16 = TILE_POWERED_RAIL_OFF + 1;
pub const TILE_DETECTOR_RAIL_OFF: u16 = TILE_POWERED_RAIL_ON + 1;
pub const TILE_DETECTOR_RAIL_ON: u16 = TILE_DETECTOR_RAIL_OFF + 1;
pub const TILE_ACTIVATOR_RAIL_OFF: u16 = TILE_DETECTOR_RAIL_ON + 1;
pub const TILE_ACTIVATOR_RAIL_ON: u16 = TILE_ACTIVATOR_RAIL_OFF + 1;
pub const TILE_BEETROOT_CROP_0: u16 = TILE_ACTIVATOR_RAIL_ON + 1;
pub const TILE_BEETROOT_CROP_LAST: u16 = TILE_BEETROOT_CROP_0 + 3;
pub const TILE_BEETROOT_SEEDS: u16 = TILE_BEETROOT_CROP_LAST + 1;
pub const TILE_BEETROOT_ITEM: u16 = TILE_BEETROOT_SEEDS + 1;
pub const TILE_BEETROOT_SOUP: u16 = TILE_BEETROOT_ITEM + 1;
pub const TILE_SADDLE: u16 = TILE_BEETROOT_SOUP + 1;
pub const TILE_LADDER: u16 = TILE_SADDLE + 1;
pub const TILE_CAMPFIRE_LIT: u16 = TILE_LADDER + 1;
pub const TILE_CAMPFIRE_UNLIT: u16 = TILE_CAMPFIRE_LIT + 1;
pub const TILE_COD_BUCKET: u16 = TILE_CAMPFIRE_UNLIT + 1;
pub const TILE_DARK_OAK_LOG_TOP: u16 = TILE_COD_BUCKET + 1;
pub const TILE_DARK_OAK_LEAVES: u16 = TILE_DARK_OAK_LOG_TOP + 1;
pub const TILE_PUMPKIN_STEM_0: u16 = TILE_DARK_OAK_LEAVES + 1;
pub const TILE_PUMPKIN_STEM_LAST: u16 = TILE_PUMPKIN_STEM_0 + 3;
pub const TILE_PUMPKIN_SIDE: u16 = TILE_PUMPKIN_STEM_LAST + 1;
pub const TILE_PUMPKIN_TOP: u16 = TILE_PUMPKIN_SIDE + 1;
pub const TILE_CARVED_PUMPKIN_FACE: u16 = TILE_PUMPKIN_TOP + 1;
pub const TILE_JACK_FACE: u16 = TILE_CARVED_PUMPKIN_FACE + 1;
pub const TILE_PUMPKIN_SEEDS: u16 = TILE_JACK_FACE + 1;
pub const TILE_SMOKER_SIDE: u16 = TILE_PUMPKIN_SEEDS + 1;
pub const TILE_SMOKER_TOP: u16 = TILE_SMOKER_SIDE + 1;
pub const WATER_ANIM_FRAMES: u16 = 32;
// Âncora equivalente para limitar a profundidade de consultas const em
// crates consumidores. A asserção garante que nenhum índice mudou.
pub const TILE_WATER_STILL_BASE: u16 = TILE_HEART_PARTICLE + 50 + crate::compass::FRAMES as u16;
const _: () = assert!(TILE_WATER_STILL_BASE == TILE_SMOKER_TOP + 1);
pub const TILE_WATER_FLOW_BASE: u16 = TILE_WATER_STILL_BASE + WATER_ANIM_FRAMES;
pub const WATER_FLOW_FACE_FLAG: u32 = 1 << 20;
pub const WATER_FLOW_REPEAT_FLAG: u32 = 1 << 21;
pub const TILE_ENDER_CHEST_SHEET: u16 = TILE_WATER_FLOW_BASE + WATER_ANIM_FRAMES;
// Nova camada no fim: nenhum índice antigo, inclusive água e mobs, muda.
pub const TILE_SMOOTH_STONE_SLAB_SIDE: u16 = TILE_ENDER_CHEST_SHEET + 1;
pub const TILE_SMOKER_FRONT: u16 = TILE_SMOOTH_STONE_SLAB_SIDE + 1;
pub const TILE_SMOKER_BOTTOM: u16 = TILE_SMOKER_FRONT + 1;
/// Sprite do item que cai, separado dos dois materiais da porta no mundo.
pub const TILE_OAK_DOOR_DROP: u16 = TILE_SMOKER_BOTTOM + 1;
pub const TILE_FURNACE_LIT: u16 = TILE_OAK_DOOR_DROP + 1;
pub const TILE_SMOKER_LIT: u16 = TILE_FURNACE_LIT + 1;
pub const TILE_SALMON: u16 = TILE_SMOKER_LIT + 1;
pub const TILE_COOKED_SALMON: u16 = TILE_SALMON + 1;
pub const TILE_TROPICAL_FISH: u16 = TILE_COOKED_SALMON + 1;
pub const TILE_ITEM_FRAME: u16 = TILE_TROPICAL_FISH + 1;
pub const TILE_ITEM_FRAME_BACK: u16 = TILE_ITEM_FRAME + 1;
pub const TILE_ITEM_FRAME_WOOD: u16 = TILE_ITEM_FRAME_BACK + 1;
pub const TILE_INK_SAC:u16=TILE_ITEM_FRAME_WOOD+1;
pub const TILE_GLOW_INK_SAC:u16=TILE_INK_SAC+1;
pub const TILE_SQUID_SHEET:u16=TILE_GLOW_INK_SAC+1;
pub const TILE_GLOW_SQUID_SHEET:u16=TILE_SQUID_SHEET+1;
pub const TILE_GLOW_ITEM_FRAME:u16=TILE_GLOW_SQUID_SHEET+1;
pub const TILE_GLOW_FRAME_BACK:u16=TILE_GLOW_ITEM_FRAME+1;
pub const TILE_OAK_SIGN:u16=TILE_GLOW_FRAME_BACK+1;
pub const TILE_OAK_SIGN_SHEET:u16=TILE_OAK_SIGN+1;
pub const TILE_COLORED_WOOL_FIRST:u16=TILE_OAK_SIGN_SHEET+1;
pub const TILE_DANDELION:u16=TILE_COLORED_WOOL_FIRST+15;
pub const TILE_BEE_NEST_TOP:u16=TILE_DANDELION+1;
pub const TILE_BEE_NEST_SIDE:u16=TILE_BEE_NEST_TOP+1;
pub const TILE_BEE_NEST_BOTTOM:u16=TILE_BEE_NEST_SIDE+1;
pub const TILE_BEE_NEST_FRONT:u16=TILE_BEE_NEST_BOTTOM+1;
pub const TILE_BEE_NEST_FULL:u16=TILE_BEE_NEST_FRONT+1;
pub const TILE_BEEHIVE_END:u16=TILE_BEE_NEST_FULL+1;
pub const TILE_BEEHIVE_SIDE:u16=TILE_BEEHIVE_END+1;
pub const TILE_BEEHIVE_FRONT:u16=TILE_BEEHIVE_SIDE+1;
pub const TILE_BEEHIVE_FULL:u16=TILE_BEEHIVE_FRONT+1;
pub const TILE_HONEYCOMB:u16=TILE_BEEHIVE_FULL+1;
pub const TILE_HONEY_BOTTLE:u16=TILE_HONEYCOMB+1;
pub const TILE_HONEYCOMB_BLOCK:u16=TILE_HONEY_BOTTLE+1;
pub const TILE_BEE_SHEET:u16=TILE_HONEYCOMB_BLOCK+1;
// Camadas próprias relativas, após os quatro sheets de abelha.
pub const TILE_OBSERVER_FRONT:u16=TILE_BEE_SHEET+4;
pub const TILE_OBSERVER_BACK:u16=TILE_OBSERVER_FRONT+1;
pub const TILE_OBSERVER_BACK_ON:u16=TILE_OBSERVER_BACK+1;
pub const TILE_OBSERVER_SIDE:u16=TILE_OBSERVER_BACK_ON+1;
pub const TILE_OBSERVER_TOP:u16=TILE_OBSERVER_SIDE+1;
// Quadros: slots reservados após todos os legados. Apenas arte própria
// neutra quando não há recurso local; o catálogo decide a colocação.
pub const TILE_PAINTING_FIRST:u16=TILE_OBSERVER_TOP+1;
pub const TILE_PAINTING_BACK:u16=TILE_PAINTING_FIRST+crate::painting::MAX_VARIANTS as u16;
pub const TILE_PAINTING_ITEM:u16=TILE_PAINTING_BACK+1;
pub const TILE_HONEY_BLOCK_TOP:u16=TILE_PAINTING_ITEM+1;
pub const TILE_HONEY_BLOCK_SIDE:u16=TILE_HONEY_BLOCK_TOP+1;
pub const TILE_HONEY_BLOCK_BOTTOM:u16=TILE_HONEY_BLOCK_SIDE+1;
pub const TILE_CHAIN_BLOCK:u16=TILE_HONEY_BLOCK_BOTTOM+1;
pub const TILE_CHAIN_ITEM:u16=TILE_CHAIN_BLOCK+1;
pub const TILE_STRIPPED_OAK_SIDE:u16=TILE_CHAIN_ITEM+1;
pub const TILE_STRIPPED_OAK_TOP:u16=TILE_STRIPPED_OAK_SIDE+1;
pub const TILE_HANGING_OAK_ITEM:u16=TILE_STRIPPED_OAK_TOP+1;
pub const TILE_HANGING_OAK_SHEET:u16=TILE_HANGING_OAK_ITEM+1;
pub const TILE_ARMOR_STAND_ITEM:u16=TILE_HANGING_OAK_SHEET+1;
pub const TILE_ARMOR_STAND_SHEET:u16=TILE_ARMOR_STAND_ITEM+1;
pub const TILE_FLOWER_POT:u16=TILE_ARMOR_STAND_SHEET+1;
pub const TILE_FLOWER_POT_ITEM:u16=TILE_FLOWER_POT+1;
pub const TILE_CLAY:u16=TILE_FLOWER_POT_ITEM+1;
pub const TILE_CLAY_BALL:u16=TILE_CLAY+1;
pub const TILE_BRICK_ITEM:u16=TILE_CLAY_BALL+1;
pub const TILE_MOOSHROOM_RED_SHEET:u16=TILE_BRICK_ITEM+1;
pub const TILE_MOOSHROOM_BROWN_SHEET:u16=TILE_MOOSHROOM_RED_SHEET+1;
pub const TILE_RABBIT_HIDE:u16=TILE_MOOSHROOM_BROWN_SHEET+1;
pub const TILE_COOKED_COD:u16=TILE_RABBIT_HIDE+1;
pub const TILE_CARROT_ON_A_STICK:u16=TILE_COOKED_COD+1;
pub const TILE_PIG_SADDLE:u16=TILE_CARROT_ON_A_STICK+1;
pub const TILE_WOLF_SHEET:u16=TILE_PIG_SADDLE+1;
#[cfg(feature="experimental-jukebox")]
pub const TILE_JUKEBOX_SIDE:u16=TILE_WOLF_SHEET+3;
#[cfg(feature="experimental-jukebox")]
pub const TILE_JUKEBOX_TOP:u16=TILE_JUKEBOX_SIDE+1;
#[cfg(feature="experimental-jukebox")]
pub const TILE_JUKEBOX_DISC_FIRST:u16=TILE_JUKEBOX_TOP+1;
#[cfg(feature="experimental-jukebox")]
pub const TILE_DROPPER_FRONT:u16=TILE_JUKEBOX_DISC_FIRST+crate::jukebox::DISC_NAMES.len() as u16;
#[cfg(not(feature="experimental-jukebox"))]
pub const TILE_DROPPER_FRONT:u16=TILE_WOLF_SHEET+3;
pub const TILE_DROPPER_VERTICAL:u16=TILE_DROPPER_FRONT+1;
pub const TILE_DISPENSER_FRONT:u16=TILE_DROPPER_VERTICAL+1;
pub const TILE_DISPENSER_VERTICAL:u16=TILE_DISPENSER_FRONT+1;
pub const TILE_BARREL_TOP:u16=TILE_DISPENSER_VERTICAL+1;
pub const TILE_BARREL_SIDE:u16=TILE_BARREL_TOP+1;
pub const TILE_BARREL_BOTTOM:u16=TILE_BARREL_SIDE+1;
pub const TILE_BARREL_OPEN:u16=TILE_BARREL_BOTTOM+1;
// Anchor the appended atlas range without recursive const evaluation in downstream crates.
#[cfg(feature="experimental-jukebox")]
pub const TILE_RABBIT_STEW:u16=757;
#[cfg(not(feature="experimental-jukebox"))]
pub const TILE_RABBIT_STEW:u16=736;
const _:()=assert!(TILE_RABBIT_STEW==TILE_BARREL_OPEN+1);
pub const TILE_PUMPKIN_PIE:u16=TILE_RABBIT_STEW+1;
pub const TILE_POISONOUS_POTATO:u16=TILE_PUMPKIN_PIE+1;
pub const TILE_COCOA_STAGE_0:u16=TILE_POISONOUS_POTATO+1;
pub const TILE_COCOA_STAGE_LAST:u16=TILE_COCOA_STAGE_0+2;
pub const TILE_COCOA_BEANS:u16=TILE_COCOA_STAGE_LAST+1;
pub const TILE_COOKIE:u16=TILE_COCOA_BEANS+1;
/// The sixteen tamed skins are pre-composited at startup from the local mask.
pub const TILE_WOLF_COLLAR_FIRST:u16=TILE_COOKIE+1;
#[cfg(not(feature="qa-wolf-entity-atlas"))]
pub const TILE_ARMADILLO_SCUTE:u16=TILE_WOLF_COLLAR_FIRST+16;
#[cfg(feature="qa-wolf-entity-atlas")]
pub const TILE_ARMADILLO_SCUTE:u16=TILE_WOLF_COLLAR_FIRST;
/// Low 16 bits stay the original base tile; flow flags 20/21 remain untouched.
pub const ENTITY_ATLAS_FLAG:u32=1<<23;
pub const fn entity_atlas_tile(base:u16,layer:u8)->u32{base as u32|ENTITY_ATLAS_FLAG|((layer as u32)<<24)}
pub const fn wolf_collar_tile(color:crate::dye_palette::DyeColor)->u16{TILE_WOLF_COLLAR_FIRST+color as u16}
pub const TILE_BRUSH:u16=TILE_ARMADILLO_SCUTE+1;
pub const TILE_ARMADILLO_SHEET:u16=TILE_BRUSH+1;
pub const TILE_WOLF_ARMOR_ITEM:u16=TILE_ARMADILLO_SHEET+1;
pub const TILE_SALMON_BUCKET:u16=TILE_WOLF_ARMOR_ITEM+1;
pub const TILE_SALMON_SHEET:u16=TILE_SALMON_BUCKET+1;
pub const TILE_SWEET_BERRY_FIRST:u16=TILE_SALMON_SHEET+1;
pub const TILE_SWEET_BERRIES:u16=TILE_SWEET_BERRY_FIRST+4;
pub const TILE_WITCH_BODY:u16=TILE_SWEET_BERRIES+1;
pub const TILE_WITCH_HAT:u16=TILE_WITCH_BODY+1;
pub const TILE_NOTE_BLOCK:u16=TILE_WITCH_HAT+1;
pub const TILE_NOTE_PARTICLE:u16=TILE_NOTE_BLOCK+1;
pub const TILE_CAVE_VINE_FIRST:u16=TILE_NOTE_PARTICLE+1;
pub const TILE_GLOW_BERRIES:u16=TILE_CAVE_VINE_FIRST+4;

pub const TILE_PUFFERFISH_BUCKET:u16=TILE_GLOW_BERRIES+1;
pub const TILE_PUFFERFISH_SHEET:u16=TILE_PUFFERFISH_BUCKET+1;
pub const TILE_TROPICAL_FISH_BUCKET:u16=TILE_PUFFERFISH_SHEET+1;
pub const TILE_TROPICAL_A:u16=TILE_TROPICAL_FISH_BUCKET+1;
pub const TILE_TROPICAL_B:u16=TILE_TROPICAL_A+1;
pub const TILE_TROPICAL_PATTERN_FIRST:u16=TILE_TROPICAL_B+1;
pub const TILE_SLIME_BALL:u16=TILE_TROPICAL_PATTERN_FIRST+12;
pub const TILE_SLIME_SHEET:u16=TILE_SLIME_BALL+1;
pub const TILE_MAGMA_CUBE_SHEET:u16=TILE_SLIME_SHEET+1;
pub const TILE_HUSK_SHEET:u16=TILE_MAGMA_CUBE_SHEET+1;
pub const TILE_CAVE_SPIDER_SHEET:u16=TILE_HUSK_SHEET+1;
pub const TILE_TIPPED_ARROW_FIRST:u16=TILE_CAVE_SPIDER_SHEET+1;
pub const TILE_STRAY_BODY:u16=TILE_TIPPED_ARROW_FIRST+12;
pub const TILE_STRAY_CLOTHING:u16=TILE_STRAY_BODY+1;
pub const TILE_LINGERING_FIRST:u16=TILE_STRAY_CLOTHING+1;
pub const TILE_LINGERING_PARTICLE_FIRST:u16=TILE_LINGERING_FIRST+12;
pub const TILE_REDSTONE_BLOCK:u16=TILE_LINGERING_PARTICLE_FIRST+8;
// Preserve the existing two compile-time profile shifts while breaking long
// const dependency chains at audited atlas milestones. Each literal is
// checked against its predecessor at compile time (all feature combinations).
pub const ATLAS_PROFILE_OFFSET:i32 = (if cfg!(feature="experimental-jukebox"){21}else{0}) - (if cfg!(feature="qa-wolf-entity-atlas"){16}else{0});
const fn atlas_anchor(base:u16)->u16{(base as i32+ATLAS_PROFILE_OFFSET) as u16}
/// Teia de aranha (mina abandonada): índice fixo, não desloca nada.
pub const TILE_COBWEB:u16=atlas_anchor(837);
const _:()=assert!(TILE_COBWEB==TILE_REDSTONE_BLOCK+1);
/// Camadas das Câmaras de Desafio QA (`camara_desafio::tile`):
/// TILE_COBWEB+1..=TILE_COBWEB+92. A faixa existe sempre (transparente
/// sem a feature) para nenhum índice depender da feature.
pub const TILE_CAMARAS_LAYERS:u16=92;
// Cavernas especiais (geodo/lush/dripstone): tiles novos só no fim do
// atlas, depois da teia e da faixa reservada das Câmaras QA.
pub const TILE_SMOOTH_BASALT_SIDE:u16=atlas_anchor(930);
const _:()=assert!(TILE_SMOOTH_BASALT_SIDE==TILE_COBWEB+1+TILE_CAMARAS_LAYERS);
pub const TILE_SMOOTH_BASALT_TOP:u16=TILE_SMOOTH_BASALT_SIDE+1;
pub const TILE_CALCITE:u16=TILE_SMOOTH_BASALT_TOP+1;
pub const TILE_AMETHYST_BLOCK:u16=TILE_CALCITE+1;
pub const TILE_BUDDING_AMETHYST:u16=TILE_AMETHYST_BLOCK+1;
pub const TILE_TINTED_GLASS:u16=TILE_BUDDING_AMETHYST+1;
pub const TILE_DRIPSTONE_BLOCK:u16=TILE_TINTED_GLASS+1;
/// Pontiagudo: ponta/tronco/meio/base para cima, depois para baixo.
pub const TILE_POINTED_FIRST:u16=TILE_DRIPSTONE_BLOCK+1;
pub const TILE_MOSS_BLOCK:u16=TILE_POINTED_FIRST+8;
pub const TILE_MOSS_CARPET:u16=TILE_MOSS_BLOCK+1;
pub const TILE_ROOTED_DIRT:u16=TILE_MOSS_CARPET+1;
pub const TILE_HANGING_ROOTS:u16=TILE_ROOTED_DIRT+1;
pub const TILE_AZALEA_TOP:u16=TILE_HANGING_ROOTS+1;
pub const TILE_AZALEA_SIDE:u16=TILE_AZALEA_TOP+1;
pub const TILE_FLOWERING_AZALEA_TOP:u16=TILE_AZALEA_SIDE+1;
pub const TILE_FLOWERING_AZALEA_SIDE:u16=TILE_FLOWERING_AZALEA_TOP+1;
pub const TILE_AZALEA_LEAVES:u16=TILE_FLOWERING_AZALEA_SIDE+1;
pub const TILE_FLOWERING_AZALEA_LEAVES:u16=TILE_AZALEA_LEAVES+1;
pub const TILE_SPORE_BLOSSOM:u16=TILE_FLOWERING_AZALEA_LEAVES+1;
pub const TILE_SPORE_BLOSSOM_BASE:u16=TILE_SPORE_BLOSSOM+1;
pub const TILE_BIG_DRIPLEAF_TOP:u16=TILE_SPORE_BLOSSOM_BASE+1;
pub const TILE_BIG_DRIPLEAF_SIDE:u16=TILE_BIG_DRIPLEAF_TOP+1;
pub const TILE_BIG_DRIPLEAF_STEM:u16=TILE_BIG_DRIPLEAF_SIDE+1;
pub const TILE_SMALL_DRIPLEAF_TOP:u16=TILE_BIG_DRIPLEAF_STEM+1;
pub const TILE_SMALL_DRIPLEAF_SIDE:u16=TILE_SMALL_DRIPLEAF_TOP+1;
pub const TILE_SMALL_DRIPLEAF_STEM_TOP:u16=TILE_SMALL_DRIPLEAF_SIDE+1;
pub const TILE_SMALL_DRIPLEAF_STEM_BOTTOM:u16=TILE_SMALL_DRIPLEAF_STEM_TOP+1;
/// Brotos de ametista: pequeno/médio/grande/aglomerado.
pub const TILE_AMETHYST_BUD_FIRST:u16=TILE_SMALL_DRIPLEAF_STEM_BOTTOM+1;
pub const TILE_AMETHYST_SHARD:u16=TILE_AMETHYST_BUD_FIRST+4;
pub const TILE_SPYGLASS:u16=TILE_AMETHYST_SHARD+1;
pub const TILE_CAVERN_LAST:u16=TILE_SPYGLASS;
// Bastião (fortaleza de piglins do Nether): tiles novos só no fim do
// atlas, depois das cavernas, sem deslocar nenhum índice existente.
pub const TILE_BLACKSTONE:u16=TILE_CAVERN_LAST+1;
pub const TILE_POLISHED_BLACKSTONE:u16=TILE_BLACKSTONE+1;
pub const TILE_POLISHED_BLACKSTONE_BRICKS:u16=TILE_POLISHED_BLACKSTONE+1;
pub const TILE_CRACKED_POLISHED_BLACKSTONE_BRICKS:u16=TILE_POLISHED_BLACKSTONE_BRICKS+1;
pub const TILE_CHISELED_POLISHED_BLACKSTONE:u16=TILE_CRACKED_POLISHED_BLACKSTONE_BRICKS+1;
pub const TILE_BASALT_SIDE:u16=TILE_CHISELED_POLISHED_BLACKSTONE+1;
pub const TILE_BASALT_TOP:u16=TILE_BASALT_SIDE+1;
pub const TILE_GILDED_BLACKSTONE:u16=TILE_BASALT_TOP+1;
pub const TILE_SOUL_LANTERN:u16=TILE_GILDED_BLACKSTONE+1;
/// Folhas de entidade do piglin e do piglin bruto (64×64 cada).
pub const TILE_PIGLIN_SHEET:u16=TILE_SOUL_LANTERN+1;
pub const TILE_PIGLIN_BRUTE_SHEET:u16=TILE_PIGLIN_SHEET+1;
pub const TILE_BASTION_LAST:u16=TILE_PIGLIN_BRUTE_SHEET;
// Monumento oceânico: tiles novos só no fim do atlas, depois do
// bastião (970..=980); nenhum índice existente se desloca.
pub const TILE_PRISMARINE:u16=TILE_BASTION_LAST+1;
pub const TILE_PRISMARINE_BRICKS:u16=TILE_PRISMARINE+1;
pub const TILE_DARK_PRISMARINE:u16=TILE_PRISMARINE_BRICKS+1;
pub const TILE_SEA_LANTERN:u16=TILE_DARK_PRISMARINE+1;
pub const TILE_SPONGE:u16=TILE_SEA_LANTERN+1;
pub const TILE_WET_SPONGE:u16=TILE_SPONGE+1;
pub const TILE_PRISMARINE_SHARD:u16=TILE_WET_SPONGE+1;
pub const TILE_PRISMARINE_CRYSTALS:u16=TILE_PRISMARINE_SHARD+1;
/// Corpo/olho do guardião (modelo por caixas, sem folha nova).
pub const TILE_GUARDIAN_BODY:u16=TILE_PRISMARINE_CRYSTALS+1;
pub const TILE_GUARDIAN_EYE:u16=TILE_GUARDIAN_BODY+1;
pub const TILE_MONUMENT_LAST:u16=TILE_GUARDIAN_EYE;
// Estruturas menores (posto/templo da selva/cabana/portal/tesouro):
// tiles novos só no fim do atlas, depois do monumento (981..=990);
// nenhum índice existente se desloca.
pub const TILE_IRON_BARS:u16=TILE_MONUMENT_LAST+1;
pub const TILE_CRYING_OBSIDIAN:u16=TILE_IRON_BARS+1;
pub const TILE_MOSSY_STONE_BRICKS:u16=TILE_CRYING_OBSIDIAN+1;
pub const TILE_CHISELED_STONE_BRICKS:u16=TILE_MOSSY_STONE_BRICKS+1;
pub const TILE_DARK_OAK_PLANKS:u16=TILE_CHISELED_STONE_BRICKS+1;
pub const TILE_OMINOUS_BANNER:u16=TILE_DARK_OAK_PLANKS+1;
pub const TILE_CROSSBOW:u16=TILE_OMINOUS_BANNER+1;
pub const TILE_HEART_OF_THE_SEA:u16=TILE_CROSSBOW+1;
/// Corpo/rosto do saqueador e do gato preto (modelo por caixas).
pub const TILE_PILLAGER_BODY:u16=TILE_HEART_OF_THE_SEA+1;
pub const TILE_PILLAGER_FACE:u16=TILE_PILLAGER_BODY+1;
pub const TILE_CAT_BODY:u16=TILE_PILLAGER_FACE+1;
pub const TILE_CAT_FACE:u16=TILE_CAT_BODY+1;
pub const TILE_MINOR_LAST:u16=TILE_CAT_FACE;
// Mansão da floresta: tiles deslocados p/ depois das estruturas
// menores (991..=1002), sem deslocar nenhum tile existente;
// tábuas têm tile próprio aqui (1003) e nas menores (995).
pub const TILE_DARK_OAK_PLANKS_MANSION:u16=TILE_MINOR_LAST+1;
pub const TILE_TOTEM:u16=TILE_DARK_OAK_PLANKS_MANSION+1;
/// Folhas de entidade do evocador, vindicador e vex (64×64 cada).
pub const TILE_EVOKER_SHEET:u16=TILE_TOTEM+1;
pub const TILE_VINDICATOR_SHEET:u16=TILE_EVOKER_SHEET+1;
pub const TILE_VEX_SHEET:u16=TILE_VINDICATOR_SHEET+1;
/// Presas do evocador (partícula/modelo transitório).
pub const TILE_EVOKER_FANGS:u16=TILE_VEX_SHEET+1;
pub const TILE_MANSION_LAST:u16=TILE_EVOKER_FANGS;
// Estruturas restantes (templo do deserto/iglu/naufrágio/ruínas
// oceânicas/fóssil): tiles novos só no fim do atlas, depois da
// mansão (1003..=1008); nenhum índice existente se desloca.
pub const TILE_CHISELED_SANDSTONE:u16=TILE_MANSION_LAST+1;
pub const TILE_CUT_SANDSTONE:u16=TILE_CHISELED_SANDSTONE+1;
pub const TILE_SMOOTH_SANDSTONE:u16=TILE_CUT_SANDSTONE+1;
pub const TILE_PACKED_ICE:u16=TILE_SMOOTH_SANDSTONE+1;
pub const TILE_RED_CARPET:u16=TILE_PACKED_ICE+1;
pub const TILE_BONE_BLOCK:u16=TILE_RED_CARPET+1;
pub const TILE_CRACKED_STONE_BRICKS:u16=TILE_BONE_BLOCK+1;
pub const TILE_ORANGE_TERRACOTTA:u16=TILE_CRACKED_STONE_BRICKS+1;
pub const TILE_BLUE_TERRACOTTA:u16=TILE_ORANGE_TERRACOTTA+1;
pub const TILE_TREASURE_MAP:u16=TILE_BLUE_TERRACOTTA+1;
pub const TILE_NAUTILUS_SHELL:u16=TILE_TREASURE_MAP+1;
/// Corpo/rosto do afogado e do zumbi aldeão (modelo por caixas).
pub const TILE_DROWNED_BODY:u16=TILE_NAUTILUS_SHELL+1;
pub const TILE_DROWNED_FACE:u16=TILE_DROWNED_BODY+1;
pub const TILE_ZOMBIE_VILLAGER_BODY:u16=TILE_DROWNED_FACE+1;
pub const TILE_ZOMBIE_VILLAGER_FACE:u16=TILE_ZOMBIE_VILLAGER_BODY+1;
pub const TILE_RESTANTES_LAST:u16=TILE_ZOMBIE_VILLAGER_FACE;
// Mobs novos (camelo/farejador/bogged/creaking + jardim palido):
// tiles so no fim do atlas, depois das estruturas restantes
// (1009..=1023); faixa 1024..=1043, sem deslocar existente.
pub const TILE_PALE_OAK_LOG_SIDE:u16=atlas_anchor(1024);
const _:()=assert!(TILE_PALE_OAK_LOG_SIDE==TILE_RESTANTES_LAST+1);
pub const TILE_PALE_OAK_LOG_TOP:u16=TILE_PALE_OAK_LOG_SIDE+1;
pub const TILE_PALE_OAK_LEAVES:u16=TILE_PALE_OAK_LOG_TOP+1;
pub const TILE_PALE_OAK_PLANKS:u16=TILE_PALE_OAK_LEAVES+1;
pub const TILE_PALE_MOSS:u16=TILE_PALE_OAK_PLANKS+1;
pub const TILE_CREAKING_HEART:u16=TILE_PALE_MOSS+1;
pub const TILE_SNIFFER_EGG:u16=TILE_CREAKING_HEART+1;
pub const TILE_TORCHFLOWER_SEEDS:u16=TILE_SNIFFER_EGG+1;
pub const TILE_TORCHFLOWER:u16=TILE_TORCHFLOWER_SEEDS+1;
pub const TILE_PITCHER_POD:u16=TILE_TORCHFLOWER+1;
pub const TILE_PITCHER_PLANT:u16=TILE_PITCHER_POD+1;
pub const TILE_ANCIENT_SPROUT:u16=TILE_PITCHER_PLANT+1;
/// Corpo/rosto dos quatro mobs (modelo por caixas, sem folha nova).
pub const TILE_CAMEL_BODY:u16=TILE_ANCIENT_SPROUT+1;
pub const TILE_CAMEL_FACE:u16=TILE_CAMEL_BODY+1;
pub const TILE_SNIFFER_BODY:u16=TILE_CAMEL_FACE+1;
pub const TILE_SNIFFER_FACE:u16=TILE_SNIFFER_BODY+1;
pub const TILE_BOGGED_BODY:u16=TILE_SNIFFER_FACE+1;
pub const TILE_BOGGED_FACE:u16=TILE_BOGGED_BODY+1;
pub const TILE_CREAKING_BODY:u16=TILE_BOGGED_FACE+1;
pub const TILE_CREAKING_FACE:u16=TILE_CREAKING_BODY+1;
pub const TILE_NEW_MOBS_LAST:u16=TILE_CREAKING_FACE;
// Arqueologia: tiles so no fim do atlas, depois dos mobs novos
// (1024..=1043); faixa 1044..=1089, sem deslocar existente.
/// Areia suspeita por estagio de escavacao (0 intacta .. 3 quase).
pub const TILE_SUSPICIOUS_SAND_FIRST:u16=TILE_NEW_MOBS_LAST+1;
/// Cascalho suspeito por estagio de escavacao.
pub const TILE_SUSPICIOUS_GRAVEL_FIRST:u16=TILE_SUSPICIOUS_SAND_FIRST+4;
pub const TILE_DECORATED_POT_SIDE:u16=TILE_SUSPICIOUS_GRAVEL_FIRST+4;
pub const TILE_DECORATED_POT_TOP:u16=TILE_DECORATED_POT_SIDE+1;
/// Fragmentos de ceramica: 23 motivos (ordem de arqueologia::SHERDS).
pub const TILE_SHERD_FIRST:u16=TILE_DECORATED_POT_TOP+1;
pub const TILE_MUD_BRICKS:u16=TILE_SHERD_FIRST+23;
pub const TILE_PACKED_MUD:u16=TILE_MUD_BRICKS+1;
pub const TILE_TERRACOTTA:u16=TILE_PACKED_MUD+1;
pub const TILE_COARSE_DIRT:u16=TILE_TERRACOTTA+1;
pub const TILE_MUD:u16=TILE_COARSE_DIRT+1;
pub const TILE_SUSPICIOUS_STEW:u16=TILE_MUD+1;
pub const TILE_RELIC_DISC:u16=TILE_SUSPICIOUS_STEW+1;
/// Moldes de enfeite de armadura (desbravador/criador/moldador/anfitriao).
pub const TILE_TRIM_FIRST:u16=TILE_RELIC_DISC+1;
pub const TILE_CANDLE:u16=TILE_TRIM_FIRST+4;
pub const TILE_LEAD:u16=TILE_CANDLE+1;
pub const TILE_ARQUEOLOGIA_LAST:u16=TILE_LEAD;
// Mobs restantes (allay/axolote/cabra): tiles so no fim do atlas,
// depois da arqueologia (1044..=1089); faixa 1090..=1098, na ordem
// original da frente (allay, axolote, cabra, itens), sem deslocar
// nenhum tile existente.
pub const TILE_ALLAY_BODY:u16=TILE_ARQUEOLOGIA_LAST+1;
pub const TILE_ALLAY_FACE:u16=TILE_ALLAY_BODY+1;
pub const TILE_ALLAY_WING:u16=TILE_ALLAY_FACE+1;
pub const TILE_AXOLOTL_BODY:u16=TILE_ALLAY_WING+1;
pub const TILE_AXOLOTL_FACE:u16=TILE_AXOLOTL_BODY+1;
pub const TILE_GOAT_BODY:u16=TILE_AXOLOTL_FACE+1;
pub const TILE_GOAT_FACE:u16=TILE_GOAT_BODY+1;
pub const TILE_GOAT_HORN:u16=TILE_GOAT_FACE+1;
pub const TILE_AXOLOTL_BUCKET:u16=TILE_GOAT_HORN+1;
pub const TILE_RESTANTES2_LAST:u16=TILE_AXOLOTL_BUCKET;
// Ferraria/enfeites: tiles so no fim do atlas, depois dos mobs
// restantes (1090..=1098); faixa 1099..=1143 (45 tiles, deslocada
// +9 no merge), sem deslocar nenhum tile existente.
pub const TILE_SMITHING_TABLE_TOP:u16=atlas_anchor(1099);
const _:()=assert!(TILE_SMITHING_TABLE_TOP==TILE_RESTANTES2_LAST+1);
pub const TILE_SMITHING_TABLE_SIDE:u16=TILE_SMITHING_TABLE_TOP+1;
pub const TILE_SMITHING_TABLE_FRONT:u16=TILE_SMITHING_TABLE_SIDE+1;
pub const TILE_ANCIENT_DEBRIS:u16=TILE_SMITHING_TABLE_FRONT+1;
pub const TILE_NETHERITE_SCRAP:u16=TILE_ANCIENT_DEBRIS+1;
pub const TILE_NETHERITE_INGOT:u16=TILE_NETHERITE_SCRAP+1;
/// Moldes novos (melhoria + 14 padroes), ordem do registro de itens.
pub const TILE_TRIM2_FIRST:u16=TILE_NETHERITE_INGOT+1;
pub const TILE_DIAMOND_HELMET:u16=TILE_TRIM2_FIRST+15;
pub const TILE_DIAMOND_CHESTPLATE:u16=TILE_DIAMOND_HELMET+1;
pub const TILE_DIAMOND_LEGGINGS:u16=TILE_DIAMOND_CHESTPLATE+1;
pub const TILE_DIAMOND_BOOTS:u16=TILE_DIAMOND_LEGGINGS+1;
pub const TILE_NETHERITE_HELMET:u16=TILE_DIAMOND_BOOTS+1;
pub const TILE_NETHERITE_CHESTPLATE:u16=TILE_NETHERITE_HELMET+1;
pub const TILE_NETHERITE_LEGGINGS:u16=TILE_NETHERITE_CHESTPLATE+1;
pub const TILE_NETHERITE_BOOTS:u16=TILE_NETHERITE_LEGGINGS+1;
pub const TILE_LEATHER_HELMET:u16=TILE_NETHERITE_BOOTS+1;
pub const TILE_LEATHER_CHESTPLATE:u16=TILE_LEATHER_HELMET+1;
pub const TILE_LEATHER_LEGGINGS:u16=TILE_LEATHER_CHESTPLATE+1;
pub const TILE_LEATHER_BOOTS:u16=TILE_LEATHER_LEGGINGS+1;
pub const TILE_GOLDEN_HELMET:u16=TILE_LEATHER_BOOTS+1;
pub const TILE_GOLDEN_CHESTPLATE:u16=TILE_GOLDEN_HELMET+1;
pub const TILE_GOLDEN_LEGGINGS:u16=TILE_GOLDEN_CHESTPLATE+1;
pub const TILE_GOLDEN_BOOTS:u16=TILE_GOLDEN_LEGGINGS+1;
pub const TILE_NETHERITE_PICKAXE:u16=TILE_GOLDEN_BOOTS+1;
pub const TILE_NETHERITE_AXE:u16=TILE_NETHERITE_PICKAXE+1;
pub const TILE_NETHERITE_SHOVEL:u16=TILE_NETHERITE_AXE+1;
pub const TILE_NETHERITE_SWORD:u16=TILE_NETHERITE_SHOVEL+1;
pub const TILE_NETHERITE_HOE:u16=TILE_NETHERITE_SWORD+1;
pub const TILE_COPPER_BLOCK:u16=TILE_NETHERITE_HOE+1;
pub const TILE_DEEPSLATE_COBBLED:u16=TILE_COPPER_BLOCK+1;
pub const TILE_BREEZE_ROD:u16=TILE_DEEPSLATE_COBBLED+1;
pub const TILE_FERRARIA_LAST:u16=TILE_BREEZE_ROD;
/// Vela/corda/ensopado: tiles só no fim do atlas, depois da
/// ferraria (1099..=1143); faixa 1144..=1171 (28 tiles,
/// deslocada +54 no merge), sem deslocar nenhum tile
/// existente. Velas coloridas na ordem de DyeColor::ALL,
/// flores na ordem de vela_corda::FLOWERS, bolo com vela.
pub const TILE_CANDLE_COLORED_FIRST:u16=TILE_FERRARIA_LAST+1;
pub const TILE_FLOWER_FIRST:u16=TILE_CANDLE_COLORED_FIRST+16;
pub const TILE_CAKE_CANDLE:u16=TILE_FLOWER_FIRST+11;
pub const TILE_VELA_CORDA_LAST:u16=TILE_CAKE_CANDLE;
// Jardim pálido completo (madeira pálida/resina/musgo/flor-olho):
// tiles só no fim do atlas, depois da vela/corda (1144..=1171);
// faixa 1172..=1187 (16 tiles, deslocada +73 no merge), sem
// deslocar existente. Escada/
// laje/cerca/portão/botão/placa de pressão reusam o tile das tábuas
// pálidas; lenha reusa a casca do tronco.
pub const TILE_PALE_STRIPPED_SIDE:u16=atlas_anchor(1172);
const _:()=assert!(TILE_PALE_STRIPPED_SIDE==TILE_VELA_CORDA_LAST+1);
pub const TILE_PALE_STRIPPED_TOP:u16=TILE_PALE_STRIPPED_SIDE+1;
pub const TILE_PALE_DOOR_BOTTOM:u16=TILE_PALE_STRIPPED_TOP+1;
pub const TILE_PALE_DOOR_TOP:u16=TILE_PALE_DOOR_BOTTOM+1;
pub const TILE_PALE_TRAPDOOR:u16=TILE_PALE_DOOR_TOP+1;
pub const TILE_PALE_DOOR_ITEM:u16=TILE_PALE_TRAPDOOR+1;
pub const TILE_RESIN_CLUMP:u16=TILE_PALE_DOOR_ITEM+1;
pub const TILE_RESIN_BRICKS:u16=TILE_RESIN_CLUMP+1;
pub const TILE_RESIN_BLOCK:u16=TILE_RESIN_BRICKS+1;
pub const TILE_RESIN_BRICK_ITEM:u16=TILE_RESIN_BLOCK+1;
pub const TILE_PALE_HANGING_MOSS:u16=TILE_RESIN_BRICK_ITEM+1;
pub const TILE_PALE_MOSS_CARPET:u16=TILE_PALE_HANGING_MOSS+1;
pub const TILE_EYEBLOSSOM_CLOSED:u16=TILE_PALE_MOSS_CARPET+1;
pub const TILE_EYEBLOSSOM_OPEN:u16=TILE_EYEBLOSSOM_CLOSED+1;
pub const TILE_PALE_SAPLING:u16=TILE_EYEBLOSSOM_OPEN+1;
pub const TILE_PALE_SIGN_ITEM:u16=TILE_PALE_SAPLING+1;
pub const TILE_JARDIM_PALIDO_LAST:u16=TILE_PALE_SIGN_ITEM;
// Saque das fortalezas (armadura de malha + espada de ouro): tiles
// só no fim do atlas, depois do jardim pálido (1172..=1187); faixa
// 1188..=1192 (5 tiles), sem deslocar existente.
pub const TILE_CHAINMAIL_HELMET:u16=TILE_JARDIM_PALIDO_LAST+1;
pub const TILE_CHAINMAIL_CHESTPLATE:u16=TILE_CHAINMAIL_HELMET+1;
pub const TILE_CHAINMAIL_LEGGINGS:u16=TILE_CHAINMAIL_CHESTPLATE+1;
pub const TILE_CHAINMAIL_BOOTS:u16=TILE_CHAINMAIL_LEGGINGS+1;
pub const TILE_GOLDEN_SWORD:u16=TILE_CHAINMAIL_BOOTS+1;
pub const TILE_FORTALEZAS_LAST:u16=TILE_GOLDEN_SWORD;
// Tartaruga/capacete (frente muse/tartaruga-capacete): tiles só no
// fim do atlas, depois das fortalezas (1188..=1192); faixa
// 1193..=1203 (11 tiles placeholders, o coordenador desloca no
// merge), sem deslocar existente. Escama, capacete, ovo nos três
// estágios de rachadura, alga, poção do mestre (beber/arremessar)
// e corpo/casco/rosto da tartaruga.
pub const TILE_TURTLE_SCUTE:u16=TILE_FORTALEZAS_LAST+1;
pub const TILE_TURTLE_HELMET:u16=TILE_TURTLE_SCUTE+1;
pub const TILE_TURTLE_EGG_FIRST:u16=TILE_TURTLE_HELMET+1;
pub const TILE_SEAGRASS:u16=TILE_TURTLE_EGG_FIRST+3;
pub const TILE_TURTLE_POTION:u16=TILE_SEAGRASS+1;
pub const TILE_TURTLE_POTION_SPLASH:u16=TILE_TURTLE_POTION+1;
pub const TILE_TURTLE_BODY:u16=TILE_TURTLE_POTION_SPLASH+1;
pub const TILE_TURTLE_SHELL:u16=TILE_TURTLE_BODY+1;
pub const TILE_TURTLE_FACE:u16=TILE_TURTLE_SHELL+1;
pub const TILE_TARTARUGA_LAST:u16=TILE_TURTLE_FACE;
// Golfinho (frente muse/golfinho): tiles só no fim do atlas,
// depois da tartaruga (1193..=1203); faixa 1204..=1207 (4 tiles
// placeholders, o coordenador desloca no merge), sem deslocar
// existente. Dorso, barriga, rosto e nadadeira/cauda.
pub const TILE_DOLPHIN_BODY:u16=TILE_TARTARUGA_LAST+1;
pub const TILE_DOLPHIN_BELLY:u16=TILE_DOLPHIN_BODY+1;
pub const TILE_DOLPHIN_FACE:u16=TILE_DOLPHIN_BELLY+1;
pub const TILE_DOLPHIN_FIN:u16=TILE_DOLPHIN_FACE+1;
pub const TILE_GOLFINHO_LAST:u16=TILE_DOLPHIN_FIN;
// Cobre completo (frente muse/cobre-completo): tiles só no fim do
// atlas, depois do golfinho (1204..=1207); faixa 1208..=1245
// (38 tiles placeholders, o coordenador desloca no merge), sem
// deslocar existente. Bloco estágio 0 reusa TILE_COPPER_BLOCK;
// escada/laje reusam o tile do cortado; encerado reusa o do
// estágio (sem diferença visual, como no clássico).
pub const TILE_COBRE_FIRST:u16=TILE_GOLFINHO_LAST+1;
/// Bloco exposto/desgastado/oxidado (estágios 1..3).
pub const TILE_COBRE_BLOCO_FIRST:u16=TILE_COBRE_FIRST;
pub const TILE_COBRE_CORTADO_FIRST:u16=TILE_COBRE_BLOCO_FIRST+3;
pub const TILE_COBRE_GRADE_FIRST:u16=TILE_COBRE_CORTADO_FIRST+4;
/// Lâmpada apagada 0..3, acesa 4..7 (por estágio).
pub const TILE_COBRE_LAMPADA_FIRST:u16=TILE_COBRE_GRADE_FIRST+4;
/// Porta metade de baixo 0..3, de cima 4..7 (por estágio).
pub const TILE_COBRE_PORTA_FIRST:u16=TILE_COBRE_LAMPADA_FIRST+8;
pub const TILE_COBRE_PORTA_ITEM_FIRST:u16=TILE_COBRE_PORTA_FIRST+8;
pub const TILE_COBRE_ALCAPAO_FIRST:u16=TILE_COBRE_PORTA_ITEM_FIRST+4;
pub const TILE_COBRE_PARA_RAIOS:u16=TILE_COBRE_ALCAPAO_FIRST+4;
pub const TILE_COBRE_PARA_RAIOS_ON:u16=TILE_COBRE_PARA_RAIOS+1;
pub const TILE_COBRE_BLOCO_BRUTO:u16=TILE_COBRE_PARA_RAIOS_ON+1;
pub const TILE_COBRE_LAST:u16=TILE_COBRE_BLOCO_BRUTO;
// Betula (frente muse/abelha-mel): tiles so no fim do atlas,
// depois do cobre (1208..=1245); faixa 1246..=1250 (5 tiles
// placeholders, o coordenador desloca no merge), sem deslocar
// existente. Tronco lado/topo, folhas, tabuas e muda.
pub const TILE_BETULA_LOG_SIDE:u16=atlas_anchor(1246);
const _:()=assert!(TILE_BETULA_LOG_SIDE==TILE_COBRE_LAST+1);
pub const TILE_BETULA_LOG_TOP:u16=TILE_BETULA_LOG_SIDE+1;
pub const TILE_BETULA_LEAVES:u16=TILE_BETULA_LOG_TOP+1;
pub const TILE_BETULA_PLANKS:u16=TILE_BETULA_LEAVES+1;
pub const TILE_BETULA_SAPLING:u16=TILE_BETULA_PLANKS+1;
pub const TILE_BETULA_LAST:u16=TILE_BETULA_SAPLING;
/// Cidade Ancestral QA (PR #154): 8 tiles no fim do atlas,
/// 1251..=1258 (`cidade_ancestral::tile`). A faixa existe sempre
/// (transparente sem a feature), como a das Camaras QA, para
/// nenhum indice depender da feature nem deslocar os existentes.
pub const TILE_CIDADE_FIRST:u16=TILE_BETULA_LAST+1;
pub const TILE_CIDADE_LAYERS:u16=8;
pub const TILE_CIDADE_LAST:u16=TILE_CIDADE_FIRST+TILE_CIDADE_LAYERS-1;
// Raposa (frente muse/raposa): tiles só no fim do atlas, depois
// da faixa da Cidade Ancestral QA (1251..=1258); faixa
// 1259..=1264 (6 tiles placeholders, o coordenador desloca no
// merge), sem deslocar existente. Vermelha: corpo/rosto/cauda;
// neve: corpo/rosto/cauda.
pub const TILE_RAPOSA_CORPO:u16=TILE_CIDADE_LAST+1;
pub const TILE_RAPOSA_ROSTO:u16=TILE_RAPOSA_CORPO+1;
pub const TILE_RAPOSA_CAUDA:u16=TILE_RAPOSA_ROSTO+1;
pub const TILE_RAPOSA_NEVE_CORPO:u16=TILE_RAPOSA_CAUDA+1;
pub const TILE_RAPOSA_NEVE_ROSTO:u16=TILE_RAPOSA_NEVE_CORPO+1;
pub const TILE_RAPOSA_NEVE_CAUDA:u16=TILE_RAPOSA_NEVE_ROSTO+1;
pub const TILE_RAPOSA_LAST:u16=TILE_RAPOSA_NEVE_CAUDA;
// Urso polar (frente muse/urso-polar): tiles só no fim do
// atlas, depois da raposa; faixa 1265..=1267 (3 tiles
// placeholders, o coordenador desloca no merge), sem deslocar
// existente. Corpo/rosto/pata.
pub const TILE_URSO_CORPO:u16=TILE_RAPOSA_LAST+1;
pub const TILE_URSO_ROSTO:u16=TILE_URSO_CORPO+1;
pub const TILE_URSO_PATA:u16=TILE_URSO_ROSTO+1;
pub const TILE_URSO_LAST:u16=TILE_URSO_PATA;
// Panda + bambu (frente muse/panda-bambu): tiles só no fim do
// atlas, depois do urso; faixa 1268..=1280 (13 tiles
// placeholders, o coordenador desloca no merge), sem deslocar
// existente. Caule/folhas/broto-item do bambu, andaime
// lado/topo, tábuas/mosaico/bloco de bambu, podzol e panda
// corpo/rosto (normal e marrom).
pub const TILE_BAMBU_CAULE:u16=TILE_URSO_LAST+1;
pub const TILE_BAMBU_FOLHAS:u16=TILE_BAMBU_CAULE+1;
pub const TILE_BAMBU_ITEM:u16=TILE_BAMBU_FOLHAS+1;
pub const TILE_ANDAIME_LADO:u16=TILE_BAMBU_ITEM+1;
pub const TILE_ANDAIME_TOPO:u16=TILE_ANDAIME_LADO+1;
pub const TILE_BAMBU_TABUAS:u16=TILE_ANDAIME_TOPO+1;
pub const TILE_BAMBU_MOSAICO:u16=TILE_BAMBU_TABUAS+1;
pub const TILE_BAMBU_BLOCO:u16=TILE_BAMBU_MOSAICO+1;
pub const TILE_PODZOL_TOPO:u16=TILE_BAMBU_BLOCO+1;
pub const TILE_PANDA_CORPO:u16=TILE_PODZOL_TOPO+1;
pub const TILE_PANDA_ROSTO:u16=TILE_PANDA_CORPO+1;
pub const TILE_PANDA_MARROM_CORPO:u16=TILE_PANDA_ROSTO+1;
pub const TILE_PANDA_MARROM_ROSTO:u16=TILE_PANDA_MARROM_CORPO+1;
pub const TILE_PANDA_LAST:u16=TILE_PANDA_MARROM_ROSTO;
// Fauna infernal (porte PR #155): tiles só no fim do atlas,
// depois do panda/bambu; faixa 1281..=1292 (12 tiles
// placeholders, o coordenador desloca no merge), sem deslocar
// existente. Hoglin/zoglin/strider corpo+rosto, fungo e vara
// distorcidos, machado de ouro, flecha espectral, carga de
// fogo e tijolo do nether.
pub const TILE_HOGLIN_CORPO:u16=TILE_PANDA_LAST+1;
pub const TILE_HOGLIN_ROSTO:u16=TILE_HOGLIN_CORPO+1;
pub const TILE_ZOGLIN_CORPO:u16=TILE_HOGLIN_ROSTO+1;
pub const TILE_ZOGLIN_ROSTO:u16=TILE_ZOGLIN_CORPO+1;
pub const TILE_STRIDER_CORPO:u16=TILE_ZOGLIN_ROSTO+1;
pub const TILE_STRIDER_ROSTO:u16=TILE_STRIDER_CORPO+1;
pub const TILE_FUNGO_DISTORCIDO:u16=TILE_STRIDER_ROSTO+1;
pub const TILE_VARA_FUNGO:u16=TILE_FUNGO_DISTORCIDO+1;
pub const TILE_MACHADO_OURO:u16=TILE_VARA_FUNGO+1;
pub const TILE_FLECHA_ESPECTRAL:u16=TILE_MACHADO_OURO+1;
pub const TILE_CARGA_FOGO:u16=TILE_FLECHA_ESPECTRAL+1;
pub const TILE_TIJOLO_NETHER:u16=TILE_CARGA_FOGO+1;
pub const TILE_FAUNA_INFERNAL_LAST:u16=TILE_TIJOLO_NETHER;
// Cerco a vila (porte PR #156): tiles so no fim do atlas,
// depois da fauna infernal; faixa 1293..=1295 (3 tiles),
// sem deslocar existente. Sino e devastador corpo/rosto.
pub const TILE_SINO:u16=TILE_FAUNA_INFERNAL_LAST+1;
pub const TILE_DEVASTADOR_CORPO:u16=TILE_SINO+1;
pub const TILE_DEVASTADOR_ROSTO:u16=TILE_DEVASTADOR_CORPO+1;
pub const TILE_CERCO_LAST:u16=TILE_DEVASTADOR_ROSTO;
// Condutor oceanico: tiles 1296..=1297 no fim do atlas (base/
// gaiola e nucleo/olho), sem deslocar existente.
pub const TILE_CONDUTOR_BASE:u16=TILE_CERCO_LAST+1;
pub const TILE_CONDUTOR_NUCLEO:u16=TILE_CONDUTOR_BASE+1;
pub const TILE_CONDUTOR_LAST:u16=TILE_CONDUTOR_NUCLEO;
// Two species previously incorrectly used oak end-grain. The normal
// profile stays byte-exact; QA appends only these two layers.
pub const SPECIES_LOG_END_LAYERS:u16=if cfg!(feature="qa-local-log-ends"){2}else{0};
pub const TILE_JUNGLE_LOG_TOP:u16=if cfg!(feature="qa-local-log-ends"){TILE_CONDUTOR_LAST+1}else{TILE_LOG_TOP};
pub const TILE_ACACIA_LOG_TOP:u16=if cfg!(feature="qa-local-log-ends"){TILE_CONDUTOR_LAST+2}else{TILE_LOG_TOP};
// Porta de ferro da fortaleza completa (porte PR #160): 2 camadas
// novas no fim do atlas normal, depois do condutor e dos topos de
// tronco QA; musgoso/rachado reusam TILE_MOSSY/CRACKED existentes.
pub const TILE_PORTA_FERRO:u16=TILE_CONDUTOR_LAST+1+SPECIES_LOG_END_LAYERS;
pub const TILE_PORTA_FERRO_TOPO:u16=TILE_PORTA_FERRO+1;
/// Camadas do atlas procedural (prefixo legado + teia + faixa das
/// Câmaras QA + cavernas + bastião + monumento + estruturas
/// menores + mansão + restantes + mobs novos + arqueologia +
/// mobs restantes + ferraria + vela/corda + jardim pálido +
/// fortalezas + tartaruga + golfinho + cobre + betula + faixa da
/// Cidade Ancestral QA + raposa + urso polar + panda/bambu + fauna infernal);
/// 1300 no perfil padrão (+2 porta de ferro); jukebox +21, atlas separado de lobos -16.
pub const END_CHORUS_EXTRA:u32=if cfg!(feature="qa-end-chorus-runtime"){1}else{0};
#[cfg(feature="qa-end-chorus-runtime")]
pub const TILE_CHORUS_MATURE:u16=TILE_PORTA_FERRO_TOPO+1;
pub const COMMON_COMPOSTER_EXTRA:u32=if cfg!(feature="qa-composter-common-mesh"){1}else{0};
#[cfg(feature="qa-composter-common-mesh")]
pub const TILE_COMPOSTER_READY:u16=TILE_PORTA_FERRO_TOPO+1+END_CHORUS_EXTRA as u16;
pub const LILY_PAD_EXTRA:u32=if cfg!(feature="qa-lily-pad"){1}else{0};
#[cfg(feature="qa-lily-pad")]
pub const TILE_LILY_PAD:u16=TILE_PORTA_FERRO_TOPO+1+END_CHORUS_EXTRA as u16+COMMON_COMPOSTER_EXTRA as u16;
pub const VINE_EXTRA:u32=if cfg!(feature="qa-vine-native"){1}else{0};
#[cfg(feature="qa-vine-native")]
pub const TILE_VINE:u16=TILE_LILY_PAD+1;
pub const ATLAS_LAYERS:u32=atlas_anchor(1300) as u32+SPECIES_LOG_END_LAYERS as u32+END_CHORUS_EXTRA+COMMON_COMPOSTER_EXTRA+LILY_PAD_EXTRA+VINE_EXTRA;
const _:()=assert!(ATLAS_LAYERS==TILE_PORTA_FERRO_TOPO as u32+1+END_CHORUS_EXTRA+COMMON_COMPOSTER_EXTRA+LILY_PAD_EXTRA+VINE_EXTRA);
/// Camadas extras QA no fim do atlas: masmorra +4..=+7 e
/// tridente +8 (reserva fixa, tile nao muda conforme as outras).
pub fn qa_atlas_extra()->u32{
    let mut extra=0;
    if cfg!(feature="qa-masmorra"){extra=extra.max(8);}
    if cfg!(feature="qa-tridente"){extra=extra.max(9);}
    if cfg!(feature="qa-stonecutter-native"){extra=extra.max(13);}
    if cfg!(feature="qa-recovery-native-items"){extra=extra.max(18);}
    if cfg!(feature="qa-hay-native"){extra=extra.max(19);}
    if cfg!(feature="qa-mycelium-native"){extra=extra.max(22);}
    extra
}
pub fn atlas_layers()->u32{
    // Cortador QA ocupa ATLAS_LAYERS..+3 quando ativo; a masmorra QA
    // ocupa +4..+7 sempre que a feature esta ligada (reserva fixa,
    // para o tile nao mudar conforme o cortador).
    #[allow(unused_mut)] // cortador QA pode elevar abaixo
    let mut extra=qa_atlas_extra();
    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    if crate::stonecutter_station_qa::active(){extra=extra.max(4);}
    #[cfg(feature="qa-recovery-compass-runtime")]
    if crate::recovery_qa::active(){extra+=crate::recovery_qa::ATLAS_EXTRA;}
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    {extra+=crate::chiseled_bookshelf_runtime::extra_layers();}
    #[cfg(feature="qa-composter-runtime")]
    {extra+=crate::composter_runtime::extra_layers();}
    ATLAS_LAYERS+extra
}

/// Camada do atlas para (`tile`, variante por hash da célula do bloco).
///
/// Contrato p/ shader/meshing: `hash` pode ser qualquer inteiro
/// (ex. hash da posição do bloco); só os 2 bits baixos importam.
/// Tiles fora de `VARIANT_TILES` retornam o próprio tile. O greedy
/// meshing não precisa mudar: quem escolhe a variante é o fragment
/// shader, trocando a camada conforme o hash da célula — a geometria
/// fundida continua válida.
pub fn variant_tile(tile: u16, hash: u32) -> u16 {
    let variant = hash & 3;
    if variant == 0 {
        return tile;
    }
    match VARIANT_TILES.iter().position(|t| *t == tile) {
        Some(index) => (VARIANT_BASE as usize + index * 3 + (variant as usize - 1)) as u16,
        None => tile,
    }
}

/// Hash determinístico 0..1 por (tile, x, y, sal): mesmo desenho sempre.
fn rand(tile: u16, x: i32, y: i32, salt: u64) -> f32 {
    let mut h = (tile as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (x as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (y as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
        ^ salt.wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) % 10_000) as f32 / 10_000.0
}

fn shade(base: [f32; 3], factor: f32) -> [u8; 4] {
    [
        (base[0] * factor * 255.0).clamp(0.0, 255.0) as u8,
        (base[1] * factor * 255.0).clamp(0.0, 255.0) as u8,
        (base[2] * factor * 255.0).clamp(0.0, 255.0) as u8,
        255,
    ]
}

/// Ruído fino ao redor da cor base: o "grão" que tira o aspecto chapado.
fn grain(tile: u16, x: i32, y: i32, base: [f32; 3], amount: f32) -> [u8; 4] {
    let n = rand(tile, x, y, 1) + rand(tile / 1, x / 2, y / 2, 2) * 0.6;
    shade(base, 1.0 - amount / 2.0 + n * amount / 1.6)
}

fn dirt_pixel(tile: u16, x: i32, y: i32) -> [u8; 4] {
    let mut px = grain(tile, x, y, [0.55, 0.38, 0.22], 0.35);
    if rand(tile, x, y, 3) > 0.92 {
        px = shade([0.42, 0.28, 0.16], 1.0); // torrão escuro
    } else if rand(tile, x, y, 4) > 0.94 {
        px = shade([0.68, 0.52, 0.34], 1.0); // torrão claro
    }
    px
}

fn stone_pixel(tile: u16, x: i32, y: i32, base: [f32; 3]) -> [u8; 4] {
    let mut px = grain(tile, x, y, base, 0.22);
    // Rachaduras curtas horizontais.
    if rand(tile, x / 4, y, 5) > 0.93 && rand(tile, x, y, 6) > 0.35 {
        px = shade(base, 0.72);
    }
    px
}

/// Minério: pedra (ou ardósia estratificada, se `deep`) com
/// aglomerados coloridos (veio em 2–3 manchas legíveis).
fn ore_pixel(tile: u16, x: i32, y: i32, gem: [f32; 3], deep: bool) -> [u8; 4] {
    let base = if deep { [0.30, 0.30, 0.34] } else { [0.52, 0.52, 0.55] };
    // Mancha por célula 4x4 + borda irregular por pixel.
    let cell = rand(tile, x / 4, y / 4, 7);
    let in_vein = cell > 0.55 && rand(tile, x, y, 8) > 0.38;
    if in_vein {
        let sparkle = rand(tile, x, y, 9) > 0.82;
        shade(gem, if sparkle { 1.35 } else { 0.85 + rand(tile, x, y, 10) * 0.35 })
    } else if deep {
        // Fundo de ardósia: mesmos estratos horizontais do tile de
        // ardósia, para a variante ler como ardósia com veio e não
        // pedra escurecida.
        let strata = if (y / 2) % 2 == 0 { 1.0 } else { 0.82 };
        let mut px = grain(tile, x, y, base, 0.20);
        px[0] = (px[0] as f32 * strata) as u8;
        px[1] = (px[1] as f32 * strata) as u8;
        px[2] = (px[2] as f32 * strata) as u8;
        px
    } else {
        stone_pixel(tile, x, y, base)
    }
}

/// Garrafa de vidro desenhada por código: gargalo, ombro e corpo com
/// líquido colorido (None = vazia). A arremessável tem gargalo curto
/// e rolha, para distinguir na mão.
fn bottle_pixel(x: i32, y: i32, liquid: Option<[f32; 3]>, splash: bool) -> [u8; 4] {
    let neck_top = if splash { 3 } else { 1 };
    let cork = splash && (6..=9).contains(&x) && y <= 2;
    if cork {
        return shade([0.62, 0.45, 0.26], 1.0);
    }
    let in_neck = (6..=9).contains(&x) && (neck_top..=5).contains(&y);
    let in_shoulder = (5..=10).contains(&x) && y == 6;
    let in_body = (4..=11).contains(&x) && (7..=14).contains(&y);
    if !(in_neck || in_shoulder || in_body) {
        return [0, 0, 0, 0];
    }
    let edge = x == 4 || x == 11 || y == 14 || (in_neck && (x == 6 || x == 9));
    if edge {
        return [205, 232, 240, 255];
    }
    if let Some(color) = liquid {
        if y >= 8 {
            let bubble = (x * 7 + y * 3) % 11 == 0;
            return shade(color, if bubble { 1.3 } else { 0.95 });
        }
    }
    [190, 225, 235, 70]
}

/// Broto de cultura em 4 estágios: folhas subindo da base e, no
/// último, o fruto aparecendo embaixo (cenoura/verruga/caule).
fn crop_pixel(tile: u16, x: i32, y: i32, stage: i32, leaf: [f32; 3], fruit: [f32; 3]) -> [u8; 4] {
    let top = 13 - stage * 3;
    let blade = (x % 4 == 1 || x % 4 == 2) && y >= top && y <= 14;
    let lean = stage >= 2 && y >= top + 2 && x % 5 == 3;
    if stage == 3 && (5..=10).contains(&x) && (11..=14).contains(&y) && (x + y) % 3 != 0 {
        return shade(fruit, 0.85 + rand(tile, x, y, 220) * 0.3);
    }
    if blade || lean {
        return shade(leaf, 0.8 + rand(tile, x, y, 221) * 0.4);
    }
    [0, 0, 0, 0]
}

/// Desenho legado 16×16 (itens, máquinas, mobs secundários). Não é
/// mais chamado direto: `pixel` amostra daqui em 32×32 com
/// dessaturação e grão fino (ver `naturalize_legacy`).
/// Pixel de ícone/frente própria (icones.rs) no tile 16×16: a face
/// do bloco e o ícone do inventário são a mesma imagem (v9).
fn icone_pixel(pixels: &[[u8; 4]; 256], x: i32, y: i32) -> [u8; 4] {
    pixels[(y.clamp(0, 15) * 16 + x.clamp(0, 15)) as usize]
}

fn pixel_legado16(tile: u16, x: i32, y: i32) -> [u8; 4] {
    // y=0 é o topo do tile (convenção de textura); o UV do meshing já
    // entrega a face orientada para casar com isto.
    match tile {
        TILE_GRASS_TOP => {
            let mut px = grain(tile, x, y, [0.36, 0.72, 0.25], 0.38);
            if rand(tile, x, y, 11) > 0.90 {
                px = shade([0.48, 0.85, 0.30], 1.0); // folha clara
            } else if rand(tile, x, y, 12) > 0.93 {
                px = shade([0.26, 0.55, 0.18], 1.0);
            }
            px
        }
        TILE_GRASS_SIDE => {
            // Faixa de grama no topo com borda irregular, terra embaixo.
            let edge = 3 + (rand(tile, x, 0, 13) * 3.0) as i32;
            if y < edge {
                grain(tile, x, y, [0.36, 0.72, 0.25], 0.38)
            } else {
                dirt_pixel(tile, x, y)
            }
        }
        TILE_DIRT => dirt_pixel(tile, x, y),
        TILE_STONE => stone_pixel(tile, x, y, [0.52, 0.52, 0.55]),
        TILE_SAND => {
            let mut px = grain(tile, x, y, [0.86, 0.80, 0.55], 0.16);
            if rand(tile, x, y, 14) > 0.95 {
                px = shade([0.72, 0.65, 0.42], 1.0);
            }
            px
        }
        TILE_LOG_SIDE => {
            // Casca: listras verticais com variação por coluna.
            let column = 0.78 + rand(tile, x, 0, 15) * 0.45;
            let crack = rand(tile, x, y / 5, 16) > 0.88;
            shade([0.42, 0.32, 0.18], column * if crack { 0.65 } else { 1.0 })
        }
        TILE_LOG_TOP => {
            // Anéis concêntricos do corte do tronco.
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
            let ring = ((dx * dx + dy * dy).sqrt() as i32) % 2 == 0;
            let base = if ring { [0.66, 0.53, 0.32] } else { [0.54, 0.42, 0.24] };
            grain(tile, x, y, base, 0.18)
        }
        TILE_LEAVES => {
            let mut px = grain(tile, x, y, [0.20, 0.50, 0.16], 0.55);
            if rand(tile, x, y, 17) > 0.86 {
                px = shade([0.12, 0.34, 0.10], 1.0); // buraco escuro
            } else if rand(tile, x, y, 18) > 0.90 {
                px = shade([0.34, 0.68, 0.24], 1.0);
            }
            px
        }
        TILE_PLANKS => {
            // Tábuas horizontais de 4px com junta e veio.
            if y % 4 == 3 {
                return shade([0.48, 0.36, 0.20], 1.0);
            }
            let board = rand(tile, 0, y / 4, 19) * 0.16;
            let mut px = grain(tile, x, y, [0.72, 0.58, 0.34], 0.20);
            px[0] = (px[0] as f32 * (0.92 + board)) as u8;
            if (x == 1 || x == 14) && y % 4 == 1 {
                px = shade([0.40, 0.30, 0.18], 1.0); // prego
            }
            px
        }
        TILE_GLASS => {
            let border = x == 0 || y == 0 || x == 15 || y == 15;
            if border {
                return [210, 235, 242, 255];
            }
            // Reflexo diagonal discreto; resto quase transparente.
            if (x + y == 10 || x + y == 11) && x > 2 && x < 9 {
                return [225, 245, 250, 110];
            }
            [190, 225, 235, 28]
        }
        TILE_BEDROCK => {
            let blob = rand(tile, x / 3, y / 3, 20);
            let base = if blob > 0.55 { [0.28, 0.28, 0.31] } else { [0.13, 0.13, 0.15] };
            grain(tile, x, y, base, 0.25)
        }
        TILE_WATER => {
            // Ondas: faixas senoidais claras sobre azul vibrante.
            let wave = ((x as f32 * 0.55) + (y as f32 * 1.15)).sin();
            let mut px = grain(tile, x, y, [0.15, 0.38, 0.88], 0.14);
            if wave > 0.72 {
                px = shade([0.35, 0.60, 0.98], 1.0);
            }
            px
        }
        TILE_COBBLESTONE => {
            // Pedras arredondadas por célula 4x4 com rejunte escuro.
            let (cx, cy) = (x % 4, y % 4);
            if cx == 0 || cy == 0 {
                return shade([0.30, 0.30, 0.32], 1.0);
            }
            let tone = 0.82 + rand(tile, x / 4, y / 4, 21) * 0.38;
            let px = grain(tile, x, y, [0.47, 0.47, 0.50], 0.20);
            shade(
                [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0],
                tone,
            )
        }
        TILE_DEEPSLATE => {
            // Ardósia: estratos horizontais escuros.
            let strata = if (y / 2) % 2 == 0 { 1.0 } else { 0.82 };
            let mut px = grain(tile, x, y, [0.30, 0.30, 0.34], 0.20);
            px[0] = (px[0] as f32 * strata) as u8;
            px[1] = (px[1] as f32 * strata) as u8;
            px[2] = (px[2] as f32 * strata) as u8;
            px
        }
        TILE_GRAVEL => {
            // Pedrinhas de tons variados por célula 2x2.
            let tones = [
                [0.55, 0.50, 0.47],
                [0.45, 0.42, 0.44],
                [0.62, 0.55, 0.48],
                [0.50, 0.44, 0.40],
            ];
            let t = tones[(rand(tile, x / 2, y / 2, 22) * 4.0) as usize % 4];
            grain(tile, x, y, t, 0.28)
        }
        TILE_COAL_ORE => ore_pixel(tile, x, y, [0.16, 0.16, 0.18], false),
        TILE_COPPER_ORE => ore_pixel(tile, x, y, [0.85, 0.48, 0.30], false),
        TILE_IRON_ORE => ore_pixel(tile, x, y, [0.82, 0.66, 0.52], false),
        TILE_GOLD_ORE => ore_pixel(tile, x, y, [0.98, 0.80, 0.22], false),
        TILE_LAPIS_ORE => ore_pixel(tile, x, y, [0.20, 0.32, 0.92], false),
        TILE_REDSTONE_ORE => ore_pixel(tile, x, y, [0.92, 0.16, 0.12], false),
        TILE_DIAMOND_ORE => ore_pixel(tile, x, y, [0.45, 0.92, 0.94], false),
        TILE_EMERALD_ORE => ore_pixel(tile, x, y, [0.08, 0.78, 0.36], false),
        // Variantes de ardósia: mesmo veio, fundo estratificado
        // escuro. Carvão vai quase preto (contraste é ser mais
        // escuro que a ardósia, com brilho na faceta).
        TILE_DEEPSLATE_COAL_ORE => ore_pixel(tile, x, y, [0.07, 0.07, 0.09], true),
        TILE_DEEPSLATE_COPPER_ORE => ore_pixel(tile, x, y, [0.85, 0.48, 0.30], true),
        TILE_DEEPSLATE_IRON_ORE => ore_pixel(tile, x, y, [0.82, 0.66, 0.52], true),
        TILE_DEEPSLATE_GOLD_ORE => ore_pixel(tile, x, y, [0.98, 0.80, 0.22], true),
        TILE_DEEPSLATE_LAPIS_ORE => ore_pixel(tile, x, y, [0.20, 0.32, 0.92], true),
        TILE_DEEPSLATE_REDSTONE_ORE => ore_pixel(tile, x, y, [0.92, 0.16, 0.12], true),
        TILE_DEEPSLATE_DIAMOND_ORE => ore_pixel(tile, x, y, [0.45, 0.92, 0.94], true),
        TILE_DEEPSLATE_EMERALD_ORE => ore_pixel(tile, x, y, [0.08, 0.78, 0.36], true),
        TILE_TORCH => {
            // Cabo fino no centro e chama no topo; fundo transparente.
            // (Placeholder cúbico: a forma 3D da tocha vem depois.)
            if (6..=9).contains(&x) && y <= 5 {
                let core = (7..=8).contains(&x) && y >= 2;
                return shade(if core { [1.0, 0.88, 0.45] } else { [0.98, 0.55, 0.14] }, 1.0);
            }
            if (7..=8).contains(&x) && y > 5 {
                return grain(tile, x, y, [0.45, 0.33, 0.18], 0.25);
            }
            [0, 0, 0, 0]
        }
        TILE_LAVA => {
            // Bolhas quentes: amarelo no centro das manchas, laranja fora.
            let blob = rand(tile, x / 4, y / 4, 23) + rand(tile, x, y, 24) * 0.35;
            let base = if blob > 0.95 {
                [1.0, 0.82, 0.28]
            } else if blob > 0.62 {
                [0.98, 0.52, 0.12]
            } else {
                [0.82, 0.30, 0.06]
            };
            grain(tile, x, y, base, 0.16)
        }
        TILE_CRAFTING_TABLE => {
            // Lateral da bancada: tábuas com uma faixa de ferramentas
            // desenhada (serrote/martelo simplificados em pixels escuros).
            if y == 3 || y == 12 {
                return shade([0.48, 0.36, 0.20], 1.0);
            }
            if (4..=11).contains(&y) && (x == 3 || x == 12) {
                return shade([0.40, 0.30, 0.18], 1.0);
            }
            if (6..=9).contains(&y) && (6..=9).contains(&x) {
                return shade([0.55, 0.40, 0.24], 1.0); // tampo interno
            }
            grain(tile, x, y, [0.72, 0.58, 0.34], 0.20)
        }
        TILE_CRAFTING_TABLE_TOP => {
            // Grade 3x3 da bancada vista de cima.
            if x % 5 == 4 || y % 5 == 4 || x == 0 || y == 0 {
                return shade([0.48, 0.36, 0.20], 1.0);
            }
            grain(tile, x, y, [0.76, 0.62, 0.38], 0.16)
        }
        TILE_FURNACE => {
            // Frente da fornalha: pedra com boca escura e brasa discreta.
            if (4..=11).contains(&x) && (6..=12).contains(&y) {
                if y >= 11 && rand(tile, x, y, 25) > 0.45 {
                    return shade([0.95, 0.48, 0.12], 1.0); // brasa
                }
                return shade([0.10, 0.10, 0.12], 1.0);
            }
            if y == 5 || y == 13 {
                return shade([0.32, 0.32, 0.35], 1.0);
            }
            stone_pixel(tile, x, y, [0.45, 0.45, 0.48])
        }
        TILE_FURNACE_TOP => stone_pixel(tile, x, y, [0.42, 0.42, 0.45]),
        TILE_SMOOTH_STONE => {
            // Pedra lisa: quase sem grão, borda discreta.
            if x == 0 || y == 0 || x == 15 || y == 15 {
                shade([0.48, 0.48, 0.51], 1.0)
            } else {
                grain(tile, x, y, [0.58, 0.58, 0.61], 0.07)
            }
        }
        TILE_FARMLAND_TOP => {
            // Sulcos paralelos escuros na terra arada.
            if x % 4 == 3 {
                grain(tile, x, y, [0.34, 0.22, 0.12], 0.22)
            } else {
                grain(tile, x, y, [0.47, 0.32, 0.18], 0.26)
            }
        }
        TILE_FARMLAND_SIDE => {
            if y < 4 {
                grain(tile, x, y, [0.40, 0.27, 0.15], 0.24)
            } else {
                dirt_pixel(tile, x, y)
            }
        }
        TILE_WHEAT_0 | TILE_WHEAT_1 | TILE_WHEAT_2 | TILE_WHEAT_3 => {
            // Trigo por estágio: talos verticais que crescem e amarelam.
            let stage = (tile - TILE_WHEAT_0) as i32; // 0..3
            let top = 13 - stage * 3; // altura do talo (y cresce para baixo)
            let stalk = x % 4 == 1 || (stage >= 2 && x % 4 == 3);
            if stalk && y >= top {
                let base = if stage >= 3 {
                    [0.88, 0.70, 0.28]
                } else if stage == 2 {
                    [0.62, 0.68, 0.28]
                } else {
                    [0.32, 0.62, 0.22]
                };
                // Espiga: pixels mais largos perto do topo no estágio final.
                if stage >= 2 && y < top + 4 && (x % 4 == 0 || x % 4 == 2) {
                    return shade(base, 1.12);
                }
                return grain(tile, x, y, base, 0.22);
            }
            [0, 0, 0, 0]
        }
        TILE_SAPLING => {
            // Muda: cabinho com folhas no topo, fundo transparente.
            if (7..=8).contains(&x) && y >= 9 {
                return grain(tile, x, y, [0.45, 0.33, 0.18], 0.25);
            }
            let (dx, dy) = (x - 7, y - 6);
            if dx * dx + dy * dy <= 16 && rand(tile, x, y, 31) > 0.18 {
                return grain(tile, x, y, [0.24, 0.58, 0.20], 0.42);
            }
            [0, 0, 0, 0]
        }
        TILE_PIG => grain(tile, x, y, [0.94, 0.62, 0.64], 0.16),
        TILE_PIG_FACE => {
            // Focinho claro no centro, olhos escuros.
            if (5..=10).contains(&x) && (8..=12).contains(&y) {
                if (x == 6 || x == 9) && (9..=11).contains(&y) {
                    return shade([0.72, 0.38, 0.42], 1.0); // narinas
                }
                return shade([0.97, 0.70, 0.72], 1.0);
            }
            if (x == 3 || x == 12) && (4..=6).contains(&y) {
                return shade([0.10, 0.08, 0.10], 1.0); // olhos
            }
            grain(tile, x, y, [0.94, 0.62, 0.64], 0.16)
        }
        TILE_ZOMBIE_SKIN => grain(tile, x, y, [0.38, 0.55, 0.36], 0.30),
        TILE_ZOMBIE_SHIRT => grain(tile, x, y, [0.16, 0.42, 0.44], 0.26),
        TILE_ZOMBIE_PANTS => grain(tile, x, y, [0.24, 0.28, 0.55], 0.24),
        TILE_XP_ORB => {
            // Esfera verde-amarelada com brilho no canto.
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
            let d = (dx * dx + dy * dy).sqrt();
            if d > 7.0 {
                return [0, 0, 0, 0];
            }
            if d < 2.6 && x < 8 && y < 8 {
                return shade([0.92, 1.0, 0.55], 1.0);
            }
            shade([0.55, 0.95, 0.28], 1.0 - d / 14.0)
        }
        TILE_CHEST_SIDE => {
            // Baú: madeira com moldura escura, faixa da tampa e fecho.
            if x == 0 || y == 0 || x == 15 || y == 15 || y == 4 {
                return shade([0.42, 0.28, 0.14], 1.0);
            }
            if (7..=8).contains(&x) && (4..=7).contains(&y) {
                return shade([0.78, 0.80, 0.84], 1.0); // fecho de metal
            }
            grain(tile, x, y, [0.62, 0.44, 0.24], 0.22)
        }
        TILE_CHEST_TOP => {
            if x == 0 || y == 0 || x == 15 || y == 15 {
                shade([0.42, 0.28, 0.14], 1.0)
            } else {
                grain(tile, x, y, [0.66, 0.47, 0.26], 0.20)
            }
        }
        TILE_WOOL => {
            // Lã: cachos claros por célula 2x2.
            let tone = 0.88 + rand(tile, x / 2, y / 2, 41) * 0.20;
            shade([0.92, 0.92, 0.90], tone)
        }
        TILE_BED_TOP => {
            // Cobertor vermelho com travesseiro branco numa ponta (y baixo
            // é a cabeceira; a orientação fina fica para depois).
            if y < 4 {
                grain(tile, x, y, [0.95, 0.95, 0.93], 0.10)
            } else if y == 4 {
                shade([0.62, 0.14, 0.14], 1.0)
            } else {
                grain(tile, x, y, [0.78, 0.20, 0.20], 0.18)
            }
        }
        TILE_BED_SIDE => {
            if y < 6 {
                grain(tile, x, y, [0.78, 0.20, 0.20], 0.18) // cobertor
            } else if y < 9 {
                grain(tile, x, y, [0.95, 0.95, 0.93], 0.10) // lençol
            } else {
                grain(tile, x, y, [0.55, 0.40, 0.24], 0.22) // madeira
            }
        }
        TILE_DOOR_LOWER | TILE_DOOR_UPPER => {
            // Porta de tábuas verticais com painéis e maçaneta.
            if x == 0 || x == 15 || y == 0 || y == 15 {
                return shade([0.48, 0.36, 0.20], 1.0);
            }
            let panel = (3..=6).contains(&x) || (9..=12).contains(&x);
            let rows = if tile == TILE_DOOR_UPPER { (2..=6).contains(&y) || (9..=13).contains(&y) } else { (2..=13).contains(&y) };
            if panel && rows {
                if x == 3 || x == 6 || x == 9 || x == 12 {
                    return shade([0.52, 0.38, 0.22], 1.0);
                }
                return grain(tile, x, y, [0.66, 0.50, 0.30], 0.16);
            }
            if tile == TILE_DOOR_LOWER && x == 13 && (7..=8).contains(&y) {
                return shade([0.80, 0.82, 0.86], 1.0); // maçaneta
            }
            grain(tile, x, y, [0.72, 0.58, 0.34], 0.20)
        }
        TILE_REDSTONE_WIRE => {
            // Cruz de pó no chão; o brilho por potência vem da cor do
            // vértice no meshing (vermelho mais vivo = sinal mais forte).
            let cross = (7..=8).contains(&x) || (7..=8).contains(&y);
            if cross && rand(tile, x, y, 42) > 0.12 {
                shade([0.92, 0.14, 0.10], 0.85 + rand(tile, x, y, 43) * 0.3)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_REDSTONE_TORCH => {
            if (6..=9).contains(&x) && y <= 5 {
                let core = (7..=8).contains(&x) && y >= 2;
                return shade(if core { [1.0, 0.45, 0.35] } else { [0.92, 0.16, 0.12] }, 1.0);
            }
            if (7..=8).contains(&x) && y > 5 {
                return grain(tile, x, y, [0.45, 0.33, 0.18], 0.25);
            }
            [0, 0, 0, 0]
        }
        TILE_LEVER => {
            // Base de pedra e cabo inclinado com ponta.
            if y >= 12 {
                return stone_pixel(tile, x, y, [0.50, 0.50, 0.53]);
            }
            if x == 7 + (12 - y) / 3 && y >= 3 {
                return grain(tile, x, y, [0.55, 0.42, 0.25], 0.2);
            }
            if (9..=11).contains(&x) && y <= 3 {
                return shade([0.72, 0.58, 0.34], 1.0);
            }
            [0, 0, 0, 0]
        }
        TILE_LAMP_OFF | TILE_LAMP_ON => {
            // Lamparina: moldura de ferro/madeira escura nas bordas,
            // vidro âmbar quente no meio com chama central e um
            // montante fino. Sem grade xadrez (foto: grade amarela).
            let border = x <= 1 || x >= 14 || y <= 1 || y >= 14;
            if border {
                return grain(tile, x, y, [0.30, 0.24, 0.18], 0.20);
            }
            if x == 7 || x == 8 {
                // Montante central fino, mais claro que a moldura.
                return grain(tile, x, y, [0.42, 0.34, 0.24], 0.18);
            }
            if tile == TILE_LAMP_ON {
                // Chama: núcleo claro no centro, âmbar nas bordas.
                let d = ((x as f32 - 7.5) / 5.5).powi(2) + ((y as f32 - 8.5) / 6.0).powi(2);
                let c = if d < 0.22 {
                    [0.98, 0.86, 0.55]
                } else if d < 0.65 {
                    [0.94, 0.70, 0.34]
                } else {
                    [0.82, 0.55, 0.26]
                };
                shade(c, 0.94 + rand(tile, x, y, 44) * 0.12)
            } else {
                grain(tile, x, y, [0.58, 0.48, 0.34], 0.22)
            }
        }
        TILE_PISTON_SIDE => {
            if y < 4 {
                grain(tile, x, y, [0.72, 0.58, 0.34], 0.18) // faixa de madeira
            } else {
                stone_pixel(tile, x, y, [0.52, 0.52, 0.55])
            }
        }
        TILE_PISTON_FRONT => {
            if x == 0 || y == 0 || x == 15 || y == 15 {
                shade([0.48, 0.36, 0.20], 1.0)
            } else {
                grain(tile, x, y, [0.72, 0.58, 0.34], 0.16)
            }
        }
        TILE_PISTON_HEAD => {
            if y < 5 {
                grain(tile, x, y, [0.72, 0.58, 0.34], 0.16)
            } else if (7..=8).contains(&x) {
                grain(tile, x, y, [0.55, 0.42, 0.25], 0.2) // braço
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BUTTON => stone_pixel(tile, x, y, [0.55, 0.55, 0.58]),
        TILE_SHEEP_FACE => {
            if (x == 4 || x == 11) && (6..=8).contains(&y) {
                return shade([0.12, 0.10, 0.12], 1.0); // olhos
            }
            if (7..=8).contains(&x) && (11..=12).contains(&y) {
                return shade([0.45, 0.38, 0.36], 1.0); // focinho
            }
            let tone = 0.88 + rand(tile, x / 2, y / 2, 45) * 0.20;
            shade([0.92, 0.92, 0.90], tone)
        }
        TILE_BOOKSHELF => {
            // Prateleiras de tábuas com lombadas coloridas próprias.
            if y % 8 >= 6 {
                return grain(tile, x, y, [0.62, 0.44, 0.24], 0.2);
            }
            let book = (x / 2) + (y / 8) * 3;
            let colors = [[0.72,0.22,0.20],[0.20,0.42,0.78],[0.24,0.62,0.30],[0.82,0.62,0.20],[0.52,0.30,0.72],[0.30,0.68,0.70]];
            let base = colors[(book as usize) % colors.len()];
            if x % 2 == 0 { shade(base, 0.62) } else { grain(tile, x, y, base, 0.18) }
        }
        TILE_ENCHANTING_TABLE => {
            // Obsidiana escura com faixa de diamante e runas claras.
            if y < 3 { return shade([0.20, 0.72, 0.78], 0.85 + rand(tile,x,y,51)*0.25); }
            let mut px = grain(tile, x, y, [0.16, 0.10, 0.28], 0.35);
            if rand(tile, x, y, 52) > 0.93 { px = shade([0.72, 0.62, 0.95], 1.0); }
            px
        }
        TILE_ENCHANTING_TABLE_TOP => {
            let border = x==0 || y==0 || x==15 || y==15;
            if border { return shade([0.16, 0.10, 0.28], 1.0); }
            if (5..=10).contains(&x) && (5..=10).contains(&y) {
                // Livro aberto simplificado no tampo.
                if x == 7 || x == 8 { return shade([0.55, 0.38, 0.22], 1.0); }
                return grain(tile, x, y, [0.94, 0.90, 0.78], 0.12);
            }
            grain(tile, x, y, [0.55, 0.16, 0.22], 0.25)
        }
        TILE_ANVIL => {
            let mut px = stone_pixel(tile, x, y, [0.28, 0.28, 0.32]);
            if y < 4 { px = shade([0.42, 0.42, 0.47], 0.9 + rand(tile,x,y,53)*0.2); }
            if rand(tile,x,y,54) > 0.94 { px = shade([0.58,0.58,0.63],1.0); }
            px
        }
        TILE_ANVIL_TOP => stone_pixel(tile, x, y, [0.40, 0.40, 0.45]),
        TILE_OBSIDIAN => {
            let blob = rand(tile, x/3, y/3, 55);
            let base = if blob > 0.62 { [0.22,0.14,0.38] } else { [0.10,0.06,0.20] };
            let mut px = grain(tile,x,y,base,0.30);
            if rand(tile,x,y,56) > 0.95 { px = shade([0.48,0.36,0.72],1.0); }
            px
        }
        TILE_SUGAR_CANE => {
            // Talos verticais verdes segmentados, fundo transparente.
            if !(x==3 || x==7 || x==11 || x==4 || x==12) { return [0,0,0,0]; }
            if y % 5 == 4 { return shade([0.42,0.62,0.24],1.0); }
            grain(tile,x,y,[0.55,0.78,0.32],0.22)
        }
        TILE_IRON_BLOCK => {
            if x==0 || y==0 || x==15 || y==15 { return shade([0.62,0.63,0.67],1.0); }
            if (x==2||x==13)&&(y==2||y==13) { return shade([0.55,0.56,0.60],1.0); }
            grain(tile,x,y,[0.86,0.87,0.90],0.10)
        }
        TILE_NETHERRACK => {
            // Rocha infernal própria: vermelho escuro com manchas e veios.
            let blob = rand(tile, x / 3, y / 3, 60);
            let base = if blob > 0.66 { [0.48, 0.16, 0.12] } else { [0.36, 0.11, 0.09] };
            let mut px = grain(tile, x, y, base, 0.42);
            if rand(tile, x, y, 61) > 0.93 { px = shade([0.62, 0.24, 0.16], 1.0); }
            px
        }
        TILE_QUARTZ_ORE => {
            // Cristais claros encravados na rocha infernal.
            let cell = rand(tile, x / 4, y / 4, 62);
            if cell > 0.48 && rand(tile, x, y, 63) > 0.34 {
                shade([0.94, 0.88, 0.80], 0.82 + rand(tile, x, y, 64) * 0.36)
            } else {
                grain(tile, x, y, [0.38, 0.12, 0.10], 0.40)
            }
        }
        TILE_GLOWSTONE => {
            // Pedra luminosa: células douradas brilhantes com juntas escuras.
            if x % 4 == 3 || y % 4 == 3 { return shade([0.55, 0.34, 0.12], 1.0); }
            let cell = rand(tile, x / 4, y / 4, 65);
            shade([0.98, 0.72, 0.30], 0.78 + cell * 0.45)
        }
        TILE_SOUL_SAND => {
            // Areia de almas: marrom acinzentado com rostos vagos escuros.
            let mut px = grain(tile, x, y, [0.42, 0.34, 0.27], 0.30);
            let face = ((x == 4 || x == 11) && (5..=7).contains(&y))
                || ((7..=8).contains(&x) && (10..=12).contains(&y));
            if face && rand(tile, x / 8, y / 8, 66) > 0.35 {
                px = shade([0.24, 0.19, 0.16], 1.0);
            }
            px
        }
        TILE_MAGMA => {
            // Crosta escura rachada com brasa laranja nas fendas.
            let crack = rand(tile, x / 2, y / 2, 67) > 0.72 && rand(tile, x, y, 68) > 0.30;
            if crack {
                shade([0.98, 0.42, 0.08], 0.75 + rand(tile, x, y, 69) * 0.55)
            } else {
                grain(tile, x, y, [0.30, 0.14, 0.10], 0.35)
            }
        }
        TILE_CRIMSON_STEM => {
            let column = 0.74 + rand(tile, x, 0, 70) * 0.50;
            shade([0.48, 0.16, 0.20], column)
        }
        TILE_CRIMSON_STEM_TOP => {
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
            let ring = ((dx * dx + dy * dy).sqrt() as i32) % 2 == 0;
            grain(tile, x, y, if ring { [0.58, 0.24, 0.26] } else { [0.42, 0.16, 0.20] }, 0.20)
        }
        TILE_CRIMSON_LEAVES => {
            let mut px = grain(tile, x, y, [0.55, 0.14, 0.18], 0.55);
            if rand(tile, x, y, 71) > 0.86 { px = shade([0.32, 0.07, 0.10], 1.0); }
            else if rand(tile, x, y, 72) > 0.90 { px = shade([0.78, 0.28, 0.30], 1.0); }
            px
        }
        TILE_INFERNAL_FUNGUS => {
            // Chapéu carmesim sobre caule claro, fundo transparente.
            if y < 6 {
                if (2..=13).contains(&x) {
                    return grain(tile, x, y, [0.72, 0.20, 0.22], 0.30);
                }
                return [0, 0, 0, 0];
            }
            if (7..=8).contains(&x) {
                grain(tile, x, y, [0.82, 0.70, 0.58], 0.22)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_PORTAL => {
            // Redemoinho roxo próprio; o alpha do bloco faz a translucidez.
            let swirl = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
            let band = (swirl * 1.7 + rand(tile, x / 2, y / 2, 73) * 2.0) % 3.0;
            if band < 1.0 {
                shade([0.58, 0.22, 0.92], 1.05)
            } else if band < 2.0 {
                shade([0.38, 0.12, 0.72], 1.0)
            } else {
                shade([0.72, 0.42, 1.0], 0.95)
            }
        }
        TILE_QUARTZ_BLOCK => {
            if x == 0 || x == 15 { return shade([0.78, 0.72, 0.64], 1.0); }
            if y == 2 || y == 13 { return shade([0.84, 0.78, 0.70], 1.0); }
            grain(tile, x, y, [0.94, 0.90, 0.84], 0.10)
        }
        TILE_PIG_ZOMBIE => {
            // Pele rosada com manchas esverdeadas (placeholder próprio).
            if rand(tile, x / 3, y / 3, 74) > 0.68 {
                grain(tile, x, y, [0.42, 0.58, 0.36], 0.30)
            } else {
                grain(tile, x, y, [0.88, 0.56, 0.54], 0.22)
            }
        }
        TILE_PIG_ZOMBIE_FACE => {
            if (x == 4 || x == 11) && (6..=8).contains(&y) {
                return shade([0.55, 0.08, 0.10], 1.0); // olhos vermelhos
            }
            if (6..=9).contains(&x) && (10..=12).contains(&y) {
                return shade([0.80, 0.46, 0.46], 1.0); // focinho
            }
            if rand(tile, x / 4, y / 4, 75) > 0.72 {
                grain(tile, x, y, [0.42, 0.58, 0.36], 0.30)
            } else {
                grain(tile, x, y, [0.88, 0.56, 0.54], 0.22)
            }
        }
        TILE_GENERATOR | TILE_BATTERY | TILE_CRUSHER | TILE_ELECTRIC_FURNACE
        | TILE_COMPRESSOR | TILE_STORAGE_CONTROLLER | TILE_STORAGE_DRIVE
        | TILE_STORAGE_TERMINAL | TILE_STORAGE_INTERFACE | TILE_CRAFTING_CPU => {
            // Frente da máquina = carcaça comum + glifo do mecanismo
            // (icones.rs), a mesma imagem da miniatura no inventário.
            let nome = match tile {
                TILE_GENERATOR => "gerador a carvao",
                TILE_BATTERY => "bateria",
                TILE_CRUSHER => "triturador eletrico",
                TILE_ELECTRIC_FURNACE => "fornalha eletrica",
                TILE_STORAGE_CONTROLLER => "controlador de armazenamento",
                TILE_STORAGE_DRIVE => "drive de celulas",
                TILE_STORAGE_TERMINAL => "terminal de armazenamento",
                TILE_STORAGE_INTERFACE => "interface de armazenamento",
                TILE_CRAFTING_CPU => "cpu de crafting",
                _ => "compressor",
            };
            let maquina = crate::icones::maquina_do_nome(nome).expect("maquina conhecida");
            icone_pixel(&crate::icones::machine_front_pixels(maquina), x, y)
        }
        TILE_STORAGE_CELL => icone_pixel(&crate::icones::ICONE_CELULA_DADOS.pixels(), x, y),
        TILE_CABLE => {
            // Isolamento escuro com núcleo de cobre no centro.
            if (6..=9).contains(&x) && (6..=9).contains(&y) {
                shade([0.92, 0.52, 0.28], 1.05)
            } else {
                grain(tile, x, y, [0.16, 0.17, 0.20], 0.22)
            }
        }
        TILE_CONDUIT => {
            // Tubo metálico com três canais coloridos (item/fluido/energia).
            if x == 0 || y == 0 || x == 15 || y == 15 {
                return shade([0.34, 0.37, 0.44], 1.0);
            }
            if y == 4 && (3..=12).contains(&x) { return shade([0.95, 0.75, 0.25], 1.0); }
            if y == 8 && (3..=12).contains(&x) { return shade([0.25, 0.55, 0.95], 1.0); }
            if y == 12 && (3..=12).contains(&x) { return shade([0.98, 0.55, 0.14], 1.0); }
            grain(tile, x, y, [0.58, 0.62, 0.70], 0.16)
        }
        TILE_IRON_DUST | TILE_COPPER_DUST | TILE_GOLD_DUST => {
            let icone = match tile {
                TILE_COPPER_DUST => crate::icones::ICONE_PO_COBRE,
                TILE_GOLD_DUST => crate::icones::ICONE_PO_OURO,
                _ => crate::icones::ICONE_PO,
            };
            icone_pixel(&icone.pixels(), x, y)
        }
        TILE_PLATE => {
            icone_pixel(&crate::icones::ICONE_PLACA.pixels(), x, y)
        }
        TILE_COPPER_WIRE => {
            icone_pixel(&crate::icones::ICONE_BOBINA.pixels(), x, y)
        }
        TILE_CIRCUIT => {
            icone_pixel(&crate::icones::ICONE_CIRCUITO.pixels(), x, y)
        }
        TILE_SHAFT => {
            // Madeira clara com anel de ferro no centro (gira no visual dinâmico).
            if (6..=9).contains(&x) && (6..=9).contains(&y) {
                shade([0.42, 0.44, 0.50], 1.05)
            } else if x % 4 == 0 {
                grain(tile, x, y, [0.48, 0.34, 0.18], 0.20)
            } else {
                grain(tile, x, y, [0.72, 0.55, 0.32], 0.20)
            }
        }
        TILE_GEAR | TILE_LARGE_GEAR => {
            let icone = if tile == TILE_LARGE_GEAR {
                crate::icones::ICONE_ENGRENAGEM_GRANDE
            } else {
                crate::icones::ICONE_ENGRENAGEM
            };
            icone_pixel(&icone.pixels(), x, y)
        }
        TILE_GEARBOX | TILE_ELECTRIC_MOTOR | TILE_MILLSTONE | TILE_PRESS
        | TILE_MIXER | TILE_SAW => {
            let nome = match tile {
                TILE_GEARBOX => "caixa de transmissao",
                TILE_ELECTRIC_MOTOR => "motor eletrico",
                TILE_MILLSTONE => "moedor cinetico",
                TILE_PRESS => "prensa mecanica",
                TILE_MIXER => "misturador cinetico",
                _ => "serraria cinetica",
            };
            let maquina = crate::icones::maquina_do_nome(nome).expect("maquina conhecida");
            icone_pixel(&crate::icones::machine_front_pixels(maquina), x, y)
        }
        TILE_WATERWHEEL => {
            // Pás radiais de madeira sobre fundo transparente.
            let spoke = (7..=8).contains(&x) || (7..=8).contains(&y)
                || ((x - 7).abs() == (y - 7).abs());
            let ring = (x - 7).pow(2) + (y - 7).pow(2);
            if ring <= 58 && (spoke || ring >= 42) {
                grain(tile, x, y, [0.55, 0.38, 0.20], 0.22)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_HAND_CRANK => {
            if (7..=8).contains(&x) && (3..=12).contains(&y)
                || (7..=12).contains(&x) && (3..=4).contains(&y)
            {
                grain(tile, x, y, [0.72, 0.55, 0.32], 0.18)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BELT => {
            // Correia escura com setas claras (rola no visual dinâmico).
            if x == 0 || x == 15 {
                return shade([0.45, 0.38, 0.28], 1.0);
            }
            let chevron = (y % 8) == (x - 8).abs() / 2;
            if chevron && (3..=12).contains(&x) {
                shade([0.92, 0.78, 0.35], 1.0)
            } else {
                grain(tile, x, y, [0.16, 0.15, 0.17], 0.18)
            }
        }
        TILE_HOPPER => {
            if y < 4 || ((4..=9).contains(&y) && (y - 3..=15 - (y - 3)).contains(&x))
                || ((7..=8).contains(&x) && y >= 10)
            {
                grain(tile, x, y, [0.42, 0.44, 0.50], 0.18)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_COMPOSTER => {
            // Lateral da composteira: ripas horizontais de madeira com
            // montantes nos cantos e aro escuro no topo. O composto
            // verde/marrom fica só no tile de cima (TILE_COMPOSTER_TOP)
            // — antes a faixa verde vazava para todas as faces.
            if y <= 1 {
                return grain(tile, x, y, [0.42, 0.30, 0.17], 0.18); // aro
            }
            if x <= 1 || x >= 14 {
                return grain(tile, x, y, [0.48, 0.35, 0.20], 0.18); // montante
            }
            if y % 4 == 3 {
                return shade([0.36, 0.25, 0.14], 1.0); // sombra entre ripas
            }
            let slat_tone = 0.90 + rand(tile, 0, y / 4, 132) * 0.20;
            let mut px = grain(tile, x, y, [0.64, 0.47, 0.27], 0.20);
            for ch in 0..3 {
                px[ch] = (px[ch] as f32 * slat_tone) as u8;
            }
            px
        }
        TILE_COMPOSTER_TOP => {
            // Composto visto de cima: terra escura úmida com restos de
            // folha/caule, cercada pelo aro de madeira.
            if x <= 1 || x >= 14 || y <= 1 || y >= 14 {
                return grain(tile, x, y, [0.45, 0.32, 0.18], 0.18);
            }
            let r = rand(tile, x, y, 133);
            if r > 0.86 {
                shade([0.34, 0.48, 0.24], 0.85 + rand(tile, x, y, 134) * 0.3) // folha
            } else if r > 0.78 {
                shade([0.55, 0.44, 0.26], 1.0) // caule seco
            } else {
                grain(tile, x, y, [0.32, 0.24, 0.15], 0.32)
            }
        }
        TILE_STRAW => {
            // Palha do chapéu do fazendeiro: fibras douradas dessaturadas.
            let fiber = rand(tile, x, 0, 135) * 0.25 + rand(tile, x / 3, y / 3, 136) * 0.15;
            shade([0.78, 0.64, 0.34], 0.82 + fiber)
        }
        TILE_GRINDSTONE => {
            // Pedra redonda de afiar sobre suporte de madeira.
            let ring = (x - 7).pow(2) + (y - 6).pow(2);
            if ring <= 30 {
                if ring >= 20 { shade([0.38, 0.39, 0.43], 1.0) }
                else { grain(tile, x, y, [0.62, 0.63, 0.67], 0.16) }
            } else if y >= 12 {
                grain(tile, x, y, [0.55, 0.39, 0.21], 0.20)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_LECTERN => {
            // Atril: livro aberto claro sobre pedestal de madeira.
            if (3..=12).contains(&x) && (2..=7).contains(&y) {
                if x == 7 || x == 8 { shade([0.55, 0.38, 0.22], 1.0) }
                else if y % 2 == 0 { shade([0.88, 0.84, 0.72], 1.0) }
                else { shade([0.42, 0.36, 0.30], 1.0) }
            } else if (6..=9).contains(&x) && y >= 8 {
                grain(tile, x, y, [0.58, 0.41, 0.23], 0.18)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BREWING_STAND => {
            // Suporte escuro com três frascos coloridos.
            let bottle = ((2..=4).contains(&x) || (6..=9).contains(&x) || (11..=13).contains(&x))
                && (5..=11).contains(&y);
            if bottle {
                let c = if x < 5 { [0.25, 0.75, 0.85] } else if x < 10 { [0.85, 0.30, 0.75] } else { [0.35, 0.90, 0.40] };
                shade(c, if y < 7 { 1.20 } else { 0.90 })
            } else if y == 3 || y == 12 || (7..=8).contains(&x) {
                grain(tile, x, y, [0.30, 0.28, 0.32], 0.18)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_DIRT_PATH => {
            // Terra batida: centro pisado claro, borda de terra escura
            // (sem franja verde — ela virava grade entre blocos).
            let edge = x == 0 || x == 15 || y == 0 || y == 15;
            if edge {
                grain(tile, x, y, [0.56, 0.43, 0.28], 0.24)
            } else if rand(tile, x, y, 131) > 0.90 {
                shade([0.62, 0.56, 0.48], 1.0)
            } else {
                grain(tile, x, y, [0.72, 0.58, 0.38], 0.22)
            }
        }
        TILE_EMERALD => {
            // Gema verde facetada em losango.
            let d = (x - 7).abs() + (y - 7).abs();
            if d <= 5 {
                let c = if x < 7 { [0.15, 0.95, 0.45] } else { [0.05, 0.68, 0.34] };
                shade(c, if d <= 2 { 1.20 } else { 0.95 })
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_GOLDEN_APPLE => {
            let body = (x - 7).pow(2) + (y - 9).pow(2) <= 30;
            if body {
                shade([0.98, 0.78, 0.18], if x < 6 && y < 8 { 1.18 } else { 0.95 })
            } else if (7..=8).contains(&x) && (2..=4).contains(&y) {
                shade([0.45, 0.30, 0.16], 1.0)
            } else if (9..=11).contains(&x) && (2..=3).contains(&y) {
                shade([0.30, 0.72, 0.28], 1.0)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_VILLAGER_FACE => {
            // Rosto próprio: cabelo, sobrancelha, olhos com branco e
            // pupila, nariz sombreado e boca. Só vai na face da frente
            // do modelo (laterais usam TILE_VILLAGER_SKIN).
            if y <= 2 || (y == 3 && (x <= 1 || x >= 14)) {
                return grain(tile, x, y, [0.36, 0.25, 0.16], 0.16); // cabelo
            }
            let eye_white = ((3..=5).contains(&x) || (10..=12).contains(&x)) && (6..=7).contains(&y);
            let pupil = (x == 4 || x == 11) && (6..=7).contains(&y);
            if pupil {
                return shade([0.13, 0.20, 0.16], 1.0);
            }
            if eye_white {
                return shade([0.92, 0.90, 0.84], 1.0);
            }
            if (3..=5).contains(&x) && y == 5 || (10..=12).contains(&x) && y == 5 {
                return shade([0.30, 0.21, 0.13], 1.0); // sobrancelha
            }
            if (7..=8).contains(&x) && (7..=11).contains(&y) {
                // Nariz: luz no meio, sombra nas laterais.
                let c = if x == 7 { [0.74, 0.52, 0.38] } else { [0.66, 0.45, 0.32] };
                return grain(tile, x, y, c, 0.10);
            }
            if (6..=9).contains(&x) && y == 13 {
                return shade([0.52, 0.34, 0.26], 1.0); // boca
            }
            // Pele com bochecha levemente rosada e sombra na mandíbula.
            let cheek = ((2..=4).contains(&x) || (11..=13).contains(&x)) && (9..=11).contains(&y);
            let base = if cheek {
                [0.84, 0.60, 0.44]
            } else if y >= 14 {
                [0.74, 0.53, 0.39]
            } else {
                [0.82, 0.60, 0.44]
            };
            grain(tile, x, y, base, 0.12)
        }
        TILE_VILLAGER_SKIN => {
            // Lateral/nuca/topo da cabeça: cabelo em cima, pele, orelha.
            if y <= 3 {
                return grain(tile, x, y, [0.36, 0.25, 0.16], 0.16);
            }
            if (6..=9).contains(&x) && (7..=10).contains(&y) {
                let inner = (7..=8).contains(&x) && (8..=9).contains(&y);
                return grain(tile, x, y, if inner { [0.68, 0.47, 0.34] } else { [0.78, 0.56, 0.41] }, 0.10);
            }
            grain(tile, x, y, [0.80, 0.58, 0.43], 0.12)
        }
        TILE_VILLAGER_LEGS => {
            // Calça marrom com costura central e sapato escuro embaixo.
            if y >= 13 {
                return grain(tile, x, y, [0.28, 0.20, 0.13], 0.14); // sapato
            }
            if x == 7 || x == 8 {
                return grain(tile, x, y, [0.34, 0.26, 0.18], 0.14); // costura
            }
            let fold = if x % 4 == 0 { 0.88 } else { 1.0 };
            let mut px = grain(tile, x, y, [0.44, 0.34, 0.23], 0.16);
            for ch in 0..3 {
                px[ch] = (px[ch] as f32 * fold) as u8;
            }
            px
        }
        TILE_VILLAGER_FARMER | TILE_VILLAGER_SMITH | TILE_VILLAGER_LIBRARIAN
        | TILE_VILLAGER_CLERIC => {
            // Túnica por profissão, tecido com dobras verticais sutis,
            // gola e barra — sem a cruz de destaque que, repetida em
            // torso/braços/pernas, virava grade amarela na foto.
            let (main, dark, accent) = match tile {
                TILE_VILLAGER_FARMER => ([0.36, 0.52, 0.30], [0.27, 0.40, 0.23], [0.62, 0.48, 0.28]),
                TILE_VILLAGER_SMITH => ([0.40, 0.41, 0.45], [0.30, 0.30, 0.34], [0.36, 0.26, 0.18]),
                TILE_VILLAGER_LIBRARIAN => ([0.30, 0.40, 0.62], [0.23, 0.31, 0.48], [0.82, 0.78, 0.66]),
                _ => ([0.44, 0.30, 0.56], [0.34, 0.23, 0.44], [0.76, 0.62, 0.32]),
            };
            // Gola em V só no topo do torso.
            let collar = y <= 2 && (x as i32 - 7).abs() <= 3 - y;
            if collar {
                return grain(tile, x, y, accent, 0.12);
            }
            // Avental/painel frontal da profissão (ferreiro couro,
            // bibliotecário pergaminho, clérigo faixa dourada fina).
            let panel = match tile {
                TILE_VILLAGER_SMITH => (4..=11).contains(&x) && y >= 5,
                TILE_VILLAGER_LIBRARIAN => (5..=10).contains(&x) && (4..=11).contains(&y),
                TILE_VILLAGER_CLERIC => x == 7 && y >= 3,
                _ => false,
            };
            if panel {
                return grain(tile, x, y, accent, 0.14);
            }
            // Cinto de couro do fazendeiro/ferreiro.
            if matches!(tile, TILE_VILLAGER_FARMER | TILE_VILLAGER_SMITH) && y == 10 {
                return grain(tile, x, y, [0.40, 0.29, 0.18], 0.12);
            }
            if y >= 14 {
                return grain(tile, x, y, dark, 0.14); // barra da túnica
            }
            // Dobras do tecido: listras verticais bem sutis + sombra
            // nas laterais (volume), nunca linha de destaque.
            let fold = match x % 4 {
                0 => 0.90,
                2 => 1.05,
                _ => 1.0,
            };
            let side = if x <= 1 || x >= 14 { 0.86 } else { 1.0 };
            let mut px = grain(tile, x, y, main, 0.14);
            for ch in 0..3 {
                px[ch] = (px[ch] as f32 * fold * side) as u8;
            }
            px
        }
        TILE_GOLEM | TILE_GOLEM_FACE => {
            // Ferro claro com rachaduras e olhos vermelhos no rosto.
            if tile == TILE_GOLEM_FACE
                && ((3..=5).contains(&x) || (10..=12).contains(&x))
                && (6..=7).contains(&y)
            {
                shade([0.92, 0.16, 0.12], 1.0)
            } else if rand(tile, x / 3, y, 141) > 0.90 {
                shade([0.48, 0.50, 0.55], 1.0)
            } else {
                grain(tile, x, y, [0.78, 0.80, 0.83], 0.14)
            }
        }
        TILE_STONE_BRICKS | TILE_INFERNAL_BRICKS => {
            // Tijolos grandes desencontrados, desenho próprio.
            let base = if tile == TILE_STONE_BRICKS { [0.48, 0.48, 0.51] } else { [0.34, 0.16, 0.15] };
            let row = y / 4;
            let offset = if row % 2 == 0 { 0 } else { 4 };
            if y % 4 == 3 || (x + offset) % 8 == 7 {
                shade(base, 0.62)
            } else {
                grain(tile, x, y, base, 0.18)
            }
        }
        TILE_VOID_STONE => {
            // Pedra clara amarelada com manchas frias da ilha final.
            if rand(tile, x / 3, y / 3, 151) > 0.78 {
                grain(tile, x, y, [0.72, 0.70, 0.52], 0.24)
            } else {
                grain(tile, x, y, [0.86, 0.84, 0.62], 0.20)
            }
        }
        TILE_PURPUR | TILE_PURPUR_PILLAR | TILE_PURPUR_PILLAR_TOP => {
            let edge = if tile == TILE_PURPUR_PILLAR { x % 4 == 0 }
                else { x == 0 || y == 0 || x == 15 || y == 15 };
            grain(tile, x, y, if edge { [0.50, 0.34, 0.50] } else { [0.67, 0.48, 0.67] }, 0.10)
        }
        TILE_END_STONE_BRICKS => {
            let seam = y % 4 == 3 || (x + ((y / 4) % 2) * 4) % 8 == 7;
            grain(tile, x, y, if seam { [0.71, 0.68, 0.49] } else { [0.85, 0.83, 0.60] }, 0.10)
        }
        TILE_END_ROD => grain(tile, x, y,
            if y < 3 || y > 12 { [0.63, 0.53, 0.67] } else { [0.91, 0.87, 0.92] }, 0.04),
        TILE_MAGENTA_GLASS => {
            let border = x == 0 || x == 15 || y == 0 || y == 15;
            [if border { 142 } else { 182 }, if border { 45 } else { 71 }, 161, if border { 230 } else { 110 }]
        }
        TILE_LEATHER_HORSE_ARMOR..=TILE_DIAMOND_HORSE_ARMOR => {
            // Ícone de reserva próprio, de manta/peitoral em dois níveis.
            if !(3..=12).contains(&x) || !(2..=13).contains(&y)
                || (y < 5 && x > 8) || ((x < 5 || x > 10) && y > 10)
            {
                [0, 0, 0, 0]
            } else {
                let color = match tile {
                    TILE_LEATHER_HORSE_ARMOR => [0.61, 0.43, 0.25],
                    TILE_IRON_HORSE_ARMOR => [0.82, 0.84, 0.84],
                    TILE_GOLDEN_HORSE_ARMOR => [0.88, 0.69, 0.22],
                    _ => [0.33, 0.83, 0.81],
                };
                let light = if x == 3 || y == 5 { 1.16 } else if x == 12 || y == 10 { 0.68 } else { 0.94 };
                grain(tile, x, y, color.map(|channel| channel * light), 0.07)
            }
        }
        TILE_SHULKER_SHELL => {
            // Ícone próprio: casco lilás chanfrado, com a fenda escura.
            if !(2..=13).contains(&x) || !(3..=12).contains(&y)
                || ((x == 2 || x == 13) && (y == 3 || y == 12))
            {
                [0, 0, 0, 0]
            } else {
                let tone = match y {
                    3..=5 => [0.72, 0.53, 0.76],
                    8 => [0.33, 0.21, 0.41],
                    12 => [0.43, 0.28, 0.51],
                    _ => [0.59, 0.38, 0.64],
                };
                grain(tile, x, y, tone, 0.05)
            }
        }
        TILE_FINAL_FRAME | TILE_FINAL_FRAME_EYE => {
            // Moldura verde-azulada com cavidade central; com olho, a
            // cavidade vira olho roxo brilhante.
            let d = (x - 7).abs() + (y - 7).abs();
            if tile == TILE_FINAL_FRAME_EYE && d <= 4 {
                if d <= 1 { shade([0.16, 0.05, 0.28], 1.0) }
                else { shade([0.30, 0.95, 0.72], 1.12) }
            } else if d <= 4 {
                shade([0.10, 0.20, 0.20], 1.0)
            } else if x == 0 || y == 0 || x == 15 || y == 15 {
                shade([0.16, 0.34, 0.34], 1.0)
            } else {
                grain(tile, x, y, [0.28, 0.52, 0.48], 0.22)
            }
        }
        TILE_FINAL_PORTAL => {
            // Céu estrelado próprio: fundo quase preto com pontos claros.
            if rand(tile, x, y, 161) > 0.90 {
                shade([0.92, 0.96, 1.0], 1.15)
            } else if rand(tile, x / 2, y / 2, 162) > 0.72 {
                grain(tile, x, y, [0.10, 0.06, 0.24], 0.30)
            } else {
                grain(tile, x, y, [0.03, 0.02, 0.10], 0.24)
            }
        }
        TILE_CRYSTAL => {
            let d = (x - 7).abs() + (y - 7).abs();
            if d <= 6 {
                shade(if d <= 2 { [0.98, 0.72, 0.98] } else { [0.78, 0.30, 0.92] }, 1.10)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_CHORUS_STEM => {
            if x == 3 || x == 12 || y % 5 == 4 {
                shade([0.34, 0.22, 0.44], 1.0)
            } else {
                grain(tile, x, y, [0.56, 0.42, 0.68], 0.20)
            }
        }
        TILE_CHORUS_FLOWER => {
            let d = (x - 7).abs() + (y - 7).abs();
            if d <= 3 { shade([0.92, 0.82, 0.98], 1.05) }
            else { grain(tile, x, y, [0.62, 0.48, 0.78], 0.24) }
        }
        TILE_DRAGON_EGG => {
            if rand(tile, x / 3, y / 3, 171) > 0.72 {
                grain(tile, x, y, [0.42, 0.18, 0.62], 0.24)
            } else {
                grain(tile, x, y, [0.08, 0.06, 0.12], 0.18)
            }
        }
        TILE_COBWEB => {
            // Teia procedural: fios radiais + anéis, fundo transparente.
            let (cx, cy) = (x - 8, y - 8);
            let d2 = cx * cx + cy * cy;
            let ring = matches!(d2, 4..=8 | 18..=26 | 44..=56);
            let spoke = cx == 0 || cy == 0 || cx.abs() == cy.abs();
            if ring || (spoke && d2 <= 64) {
                [232, 232, 238, 235]
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BLAZE_SPAWNER => {
            // Grade escura com núcleo de fogo (gerador da fortaleza).
            if x % 4 == 0 || y % 4 == 0 {
                shade([0.16, 0.17, 0.20], 1.0)
            } else if (5..=10).contains(&x) && (5..=10).contains(&y) {
                shade([0.98, 0.52, 0.10], 1.12)
            } else {
                grain(tile, x, y, [0.36, 0.38, 0.44], 0.18)
            }
        }
        TILE_ENDER_PEARL | TILE_EYE_OF_ENDER => {
            let d = (x - 7).pow(2) + (y - 7).pow(2);
            if d <= 34 {
                if tile == TILE_EYE_OF_ENDER && d <= 5 {
                    shade([0.10, 0.05, 0.22], 1.0)
                } else if x < 6 && y < 6 {
                    shade([0.45, 0.98, 0.82], 1.12)
                } else {
                    grain(tile, x, y, [0.08, 0.48, 0.44], 0.20)
                }
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BLAZE_ROD => {
            if (7..=8).contains(&x) && (2..=13).contains(&y) {
                shade([0.98, 0.72, 0.16], if y % 3 == 0 { 1.18 } else { 0.95 })
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BLAZE_POWDER => {
            let half = ((y as i32 - 4).max(0)) / 2;
            if y >= 5 && (8 - half - 1..=8 + half).contains(&x) {
                grain(tile, x, y, [0.98, 0.62, 0.14], 0.34)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_CHORUS_FRUIT => {
            let d = (x - 7).abs() + (y - 8).abs();
            if d <= 6 {
                shade([0.68, 0.44, 0.86], if x < 7 { 1.12 } else { 0.92 })
            } else if (7..=8).contains(&x) && y <= 3 {
                shade([0.42, 0.30, 0.55], 1.0)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_POPPED_CHORUS_FRUIT => {
            let outer = (x - 7).abs() + (y - 8).abs();
            if outer <= 6 {
                let brightness = if x + y < 15 { 1.06 } else { 0.88 };
                let color = if outer <= 3 { [0.92, 0.81, 0.87] } else { [0.70, 0.48, 0.64] };
                shade(color, brightness)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_ENDERMAN => grain(tile, x, y, [0.07, 0.06, 0.10], 0.22),
        TILE_ENDERMAN_FACE => {
            if ((2..=5).contains(&x) || (10..=13).contains(&x)) && (7..=8).contains(&y) {
                shade([0.78, 0.36, 0.98], 1.18)
            } else {
                grain(tile, x, y, [0.07, 0.06, 0.10], 0.20)
            }
        }
        TILE_BLAZE => {
            if rand(tile, x / 2, y / 2, 181) > 0.62 {
                grain(tile, x, y, [0.98, 0.72, 0.14], 0.24)
            } else {
                grain(tile, x, y, [0.82, 0.38, 0.08], 0.24)
            }
        }
        TILE_BLAZE_FACE => {
            if ((3..=5).contains(&x) || (10..=12).contains(&x)) && (6..=8).contains(&y) {
                shade([0.16, 0.08, 0.04], 1.0)
            } else if (6..=9).contains(&x) && y == 11 {
                shade([0.16, 0.08, 0.04], 1.0)
            } else {
                grain(tile, x, y, [0.98, 0.68, 0.14], 0.22)
            }
        }
        TILE_DRAGON => {
            if rand(tile, x / 3, y / 3, 191) > 0.76 {
                grain(tile, x, y, [0.34, 0.28, 0.44], 0.20)
            } else {
                grain(tile, x, y, [0.10, 0.09, 0.14], 0.18)
            }
        }
        TILE_DRAGON_FACE => {
            if ((2..=5).contains(&x) || (10..=13).contains(&x)) && (6..=7).contains(&y) {
                shade([0.92, 0.36, 0.98], 1.18)
            } else if y >= 12 && x % 3 == 0 {
                shade([0.92, 0.92, 0.88], 1.0)
            } else {
                grain(tile, x, y, [0.10, 0.09, 0.14], 0.18)
            }
        }
        TILE_SNOW => grain(tile, x, y, [0.94, 0.96, 0.99], 0.08),
        TILE_ICE => {
            let crack = (x + y * 2) % 11 == 0 || (x * 2 - y).rem_euclid(13) == 0;
            if crack { shade([0.78, 0.90, 0.98], 1.0) } else { grain(tile, x, y, [0.62, 0.80, 0.94], 0.12) }
        }
        TILE_CACTUS_SIDE => {
            if x % 4 == 0 { shade([0.14, 0.42, 0.16], 1.0) }
            else if rand(tile, x, y, 201) > 0.93 { shade([0.88, 0.92, 0.80], 1.0) }
            else { grain(tile, x, y, [0.20, 0.56, 0.22], 0.20) }
        }
        TILE_CACTUS_TOP => {
            if x == 0 || y == 0 || x == 15 || y == 15 { shade([0.14, 0.42, 0.16], 1.0) }
            else { grain(tile, x, y, [0.24, 0.62, 0.26], 0.18) }
        }
        TILE_DEAD_BUSH => {
            // Galhos secos em V a partir da base; resto transparente.
            let stem = (x == 7 || x == 8) && y >= 8;
            let branch = (y >= 4 && (x + y == 14 || x - y == 2)) || (y >= 2 && (x + y == 11 || x - y == 5));
            if stem || branch { shade([0.52, 0.40, 0.24], 0.85 + rand(tile, x, y, 202) * 0.3) } else { [0, 0, 0, 0] }
        }
        TILE_SPRUCE_LOG_SIDE => {
            let column = 0.72 + rand(tile, x, 0, 203) * 0.5;
            shade([0.30, 0.22, 0.14], column)
        }
        TILE_SPRUCE_LOG_TOP => {
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
            let ring = ((dx * dx + dy * dy).sqrt() as i32) % 2 == 0;
            grain(tile, x, y, if ring { [0.52, 0.40, 0.24] } else { [0.40, 0.30, 0.18] }, 0.18)
        }
        TILE_SPRUCE_LEAVES => {
            if rand(tile, x, y, 204) > 0.90 { shade([0.08, 0.26, 0.14], 1.0) }
            else { grain(tile, x, y, [0.14, 0.40, 0.22], 0.45) }
        }
        TILE_JUNGLE_LOG_SIDE => {
            let column = 0.74 + rand(tile, x, 0, 205) * 0.48;
            shade([0.38, 0.28, 0.16], column)
        }
        TILE_JUNGLE_LEAVES => {
            if rand(tile, x, y, 206) > 0.88 { shade([0.10, 0.38, 0.12], 1.0) }
            else { grain(tile, x, y, [0.18, 0.58, 0.18], 0.50) }
        }
        TILE_ACACIA_LOG_SIDE => {
            let column = 0.74 + rand(tile, x, 0, 207) * 0.48;
            shade([0.48, 0.38, 0.28], column)
        }
        TILE_ACACIA_LEAVES => {
            if rand(tile, x, y, 208) > 0.90 { shade([0.30, 0.42, 0.14], 1.0) }
            else { grain(tile, x, y, [0.42, 0.56, 0.20], 0.45) }
        }
        TILE_SANDSTONE_SIDE => {
            if y <= 1 || y >= 14 { grain(tile, x, y, [0.80, 0.72, 0.50], 0.12) }
            else if y == 7 || y == 8 { shade([0.74, 0.64, 0.42], 1.0) }
            else { grain(tile, x, y, [0.86, 0.78, 0.56], 0.14) }
        }
        TILE_SANDSTONE_TOP => {
            let border = x <= 1 || y <= 1 || x >= 14 || y >= 14;
            if border { grain(tile, x, y, [0.80, 0.72, 0.50], 0.12) } else { grain(tile, x, y, [0.88, 0.80, 0.58], 0.12) }
        }
        TILE_TNT_SIDE => {
            if (5..=10).contains(&y) {
                // Faixa clara com letras escuras desenhadas por pixel.
                let letter = (y == 6 || y == 9) && ((2..=4).contains(&x) || (6..=8).contains(&x) || (11..=13).contains(&x))
                    || ((x == 3 || x == 12) && (6..=9).contains(&y));
                if letter { shade([0.16, 0.12, 0.10], 1.0) } else { shade([0.92, 0.88, 0.80], 1.0) }
            } else if y % 4 == 3 { shade([0.62, 0.16, 0.10], 1.0) }
            else { grain(tile, x, y, [0.86, 0.24, 0.14], 0.18) }
        }
        TILE_TNT_TOP => {
            if (6..=9).contains(&x) && (6..=9).contains(&y) { shade([0.30, 0.24, 0.18], 1.0) }
            else { grain(tile, x, y, [0.86, 0.24, 0.14], 0.18) }
        }
        TILE_PRESSURE_PLATE => {
            let border = x <= 1 || y <= 1 || x >= 14 || y >= 14;
            if border { shade([0.42, 0.42, 0.45], 1.0) } else { grain(tile, x, y, [0.58, 0.58, 0.61], 0.14) }
        }
        TILE_CAULDRON_SIDE => {
            if y <= 2 { shade([0.22, 0.22, 0.25], 1.0) }
            else if y >= 13 { shade([0.30, 0.30, 0.33], 1.0) }
            else { grain(tile, x, y, [0.36, 0.36, 0.39], 0.18) }
        }
        TILE_CAULDRON_TOP => {
            let rim = x <= 1 || y <= 1 || x >= 14 || y >= 14;
            if rim { shade([0.30, 0.30, 0.33], 1.0) } else { shade([0.16, 0.16, 0.18], 1.0) }
        }
        TILE_MOSSY_COBBLESTONE => {
            if rand(tile, x / 3, y / 3, 209) > 0.52 { grain(tile, x, y, [0.30, 0.52, 0.26], 0.35) }
            else {
                let (cx, cy) = (x % 4, y % 4);
                if cx == 0 || cy == 0 { shade([0.28, 0.32, 0.28], 1.0) } else { grain(tile, x, y, [0.45, 0.48, 0.45], 0.20) }
            }
        }
        TILE_SPRUCE_PLANKS => {
            if y % 4 == 3 { shade([0.36, 0.26, 0.16], 1.0) }
            else { grain(tile, x, y, [0.54, 0.40, 0.24], 0.20) }
        }
        TILE_TALL_GRASS => {
            // Lâminas subindo da base, alturas variadas por coluna.
            let blade = x % 3 == 1 && y >= 5 + (rand(tile, x, 0, 210) * 6.0) as i32;
            let lean = y >= 9 && x % 5 == 3;
            if blade || lean { shade([0.30, 0.62, 0.22], 0.8 + rand(tile, x, y, 211) * 0.4) } else { [0, 0, 0, 0] }
        }
        TILE_FLOWER => {
            let stem = x == 7 && y >= 7;
            let petal = ((x - 7).abs() <= 2 && (3..=6).contains(&y)) && !((x - 7).abs() == 2 && (y == 3 || y == 6));
            if petal {
                if x == 7 && (4..=5).contains(&y) { shade([0.98, 0.80, 0.20], 1.0) } else { shade([0.92, 0.30, 0.36], 1.0) }
            } else if stem || (y == 10 && (5..=6).contains(&x)) {
                shade([0.24, 0.54, 0.20], 1.0)
            } else { [0, 0, 0, 0] }
        }
        TILE_NETHER_WART_0 => crop_pixel(tile, x, y, 0, [0.55, 0.18, 0.20], [0.72, 0.16, 0.18]),
        TILE_NETHER_WART_1 => crop_pixel(tile, x, y, 1, [0.60, 0.20, 0.22], [0.72, 0.16, 0.18]),
        TILE_NETHER_WART_2 => crop_pixel(tile, x, y, 2, [0.66, 0.22, 0.24], [0.72, 0.16, 0.18]),
        TILE_NETHER_WART_3 => crop_pixel(tile, x, y, 3, [0.72, 0.24, 0.26], [0.80, 0.14, 0.16]),
        TILE_CARROT_0 => crop_pixel(tile, x, y, 0, [0.30, 0.62, 0.24], [0.95, 0.52, 0.14]),
        TILE_CARROT_1 => crop_pixel(tile, x, y, 1, [0.30, 0.62, 0.24], [0.95, 0.52, 0.14]),
        TILE_CARROT_2 => crop_pixel(tile, x, y, 2, [0.28, 0.58, 0.22], [0.95, 0.52, 0.14]),
        TILE_CARROT_3 => crop_pixel(tile, x, y, 3, [0.26, 0.55, 0.20], [0.95, 0.52, 0.14]),
        TILE_MELON_STEM_0 => crop_pixel(tile, x, y, 0, [0.34, 0.60, 0.26], [0.40, 0.66, 0.28]),
        TILE_MELON_STEM_1 => crop_pixel(tile, x, y, 1, [0.34, 0.60, 0.26], [0.40, 0.66, 0.28]),
        TILE_MELON_STEM_2 => crop_pixel(tile, x, y, 2, [0.32, 0.56, 0.24], [0.40, 0.66, 0.28]),
        TILE_MELON_STEM_3 => crop_pixel(tile, x, y, 3, [0.46, 0.58, 0.22], [0.52, 0.62, 0.24]),
        TILE_MELON_SIDE => {
            // Casca listrada vertical, desenho próprio.
            if x % 4 == 0 { grain(tile, x, y, [0.16, 0.44, 0.18], 0.20) }
            else { grain(tile, x, y, [0.36, 0.68, 0.30], 0.20) }
        }
        TILE_MELON_TOP => {
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
            let ring = ((dx * dx + dy * dy).sqrt() as i32) % 3 == 0;
            grain(tile, x, y, if ring { [0.18, 0.46, 0.20] } else { [0.38, 0.70, 0.32] }, 0.18)
        }
        TILE_GLASS_BOTTLE => bottle_pixel(x, y, None, false),
        TILE_DRAGON_BREATH => bottle_pixel(x, y, Some([0.70, 0.18, 0.88]), false),
        TILE_WATER_BOTTLE => bottle_pixel(x, y, Some([0.25, 0.45, 0.92]), false),
        t if (TILE_POTION_BASE..TILE_POTION_BASE + 28).contains(&t) => {
            // Cores na ordem dos tipos de poção (ver alchemy.rs).
            const LIQUIDS: [[f32; 3]; 14] = [
                [0.25, 0.45, 0.92], [0.55, 0.35, 0.75], [0.95, 0.25, 0.35],
                [0.45, 0.10, 0.16], [0.95, 0.45, 0.75], [0.72, 0.16, 0.12],
                [0.45, 0.75, 0.98], [0.98, 0.55, 0.14], [0.20, 0.32, 0.72],
                [0.16, 0.55, 0.85], [0.42, 0.42, 0.48], [0.35, 0.72, 0.20],
                [0.38, 0.48, 0.62], [0.45, 0.92, 0.45],
            ];
            let splash = t >= TILE_SPLASH_POTION_BASE;
            let kind = (t - TILE_POTION_BASE) % 14;
            bottle_pixel(x, y, Some(LIQUIDS[kind as usize]), splash)
        }
        TILE_NETHER_WART_ITEM => {
            let blob = (4..=11).contains(&x) && (5..=13).contains(&y) && (x + y) % 4 != 0;
            if blob { shade([0.74, 0.16, 0.18], 0.8 + rand(tile, x, y, 222) * 0.4) } else { [0, 0, 0, 0] }
        }
        TILE_SPIDER_EYE | TILE_FERMENTED_SPIDER_EYE => {
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 8.5);
            let d = (dx * dx + dy * dy).sqrt();
            let fermented = tile == TILE_FERMENTED_SPIDER_EYE;
            if d < 2.2 {
                shade([0.10, 0.06, 0.08], 1.0)
            } else if d < 4.6 {
                shade(if fermented { [0.55, 0.30, 0.55] } else { [0.78, 0.14, 0.16] }, 1.0)
            } else if d < 5.6 {
                shade([0.92, 0.88, 0.82], 1.0)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_GHAST_TEAR => {
            // Gota pálida brilhante.
            let drop = (7..=8).contains(&x) && (2..=6).contains(&y)
                || (5..=10).contains(&x) && (7..=12).contains(&y) && !((x == 5 || x == 10) && y == 12);
            if drop { shade([0.88, 0.94, 0.98], if x == 6 && y == 8 { 1.1 } else { 0.95 }) } else { [0, 0, 0, 0] }
        }
        TILE_MELON_SLICE | TILE_GLISTENING_MELON => {
            // Fatia triangular: casca verde, polpa vermelha, sementes.
            let inside = y >= 4 && y <= 13 && x >= 14 - y && x <= y + 1;
            if !inside {
                [0, 0, 0, 0]
            } else if y >= 12 {
                shade([0.24, 0.58, 0.26], 1.0)
            } else if (x * 5 + y * 3) % 9 == 0 {
                shade([0.16, 0.12, 0.10], 1.0)
            } else if tile == TILE_GLISTENING_MELON && (x + y) % 4 == 0 {
                shade([0.98, 0.80, 0.22], 1.0) // brilho dourado
            } else {
                shade([0.92, 0.28, 0.32], 0.9 + rand(tile, x, y, 223) * 0.2)
            }
        }
        TILE_CARROT_ITEM | TILE_GOLDEN_CARROT => {
            let leaves = y <= 4 && (x == 6 || x == 8 || x == 10) && y >= 1;
            let body = y >= 5 && y <= 14 && x >= 5 && x <= 12 - (y - 5) / 2;
            if leaves {
                shade([0.30, 0.62, 0.24], 1.0)
            } else if body {
                let gold = tile == TILE_GOLDEN_CARROT;
                shade(if gold { [0.98, 0.78, 0.20] } else { [0.95, 0.52, 0.14] }, if y % 3 == 0 { 0.82 } else { 1.0 })
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_RABBIT_FOOT => {
            let foot = (5..=10).contains(&x) && (8..=13).contains(&y)
                || (6..=8).contains(&x) && (3..=7).contains(&y);
            if foot { shade([0.88, 0.82, 0.74], 0.85 + rand(tile, x, y, 224) * 0.3) } else { [0, 0, 0, 0] }
        }
        TILE_MELON_SEEDS => {
            let seed = (x % 5 == 2) && (y % 5 == 2) && (3..=12).contains(&x) && (3..=12).contains(&y);
            if seed { shade([0.22, 0.18, 0.12], 1.0) } else { [0, 0, 0, 0] }
        }
        TILE_MAGMA_CREAM => {
            let blob = (4..=11).contains(&x) && (5..=12).contains(&y) && (x * y) % 7 != 0;
            if blob {
                shade(if (x + y) % 3 == 0 { [0.98, 0.62, 0.16] } else { [0.88, 0.34, 0.12] }, 1.0)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_INK_SAC | TILE_GLOW_INK_SAC=>{
            let x=x-8;let y=y-8;
            if x*x+y*y>35 || (y < -4 && x.abs()>2){[0;4]}
            else{shade(if tile==TILE_INK_SAC{[0.12,0.15,0.23]}else{[0.18,0.8,0.73]},0.83+rand(tile,x+8,y+8,171)*0.27)}
        }
        TILE_DROPPER_FRONT | TILE_DROPPER_VERTICAL | TILE_DISPENSER_FRONT | TILE_DISPENSER_VERTICAL=>{
            let center=if matches!(tile,TILE_DROPPER_VERTICAL|TILE_DISPENSER_VERTICAL){8}else{9};
            if (5..=10).contains(&x)&&(center-3..=center+2).contains(&y){[30,30,30,255]}
            else {stone_pixel(tile,x,y,[0.45,0.45,0.45])}
        }
        TILE_OBSERVER_FRONT | TILE_OBSERVER_BACK | TILE_OBSERVER_BACK_ON | TILE_OBSERVER_SIDE | TILE_OBSERVER_TOP=>{
            // Fallback procedural próprio. Arte do Java somente lida
            // do pacote local pelo texpack na inicialização.
            if tile==TILE_OBSERVER_FRONT && (3..=5).contains(&y) && ((3..=5).contains(&x)||(10..=12).contains(&x)){[28,28,30,255]}
            else if matches!(tile,TILE_OBSERVER_BACK|TILE_OBSERVER_BACK_ON)&&(6..=9).contains(&x)&&(6..=9).contains(&y){
                if tile==TILE_OBSERVER_BACK_ON{[230,32,18,255]}else{[80,34,34,255]}
            } else {grain(tile,x,y,[0.43,0.43,0.45],0.20)}
        }
        TILE_ARMOR_STAND_ITEM=>{
            if y>=13&&(2..14).contains(&x){[135,135,135,255]}else if (x==7||x==8)||(y==5&&(3..13).contains(&x))||((y>8)&&(x==5||x==10)){[152,108,58,255]}else{[0,0,0,0]}
        },
        TILE_FLOWER_POT=>shade([0.69,0.36,0.22],0.83+0.17*rand(tile,x,y,192)),
        TILE_CLAY=>shade([0.64,0.67,0.71],0.86+0.14*rand(tile,x,y,193)),
        TILE_FLOWER_POT_ITEM=>{
            if (3..13).contains(&x)&&(5..7).contains(&y)||(4..12).contains(&x)&&(7..14).contains(&y){shade([0.69,0.36,0.22],0.82+0.18*rand(tile,x,y,194))}else{[0,0,0,0]}
        },
        TILE_CLAY_BALL=>{
            let d=(x-8)*(x-8)+(y-8)*(y-8);if d<26{shade([0.64,0.67,0.71],0.90+0.10*rand(tile,x,y,195))}else{[0,0,0,0]}
        },
        TILE_BRICK_ITEM=>{
            if (3..13).contains(&x)&&(6..12).contains(&y){shade([0.69,0.36,0.22],0.85+0.15*rand(tile,x,y,196))}else{[0,0,0,0]}
        },
        TILE_BARREL_TOP|TILE_BARREL_BOTTOM|TILE_BARREL_SIDE=>{
            if tile==TILE_BARREL_SIDE&&(y<=2||y>=13){grain(tile,x,y,[0.34,0.28,0.20],0.18)}
            else if tile==TILE_BARREL_TOP&&(6..=9).contains(&x)&&(6..=9).contains(&y){[86,64,42,255]}
            else {grain(tile,x,y,[0.63,0.47,0.26],0.22)}
        }
        TILE_OAK_SIGN=>{
            if (1..=14).contains(&x)&&(2..=9).contains(&y)||(7..=8).contains(&x)&&(10..=15).contains(&y){
                shade([0.70,0.52,0.30],0.86+rand(tile,x,y,175)*0.19)
            }else{[0;4]}
        }
        TILE_BEE_NEST_TOP|TILE_BEE_NEST_BOTTOM|TILE_BEE_NEST_SIDE|TILE_BEEHIVE_END|TILE_BEEHIVE_SIDE=>shade([0.78,0.56,0.25],0.84+0.14*rand(tile,x,y,172)),
        TILE_BEE_NEST_FRONT|TILE_BEEHIVE_FRONT|TILE_BEE_NEST_FULL|TILE_BEEHIVE_FULL=>{
            if (5..11).contains(&x)&&(9..12).contains(&y){if matches!(tile,TILE_BEE_NEST_FULL|TILE_BEEHIVE_FULL){[222,150,17,255]}else{[47,32,13,255]}}
            else{shade([0.78,0.57,0.24],0.82+0.15*rand(tile,x,y,173))}
        },
        TILE_HONEYCOMB|TILE_HONEY_BOTTLE|TILE_HONEYCOMB_BLOCK=>shade([0.94,0.59,0.08],0.85+0.12*rand(tile,x,y,174)),
        TILE_HONEY_BLOCK_TOP|TILE_HONEY_BLOCK_SIDE|TILE_HONEY_BLOCK_BOTTOM=>{
            let mut c=shade([0.98,0.68,0.12],0.82+0.12*rand(tile,x,y,175));c[3]=200;c
        },
        TILE_HANGING_OAK_ITEM=>{
            if (3..13).contains(&x)&&(7..14).contains(&y){shade([0.72,0.58,0.34],0.9+0.1*rand(tile,x,y,183))}
            else if (2..7).contains(&y)&&(x==5||x==10){[108,112,118,255]}else{[0,0,0,0]}
        },
        TILE_STRIPPED_OAK_SIDE=>{
            let vein=if x.rem_euclid(5)==1{0.89}else{1.};
            shade([0.76,0.61,0.37],vein*(0.94+0.06*rand(tile,x,y,178)))
        },
        TILE_STRIPPED_OAK_TOP=>{
            let d=((x-8)*(x-8)+(y-8)*(y-8)) as f32;
            shade([0.76,0.61,0.37],if (d.sqrt()as i32)%3==1{0.86}else{0.98})
        },
        TILE_CHAIN_BLOCK|TILE_CHAIN_ITEM=>{
            // Fallback de elos, arte própria; o pacote local precede.
            let w=if tile==TILE_CHAIN_ITEM{4}else{8};
            let cx=(x-8).abs();let py=y.rem_euclid(8);
            if cx<=w&&(cx>=w-1||py<=1||py>=6){
                if cx==w||py==7{[70,77,85,255]}else{[145,153,161,255]}
            }else{[0,0,0,0]}
        },
        TILE_ITEM_FRAME_WOOD => shade([0.72,0.57,0.36],0.85+0.15*rand(tile,x,y,172)),
        TILE_ITEM_FRAME | TILE_ITEM_FRAME_BACK | TILE_GLOW_ITEM_FRAME | TILE_GLOW_FRAME_BACK => {
            let frame = matches!(tile,TILE_ITEM_FRAME|TILE_GLOW_ITEM_FRAME);
            let bright=matches!(tile,TILE_GLOW_ITEM_FRAME|TILE_GLOW_FRAME_BACK);
            if frame && !(2..=13).contains(&x) || frame && !(2..=13).contains(&y) { [0,0,0,0] }
            else if frame && (x<4 || x>11 || y<4 || y>11) {shade([0.67,0.47,0.27],1.)}
            else {shade(if bright{[0.45,0.55,0.36]}else{[0.45,0.28,0.15]},0.9+0.15*rand(tile,x,y,173))}
        }
        TILE_SALMON | TILE_COOKED_SALMON | TILE_TROPICAL_FISH => {
            // Desenho próprio só no fallback sem a instalação local.
            let d = (y - 8).abs();
            let body = (4..=13).contains(&x) && d <= 1 + i32::from((x - 9).abs() < 3);
            let tail = (2..=4).contains(&x) && d <= 4 - x;
            let fin = (7..=9).contains(&x) && y == 5;
            if !body && !tail && !fin {
                [0, 0, 0, 0]
            } else if x == 12 && y == 7 {
                shade([0.16, 0.11, 0.12], 1.0)
            } else {
                let cooked = tile == TILE_COOKED_SALMON;
                let color = if tile == TILE_TROPICAL_FISH {
                    if x == 6 || x == 10 { [0.93, 0.84, 0.70] } else { [0.88, 0.36, 0.16] }
                } else if cooked { [0.78, 0.43, 0.27] } else { [0.76, 0.36, 0.46] };
                shade(color, if tail || fin || y <= 7 { 0.76 } else { 1.0 })
            }
        }
        TILE_PUFFERFISH => {
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 8.0);
            let d = (dx * dx + dy * dy).sqrt();
            let spike = ((x + y) % 4 == 0 || (x - y).rem_euclid(4) == 0) && d < 6.4;
            if d < 2.0 && x < 8 {
                shade([0.12, 0.10, 0.08], 1.0) // olho
            } else if d < 5.2 {
                shade([0.85, 0.68, 0.28], 0.85 + rand(tile, x, y, 225) * 0.3)
            } else if spike {
                shade([0.62, 0.48, 0.20], 1.0)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_RAW_RABBIT | TILE_COOKED_RABBIT => {
            let body = (4..=11).contains(&x) && (6..=12).contains(&y) && !((x == 4 || x == 11) && y == 12);
            let bone = (7..=8).contains(&x) && (2..=5).contains(&y);
            if bone {
                shade([0.92, 0.90, 0.84], 1.0)
            } else if body {
                let cooked = tile == TILE_COOKED_RABBIT;
                shade(if cooked { [0.62, 0.38, 0.20] } else { [0.88, 0.58, 0.52] }, 0.85 + rand(tile, x, y, 226) * 0.3)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_STRING => {
            let strand = (x - y).abs() <= 1 && (2..=13).contains(&y)
                || (x + y - 15).abs() <= 1 && (2..=13).contains(&y);
            if strand { shade([0.90, 0.90, 0.88], 1.0) } else { [0, 0, 0, 0] }
        }
        TILE_WITHER_SKULL => {
            // Crânio escuro próprio: caixa craniana, olhos vazios e dentes.
            let cranium = (3..=12).contains(&x) && (2..=10).contains(&y);
            let jaw = (5..=10).contains(&x) && (11..=13).contains(&y);
            let eye = ((4..=6).contains(&x) || (9..=11).contains(&x)) && (6..=8).contains(&y);
            let nose = (7..=8).contains(&x) && (9..=10).contains(&y);
            let tooth_gap = jaw && x % 2 == 0 && y >= 12;
            if eye || nose || tooth_gap {
                shade([0.03, 0.03, 0.04], 1.0)
            } else if cranium || jaw {
                shade([0.16, 0.15, 0.17], 0.8 + rand(tile, x, y, 230) * 0.45)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BEACON_SIDE => {
            // Farol: vidro azulado com núcleo brilhante e base escura.
            let frame = x == 0 || x == 15 || y == 0 || y == 15;
            let core = (5..=10).contains(&x) && (5..=10).contains(&y);
            if core {
                shade([0.75, 0.98, 1.0], 1.15)
            } else if frame {
                shade([0.10, 0.22, 0.30], 1.0)
            } else if y >= 13 {
                shade([0.16, 0.18, 0.24], 0.9 + rand(tile, x, y, 231) * 0.2)
            } else {
                [150, 220, 235, 110]
            }
        }
        TILE_BEACON_TOP => {
            let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
            if d < 3.2 {
                shade([0.85, 1.0, 1.0], 1.2)
            } else if d < 6.5 {
                [150, 220, 235, 130]
            } else {
                shade([0.10, 0.22, 0.30], 1.0)
            }
        }
        TILE_NETHER_STAR => {
            // Estrela do vazio: brilho de quatro pontas ciano-branco.
            let dx = (x as f32 - 7.5).abs();
            let dy = (y as f32 - 7.5).abs();
            let star = dx + dy * 2.6 < 4.2 || dy + dx * 2.6 < 4.2;
            if star {
                shade([0.72, 0.98, 1.0], 1.15)
            } else if dx + dy < 3.0 {
                shade([0.95, 1.0, 1.0], 1.25)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_ELYTRA => {
            // Élitros: duas asas cinza-azuladas abertas.
            let left = x < 8 && y >= 3 && y <= 13 && x + (y - 3) / 2 >= 3;
            let right = x >= 8 && y >= 3 && y <= 13 && (15 - x) + (y - 3) / 2 >= 3;
            if left || right {
                let vein = (x + y) % 4 == 0;
                shade(if vein { [0.42, 0.48, 0.58] } else { [0.62, 0.68, 0.78] }, 0.9 + rand(tile, x, y, 232) * 0.25)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_FIREWORK => {
            // Foguete de papel: tubo listrado vermelho/branco e pavio.
            let tube = (6..=9).contains(&x) && (4..=13).contains(&y);
            let tip = (7..=8).contains(&x) && (1..=3).contains(&y);
            if tip {
                shade([0.85, 0.20, 0.18], 1.0)
            } else if tube {
                shade(if y % 3 == 0 { [0.88, 0.24, 0.20] } else { [0.94, 0.92, 0.86] }, 1.0)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_BONE => {
            let shaft = (x - y).abs() <= 1 && (3..=12).contains(&y);
            let knob = ((x <= 4 && y <= 4) || (x >= 11 && y >= 11)) && (x + y) % 3 != 0;
            if shaft || knob {
                shade([0.92, 0.90, 0.82], 0.88 + rand(tile, x, y, 233) * 0.2)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_GOLD_BLOCK | TILE_DIAMOND_BLOCK | TILE_EMERALD_BLOCK => {
            let base = match tile {
                TILE_GOLD_BLOCK => [0.98, 0.80, 0.22],
                TILE_DIAMOND_BLOCK => [0.45, 0.90, 0.92],
                _ => [0.12, 0.82, 0.42],
            };
            let border = x == 0 || x == 15 || y == 0 || y == 15 || x == 7 || y == 7;
            let px = grain(tile, x, y, base, 0.18);
            if border { shade(base, 0.72) } else { px }
        }
        TILE_WITHER_SKELETON | TILE_WITHER_BOSS => {
            // Corpo escuro rachado, desenho próprio.
            let mut px = grain(tile, x, y, [0.13, 0.12, 0.15], 0.30);
            if (x * 3 + y * 5) % 17 == 0 {
                px = shade([0.05, 0.05, 0.07], 1.0);
            }
            px
        }
        TILE_WITHER_SKELETON_FACE | TILE_WITHER_BOSS_FACE => {
            let eye = ((3..=5).contains(&x) || (10..=12).contains(&x)) && (6..=8).contains(&y);
            let mouth = (5..=10).contains(&x) && y == 12;
            if eye {
                shade([0.92, 0.94, 0.98], 1.1)
            } else if mouth {
                shade([0.03, 0.03, 0.04], 1.0)
            } else {
                grain(tile, x, y, [0.14, 0.13, 0.16], 0.28)
            }
        }
        TILE_SPIDER => {
            // Abdômen/pernas: marrom-acinzentado mosqueado, manchas
            // escuras em célula e fiapos claros raros.
            if rand(tile, x / 3, y / 3, 301) > 0.72 {
                grain(tile, x, y, [0.16, 0.13, 0.11], 0.28)
            } else if rand(tile, x, y, 302) > 0.93 {
                shade([0.42, 0.36, 0.30], 1.0)
            } else {
                grain(tile, x, y, [0.27, 0.22, 0.18], 0.30)
            }
        }
        TILE_SPIDER_FACE => {
            // Oito olhos vermelhos em dois grupos + presas claras
            // embaixo, sobre a pele escura do corpo.
            let eye = ((3..=4).contains(&x) || (11..=12).contains(&x)) && (6..=7).contains(&y)
                || ((5..=6).contains(&x) || (9..=10).contains(&x)) && y == 8
                || (x == 7 || x == 8) && y == 9;
            if eye {
                shade([0.85, 0.10, 0.08], 1.1)
            } else if (x == 5 || x == 10) && (12..=14).contains(&y) {
                shade([0.88, 0.84, 0.76], 1.0) // presas
            } else if rand(tile, x / 3, y / 3, 303) > 0.72 {
                grain(tile, x, y, [0.16, 0.13, 0.11], 0.28)
            } else {
                grain(tile, x, y, [0.27, 0.22, 0.18], 0.30)
            }
        }
        TILE_RABBIT => {
            // Pelagem marrom com manchas e barriga clara embaixo.
            if y >= 13 {
                grain(tile, x, y, [0.82, 0.74, 0.64], 0.16)
            } else if rand(tile, x / 3, y / 3, 304) > 0.70 {
                grain(tile, x, y, [0.42, 0.30, 0.19], 0.24)
            } else {
                grain(tile, x, y, [0.58, 0.44, 0.30], 0.24)
            }
        }
        TILE_RABBIT_FACE => {
            // Olhos escuros nas laterais, focinho claro com nariz rosa.
            if (x == 3 || x == 12) && (5..=7).contains(&y) {
                shade([0.12, 0.08, 0.06], 1.0)
            } else if (7..=8).contains(&x) && (9..=10).contains(&y) {
                shade([0.92, 0.58, 0.62], 1.0) // nariz
            } else if (5..=10).contains(&x) && (9..=13).contains(&y) {
                grain(tile, x, y, [0.86, 0.78, 0.68], 0.12) // focinho
            } else if rand(tile, x / 3, y / 3, 305) > 0.70 {
                grain(tile, x, y, [0.42, 0.30, 0.19], 0.24)
            } else {
                grain(tile, x, y, [0.58, 0.44, 0.30], 0.24)
            }
        }
        TILE_GHAST => {
            // Pele pálida com estrias verticais cinzentas (tentáculos
            // e laterais do cubo).
            if x % 5 == 2 && rand(tile, x, y / 4, 306) > 0.35 {
                grain(tile, x, y, [0.78, 0.76, 0.74], 0.14)
            } else {
                grain(tile, x, y, [0.93, 0.92, 0.90], 0.10)
            }
        }
        TILE_GHAST_FACE => {
            // Olhos fechados (linhas escuras), lágrimas escorrendo e
            // boca pequena, sobre a pele pálida.
            let closed_eye = ((3..=5).contains(&x) || (10..=12).contains(&x)) && y == 7;
            let tear = (x == 4 || x == 11) && (8..=11).contains(&y);
            if closed_eye || ((7..=8).contains(&x) && y == 12) {
                shade([0.30, 0.28, 0.28], 1.0)
            } else if tear {
                grain(tile, x, y, [0.72, 0.70, 0.68], 0.12)
            } else {
                grain(tile, x, y, [0.93, 0.92, 0.90], 0.10)
            }
        }
        TILE_ZOMBIE_FACE => {
            // Rosto verde: olhos fundos escuros, boca torta e
            // manchas de podridão (laterais usam TILE_ZOMBIE_SKIN).
            if ((3..=5).contains(&x) || (10..=12).contains(&x)) && (6..=7).contains(&y) {
                shade([0.10, 0.14, 0.09], 1.0)
            } else if (6..=9).contains(&x) && y == 12 {
                shade([0.20, 0.30, 0.18], 1.0)
            } else if rand(tile, x / 3, y / 3, 307) > 0.74 {
                grain(tile, x, y, [0.28, 0.42, 0.27], 0.30)
            } else {
                grain(tile, x, y, [0.38, 0.55, 0.36], 0.30)
            }
        }
        TILE_SHEEP_BODY => {
            // Lã fofa do corpo: cachos grandes com sombra entre eles
            // (mais volumosa que o bloco de lã).
            let curl = rand(tile, x / 3, y / 3, 308);
            if curl > 0.78 {
                shade([0.80, 0.79, 0.76], 1.0)
            } else {
                let tone = 0.90 + rand(tile, x / 2, y / 2, 309) * 0.16;
                shade([0.94, 0.93, 0.90], tone)
            }
        }
        TILE_SHEEP_LEG => {
            // Perna fina marrom-acinzentada com casco escuro embaixo.
            if y >= 14 {
                grain(tile, x, y, [0.30, 0.26, 0.24], 0.16)
            } else {
                grain(tile, x, y, [0.62, 0.52, 0.44], 0.22)
            }
        }
        TILE_SHEEP_SKIN => {
            // Pele marrom-acinzentada da cabeça/corpo sob a lã, com
            // focinho mais claro embaixo (o rosto é tile próprio).
            if y >= 12 {
                grain(tile, x, y, [0.72, 0.62, 0.54], 0.14)
            } else {
                grain(tile, x, y, [0.60, 0.50, 0.42], 0.18)
            }
        }
        TILE_PIG_ZOMBIE_TORSO => {
            // Túnica marrom rasgada com pele esverdeada aparecendo e
            // cinto escuro na barra.
            if y >= 14 {
                grain(tile, x, y, [0.30, 0.22, 0.15], 0.18)
            } else if rand(tile, x / 3, y / 3, 310) > 0.66 {
                grain(tile, x, y, [0.42, 0.58, 0.36], 0.30)
            } else {
                grain(tile, x, y, [0.52, 0.38, 0.26], 0.24)
            }
        }
        TILE_PIG_ZOMBIE_LEGS => {
            // Calça/pele rosada com manchas verdes e sapato escuro.
            if y >= 14 {
                grain(tile, x, y, [0.24, 0.20, 0.18], 0.16)
            } else if rand(tile, x / 3, y / 3, 311) > 0.68 {
                grain(tile, x, y, [0.42, 0.58, 0.36], 0.30)
            } else {
                grain(tile, x, y, [0.82, 0.54, 0.50], 0.22)
            }
        }
        TILE_VILLAGER_ROBE => {
            // Túnica marrom de aldeão sem profissão: dobras verticais
            // e cinto (as profissões têm tiles próprios).
            if y == 11 {
                grain(tile, x, y, [0.34, 0.25, 0.17], 0.14)
            } else {
                let fold = match x % 4 {
                    0 => 0.90,
                    2 => 1.05,
                    _ => 1.0,
                };
                let mut px = grain(tile, x, y, [0.50, 0.39, 0.29], 0.16);
                for ch in 0..3 {
                    px[ch] = (px[ch] as f32 * fold) as u8;
                }
                px
            }
        }
        TILE_STAR => shade([0.95, 0.97, 1.0], 1.0),
        TILE_OAK_TRAPDOOR => {
            // Alçapão de carvalho: moldura grossa, tábuas horizontais
            // dentro e duas frestas escuras (a silhueta clássica).
            let frame = x < 2 || x > 13 || y < 2 || y > 13;
            if frame {
                return grain(tile, x, y, [0.52, 0.38, 0.20], 0.18);
            }
            if (y == 5 || y == 10) && (3..=12).contains(&x) {
                return shade([0.30, 0.20, 0.10], 1.0); // fresta entre tábuas
            }
            if (x == 7 || x == 8) && (y == 3 || y == 12) {
                return shade([0.24, 0.16, 0.08], 1.0); // ferragem
            }
            grain(tile, x, y, [0.68, 0.52, 0.30], 0.20)
        }
        TILE_LANTERN => {
            // Lanterna: gaiola de ferro escuro com núcleo quente.
            // O corpo mora no centro (a caixa procedural recorta
            // 5/16..11/16 do tile); com pacote externo o modelo
            // real usa o UV dele sobre a textura do David.
            let in_body = (4..=11).contains(&x) && (2..=13).contains(&y);
            if !in_body {
                return [0, 0, 0, 0];
            }
            let frame = x == 4 || x == 11 || y == 2 || y == 13 || y == 3;
            if frame {
                return grain(tile, x, y, [0.16, 0.15, 0.18], 0.15);
            }
            if x == 5 || x == 10 {
                return shade([0.30, 0.28, 0.32], 1.0); // barra lateral
            }
            // Núcleo: gradiente quente, centro quase branco.
            let dx = (x as f32 - 7.5).abs() / 2.5;
            let dy = (y as f32 - 8.0).abs() / 4.5;
            let heat = (1.0 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            shade(
                [
                    0.85 + heat * 0.15,
                    0.45 + heat * 0.45,
                    0.10 + heat * 0.45,
                ],
                1.0,
            )
        }
        TILE_RAIL | TILE_RAIL_CORNER => {
            // Trilho reto: dormentes de madeira e dois trilhos de
            // aço verticais (norte-sul; o meshing gira o UV).
            // Curva: os trilhos dobram do norte para o leste.
            let sleeper = y % 4 == 1 || y % 4 == 2;
            let steel = [0.62, 0.64, 0.68];
            let steel_dark = [0.38, 0.40, 0.44];
            let on_rail = if tile == TILE_RAIL {
                x == 3 || x == 4 || x == 11 || x == 12
            } else {
                // Arcos concêntricos centrados no canto nordeste
                // (16,0): raios casando com os trilhos retos.
                let dx = 15.5 - x as f32;
                let dy = y as f32 + 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                (3.0..5.0).contains(&r) || (11.0..13.0).contains(&r)
            };
            if on_rail {
                let highlight = if tile == TILE_RAIL {
                    x == 3 || x == 11
                } else {
                    let dx = 15.5 - x as f32;
                    let dy = y as f32 + 0.5;
                    let r = (dx * dx + dy * dy).sqrt();
                    r < 4.0 || (11.0..12.0).contains(&r)
                };
                return shade(if highlight { steel } else { steel_dark }, 1.0);
            }
            if sleeper {
                let span = if tile == TILE_RAIL {
                    (2..=13).contains(&x)
                } else {
                    let dx = 15.5 - x as f32;
                    let dy = y as f32 + 0.5;
                    let r = (dx * dx + dy * dy).sqrt();
                    (1.5..14.0).contains(&r)
                };
                if span {
                    return grain(tile, x, y, [0.42, 0.30, 0.17], 0.22);
                }
            }
            [0, 0, 0, 0]
        }
        _ => grain(tile, x, y, [0.9, 0.2, 0.9], 0.2), // tile desconhecido: magenta
    }
}

// ---------------------------------------------------------------------
// Desenho 32×32 (revisão visual): paleta natural, sem neon.
//
// Estratégia: os tiles de mundo natural e os mais visíveis são
// redesenhados aqui em 32×32 com ruído em duas escalas (aglomerado
// grande + grão fino). Os demais tiles reaproveitam o desenho legado
// 16×16 (`pixel_legado16`) amostrado 2×, com dessaturação leve, teto
// de croma e grão fino por cima — coerentes, sem o saturado chapado
// da versão anterior, e sem reescrever 180 desenhos de item/máquina.
//
// Todo o ruído de superfície é PERIÓDICO no tile (lattice com wrap),
// então blocos vizinhos não mostram emenda de ruído.
// ---------------------------------------------------------------------

/// Cor sRGB 0..1 a partir de bytes (para a paleta ser legível em hex).
fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn rgba(c: [f32; 3], alpha: u8) -> [u8; 4] {
    let mut px = shade(c, 1.0);
    px[3] = alpha;
    px
}

/// Ruído de valor periódico: `period_x`×`period_y` células de lattice
/// ao longo do tile, com wrap nas bordas (tileável) e interpolação
/// suave. Retorna ~0..1 com média ~0,5.
fn vnoise(tile: u16, x: i32, y: i32, period_x: i32, period_y: i32, salt: u64) -> f32 {
    vnoise_sized(tile, x, y, period_x, period_y, salt, 32)
}

/// Como `vnoise`, mas para coordenadas num tile de `size` px (o desenho
/// base é 32; o detalhe fino trabalha em 64).
fn vnoise_sized(tile: u16, x: i32, y: i32, period_x: i32, period_y: i32, salt: u64, size: i32) -> f32 {
    let fx = x as f32 / size as f32 * period_x as f32;
    let fy = y as f32 / size as f32 * period_y as f32;
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (smooth(fx - ix as f32), smooth(fy - iy as f32));
    let corner = |dx: i32, dy: i32| {
        rand(
            tile,
            (ix + dx).rem_euclid(period_x),
            (iy + dy).rem_euclid(period_y),
            salt,
        )
    };
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// Aglomerado grande (célula 8px) + médio (4px) + fino (2px).
fn fbm(tile: u16, x: i32, y: i32, salt: u64) -> f32 {
    0.50 * vnoise(tile, x, y, 4, 4, salt)
        + 0.30 * vnoise(tile, x, y, 8, 8, salt + 101)
        + 0.20 * vnoise(tile, x, y, 16, 16, salt + 202)
}

/// Rampa de 3 cores: escuro -> base -> claro conforme `t` (0..1).
fn ramp3(t: f32, dark: [f32; 3], base: [f32; 3], light: [f32; 3]) -> [f32; 3] {
    if t < 0.5 {
        mix(dark, base, t * 2.0)
    } else {
        mix(base, light, (t - 0.5) * 2.0)
    }
}

/// Rampa de 5 tons no espírito pixel-art 16-bit (pedido do David:
/// menos "8 bits" chapado, mais paleta rica de SNES): sombra puxada
/// para o frio (azul/roxo), luz puxada para o quente, e dois tons
/// intermediários de verdade entre escuro/base/claro. É o que dá
/// volume e gradiente suave em vez de cor chapada com ruído.
fn ramp5(t: f32, dark: [f32; 3], base: [f32; 3], light: [f32; 3]) -> [f32; 3] {
    let shadow = [
        dark[0] * 0.80,
        dark[1] * 0.86,
        (dark[2] * 1.14).min(1.0),
    ];
    let highlight = [
        (light[0] * 1.09).min(1.0),
        (light[1] * 1.03).min(1.0),
        light[2] * 0.86,
    ];
    let stops = [
        shadow,
        mix(dark, base, 0.45),
        base,
        mix(base, light, 0.55),
        highlight,
    ];
    let pos = t.clamp(0.0, 1.0) * 4.0;
    let i = (pos.floor() as usize).min(3);
    mix(stops[i], stops[i + 1], pos - i as f32)
}

/// Superfície natural genérica: rampa de 5 tons pelo fbm + grão fino
/// SUAVE (ruído interpolado, não sorteio por pixel — sorteio por pixel
/// é o que dava o aspecto "8 bits" de ruído chapado).
fn surface(
    tile: u16,
    x: i32,
    y: i32,
    dark: [f32; 3],
    base: [f32; 3],
    light: [f32; 3],
    salt: u64,
) -> [f32; 3] {
    let t = fbm(tile, x, y, salt);
    let fine = 0.965 + vnoise(tile, x, y, 32, 32, salt + 303) * 0.07;
    let c = ramp5(t, dark, base, light);
    [c[0] * fine, c[1] * fine, c[2] * fine]
}

// Paleta natural (sRGB), recalibrada pelas fotos reais de 2026-12-12:
// grama era lima claro demais (base #6a9a4a + tint verde virava neon),
// terra avermelhada demais. Verde mais fundo e menos amarelo, terra
// marrom dessaturada — o conjunto grama/terra/folha/tronco tem que
// parecer do mesmo jogo, não quatro verdes/marrons brigando.
const GRASS_DARK: [f32; 3] = [0.26, 0.42, 0.19]; // ~#426b30
const GRASS_BASE: [f32; 3] = [0.36, 0.54, 0.26]; // ~#5c8a42
const GRASS_LIGHT: [f32; 3] = [0.45, 0.63, 0.31]; // ~#73a14f
const GRASS_DRY: [f32; 3] = [0.50, 0.57, 0.30]; // mancha seca amarelada
const DIRT_DARK: [f32; 3] = [0.33, 0.22, 0.13];
const DIRT_BASE: [f32; 3] = [0.46, 0.33, 0.21]; // marrom quente contido
const DIRT_LIGHT: [f32; 3] = [0.57, 0.42, 0.27];
const STONE_DARK: [f32; 3] = [0.40, 0.41, 0.44];
const STONE_BASE: [f32; 3] = [0.50, 0.51, 0.54];
const STONE_LIGHT: [f32; 3] = [0.60, 0.61, 0.64];

fn grass_color(tile: u16, x: i32, y: i32) -> [f32; 3] {
    let mut c = surface(tile, x, y, GRASS_DARK, GRASS_BASE, GRASS_LIGHT, 1000);
    // Manchas secas grandes e raras, para o campo não ser um verde só.
    let dry = vnoise(tile, x, y, 2, 2, 1007);
    if dry > 0.66 {
        c = mix(c, GRASS_DRY, (dry - 0.66) * 1.6);
    }
    // Pontas de lâmina claras e sombra entre lâminas (grão dirigido).
    let blade = rand(tile, x, y, 1008);
    if blade > 0.94 {
        c = mix(c, GRASS_LIGHT, 0.65);
    } else if blade < 0.05 {
        c = mix(c, GRASS_DARK, 0.7);
    }
    c
}

fn dirt_color(tile: u16, x: i32, y: i32) -> [f32; 3] {
    let mut c = surface(tile, x, y, DIRT_DARK, DIRT_BASE, DIRT_LIGHT, 1100);
    // Torrões: células 4px bem mais escuras/claras que o entorno.
    let clod = vnoise(tile, x, y, 8, 8, 1107);
    if clod < 0.30 {
        c = mix(c, DIRT_DARK, 0.55);
    } else if clod > 0.74 {
        c = mix(c, DIRT_LIGHT, 0.5);
    }
    // Pedrinhas raras.
    if rand(tile, x, y, 1108) > 0.975 {
        c = rgb(0x8d, 0x82, 0x74);
    }
    c
}

fn stone_color(tile: u16, x: i32, y: i32, dark: [f32; 3], base: [f32; 3], light: [f32; 3]) -> [f32; 3] {
    let mut c = surface(tile, x, y, dark, base, light, 1200);
    // Veios/rachaduras finas: onde o ruído cruza o meio, escurece.
    let vein = (fbm(tile, x, y, 1250) - 0.5).abs();
    if vein < 0.018 {
        c = mix(c, dark, 0.65);
    }
    c
}

/// Ardósia profunda: estratos horizontais azul-acinzentados escuros
/// com junta de camada. É o fundo do tile de ardósia e das variantes
/// de minério de ardósia (mesma leitura visual).
fn deepslate_color(tile: u16, x: i32, y: i32) -> [f32; 3] {
    let band = ((y as f32 + (vnoise(tile, x, y, 2, 8, 2593) - 0.5) * 3.0) / 4.0) as i32;
    let strata = if band % 2 == 0 { 1.0 } else { 0.86 };
    let mut c = surface(tile, x, y, rgb(0x33, 0x34, 0x3c), rgb(0x44, 0x45, 0x4f), rgb(0x55, 0x56, 0x62), 2600);
    if band % 2 == 1 && y % 4 == 3 {
        c = mix(c, rgb(0x26, 0x27, 0x30), 0.45);
    }
    [c[0] * strata, c[1] * strata, c[2] * strata]
}

/// Lateral de tronco com casca: placas verticais, sulcos escuros
/// irregulares que descem tortos, e nós ocasionais.
fn bark_color(tile: u16, x: i32, y: i32, dark: [f32; 3], base: [f32; 3], light: [f32; 3]) -> [f32; 3] {
    // Placa de casca: tom por coluna larga (4px) que muda devagar em y.
    let plate = vnoise(tile, x, y, 8, 2, 1300);
    let mut c = ramp3(plate, dark, base, light);
    // Sulco: faixa vertical estreita cuja posição ondula com y.
    let wobble = (vnoise(tile, x, y, 2, 4, 1307) - 0.5) * 3.0;
    let groove = vnoise(tile, x + wobble as i32, y, 16, 2, 1314);
    if groove < 0.42 {
        c = mix(c, dark, 0.88);
    } else if groove > 0.80 {
        c = mix(c, light, 0.45); // crista da placa pegando luz
    }
    // Fendas curtas bem escuras dentro do sulco.
    if groove < 0.26 && rand(tile, x, y / 6, 1321) > 0.45 {
        c = mix(c, [dark[0] * 0.55, dark[1] * 0.55, dark[2] * 0.55], 0.8);
    }
    // Nós: centro escuro com anel, em grade 16px esparsa.
    for cy in 0..2 {
        for cx in 0..2 {
            if rand(tile, cx, cy, 1328) > 0.62 {
                let nx = cx * 16 + 4 + (rand(tile, cx, cy, 1329) * 8.0) as i32;
                let ny = cy * 16 + 4 + (rand(tile, cx, cy, 1330) * 8.0) as i32;
                let d = (((x - nx) as f32).powi(2) + ((y - ny) as f32 * 1.4).powi(2)).sqrt();
                if d < 1.6 {
                    c = mix(c, dark, 0.9);
                } else if d < 3.0 {
                    c = mix(c, light, 0.35);
                }
            }
        }
    }
    let fine = 0.94 + rand(tile, x, y, 1331) * 0.12;
    [c[0] * fine, c[1] * fine, c[2] * fine]
}

/// Topo de tronco: anéis de crescimento irregulares + casca na borda.
fn log_top_color(tile: u16, x: i32, y: i32, dark: [f32; 3], base: [f32; 3], light: [f32; 3], bark: [f32; 3]) -> [f32; 3] {
    let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
    let dist = (dx * dx + dy * dy).sqrt();
    if dist > 14.2 {
        // Borda de casca (com o canto do bloco um pouco mais escuro).
        let t = fbm(tile, x, y, 1400);
        return ramp3(t, [bark[0] * 0.6, bark[1] * 0.6, bark[2] * 0.6], bark, base);
    }
    // Anéis: seno da distância deformado pelo ruído (não são círculos perfeitos).
    let warp = (fbm(tile, x, y, 1407) - 0.5) * 2.4;
    let ring = ((dist + warp) * 1.55).sin() * 0.5 + 0.5;
    let mut c = ramp3(ring, dark, base, light);
    if dist < 1.8 {
        c = mix(c, dark, 0.7); // miolo
    }
    // Rachadura radial curta ocasional.
    let angle = dy.atan2(dx);
    if dist > 5.0 && (angle * 3.0).sin().abs() < 0.06 && rand(tile, x / 4, y / 4, 1414) > 0.5 {
        c = mix(c, dark, 0.6);
    }
    let fine = 0.95 + rand(tile, x, y, 1415) * 0.10;
    [c[0] * fine, c[1] * fine, c[2] * fine]
}

/// Folhas: aglomerados de tom, bolsões de sombra, pontas claras e
/// furos de verdade (alpha 0) em cachos — o meshing/shader recorta.
/// `hole` ~0..1 controla a fração de furos (pinheiro denso < selva).
fn leaves_pixel(tile: u16, x: i32, y: i32, dark: [f32; 3], base: [f32; 3], light: [f32; 3], hole: f32) -> [u8; 4] {
    // Furos em cachos de 2-4px: ruído de célula 2px acima do limiar,
    // com borda irregular por pixel.
    let hole_noise = vnoise(tile, x, y, 16, 16, 1500);
    let threshold = 0.92 - hole * 0.35;
    if hole_noise > threshold && rand(tile, x, y, 1507) > 0.18 {
        return [0, 0, 0, 0];
    }
    let mut c = surface(tile, x, y, dark, base, light, 1514);
    // Aglomerados com volume: cada cacho de ~8px tem crista clara no
    // alto-esquerda e bolsão de sombra embaixo-direita, para a copa
    // ler como massa de folhas e não placa verde com ruído.
    let cluster = vnoise(tile, x, y, 8, 8, 1521);
    let cluster_lit = vnoise(tile, x + 3, y + 3, 8, 8, 1521);
    if cluster < 0.30 {
        c = mix(c, dark, 0.7);
    } else if cluster > 0.72 && cluster_lit > cluster {
        c = mix(c, light, 0.55);
    }
    // Folhinhas individuais pegando luz / em sombra.
    let leaf = rand(tile, x, y, 1528);
    if leaf > 0.93 {
        c = mix(c, light, 0.7);
    } else if leaf < 0.07 {
        c = mix(c, dark, 0.75);
    }
    rgba(c, 255)
}

/// Tábuas: 4 pranchas horizontais com junta escura, veio ondulado,
/// emenda vertical desencontrada, nós e pregos.
fn planks_color(tile: u16, x: i32, y: i32, dark: [f32; 3], base: [f32; 3], light: [f32; 3]) -> [f32; 3] {
    let board = y / 8;
    if y % 8 == 7 {
        return mix(dark, base, 0.25); // junta entre pranchas
    }
    if y % 8 == 0 {
        // Fio de luz no topo da prancha (bisel).
        let t = fbm(tile, x, y, 1600);
        return ramp3(t, base, light, light);
    }
    let board_tone = 0.88 + rand(tile, 0, board, 1607) * 0.24;
    let mut c = surface(tile, x, y, dark, base, light, 1614);
    // Veio: linhas horizontais onduladas pelo ruído.
    let grain_line = ((y as f32 + (fbm(tile, x, y, 1621) - 0.5) * 5.0) * 1.9).sin();
    if grain_line > 0.82 {
        c = mix(c, dark, 0.45);
    } else if grain_line < -0.88 {
        c = mix(c, light, 0.35);
    }
    // Emenda vertical da prancha (posição por tábua, desencontrada).
    let seam = 4 + (rand(tile, board, 0, 1628) * 24.0) as i32;
    if x == seam {
        c = mix(c, dark, 0.7);
    }
    // Nó da madeira ocasional (posição varia com a variante): os
    // pregos fixos em x=2/29 viravam grade de pontinhos escuros
    // repetida em todo bloco da parede (foto do David).
    let knot_x = 5 + (rand(tile, board, 7, 1635) * 22.0) as i32;
    if rand(tile, board, 8, 1636) > 0.55 && (x - knot_x).abs() <= 1 && y % 8 == 4 {
        c = mix(c, dark, 0.55);
    }
    [c[0] * board_tone, c[1] * board_tone, c[2] * board_tone]
}

/// Minério: 3-4 veios/aglomerados do mineral encravados na pedra,
/// com faceta clara e sombra de contato — não pontinhos soltos.
fn ore_color32(tile: u16, x: i32, y: i32, gem_dark: [f32; 3], gem: [f32; 3], gem_light: [f32; 3]) -> [f32; 3] {
    ore_color32_host(tile, x, y, false, gem_dark, gem, gem_light)
}

/// Idem, encravado na ardósia profunda (estratos escuros de fundo;
/// o veio mantém a paleta da versão em pedra para o mineral
/// continuar reconhecível, e ganha contraste do fundo escuro).
fn deepslate_ore_color32(tile: u16, x: i32, y: i32, gem_dark: [f32; 3], gem: [f32; 3], gem_light: [f32; 3]) -> [f32; 3] {
    ore_color32_host(tile, x, y, true, gem_dark, gem, gem_light)
}

fn ore_color32_host(tile: u16, x: i32, y: i32, deep: bool, gem_dark: [f32; 3], gem: [f32; 3], gem_light: [f32; 3]) -> [f32; 3] {
    let mut c = if deep {
        deepslate_color(tile, x, y)
    } else {
        stone_color(tile, x, y, STONE_DARK, STONE_BASE, STONE_LIGHT)
    };
    for i in 0..4 {
        if i == 3 && rand(tile, i, 0, 1700) < 0.45 {
            continue; // às vezes só 3 veios
        }
        let cx = 5.0 + rand(tile, i, 1, 1701) * 22.0;
        let cy = 5.0 + rand(tile, i, 2, 1702) * 22.0;
        let radius = 3.1 + rand(tile, i, 3, 1703) * 1.9;
        // Veio alongado: elipse girada por veio.
        let ang = rand(tile, i, 4, 1704) * std::f32::consts::PI;
        let (dx, dy) = (x as f32 - cx, y as f32 - cy);
        let (u, v) = (dx * ang.cos() + dy * ang.sin(), -dx * ang.sin() + dy * ang.cos());
        let d = ((u / (radius * 1.5)).powi(2) + (v / radius).powi(2)).sqrt();
        let edge = d + (fbm(tile, x, y, 1710 + i as u64) - 0.5) * 0.55;
        if edge < 1.0 {
            // Dentro do veio: facetas por célula 2px, brilho no alto-esquerda.
            let facet = rand(tile, x / 2, y / 2, 1720);
            let mut g = ramp3(facet, gem_dark, gem, gem_light);
            if dx + dy < -radius * 0.5 && rand(tile, x, y, 1721) > 0.55 {
                g = mix(g, gem_light, 0.75);
            }
            if edge > 0.82 {
                g = mix(g, gem_dark, 0.55); // borda do veio em sombra
            }
            c = g;
        } else if edge < 1.18 {
            // Sombra de contato no hospedeiro (pedra ou ardósia).
            let host_dark = if deep { rgb(0x26, 0x27, 0x30) } else { STONE_DARK };
            c = mix(c, host_dark, 0.55);
        }
    }
    c
}

/// Lã: mechas/cachos com sombra nas dobras — ovelha não é caixa branca.
fn wool_color(tile: u16, x: i32, y: i32) -> [f32; 3] {
    let base = rgb(0xe6, 0xdf, 0xd0);
    let shadow = rgb(0xbc, 0xb2, 0x9a);
    let light = rgb(0xf5, 0xf0, 0xe3);
    // Cachos: padrão celular ondulado + aglomerado grande.
    let curl = ((x as f32 * 0.9 + (fbm(tile, x, y, 1800) - 0.5) * 6.0).sin()
        + (y as f32 * 0.9 + (fbm(tile, x, y, 1807) - 0.5) * 6.0).sin())
        * 0.25
        + 0.5;
    let mut c = ramp3(curl, shadow, base, light);
    if curl < 0.22 {
        c = mix(c, shadow, 0.6); // dobra profunda entre mechas
    }
    let fine = 0.96 + rand(tile, x, y, 1814) * 0.08;
    [c[0] * fine, c[1] * fine, c[2] * fine]
}

/// Rachadura de quebra (overlay transparente): galhos jagged a partir
/// do centro, mais densos/longos a cada estágio. O coordenador compõe
/// por cima da face do bloco sendo quebrado.
fn crack_pixel(stage: i32, x: i32, y: i32) -> [u8; 4] {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let (cx, cy) = (16.0, 16.0);
    let branches = 3 + stage * 2;
    let mut min_dist = f32::MAX;
    let seg_dist = |ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
        let (vx, vy) = (bx - ax, by - ay);
        let t = (((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
        let (dx, dy) = (px - (ax + vx * t), py - (ay + vy * t));
        (dx * dx + dy * dy).sqrt()
    };
    for i in 0..branches {
        // Ângulo dourado + jitter determinístico por estágio/galho.
        let ang = i as f32 * 2.399_963 + stage as f32 * 0.7
            + (rand(TILE_CRACK_0, i, stage, 1900) - 0.5) * 0.8;
        let len = 6.0 + stage as f32 * 3.2 + rand(TILE_CRACK_0, i, stage, 1901) * 4.0;
        // Dois segmentos com cotovelo, para a rachadura não ser reta.
        let mid_ang = ang + (rand(TILE_CRACK_0, i, stage, 1902) - 0.5) * 0.9;
        let (mx, my) = (cx + mid_ang.cos() * len * 0.55, cy + mid_ang.sin() * len * 0.55);
        let (ex, ey) = (cx + ang.cos() * len, cy + ang.sin() * len);
        min_dist = min_dist.min(seg_dist(cx, cy, mx, my)).min(seg_dist(mx, my, ex, ey));
        // Ramificação lateral nos estágios finais.
        if stage >= 2 {
            let bang = ang + 0.8;
            let (bx, by) = (mx + bang.cos() * len * 0.4, my + bang.sin() * len * 0.4);
            min_dist = min_dist.min(seg_dist(mx, my, bx, by));
        }
    }
    if min_dist < 0.75 {
        [26, 20, 16, 215]
    } else if min_dist < 1.2 {
        [40, 32, 26, 95]
    } else {
        [0, 0, 0, 0]
    }
}

/// Legado 16×16 em 32×32: amostra 2×, dessatura, limita o croma
/// (mata neon) e põe grão fino para não parecer bloco ampliado.
fn naturalize_legacy(tile: u16, seed: u16, x: i32, y: i32) -> [u8; 4] {
    let px = pixel_legado16(tile, x / 2, y / 2);
    if px[3] == 0 {
        return px;
    }
    let mut c = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
    let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    for ch in c.iter_mut() {
        *ch = *ch + (luma - *ch) * 0.16; // dessaturação leve
    }
    let (max, min) = (
        c.iter().cloned().fold(f32::MIN, f32::max),
        c.iter().cloned().fold(f32::MAX, f32::min),
    );
    if max - min > 0.58 {
        // Teto de croma: puxa o canal extremo para dentro.
        let scale = 0.58 / (max - min);
        for ch in c.iter_mut() {
            *ch = luma + (*ch - luma) * scale;
        }
    }
    let fine = 0.95 + vnoise(seed, x, y, 16, 16, 2000) * 0.10;
    rgba([c[0] * fine, c[1] * fine, c[2] * fine], px[3])
}


/// Distância de um ponto ao segmento (ax,ay)-(bx,by), em pixels do
/// desenho 32×32. É a régua dos sprites de planta: galho/lâmina é um
/// segmento com raio, então a silhueta tem espessura de verdade
/// (>= 2px) em vez de linha de 1px que o mipmap apaga em xadrez.
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy) = (bx - ax, by - ay);
    let t = (((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    let (dx, dy) = (px - (ax + vx * t), py - (ay + vy * t));
    (dx * dx + dy * dy).sqrt()
}

/// Arbusto seco 32×32: tronco curto e galhos ramificados com raio,
/// base escura e pontas claras e secas. Antes era o desenho legado
/// 16×16 de linhas diagonais de 1px: no mipmap o alpha médio caía
/// abaixo do discard em padrão quadriculado (foto de 2026-12-12).
fn dead_bush_pixel(tile: u16, x: i32, y: i32) -> [u8; 4] {
    // (ax, ay, bx, by, raio) — tronco, galhos mestres e raminhos.
    // Tronco curto e copa larga e baixa: arbusto, nao arvorezinha.
    const BRANCHES: [(f32, f32, f32, f32, f32); 13] = [
        (16.0, 31.5, 16.0, 24.0, 1.8),
        (16.0, 27.0, 6.0, 13.0, 1.3),
        (16.0, 26.5, 26.0, 12.0, 1.3),
        (16.0, 24.5, 11.0, 7.0, 1.15),
        (16.0, 24.5, 21.0, 6.0, 1.15),
        (6.0, 13.0, 2.0, 6.0, 0.85),
        (6.0, 13.0, 10.0, 5.0, 0.8),
        (26.0, 12.0, 30.0, 5.0, 0.85),
        (26.0, 12.0, 22.0, 4.0, 0.8),
        (11.0, 15.0, 4.0, 17.5, 0.8),
        (21.0, 14.0, 28.0, 16.5, 0.8),
        (16.0, 28.5, 8.0, 21.0, 1.0),
        (16.0, 28.5, 24.0, 20.0, 1.0),
    ];
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let mut edge = f32::MAX;
    for (ax, ay, bx, by, r) in BRANCHES {
        edge = edge.min(seg_dist(px, py, ax, ay, bx, by) - r);
    }
    if edge > 0.0 {
        return [0, 0, 0, 0];
    }
    // Volume cilíndrico: centro do galho claro, borda escura; a cor
    // seca clareia subindo (ponta pegando sol do deserto).
    let core = (-edge / 1.4).clamp(0.0, 1.0);
    let up = 1.0 - y as f32 / 31.0;
    let mut c = mix(rgb(0x4a, 0x34, 0x1e), rgb(0x8a, 0x6a, 0x42), up * 0.75);
    c = mix(c, rgb(0xb0, 0x90, 0x5e), core * 0.45);
    let fine = 0.92 + rand(tile, x, y, 8100) * 0.16;
    rgba([c[0] * fine, c[1] * fine, c[2] * fine], 255)
}

/// Lâminas de grama/trigo/cultura: curva que inclina na ponta, larga
/// na base e fina no topo. `count` lâminas desencontradas, as de trás
/// mais escuras (profundidade sem geometria extra).
#[allow(clippy::too_many_arguments)]
fn blades_pixel(
    tile: u16,
    x: i32,
    y: i32,
    count: i32,
    top_min: i32,
    top_span: i32,
    dark: [f32; 3],
    base: [f32; 3],
    light: [f32; 3],
    salt: u64,
) -> [u8; 4] {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    for blade in 0..count {
        let bx = 2.5 + blade as f32 * (27.0 / (count - 1).max(1) as f32)
            + (rand(tile, blade, 0, salt) - 0.5) * 2.4;
        let top = top_min as f32 + rand(tile, blade, 1, salt + 1) * top_span as f32;
        if py < top {
            continue;
        }
        // t: 0 na ponta, 1 na base.
        let t = ((py - top) / (31.5 - top)).clamp(0.0, 1.0);
        let bend = (rand(tile, blade, 2, salt + 2) - 0.5) * 10.0;
        let cx = bx + bend * (1.0 - t) * (1.0 - t);
        let half = 0.5 + 1.05 * t;
        if (px - cx).abs() <= half {
            // Costela central clara, borda escura; ponta clara, base
            // na sombra do tufo. Lâmina de trás (índice baixo) escura.
            let rib = 1.0 - ((px - cx).abs() / half).clamp(0.0, 1.0);
            let depth = 0.78 + 0.30 * (blade as f32 / count as f32);
            let mut c = mix(light, dark, t * 0.85);
            c = mix(c, base, rib * 0.35);
            // Uma lâmina em cada tufo seca/amarela, como capim real.
            if blade == count / 2 {
                c = mix(c, rgb(0xa8, 0xa0, 0x58), 0.35);
            }
            let fine = (0.94 + rand(tile, x, y, salt + 3) * 0.12) * depth;
            return rgba([c[0] * fine, c[1] * fine, c[2] * fine], 255);
        }
    }
    [0, 0, 0, 0]
}

/// Desenho 32×32 de um tile. `seed` é a semente do ruído: igual ao
/// tile na variante 0, deslocada nas variantes 1..=3 (mesma paleta e
/// estrutura, desenho diferente).

/// Fallback procedural das cavernas especiais (a textura Java local
/// do David sobrescreve no texpack). Desenho próprio, sem asset.
/// Fallback procedural dos blocos do bastião (sem pacote do jogador):
/// pedra negra escura, tijolos polidos com junta, variante lascada,
/// entalhe central, basalto em colunas, veio dourado e lanterna de
/// alma azul-turquesa. Desenho próprio, nenhum asset do clássico.
fn bastion_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.84 + rand(tile, x, y, salt) * 0.32;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    // Junta de tijolo: fiadas de 8px com deslocamento alternado.
    let brick_joint = y % 8 == 0 || (x + if (y / 8) % 2 == 0 { 0 } else { 8 }) % 16 == 0;
    match t {
        TILE_BLACKSTONE => {
            let blotch = rand(tile, x / 4, y / 4, 6201);
            let base = if blotch > 0.6 { [0.16, 0.15, 0.18] } else { [0.12, 0.11, 0.14] };
            grain(base, 6202)
        }
        TILE_POLISHED_BLACKSTONE => {
            // Placa lisa com moldura fina e leve brilho diagonal.
            if x == 0 || y == 0 || x == 31 || y == 31 {
                grain([0.10, 0.10, 0.12], 6203)
            } else if (x - y).abs() < 2 {
                grain([0.24, 0.23, 0.27], 6204)
            } else {
                grain([0.19, 0.18, 0.22], 6205)
            }
        }
        TILE_POLISHED_BLACKSTONE_BRICKS | TILE_CRACKED_POLISHED_BLACKSTONE_BRICKS => {
            if brick_joint {
                return grain([0.08, 0.08, 0.10], 6206);
            }
            // Lasca: rachaduras finas atravessando alguns tijolos.
            if t == TILE_CRACKED_POLISHED_BLACKSTONE_BRICKS
                && ((x * 3 + y * 7) % 23 == 0 || (x + y * 5) % 29 == 0)
            {
                return grain([0.05, 0.05, 0.06], 6207);
            }
            let tone = rand(tile, (x + if (y / 8) % 2 == 0 { 0 } else { 8 }) / 16, y / 8, 6208);
            let base = if tone > 0.5 { [0.21, 0.20, 0.24] } else { [0.17, 0.16, 0.20] };
            grain(base, 6209)
        }
        TILE_CHISELED_POLISHED_BLACKSTONE => {
            // Entalhe: moldura + losango central (focinho estilizado).
            let frame = x < 2 || y < 2 || x > 29 || y > 29;
            let diamond = (x - 15).abs() + (y - 15).abs();
            if frame {
                grain([0.10, 0.10, 0.12], 6210)
            } else if diamond == 7 || diamond == 3 {
                grain([0.30, 0.29, 0.34], 6211)
            } else if diamond < 3 {
                grain([0.08, 0.08, 0.10], 6212)
            } else {
                grain([0.18, 0.17, 0.21], 6213)
            }
        }
        TILE_BASALT_SIDE => {
            // Colunas verticais ásperas, mais escuras que o basalto liso.
            let col = 0.78 + rand(tile, x / 4, 0, 6214) * 0.44;
            let seam = x % 4 == 0;
            let f = col * if seam { 0.58 } else { 1.0 };
            let streak = if rand(tile, x, y / 6, 6215) > 0.9 { 1.18 } else { 1.0 };
            rgba([0.20 * f * streak, 0.19 * f * streak, 0.23 * f * streak], 255)
        }
        TILE_BASALT_TOP => grain([0.23, 0.22, 0.26], 6216),
        TILE_GILDED_BLACKSTONE => {
            // Pedra negra com veios/pepitas de ouro incrustadas.
            let vein = rand(tile, x / 3, y / 3, 6217) > 0.78
                || (x * 5 + y * 3) % 31 == 0;
            if vein {
                grain([0.85, 0.66, 0.20], 6218)
            } else {
                grain([0.13, 0.12, 0.15], 6219)
            }
        }
        TILE_SOUL_LANTERN => {
            // Gaiola escura com chama azul-turquesa no centro.
            let cage = x < 3 || x > 28 || y < 3 || y > 28 || x == 15 || x == 16;
            let (dx, dy) = (x - 15, y - 16);
            if cage {
                grain([0.16, 0.18, 0.20], 6220)
            } else if dx * dx + dy * dy < 42 {
                grain([0.45, 0.95, 0.92], 6221)
            } else if dx * dx + dy * dy < 110 {
                grain([0.16, 0.62, 0.66], 6222)
            } else {
                [10, 26, 30, 255]
            }
        }
        _ => grain([0.15, 0.14, 0.17], 6223),
    }
}

fn cavern_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    match t {
        TILE_SMOOTH_BASALT_SIDE => {
            // Colunas verticais lisas de basalto.
            let col = 0.82 + rand(tile, x / 5, 0, 6101) * 0.36;
            let seam = x % 5 == 0;
            let f = col * if seam { 0.62 } else { 1.0 };
            rgba([0.30 * f, 0.29 * f, 0.33 * f], 255)
        }
        TILE_SMOOTH_BASALT_TOP => grain([0.34, 0.33, 0.37], 6102),
        TILE_CALCITE => {
            let vein = (x + y * 2) % 11 == 0 || rand(tile, x, y, 6103) > 0.96;
            if vein { grain([0.78, 0.75, 0.70], 6104) } else { grain([0.90, 0.88, 0.84], 6105) }
        }
        TILE_AMETHYST_BLOCK | TILE_BUDDING_AMETHYST => {
            let cell = rand(tile, x / 4, y / 4, 6106);
            let sparkle = rand(tile, x, y, 6107) > 0.90;
            let base = if t == TILE_BUDDING_AMETHYST && cell > 0.62 {
                [0.62, 0.44, 0.85]
            } else if cell > 0.5 {
                [0.52, 0.36, 0.78]
            } else {
                [0.42, 0.28, 0.66]
            };
            if sparkle { grain([0.82, 0.68, 1.0], 6108) } else { grain(base, 6109) }
        }
        TILE_TINTED_GLASS => {
            if x == 0 || y == 0 || x == 31 || y == 31 {
                [38, 30, 48, 255]
            } else if (x - y).abs() < 3 {
                [70, 56, 92, 120]
            } else {
                [30, 24, 42, 150]
            }
        }
        TILE_DRIPSTONE_BLOCK => {
            let band = (y / 4) % 2 == 0;
            grain(if band { [0.55, 0.44, 0.36] } else { [0.48, 0.38, 0.31] }, 6110)
        }
        t if (TILE_POINTED_FIRST..TILE_POINTED_FIRST + 8).contains(&t) => {
            // Faixas horizontais do calcário do gotejamento.
            let band = ((y + (t as i32 % 4) * 3) / 5) % 2 == 0;
            grain(if band { [0.58, 0.47, 0.38] } else { [0.50, 0.40, 0.33] }, 6111)
        }
        TILE_MOSS_BLOCK | TILE_MOSS_CARPET => {
            let patch = fbm(tile, x, y, 6112);
            let base = if patch > 0.55 { [0.30, 0.52, 0.18] } else { [0.22, 0.42, 0.14] };
            if rand(tile, x, y, 6113) > 0.93 { grain([0.45, 0.68, 0.25], 6114) }
            else { grain(base, 6115) }
        }
        TILE_ROOTED_DIRT => {
            if rand(tile, x / 3, y, 6116) > 0.82 && x % 3 == 1 {
                grain([0.62, 0.52, 0.38], 6117)
            } else {
                rgba(dirt_color(tile, x, y), 255)
            }
        }
        TILE_HANGING_ROOTS => {
            let strand = x % 4 == 1 || (x % 7 == 3 && y < 22);
            if strand && rand(tile, x, y, 6118) > 0.12 {
                grain([0.45, 0.38, 0.26], 6119)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_AZALEA_TOP | TILE_FLOWERING_AZALEA_TOP => {
            let flower = t == TILE_FLOWERING_AZALEA_TOP && rand(tile, x / 3, y / 3, 6120) > 0.72;
            if flower { grain([0.85, 0.45, 0.65], 6121) }
            else { leaves_pixel(tile, x, y, rgb(0x2c, 0x4a, 0x22), rgb(0x3f, 0x66, 0x30), rgb(0x54, 0x82, 0x3e), 0.5) }
        }
        TILE_AZALEA_SIDE | TILE_FLOWERING_AZALEA_SIDE => {
            if y > 24 {
                // Caule fino na base do arbusto.
                if (13..=18).contains(&x) { grain([0.40, 0.30, 0.18], 6122) } else { [0, 0, 0, 0] }
            } else {
                let flower = t == TILE_FLOWERING_AZALEA_SIDE && rand(tile, x / 3, y / 3, 6123) > 0.75;
                if flower { grain([0.85, 0.45, 0.65], 6124) }
                else { leaves_pixel(tile, x, y, rgb(0x2c, 0x4a, 0x22), rgb(0x3f, 0x66, 0x30), rgb(0x54, 0x82, 0x3e), 0.5) }
            }
        }
        TILE_AZALEA_LEAVES | TILE_FLOWERING_AZALEA_LEAVES => {
            let flower = t == TILE_FLOWERING_AZALEA_LEAVES && rand(tile, x / 3, y / 3, 6125) > 0.70;
            if flower { grain([0.88, 0.50, 0.70], 6126) }
            else { leaves_pixel(tile, x, y, rgb(0x2c, 0x4a, 0x22), rgb(0x3f, 0x66, 0x30), rgb(0x54, 0x82, 0x3e), 0.45) }
        }
        TILE_SPORE_BLOSSOM => {
            let (dx, dy) = (x - 15, y - 13);
            let petal = dx * dx + dy * dy < 130 && (dx + dy) % 5 != 0;
            if petal {
                if dx * dx + dy * dy < 30 { grain([0.95, 0.80, 0.35], 6127) }
                else { grain([0.80, 0.45, 0.62], 6128) }
            } else if (14..=17).contains(&x) && y < 8 {
                grain([0.35, 0.55, 0.25], 6129)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_SPORE_BLOSSOM_BASE => grain([0.40, 0.58, 0.28], 6130),
        TILE_BIG_DRIPLEAF_TOP | TILE_SMALL_DRIPLEAF_TOP => {
            let vein = x == 15 || (x - 15).abs() == (y / 3);
            if vein { grain([0.45, 0.72, 0.30], 6131) }
            else { grain([0.28, 0.55, 0.20], 6132) }
        }
        TILE_BIG_DRIPLEAF_SIDE | TILE_SMALL_DRIPLEAF_SIDE => {
            if y < 6 { grain([0.28, 0.55, 0.20], 6133) }
            else if (14..=17).contains(&x) { grain([0.35, 0.60, 0.24], 6134) }
            else { [0, 0, 0, 0] }
        }
        TILE_BIG_DRIPLEAF_STEM | TILE_SMALL_DRIPLEAF_STEM_TOP
        | TILE_SMALL_DRIPLEAF_STEM_BOTTOM => {
            if (11..=20).contains(&x) { grain([0.38, 0.62, 0.26], 6135) }
            else { [0, 0, 0, 0] }
        }
        t if (TILE_AMETHYST_BUD_FIRST..TILE_AMETHYST_BUD_FIRST + 4).contains(&t) => {
            // Cristal apontando para cima, maior a cada estágio.
            let stage = (t - TILE_AMETHYST_BUD_FIRST) as i32;
            let height = 10 + stage * 6;
            let half = 3 + stage * 2 - (31 - y) / 6;
            if y > 31 - height && (x - 15).abs() <= half.max(1) {
                if x < 15 { grain([0.66, 0.48, 0.95], 6136) }
                else { grain([0.50, 0.34, 0.80], 6137) }
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_AMETHYST_SHARD => {
            let shard = (x - 10).abs() + (y - 8).abs() < 9 && x + y > 12;
            if shard { grain([0.72, 0.55, 1.0], 6138) } else { [0, 0, 0, 0] }
        }
        TILE_SPYGLASS => {
            // Luneta diagonal: tubo de cobre e lente de ametista.
            let tube = (x - y).abs() <= 3 && (6..=26).contains(&x);
            if tube {
                if x > 21 { grain([0.62, 0.44, 0.90], 6139) }
                else { grain([0.72, 0.45, 0.28], 6140) }
            } else {
                [0, 0, 0, 0]
            }
        }
        _ => grain([0.5, 0.5, 0.5], 6141),
    }
}


/// Fallback procedural do monumento oceânico (a textura Java local
/// do David sobrescreve no texpack). Desenho próprio, sem asset.
fn monument_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    match t {
        TILE_PRISMARINE => {
            // Placas irregulares verde-azuladas com veios claros.
            let cell = rand(tile, x / 6, y / 6, 6201);
            let base = if cell > 0.66 { [0.42, 0.70, 0.64] }
                else if cell > 0.33 { [0.36, 0.62, 0.58] }
                else { [0.30, 0.54, 0.52] };
            if (x + y * 3) % 13 == 0 { grain([0.62, 0.86, 0.80], 6202) }
            else { grain(base, 6203) }
        }
        TILE_PRISMARINE_BRICKS => {
            // Tijolos grandes com argamassa escura desencontrada.
            let row = y / 8;
            let mortar = y % 8 == 0 || (x + row * 8) % 16 == 0;
            if mortar { grain([0.22, 0.42, 0.40], 6204) }
            else { grain([0.34, 0.62, 0.56], 6205) }
        }
        TILE_DARK_PRISMARINE => {
            let cell = rand(tile, x / 5, y / 5, 6206);
            let base = if cell > 0.5 { [0.24, 0.48, 0.44] } else { [0.18, 0.40, 0.38] };
            if (x * 2 + y) % 11 == 0 { grain([0.36, 0.62, 0.56], 6207) }
            else { grain(base, 6208) }
        }
        TILE_SEA_LANTERN => {
            // Grade escura sobre núcleo luminoso ciano.
            let frame = x < 3 || y < 3 || x > 28 || y > 28 || x == 15 || x == 16 || y == 15 || y == 16;
            if frame { grain([0.30, 0.52, 0.50], 6209) }
            else if rand(tile, x, y, 6210) > 0.85 { grain([0.92, 1.0, 0.98], 6211) }
            else { grain([0.72, 0.92, 0.90], 6212) }
        }
        TILE_SPONGE | TILE_WET_SPONGE => {
            let wet = t == TILE_WET_SPONGE;
            let pore = rand(tile, x / 3, y / 3, 6213) > 0.72;
            let base = if wet { [0.62, 0.60, 0.30] } else { [0.84, 0.80, 0.38] };
            if pore { grain([base[0] * 0.62, base[1] * 0.62, base[2] * 0.7], 6214) }
            else { grain(base, 6215) }
        }
        TILE_PRISMARINE_SHARD => {
            let shard = (x - 9).abs() + (y - 9).abs() < 10 && x + y > 10;
            if shard { grain([0.46, 0.76, 0.68], 6216) } else { [0, 0, 0, 0] }
        }
        TILE_PRISMARINE_CRYSTALS => {
            let crystal = ((x - 10).abs() < 3 && (8..=26).contains(&y))
                || ((x - 20).abs() < 2 && (12..=28).contains(&y))
                || ((x - 15).abs() < 2 && (4..=20).contains(&y));
            if crystal { grain([0.66, 0.92, 0.88], 6217) } else { [0, 0, 0, 0] }
        }
        TILE_GUARDIAN_BODY => {
            // Couro espinhoso verde-acinzentado do guardião.
            let cell = rand(tile, x / 4, y / 4, 6218);
            let base = if cell > 0.55 { [0.42, 0.56, 0.48] } else { [0.34, 0.48, 0.42] };
            if rand(tile, x, y, 6219) > 0.94 { grain([0.78, 0.72, 0.52], 6220) }
            else { grain(base, 6221) }
        }
        TILE_GUARDIAN_EYE => {
            // Olho único central (frente do guardião).
            let (dx, dy) = (x - 15, y - 15);
            let d2 = dx * dx + dy * dy;
            if d2 < 18 { grain([0.10, 0.08, 0.10], 6222) }
            else if d2 < 72 { grain([0.88, 0.52, 0.18], 6223) }
            else if d2 < 120 { grain([0.92, 0.90, 0.82], 6224) }
            else { grain([0.38, 0.52, 0.46], 6225) }
        }
        _ => grain([0.5, 0.5, 0.5], 6226),
    }
}

/// Fallback procedural das estruturas menores (a textura Java local
/// do David sobrescreve no texpack). Desenho próprio, sem asset.
fn minor_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    match t {
        TILE_IRON_BARS => {
            // Barras verticais de ferro com travessa no meio; vão
            // transparente entre elas (jaula do posto).
            let bar = x % 8 < 3 || (14..=17).contains(&y);
            if bar { grain([0.62, 0.64, 0.68], 6301) } else { [0, 0, 0, 0] }
        }
        TILE_CRYING_OBSIDIAN => {
            // Obsidiana roxa escura com veios roxos "chorando".
            let vein = (x * 2 + y) % 9 == 0 || rand(tile, x / 4, y / 2, 6302) > 0.82;
            if vein { grain([0.42, 0.20, 0.72], 6303) }
            else { grain([0.13, 0.08, 0.24], 6304) }
        }
        TILE_MOSSY_STONE_BRICKS | TILE_CHISELED_STONE_BRICKS => {
            let row = y / 8;
            let mortar = y % 8 == 0 || (x + row * 8) % 16 == 0;
            if t == TILE_CHISELED_STONE_BRICKS {
                // Moldura entalhada com losango central.
                let frame = x < 3 || y < 3 || x > 28 || y > 28;
                let diamond = (x - 15).abs() + (y - 15).abs() == 7;
                if frame || diamond { grain([0.38, 0.38, 0.40], 6305) }
                else { grain([0.52, 0.52, 0.54], 6306) }
            } else if mortar {
                grain([0.30, 0.36, 0.28], 6307)
            } else if rand(tile, x / 5, y / 5, 6308) > 0.55 {
                grain([0.36, 0.52, 0.30], 6309) // mancha de musgo
            } else {
                grain([0.50, 0.52, 0.48], 6310)
            }
        }
        TILE_DARK_OAK_PLANKS => {
            if y % 8 == 7 { grain([0.18, 0.12, 0.06], 6311) }
            else { grain([0.32, 0.22, 0.12], 6312) }
        }
        TILE_OMINOUS_BANNER => {
            // Estandarte claro com rosto cinza estampado (desenho
            // próprio): olhos e boca sobre fundo de lã.
            let eye = ((8..=11).contains(&x) || (20..=23).contains(&x)) && (10..=13).contains(&y);
            let mouth = (12..=19).contains(&x) && (20..=23).contains(&y);
            let border = x < 2 || x > 29 || y > 29;
            if eye || mouth { grain([0.30, 0.30, 0.34], 6313) }
            else if border { grain([0.55, 0.52, 0.46], 6314) }
            else { grain([0.82, 0.79, 0.72], 6315) }
        }
        TILE_CROSSBOW => {
            // Besta diagonal: coronha de madeira e arco de ferro.
            let stock = (x - y).abs() <= 3 && (5..=27).contains(&x);
            let bow = (x + y - 34).abs() <= 2 && (6..=26).contains(&x);
            if bow { grain([0.55, 0.57, 0.60], 6316) }
            else if stock { grain([0.42, 0.30, 0.18], 6317) }
            else { [0, 0, 0, 0] }
        }
        TILE_HEART_OF_THE_SEA => {
            // Gema azul do mar com brilho central.
            let d = ((x - 15) as f32).hypot((y - 15) as f32);
            if d < 4.0 { grain([0.65, 0.92, 1.0], 6318) }
            else if d < 9.0 { grain([0.20, 0.55, 0.90], 6319) }
            else if d < 12.0 { grain([0.12, 0.36, 0.70], 6320) }
            else { [0, 0, 0, 0] }
        }
        TILE_PILLAGER_BODY => {
            // Túnica cinza-esverdeada com cinto marrom.
            if (18..=21).contains(&y) { grain([0.36, 0.24, 0.14], 6321) }
            else { grain([0.42, 0.46, 0.40], 6322) }
        }
        TILE_PILLAGER_FACE => {
            // Rosto cinzento, sobrancelha pesada e nariz grande.
            let brow = (9..=11).contains(&y) && (5..=26).contains(&x);
            let eye = ((8..=11).contains(&x) || (20..=23).contains(&x)) && (13..=15).contains(&y);
            let nose = (14..=17).contains(&x) && (14..=24).contains(&y);
            if eye { grain([0.10, 0.10, 0.12], 6323) }
            else if brow { grain([0.22, 0.22, 0.24], 6324) }
            else if nose { grain([0.58, 0.60, 0.56], 6325) }
            else { grain([0.66, 0.68, 0.64], 6326) }
        }
        TILE_CAT_BODY => grain([0.10, 0.10, 0.12], 6327),
        TILE_CAT_FACE => {
            // Gato preto: olhos verdes e focinho.
            let eye = ((8..=11).contains(&x) || (20..=23).contains(&x)) && (13..=17).contains(&y);
            let muzzle = (13..=18).contains(&x) && (21..=25).contains(&y);
            if eye { grain([0.30, 0.85, 0.40], 6328) }
            else if muzzle { grain([0.22, 0.20, 0.24], 6329) }
            else { grain([0.10, 0.10, 0.12], 6330) }
        }
        _ => grain([0.5, 0.5, 0.5], 6331),
    }
}

/// Fallback procedural da mansão da floresta (a textura Java local
/// do David sobrescreve no texpack). Desenho próprio, sem asset.
/// As folhas de entidade são pintadas em `mob_model::procedural_sheet`.
fn mansion_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    match t {
        TILE_DARK_OAK_PLANKS_MANSION => {
            // Tábuas horizontais escuras com junta desencontrada.
            let row = y / 8;
            let joint = y % 8 == 0 || (x + row * 11) % 32 == 0;
            if joint { grain([0.16, 0.10, 0.05], 6301) }
            else if (x + y * 2) % 17 == 0 { grain([0.38, 0.26, 0.14], 6302) }
            else { grain([0.29, 0.19, 0.10], 6303) }
        }
        TILE_TOTEM => {
            // Totem dourado de olhos verdes (desenho próprio).
            let (dx, dy) = (x - 15, y - 13);
            let head = dx.abs() <= 6 && (-7..=7).contains(&dy);
            let body = (x - 15).abs() <= 4 && (20..=29).contains(&y);
            let arms = (8..=23).contains(&x) && (16..=19).contains(&y);
            if head || body || arms {
                let eye = dy == -2 && dx.abs() == 3;
                if eye { grain([0.20, 0.75, 0.35], 6304) }
                else if dy == 4 && dx.abs() <= 2 { grain([0.45, 0.30, 0.10], 6305) }
                else { grain([0.85, 0.68, 0.25], 6306) }
            } else { [0, 0, 0, 0] }
        }
        TILE_EVOKER_FANGS => {
            // Presa branca afunilando para cima sobre base escura.
            let half = (28 - y).max(0) / 4;
            if y >= 24 { grain([0.35, 0.32, 0.34], 6307) }
            else if (x - 15).abs() <= half { grain([0.92, 0.90, 0.84], 6308) }
            else { [0, 0, 0, 0] }
        }
        _ => grain([0.5, 0.5, 0.5], 6309),
    }
}

/// Fallback procedural das estruturas restantes (a textura Java
/// local do David sobrescreve no texpack). Desenho próprio, sem asset.
fn restantes_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    let sand = [0.85, 0.76, 0.55];
    match t {
        TILE_CHISELED_SANDSTONE => {
            // Moldura entalhada com rosto/losango central (templo).
            let frame = x < 3 || y < 3 || x > 28 || y > 28;
            let diamond = (x - 15).abs() + (y - 15).abs() == 7;
            let eye = ((10..=12).contains(&x) || (19..=21).contains(&x)) && (12..=14).contains(&y);
            if eye { grain([0.45, 0.36, 0.22], 6401) }
            else if frame || diamond { grain([0.72, 0.62, 0.42], 6402) }
            else { grain(sand, 6403) }
        }
        TILE_CUT_SANDSTONE => {
            // Arenito cortado: sulco horizontal e junta vertical.
            if y == 15 || y == 16 || x == 15 { grain([0.70, 0.60, 0.40], 6404) }
            else { grain(sand, 6405) }
        }
        TILE_SMOOTH_SANDSTONE => grain([0.88, 0.79, 0.58], 6406),
        TILE_PACKED_ICE => {
            // Gelo compactado: azul denso com veios brancos.
            let vein = (x * 2 + y) % 11 == 0 || rand(tile, x / 4, y / 4, 6407) > 0.85;
            if vein { grain([0.82, 0.92, 1.0], 6408) }
            else { grain([0.55, 0.72, 0.92], 6409) }
        }
        TILE_RED_CARPET => {
            // Tapete vermelho com borda mais escura.
            let border = x < 3 || y < 3 || x > 28 || y > 28;
            if border { grain([0.45, 0.08, 0.08], 6410) }
            else { grain([0.68, 0.14, 0.12], 6411) }
        }
        TILE_BONE_BLOCK => {
            // Bloco de ossos: marfim com juntas verticais (fóssil).
            if x % 10 == 0 || y == 0 || y == 31 { grain([0.72, 0.68, 0.56], 6412) }
            else { grain([0.90, 0.86, 0.72], 6413) }
        }
        TILE_CRACKED_STONE_BRICKS => {
            let row = y / 8;
            let mortar = y % 8 == 0 || (x + row * 8) % 16 == 0;
            let crack = (x - y).abs() <= 1 || (x + y - 30).abs() <= 1;
            if crack { grain([0.22, 0.22, 0.24], 6414) }
            else if mortar { grain([0.34, 0.34, 0.36], 6415) }
            else { grain([0.52, 0.52, 0.54], 6416) }
        }
        TILE_ORANGE_TERRACOTTA => grain([0.72, 0.42, 0.22], 6417),
        TILE_BLUE_TERRACOTTA => grain([0.30, 0.34, 0.52], 6418),
        TILE_TREASURE_MAP => {
            // Pergaminho com rota pontilhada e X vermelho (desenho
            // próprio; sem sistema de mapa ainda, é o item do baú).
            let paper = (4..=27).contains(&x) && (4..=27).contains(&y);
            let cross = ((x - 21).abs() == (y - 10).abs()) && (18..=24).contains(&x) && (7..=13).contains(&y);
            let route = (x + y) % 6 < 2 && (8..=20).contains(&x) && (12..=24).contains(&y);
            if cross { grain([0.80, 0.12, 0.10], 6419) }
            else if route { grain([0.45, 0.32, 0.18], 6420) }
            else if paper { grain([0.88, 0.80, 0.60], 6421) }
            else { [0, 0, 0, 0] }
        }
        TILE_NAUTILUS_SHELL => {
            // Concha espiral clara com faixas marrons.
            let d = ((x - 15) as f32).hypot((y - 15) as f32);
            if d > 12.0 { [0, 0, 0, 0] }
            else if (d as i32) % 4 == 0 { grain([0.55, 0.38, 0.24], 6422) }
            else { grain([0.92, 0.86, 0.74], 6423) }
        }
        TILE_DROWNED_BODY => {
            // Roupa encharcada verde-azulada com cinto escuro.
            if (18..=21).contains(&y) { grain([0.16, 0.24, 0.22], 6424) }
            else { grain([0.24, 0.42, 0.40], 6425) }
        }
        TILE_DROWNED_FACE => {
            let eye = ((8..=11).contains(&x) || (20..=23).contains(&x)) && (13..=15).contains(&y);
            let mouth = (12..=19).contains(&x) && (22..=24).contains(&y);
            if eye { grain([0.75, 0.95, 0.90], 6426) }
            else if mouth { grain([0.14, 0.24, 0.22], 6427) }
            else { grain([0.38, 0.58, 0.52], 6428) }
        }
        TILE_ZOMBIE_VILLAGER_BODY => {
            // Túnica de aldeão apodrecida, tom esverdeado.
            if (18..=21).contains(&y) { grain([0.30, 0.26, 0.16], 6429) }
            else { grain([0.42, 0.46, 0.30], 6430) }
        }
        TILE_ZOMBIE_VILLAGER_FACE => {
            let eye = ((8..=11).contains(&x) || (20..=23).contains(&x)) && (13..=15).contains(&y);
            let nose = (14..=17).contains(&x) && (14..=24).contains(&y);
            if eye { grain([0.55, 0.10, 0.10], 6431) }
            else if nose { grain([0.48, 0.58, 0.38], 6432) }
            else { grain([0.55, 0.66, 0.44], 6433) }
        }
        _ => grain([0.5, 0.5, 0.5], 6434),
    }
}

/// Fallback procedural dos mobs novos e do jardim palido (desenho
/// proprio, sem asset; o pacote local do jogador sobrescreve).
fn new_mobs_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    match t {
        TILE_PALE_OAK_LOG_SIDE => {
            // Casca pálida acinzentada com sulcos verticais.
            if x % 8 == 0 { grain([0.42, 0.40, 0.38], 6401) }
            else { grain([0.72, 0.69, 0.64], 6402) }
        }
        TILE_PALE_OAK_LOG_TOP => {
            let d = ((x - 15) as f32).hypot((y - 15) as f32);
            if (d as i32) % 4 == 0 { grain([0.55, 0.50, 0.42], 6403) }
            else { grain([0.78, 0.73, 0.62], 6404) }
        }
        TILE_PALE_OAK_LEAVES => {
            // Folha dessaturada com furos, como as demais copas.
            if rand(tile, x, y, 6405) < 0.14 { [0, 0, 0, 0] }
            else if (x + y) % 5 == 0 { grain([0.45, 0.52, 0.44], 6406) }
            else { grain([0.58, 0.64, 0.55], 6407) }
        }
        TILE_PALE_OAK_PLANKS => {
            let row = y / 8;
            if y % 8 == 0 || (x + row * 11) % 32 == 0 { grain([0.52, 0.48, 0.42], 6408) }
            else { grain([0.76, 0.71, 0.62], 6409) }
        }
        TILE_PALE_MOSS => {
            if (x * 7 + y * 13) % 11 == 0 { grain([0.40, 0.48, 0.38], 6410) }
            else { grain([0.55, 0.62, 0.50], 6411) }
        }
        TILE_CREAKING_HEART => {
            // Coração âmbar pulsante no meio da casca pálida.
            let d = ((x - 15) as f32).hypot((y - 15) as f32);
            if d < 5.0 { grain([0.95, 0.62, 0.18], 6412) }
            else if d < 8.0 { grain([0.62, 0.38, 0.16], 6413) }
            else if x % 8 == 0 { grain([0.42, 0.40, 0.38], 6414) }
            else { grain([0.68, 0.65, 0.60], 6415) }
        }
        TILE_SNIFFER_EGG => {
            // Ovo verde-azulado manchado (sprite de item e bloco).
            let d = ((x - 15) as f32 / 9.0).powi(2) + ((y - 16) as f32 / 12.0).powi(2);
            if d > 1.0 { [0, 0, 0, 0] }
            else if (x * 5 + y * 9) % 13 == 0 { grain([0.20, 0.48, 0.42], 6416) }
            else { grain([0.42, 0.72, 0.62], 6417) }
        }
        TILE_TORCHFLOWER_SEEDS => {
            let seed = ((x - 11) as f32).hypot((y - 18) as f32) < 4.0
                || ((x - 20) as f32).hypot((y - 13) as f32) < 4.0;
            if seed { grain([0.85, 0.45, 0.18], 6418) } else { [0, 0, 0, 0] }
        }
        TILE_TORCHFLOWER => {
            // Flor laranja em caule verde (cultura madura e item).
            let bloom = ((x - 15) as f32).hypot((y - 9) as f32) < 6.0;
            let stem = (14..=17).contains(&x) && y >= 12;
            if bloom && ((x - 15) as f32).hypot((y - 9) as f32) < 2.5 {
                grain([0.98, 0.80, 0.30], 6419)
            } else if bloom { grain([0.92, 0.48, 0.16], 6420) }
            else if stem { grain([0.30, 0.52, 0.26], 6421) }
            else { [0, 0, 0, 0] }
        }
        TILE_PITCHER_POD => {
            let pod = ((x - 15) as f32 / 6.0).powi(2) + ((y - 17) as f32 / 9.0).powi(2) < 1.0;
            if pod { grain([0.35, 0.62, 0.55], 6422) } else { [0, 0, 0, 0] }
        }
        TILE_PITCHER_PLANT => {
            // Jarro azul-esverdeado aberto sobre folhas.
            let jar = (10..=21).contains(&x) && (8..=24).contains(&y)
                && (x - 15).abs() <= 3 + (24 - y) / 3;
            let leaf = y >= 25 && (6..=25).contains(&x);
            if jar && y <= 10 { grain([0.25, 0.45, 0.55], 6423) }
            else if jar { grain([0.40, 0.68, 0.62], 6424) }
            else if leaf { grain([0.32, 0.55, 0.30], 6425) }
            else { [0, 0, 0, 0] }
        }
        TILE_ANCIENT_SPROUT => {
            let stem = (14..=17).contains(&x) && y >= 14;
            let leaf = ((x - 10) as f32).hypot((y - 14) as f32) < 4.0
                || ((x - 21) as f32).hypot((y - 12) as f32) < 4.0;
            if stem || leaf { grain([0.36, 0.60, 0.30], 6426) } else { [0, 0, 0, 0] }
        }
        TILE_CAMEL_BODY => {
            if y >= 26 { grain([0.62, 0.47, 0.30], 6427) }
            else { grain([0.80, 0.65, 0.45], 6428) }
        }
        TILE_CAMEL_FACE => {
            let eye = ((7..=10).contains(&x) || (21..=24).contains(&x)) && (10..=13).contains(&y);
            let muzzle = (11..=20).contains(&x) && y >= 20;
            if eye { grain([0.12, 0.09, 0.06], 6429) }
            else if muzzle { grain([0.68, 0.52, 0.36], 6430) }
            else { grain([0.80, 0.65, 0.45], 6431) }
        }
        TILE_SNIFFER_BODY => {
            // Corpo vermelho com faixa verde nas costas.
            if y < 9 { grain([0.30, 0.55, 0.38], 6432) }
            else if y >= 24 { grain([0.55, 0.30, 0.22], 6433) }
            else { grain([0.72, 0.38, 0.28], 6434) }
        }
        TILE_SNIFFER_FACE => {
            let eye = ((6..=9).contains(&x) || (22..=25).contains(&x)) && (9..=12).contains(&y);
            let nose = (12..=19).contains(&x) && y >= 18;
            if eye { grain([0.10, 0.08, 0.08], 6435) }
            else if nose { grain([0.85, 0.62, 0.30], 6436) }
            else { grain([0.72, 0.38, 0.28], 6437) }
        }
        TILE_BOGGED_BODY => {
            // Osso esverdeado de pântano com musgo.
            if (x * 3 + y * 7) % 9 == 0 { grain([0.38, 0.52, 0.32], 6438) }
            else { grain([0.72, 0.74, 0.66], 6439) }
        }
        TILE_BOGGED_FACE => {
            let eye = ((7..=11).contains(&x) || (20..=24).contains(&x)) && (11..=16).contains(&y);
            let teeth = (12..=19).contains(&x) && (23..=27).contains(&y) && x % 2 == 0;
            if eye { grain([0.08, 0.10, 0.08], 6440) }
            else if teeth { grain([0.85, 0.86, 0.78], 6441) }
            else if (x + y) % 7 == 0 { grain([0.42, 0.55, 0.34], 6442) }
            else { grain([0.74, 0.76, 0.68], 6443) }
        }
        TILE_CREAKING_BODY => {
            // Madeira pálida rachada com veios âmbar.
            if (x * 11 + y * 5) % 17 == 0 { grain([0.85, 0.55, 0.18], 6444) }
            else if x % 9 == 0 { grain([0.40, 0.38, 0.36], 6445) }
            else { grain([0.66, 0.63, 0.58], 6446) }
        }
        TILE_CREAKING_FACE => {
            // Olhos âmbar brilhantes na casca pálida.
            let eye = ((7..=11).contains(&x) || (20..=24).contains(&x)) && (12..=15).contains(&y);
            let mouth = (13..=18).contains(&x) && (23..=25).contains(&y);
            if eye { grain([0.98, 0.66, 0.16], 6447) }
            else if mouth { grain([0.30, 0.27, 0.24], 6448) }
            else { grain([0.66, 0.63, 0.58], 6449) }
        }
        _ => grain([0.5, 0.5, 0.5], 6450),
    }
}

/// Fallback procedural do saque das fortalezas (desenho próprio,
/// sem asset; o pacote local do jogador sobrescreve pelos nomes
/// vanilla): peças de malha com elos entrelaçados e espada de ouro.
fn fortalezas_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    if t == TILE_GOLDEN_SWORD {
        // Lâmina diagonal dourada, guarda e cabo de madeira.
        let blade = (x - y).abs() <= 2 && y <= 21 && x >= 9;
        let guard = (x + y - 44).abs() <= 2 && (18..=29).contains(&x);
        let handle = (x - (50 - y)).abs() <= 1 && y >= 24;
        if blade { return grain([0.98, 0.82, 0.25], 6740); }
        if guard { return grain([0.72, 0.55, 0.18], 6741); }
        if handle { return grain([0.45, 0.32, 0.20], 6742); }
        return [0, 0, 0, 0];
    }
    // Silhueta da peça (capacete/peitoral/calça/botas) preenchida
    // com elos: anéis claros sobre fundo escuro em grade alternada.
    let inside = match t {
        TILE_CHAINMAIL_HELMET => (7..=24).contains(&x) && (5..=20).contains(&y)
            && !(11..=20).contains(&x) || (7..=24).contains(&x) && (5..=13).contains(&y),
        TILE_CHAINMAIL_CHESTPLATE => (8..=23).contains(&x) && (6..=27).contains(&y)
            || (3..=7).contains(&x) && (6..=14).contains(&y)
            || (24..=28).contains(&x) && (6..=14).contains(&y),
        TILE_CHAINMAIL_LEGGINGS => (8..=23).contains(&x) && (5..=12).contains(&y)
            || (8..=14).contains(&x) && (13..=28).contains(&y)
            || (17..=23).contains(&x) && (13..=28).contains(&y),
        _ => (6..=13).contains(&x) && (14..=27).contains(&y)
            || (18..=25).contains(&x) && (14..=27).contains(&y)
            || (5..=14).contains(&x) && (25..=28).contains(&y)
            || (17..=26).contains(&x) && (25..=28).contains(&y),
    };
    if !inside { return [0, 0, 0, 0]; }
    let ring = ((x / 4) + (y / 4)) % 2 == 0 && (x % 4 == 0 || y % 4 == 0);
    if ring { grain([0.78, 0.80, 0.84], 6743) }
    else { grain([0.42, 0.44, 0.48], 6744) }
}

/// Fallback procedural da tartaruga/capacete (desenho próprio,
/// sem asset; o pacote local do jogador sobrescreve pelos nomes
/// vanilla): escama verde em leque, capacete-casquinho, ovo
/// pintado rachando por estágio, alga em lâminas, garrafa da
/// poção do mestre e pele/casco/rosto da tartaruga.
/// Fallback procedural do golfinho (desenho próprio, sem asset;
/// o pacote local do jogador sobrescreve pelo nome vanilla):
/// dorso cinza-azulado liso, barriga clara, rosto com olhos e
/// nadadeira mais escura.
/// Fallback procedural da raposa (desenho próprio, sem asset; o
/// pacote local do jogador sobrescreve pelo nome vanilla):
/// vermelha laranja com barriga/focinho claros e ponta de cauda
/// branca; neve branca-azulada com sombra cinza.
fn raposa_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.88 + rand(tile, x, y, salt) * 0.24;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    let neve = t >= TILE_RAPOSA_NEVE_CORPO;
    let pelo = if neve { [0.90, 0.92, 0.95] } else { [0.85, 0.45, 0.18] };
    let pelo_escuro = if neve { [0.68, 0.72, 0.80] } else { [0.62, 0.30, 0.12] };
    let claro = if neve { [0.97, 0.98, 1.0] } else { [0.95, 0.88, 0.78] };
    let kind = if neve { t - 3 } else { t };
    match kind {
        TILE_RAPOSA_CORPO => {
            // Dorso em cima, barriga clara embaixo, patas escuras.
            if y >= 26 { grain(pelo_escuro, 6950) }
            else if y >= 20 { grain(claro, 6951) }
            else if rand(tile, x / 4, y / 4, 6952) > 0.85 { grain(pelo_escuro, 6953) }
            else { grain(pelo, 6954) }
        }
        TILE_RAPOSA_CAUDA => {
            // Cauda peluda com a ponta clara (faixa de baixo).
            if y >= 22 { grain(claro, 6955) }
            else if (x + y) % 7 == 0 { grain(pelo_escuro, 6956) }
            else { grain(pelo, 6957) }
        }
        _ => {
            // Rosto: orelhas escuras no topo, olhos pretos,
            // focinho claro com nariz escuro no centro.
            let orelha = y <= 5 && ((2..=8).contains(&x) || (23..=29).contains(&x));
            let olho = ((6..=9).contains(&x) || (22..=25).contains(&x)) && (12..=16).contains(&y);
            let focinho = (11..=20).contains(&x) && (19..=28).contains(&y);
            let nariz = (14..=17).contains(&x) && (20..=23).contains(&y);
            if orelha || nariz { grain([0.16, 0.12, 0.10], 6958) }
            else if olho { grain([0.05, 0.05, 0.06], 6959) }
            else if focinho || y >= 24 { grain(claro, 6960) }
            else { grain(pelo, 6961) }
        }
    }
}

/// Fallback procedural do urso polar (desenho próprio, sem
/// asset; o pacote local do jogador sobrescreve pelo nome
/// vanilla): pelo branco-creme com sombra azulada, rosto com
/// olhos/nariz pretos e focinho alongado, pata com garras.
fn urso_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.90 + rand(tile, x, y, salt) * 0.18;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    let pelo = [0.93, 0.92, 0.88];
    let sombra = [0.74, 0.78, 0.84];
    let claro = [0.98, 0.97, 0.94];
    match t {
        TILE_URSO_CORPO => {
            // Dorso claro, barriga sombreada, manchas de pelo.
            if y >= 24 { grain(sombra, 6970) }
            else if y <= 6 { grain(claro, 6971) }
            else if rand(tile, x / 4, y / 4, 6972) > 0.82 { grain(sombra, 6973) }
            else { grain(pelo, 6974) }
        }
        TILE_URSO_PATA => {
            // Perna branca com garras escuras embaixo.
            let garra = y >= 27 && matches!(x % 8, 1 | 4);
            if garra { grain([0.20, 0.19, 0.18], 6975) }
            else if y >= 24 { grain(sombra, 6976) }
            else { grain(pelo, 6977) }
        }
        _ => {
            // Rosto: orelhas redondas no topo, olhos pretos,
            // focinho alongado claro com nariz preto.
            let orelha = y <= 6 && ((3..=9).contains(&x) || (22..=28).contains(&x));
            let olho = ((7..=10).contains(&x) || (21..=24).contains(&x))
                && (11..=15).contains(&y);
            let focinho = (10..=21).contains(&x) && (17..=29).contains(&y);
            let nariz = (13..=18).contains(&x) && (18..=22).contains(&y);
            if nariz || olho { grain([0.06, 0.06, 0.07], 6978) }
            else if orelha { grain(sombra, 6979) }
            else if focinho { grain(claro, 6980) }
            else { grain(pelo, 6981) }
        }
    }
}


/// Fallback procedural panda/bambu (desenho próprio, sem
/// asset; o pacote local sobrescreve pelo nome vanilla):
/// caule verde com nós, folhas, broto, andaime de ripas,
/// tábuas/mosaico/bloco de bambu, podzol e panda branco/preto
/// (marrom: marrom/creme).
fn panda_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.90 + rand(tile, x, y, salt) * 0.18;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    let verde = [0.42, 0.66, 0.24];
    let verde_claro = [0.58, 0.78, 0.32];
    let verde_escuro = [0.28, 0.48, 0.18];
    match t {
        TILE_BAMBU_CAULE => {
            // Caule fino no centro com nós a cada 8 px.
            if !(11..=20).contains(&x) { return [0, 0, 0, 0]; }
            if y % 8 == 7 { grain(verde_escuro, 7100) }
            else if x <= 13 { grain(verde_claro, 7101) }
            else { grain(verde, 7102) }
        }
        TILE_BAMBU_FOLHAS => {
            // Folhas lanceoladas recortadas sobre o caule.
            let folha = (x + y) % 9 < 3 || (x - y).rem_euclid(11) < 2;
            if (13..=18).contains(&x) {
                if y % 8 == 7 { grain(verde_escuro, 7103) }
                else { grain(verde, 7104) }
            } else if folha {
                grain(if rand(tile, x / 3, y / 3, 7105) > 0.5 {
                    verde_claro
                } else { verde_escuro }, 7106)
            } else { [0, 0, 0, 0] }
        }
        TILE_BAMBU_ITEM => {
            // Vara diagonal de bambu com nós e folhinha.
            let d = (x - (31 - y)).abs();
            if d <= 2 {
                if y % 8 == 3 { grain(verde_escuro, 7107) }
                else { grain(verde_claro, 7108) }
            } else if y < 8 && x > 20 && (x + y) % 5 < 2 {
                grain(verde, 7109)
            } else { [0, 0, 0, 0] }
        }
        TILE_ANDAIME_LADO => {
            // Ripas verticais nas bordas + travessa diagonal.
            let ripa = x <= 3 || x >= 28 || y <= 3;
            let diagonal = (x - y).abs() <= 2 || (x + y - 31).abs() <= 2;
            if ripa || diagonal {
                grain([0.76, 0.66, 0.38], 7110)
            } else { [0, 0, 0, 0] }
        }
        TILE_ANDAIME_TOPO => {
            // Plataforma de ripas paralelas com vãos.
            if y % 8 <= 5 { grain([0.80, 0.70, 0.42], 7111) }
            else { grain([0.62, 0.52, 0.30], 7112) }
        }
        TILE_BAMBU_TABUAS => {
            if y % 8 == 7 { grain([0.62, 0.56, 0.30], 7113) }
            else { grain([0.80, 0.74, 0.44], 7114) }
        }
        TILE_BAMBU_MOSAICO => {
            // Trançado: quadrantes alternando a direção das ripas.
            let quad = (x / 8 + y / 8) % 2 == 0;
            let linha = if quad { y % 4 == 3 } else { x % 4 == 3 };
            if linha { grain([0.60, 0.54, 0.28], 7115) }
            else { grain([0.82, 0.76, 0.46], 7116) }
        }
        TILE_BAMBU_BLOCO => {
            // Feixe de varas verticais com nós desencontrados.
            let vara = x / 6;
            if x % 6 == 5 { grain(verde_escuro, 7117) }
            else if (y + vara * 3) % 10 == 9 { grain(verde_escuro, 7118) }
            else { grain(verde, 7119) }
        }
        TILE_PODZOL_TOPO => {
            // Manta marrom-avermelhada de agulhas sobre a terra.
            if rand(tile, x / 2, y / 2, 7120) > 0.72 {
                grain([0.38, 0.24, 0.14], 7121)
            } else {
                grain([0.52, 0.34, 0.18], 7122)
            }
        }
        TILE_PANDA_CORPO | TILE_PANDA_MARROM_CORPO => {
            let marrom = t == TILE_PANDA_MARROM_CORPO;
            let claro = if marrom { [0.92, 0.86, 0.74] } else { [0.95, 0.94, 0.90] };
            let escuro = if marrom { [0.42, 0.28, 0.18] } else { [0.16, 0.16, 0.18] };
            // Ombros/pernas escuros, dorso claro.
            if y >= 22 || x <= 4 || x >= 27 { grain(escuro, 7123) }
            else { grain(claro, 7124) }
        }
        _ => {
            // Rosto: orelhas e manchas dos olhos escuras, focinho
            // claro com nariz escuro (marrom troca a paleta).
            let marrom = t == TILE_PANDA_MARROM_ROSTO;
            let claro = if marrom { [0.94, 0.88, 0.76] } else { [0.96, 0.95, 0.92] };
            let escuro = if marrom { [0.40, 0.26, 0.16] } else { [0.12, 0.12, 0.14] };
            let orelha = y <= 6 && ((2..=8).contains(&x) || (23..=29).contains(&x));
            let mancha = ((6..=12).contains(&x) || (19..=25).contains(&x))
                && (10..=19).contains(&y);
            let olho = ((8..=10).contains(&x) || (21..=23).contains(&x))
                && (13..=16).contains(&y);
            let nariz = (13..=18).contains(&x) && (21..=24).contains(&y);
            if orelha || mancha || nariz { grain(escuro, 7125) }
            else if olho { grain([0.30, 0.22, 0.16], 7126) }
            else { grain(claro, 7127) }
        }
    }
}

fn golfinho_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.90 + rand(tile, x, y, salt) * 0.20;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    let back = [0.42, 0.52, 0.62];
    let back_dark = [0.30, 0.40, 0.50];
    let belly = [0.82, 0.88, 0.90];
    match t {
        TILE_DOLPHIN_BODY => {
            // Dorso com faixa lateral mais escura embaixo.
            if y >= 24 { grain(back_dark, 6900) }
            else if rand(tile, x / 4, y / 4, 6901) > 0.82 { grain([0.52, 0.62, 0.70], 6902) }
            else { grain(back, 6903) }
        }
        TILE_DOLPHIN_BELLY => {
            if y <= 5 { grain(back, 6904) } else { grain(belly, 6905) }
        }
        TILE_DOLPHIN_FIN => {
            if (x + y) % 9 == 0 { grain([0.22, 0.32, 0.42], 6906) }
            else { grain(back_dark, 6907) }
        }
        _ => {
            // Rosto: dorso em cima, barriga embaixo, olhos pretos
            // e focinho claro no centro.
            let eye = ((6..=9).contains(&x) || (22..=25).contains(&x)) && (12..=16).contains(&y);
            let snout = (12..=19).contains(&x) && (19..=26).contains(&y);
            if eye { grain([0.06, 0.06, 0.08], 6908) }
            else if snout { grain(belly, 6909) }
            else if y >= 20 { grain(belly, 6910) }
            else { grain(back, 6911) }
        }
    }
}

fn tartaruga_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    let shell = [0.32, 0.52, 0.30];
    let shell_dark = [0.20, 0.38, 0.22];
    let skin = [0.45, 0.62, 0.38];
    match t {
        TILE_TURTLE_SCUTE => {
            // Placa em leque: elipse com veios radiais.
            let d = ((x - 15) as f32 / 11.0).powi(2) + ((y - 16) as f32 / 12.0).powi(2);
            if d > 1.0 { return [0, 0, 0, 0]; }
            let vein = (x - 15).abs() <= 1 || (x + y - 31).abs() <= 1 || (x - y + 1).abs() <= 1;
            if vein || d > 0.78 { grain(shell_dark, 6810) } else { grain(shell, 6811) }
        }
        TILE_TURTLE_HELMET => {
            // Casquinho: cúpula com placas e aba.
            let dome = (6..=25).contains(&x) && (7..=20).contains(&y)
                && ((x - 15) as f32 / 10.0).powi(2) + ((y - 20) as f32 / 13.0).powi(2) <= 1.0;
            let brim = (5..=26).contains(&x) && (20..=23).contains(&y);
            if !dome && !brim { return [0, 0, 0, 0]; }
            let plate = x % 7 == 0 || y % 6 == 0;
            if plate || brim { grain(shell_dark, 6812) } else { grain(shell, 6813) }
        }
        t if (TILE_TURTLE_EGG_FIRST..TILE_TURTLE_EGG_FIRST + 3).contains(&t) => {
            // Ovo bege pintado; rachadura cresce com o estágio.
            let stage = t - TILE_TURTLE_EGG_FIRST;
            let d = ((x - 15) as f32 / 9.0).powi(2) + ((y - 16) as f32 / 12.0).powi(2);
            if d > 1.0 { return [0, 0, 0, 0]; }
            let crack = stage >= 1 && ((x - 15).abs() <= 1 && y >= 8)
                || stage >= 2 && ((x + y - 31).abs() <= 1 || (x - y).abs() <= 1);
            if crack { grain([0.35, 0.28, 0.20], 6814) }
            else if rand(tile, x, y, 6815) > 0.82 { grain([0.72, 0.62, 0.44], 6816) }
            else { grain([0.90, 0.84, 0.68], 6817) }
        }
        TILE_SEAGRASS => {
            // Lâminas verdes ondulando do fundo.
            let blade = [6, 12, 18, 24].iter().any(|&bx| {
                let sway = ((y as f32) * 0.35 + bx as f32).sin() * 2.0;
                (x as f32 - bx as f32 - sway).abs() <= 1.6 && y >= 4 + (bx % 7)
            });
            if !blade { return [0, 0, 0, 0]; }
            if x % 3 == 0 { grain([0.16, 0.48, 0.24], 6818) } else { grain([0.24, 0.62, 0.30], 6819) }
        }
        TILE_TURTLE_POTION | TILE_TURTLE_POTION_SPLASH => {
            // Garrafa com líquido verde-azulado; arremessável tem
            // o gargalo mais curto e faixa no pescoço.
            let splash = t == TILE_TURTLE_POTION_SPLASH;
            let neck = (13..=18).contains(&x) && y >= if splash { 6 } else { 3 } && y <= 11;
            let body = (9..=22).contains(&x) && (12..=28).contains(&y)
                && !((9..=10).contains(&x) && y < 15) && !((21..=22).contains(&x) && y < 15);
            if !neck && !body { return [0, 0, 0, 0]; }
            if neck && y <= 8 { grain([0.62, 0.48, 0.30], 6820) }
            else if body && y >= 17 { grain([0.30, 0.55, 0.52], 6821) }
            else { grain([0.78, 0.88, 0.90], 6822) }
        }
        TILE_TURTLE_BODY => {
            // Pele verde com manchas claras.
            if rand(tile, x / 3, y / 3, 6823) > 0.78 { grain([0.62, 0.74, 0.50], 6824) }
            else { grain(skin, 6825) }
        }
        TILE_TURTLE_SHELL => {
            // Casco: placas hexagonais escuras sobre verde.
            let plate = (x % 8 == 0) || (y % 8 == 0) || ((x + y) % 16 == 0);
            if plate { grain(shell_dark, 6826) }
            else if rand(tile, x / 4, y / 4, 6827) > 0.7 { grain([0.42, 0.60, 0.34], 6828) }
            else { grain(shell, 6829) }
        }
        _ => {
            // Rosto: pele, olhos pretos e focinho claro.
            let eye = ((7..=10).contains(&x) || (21..=24).contains(&x)) && (11..=15).contains(&y);
            let snout = (12..=19).contains(&x) && (20..=26).contains(&y);
            if eye { grain([0.08, 0.08, 0.08], 6830) }
            else if snout { grain([0.66, 0.76, 0.54], 6831) }
            else { grain(skin, 6832) }
        }
    }
}

/// Fallback procedural do jardim pálido completo (desenho próprio,
/// sem asset; o pacote local do jogador sobrescreve).
fn jardim_palido_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    // Madeira pálida base (tábuas) e sua sombra de junta.
    let wood = [0.76, 0.71, 0.62];
    let wood_dark = [0.52, 0.48, 0.42];
    match t {
        TILE_PALE_STRIPPED_SIDE => {
            // Madeira clara sem casca, veios verticais suaves.
            if x % 7 == 0 { grain([0.66, 0.61, 0.52], 6601) }
            else { grain([0.80, 0.75, 0.66], 6602) }
        }
        TILE_PALE_STRIPPED_TOP => {
            let d = ((x - 15) as f32).hypot((y - 15) as f32);
            if (d as i32) % 4 == 0 { grain([0.64, 0.59, 0.49], 6603) }
            else { grain([0.82, 0.77, 0.68], 6604) }
        }
        TILE_PALE_DOOR_BOTTOM | TILE_PALE_DOOR_TOP => {
            // Porta pálida: moldura e painel rebaixado; a metade de
            // cima tem a janelinha escura do clássico.
            let frame = x < 3 || x > 28 || y < 3 || y > 28;
            let window = t == TILE_PALE_DOOR_TOP
                && (9..=22).contains(&x) && (6..=17).contains(&y);
            let panel = (7..=24).contains(&x)
                && ((5..=13).contains(&y) || (18..=26).contains(&y));
            if window { grain([0.24, 0.26, 0.28], 6605) }
            else if frame { grain(wood_dark, 6606) }
            else if panel { grain([0.68, 0.63, 0.54], 6607) }
            else { grain(wood, 6608) }
        }
        TILE_PALE_TRAPDOOR => {
            let frame = x < 3 || x > 28 || y < 3 || y > 28;
            let slat = (y % 8) < 2 && (5..=26).contains(&x);
            if frame || slat { grain(wood_dark, 6609) }
            else { grain(wood, 6610) }
        }
        TILE_PALE_DOOR_ITEM => {
            // Sprite da porta inteira na mão/inventário.
            if !(8..=23).contains(&x) { [0, 0, 0, 0] }
            else if x < 10 || x > 21 || y < 2 || y > 29 { grain(wood_dark, 6611) }
            else if (12..=19).contains(&x) && (5..=12).contains(&y) {
                grain([0.24, 0.26, 0.28], 6612)
            } else { grain(wood, 6613) }
        }
        TILE_RESIN_CLUMP => {
            // Gotas âmbar grudadas, com respiro transparente nas bordas.
            let blob = ((x - 10) as f32).hypot((y - 12) as f32) < 6.0
                || ((x - 21) as f32).hypot((y - 19) as f32) < 7.0
                || ((x - 14) as f32).hypot((y - 24) as f32) < 4.5;
            if !blob { [0, 0, 0, 0] }
            else if (x * 3 + y * 5) % 9 == 0 { grain([0.98, 0.70, 0.22], 6614) }
            else { grain([0.85, 0.52, 0.16], 6615) }
        }
        TILE_RESIN_BRICKS => {
            // Tijolos âmbar assentados com junta escura.
            let row = y / 8;
            if y % 8 == 0 || (x + row * 16) % 32 == 0 { grain([0.45, 0.28, 0.12], 6616) }
            else { grain([0.78, 0.50, 0.20], 6617) }
        }
        TILE_RESIN_BLOCK => {
            if (x * 7 + y * 11) % 13 == 0 { grain([0.95, 0.64, 0.20], 6618) }
            else { grain([0.82, 0.53, 0.18], 6619) }
        }
        TILE_RESIN_BRICK_ITEM => {
            if !(3..=28).contains(&x) || !(11..=20).contains(&y) { [0, 0, 0, 0] }
            else if x < 5 || x > 26 || y < 13 || y > 18 { grain([0.58, 0.36, 0.14], 6620) }
            else { grain([0.82, 0.53, 0.18], 6621) }
        }
        TILE_PALE_HANGING_MOSS => {
            // Fios pendurados dessaturados, ralos nas pontas.
            let strand = (x * 5 + 3) % 7 < 3;
            let reach = 18 + ((x * 13) % 13);
            if !strand || y > reach { [0, 0, 0, 0] }
            else if y > reach - 4 { grain([0.48, 0.56, 0.44], 6622) }
            else { grain([0.58, 0.66, 0.52], 6623) }
        }
        TILE_PALE_MOSS_CARPET => {
            if (x * 7 + y * 13) % 11 == 0 { grain([0.42, 0.50, 0.40], 6624) }
            else { grain([0.57, 0.64, 0.52], 6625) }
        }
        TILE_EYEBLOSSOM_CLOSED | TILE_EYEBLOSSOM_OPEN => {
            // Flor-olho: caule pálido e botão; aberta mostra o olho
            // âmbar, fechada é só pétalas claras enroladas.
            let stem = (14..=17).contains(&x) && y >= 14;
            let leaf = ((x - 9) as f32).hypot((y - 24) as f32) < 4.0
                || ((x - 22) as f32).hypot((y - 22) as f32) < 4.0;
            let bloom = ((x - 15) as f32).hypot((y - 9) as f32) < 7.0;
            let eye = ((x - 15) as f32).hypot((y - 9) as f32) < 3.0;
            if t == TILE_EYEBLOSSOM_OPEN && eye { grain([0.95, 0.62, 0.16], 6626) }
            else if bloom && (x + y) % 4 == 0 { grain([0.72, 0.68, 0.60], 6627) }
            else if bloom { grain([0.88, 0.85, 0.76], 6628) }
            else if stem || leaf { grain([0.52, 0.60, 0.48], 6629) }
            else { [0, 0, 0, 0] }
        }
        TILE_PALE_SAPLING => {
            let stem = (14..=17).contains(&x) && y >= 16;
            let crown = ((x - 15) as f32).hypot((y - 10) as f32) < 8.0
                && rand(tile, x, y, 6630) > 0.18;
            if crown { grain([0.58, 0.64, 0.55], 6631) }
            else if stem { grain([0.62, 0.58, 0.52], 6632) }
            else { [0, 0, 0, 0] }
        }
        TILE_PALE_SIGN_ITEM => {
            let board = (3..=28).contains(&x) && (4..=17).contains(&y);
            let post = (14..=17).contains(&x) && y > 17;
            if board && (x < 5 || x > 26 || y < 6 || y > 15) { grain(wood_dark, 6633) }
            else if board || post { grain(wood, 6634) }
            else { [0, 0, 0, 0] }
        }
        _ => grain([0.5, 0.5, 0.5], 6635),
    }
}

/// Fallback procedural da arqueologia (desenho proprio, sem asset;
/// o pacote local do jogador sobrescreve pelos nomes vanilla).
fn arqueologia_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    // Areia/cascalho suspeito: base do material com manchas escuras
    // (o sinal visual do classico) e a escavacao abrindo um buraco
    // central que cresce por estagio, com a ponta do item no fim.
    if (TILE_SUSPICIOUS_SAND_FIRST..TILE_SUSPICIOUS_GRAVEL_FIRST + 4).contains(&t) {
        let sand = t < TILE_SUSPICIOUS_GRAVEL_FIRST;
        let stage = if sand {
            t - TILE_SUSPICIOUS_SAND_FIRST
        } else {
            t - TILE_SUSPICIOUS_GRAVEL_FIRST
        } as i32;
        let base = if sand { [0.86, 0.80, 0.55] } else { [0.52, 0.48, 0.46] };
        let dark = if sand { [0.62, 0.52, 0.34] } else { [0.34, 0.32, 0.30] };
        let hole = stage > 0
            && (x - 15).abs() <= 2 + stage * 2
            && (y - 16).abs() <= 2 + stage * 2;
        if hole {
            if stage == 3 && (x - 15).abs() <= 2 && (y - 16).abs() <= 3 {
                return grain([0.72, 0.48, 0.34], 6501); // ponta do achado
            }
            return grain([dark[0] * 0.7, dark[1] * 0.7, dark[2] * 0.7], 6502);
        }
        if (x * 7 + y * 11) % 13 == 0 || (x * 3 + y * 5) % 17 == 0 {
            return grain(dark, 6503);
        }
        return grain(base, 6504);
    }
    if (TILE_SHERD_FIRST..TILE_SHERD_FIRST + 23).contains(&t) {
        // Caco de ceramica triangular com motivo gravado proprio
        // por fragmento (padrao deterministico do indice).
        let idx = (t - TILE_SHERD_FIRST) as i32;
        let inside = y >= 6 && y <= 26 && (x - 15).abs() <= (y - 4) / 2 + 2;
        if !inside {
            return [0, 0, 0, 0];
        }
        let motif = (x * (idx + 3) + y * (idx + 7)) % 11 < 2
            && (10..=21).contains(&x)
            && (11..=22).contains(&y);
        if motif {
            return grain([0.42, 0.26, 0.18], 6510 + idx as u64);
        }
        return grain([0.72, 0.48, 0.34], 6540 + idx as u64);
    }
    if (TILE_TRIM_FIRST..TILE_TRIM_FIRST + 4).contains(&t) {
        // Molde de enfeite: placa clara com desenho central.
        let idx = (t - TILE_TRIM_FIRST) as i32;
        let plate = (7..=24).contains(&x) && (5..=26).contains(&y);
        if !plate {
            return [0, 0, 0, 0];
        }
        let motif = ((x - 15).abs() + (y - 15).abs()) % (5 + idx) == 0;
        if motif {
            return grain([0.45, 0.38, 0.30], 6570 + idx as u64);
        }
        return grain([0.78, 0.72, 0.62], 6580 + idx as u64);
    }
    if (TILE_TRIM2_FIRST..TILE_TRIM2_FIRST + 15).contains(&t) {
        // Moldes novos: mesma placa, motivo proprio por indice; o
        // primeiro (melhoria de netherita) e escuro.
        let idx = (t - TILE_TRIM2_FIRST) as i32;
        let plate = (7..=24).contains(&x) && (5..=26).contains(&y);
        if !plate {
            return [0, 0, 0, 0];
        }
        let motif = ((x - 15).abs() * (idx + 2) + (y - 15).abs()) % 7 == 0;
        if idx == 0 {
            return if motif { grain([0.72, 0.60, 0.45], 6600) } else { grain([0.32, 0.26, 0.28], 6601) };
        }
        if motif {
            return grain([0.45, 0.38, 0.30], 6610 + idx as u64);
        }
        return grain([0.78, 0.72, 0.62], 6630 + idx as u64);
    }
    if (TILE_DIAMOND_HELMET..TILE_NETHERITE_PICKAXE).contains(&t) {
        // Pecas de armadura (diamante/netherita/couro/ouro): silhueta
        // por slot na cor do material, desenho proprio.
        let idx = (t - TILE_DIAMOND_HELMET) as usize;
        let (set, slot) = (idx / 4, idx % 4);
        let color = [[0.35,0.92,0.90],[0.35,0.28,0.30],[0.62,0.44,0.30],[0.98,0.85,0.25]][set];
        let dark = [color[0]*0.62, color[1]*0.62, color[2]*0.62];
        let inside = match slot {
            0 => (6..=25).contains(&x) && (6..=20).contains(&y) && !((12..=19).contains(&x) && y >= 14),
            1 => (5..=26).contains(&x) && (7..=26).contains(&y) && !((12..=19).contains(&x) && y <= 10),
            2 => (7..=24).contains(&x) && (6..=27).contains(&y) && !((13..=18).contains(&x) && y >= 16),
            _ => ((5..=13).contains(&x) || (18..=26).contains(&x)) && (12..=27).contains(&y),
        };
        if !inside {
            return [0, 0, 0, 0];
        }
        let edge = x <= 7 || x >= 24 || y <= 7 || y >= 25;
        return grain(if edge { dark } else { color }, 6650 + idx as u64);
    }
    if (TILE_NETHERITE_PICKAXE..TILE_COPPER_BLOCK).contains(&t) {
        // Ferramentas de netherita: cabo diagonal + cabeca escura.
        let idx = (t - TILE_NETHERITE_PICKAXE) as i32;
        let handle = (x - (28 - y)).abs() <= 1 && y >= 10;
        let head = match idx {
            0 => y <= 9 && (4..=27).contains(&x) && (x - 15).abs() <= 11 - y,
            1 => (16..=28).contains(&x) && (3..=15).contains(&y),
            2 => (11..=20).contains(&x) && (3..=12).contains(&y),
            3 => (x - y).abs() <= 2 && y <= 22,
            _ => y <= 8 && (8..=27).contains(&x),
        };
        if head {
            return grain([0.35, 0.28, 0.30], 6680 + idx as u64);
        }
        if handle {
            return grain([0.45, 0.32, 0.20], 6690 + idx as u64);
        }
        return [0, 0, 0, 0];
    }
    match t {
        TILE_SMITHING_TABLE_TOP => {
            // Tampo: tabuas com placa de metal e molde desenhado.
            if (9..=22).contains(&x) && (9..=22).contains(&y) {
                if (13..=18).contains(&x) && (13..=18).contains(&y) {
                    grain([0.78, 0.72, 0.62], 6700)
                } else {
                    grain([0.40, 0.40, 0.44], 6701)
                }
            } else if y % 8 == 0 {
                grain([0.45, 0.32, 0.20], 6702)
            } else {
                grain([0.62, 0.46, 0.30], 6703)
            }
        }
        TILE_SMITHING_TABLE_SIDE | TILE_SMITHING_TABLE_FRONT => {
            // Lateral/frente: madeira com faixa de ferro e ferramentas
            // penduradas (frente tem a bigorna desenhada no meio).
            if y <= 5 {
                grain([0.40, 0.40, 0.44], 6704)
            } else if t == TILE_SMITHING_TABLE_FRONT
                && (11..=20).contains(&x) && (12..=22).contains(&y)
            {
                grain([0.30, 0.30, 0.34], 6705)
            } else if x % 10 == 0 {
                grain([0.45, 0.32, 0.20], 6706)
            } else {
                grain([0.58, 0.43, 0.28], 6707)
            }
        }
        TILE_ANCIENT_DEBRIS => {
            // Rocha infernal escura com veios de metal antigo.
            if (x * 5 + y * 9) % 11 == 0 || (x * 3 - y * 7).rem_euclid(13) == 0 {
                grain([0.55, 0.42, 0.34], 6708)
            } else {
                grain([0.38, 0.27, 0.24], 6709)
            }
        }
        TILE_NETHERITE_SCRAP => {
            let inside = (8..=23).contains(&x) && (10..=22).contains(&y)
                && (x + y) % 9 != 0;
            if inside { grain([0.45, 0.34, 0.30], 6710) } else { [0, 0, 0, 0] }
        }
        TILE_NETHERITE_INGOT => {
            let inside = (6..=25).contains(&x) && (12..=21).contains(&y);
            if !inside {
                [0, 0, 0, 0]
            } else if y <= 14 {
                grain([0.48, 0.39, 0.40], 6711)
            } else {
                grain([0.35, 0.28, 0.30], 6712)
            }
        }
        TILE_COPPER_BLOCK => {
            if x % 16 == 0 || y % 16 == 0 {
                grain([0.62, 0.33, 0.20], 6713)
            } else {
                grain([0.85, 0.48, 0.32], 6714)
            }
        }
        TILE_DEEPSLATE_COBBLED => {
            let cell = ((x / 8) + (y / 8) * 3) % 3;
            if x % 8 == 0 || y % 8 == 0 {
                grain([0.18, 0.18, 0.20], 6715)
            } else {
                grain([[0.30,0.30,0.34],[0.34,0.34,0.38],[0.27,0.27,0.31]][cell as usize], 6716)
            }
        }
        TILE_BREEZE_ROD => {
            let inside = (13..=18).contains(&x) && (4..=27).contains(&y);
            if inside {
                grain(if x <= 14 { [0.88,0.92,0.98] } else { [0.62,0.72,0.88] }, 6717)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_DECORATED_POT_SIDE => {
            // Vaso de terracota: boca estreita, bojo largo, faixa
            // gravada no meio (o motivo do fragmento vira faixa).
            let half = if y < 5 {
                6
            } else if y < 9 {
                8
            } else if y > 26 {
                7
            } else {
                11
            };
            if (x - 15).abs() > half {
                [0, 0, 0, 0]
            } else if (14..=19).contains(&y) && (x + y) % 6 < 2 {
                grain([0.42, 0.26, 0.18], 6590)
            } else if y < 5 {
                grain([0.55, 0.36, 0.26], 6591)
            } else {
                grain([0.72, 0.48, 0.34], 6592)
            }
        }
        TILE_DECORATED_POT_TOP => {
            let d = ((x - 15) as f32).hypot((y - 15) as f32);
            if d > 13.0 {
                [0, 0, 0, 0]
            } else if d < 7.0 {
                grain([0.30, 0.20, 0.14], 6593)
            } else {
                grain([0.66, 0.44, 0.32], 6594)
            }
        }
        TILE_MUD_BRICKS => {
            let row = y / 8;
            if y % 8 == 0 || (x + row * 16) % 32 == 0 {
                grain([0.40, 0.32, 0.26], 6595)
            } else {
                grain([0.55, 0.44, 0.36], 6596)
            }
        }
        TILE_PACKED_MUD => {
            if (x * 5 + y * 9) % 15 == 0 {
                grain([0.42, 0.34, 0.27], 6597)
            } else {
                grain([0.52, 0.42, 0.34], 6598)
            }
        }
        TILE_TERRACOTTA => grain([0.60, 0.42, 0.34], 6599),
        TILE_COARSE_DIRT => {
            if (x * 7 + y * 3) % 9 == 0 {
                grain([0.62, 0.58, 0.54], 6600)
            } else {
                grain([0.50, 0.38, 0.26], 6601)
            }
        }
        TILE_MUD => {
            if (x + y * 2) % 13 == 0 {
                grain([0.34, 0.27, 0.22], 6602)
            } else {
                grain([0.42, 0.34, 0.28], 6603)
            }
        }
        TILE_SUSPICIOUS_STEW => {
            // Tigela com ensopado e cogumelo espiando.
            let bowl = y >= 17 && (x - 15).abs() <= 11 - (y - 17) / 2;
            let stew = (13..=17).contains(&y) && (x - 15).abs() <= 10;
            let mushroom = ((x - 19) as f32).hypot((y - 11) as f32) < 4.0;
            if mushroom {
                grain([0.72, 0.30, 0.24], 6604)
            } else if stew {
                grain([0.62, 0.48, 0.30], 6605)
            } else if bowl {
                grain([0.55, 0.38, 0.24], 6606)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_RELIC_DISC => {
            let d = ((x - 15) as f32).hypot((y - 15) as f32);
            if d > 13.0 {
                [0, 0, 0, 0]
            } else if d < 3.0 {
                grain([0.85, 0.82, 0.70], 6607)
            } else if (d as i32) % 4 == 0 {
                grain([0.16, 0.20, 0.24], 6608)
            } else {
                grain([0.30, 0.55, 0.62], 6609)
            }
        }
        TILE_CANDLE => {
            let body = (12..=19).contains(&x) && y >= 12;
            let flame = ((x - 15) as f32).hypot((y - 8) as f32) < 3.5;
            if flame {
                grain([0.98, 0.72, 0.24], 6610)
            } else if body {
                grain([0.92, 0.86, 0.72], 6611)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_LEAD => {
            // Trela: laco de corda com no.
            let d = ((x - 15) as f32).hypot((y - 14) as f32);
            let knot = (13..=17).contains(&x) && (24..=28).contains(&y);
            if knot {
                grain([0.48, 0.38, 0.26], 6612)
            } else if (8.0..=11.0).contains(&d) {
                grain([0.62, 0.50, 0.36], 6613)
            } else {
                [0, 0, 0, 0]
            }
        }
        t if (TILE_CANDLE_COLORED_FIRST..TILE_CANDLE_COLORED_FIRST+16).contains(&t) => {
            // Vela colorida: mesmo desenho da vela, corpo na cor do
            // corante (tabela espelha dye_palette::PALETTE).
            const CORES:[[f32;3];16]=[
                [0.98,1.0,1.0],[0.98,0.50,0.11],[0.78,0.31,0.75],[0.23,0.70,0.85],
                [1.0,0.85,0.24],[0.50,0.78,0.12],[0.95,0.54,0.67],[0.28,0.31,0.32],
                [0.62,0.62,0.59],[0.09,0.61,0.61],[0.54,0.20,0.72],[0.24,0.27,0.67],
                [0.51,0.33,0.20],[0.37,0.49,0.09],[0.69,0.18,0.15],[0.11,0.11,0.13]];
            let cor=CORES[(t-TILE_CANDLE_COLORED_FIRST) as usize];
            let body = (12..=19).contains(&x) && y >= 12;
            let flame = ((x - 15) as f32).hypot((y - 8) as f32) < 3.5;
            if flame {
                grain([0.98, 0.72, 0.24], 6700)
            } else if body {
                grain(cor, 6701)
            } else {
                [0, 0, 0, 0]
            }
        }
        t if (TILE_FLOWER_FIRST..TILE_FLOWER_FIRST+11).contains(&t) => {
            // Flor nova: caule verde e pétalas na cor da espécie
            // (ordem de vela_corda::FLOWERS), desenho próprio.
            const PETALAS:[[f32;3];11]=[
                [0.35,0.62,0.92],[0.72,0.45,0.92],[0.85,0.20,0.18],[0.94,0.52,0.16],
                [0.94,0.94,0.90],[0.95,0.62,0.76],[0.96,0.94,0.82],[0.35,0.45,0.95],
                [0.90,0.96,0.88],[0.22,0.18,0.22],[0.82,0.88,0.96]];
            let cor=PETALAS[(t-TILE_FLOWER_FIRST) as usize];
            let centro=((x-15) as f32).hypot((y-10) as f32);
            let caule=(14..=16).contains(&x)&&y>=14;
            let folha=(y>=20&&y<=24)&&((9..=13).contains(&x)||(17..=21).contains(&x));
            if centro<2.6 {
                grain([0.98,0.80,0.25],6710)
            } else if centro<6.5 {
                grain(cor,6711)
            } else if caule||folha {
                grain([0.24,0.55,0.20],6712)
            } else {
                [0,0,0,0]
            }
        }
        TILE_CAKE_CANDLE => {
            // Bolo com vela (ícone/fallback): bolo e vela no centro.
            let vela=(14..=17).contains(&x)&&(6..=15).contains(&y);
            let chama=((x-15) as f32).hypot((y-4) as f32)<2.6;
            let bolo=(4..=27).contains(&x)&&(16..=27).contains(&y);
            if chama {
                grain([0.98,0.72,0.24],6720)
            } else if vela {
                grain([0.92,0.86,0.72],6721)
            } else if bolo {
                grain(if y<=19{[0.96,0.89,0.79]}else{[0.57,0.34,0.19]},6722)
            } else {
                [0,0,0,0]
            }
        }
        _ => grain([0.5, 0.5, 0.5], 6614),
    }
}

/// Allay/axolote/cabra: desenho procedural próprio por tile
/// (corpo/rosto dos modelos por caixas + itens novos).
fn restantes2_pixel(t: u16, tile: u16, x: i32, y: i32) -> [u8; 4] {
    let grain = |base: [f32; 3], salt: u64| {
        let f = 0.86 + rand(tile, x, y, salt) * 0.28;
        rgba([base[0] * f, base[1] * f, base[2] * f], 255)
    };
    match t {
        TILE_ALLAY_BODY => {
            // Azul celeste com barriga clara.
            if y >= 22 { grain([0.78, 0.88, 0.95], 6501) }
            else { grain([0.42, 0.68, 0.92], 6502) }
        }
        TILE_ALLAY_FACE => {
            let eye = ((7..=11).contains(&x) || (20..=24).contains(&x)) && (11..=16).contains(&y);
            let mouth = (14..=17).contains(&x) && (22..=24).contains(&y);
            if eye { grain([0.08, 0.10, 0.16], 6503) }
            else if mouth { grain([0.30, 0.42, 0.62], 6504) }
            else { grain([0.50, 0.74, 0.94], 6505) }
        }
        TILE_ALLAY_WING => {
            // Asa translúcida azulada com veios.
            if (x + y) % 6 == 0 { rgba([0.62, 0.82, 0.98], 200) }
            else { rgba([0.78, 0.90, 1.0], 150) }
        }
        TILE_AXOLOTL_BODY => {
            // Rosa claro (o tint da variante multiplica por cima).
            if (x * 5 + y * 3) % 13 == 0 { grain([0.88, 0.55, 0.66], 6506) }
            else { grain([0.96, 0.74, 0.80], 6507) }
        }
        TILE_AXOLOTL_FACE => {
            let eye = ((6..=9).contains(&x) || (22..=25).contains(&x)) && (10..=13).contains(&y);
            let smile = (12..=19).contains(&x) && (20..=22).contains(&y) && (x == 12 || x == 19 || y == 22);
            if eye { grain([0.10, 0.08, 0.10], 6508) }
            else if smile { grain([0.72, 0.38, 0.48], 6509) }
            else { grain([0.96, 0.76, 0.82], 6510) }
        }
        TILE_GOAT_BODY => {
            // Pelagem branca acinzentada com faixa dorsal.
            if y < 8 { grain([0.62, 0.60, 0.56], 6511) }
            else if (x * 3 + y * 7) % 11 == 0 { grain([0.78, 0.76, 0.70], 6512) }
            else { grain([0.90, 0.88, 0.82], 6513) }
        }
        TILE_GOAT_FACE => {
            let eye = ((6..=9).contains(&x) || (22..=25).contains(&x)) && (10..=13).contains(&y);
            let muzzle = (11..=20).contains(&x) && y >= 20;
            let beard = (14..=17).contains(&x) && y >= 26;
            if eye { grain([0.12, 0.10, 0.08], 6514) }
            else if beard { grain([0.55, 0.52, 0.48], 6515) }
            else if muzzle { grain([0.80, 0.76, 0.68], 6516) }
            else { grain([0.90, 0.88, 0.82], 6517) }
        }
        TILE_GOAT_HORN => {
            // Chifre curvo marfim sobre fundo transparente.
            let d = ((x - 12) as f32).hypot((y - 20) as f32);
            let horn = (6.0..=11.0).contains(&d) && x >= 10 && y <= 24;
            if horn && d > 9.5 { grain([0.68, 0.60, 0.46], 6518) }
            else if horn { grain([0.86, 0.80, 0.66], 6519) }
            else { [0, 0, 0, 0] }
        }
        TILE_AXOLOTL_BUCKET => {
            // Balde de ferro com água e o axolote rosa dentro.
            let bucket = (8..=23).contains(&x) && (12..=28).contains(&y)
                && (x - 15).abs() <= 8 - (y - 12) / 6;
            let water = bucket && y <= 16;
            let axo = ((x - 15) as f32).hypot((y - 14) as f32) < 4.0;
            if axo { grain([0.96, 0.66, 0.76], 6520) }
            else if water { grain([0.30, 0.55, 0.92], 6521) }
            else if bucket { grain([0.72, 0.73, 0.77], 6522) }
            else { [0, 0, 0, 0] }
        }
        _ => grain([0.5, 0.5, 0.5], 6523),
    }
}

fn pixel32(tile_real: u16, seed: u16, x: i32, y: i32) -> [u8; 4] {
    let tile = seed;
    match tile_real {
        TILE_CAKE_TOP | TILE_CAKE_SIDE | TILE_CAKE_BOTTOM | TILE_CAKE_INNER => {
            let cream = rgb(245, 226, 202);
            let crust = rgb(145, 86, 47);
            let crumb = rgb(198, 129, 71);
            let flip = (x - 2).rem_euclid(7);
            let color = match tile_real {
                TILE_CAKE_TOP if (flip - 2).abs() + (y.rem_euclid(10) - 5).abs() <= 2 =>
                    rgb(179, 49, 44),
                TILE_CAKE_TOP => cream,
                TILE_CAKE_BOTTOM => crust,
                TILE_CAKE_SIDE if y < 19 + (x / 4) % 3 => cream,
                TILE_CAKE_INNER if y < 19 => cream,
                TILE_CAKE_INNER if (23..26).contains(&y) => rgb(170, 68, 54),
                TILE_CAKE_INNER => crumb,
                _ => crust,
            };
            let noise = rand(seed, x, y, 5017) * 0.10;
            rgba(mix(color, rgb(65, 34, 22), noise), 255)
        }
        TILE_GRASS_TOP => rgba(grass_color(tile, x, y), 255),
        TILE_GRASS_SIDE => {
            // Faixa de grama irregular descendo pela lateral, com raízes
            // finas entrando na terra e sombra logo abaixo da faixa.
            let edge = 6.0 + vnoise(tile, x, 0, 8, 1, 2100) * 5.0;
            let root = rand(tile, x, 99, 2101) > 0.76
                && (y as f32) < edge + 2.0 + rand(tile, x, 98, 2102) * 4.0;
            if (y as f32) < edge || root {
                let mut c = grass_color(tile, x, y);
                // Escurece descendo a faixa (menos luz sob a borda).
                let depth = (y as f32 / 12.0).clamp(0.0, 1.0);
                c = mix(c, GRASS_DARK, depth * 0.45);
                if root && (y as f32) >= edge {
                    c = mix(c, DIRT_BASE, 0.35); // raiz misturada à terra
                }
                rgba(c, 255)
            } else {
                let mut c = dirt_color(tile, x, y);
                if (y as f32) < edge + 2.0 {
                    c = mix(c, DIRT_DARK, 0.35); // sombra sob a grama
                }
                rgba(c, 255)
            }
        }
        TILE_DIRT => rgba(dirt_color(tile, x, y), 255),
        TILE_STONE => rgba(stone_color(tile, x, y, STONE_DARK, STONE_BASE, STONE_LIGHT), 255),
        TILE_SAND => {
            // Areia mais quente/funda: #ddcea2 lavava para quase branco
            // nos terraços da foto real, apagando o grão.
            let mut c = surface(tile, x, y, rgb(0xb3, 0xa0, 0x74), rgb(0xd1, 0xbd, 0x8c), rgb(0xe3, 0xd3, 0xa8), 2200);
            // Ondulações do vento, bem sutis.
            let ripple = ((y as f32 + (fbm(tile, x, y, 2207) - 0.5) * 6.0) * 0.85).sin();
            if ripple > 0.86 {
                c = mix(c, rgb(0xe3, 0xd3, 0xa8), 0.5);
            } else if ripple < -0.90 {
                c = mix(c, rgb(0xb3, 0xa0, 0x74), 0.45);
            }
            if rand(tile, x, y, 2214) > 0.98 {
                c = rgb(0x9a, 0x86, 0x5c); // grão escuro / conchinha
            }
            rgba(c, 255)
        }
        TILE_LOG_SIDE => rgba(bark_color(tile, x, y, rgb(0x45, 0x30, 0x1c), rgb(0x77, 0x56, 0x34), rgb(0x93, 0x70, 0x3f)), 255),
        TILE_SPRUCE_LOG_SIDE => rgba(bark_color(tile, x, y, rgb(0x3d, 0x2c, 0x1b), rgb(0x59, 0x42, 0x28), rgb(0x72, 0x56, 0x36)), 255),
        TILE_JUNGLE_LOG_SIDE => rgba(bark_color(tile, x, y, rgb(0x4a, 0x36, 0x20), rgb(0x6b, 0x50, 0x2e), rgb(0x86, 0x66, 0x3d)), 255),
        TILE_ACACIA_LOG_SIDE => rgba(bark_color(tile, x, y, rgb(0x55, 0x47, 0x38), rgb(0x75, 0x63, 0x4e), rgb(0x90, 0x7d, 0x63)), 255),
        TILE_CRIMSON_STEM => rgba(bark_color(tile, x, y, rgb(0x4a, 0x1c, 0x20), rgb(0x6e, 0x2b, 0x30), rgb(0x8a, 0x3d, 0x40)), 255),
        TILE_LOG_TOP => rgba(log_top_color(tile, x, y, rgb(0x8a, 0x6a, 0x40), rgb(0xae, 0x8a, 0x56), rgb(0xc4, 0xa0, 0x68), rgb(0x6b, 0x4e, 0x2e)), 255),
        TILE_SPRUCE_LOG_TOP => rgba(log_top_color(tile, x, y, rgb(0x6e, 0x54, 0x34), rgb(0x8f, 0x70, 0x46), rgb(0xa3, 0x84, 0x56), rgb(0x4d, 0x38, 0x22)), 255),
        TILE_CRIMSON_STEM_TOP => rgba(log_top_color(tile, x, y, rgb(0x6e, 0x2b, 0x30), rgb(0x8a, 0x3d, 0x40), rgb(0xa0, 0x50, 0x4c), rgb(0x4a, 0x1c, 0x20)), 255),
        TILE_LEAVES => leaves_pixel(tile, x, y, rgb(0x2c, 0x4a, 0x22), rgb(0x3f, 0x66, 0x30), rgb(0x54, 0x82, 0x3e), 0.55),
        TILE_SPRUCE_LEAVES => leaves_pixel(tile, x, y, rgb(0x1e, 0x3d, 0x2a), rgb(0x2c, 0x55, 0x3a), rgb(0x3d, 0x6e, 0x4a), 0.35),
        TILE_JUNGLE_LEAVES => leaves_pixel(tile, x, y, rgb(0x2e, 0x52, 0x26), rgb(0x42, 0x70, 0x33), rgb(0x58, 0x8c, 0x42), 0.7),
        TILE_ACACIA_LEAVES => leaves_pixel(tile, x, y, rgb(0x4a, 0x5e, 0x28), rgb(0x63, 0x7c, 0x36), rgb(0x7d, 0x97, 0x47), 0.6),
        TILE_CRIMSON_LEAVES => leaves_pixel(tile, x, y, rgb(0x57, 0x22, 0x26), rgb(0x7a, 0x30, 0x34), rgb(0x97, 0x44, 0x42), 0.5),
        TILE_PLANKS => rgba(planks_color(tile, x, y, rgb(0x7a, 0x5a, 0x33), rgb(0xa8, 0x80, 0x4e), rgb(0xbf, 0x98, 0x60)), 255),
        TILE_SPRUCE_PLANKS => rgba(planks_color(tile, x, y, rgb(0x4d, 0x36, 0x1f), rgb(0x6e, 0x4f, 0x2d), rgb(0x85, 0x63, 0x3a)), 255),
        TILE_GLASS => {
            // Moldura com bisel (luz no topo/esquerda, sombra embaixo/
            // direita) para a janela ter corpo; centro quase limpo e
            // reflexo diagonal suave em duas faixas. O alpha daqui é o
            // final (o vértice do vidro é 0,99): moldura opaca, centro
            // ~0,04 — janela de verdade, não faixa cinza.
            if x == 0 || y == 0 {
                return [222, 238, 240, 255];
            }
            if x == 31 || y == 31 {
                return [150, 176, 184, 255];
            }
            if x == 1 || y == 1 {
                return [205, 228, 232, 150];
            }
            if x == 30 || y == 30 {
                return [170, 198, 206, 150];
            }
            let diag = x - y;
            if (-15..=-11).contains(&diag) && x < 19 {
                return [236, 248, 250, 58];
            }
            if (-7..=-5).contains(&diag) && x < 15 {
                return [236, 248, 250, 34];
            }
            [205, 230, 236, 10]
        }
        TILE_BEDROCK => {
            let blob = vnoise(tile, x, y, 4, 4, 2300);
            let mut c = ramp3(blob, rgb(0x24, 0x24, 0x28), rgb(0x3d, 0x3d, 0x42), rgb(0x55, 0x55, 0x5c));
            if (blob - 0.5).abs() < 0.03 {
                c = mix(c, rgb(0x18, 0x18, 0x1c), 0.7); // fenda entre blocos
            }
            let fine = 0.93 + rand(tile, x, y, 2307) * 0.14;
            rgba([c[0] * fine, c[1] * fine, c[2] * fine], 255)
        }
        TILE_WATER => {
            // Azul profundo de verdade: com alpha 0.80 sobre areia, a
            // base antiga #325f8a virava cinza-azulado pálido na foto.
            let mut c = surface(tile, x, y, rgb(0x1d, 0x40, 0x66), rgb(0x27, 0x56, 0x7f), rgb(0x35, 0x6b, 0x96), 2400);
            let wave = ((x as f32 * 0.32) + (y as f32 * 0.85) + (fbm(tile, x, y, 2407) - 0.5) * 5.0).sin();
            if wave > 0.84 {
                c = mix(c, rgb(0x5d, 0x8c, 0xae), 0.65); // crista
            } else if wave < -0.88 {
                c = mix(c, rgb(0x17, 0x33, 0x4f), 0.55); // vale da onda
            }
            if rand(tile, x, y, 2414) > 0.99 {
                c = rgb(0xa8, 0xc4, 0xd4); // brilho pontual
            }
            rgba(c, 255)
        }
        TILE_COBBLESTONE | TILE_MOSSY_COBBLESTONE => {
            // Pedras arredondadas desencontradas com rejunte escuro.
            let row = y / 8;
            let offset = if row % 2 == 0 { 0 } else { 8 };
            let (lx, ly) = ((x + offset) % 16, y % 8);
            let stone_id_x = (x + offset) / 16;
            let jx = (rand(tile, stone_id_x, row, 2493) - 0.5) * 3.0;
            let jy = (rand(tile, stone_id_x, row, 2494) - 0.5) * 1.6;
            let rx = 6.6 + rand(tile, stone_id_x, row, 2495) * 1.8;
            let (dx, dy) = ((lx as f32 - 7.5 - jx) / rx, (ly as f32 - 3.5 - jy) / 3.5);
            let d = (dx * dx + dy * dy).sqrt() + (fbm(tile, x, y, 2496) - 0.5) * 0.22;
            let tone = 0.85 + rand(tile, stone_id_x, row, 2500) * 0.3;
            let mut c = if d > 0.92 {
                rgb(0x3a, 0x3b, 0x3e) // rejunte
            } else {
                let base = surface(tile, x, y, STONE_DARK, STONE_BASE, STONE_LIGHT, 2507);
                // Luz no alto-esquerda da pedra, sombra embaixo.
                let light = 1.0 - dy * 0.16 - dx * 0.08;
                [base[0] * tone * light, base[1] * tone * light, base[2] * tone * light]
            };
            if tile_real == TILE_MOSSY_COBBLESTONE {
                let moss = fbm(tile, x, y, 2514);
                if moss > 0.52 {
                    c = mix(c, mix(GRASS_DARK, GRASS_BASE, moss), (moss - 0.52) * 1.7);
                }
            }
            rgba(c, 255)
        }
        TILE_DEEPSLATE => rgba(deepslate_color(tile, x, y), 255),
        TILE_GRAVEL => {
            // Pedrinhas 4px de tons terrosos com sombra na base de cada uma.
            let tones = [
                rgb(0x8a, 0x7d, 0x72),
                rgb(0x74, 0x6c, 0x68),
                rgb(0x99, 0x89, 0x76),
                rgb(0x7d, 0x6e, 0x60),
                rgb(0x6b, 0x64, 0x66),
            ];
            let t = tones[(rand(tile, x / 4, y / 4, 2700) * 5.0) as usize % 5];
            let mut c = surface(tile, x, y, [t[0] * 0.75, t[1] * 0.75, t[2] * 0.75], t, [t[0] * 1.18, t[1] * 1.18, t[2] * 1.18], 2707);
            if y % 4 == 3 || x % 4 == 3 {
                c = mix(c, rgb(0x4c, 0x44, 0x3e), 0.45);
            }
            rgba(c, 255)
        }
        TILE_COAL_ORE => rgba(ore_color32(tile, x, y, rgb(0x1c, 0x1c, 0x20), rgb(0x2e, 0x2e, 0x33), rgb(0x4a, 0x4a, 0x52)), 255),
        TILE_COPPER_ORE => rgba(ore_color32(tile, x, y, rgb(0x8a, 0x4f, 0x30), rgb(0xb0, 0x6c, 0x44), rgb(0xd0, 0x8f, 0x5e)), 255),
        TILE_IRON_ORE => rgba(ore_color32(tile, x, y, rgb(0x9a, 0x7a, 0x5e), rgb(0xbd, 0x9a, 0x7c), rgb(0xd8, 0xba, 0x9a)), 255),
        TILE_GOLD_ORE => rgba(ore_color32(tile, x, y, rgb(0xa8, 0x7a, 0x24), rgb(0xd0, 0xa0, 0x34), rgb(0xec, 0xc2, 0x58)), 255),
        TILE_LAPIS_ORE => rgba(ore_color32(tile, x, y, rgb(0x24, 0x38, 0x78), rgb(0x33, 0x50, 0x9e), rgb(0x4d, 0x6c, 0xb8)), 255),
        TILE_REDSTONE_ORE => rgba(ore_color32(tile, x, y, rgb(0x7e, 0x1f, 0x1a), rgb(0xa8, 0x2c, 0x24), rgb(0xc8, 0x44, 0x36)), 255),
        TILE_DIAMOND_ORE => rgba(ore_color32(tile, x, y, rgb(0x3f, 0x94, 0x90), rgb(0x5f, 0xb8, 0xb2), rgb(0x8f, 0xd8, 0xd2)), 255),
        // Esmeralda: verde vivo de gema (faceta clara quase lima),
        // legível tanto na pedra quanto na ardósia.
        TILE_EMERALD_ORE => rgba(ore_color32(tile, x, y, rgb(0x0d, 0x6e, 0x3a), rgb(0x17, 0xa8, 0x55), rgb(0x3f, 0xd9, 0x7a)), 255),
        // Variantes de ardósia: mesma paleta de veio da pedra sobre
        // os estratos escuros. Carvão clareia a faceta (senão some
        // no fundo): aglomerado quase preto com brilho grafite.
        TILE_DEEPSLATE_COAL_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0x0a, 0x0a, 0x0c), rgb(0x1e, 0x1e, 0x24), rgb(0x55, 0x55, 0x5f)), 255),
        TILE_DEEPSLATE_COPPER_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0x8a, 0x4f, 0x30), rgb(0xb0, 0x6c, 0x44), rgb(0xd0, 0x8f, 0x5e)), 255),
        TILE_DEEPSLATE_IRON_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0x9a, 0x7a, 0x5e), rgb(0xbd, 0x9a, 0x7c), rgb(0xd8, 0xba, 0x9a)), 255),
        TILE_DEEPSLATE_GOLD_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0xa8, 0x7a, 0x24), rgb(0xd0, 0xa0, 0x34), rgb(0xec, 0xc2, 0x58)), 255),
        TILE_DEEPSLATE_LAPIS_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0x24, 0x38, 0x78), rgb(0x33, 0x50, 0x9e), rgb(0x4d, 0x6c, 0xb8)), 255),
        TILE_DEEPSLATE_REDSTONE_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0x7e, 0x1f, 0x1a), rgb(0xa8, 0x2c, 0x24), rgb(0xc8, 0x44, 0x36)), 255),
        TILE_DEEPSLATE_DIAMOND_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0x3f, 0x94, 0x90), rgb(0x5f, 0xb8, 0xb2), rgb(0x8f, 0xd8, 0xd2)), 255),
        TILE_DEEPSLATE_EMERALD_ORE => rgba(deepslate_ore_color32(tile, x, y, rgb(0x0d, 0x6e, 0x3a), rgb(0x17, 0xa8, 0x55), rgb(0x3f, 0xd9, 0x7a)), 255),
        TILE_QUARTZ_ORE => {
            // Cristais claros encravados na rocha infernal.
            let mut c = surface(tile, x, y, rgb(0x4d, 0x1f, 0x1a), rgb(0x66, 0x2b, 0x22), rgb(0x7d, 0x38, 0x2c), 2800);
            let cell = vnoise(tile, x, y, 8, 8, 2807);
            if cell > 0.74 && rand(tile, x, y, 2814) > 0.35 {
                c = ramp3(rand(tile, x / 2, y / 2, 2821), rgb(0xcf, 0xc2, 0xae), rgb(0xe6, 0xdc, 0xc8), rgb(0xf4, 0xee, 0xe0));
            }
            rgba(c, 255)
        }
        TILE_LAVA => {
            // Crosta escura rachada; lava viva nas fendas, quente no meio.
            let crust = fbm(tile, x, y, 2900);
            let crack = (fbm(tile, x, y, 2907) - 0.5).abs();
            let c = if crack < 0.045 {
                // Fenda de lava: centro amarelo, borda laranja.
                if crack < 0.018 {
                    ramp3(crust, rgb(0xe8, 0x8a, 0x2a), rgb(0xf2, 0xa8, 0x3c), rgb(0xf7, 0xc6, 0x5c))
                } else {
                    rgb(0xd9, 0x5d, 0x1e)
                }
            } else if crust > 0.72 {
                // Lago de lava onde a crosta é fina.
                ramp3(crust, rgb(0xc9, 0x4e, 0x18), rgb(0xe0, 0x6e, 0x24), rgb(0xf2, 0xa0, 0x3c))
            } else {
                surface(tile, x, y, rgb(0x2e, 0x1a, 0x16), rgb(0x45, 0x26, 0x1e), rgb(0x5c, 0x34, 0x26), 2914)
            };
            rgba(c, 255)
        }
        TILE_TORCH | TILE_REDSTONE_TORCH => {
            // Cabo de madeira e chama em gota (fundo transparente).
            let red = tile_real == TILE_REDSTONE_TORCH;
            let (dx, dy) = ((x as f32 - 15.5) / 5.0, (y as f32 - 8.0) / 7.0);
            if dx * dx + dy * dy < 1.0 && y < 16 {
                let core = dx * dx + ((y as f32 - 9.0) / 4.5).powi(2) < 0.35;
                let c = if red {
                    if core { rgb(0xe8, 0x6a, 0x58) } else { rgb(0xb0, 0x2c, 0x24) }
                } else if core {
                    rgb(0xf7, 0xd8, 0x7a)
                } else {
                    rgb(0xe0, 0x7e, 0x28)
                };
                return rgba(c, 255);
            }
            if (14..=17).contains(&x) && y >= 13 {
                return rgba(bark_color(tile, x, y, rgb(0x46, 0x32, 0x1d), rgb(0x6b, 0x4e, 0x2e), rgb(0x85, 0x64, 0x3c)), 255);
            }
            [0, 0, 0, 0]
        }
        TILE_SMOOTH_STONE => {
            let mut c = surface(tile, x, y, rgb(0x7e, 0x7f, 0x84), rgb(0x8f, 0x90, 0x95), rgb(0xa0, 0xa1, 0xa6), 3000);
            // Bisel: luz em cima/esquerda, sombra embaixo/direita.
            if y < 2 || x < 2 {
                c = mix(c, rgb(0xa8, 0xa9, 0xae), 0.6);
            } else if y > 29 || x > 29 {
                c = mix(c, rgb(0x6e, 0x6f, 0x74), 0.6);
            }
            rgba(c, 255)
        }
        TILE_FARMLAND_TOP => {
            // Sulcos úmidos paralelos com torrões nas cristas.
            let groove = x % 8 >= 6;
            let c = if groove {
                surface(tile, x, y, rgb(0x33, 0x20, 0x12), rgb(0x45, 0x2d, 0x19), rgb(0x55, 0x3a, 0x22), 3100)
            } else {
                surface(tile, x, y, rgb(0x4d, 0x33, 0x1e), rgb(0x63, 0x44, 0x2a), rgb(0x78, 0x56, 0x38), 3107)
            };
            rgba(c, 255)
        }
        TILE_FARMLAND_SIDE => {
            if y < 8 {
                rgba(surface(tile, x, y, rgb(0x45, 0x2d, 0x19), rgb(0x5c, 0x3e, 0x25), rgb(0x70, 0x4f, 0x32), 3200), 255)
            } else {
                rgba(dirt_color(tile, x, y), 255)
            }
        }
        TILE_DIRT_PATH => {
            let mut c = surface(tile, x, y, rgb(0x8a, 0x6f, 0x4c), rgb(0xa3, 0x86, 0x5c), rgb(0xb8, 0x9c, 0x70), 3300);
            if rand(tile, x, y, 3307) > 0.96 {
                c = rgb(0x8d, 0x82, 0x74); // pedrinha
            }
            if x <= 1 || x >= 30 || y <= 1 || y >= 30 {
                // Borda de terra mais escura e úmida, sem verde: a
                // franja de grama desenhava uma grade entre os blocos
                // do caminho/praça (foto do David).
                c = mix(c, rgb(0x6e, 0x55, 0x38), 0.45);
            }
            rgba(c, 255)
        }
        TILE_SNOW => {
            let mut c = surface(tile, x, y, rgb(0xd8, 0xe2, 0xec), rgb(0xe8, 0xee, 0xf4), rgb(0xf4, 0xf7, 0xfa), 3400);
            if rand(tile, x, y, 3407) > 0.992 {
                c = rgb(0xff, 0xff, 0xff); // cristal cintilando
            }
            rgba(c, 255)
        }
        TILE_ICE => {
            let mut c = surface(tile, x, y, rgb(0x7f, 0xa8, 0xc4), rgb(0x97, 0xbc, 0xd4), rgb(0xb2, 0xcf, 0xe2), 3500);
            // Rachaduras internas claras e bolhas presas.
            let crack = (fbm(tile, x, y, 3507) - 0.5).abs();
            if crack < 0.02 {
                c = mix(c, rgb(0xdc, 0xea, 0xf2), 0.7);
            }
            if rand(tile, x, y, 3514) > 0.985 {
                c = rgb(0xe2, 0xee, 0xf4);
            }
            rgba(c, 255)
        }
        TILE_CACTUS_SIDE => {
            // Costelas verticais arredondadas (sulco escuro, crista
            // clara), areolas claras com espinhos em cruz e leve
            // clareamento subindo — volume de planta suculenta, não
            // painel verde liso.
            let rib = (x % 8) as f32 / 8.0;
            let round = (rib * std::f32::consts::PI).sin();
            let mut c = ramp3(round, rgb(0x24, 0x4e, 0x28), rgb(0x38, 0x6e, 0x38), rgb(0x52, 0x94, 0x4c));
            if x % 8 == 0 {
                c = mix(c, rgb(0x1c, 0x3e, 0x20), 0.75); // fundo do sulco
            }
            let up = 1.0 - y as f32 / 31.0;
            c = mix(c, rgb(0x5c, 0xa0, 0x52), up * 0.18);
            // Areola na crista a cada 8px, desencontrada por costela.
            let ay = (y + (x / 8) * 3) % 8;
            if x % 8 == 4 && ay == 3 {
                c = rgb(0xe6, 0xe2, 0xc8); // areola
            } else if ((x % 8 == 3 || x % 8 == 5) && ay == 3) || (x % 8 == 4 && (ay == 2 || ay == 4)) {
                c = mix(c, rgb(0xd8, 0xdc, 0xc4), 0.8); // espinhos
            }
            let fine = 0.95 + rand(tile, x, y, 3600) * 0.10;
            rgba([c[0] * fine, c[1] * fine, c[2] * fine], 255)
        }
        TILE_CACTUS_TOP => {
            // Topo radial: costelas saindo do centro claro (crescimento
            // novo), borda escura e areolas no anel externo.
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let dist = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx);
            let rib = (ang * 4.0).sin().abs();
            let mut c = ramp3(rib, rgb(0x2c, 0x5c, 0x30), rgb(0x3d, 0x74, 0x3e), rgb(0x55, 0x9a, 0x50));
            if dist < 5.0 {
                c = mix(c, rgb(0x74, 0xb4, 0x5e), 0.65 * (1.0 - dist / 5.0));
            }
            if dist > 13.0 {
                c = mix(c, rgb(0x20, 0x42, 0x24), 0.75);
            }
            if (x % 8 == 4) && (y % 8 == 4) && dist > 8.0 {
                c = rgb(0xe6, 0xe2, 0xc8);
            }
            rgba(c, 255)
        }
        TILE_SANDSTONE_SIDE => {
            let mut c = surface(tile, x, y, rgb(0xc2, 0xae, 0x82), rgb(0xd4, 0xc2, 0x94), rgb(0xe2, 0xd2, 0xa6), 3800);
            if y < 3 || y > 28 {
                c = mix(c, rgb(0xb8, 0xa2, 0x74), 0.55); // faixa de topo/base
            } else if y == 15 || y == 16 {
                c = mix(c, rgb(0xb8, 0xa2, 0x74), 0.4); // linha entalhada
            }
            rgba(c, 255)
        }
        TILE_SANDSTONE_TOP => {
            let mut c = surface(tile, x, y, rgb(0xc9, 0xb6, 0x88), rgb(0xd9, 0xc8, 0x9c), rgb(0xe6, 0xd6, 0xae), 3900);
            let border = x < 3 || y < 3 || x > 28 || y > 28;
            let inner = x == 5 || y == 5 || x == 26 || y == 26;
            if border || inner {
                c = mix(c, rgb(0xb8, 0xa2, 0x74), 0.5);
            }
            rgba(c, 255)
        }
        TILE_STONE_BRICKS | TILE_INFERNAL_BRICKS => {
            let (dark, base, light) = if tile_real == TILE_STONE_BRICKS {
                (STONE_DARK, STONE_BASE, STONE_LIGHT)
            } else {
                (rgb(0x3d, 0x20, 0x1e), rgb(0x52, 0x2c, 0x28), rgb(0x66, 0x3a, 0x34))
            };
            let row = y / 8;
            let offset = if row % 2 == 0 { 0 } else { 8 };
            if y % 8 == 7 || (x + offset) % 16 == 15 {
                return rgba(mix(dark, base, 0.2), 255); // argamassa
            }
            let tone = 0.88 + rand(tile, (x + offset) / 16, row, 4000) * 0.24;
            let mut c = surface(tile, x, y, dark, base, light, 4007);
            if y % 8 == 0 {
                c = mix(c, light, 0.4);
            }
            rgba([c[0] * tone, c[1] * tone, c[2] * tone], 255)
        }
        TILE_OBSIDIAN => {
            let mut c = surface(tile, x, y, rgb(0x18, 0x12, 0x2c), rgb(0x26, 0x1c, 0x42), rgb(0x36, 0x2a, 0x58), 4100);
            if rand(tile, x, y, 4107) > 0.985 {
                c = rgb(0x6a, 0x55, 0x9e); // brilho vítreo
            }
            rgba(c, 255)
        }
        TILE_NETHERRACK => {
            let mut c = surface(tile, x, y, rgb(0x4d, 0x1f, 0x1a), rgb(0x66, 0x2b, 0x22), rgb(0x7d, 0x38, 0x2c), 4200);
            if rand(tile, x, y, 4207) > 0.97 {
                c = rgb(0x8f, 0x46, 0x34);
            }
            rgba(c, 255)
        }
        TILE_GLOWSTONE => {
            // Células douradas com juntas escuras e núcleo quente.
            if x % 8 == 7 || y % 8 == 7 {
                return rgba(rgb(0x6e, 0x48, 0x20), 255);
            }
            let cell = rand(tile, x / 8, y / 8, 4300);
            let (lx, ly) = ((x % 8) as f32 - 3.5, (y % 8) as f32 - 3.5);
            let center = 1.0 - (lx * lx + ly * ly).sqrt() / 5.0;
            let c = ramp3((cell * 0.6 + center * 0.55).clamp(0.0, 1.0), rgb(0xb8, 0x7a, 0x30), rgb(0xd9, 0xa0, 0x44), rgb(0xf2, 0xc6, 0x6e));
            rgba(c, 255)
        }
        TILE_SOUL_SAND => {
            let mut c = surface(tile, x, y, rgb(0x4a, 0x3c, 0x30), rgb(0x5e, 0x4d, 0x3d), rgb(0x71, 0x5f, 0x4c), 4400);
            // Rostos vagos: dois olhos e boca em sombra, bem discretos.
            let face = ((8..=10).contains(&x) || (21..=23).contains(&x)) && (10..=14).contains(&y)
                || (13..=18).contains(&x) && (20..=24).contains(&y);
            if face {
                c = mix(c, rgb(0x33, 0x28, 0x20), 0.65);
            }
            rgba(c, 255)
        }
        TILE_MAGMA => {
            // Crosta escura com brasa nas fendas (parente da lava, mais fria).
            let crack = (fbm(tile, x, y, 4500) - 0.5).abs();
            let c = if crack < 0.05 {
                ramp3(1.0 - crack * 10.0, rgb(0xa8, 0x3c, 0x14), rgb(0xd9, 0x5d, 0x1e), rgb(0xf2, 0xa0, 0x3c))
            } else {
                surface(tile, x, y, rgb(0x2c, 0x1a, 0x14), rgb(0x42, 0x26, 0x1c), rgb(0x55, 0x34, 0x26), 4507)
            };
            rgba(c, 255)
        }
        TILE_WOOL => rgba(wool_color(tile, x, y), 255),
        TILE_SHEEP_FACE => {
            // Lã em volta, rosto cinza-marrom, olhos com branco, focinho.
            let face = (9..=22).contains(&x) && (10..=29).contains(&y);
            if !face {
                return rgba(wool_color(tile, x, y), 255);
            }
            if ((11..=14).contains(&x) || (17..=20).contains(&x)) && (15..=18).contains(&y) {
                // Olho: branco com pupila escura.
                let pupil = (12..=13).contains(&x) || (18..=19).contains(&x);
                return rgba(if pupil { rgb(0x22, 0x1e, 0x1c) } else { rgb(0xf0, 0xec, 0xe2) }, 255);
            }
            if (14..=17).contains(&x) && (24..=27).contains(&y) {
                return rgba(rgb(0x6e, 0x5c, 0x52), 255); // focinho
            }
            if x == 15 || x == 16 {
                if y >= 27 {
                    return rgba(rgb(0x4c, 0x3e, 0x36), 255); // boca
                }
            }
            rgba(surface(tile, x, y, rgb(0x7a, 0x68, 0x5c), rgb(0x8f, 0x7d, 0x6e), rgb(0xa3, 0x91, 0x80), 4600), 255)
        }
        TILE_PIG => {
            let mut c = surface(tile, x, y, rgb(0xc4, 0x84, 0x7a), rgb(0xd6, 0x9a, 0x8c), rgb(0xe4, 0xae, 0xa0), 4700);
            if fbm(tile, x, y, 4707) > 0.72 {
                c = mix(c, rgb(0xba, 0x7c, 0x72), 0.5); // mancha da pele
            }
            rgba(c, 255)
        }
        TILE_PIG_FACE => {
            // Orelhas, olhos com branco e focinho oval com narinas.
            if y < 6 && (x < 8 || x > 23) {
                return rgba(surface(tile, x, y, rgb(0xa8, 0x6a, 0x62), rgb(0xba, 0x7c, 0x72), rgb(0xc9, 0x8c, 0x80), 4800), 255);
            }
            if ((7..=10).contains(&x) || (21..=24).contains(&x)) && (11..=15).contains(&y) {
                let pupil = (8..=9).contains(&x) || (22..=23).contains(&x);
                return rgba(if pupil { rgb(0x26, 0x1e, 0x1c) } else { rgb(0xf2, 0xee, 0xe6) }, 255);
            }
            let (dx, dy) = ((x as f32 - 15.5) / 7.0, (y as f32 - 22.0) / 5.0);
            if dx * dx + dy * dy < 1.0 {
                if ((12..=13).contains(&x) || (18..=19).contains(&x)) && (20..=24).contains(&y) {
                    return rgba(rgb(0x9a, 0x5c, 0x56), 255); // narina
                }
                return rgba(surface(tile, x, y, rgb(0xd0, 0x8e, 0x84), rgb(0xde, 0xa2, 0x96), rgb(0xe8, 0xb4, 0xa8), 4807), 255);
            }
            rgba(surface(tile, x, y, rgb(0xc4, 0x84, 0x7a), rgb(0xd6, 0x9a, 0x8c), rgb(0xe4, 0xae, 0xa0), 4814), 255)
        }
        TILE_ZOMBIE_SKIN => {
            let mut c = surface(tile, x, y, rgb(0x4d, 0x66, 0x44), rgb(0x5f, 0x7d, 0x52), rgb(0x72, 0x92, 0x60), 4900);
            if fbm(tile, x, y, 4907) > 0.74 {
                c = mix(c, rgb(0x42, 0x54, 0x3a), 0.55); // mancha de decomposição
            }
            rgba(c, 255)
        }
        TILE_ZOMBIE_SHIRT => {
            let mut c = surface(tile, x, y, rgb(0x2c, 0x55, 0x56), rgb(0x38, 0x6a, 0x6a), rgb(0x46, 0x7e, 0x7c), 5000);
            if y < 3 {
                c = mix(c, rgb(0x24, 0x44, 0x46), 0.7); // gola
            }
            if fbm(tile, x, y, 5007) > 0.78 {
                c = mix(c, rgb(0x4d, 0x66, 0x44), 0.6); // rasgo mostrando pele
            }
            rgba(c, 255)
        }
        TILE_ZOMBIE_PANTS => {
            let mut c = surface(tile, x, y, rgb(0x30, 0x38, 0x5e), rgb(0x3d, 0x48, 0x72), rgb(0x4c, 0x58, 0x86), 5100);
            if x == 15 || x == 16 {
                c = mix(c, rgb(0x28, 0x30, 0x4e), 0.6); // costura central
            }
            rgba(c, 255)
        }
        TILE_TALL_GRASS => blades_pixel(
            tile, x, y, 9, 2, 11,
            rgb(0x2c, 0x4e, 0x24), GRASS_BASE, rgb(0x7f, 0xae, 0x56), 8200,
        ),
        TILE_DEAD_BUSH => dead_bush_pixel(tile, x, y),
        TILE_SUGAR_CANE => {
            // Três talos segmentados com volume cilíndrico e nós; o
            // desenho legado punha os talos fora da grade 16px e sobrava
            // um talo só, torto na esquerda.
            for (i, cx) in [7.0f32, 16.0, 25.0].iter().enumerate() {
                let dx = x as f32 + 0.5 - cx;
                if dx.abs() <= 2.3 {
                    let round = 1.0 - (dx / 2.3).abs();
                    let mut c = ramp3(round, rgb(0x5c, 0x7d, 0x3a), rgb(0x82, 0xa5, 0x52), rgb(0xa8, 0xc4, 0x72));
                    let node = (y + i as i32 * 3) % 9;
                    if node == 8 {
                        c = mix(c, rgb(0x4e, 0x68, 0x30), 0.8); // nó
                    } else if node == 0 {
                        c = mix(c, rgb(0xb8, 0xd0, 0x86), 0.55); // anel claro
                    }
                    let fine = 0.95 + rand(tile, x, y, 8300) * 0.10;
                    return rgba([c[0] * fine, c[1] * fine, c[2] * fine], 255);
                }
            }
            // Folhas longas saindo dos nós, em diagonal.
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            if seg_dist(px, py, 16.0, 10.0, 3.0, 2.0) < 1.0
                || seg_dist(px, py, 16.0, 16.0, 29.0, 7.0) < 1.0
                || seg_dist(px, py, 7.0, 20.0, 1.0, 12.0) < 0.9
            {
                return rgba(mix(GRASS_BASE, rgb(0x8f, 0xb8, 0x5e), 0.5), 255);
            }
            [0, 0, 0, 0]
        }
        TILE_FLOWER => {
            // Cinco pétalas com gradiente e veio, centro dourado com
            // pontinhos, caule curvo e duas folhas — silhueta de flor,
            // não disco rosa sobre palito.
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (px - 16.0, py - 10.0);
            let r = (dx * dx + dy * dy).sqrt();
            if r < 3.1 {
                let dot = rand(tile, x, y, 8400) > 0.72;
                return rgba(if dot { rgb(0xb8, 0x7d, 0x22) } else { rgb(0xe0, 0xb0, 0x38) }, 255);
            }
            let theta = dy.atan2(dx);
            let petal_edge = 6.9 + 1.9 * (5.0 * theta + 1.57).cos();
            if r < petal_edge {
                let t = ((r - 3.0) / 5.5).clamp(0.0, 1.0);
                let mut c = mix(rgb(0xa8, 0x3e, 0x52), rgb(0xe8, 0x8a, 0x96), t);
                if (5.0 * theta + 1.57).cos() > 0.93 {
                    c = mix(c, rgb(0xf4, 0xb8, 0xc0), 0.6); // veio da pétala
                }
                return rgba(c, 255);
            }
            if seg_dist(px, py, 16.0, 13.0, 15.0, 31.5) < 1.15 {
                return rgba(mix(GRASS_DARK, GRASS_BASE, 0.4), 255);
            }
            if seg_dist(px, py, 15.5, 24.0, 7.0, 19.5) < 2.0
                || seg_dist(px, py, 15.5, 27.5, 24.0, 23.5) < 2.0
            {
                let c = mix(GRASS_DARK, rgb(0x5c, 0x8a, 0x42), rand(tile, x, y, 8401) * 0.5);
                return rgba(c, 255);
            }
            [0, 0, 0, 0]
        }
        TILE_SAPLING => {
            // Tronquinho com galhos e três cachos de folhas (topo claro,
            // laterais em sombra): muda com volume, não pirulito verde.
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            for (cx, cy, r, light) in [
                (16.0f32, 8.5f32, 8.0f32, 1.0f32),
                (8.5, 14.5, 6.0, 0.8),
                (23.5, 14.5, 6.0, 0.88),
            ] {
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                let edge = r + (vnoise(tile, x, y, 8, 8, 8500) - 0.5) * 3.0;
                if d < edge {
                    let px_leaf = leaves_pixel(
                        tile, x, y,
                        rgb(0x2c, 0x4f, 0x22), rgb(0x3f, 0x6b, 0x2f), rgb(0x63, 0x96, 0x48),
                        0.35,
                    );
                    if px_leaf[3] == 0 {
                        return px_leaf;
                    }
                    return rgba(
                        [
                            px_leaf[0] as f32 / 255.0 * light,
                            px_leaf[1] as f32 / 255.0 * light,
                            px_leaf[2] as f32 / 255.0 * light,
                        ],
                        255,
                    );
                }
            }
            if seg_dist(px, py, 16.0, 31.5, 16.0, 15.0) < 1.5
                || seg_dist(px, py, 16.0, 20.0, 10.0, 14.0) < 1.0
                || seg_dist(px, py, 16.0, 19.0, 22.0, 13.0) < 1.0
            {
                return rgba(bark_color(tile, x, y, rgb(0x46, 0x32, 0x1d), rgb(0x6b, 0x4e, 0x2e), rgb(0x85, 0x64, 0x3c)), 255);
            }
            [0, 0, 0, 0]
        }
        TILE_WHEAT_0 | TILE_WHEAT_1 | TILE_WHEAT_2 | TILE_WHEAT_3 => {
            // Trigo por estágio: tufo que cresce; maduro ganha espiga
            // dourada larga com grãos em chevron sobre o talo.
            let stage = (tile_real - TILE_WHEAT_0) as i32;
            let (dark, base, light) = match stage {
                3 => (rgb(0x8a, 0x6a, 0x2c), rgb(0xc4, 0x9c, 0x48), rgb(0xe4, 0xc6, 0x72)),
                2 => (rgb(0x5c, 0x6e, 0x30), rgb(0x9c, 0xa8, 0x4c), rgb(0xd8, 0xc4, 0x74)),
                _ => (GRASS_DARK, GRASS_BASE, rgb(0x7f, 0xae, 0x56)),
            };
            let top_min = 22 - stage * 6;
            let px_blade = blades_pixel(tile, x, y, 7, top_min, 4, dark, base, light, 8600);
            if stage >= 2 && px_blade[3] > 0 && y < top_min + 9 {
                // Grãos: listras diagonais claras/escuras na espiga.
                let grain = (x + y) % 3 == 0;
                return rgba(if grain { light } else { base }, 255);
            }
            px_blade
        }
        TILE_NETHER_WART_0 | TILE_NETHER_WART_1 | TILE_NETHER_WART_2 | TILE_NETHER_WART_3 => {
            let stage = (tile_real - TILE_NETHER_WART_0) as i32;
            blades_pixel(
                tile, x, y, 7, 22 - stage * 5, 4,
                rgb(0x4e, 0x14, 0x18), rgb(0x8a, 0x28, 0x2c), rgb(0xc4, 0x4a, 0x44), 8700,
            )
        }
        TILE_CARROT_0 | TILE_CARROT_1 | TILE_CARROT_2 | TILE_CARROT_3 => {
            let stage = (tile_real - TILE_CARROT_0) as i32;
            let px_blade = blades_pixel(
                tile, x, y, 7, 20 - stage * 4, 4,
                GRASS_DARK, GRASS_BASE, rgb(0x7f, 0xae, 0x56), 8800,
            );
            // Ombro laranja da cenoura aparecendo na terra no estágio final.
            if stage == 3 && (14..=17).contains(&x) && y >= 29 {
                let c = if x == 14 { rgb(0xb8, 0x58, 0x20) } else { rgb(0xd8, 0x72, 0x28) };
                return rgba(c, 255);
            }
            px_blade
        }
        TILE_MELON_STEM_0 | TILE_MELON_STEM_1 | TILE_MELON_STEM_2 | TILE_MELON_STEM_3 => {
            let stage = (tile_real - TILE_MELON_STEM_0) as i32;
            blades_pixel(
                tile, x, y, 6, 20 - stage * 4, 4,
                rgb(0x2c, 0x52, 0x26), rgb(0x4c, 0x7d, 0x38), rgb(0x74, 0xa8, 0x52), 8900,
            )
        }
        TILE_INFERNAL_FUNGUS => {
            // Cogumelo infernal: chapéu largo vermelho com brilho,
            // haste clara e lamelas em sombra.
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let cap = ((px - 16.0) / 11.0).powi(2) + ((py - 13.0) / 7.5).powi(2);
            if cap < 1.0 && py < 15.0 {
                let glow = (1.0 - cap).clamp(0.0, 1.0);
                let mut c = mix(rgb(0x7d, 0x22, 0x26), rgb(0xc4, 0x44, 0x3a), glow);
                if rand(tile, x, y, 8950) > 0.9 {
                    c = mix(c, rgb(0xe8, 0x8a, 0x5c), 0.7);
                }
                return rgba(c, 255);
            }
            if (13..=18).contains(&x) && (14..=31).contains(&y) {
                let shade = if x <= 14 { 0.75 } else if x >= 17 { 0.9 } else { 1.05 };
                let c = rgb(0xc4, 0xa8, 0x8a);
                return rgba([c[0] * shade, c[1] * shade, c[2] * shade], 255);
            }
            [0, 0, 0, 0]
        }
        TILE_VOID_STONE => {
            // Pedra pálida da ilha final: manchas frias e poros.
            let mut c = surface(tile, x, y, rgb(0xb0, 0xac, 0x88), rgb(0xc4, 0xc0, 0x9c), rgb(0xd6, 0xd2, 0xb2), 7000);
            if fbm(tile, x, y, 7007) > 0.70 {
                c = mix(c, rgb(0x9c, 0x98, 0x78), 0.55);
            }
            if rand(tile, x, y, 7014) > 0.97 {
                c = rgb(0x8a, 0x86, 0x68);
            }
            rgba(c, 255)
        }
        TILE_CRACK_0 => crack_pixel(0, x, y),
        TILE_CRACK_1 => crack_pixel(1, x, y),
        TILE_CRACK_2 => crack_pixel(2, x, y),
        TILE_CRACK_3 => crack_pixel(3, x, y),
        // Faces de modelo (v-modelos-bloco): desenho próprio simples e
        // legível; com pacote externo, a textura real sobrescreve.
        TILE_FURNACE_SIDE | TILE_PISTON_BOTTOM | TILE_PISTON_INNER => {
            let mut c = stone_color(tile, x, y, rgb(0x3d, 0x3d, 0x40), rgb(0x5c, 0x5c, 0x60), rgb(0x78, 0x78, 0x7c));
            if x == 0 || y == 0 || x == 31 || y == 31 {
                c = mix(c, rgb(0x2e, 0x2e, 0x30), 0.55);
            }
            rgba(c, 255)
        }
        TILE_CRAFTING_TABLE_FRONT | TILE_LECTERN_FRONT | TILE_LECTERN_BASE => {
            let mut c = planks_color(tile, x, y, rgb(0x5e, 0x44, 0x26), rgb(0x8a, 0x68, 0x3e), rgb(0xa8, 0x84, 0x52));
            // Grade de ferramentas / moldura: linhas escuras centrais.
            if (x == 10 || x == 21 || y == 10 || y == 21) && (6..=25).contains(&x) && (6..=25).contains(&y) {
                c = mix(c, rgb(0x3d, 0x2a, 0x16), 0.6);
            }
            rgba(c, 255)
        }
        TILE_LECTERN_TOP => {
            // Livro aberto sobre a mesa inclinada.
            let mut c = planks_color(tile, x, y, rgb(0x5e, 0x44, 0x26), rgb(0x8a, 0x68, 0x3e), rgb(0xa8, 0x84, 0x52));
            if (5..=26).contains(&x) && (7..=24).contains(&y) {
                c = if x == 15 || x == 16 { rgb(0xc9, 0xb8, 0x96) } else { rgb(0xe8, 0xdd, 0xc4) };
                if y % 4 == 0 && x != 15 && x != 16 {
                    c = mix(c, rgb(0x8a, 0x7a, 0x5e), 0.5);
                }
            }
            rgba(c, 255)
        }
        TILE_COMPOSTER_BOTTOM => rgba(planks_color(tile, x, y, rgb(0x4a, 0x36, 0x1e), rgb(0x6e, 0x52, 0x30), rgb(0x88, 0x68, 0x40)), 255),
        TILE_COMPOSTER_COMPOST => {
            let mut c = surface(tile, x, y, rgb(0x2e, 0x24, 0x14), rgb(0x4a, 0x3a, 0x20), rgb(0x63, 0x52, 0x30), 9100);
            if rand(tile, x, y, 9107) > 0.93 {
                c = rgb(0x5c, 0x7a, 0x34); // resto de planta
            }
            rgba(c, 255)
        }
        TILE_HOPPER_TOP | TILE_HOPPER_INSIDE | TILE_CAULDRON_INNER | TILE_CAULDRON_BOTTOM => {
            let mut c = surface(tile, x, y, rgb(0x26, 0x26, 0x2a), rgb(0x3d, 0x3d, 0x42), rgb(0x55, 0x55, 0x5c), 9200);
            if x == 0 || y == 0 || x == 31 || y == 31 {
                c = mix(c, rgb(0x6a, 0x6a, 0x72), 0.5);
            }
            rgba(c, 255)
        }
        TILE_GRINDSTONE_PIVOT | TILE_GRINDSTONE_ROUND => {
            let mut c = stone_color(tile, x, y, rgb(0x4a, 0x4a, 0x4e), rgb(0x6e, 0x6e, 0x72), rgb(0x8c, 0x8c, 0x90));
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            if (dx * dx + dy * dy).sqrt() < 3.5 {
                c = rgb(0x33, 0x33, 0x36);
            }
            rgba(c, 255)
        }
        TILE_BREWING_STAND_SIDE => {
            // Haste central com braços (sprite recortado, cutout).
            let stem = (14..=17).contains(&x) && y >= 4;
            let arms = (6..=25).contains(&x) && (8..=10).contains(&y);
            let base = (4..=27).contains(&x) && y >= 28;
            if stem || arms || base {
                rgba(surface(tile, x, y, rgb(0x6e, 0x5a, 0x2e), rgb(0x9a, 0x80, 0x42), rgb(0xc2, 0xa4, 0x5c), 9300), 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_ENCHANTING_TABLE_BOTTOM => rgba(surface(tile, x, y, rgb(0x14, 0x10, 0x1e), rgb(0x24, 0x1c, 0x36), rgb(0x36, 0x2c, 0x4e), 9400), 255),
        TILE_CACTUS_BOTTOM => rgba(surface(tile, x, y, rgb(0x2e, 0x5e, 0x2a), rgb(0x3f, 0x7a, 0x36), rgb(0x52, 0x94, 0x44), 9500), 255),
        TILE_DIRT_PATH_SIDE => {
            if y < 4 {
                rgba(surface(tile, x, y, rgb(0x7a, 0x68, 0x44), rgb(0x9a, 0x86, 0x5a), rgb(0xb5, 0xa0, 0x72), 9600), 255)
            } else {
                rgba(dirt_color(tile, x, y), 255)
            }
        }
        TILE_FARMLAND_DRY => {
            let mut c = dirt_color(tile, x, y);
            if x % 8 < 2 {
                c = mix(c, rgb(0x2e, 0x20, 0x12), 0.55); // sulco
            }
            rgba(c, 255)
        }
        TILE_REDSTONE_TORCH_OFF => {
            // Tocha apagada: cabo de madeira e cabeça escura sem brilho.
            let head = (12..=19).contains(&x) && (4..=12).contains(&y);
            let stick = (14..=17).contains(&x) && y > 12;
            if head {
                rgba(surface(tile, x, y, rgb(0x3d, 0x0f, 0x0c), rgb(0x5e, 0x18, 0x12), rgb(0x7a, 0x24, 0x1a), 9700), 255)
            } else if stick {
                rgba(planks_color(tile, x, y, rgb(0x5e, 0x44, 0x26), rgb(0x8a, 0x68, 0x3e), rgb(0xa8, 0x84, 0x52)), 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_CHIPPED_ANVIL_TOP | TILE_DAMAGED_ANVIL_TOP => {
            let mut c = surface(tile, x, y, rgb(0x2e, 0x2e, 0x33), rgb(0x45, 0x45, 0x4c), rgb(0x5e, 0x5e, 0x66), 9800);
            let cracks = if tile_real == TILE_DAMAGED_ANVIL_TOP { 0.86 } else { 0.93 };
            if rand(tile, x / 3, y / 3, 9807) > cracks {
                c = rgb(0x16, 0x16, 0x1a);
            }
            rgba(c, 255)
        }
        TILE_END_PORTAL_FRAME_TOP => {
            let mut c = surface(tile, x, y, rgb(0x3d, 0x52, 0x4a), rgb(0x55, 0x6e, 0x63), rgb(0x6e, 0x8a, 0x7d), 9900);
            if (11..=20).contains(&x) && (11..=20).contains(&y) {
                c = rgb(0x24, 0x33, 0x2e); // encaixe do olho
            }
            rgba(c, 255)
        }
        TILE_REDSTONE_DUST_LINE => {
            // Faixa central do fio (o tint de potência vem do vértice).
            if (12..=19).contains(&y) {
                rgba(surface(tile, x, y, rgb(0x7a, 0x14, 0x0c), rgb(0xa8, 0x1e, 0x12), rgb(0xc4, 0x2c, 0x1a), 9950), 255)
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_REDSTONE_DUST_OVERLAY => {
            // Brilho claro sobre o fio, esparso.
            if (13..=18).contains(&y) && rand(tile, x, y, 9960) > 0.72 {
                [255, 190, 170, 200]
            } else {
                [0, 0, 0, 0]
            }
        }
        TILE_PUMPKIN_STEM_0..=TILE_PUMPKIN_STEM_LAST => crop_pixel(tile,x,y,
            (tile_real-TILE_PUMPKIN_STEM_0) as i32,[0.41,0.60,0.23],[0.56,0.68,0.30]),
        TILE_PUMPKIN_SIDE | TILE_CARVED_PUMPKIN_FACE | TILE_JACK_FACE => {
            let (px,py)=(x/2,y/2);
            let eye = (4..=7).contains(&py) && matches!(px, 3..=5 | 10..=12)
                && (py>=6 || px==4 || px==11);
            let teeth = (10..=12).contains(&py) && (3..=12).contains(&px)
                && (py==11 || (px!=5 && px!=10));
            let nose=(8..=9).contains(&py)&&(7..=8).contains(&px);
            if tile_real!=TILE_PUMPKIN_SIDE && (eye||teeth||nose) {
                if tile_real==TILE_JACK_FACE {[255,221,120,255]}else{[49,22,9,255]}
            } else {
                let ridge=if matches!(px,0|3|7|11|15){0.72}else{0.97};
                shade([0.86,0.46,0.11],ridge+rand(tile,x,y,714)*0.11)
            }
        }
        TILE_PUMPKIN_TOP => {
            let (dx,dz)=((x-15).abs(),(y-15).abs());
            if dx<=2 && dz<=4 {shade([0.30,0.33,0.14],0.85+rand(tile,x,y,715)*0.18)}
            else {shade([0.81,0.43,0.09],0.85+((dx+dz)%5) as f32*0.05)}
        }
        TILE_SMOKER_SIDE => {
            // Caixa refratária com boca escura e duas barras de ferro.
            let (x, y) = (x / 2, y / 2);
            let mut p = stone_pixel(tile, x, y, [0.46, 0.39, 0.32]);
            if (3..13).contains(&x) && (7..14).contains(&y) {
                p = if y == 8 || y == 12 { [96, 100, 101, 255] } else { [29, 25, 23, 255] };
            }
            p
        }
        TILE_SMOKER_TOP => {
            let (x, y) = (x / 2, y / 2);
            let c = if (2..14).contains(&x) && (2..14).contains(&y) {
                [0.24, 0.23, 0.21]
            } else {
                [0.44, 0.37, 0.30]
            };
            stone_pixel(tile, x, y, c)
        }
        TILE_PUMPKIN_SEEDS => {
            let (px,py)=(x/2,y/2);
            if [(4,5),(11,6),(7,10),(10,12)].into_iter().any(|(a,b)|(a-px).abs()+2*(b-py).abs()<=2) {
                shade([0.73,0.66,0.38],0.86+rand(tile,x,y,716)*0.19)
            }else{[0;4]}
        }
        TILE_DARK_OAK_LOG_TOP => rgba(log_top_color(tile, x, y, rgb(0x59, 0x3c, 0x24), rgb(0x72, 0x50, 0x2e), rgb(0x85, 0x60, 0x3a), rgb(0x30, 0x22, 0x15)), 255),
        TILE_DARK_OAK_LEAVES => leaves_pixel(tile, x, y, rgb(0x20, 0x35, 0x19), rgb(0x34, 0x4f, 0x24), rgb(0x4a, 0x64, 0x32), 0.48),
        TILE_DARK_OAK_LOG_SIDE => rgba(bark_color(tile, x, y, rgb(0x2e, 0x20, 0x12), rgb(0x45, 0x32, 0x1e), rgb(0x5c, 0x44, 0x2a)), 255),
        t if (TILE_SMOOTH_BASALT_SIDE..=TILE_CAVERN_LAST).contains(&t) => {
            cavern_pixel(t, tile, x, y)
        }
        t if (TILE_BLACKSTONE..=TILE_SOUL_LANTERN).contains(&t) => {
            bastion_pixel(t, tile, x, y)
        }
        t if (TILE_PRISMARINE..=TILE_MONUMENT_LAST).contains(&t) => {
            monument_pixel(t, tile, x, y)
        }
        t if (TILE_IRON_BARS..=TILE_MINOR_LAST).contains(&t) => {
            minor_pixel(t, tile, x, y)
        }
        t if (TILE_DARK_OAK_PLANKS_MANSION..=TILE_MANSION_LAST).contains(&t) => {
            mansion_pixel(t, tile, x, y)
        }
        t if (TILE_CHISELED_SANDSTONE..=TILE_RESTANTES_LAST).contains(&t) => {
            restantes_pixel(t, tile, x, y)
        }
        t if (TILE_PALE_OAK_LOG_SIDE..=TILE_NEW_MOBS_LAST).contains(&t) => {
            new_mobs_pixel(t, tile, x, y)
        }
        t if (TILE_SUSPICIOUS_SAND_FIRST..=TILE_ARQUEOLOGIA_LAST).contains(&t) => {
            arqueologia_pixel(t, tile, x, y)
        }
        t if (TILE_ALLAY_BODY..=TILE_RESTANTES2_LAST).contains(&t) => {
            restantes2_pixel(t, tile, x, y)
        }
        // Vela/corda (1144..=1171): desenho no mesmo arqueologia_pixel
        // (velas coloridas/flores/bolo com vela), faixa própria para
        // não engolir mobs restantes (1090..=1098) nem ferraria.
        t if (TILE_CANDLE_COLORED_FIRST..=TILE_VELA_CORDA_LAST).contains(&t) => {
            arqueologia_pixel(t, tile, x, y)
        }
        t if (TILE_PALE_STRIPPED_SIDE..=TILE_JARDIM_PALIDO_LAST).contains(&t) => {
            jardim_palido_pixel(t, tile, x, y)
        }
        t if (TILE_CHAINMAIL_HELMET..=TILE_FORTALEZAS_LAST).contains(&t) => {
            fortalezas_pixel(t, tile, x, y)
        }
        t if (TILE_TURTLE_SCUTE..=TILE_TARTARUGA_LAST).contains(&t) => {
            tartaruga_pixel(t, tile, x, y)
        }
        t if (TILE_DOLPHIN_BODY..=TILE_GOLFINHO_LAST).contains(&t) => {
            golfinho_pixel(t, tile, x, y)
        }
        t if (TILE_COBRE_FIRST..=TILE_COBRE_LAST).contains(&t) => {
            crate::cobre::pixel(t, x, y)
        }
        t if (TILE_BETULA_LOG_SIDE..=TILE_BETULA_LAST).contains(&t) => {
            crate::betula::pixel(t, x, y)
        }
        t if (TILE_RAPOSA_CORPO..=TILE_RAPOSA_LAST).contains(&t) => {
            raposa_pixel(t, tile, x, y)
        }
        t if (TILE_URSO_CORPO..=TILE_URSO_LAST).contains(&t) => {
            urso_pixel(t, tile, x, y)
        }
        t if (TILE_BAMBU_CAULE..=TILE_PANDA_LAST).contains(&t) => {
            panda_pixel(t, tile, x, y)
        }
        t if (TILE_HOGLIN_CORPO..=TILE_FAUNA_INFERNAL_LAST).contains(&t) => {
            crate::fauna_infernal::pixel(t, x, y)
        }
        t if (TILE_SINO..=TILE_CERCO_LAST).contains(&t) => {
            crate::cerco::pixel(t, x, y)
        }
        t if (TILE_CONDUTOR_BASE..=TILE_CONDUTOR_LAST).contains(&t) => {
            crate::condutor::pixel(t, x, y)
        }
        #[cfg(feature="qa-local-log-ends")]
        TILE_JUNGLE_LOG_TOP => rgba(log_top_color(tile,x,y,rgb(0x8c,0x63,0x43),rgb(0xa8,0x79,0x50),rgb(0xc3,0x96,0x67),rgb(0x6b,0x50,0x30)),255),
        #[cfg(feature="qa-local-log-ends")]
        TILE_ACACIA_LOG_TOP => rgba(log_top_color(tile,x,y,rgb(0xac,0x65,0x36),rgb(0xc9,0x79,0x40),rgb(0xdc,0x95,0x53),rgb(0x75,0x63,0x4e)),255),
        _ => naturalize_legacy(tile_real, seed, x, y),
    }
}


/// Detalhe fino 64×64 por cima do desenho 32×32: cada texel do desenho
/// vira 2×2 subpixels com microtextura própria do material (fibras de
/// grama/madeira, micro-rachaduras na pedra, grãos na areia/terra,
/// cachos finos na lã, cintilação na neve/água). É o que separa
/// "ampliado" de "detalhado" quando o bloco ocupa a tela.
fn detail64(tile: u16, seed: u16, x: i32, y: i32, base: [u8; 4]) -> [u8; 4] {
    if base[3] < 200 {
        return base; // transparente/translúcido: não inventa detalhe
    }
    let mut c = [
        base[0] as f32 / 255.0,
        base[1] as f32 / 255.0,
        base[2] as f32 / 255.0,
    ];
    // Micro-relevo geral: aglomerado de 2px + grão de 1px.
    let micro = vnoise_sized(seed, x, y, 32, 32, 6000, 64);
    let fine = rand(seed, x, y, 6001);
    let mut f = 0.945 + micro * 0.085 + (fine - 0.5) * 0.045;

    match tile {
        // Vegetação: fibras/lâminas verticais finas (varia rápido em x,
        // devagar em y), claras na crista e escuras entre lâminas.
        TILE_GRASS_TOP | TILE_GRASS_SIDE | TILE_LEAVES | TILE_SPRUCE_LEAVES
        | TILE_JUNGLE_LEAVES | TILE_ACACIA_LEAVES | TILE_CRIMSON_LEAVES | TILE_DARK_OAK_LEAVES | TILE_TALL_GRASS
        | TILE_SAPLING | TILE_CACTUS_SIDE | TILE_MELON_SIDE => {
            let blade = vnoise_sized(seed, x, y, 64, 8, 6010, 64);
            if blade > 0.76 {
                f *= 1.07;
            } else if blade < 0.24 {
                f *= 0.93;
            }
            if fine > 0.985 {
                f *= 1.14; // ponta de folha pegando luz
            }
        }
        // Troncos: fibras verticais da casca.
        TILE_LOG_SIDE | TILE_SPRUCE_LOG_SIDE | TILE_JUNGLE_LOG_SIDE | TILE_ACACIA_LOG_SIDE
        | TILE_CRIMSON_STEM | TILE_CHORUS_STEM => {
            let fiber = vnoise_sized(seed, x, y, 64, 6, 6020, 64);
            if fiber > 0.78 {
                f *= 1.10;
            } else if fiber < 0.22 {
                f *= 0.88;
            }
        }
        // Tábuas/porta/baú: veios horizontais finos + desgaste.
        TILE_PLANKS | TILE_SPRUCE_PLANKS | TILE_DOOR_LOWER | TILE_DOOR_UPPER
        | TILE_CHEST_SIDE | TILE_CHEST_TOP | TILE_CRAFTING_TABLE => {
            let fiber = vnoise_sized(seed, x, y, 6, 64, 6030, 64);
            if fiber > 0.78 {
                f *= 1.09;
            } else if fiber < 0.22 {
                f *= 0.90;
            }
            if fine > 0.997 {
                f *= 0.88; // arranhão raro (1% virava pontinhos na parede)
            }
        }
        // Pedras: micro-rachaduras (ruído em crista) e lascas claras.
        TILE_STONE | TILE_COBBLESTONE | TILE_MOSSY_COBBLESTONE | TILE_DEEPSLATE
        | TILE_BEDROCK | TILE_SMOOTH_STONE | TILE_STONE_BRICKS | TILE_INFERNAL_BRICKS
        | TILE_OBSIDIAN | TILE_NETHERRACK | TILE_VOID_STONE | TILE_SANDSTONE_SIDE
        | TILE_SANDSTONE_TOP | TILE_COAL_ORE | TILE_COPPER_ORE | TILE_IRON_ORE
        | TILE_GOLD_ORE | TILE_LAPIS_ORE | TILE_REDSTONE_ORE | TILE_DIAMOND_ORE
        | TILE_EMERALD_ORE | TILE_DEEPSLATE_COAL_ORE | TILE_DEEPSLATE_COPPER_ORE
        | TILE_DEEPSLATE_IRON_ORE | TILE_DEEPSLATE_GOLD_ORE | TILE_DEEPSLATE_LAPIS_ORE
        | TILE_DEEPSLATE_REDSTONE_ORE | TILE_DEEPSLATE_DIAMOND_ORE
        | TILE_DEEPSLATE_EMERALD_ORE
        | TILE_QUARTZ_ORE | TILE_FURNACE | TILE_FURNACE_TOP => {
            let crack = (vnoise_sized(seed, x, y, 16, 16, 6040, 64) - 0.5).abs();
            if crack < 0.016 {
                f *= 0.70;
            }
            if fine > 0.975 {
                f *= 1.13; // lasca/mineral claro
            } else if fine < 0.025 {
                f *= 0.84; // poro escuro
            }
        }
        // Solos granulares: grãos claros e escuros de 1px.
        TILE_DIRT | TILE_SAND | TILE_GRAVEL | TILE_DIRT_PATH | TILE_FARMLAND_TOP
        | TILE_FARMLAND_SIDE | TILE_SOUL_SAND => {
            if fine > 0.95 {
                f *= 1.16;
            } else if fine < 0.05 {
                f *= 0.80;
            }
            let clump = vnoise_sized(seed, x, y, 24, 24, 6050, 64);
            if clump < 0.28 {
                f *= 0.92;
            }
        }
        // Lã: cachos finos em onda, sombra nas dobras.
        TILE_WOOL | TILE_SHEEP_FACE | TILE_BED_TOP | TILE_BED_SIDE => {
            let curl = ((x as f32 * 1.15 + (micro - 0.5) * 7.0).sin()
                + (y as f32 * 1.15 + (micro - 0.5) * 7.0).sin())
                * 0.5;
            f *= 1.0 + curl * 0.07;
            if fine > 0.99 {
                f *= 1.08;
            }
        }
        // Água/gelo/neve: cintilação pontual.
        TILE_WATER | TILE_ICE | TILE_SNOW => {
            if fine > 0.985 {
                c = mix(c, [0.92, 0.96, 0.98], 0.55);
            }
        }
        // Quentes: pontos de brasa mais vivos.
        TILE_LAVA | TILE_MAGMA | TILE_GLOWSTONE => {
            if fine > 0.97 {
                c = mix(c, [0.98, 0.72, 0.30], 0.5);
            } else if fine < 0.04 {
                f *= 0.82;
            }
        }
        _ => {}
    }
    // Acabamento 16-bit (SNES), pedido do David: gradiente de volume
    // suave por ruído largo, sombra fria / luz quente, e paleta
    // quantizada em RGB555 com dithering ordenado de Bayer 4x4 — os
    // tons intermediários nascem do dither, como na pixel art da
    // época, em vez de ruído aleatório por pixel ("8 bits").
    let volume = vnoise_sized(seed, x, y, 8, 8, 6100, 64);
    f *= 0.94 + volume * 0.12;
    let mut out = [c[0] * f, c[1] * f, c[2] * f];
    let lum = 0.299 * out[0] + 0.587 * out[1] + 0.114 * out[2];
    if lum < 0.38 {
        // Sombra esfria: puxa para azul/roxo sem apagar a cor local.
        let k = (0.38 - lum) * 0.55;
        out = mix(out, [out[0] * 0.82, out[1] * 0.88, (out[2] * 1.16).min(1.0)], k);
    } else if lum > 0.62 {
        // Luz esquenta: puxa para amarelo quente.
        let k = (lum - 0.62) * 0.45;
        out = mix(out, [(out[0] * 1.10).min(1.0), (out[1] * 1.03).min(1.0), out[2] * 0.84], k);
    }
    rgba(dither_rgb555(out, x, y), base[3])
}

/// Quantiza para a paleta de 15 bits do SNES (5 bits por canal) com
/// dithering ordenado de Bayer 4x4: cor entre dois degraus vira
/// xadrez fino dos dois tons vizinhos, que o olho lê como tom
/// intermediário. Determinístico e tileável (período 4 divide 64).
fn dither_rgb555(c: [f32; 3], x: i32, y: i32) -> [f32; 3] {
    const BAYER: [[f32; 4]; 4] = [
        [0.0, 8.0, 2.0, 10.0],
        [12.0, 4.0, 14.0, 6.0],
        [3.0, 11.0, 1.0, 9.0],
        [15.0, 7.0, 13.0, 5.0],
    ];
    let threshold = (BAYER[(y & 3) as usize][(x & 3) as usize] + 0.5) / 16.0;
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let scaled = c[i].clamp(0.0, 1.0) * 31.0;
        let step = scaled.floor() + if scaled.fract() > threshold { 1.0 } else { 0.0 };
        out[i] = (step / 31.0).clamp(0.0, 1.0);
    }
    out
}

pub(crate) fn inventory_procedural_tile(tile: u16) -> Option<crate::texpack::Image> {
    // Os materiais anexados usam os mesmos fallbacks do atlas.
    let tile = match tile {
        TILE_SMOOTH_STONE_SLAB_SIDE => TILE_SMOOTH_STONE,
        TILE_SMOKER_FRONT => TILE_SMOKER_SIDE,
        TILE_SMOKER_BOTTOM => TILE_SMOKER_TOP,
        _ => tile,
    };
    // Não fingir que uma folha/partícula anexada é um material de bloco.
    if u32::from(tile) >= TILE_BASE_COUNT && !(TILE_DARK_OAK_LOG_TOP..=TILE_SMOKER_TOP).contains(&tile) {
        return None;
    }
    let mut rgba = Vec::with_capacity((TILE_SIZE*TILE_SIZE*4) as usize);
    let design: Vec<_> = (0..32).flat_map(|y| (0..32).map(move |x| pixel32(tile,tile,x,y))).collect();
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let base = design[(y/2*32 + x/2) as usize];
            rgba.extend_from_slice(&detail64(tile,tile,x as i32,y as i32,base));
        }
    }
    Some(crate::texpack::Image { width:TILE_SIZE, height:TILE_SIZE, rgba })
}

/// Atlas completo: `TILE_COUNT` camadas RGBA 64×64 em sequência
/// (tiles-base e, no fim, as variantes de `VARIANT_TILES`).
///
/// Este atlas é sempre o procedural próprio. Se houver um pacote
/// de texturas externo local ao lado do executável, quem chama
/// aplica `texpack::apply_to_atlas` por cima dele (o pacote nunca
/// é embutido no jogo; ver `texpack.rs`).
///
/// Custo: ~333 camadas × 64×64 ≈ 1,4M texels (~5,5 MB + mips ≈ 7 MB
/// de VRAM — trivial p/ a GTX 1650) e geração determinística de uma
/// vez na inicialização. Cada texel do desenho 32×32 vira 2×2 com o
/// detalhe fino de `detail64`.
pub fn generate_atlas() -> Vec<u8> {
    let mut out = Vec::with_capacity((atlas_layers() * TILE_SIZE * TILE_SIZE * 4) as usize);
    for layer in 0..TILE_COUNT {
        // Resolve camada -> (tile real, variante). Variante muda só a
        // semente do ruído: mesma paleta/estrutura, desenho diferente.
        let (tile_real, variant) = if layer < TILE_BASE_COUNT {
            (layer as u16, 0u16)
        } else {
            let index = ((layer - VARIANT_BASE) / 3) as usize;
            let variant = ((layer - VARIANT_BASE) % 3 + 1) as u16;
            (VARIANT_TILES[index], variant)
        };
        let seed = tile_real + variant * 512;
        for design_y in 0..32 {
            // Linha do desenho 32, expandida p/ duas linhas de 64.
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile_real, seed, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile_real,
                            seed,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Folhas de entidade procedurais (layout clássico, desenho
    // nosso); o pacote externo sobrescreve em texpack::apply_to_atlas.
    for sheet in crate::mob_model::EntitySheet::ALL {
        if matches!(sheet, crate::mob_model::EntitySheet::Creeper | crate::mob_model::EntitySheet::EnderChest
            | crate::mob_model::EntitySheet::Squid | crate::mob_model::EntitySheet::GlowSquid | crate::mob_model::EntitySheet::SignOak | crate::mob_model::EntitySheet::HangingSignOak | crate::mob_model::EntitySheet::ArmorStand | crate::mob_model::EntitySheet::Bee | crate::mob_model::EntitySheet::BeeNectar | crate::mob_model::EntitySheet::BeeAngry | crate::mob_model::EntitySheet::BeeAngryNectar | crate::mob_model::EntitySheet::MooshroomRed | crate::mob_model::EntitySheet::MooshroomBrown | crate::mob_model::EntitySheet::WolfWild | crate::mob_model::EntitySheet::WolfTame | crate::mob_model::EntitySheet::WolfAngry | crate::mob_model::EntitySheet::Armadillo | crate::mob_model::EntitySheet::Salmon | crate::mob_model::EntitySheet::WitchBody | crate::mob_model::EntitySheet::WitchHat | crate::mob_model::EntitySheet::Pufferfish | crate::mob_model::EntitySheet::TropicalA | crate::mob_model::EntitySheet::TropicalB | crate::mob_model::EntitySheet::Slime | crate::mob_model::EntitySheet::MagmaCube | crate::mob_model::EntitySheet::Husk | crate::mob_model::EntitySheet::CaveSpider | crate::mob_model::EntitySheet::StrayBody | crate::mob_model::EntitySheet::StrayClothing | crate::mob_model::EntitySheet::Piglin | crate::mob_model::EntitySheet::PiglinBrute | crate::mob_model::EntitySheet::Evoker | crate::mob_model::EntitySheet::Vindicator | crate::mob_model::EntitySheet::Vex) {
            continue; // camadas anexadas depois dos sprites legados
        }
        if sheet == crate::mob_model::EntitySheet::Skeleton {
            append_procedural_heart(&mut out);
        }
        out.extend_from_slice(&crate::mob_model::procedural_sheet(sheet));
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x, y) = ((x / 4) as i32, (y / 4) as i32);
            let along = x + 15 - y;
            let across = (x + y - 15).abs();
            let rgba = if (23..=29).contains(&along) && across <= (29 - along).min(3) {
                [170, 174, 176, 255]
            } else if (3..=9).contains(&along) && across <= 3 {
                [219, 214, 189, 255]
            } else if (8..24).contains(&along) && across <= 1 {
                [127, 83, 45, 255]
            } else {
                [0, 0, 0, 0]
            };
            out.extend_from_slice(&rgba);
        }
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x, y) = ((x / 4) as i32, (y / 4) as i32);
            let radius = ((y - 5) / 2 + 1).clamp(1, 5);
            let inside = (5..=13).contains(&y) && (x - 8).abs() <= radius
                || matches!((x,y), (3,10) | (11,7) | (12,5) | (6,3) | (5,6));
            let rgba = if !inside {
                [0, 0, 0, 0]
            } else if (x + 2 * y) % 5 == 0 || y == 13 {
                [180, 167, 146, 255]
            } else if (x + y) % 3 == 0 {
                [252, 245, 226, 255]
            } else {
                [222, 212, 193, 255]
            };
            out.extend_from_slice(&rgba);
        }
    }
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::Creeper));
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x, y) = ((x / 4) as i32, (y / 4) as i32);
            let side = 12 - ((y - 7).abs() * (y - 7).abs() / 13);
            let rgba = if (2..=13).contains(&y) && (x - side).abs() <= 1 {
                if x == side { [169, 114, 64, 255] } else { [114, 69, 36, 255] }
            } else if (2..=13).contains(&y) && x == 9 {
                [218, 205, 174, 255]
            } else {
                [0, 0, 0, 0]
            };
            out.extend_from_slice(&rgba);
        }
    }
    for tile in TILE_POTATO_CROP_0..=TILE_BAKED_POTATO {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let (x, y) = ((x / 4) as i32, (y / 4) as i32);
                let px = if tile <= TILE_POTATO_CROP_LAST {
                    crop_pixel(tile, x, y, (tile - TILE_POTATO_CROP_0) as i32, [0.28, 0.55, 0.18], [0.42, 0.62, 0.24])
                } else {
                    // Ilustração original, crua com pequenos olhos;
                    // assada com pele tostada e miolo claro no talho.
                    let dx = x as f32 - 7.5;
                    let dy = y as f32 - 7.5;
                    let inside = (dx + 0.30 * dy).powi(2) / 38.0 + dy.powi(2) / 26.0 <= 1.0;
                    if !inside {
                        [0, 0, 0, 0]
                    } else if tile == TILE_BAKED_POTATO && (x - 8).abs() + (y - 6).abs() < 4 {
                        shade([0.96, 0.77, 0.41], 1.0 - (x.rem_euclid(3) as f32) * 0.03)
                    } else {
                        let color = if tile == TILE_BAKED_POTATO { [0.73, 0.43, 0.21] } else { [0.82, 0.63, 0.37] };
                        let eye = if (x * 7 + y * 11) % 19 == 0 { 0.66 } else { 1.0 };
                        shade(color, eye * (0.81 + 0.23 * rand(tile, x, y, 447)))
                    }
                };
                out.extend_from_slice(&px);
            }
        }
    }
    for tile in TILE_BROWN_MUSHROOM..=TILE_MUSHROOM_STEW {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let (x, y) = ((x / 4) as i32, (y / 4) as i32);
                let px = if matches!(tile, TILE_BROWN_MUSHROOM | TILE_RED_MUSHROOM) {
                    let dx = (x - 7).abs();
                    let cap = (5..=9).contains(&y) && dx <= (y - 2).min(6);
                    let stalk = (6..=8).contains(&x) && (9..=14).contains(&y);
                    if cap {
                        if tile == TILE_RED_MUSHROOM && (x * 5 + y * 7) % 11 < 2 {
                            shade([0.91, 0.82, 0.69], 1.0)
                        } else {
                            let base = if tile == TILE_RED_MUSHROOM { [0.68, 0.18, 0.13] } else { [0.51, 0.33, 0.21] };
                            shade(base, 0.78 + rand(tile, x, y, 624) * 0.32)
                        }
                    } else if stalk {
                        shade([0.76, 0.67, 0.50], if x == 6 { 0.86 } else { 1.0 })
                    } else { [0, 0, 0, 0] }
                } else {
                    let dx = (x - 8).abs();
                    let rim = y == 6 && dx <= 6 || y == 7 && dx <= 7;
                    if rim && tile == TILE_MUSHROOM_STEW && dx < 6 {
                        shade([0.84, 0.51, 0.25], if (x + y) % 4 == 0 { 0.78 } else { 1.0 })
                    } else if rim || ((8..=12).contains(&y) && dx <= 7 - (y - 8) / 2) {
                        shade([0.49, 0.29, 0.16], if y <= 8 { 1.23 } else { 0.77 + rand(tile, x, y, 625) * 0.2 })
                    } else { [0, 0, 0, 0] }
                };
                out.extend_from_slice(&px);
            }
        }
    }
    for frame in 0..crate::compass::FRAMES {
        let angle = f32::from(frame) * std::f32::consts::TAU / f32::from(crate::compass::FRAMES);
        let (sin, cos) = angle.sin_cos();
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let dx = (x * 16 / TILE_SIZE) as f32 - 7.5;
                let dy = (y * 16 / TILE_SIZE) as f32 - 7.5;
                let radial = dx * dx + dy * dy;
                let along = dx * sin - dy * cos;
                let across = dx * cos + dy * sin;
                let px = if radial > 54.0 {
                    [0, 0, 0, 0]
                } else if radial > 40.0 {
                    shade([0.29, 0.32, 0.38], 1.0)
                } else if radial > 27.0 {
                    shade([0.68, 0.70, 0.73], if dx + dy < 0.0 { 1.14 } else { 0.82 })
                } else if across.abs() < 1.15 && along.abs() < 5.0 {
                    if along > 0.0 { [221, 60, 45, 255] } else { [210, 215, 217, 255] }
                } else {
                    [40, 44, 51, 255]
                };
                out.extend_from_slice(&px);
            }
        }
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x, y) = ((x * 16 / TILE_SIZE) as i32, (y * 16 / TILE_SIZE) as i32);
            let px = if (4..=12).contains(&y) && (x - 8).abs() <= (14-y).clamp(0,6) {
                let bright = if y == 4 || x == 3 || y == 10 { 1.23 } else if y < 8 { 0.67 } else { 0.94 };
                shade([0.61,0.40,0.23], bright)
            } else { [0,0,0,0] };
            out.extend_from_slice(&px);
        }
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x, y) = ((x * 16 / TILE_SIZE) as i32, (y * 16 / TILE_SIZE) as i32);
            let half = if y < 9 { 5 } else { (15 - y).min(5) };
            let d = (x - 7).abs();
            let px = if y < 2 || y > 14 || d > half { [0,0,0,0] }
                else if y == 2 || d == half { shade([0.62,0.65,0.71], if x < 7 {1.12} else {0.83}) }
                else if d <= 1 && (6..=8).contains(&y) { shade([0.71,0.73,0.77],1.0) }
                else { shade([0.55,0.37,0.22], if x % 3 == 0 {0.79} else {1.0}) };
            out.extend_from_slice(&px);
        }
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
            let d=(x-7).abs();
            let px=if (5..=12).contains(&y)&&d<=(18-y).min(6) {
                shade([0.58,0.62,0.66],if y==5 {1.16}else if y<8 {0.54}else {0.93})
            }else if y==13&&(x==4||x==10){[48,48,53,255]}
            else{[0,0,0,0]};
            out.extend_from_slice(&px);
        }
    }
    for on in [false,true] {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
                let px = if matches!(x,3|11) { shade([0.85,0.66,0.33],1.05) }
                    else if matches!(x,4|12) { shade([0.63,0.46,0.18],1.0) }
                    else if (6..=9).contains(&x) && y%4<=1 {
                        if on {[227,69,41,255]} else {[104,40,31,255]}
                    } else if (2..=13).contains(&x) && matches!(y%4,1|2) {
                        shade([0.42,0.30,0.17],1.0)
                    } else {[0;4]};
                out.extend_from_slice(&px);
            }
        }
    }
    for on in [false,true] {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
                let px = if matches!(x,3|11) { [154,157,163,255] }
                    else if matches!(x,4|12) { [96,98,105,255] }
                    else if (5..=10).contains(&x) && (5..=10).contains(&y) {
                        if on {[228,58,44,255]} else {[118,91,88,255]}
                    } else if (2..=13).contains(&x) && matches!(y%4,1|2) {
                        shade([0.42,0.30,0.17],1.0)
                    } else {[0;4]};
                out.extend_from_slice(&px);
            }
        }
    }
    for on in [false,true] {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
                let red = if on {[225,69,38,255]} else {[113,60,46,255]};
                let px=if matches!(x,3|11){[153,155,161,255]}
                    else if matches!(x,4|12){[97,99,105,255]}
                    else if matches!(x,5|10) || ((6..=9).contains(&x)&&y%4==2){red}
                    else if (2..=13).contains(&x)&&matches!(y%4,1|2){[107,77,54,255]}
                    else {[0;4]};
                out.extend_from_slice(&px);
            }
        }
    }
    for tile in TILE_BEETROOT_CROP_0..=TILE_BEETROOT_SOUP {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
                let d=(x-7).abs();
                let px=match tile {
                    TILE_BEETROOT_SEEDS if (x*7+y*11)%23<5 && (3..=12).contains(&x) && (4..=13).contains(&y)
                        => shade([0.62,0.46,0.32],1.0),
                    TILE_BEETROOT_ITEM if ((4..=6).contains(&y)&&d<=1+y-4) || ((7..=12).contains(&y)&&d<=4-(y-8).abs()/2)
                        => shade(if y<7 {[0.31,0.51,0.22]}else{[0.58,0.17,0.28]},if x<7{1.15}else{0.85}),
                    TILE_BEETROOT_SOUP if (5..=12).contains(&y)&&d<=(15-y).min(6)
                        => shade(if y<8{[0.72,0.19,0.27]}else{[0.53,0.31,0.19]},if y==5{1.2}else{0.92}),
                    _ if tile<=TILE_BEETROOT_CROP_LAST =>
                        crop_pixel(tile,x,y,(tile-TILE_BEETROOT_CROP_0) as i32,[0.38,0.52,0.23],[0.66,0.23,0.35]),
                    _ => [0;4],
                };
                out.extend_from_slice(&px);
            }
        }
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
            let pixel = match (x,y) {
                (3..=12,4..=8) => shade([0.61,0.34,0.18], if y==4 {1.3} else {1.}),
                (4..=6|9..=11,9..=12) => [133,79,43,255],
                (4..=6|9..=11,13) => [201,173,108,255],
                _ => [0;4],
            };
            out.extend_from_slice(&pixel);
        }
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
            let siderail=matches!(x,2|3|12|13);
            let rung=(2..=13).contains(&x)&&matches!(y%5,1|2);
            let rgba=if siderail||rung {
                shade([0.64,0.45,0.24],if matches!(x,2|12)||y%5==1{1.13}else{0.80})
            }else{[0;4]};
            out.extend_from_slice(&rgba);
        }
    }
    for on in [true,false] {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
                let dx=(x-8).abs();
                let rgba=if on && dx<=((y+1)/2).min(6) && (2..=12).contains(&y) {
                    shade(if dx<2 {[0.98,0.69,0.25]}else{[0.86,0.33,0.10]},0.83+rand(TILE_CAMPFIRE_LIT,x,y,632)*0.22)
                }else if matches!(y,11..=15){
                    grain(TILE_CAMPFIRE_UNLIT,x,y,[0.48,0.32,0.19],0.22)
                }else if on {[0;4]}
                else{grain(TILE_CAMPFIRE_UNLIT,x,y,[0.39,0.27,0.17],0.24)};
                out.extend_from_slice(&rgba);
            }
        }
    }
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
            let px=match (x,y) {
                (6..=11,7..=8)|(5..=6,6|9) => [214,155,93,255],
                (3..=12,4) => [189,193,201,255],
                (4|11,5..=12)|(5..=10,13) => [111,120,135,255],
                (5..=10,5..=12) => [47,104,174,255],
                _ => [0;4],
            };
            out.extend_from_slice(&px);
        }
    }
    for tile in TILE_DARK_OAK_LOG_TOP..=TILE_SMOKER_TOP {
        for y in 0..TILE_SIZE as i32 {
            for x in 0..TILE_SIZE as i32 {
                let design = pixel32(tile, tile, x / 2, y / 2);
                out.extend_from_slice(&detail64(tile, tile, x, y, design));
            }
        }
    }
    // Animação própria quando o jogador não tem sprites locais.
    // A fase, inclusive nas laterais, é construída uma vez no atlas.
    for flowing in [false, true] {
        for frame in 0..WATER_ANIM_FRAMES as u32 {
            for y in 0..TILE_SIZE {
                for x in 0..TILE_SIZE {
                    let yy = if flowing {
                        (y + TILE_SIZE - frame * TILE_SIZE / 32) % TILE_SIZE
                    } else { y };
                    let index = ((TILE_WATER as u32 * TILE_SIZE + yy) * TILE_SIZE + x) as usize * 4;
                    let px: [u8; 4] = out[index..index+4].try_into().unwrap();
                    let a = if flowing { (u16::from(px[3]) * 4 / 5) as u8 } else { px[3] };
                    out.extend_from_slice(&[px[0],px[1],px[2],a]);
                }
            }
        }
    }
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::EnderChest));
    let tile_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let side_fallback = TILE_SMOOTH_STONE as usize * tile_bytes;
    out.extend_from_within(side_fallback..side_fallback + tile_bytes);
    for tile in [TILE_SMOKER_SIDE, TILE_SMOKER_TOP] {
        let begin = usize::from(tile) * tile_bytes;
        out.extend_from_within(begin..begin + tile_bytes);
    }
    // Sem Java local: caixa transparente com a silhueta de meia
    // largura, feita das duas metades da porta procedural já carregadas.
    let size = TILE_SIZE as usize;
    for y in 0..size {
        let tile = if y < size / 2 { TILE_DOOR_UPPER } else { TILE_DOOR_LOWER };
        let src_y = (y % (size / 2)) * 2;
        for x in 0..size {
            if (size / 4..3 * size / 4).contains(&x) {
                let src_x = (x - size / 4) * 2;
                let start = usize::from(tile) * tile_bytes + (src_y * size + src_x) * 4;
                out.extend_from_within(start..start + 4);
            } else {
                out.extend_from_slice(&[0; 4]);
            }
        }
    }
    // Fallback procedural: só a boca recebe brasas no material aceso.
    for tile in [TILE_FURNACE, TILE_SMOKER_FRONT] {
        let begin = usize::from(tile) * tile_bytes;
        let start = out.len();
        out.extend_from_within(begin..begin + tile_bytes);
        for y in (size * 9 / 16)..(size * 12 / 16) {
            for x in (size * 5 / 16)..(size * 11 / 16) {
                let index = start + (y * size + x) * 4;
                let noise = ((x * 13 + y * 17) % 31) as u8;
                out[index..index + 4].copy_from_slice(&[210 + noise, 73 + noise, 20, 255]);
            }
        }
    }
    for tile in [TILE_SALMON, TILE_COOKED_SALMON, TILE_TROPICAL_FISH,TILE_ITEM_FRAME,TILE_ITEM_FRAME_BACK,TILE_ITEM_FRAME_WOOD,TILE_INK_SAC,TILE_GLOW_INK_SAC] {
        for y in 0..TILE_SIZE as i32 {
            for x in 0..TILE_SIZE as i32 {
                let px = pixel_legado16(tile, x * 16 / TILE_SIZE as i32, y * 16 / TILE_SIZE as i32);
                out.extend_from_slice(&px);
            }
        }
    }
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::Squid));
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::GlowSquid));
    for tile in [TILE_GLOW_ITEM_FRAME,TILE_GLOW_FRAME_BACK]{
        for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
            out.extend_from_slice(&pixel_legado16(tile,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
        }}
    }
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        out.extend_from_slice(&pixel_legado16(TILE_OAK_SIGN,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
    }}
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::SignOak));
    // Fallback próprio com a mesma textura de tecido, sem converter
    // nenhum asset da Mojang até o carregamento de runtime.
    for color in crate::dye_palette::DyeColor::ALL.into_iter().skip(1) {
        let begin=usize::from(TILE_WOOL)*tile_bytes;
        let rgb=color.art().rgb;
        for i in 0..tile_bytes/4 {
            let px=[out[begin+i*4],out[begin+i*4+1],out[begin+i*4+2],out[begin+i*4+3]];
            let light=(u16::from(px[0])+u16::from(px[1])+u16::from(px[2]))/3;
            out.extend_from_slice(&[(light*u16::from(rgb[0])/255) as u8,
                (light*u16::from(rgb[1])/255) as u8,(light*u16::from(rgb[2])/255) as u8,px[3]]);
        }
    }
    let begin=usize::from(TILE_FLOWER)*tile_bytes;
    for i in 0..tile_bytes/4 {
        let mut px=[out[begin+i*4],out[begin+i*4+1],out[begin+i*4+2],out[begin+i*4+3]];
        if px[0]>px[1].saturating_add(25) {px[1]=(px[0] as u16*4/5) as u8;px[2]=px[2]/3;}
        out.extend_from_slice(&px);
    }
    for tile in TILE_BEE_NEST_TOP..=TILE_HONEYCOMB_BLOCK {
        for y in 0..TILE_SIZE as i32 {for x in 0..TILE_SIZE as i32{
            out.extend_from_slice(&pixel_legado16(tile,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
        }}
    }
    for sheet in [crate::mob_model::EntitySheet::Bee,crate::mob_model::EntitySheet::BeeNectar,crate::mob_model::EntitySheet::BeeAngry,crate::mob_model::EntitySheet::BeeAngryNectar]{
        out.extend_from_slice(&crate::mob_model::procedural_sheet(sheet));
    }
    for tile in TILE_OBSERVER_FRONT..=TILE_OBSERVER_TOP {
        for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
            out.extend_from_slice(&pixel_legado16(tile,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
        }}
    }
    // Tela neutra e madeira próprias, não pinturas de terceiros.
    for tile in TILE_PAINTING_FIRST..=TILE_PAINTING_ITEM{
        for y in 0..TILE_SIZE as usize{for x in 0..TILE_SIZE as usize{
            let edge=x<4||y<4||x>=TILE_SIZE as usize-4||y>=TILE_SIZE as usize-4;
            let rgb=if tile==TILE_PAINTING_BACK||edge{[125,89,49,255]}else{[222,215,195,255]};
            out.extend_from_slice(&rgb);
        }}
    }
    for tile in TILE_HONEY_BLOCK_TOP..=TILE_HANGING_OAK_ITEM{
        for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
            out.extend_from_slice(&pixel_legado16(tile,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
        }}
    }
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::HangingSignOak));
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{out.extend_from_slice(&pixel_legado16(TILE_ARMOR_STAND_ITEM,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));}}
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::ArmorStand));
    for tile in TILE_FLOWER_POT..=TILE_BRICK_ITEM{for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        out.extend_from_slice(&pixel_legado16(tile,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
    }}}
    for sheet in [crate::mob_model::EntitySheet::MooshroomRed,crate::mob_model::EntitySheet::MooshroomBrown]{
        out.extend_from_slice(&crate::mob_model::procedural_sheet(sheet));
    }
    // Own neutral placeholders; the local runtime resource pack replaces both.
    for y in 0..TILE_SIZE as i32 {for x in 0..TILE_SIZE as i32 {
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
        let body=(4..=11).contains(&x)&&(3..=12).contains(&y);
        let lobes=(2..=13).contains(&x)&&(5..=10).contains(&y);
        let px=if body||lobes {shade([0.68,0.48,0.35],0.85+0.15*rand(TILE_RABBIT_HIDE,x,y,173))}else{[0,0,0,0]};
        out.extend_from_slice(&px);
    }}
    let cod=crate::icones::icone_plano_do_nome("bacalhau assado").expect("existing own icon").pixels();
    for y in 0..TILE_SIZE as usize {for x in 0..TILE_SIZE as usize {
        out.extend_from_slice(&cod[(y*16/TILE_SIZE as usize)*16+x*16/TILE_SIZE as usize]);
    }}
    // Own neutral rod silhouette until local original is read at startup.
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
        let px=if (x+y-15).abs()<=1&&(2..=11).contains(&x){[126,80,48,255]}
            else if (11..=14).contains(&x)&&(1..=5).contains(&y){[205,115,38,255]}
            else if x==13&&y==1{[70,125,45,255]}else{[0;4]};
        out.extend_from_slice(&px);
    }}
    // Empty overlay without local art. No copied saddle image.
    out.resize(out.len()+tile_bytes,0);
    for sheet in [crate::mob_model::EntitySheet::WolfWild,crate::mob_model::EntitySheet::WolfTame,crate::mob_model::EntitySheet::WolfAngry]{
        out.extend_from_slice(&crate::mob_model::procedural_sheet(sheet));
    }
    #[cfg(feature="experimental-jukebox")]
    {
        // Marcadores cinza neutros de QA, NÃO textura original.
        // A fonte local substitui as 21 camadas uma vez ao abrir.
        for top in [false,true]{
            for y in 0..TILE_SIZE {for x in 0..TILE_SIZE {
                let edge=x==0||y==0||x==TILE_SIZE-1||y==TILE_SIZE-1;
                let value=if edge{90}else if top{155}else{120};
                out.extend_from_slice(&[value,value,value,255]);
            }}
        }
        for _ in crate::jukebox::DISC_NAMES{
            for y in 0..TILE_SIZE {for x in 0..TILE_SIZE{
                let dx=x as f32+0.5-TILE_SIZE as f32/2.;
                let dy=y as f32+0.5-TILE_SIZE as f32/2.;
                let d=dx*dx+dy*dy;
                let value=if d<(TILE_SIZE as f32*0.12).powi(2){155}else{70};
                out.extend_from_slice(&[value,value,value,if d<(TILE_SIZE as f32*0.44).powi(2){255}else{0}]);
            }}
        }
    }
    for tile in TILE_DROPPER_FRONT..=TILE_DISPENSER_VERTICAL {
        for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
            out.extend_from_slice(&pixel_legado16(tile,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
        }}
    }
    for tile in TILE_BARREL_TOP..=TILE_BARREL_BOTTOM{for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        out.extend_from_slice(&pixel_legado16(tile,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
    }}}
    // Sem arte local OPEN, duplica exatamente a tampa fechada.
    let tile_bytes=(TILE_SIZE*TILE_SIZE*4) as usize;
    let start=TILE_BARREL_TOP as usize*tile_bytes;
    out.extend_from_within(start..start+tile_bytes);
    // Neutral project-owned bowl fallback; original art comes from local pack.
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);let d=(x-7).abs();
        let rgba=if (5..=12).contains(&y)&&d<=(15-y).min(6){
            if y<=7&&d<6{[184,123,66,255]}else{[121,76,37,255]}
        }else{[0,0,0,0]};
        out.extend_from_slice(&rgba);
    }}
    // Neutral project-authored fallback for pie, distinct from soup.
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
        let rgba=if (3..=12).contains(&y)&&(3..=12).contains(&x)&&(x-7).abs()+(y-7).abs()<9{
            if y>=10||x==3||x==12{[166,99,37,255]}else{[226,134,37,255]}
        }else{[0,0,0,0]};
        out.extend_from_slice(&rgba);
    }}
    // Own neutral fallback, original food sprite imported from local pack.
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
        let rgba=if (3..=12).contains(&x)&&(4..=11).contains(&y)&&(x-7).abs()+(y-7).abs()<8{
            if (x+2*y)%5==0{[96,119,43,255]}else{[155,163,63,255]}
        }else{[0,0,0,0]};out.extend_from_slice(&rgba);
    }}
    // Fallback autoral neutro. O modelo/UV e arte original vêm do pack local.
    for color in [[55u8,107,43],[127,94,47],[180,105,39]]{
        for y in 0..TILE_SIZE{for x in 0..TILE_SIZE{
            let n=((x/4+y/4)%4) as u8;
            out.extend_from_slice(&[color[0]+n*3,color[1]+n*3,color[2]+n,255]);
        }}
    }
    for cookie in [false,true]{
        for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
            let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
            let d=(x-7)*(x-7)+(y-7)*(y-7);
            let px=if cookie&&d<=36{
                if (x*3+y*7)%13==0{[78,44,20,255]}else{[180,122,63,255]}
            }else if !cookie&&(((x-5)*(x-5)+(y-6)*(y-6)*2)<16||((x-10)*(x-10)+(y-10)*(y-10)*2)<14){
                [111,62,31,255]
            }else{[0;4]};out.extend_from_slice(&px);
        }}
    }
    // If the player's local mask is unavailable, retain a neutral fallback.
    #[cfg(not(feature="qa-wolf-entity-atlas"))]
    {
        let wolf=crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::WolfTame);
        for _ in crate::dye_palette::DyeColor::ALL{out.extend_from_slice(&wolf);}
    }
    // Project-authored neutral fallback icons; local original art overrides these.
    for brush in [false,true]{
        for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
            let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
            let rgba=if brush {
                let d=x+y-15;
                if d.abs()<=1&&x<10{[139,86,47,255]}
                else if (10..=14).contains(&x)&&(1..=7).contains(&y)&&d.abs()<=3{[194,157,120,255]}
                else{[0,0,0,0]}
            }else if (3..=12).contains(&x)&&(3..=12).contains(&y)&&(x-7).abs()+(y-7).abs()<9{
                [142,95,72,255]
            }else{[0,0,0,0]};
            out.extend_from_slice(&rgba);
        }}
    }
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::Armadillo));
    // Original neutral project fallback; local item artwork overrides it.
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
        let a=if (3..=12).contains(&x)&&(4..=9).contains(&y)||((3..=5).contains(&x)||(10..=12).contains(&x))&&(10..=13).contains(&y){[150,103,79,255]}else{[0,0,0,0]};
        out.extend_from_slice(&a);
    }}
    // New layers are appended, never renumbering previous world art.
    // Own fallback sprite; installed Java salmon_bucket replaces it at startup.
    for y in 0..TILE_SIZE {for x in 0..TILE_SIZE{
        let (x,y)=((x*16/TILE_SIZE)as i32,(y*16/TILE_SIZE)as i32);
        let px=match (x,y){
            (6..=10,7..=8)|(5..=6,6|9)=>[203,91,83,255],
            (3..=12,4)=>[189,193,201,255],
            (4|11,5..=12)|(5..=10,13)=>[111,120,135,255],
            (5..=10,5..=12)=>[47,104,174,255],
            _=>[0;4],
        };out.extend_from_slice(&px);
    }}
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::Salmon));
    // Fallback neutro próprio, arte original carregada em runtime.
    for a in 0..=4{for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
        let px=if a==4{
            if [(5,6),(10,6),(8,11)].iter().any(|&(cx,cy)|(x-cx)*(x-cx)+(y-cy)*(y-cy)<=5){[155,32,38,255]}else{[0;4]}
        }else{
            let stem=(6..=9).contains(&x)&&y>=3;
            let leaf=y>=2&&(x-7).abs()<=((y+2)/2).min(7)&&((x+y)%5!=0);
            if a>=2&&leaf&&(x*3+y*7)%17<if a==3{4}else{2}{[155,32,38,255]}
            else if stem{[83,59,30,255]}else if leaf{[65,104,44,255]}else{[0;4]}
        };out.extend_from_slice(&px);
    }}}
    // No local witch textures: transparent, not fabricated.
    out.resize(out.len()+2*tile_bytes,0);
    // Append somente; o prefixo do atlas Geral19 permanece byte a byte.
    let tile_bytes=(TILE_SIZE*TILE_SIZE*4) as usize;
    debug_assert_eq!(out.len(),TILE_NOTE_BLOCK as usize*tile_bytes);
    let planks=TILE_PLANKS as usize*tile_bytes;out.extend_from_within(planks..planks+tile_bytes);
    out.resize(out.len()+tile_bytes,0);
    // Fallback neutro próprio (quatro plantas e um item).
    for a in 0..=4{for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        let (x,y)=(x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32);
        let fruit=[(5,6),(10,9),(7,13)].iter().any(|&(cx,cy)|(x-cx)*(x-cx)+(y-cy)*(y-cy)<=3);
        let leaf=(x-7).abs()<=2||((x-7).abs()<6&&(x+y)%7<2);
        let px=if (a==4||a%2==1)&&fruit{[235,187,45,255]}
            else if a!=4&&leaf{[72,116,44,255]}else{[0;4]};out.extend_from_slice(&px);
    }}}
    // Original local é carregado no início; este glifo próprio só é fallback.
    for y in 0..TILE_SIZE {for x in 0..TILE_SIZE{
        let (x,y)=((x*16/TILE_SIZE)as i32,(y*16/TILE_SIZE)as i32);
        let px=match (x,y){
            (6..=9,7..=10)|(5|10,8..=9)|(7|8,6|11)=>[221,177,57,255],
            (3..=12,4)=>[189,193,201,255],
            (4|11,5..=12)|(5..=10,13)=>[111,120,135,255],
            (5..=10,5..=12)=>[47,104,174,255],
            _=>[0;4],
        };out.extend_from_slice(&px);
    }}
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::Pufferfish));
    // Próprio glifo neutro; a arte local do balde substitui ao iniciar.
    for y in 0..TILE_SIZE{for x in 0..TILE_SIZE{
        let (x,y)=((x*16/TILE_SIZE) as i32,(y*16/TILE_SIZE) as i32);
        let px=match (x,y){
            (6..=9,7..=10)|(10,8..=9)=>[226,124,53,255],
            (3..=12,4)=>[189,193,201,255],
            (4|11,5..=12)|(5..=10,13)=>[111,120,135,255],
            (5..=10,5..=12)=>[47,104,174,255], _=>[0;4]
        };out.extend_from_slice(&px);
    }}
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::TropicalA));
    out.extend_from_slice(&crate::mob_model::procedural_sheet(crate::mob_model::EntitySheet::TropicalB));
    // Sem recursos originais, não inventa máscara equivalente.
    out.resize(out.len()+12*(TILE_SIZE*TILE_SIZE*4) as usize,0);
    // Slimeball and both optional local entity sheets: transparent absent art.
    out.resize(out.len()+3*tile_bytes,0);
    // Husk and Cave Spider: original sheets only, blank if absent.
    out.resize(out.len()+2*tile_bytes,0);
    // Tipped arrows: 12 effect tints, no fabricated local art.
    out.resize(out.len()+12*tile_bytes,0);
    out.resize(out.len()+2*tile_bytes,0);
    out.resize(out.len()+12*tile_bytes,0);
    out.resize(out.len()+8*tile_bytes,0);
    // Own neutral placeholder, local Java texture replaces it once.
    // A camada do bloco de redstone QA existe sempre (transparente sem
    // o gate) para a teia da mina abandonada manter o índice fixo.
    if crate::block::qa_redstone_block_enabled(){
        for _ in 0..(TILE_SIZE*TILE_SIZE){out.extend_from_slice(&[171,22,26,255]);}
    } else {
        out.resize(out.len()+tile_bytes,0);
    }
    for y in 0..TILE_SIZE as i32{for x in 0..TILE_SIZE as i32{
        out.extend_from_slice(&pixel_legado16(TILE_COBWEB,x*16/TILE_SIZE as i32,y*16/TILE_SIZE as i32));
    }}
    // Faixa das Câmaras QA: pixels da feature ou transparente, para os
    // tiles das cavernas manterem o índice fixo nos dois perfis.
    #[cfg(feature="qa-camaras")]
    for i in 0..TILE_CAMARAS_LAYERS {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                out.extend(crate::camara_desafio::pixel(i, x, y));
            }
        }
    }
    #[cfg(not(feature="qa-camaras"))]
    out.resize(out.len()+(TILE_CAMARAS_LAYERS as usize)*tile_bytes,0);
    // Cavernas: fallback procedural próprio por tile.
    for tile in TILE_SMOOTH_BASALT_SIDE..=TILE_CAVERN_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Bastião: blocos com fallback procedural + folhas do piglin e
    // do piglin bruto (procedural própria; o pacote do jogador
    // substitui em runtime via texpack, como as demais folhas).
    for tile in TILE_BLACKSTONE..=TILE_SOUL_LANTERN {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    out.extend_from_slice(&crate::mob_model::procedural_sheet(
        crate::mob_model::EntitySheet::Piglin,
    ));
    out.extend_from_slice(&crate::mob_model::procedural_sheet(
        crate::mob_model::EntitySheet::PiglinBrute,
    ));
    // Monumento oceânico: fallback procedural próprio por tile, no
    // fim do atlas (981..=990), depois do bastião.
    for tile in TILE_PRISMARINE..=TILE_MONUMENT_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Estruturas menores: fallback procedural próprio por tile, no
    // fim do atlas (991..=1002), depois do monumento.
    for tile in TILE_IRON_BARS..=TILE_MINOR_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Mansão da floresta: tábuas/totem procedurais + folhas do
    // evocador/vindicador/vex e presas, no fim do atlas
    // (1003..=1008), depois das estruturas menores.
    for tile in [TILE_DARK_OAK_PLANKS_MANSION, TILE_TOTEM] {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    out.extend_from_slice(&crate::mob_model::procedural_sheet(
        crate::mob_model::EntitySheet::Evoker,
    ));
    out.extend_from_slice(&crate::mob_model::procedural_sheet(
        crate::mob_model::EntitySheet::Vindicator,
    ));
    out.extend_from_slice(&crate::mob_model::procedural_sheet(
        crate::mob_model::EntitySheet::Vex,
    ));
    for design_y in 0..32 {
        let row: Vec<[u8; 4]> = (0..32)
            .map(|design_x| pixel32(TILE_EVOKER_FANGS, TILE_EVOKER_FANGS, design_x, design_y))
            .collect();
        for sub_y in 0..2 {
            for (design_x, base) in row.iter().enumerate() {
                for sub_x in 0..2 {
                    let px = detail64(
                        TILE_EVOKER_FANGS,
                        TILE_EVOKER_FANGS,
                        design_x as i32 * 2 + sub_x,
                        design_y * 2 + sub_y,
                        *base,
                    );
                    out.extend_from_slice(&px);
                }
            }
        }
    }
    // Estruturas restantes: fallback procedural próprio por tile,
    // no fim do atlas (1009..=1023), depois da mansão.
    for tile in TILE_CHISELED_SANDSTONE..=TILE_RESTANTES_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Mobs novos + jardim palido e arqueologia: fallback
    // procedural por tile, no fim do atlas (1024..=1089).
    for tile in TILE_PALE_OAK_LOG_SIDE..=TILE_ARQUEOLOGIA_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Mobs restantes: fallback procedural por tile, no fim do
    // atlas (1090..=1098), depois da arqueologia.
    for tile in TILE_ALLAY_BODY..=TILE_RESTANTES2_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Ferraria/enfeites: fallback procedural por tile, no fim do
    // atlas (1099..=1143), depois dos mobs restantes.
    for tile in TILE_SMITHING_TABLE_TOP..=TILE_FERRARIA_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Vela/corda/ensopado: fallback procedural por tile, no fim
    // do atlas (1144..=1171), depois da ferraria.
    for tile in TILE_CANDLE_COLORED_FIRST..=TILE_VELA_CORDA_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Jardim pálido completo: fallback procedural por tile, no
    // fim do atlas (1172..=1187), depois da vela/corda.
    for tile in TILE_PALE_STRIPPED_SIDE..=TILE_JARDIM_PALIDO_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Saque das fortalezas: fallback procedural por tile, no fim
    // do atlas (1188..=1192), depois do jardim pálido.
    for tile in TILE_CHAINMAIL_HELMET..=TILE_FORTALEZAS_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Tartaruga/capacete: fallback procedural por tile, no fim do
    // atlas (1193..=1203), depois das fortalezas.
    for tile in TILE_TURTLE_SCUTE..=TILE_TARTARUGA_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Golfinho: fallback procedural por tile, no fim do atlas
    // (1204..=1207), depois da tartaruga.
    for tile in TILE_DOLPHIN_BODY..=TILE_GOLFINHO_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Cobre completo: fallback procedural por tile, no fim do
    // atlas (1208..=1245), depois do golfinho.
    for tile in TILE_COBRE_FIRST..=TILE_COBRE_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Betula: fallback procedural por tile, no fim do atlas
    // (1246..=1250), depois do cobre.
    for tile in TILE_BETULA_LOG_SIDE..=TILE_BETULA_LAST {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Faixa da Cidade Ancestral QA: pixels da feature ou
    // transparente, para o atlas ter as mesmas camadas nos dois perfis.
    #[cfg(feature="qa-cidade-ancestral")]
    for i in 0..TILE_CIDADE_LAYERS {
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE { out.extend(crate::cidade_ancestral::pixel(i,x,y)); }
        }
    }
    #[cfg(not(feature="qa-cidade-ancestral"))]
    out.resize(out.len()+(TILE_CIDADE_LAYERS as usize)*tile_bytes,0);
    // Raposa: fallback procedural por tile, no fim do atlas
    // (1259..=1264), depois da faixa da Cidade Ancestral QA.
    for tile in TILE_RAPOSA_CORPO..=TILE_CONDUTOR_LAST+SPECIES_LOG_END_LAYERS {
        for design_y in 0..32 {
            let row: Vec<[u8; 4]> = (0..32)
                .map(|design_x| pixel32(tile, tile, design_x, design_y))
                .collect();
            for sub_y in 0..2 {
                for (design_x, base) in row.iter().enumerate() {
                    for sub_x in 0..2 {
                        let px = detail64(
                            tile,
                            tile,
                            design_x as i32 * 2 + sub_x,
                            design_y * 2 + sub_y,
                            *base,
                        );
                        out.extend_from_slice(&px);
                    }
                }
            }
        }
    }
    // Porta de ferro: fallback procedural (2 camadas no fim do
    // atlas normal; o pacote local substitui pelos tiles reais).
    crate::endgame::fortaleza::texturas(&mut out);
    #[cfg(feature="qa-end-chorus-runtime")]
    {
        // Original fallback art, local chorus_flower_dead replaces it
        // if present. Append only; all previous atlas layers are intact.
        let n=(TILE_SIZE*TILE_SIZE*4)as usize;
        assert_eq!(out.len(),usize::from(TILE_CHORUS_MATURE)*n);
        for y in 0..TILE_SIZE{for x in 0..TILE_SIZE{
            let k=((x/4).wrapping_mul(47)^(y/4).wrapping_mul(61)) as u8%27;
            let edge=x<8||y<8||x>=TILE_SIZE-8||y>=TILE_SIZE-8;
            out.extend_from_slice(&if edge{[56+k,37+k,70+k,255]}else{[92+k,67+k,104+k,255]});
        }}
    }
    #[cfg(feature="qa-composter-common-mesh")]
    {
        let n=(TILE_SIZE*TILE_SIZE*4)as usize;
        assert_eq!(out.len(),usize::from(TILE_COMPOSTER_READY)*n);
        for y in 0..TILE_SIZE{for x in 0..TILE_SIZE{
            let k=((x/4).wrapping_mul(67)^(y/4).wrapping_mul(79))as u8%31;
            out.extend_from_slice(&[129+k,105+k,72+k,255]);
        }}
    }
    #[cfg(feature="qa-lily-pad")]
    {
        let n=(TILE_SIZE*TILE_SIZE*4)as usize;assert_eq!(out.len(),usize::from(TILE_LILY_PAD)*n);
        // Original procedural leaf fallback; user's local pack can replace it.
        for y in 0..TILE_SIZE{for x in 0..TILE_SIZE{
            let dx=x as i32-32;let dy=y as i32-32;
            let inside=dx*dx+dy*dy<=29*29&&!(dx>=0&&dy.abs()*3<dx);
            let k=((x/4).wrapping_mul(41)^(y/4).wrapping_mul(73))as u8%22;
            out.extend_from_slice(&[43+k,96+k,38+k,if inside{255}else{0}]);
        }}
    }
    #[cfg(feature="qa-vine-native")]
    {
        let n=(TILE_SIZE*TILE_SIZE*4)as usize;assert_eq!(out.len(),usize::from(TILE_VINE)*n);
        // Own alpha-cutout vine art, not extracted Java pixels.
        for y in 0..TILE_SIZE{for x in 0..TILE_SIZE{
            let phase=y as i32/4;let xx=x as i32;
            let stem=(xx-(17+(phase%7)-3)).abs()<2||(xx-(45-(phase%9))).abs()<2;
            let leaf=((x/4+y/7*3)%11<3)&&((y%13)<9)&&((xx-17).abs()<13||(xx-43).abs()<12);
            let k=((x/4).wrapping_mul(23)^(y/4).wrapping_mul(71))as u8%36;
            out.extend_from_slice(&[48+k,95+k,39+k,if stem||leaf{255}else{0}]);
        }}
    }
    #[cfg(feature="qa-masmorra")]
    {
        out.resize(((ATLAS_LAYERS+4)*TILE_SIZE*TILE_SIZE*4) as usize,0);
        crate::masmorra::texturas(&mut out,TILE_SIZE);
    }
    #[cfg(feature="qa-tridente")]
    {
        out.resize(((ATLAS_LAYERS+8)*TILE_SIZE*TILE_SIZE*4) as usize,0);
        crate::tridente::textura(&mut out,TILE_SIZE);
    }
    #[cfg(feature="qa-stonecutter-native")]
    crate::stonecutter_native::append_atlas(&mut out);
    #[cfg(feature="qa-recovery-native-items")]
    crate::recovery_native::append_atlas(&mut out);
    #[cfg(feature="qa-hay-native")]
    crate::hay_native::append_atlas(&mut out);
    #[cfg(feature="qa-mycelium-native")]
    crate::mycelium_native::append_atlas(&mut out);
    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    if crate::stonecutter_station_qa::active(){out.resize((atlas_layers()*TILE_SIZE*TILE_SIZE*4) as usize,0);}
    #[cfg(feature="qa-recovery-compass-runtime")]
    if crate::recovery_qa::active(){out.resize((atlas_layers()*TILE_SIZE*TILE_SIZE*4) as usize,0);}
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    crate::chiseled_bookshelf_runtime::append_layers(&mut out);
    #[cfg(feature="qa-composter-runtime")]
    crate::composter_runtime::append_layers(&mut out);
    debug_assert_eq!(out.len(), (atlas_layers() * TILE_SIZE * TILE_SIZE * 4) as usize);
    out
}

/// Textura própria de 16x16, ampliada com nearest em coordenadas inteiras.
fn append_procedural_heart(out: &mut Vec<u8>) {
    const ART: [&[u8; 16]; 16] = [
        b"................",
        b"..####....####..",
        b".#++++#..#RRRR#.",
        b"#++RRRR##RRRRRr#",
        b"#+RRRRRRRRRRRrr#",
        b"#RRRRRRRRRRRRrr#",
        b".#RRRRRRRRRRrr#.",
        b"..#RRRRRRRRrr#..",
        b"...#RRRRRRrr#...",
        b"....#RRRRrr#....",
        b".....#RRrr#.....",
        b"......#rr#......",
        b".......##.......",
        b"................",
        b"................",
        b"................",
    ];
    for y in 0..TILE_SIZE as usize {
        for x in 0..TILE_SIZE as usize {
            let px = match ART[y * 16 / TILE_SIZE as usize][x * 16 / TILE_SIZE as usize] {
                b'#' => [96, 17, 44, 255],
                b'+' => [255, 164, 168, 255],
                b'R' => [233, 48, 77, 255],
                b'r' => [182, 30, 62, 255],
                _ => [0, 0, 0, 0],
            };
            out.extend_from_slice(&px);
        }
    }
}

/// Um nível de mipmap de um tile (média 2×2 do nível anterior).
/// `level` 0 = original 64×64; retorna (lado, pixels RGBA).
///
/// A média é PREMULTIPLICADA por alpha: pixel transparente (0,0,0,0)
/// não escurece a cor dos vizinhos opacos (sem franja preta nas
/// folhas/itens). O alpha é a média, com reforço de cobertura quando
/// a média já passa de 0,5 (tile majoritariamente opaco, ex. folhas
/// com ~12% de furos): o alpha sobe 35% do caminho até 1 a cada
/// nível, para a copa não sumir no longe pelo discard `tex.a < 0.5`
/// (cutout binário ganha reforço de cobertura, ver abaixo)
/// do shader. Tiles translúcidos (vidro, água de item) ficam com a
/// média pura.
pub fn tile_mip(atlas: &[u8], tile: u16, level: u32) -> (u32, Vec<u8>) {
    let tile_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let start = tile as usize * tile_bytes;
    let mut side = TILE_SIZE;
    let mut data: Vec<u8> = atlas[start..start + tile_bytes].to_vec();
    if level == 0 {
        return (side, data);
    }
    let cutout = mip_cutout(&data);
    for _ in 0..level {
        (side, data) = downsample_tile_mip(side, &data, cutout);
    }
    (side, data)
}

/// Dois buffers reaproveitados no upload de todas as camadas do atlas.
pub(crate) struct MipScratch {
    previous: Vec<u8>,
    next: Vec<u8>,
}

impl MipScratch {
    pub(crate) fn new() -> Self {
        let bytes=(TILE_SIZE*TILE_SIZE*4) as usize;
        Self { previous:Vec::with_capacity(bytes/4), next:Vec::with_capacity(bytes/16) }
    }

    /// Gera a cadeia uma vez preservando o alpha e a ordem do upload.
    pub(crate) fn visit(&mut self, atlas: &[u8], tile:u16, mut visit:impl FnMut(u32,u32,&[u8])) {
        let bytes=(TILE_SIZE*TILE_SIZE*4) as usize;
        let offset=usize::from(tile)*bytes;
        let base=&atlas[offset..offset+bytes];
        visit(0,TILE_SIZE,base);
        let (cutout, opaque) = mip_alpha_mode(base);
        let downsample = |side, source: &[u8], destination: &mut Vec<u8>| {
            if opaque {
                downsample_opaque_mip(side, source, destination)
            } else {
                downsample_tile_mip_into(side, source, cutout, destination)
            }
        };
        let mut side = downsample(TILE_SIZE, base, &mut self.previous);
        visit(1,side,&self.previous);
        for level in 2..MIP_LEVELS {
            let (source,destination)=if level%2==0 {
                (&self.previous,&mut self.next)
            } else {
                (&self.next,&mut self.previous)
            };
            side = downsample(side, source, destination);
            visit(level,side,destination);
        }
    }
}

fn mip_cutout(data: &[u8]) -> bool {
    mip_alpha_mode(data).0
}

fn mip_alpha_mode(data: &[u8]) -> (bool, bool) {
    if data.iter().skip(3).step_by(4).all(|&alpha| alpha == u8::MAX) {
        return (false, true);
    }
    // Tile cutout (alpha binário: planta, folhas, fio) precisa de
    // alpha que preserve a COBERTURA no mipmap: com a média pura, um
    // galho de 2px tem alpha médio ~0,25 no mip 2 e cai no discard
    // (< 0,5) em padrão quadriculado — a planta some/xadrez de longe.
    // Reforçar 1,55× por nível mantém a silhueta legível (engorda um
    // fio, como o alpha-to-coverage dos jogos profissionais). Tile
    // translúcido de verdade (vidro, rachadura) tem alpha intermediário
    // e fica com a média pura, sem virar leitoso de longe.
    let mut binary = 0usize;
    let mut transparent = 0usize;
    for px in data.chunks_exact(4) {
        if px[3] < 10 {
            binary += 1;
            transparent += 1;
        } else if px[3] > 245 {
            binary += 1;
        }
    }
    let n = (TILE_SIZE * TILE_SIZE) as usize;
    (binary * 100 >= n * 98 && transparent > 0 && transparent < n, false)
}

// With four opaque pixels, the original RGB expression is a sum of
// integers divided by four. All intermediates are exactly representable
// as f32; adding two before dividing implements the same half-up round.
fn downsample_opaque_mip(side: u32, data: &[u8], next: &mut Vec<u8>) -> u32 {
    debug_assert!(side >= 2 && side.is_power_of_two());
    let half = side / 2;
    let stride = side as usize * 4;
    next.resize((half * half * 4) as usize, 0);
    for (pair, out) in data.chunks_exact(stride * 2).zip(next.chunks_exact_mut(stride / 2)) {
        let (top, bottom) = pair.split_at(stride);
        for ((top, bottom), px) in top.chunks_exact(8).zip(bottom.chunks_exact(8)).zip(out.chunks_exact_mut(4)) {
            for c in 0..3 {
                let sum = u16::from(top[c]) + u16::from(top[c + 4])
                    + u16::from(bottom[c]) + u16::from(bottom[c + 4]);
                px[c] = ((sum + 2) / 4) as u8;
            }
            px[3] = u8::MAX;
        }
    }
    half
}

fn downsample_tile_mip(side: u32, data: &[u8], cutout: bool) -> (u32, Vec<u8>) {
    let mut next=Vec::new();
    let half=downsample_tile_mip_into(side,data,cutout,&mut next);
    (half,next)
}

fn downsample_tile_mip_into(side:u32,data:&[u8],cutout:bool,next:&mut Vec<u8>) -> u32 {
    let half = (side / 2).max(1);
    next.resize((half * half * 4) as usize,0);
    for y in 0..half {
        for x in 0..half {
            let mut alpha_sum = 0.0f32;
            let mut rgb_sum = [0.0f32; 3];
            for dy in 0..2 {
                for dx in 0..2 {
                    let sx = (x * 2 + dx).min(side - 1);
                    let sy = (y * 2 + dy).min(side - 1);
                    let i = ((sy * side + sx) * 4) as usize;
                    let a = data[i + 3] as f32 / 255.0;
                    alpha_sum += a;
                    for c in 0..3 {
                        rgb_sum[c] += data[i + c] as f32 * a;
                    }
                }
            }
            let mean_alpha = alpha_sum / 4.0;
            let out_alpha = if cutout {
                (mean_alpha * 1.55).min(1.0)
            } else if mean_alpha > 0.5 {
                mean_alpha + (1.0 - mean_alpha) * 0.35
            } else {
                mean_alpha
            };
            let o = ((y * half + x) * 4) as usize;
            if alpha_sum > 0.0 {
                for c in 0..3 {
                    next[o + c] = (rgb_sum[c] / alpha_sum).round().clamp(0.0, 255.0) as u8;
                }
            } else {
                // O pixel transparente também sobrescreve a camada anterior.
                next[o..o+3].fill(0);
            }
            next[o + 3] = (out_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    half
}

#[cfg(test)]
mod mip_chain_tests {
    use super::*;

    #[test]
    fn opaque_downsample_matches_all_possible_channel_sums() {
        let mut source = [255u8; 16];
        let mut output = Vec::new();
        for sum in 0u16..=1020 {
            let mut remaining = sum;
            for px in source.chunks_exact_mut(4) {
                let term = remaining.min(255);
                remaining -= term;
                px[0] = term as u8;
                px[1] = 255 - term as u8;
                px[2] = term as u8;
            }
            let (side, expected) = downsample_tile_mip(2, &source, false);
            assert_eq!(downsample_opaque_mip(2, &source, &mut output), side);
            assert_eq!(output, expected, "channel sum {sum}");
        }
    }

    #[test]
    fn upload_chain_matches_individual_levels_including_extra_layers() {
        let mut atlas = generate_atlas();
        let side = TILE_SIZE as usize;
        // Exercise opaque, cutout, and translucent layers outside the
        // base atlas, as used by runtime packs and item sprites.
        let first_extra = atlas.len() / (side * side * 4);
        for alpha_kind in 0..5 {
            for i in 0..side * side {
                let alpha = match alpha_kind {
                    0 => 255,
                    1 => if (i / side + i) % 5 == 1 { 0 } else { 255 },
                    2 => (i.wrapping_mul(17) % 256) as u8,
                    3 => if i == 1 { 254 } else { 255 },
                    _ => 0,
                };
                atlas.extend_from_slice(&[(i % 256) as u8, 92, 180, alpha]);
            }
        }
        let mut scratch=MipScratch::new();
        let buffers=[scratch.previous.as_ptr(),scratch.next.as_ptr()];
        for tile in 0..first_extra+5 {
            let mut count = 0;
            scratch.visit(&atlas, tile as u16, |level, side, data| {
                assert_eq!(level, count);
                let (expected_side, expected) = tile_mip(&atlas, tile as u16, count);
                assert_eq!(side, expected_side);
                assert_eq!(data, expected);
                count += 1;
            });
            assert_eq!(count, MIP_LEVELS);
            assert_eq!([scratch.previous.as_ptr(),scratch.next.as_ptr()],buffers,
                "o upload nao pode realocar temporarios por camada");
        }
    }
}

#[cfg(test)]
#[test]
fn approved_end_legacy_atlas_content_witness(){
    let bytes=generate_atlas();
    let stride=(TILE_SIZE*TILE_SIZE*4)as usize;
    #[cfg(feature="qa-vine-native")]
    let bytes={let off=TILE_VINE as usize*stride;let mut old=Vec::with_capacity(bytes.len()-stride);old.extend_from_slice(&bytes[..off]);old.extend_from_slice(&bytes[off+stride..]);old};
    #[cfg(feature="qa-lily-pad")]
    let bytes={
        let off=TILE_LILY_PAD as usize*stride;
        let mut prior=Vec::with_capacity(bytes.len()-stride);
        prior.extend_from_slice(&bytes[..off]);prior.extend_from_slice(&bytes[off+stride..]);prior
    };
    #[cfg(feature="qa-composter-common-mesh")]
    let bytes={
        let off=TILE_COMPOSTER_READY as usize*stride;
        let mut prior=Vec::with_capacity(bytes.len()-stride);
        prior.extend_from_slice(&bytes[..off]);prior.extend_from_slice(&bytes[off+stride..]);prior
    };
    #[cfg(feature="qa-end-chorus-runtime")]
    let old={
        let off=TILE_CHORUS_MATURE as usize*stride;assert!(off+stride<=bytes.len());
        let mut prior=Vec::with_capacity(bytes.len()-stride);
        prior.extend_from_slice(&bytes[..off]);prior.extend_from_slice(&bytes[off+stride..]);prior
    };
    #[cfg(not(feature="qa-end-chorus-runtime"))]
    let old=bytes;
    assert_eq!(old.len(),(atlas_layers()-END_CHORUS_EXTRA-COMMON_COMPOSTER_EXTRA-LILY_PAD_EXTRA-VINE_EXTRA)as usize*stride);
    println!("APPROVED_END_LEGACY_ATLAS_WITNESS layers={} sha={}",old.len()/stride,crate::updater::sha256_hex(&old));
}

#[cfg(test)]
#[test]
fn general51_original_main_atlas_exact_witness(){
    let bytes=generate_atlas();let stride=(TILE_SIZE*TILE_SIZE*4)as usize;
    #[cfg(feature="qa-mycelium-native")]
    let bytes={let off=crate::mycelium_native::TOP as usize*stride;assert_eq!(bytes.len(),off+3*stride);bytes[..off].to_vec()};
    #[cfg(feature="qa-hay-native")]
    let bytes={let off=crate::hay_native::TOP as usize*stride;assert_eq!(bytes.len(),off+stride);bytes[..off].to_vec()};
    #[cfg(feature="qa-recovery-native-items")]
    let bytes={let off=crate::recovery_native::START as usize*stride;assert_eq!(bytes.len(),off+5*stride);bytes[..off].to_vec()};
    #[cfg(feature="qa-stonecutter-native")]
    let bytes={let off=crate::stonecutter_native::TILES[0].0 as usize*stride;assert_eq!(bytes.len(),off+4*stride);bytes[..off].to_vec()};
    #[cfg(feature="qa-vine-native")]
    let bytes={let off=TILE_VINE as usize*stride;let mut old=Vec::with_capacity(bytes.len()-stride);old.extend_from_slice(&bytes[..off]);old.extend_from_slice(&bytes[off+stride..]);old};
    #[cfg(feature="qa-lily-pad")]
    let bytes={
        let off=TILE_LILY_PAD as usize*stride;
        let mut prior=Vec::with_capacity(bytes.len()-stride);
        prior.extend_from_slice(&bytes[..off]);prior.extend_from_slice(&bytes[off+stride..]);prior
    };
    #[cfg(feature="qa-composter-common-mesh")]
    let bytes={
        let offset=TILE_COMPOSTER_READY as usize*stride;
        assert_eq!(TILE_COMPOSTER_READY as u32,TILE_PORTA_FERRO_TOPO as u32+1+END_CHORUS_EXTRA);
        assert!(bytes.len()>=offset+stride);
        #[cfg(feature="qa-end-chorus-runtime")]
        assert_eq!(TILE_CHORUS_MATURE+1,TILE_COMPOSTER_READY);
        let mut old=Vec::with_capacity(bytes.len()-stride);
        old.extend_from_slice(&bytes[..offset]);old.extend_from_slice(&bytes[offset+stride..]);old
    };
    assert_eq!(bytes.len(),(atlas_layers()-COMMON_COMPOSTER_EXTRA-LILY_PAD_EXTRA-VINE_EXTRA-if cfg!(feature="qa-stonecutter-native"){4}else{0}-if cfg!(feature="qa-recovery-native-items"){5}else{0}-if cfg!(feature="qa-hay-native"){1}else{0}-if cfg!(feature="qa-mycelium-native"){3}else{0})as usize*stride);
    println!("GENERAL51_ORIGINAL_MAIN_ATLAS layers={} sha={}",bytes.len()/stride,crate::updater::sha256_hex(&bytes));
}
