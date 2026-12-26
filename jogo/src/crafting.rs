//! Crafting orientado a dados: receitas com forma (grade) e sem forma,
//! busca por grade 2x2 (inventário) ou 3x3 (bancada), tudo lógica pura.
//!
//! Receita com forma casa em qualquer posição da grade (bordas vazias são
//! aparadas) e espelhada na horizontal, como no modelo clássico — machado
//! virado para o outro lado também funciona.

use crate::item::{
    Inventory, ItemId, ItemRegistry, ItemStack, ITEM_ANVIL, ITEM_BED, ITEM_BOOK, ITEM_BOOKSHELF,
    ITEM_BREAD, ITEM_BUCKET, ITEM_CHARCOAL, ITEM_CHEST, ITEM_COAL, ITEM_COBBLESTONE,
    ITEM_CRAFTING_TABLE, ITEM_DIAMOND, ITEM_DIAMOND_AXE, ITEM_DIAMOND_HOE,
    ITEM_DIAMOND_PICKAXE, ITEM_DIAMOND_SHOVEL, ITEM_DIAMOND_SWORD, ITEM_ENCHANTING_TABLE,
    ITEM_FLINT, ITEM_FLINT_AND_STEEL, ITEM_FURNACE, ITEM_GLASS, ITEM_GLOWSTONE, ITEM_GLOWSTONE_DUST, ITEM_GOLD_NUGGET, ITEM_IRON_AXE, ITEM_IRON_BLOCK, ITEM_IRON_BOOTS,
    ITEM_IRON_CHESTPLATE, ITEM_IRON_HELMET, ITEM_IRON_HOE, ITEM_IRON_INGOT, ITEM_IRON_LEGGINGS,
    ITEM_IRON_PICKAXE, ITEM_IRON_SHOVEL, ITEM_IRON_SWORD, ITEM_LEATHER, ITEM_LEVER, ITEM_LOG,
    ITEM_OBSIDIAN, ITEM_PAPER, ITEM_QUARTZ, ITEM_QUARTZ_BLOCK, ITEM_PISTON, ITEM_PLANKS, ITEM_REDSTONE, ITEM_REDSTONE_LAMP,
    ITEM_REDSTONE_TORCH, ITEM_STICK, ITEM_STONE, ITEM_STONE_AXE, ITEM_STONE_BUTTON,
    ITEM_STONE_PICKAXE, ITEM_STONE_HOE, ITEM_STONE_SHOVEL, ITEM_STONE_SLAB, ITEM_STONE_STAIRS,
    ITEM_STONE_SWORD, ITEM_SUGAR, ITEM_SUGAR_CANE, ITEM_TORCH, ITEM_WHEAT, ITEM_WOODEN_AXE,
    ITEM_WOODEN_DOOR, ITEM_WOODEN_HOE, ITEM_WOODEN_PICKAXE, ITEM_WOODEN_SHOVEL,
    ITEM_WOODEN_SWORD, ITEM_WOOD_SLAB, ITEM_WOOD_STAIRS, ITEM_WOOL,
    ITEM_BASIC_CIRCUIT, ITEM_BATTERY, ITEM_BATTERY_MV, ITEM_CABLE_HV, ITEM_CABLE_LV,
    ITEM_CABLE_MV, ITEM_COMPRESSOR, ITEM_COMPRESSOR_MV, ITEM_CONDUIT_ADVANCED,
    ITEM_CONDUIT_BASIC, ITEM_CONDUIT_ELITE, ITEM_COPPER_INGOT, ITEM_COPPER_PLATE,
    ITEM_COPPER_WIRE, ITEM_CRUSHER, ITEM_CRUSHER_MV, ITEM_ELECTRIC_FURNACE,
    ITEM_CRAFTING_CPU, ITEM_ELECTRIC_FURNACE_MV, ITEM_GENERATOR, ITEM_GENERATOR_MV,
    ITEM_GOLD_INGOT, ITEM_GOLD_PLATE, ITEM_IRON_PLATE, ITEM_STORAGE_CELL_16K,
    ITEM_STORAGE_CELL_1K, ITEM_STORAGE_CELL_4K, ITEM_STORAGE_CONTROLLER,
    ITEM_STORAGE_CONTROLLER_MV, ITEM_STORAGE_DRIVE, ITEM_STORAGE_INTERFACE,
    ITEM_STORAGE_TERMINAL, ITEM_BELT, ITEM_BREWING_STAND, ITEM_COMPOSTER, ITEM_ELECTRIC_MOTOR, ITEM_GEAR, ITEM_GEARBOX,
    ITEM_HAND_CRANK, ITEM_HOPPER, ITEM_LARGE_GEAR, ITEM_MILLSTONE, ITEM_MIXER, ITEM_PRESS,
    ITEM_SAW, ITEM_SHAFT, ITEM_WATERWHEEL, ITEM_APPLE, ITEM_GOLDEN_APPLE,
    ITEM_GRINDSTONE, ITEM_LECTERN, ITEM_SMOOTH_STONE, ITEM_BLAZE_POWDER,
    ITEM_BLAZE_ROD, ITEM_ENDER_PEARL, ITEM_EYE_OF_ENDER, ITEM_INFERNAL_BRICKS,
    ITEM_NETHERRACK, ITEM_STONE_BRICKS,
    ITEM_ACACIA_LOG, ITEM_CAULDRON, ITEM_GUNPOWDER, ITEM_JUNGLE_LOG, ITEM_PRESSURE_PLATE,
    ITEM_SAND, ITEM_SANDSTONE, ITEM_SNOW_BLOCK, ITEM_SNOWBALL, ITEM_SPRUCE_LOG,
    ITEM_SPRUCE_PLANKS, ITEM_TNT,
    ITEM_CARROT, ITEM_FERMENTED_SPIDER_EYE, ITEM_GLASS_BOTTLE, ITEM_GLISTENING_MELON,
    ITEM_GOLDEN_CARROT, ITEM_INFERNAL_FUNGUS, ITEM_MAGMA, ITEM_MAGMA_CREAM, ITEM_MELON_BLOCK,
    ITEM_MELON_SEEDS, ITEM_MELON_SLICE, ITEM_SPIDER_EYE,
    ITEM_BEACON, ITEM_DIAMOND_BLOCK, ITEM_EMERALD, ITEM_EMERALD_BLOCK,
    ITEM_FIREWORK_ROCKET, ITEM_GOLD_BLOCK, ITEM_NETHER_STAR,
    ITEM_COBBLESTONE_WALL, ITEM_LANTERN, ITEM_OAK_FENCE, ITEM_OAK_FENCE_GATE,
    ITEM_OAK_TRAPDOOR, ITEM_RAIL, ITEM_IRON_NUGGET, ITEM_FISHING_ROD, ITEM_STRING,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub name: &'static str,
    /// Grade da receita, linha a linha (None = célula vazia).
    /// Vazio = receita sem forma, usando `ingredients`.
    pub pattern: Vec<Option<ItemId>>,
    pub width: usize,
    pub height: usize,
    /// Ingredientes de receita sem forma (com repetição).
    pub ingredients: Vec<ItemId>,
    pub output: ItemId,
    pub output_count: u8,
    /// (comum, pinheiro), apenas nas três receitas próprias de arranque.
    pub(crate) initial_planks: Option<(bool, bool)>,
}

impl Recipe {
    fn shaped(name: &'static str, rows: &[&[Option<ItemId>]], output: ItemId, count: u8) -> Self {
        let height = rows.len();
        let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut pattern = Vec::with_capacity(width * height);
        for row in rows {
            for x in 0..width {
                pattern.push(row.get(x).copied().flatten());
            }
        }
        let initial_planks = matches!(output, ITEM_CRAFTING_TABLE | ITEM_STICK | ITEM_WOODEN_PICKAXE)
            .then_some((true, true));
        Self { name, pattern, width, height, ingredients: Vec::new(), output, output_count: count, initial_planks }
    }

    fn shapeless(name: &'static str, ingredients: Vec<ItemId>, output: ItemId, count: u8) -> Self {
        Self {
            name,
            pattern: Vec::new(),
            width: 0,
            height: 0,
            ingredients,
            output,
            output_count: count,
            initial_planks: None,
        }
    }

    pub fn is_shapeless(&self) -> bool {
        self.pattern.is_empty()
    }
}

/// Tabela de receitas básicas (progressão inicial clássica).
pub fn recipes() -> Vec<Recipe> {
    use crate::item::{ITEM_CAKE, ITEM_EGG, ITEM_MILK_BUCKET};
    let milk = Some(ITEM_MILK_BUCKET);
    let sugar = Some(ITEM_SUGAR);
    let wheat = Some(ITEM_WHEAT);
    let p = Some(ITEM_PLANKS);
    let c = Some(ITEM_COBBLESTONE);
    let i = Some(ITEM_IRON_INGOT);
    let s = Some(ITEM_STICK);
    let w = Some(ITEM_WOOL);
    let r = Some(ITEM_REDSTONE);
    let st = Some(ITEM_STONE);
    let d = Some(ITEM_DIAMOND);
    let o = Some(ITEM_OBSIDIAN);
    let bk = Some(ITEM_BOOK);
    let ib = Some(ITEM_IRON_BLOCK);
    let n: Option<ItemId> = None;
    let mut result=vec![
        // Capacete de tartaruga: 5 escamas no desenho clássico.
        Recipe::shaped("capacete de tartaruga",&[&[Some(crate::item::ITEM_TURTLE_SCUTE),Some(crate::item::ITEM_TURTLE_SCUTE),Some(crate::item::ITEM_TURTLE_SCUTE)],&[Some(crate::item::ITEM_TURTLE_SCUTE),None,Some(crate::item::ITEM_TURTLE_SCUTE)]],crate::item::ITEM_TURTLE_HELMET,1),
        Recipe::shaped("suporte de armadura",&[&[s,s,s],&[None,s,None],&[s,Some(crate::item::ITEM_STONE_SLAB),s]],crate::item::ITEM_ARMOR_STAND,1),
        Recipe::shaped("vaso de flor",&[&[Some(crate::item::ITEM_BRICK),None,Some(crate::item::ITEM_BRICK)],&[None,Some(crate::item::ITEM_BRICK),None]],crate::item::ITEM_FLOWER_POT,1),
        Recipe::shaped("argila",&[&[Some(crate::item::ITEM_CLAY_BALL);2],&[Some(crate::item::ITEM_CLAY_BALL);2]],crate::item::ITEM_CLAY,1),
        Recipe::shapeless("moldura brilhante",vec![crate::item::ITEM_ITEM_FRAME,crate::item::ITEM_GLOW_INK_SAC],crate::item::ITEM_GLOW_ITEM_FRAME,1),
        Recipe::shaped("placa de carvalho",&[&[Some(ITEM_PLANKS);3],&[Some(ITEM_PLANKS);3],&[None,s,None]],crate::item::ITEM_OAK_SIGN,3),
        Recipe::shaped("placa suspensa de carvalho",&[&[Some(crate::item::ITEM_CHAIN),None,Some(crate::item::ITEM_CHAIN)],&[Some(crate::item::ITEM_STRIPPED_OAK_LOG);3],&[Some(crate::item::ITEM_STRIPPED_OAK_LOG);3]],crate::item::ITEM_OAK_HANGING_SIGN,6),
        // Java: pepita, barra, pepita na mesma coluna da bancada.
        Recipe::shaped("corrente de ferro",&[&[Some(ITEM_IRON_NUGGET)],&[Some(ITEM_IRON_INGOT)],&[Some(ITEM_IRON_NUGGET)]],crate::item::ITEM_CHAIN,1),
        Recipe::shaped("barril",&[&[p,Some(crate::item::ITEM_WOOD_SLAB),p],&[p,None,p],&[p,Some(crate::item::ITEM_WOOD_SLAB),p]],crate::item::ITEM_BARREL,1),
        Recipe::shaped("bloco musical",&[&[p,p,p],&[p,Some(crate::item::ITEM_REDSTONE),p],&[p,p,p]],crate::item::ITEM_NOTE_BLOCK,1),
        Recipe::shaped("colmeia", &[&[p,p,p],&[Some(crate::item::ITEM_HONEYCOMB);3],&[p,p,p]],crate::item::ITEM_BEEHIVE,1),
        Recipe::shaped("bloco de favo de mel", &[&[Some(crate::item::ITEM_HONEYCOMB);2],&[Some(crate::item::ITEM_HONEYCOMB);2]],crate::item::ITEM_HONEYCOMB_BLOCK,1),
        Recipe::shaped("bloco de mel", &[&[Some(crate::item::ITEM_HONEY_BOTTLE);2],&[Some(crate::item::ITEM_HONEY_BOTTLE);2]],crate::item::ITEM_HONEY_BLOCK,1),
        Recipe::shapeless("garrafas de mel",vec![crate::item::ITEM_HONEY_BLOCK,ITEM_GLASS_BOTTLE,ITEM_GLASS_BOTTLE,ITEM_GLASS_BOTTLE,ITEM_GLASS_BOTTLE],crate::item::ITEM_HONEY_BOTTLE,4),
        Recipe::shapeless("acucar de mel",vec![crate::item::ITEM_HONEY_BOTTLE],ITEM_SUGAR,3),
        Recipe::shaped("moldura de item", &[&[s,s,s], &[s,Some(ITEM_LEATHER),s], &[s,s,s]], crate::item::ITEM_ITEM_FRAME,1),
        Recipe::shaped(
            "defumador",
            &[&[n, Some(ITEM_LOG), n],
              &[Some(ITEM_LOG), Some(ITEM_FURNACE), Some(ITEM_LOG)],
              &[n, Some(ITEM_LOG), n]],
            crate::item::ITEM_SMOKER, 1,
        ),
        Recipe::shapeless("couro de pele de coelho", vec![crate::item::ITEM_RABBIT_HIDE;4], ITEM_LEATHER, 1),
        Recipe::shaped("cenoura no graveto",&[&[Some(crate::item::ITEM_FISHING_ROD),None],&[None,Some(crate::item::ITEM_CARROT)]],crate::item::ITEM_CARROT_ON_A_STICK,1),
        // Fauna infernal (porte PR #155): vara de fungo
        // distorcido, machado de ouro, flecha espectral
        // (4 flechas + pó luminoso = 2, clássico) e carga de fogo.
        Recipe::shaped("vara de fungo distorcido",&[&[Some(crate::item::ITEM_FISHING_ROD),None],&[None,Some(crate::fauna_infernal::ITEM_FUNGO_DISTORCIDO)]],crate::fauna_infernal::ITEM_VARA_FUNGO_DISTORCIDO,1),
        Recipe::shaped("machado de ouro",&[&[Some(ITEM_GOLD_INGOT),Some(ITEM_GOLD_INGOT)],&[Some(ITEM_GOLD_INGOT),s],&[n,s]],crate::fauna_infernal::ITEM_MACHADO_OURO,1),
        Recipe::shaped("flecha espectral",&[&[n,Some(crate::item::ITEM_ARROW),n],&[Some(crate::item::ITEM_ARROW),Some(ITEM_GLOWSTONE_DUST),Some(crate::item::ITEM_ARROW)],&[n,Some(crate::item::ITEM_ARROW),n]],crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,2),
        Recipe::shapeless("carga de fogo",vec![ITEM_GUNPOWDER,ITEM_BLAZE_POWDER,ITEM_COAL],crate::fauna_infernal::ITEM_CARGA_FOGO,3),
        Recipe::shapeless("tabuas", vec![ITEM_LOG], ITEM_PLANKS, 4),
        Recipe::shapeless("tabuas de betula", vec![crate::betula::ITEM_LOG], crate::betula::ITEM_PLANKS, 4),
        Recipe::shapeless("tabuas de tronco descascado", vec![crate::item::ITEM_STRIPPED_OAK_LOG], ITEM_PLANKS, 4),
        // Madeiras de bioma: pinheiro tem tábua própria (navio/templo);
        // selva/acácia viram tábuas comuns nesta etapa.
        Recipe::shapeless("tabuas de pinheiro", vec![ITEM_SPRUCE_LOG], ITEM_SPRUCE_PLANKS, 4),
        Recipe::shapeless("tabuas de carvalho escuro", vec![crate::item::ITEM_DARK_OAK_LOG], crate::item::ITEM_DARK_OAK_PLANKS, 4),
        Recipe::shaped("escada de carvalho escuro", &[&[Some(crate::item::ITEM_DARK_OAK_PLANKS),n,n],&[Some(crate::item::ITEM_DARK_OAK_PLANKS),Some(crate::item::ITEM_DARK_OAK_PLANKS),n],&[Some(crate::item::ITEM_DARK_OAK_PLANKS),Some(crate::item::ITEM_DARK_OAK_PLANKS),Some(crate::item::ITEM_DARK_OAK_PLANKS)]], crate::item::ITEM_DARK_OAK_STAIRS, 4),
        Recipe::shaped("laje de carvalho escuro", &[&[Some(crate::item::ITEM_DARK_OAK_PLANKS),Some(crate::item::ITEM_DARK_OAK_PLANKS),Some(crate::item::ITEM_DARK_OAK_PLANKS)]], crate::item::ITEM_DARK_OAK_SLAB, 6),
        Recipe::shapeless("tabuas de carvalho palido", vec![crate::item::ITEM_PALE_OAK_LOG], crate::item::ITEM_PALE_OAK_PLANKS, 4),
        // Jardim pálido completo: conjunto de madeira pálida nas
        // receitas clássicas da espécie, resina e coração fabricável
        // (tronco pálido em cima/baixo do bloco de resina).
        Recipe::shapeless("tabuas de tronco palido descascado", vec![crate::item::ITEM_STRIPPED_PALE_OAK_LOG], crate::item::ITEM_PALE_OAK_PLANKS, 4),
        Recipe::shapeless("tabuas de lenha palida", vec![crate::item::ITEM_PALE_OAK_WOOD], crate::item::ITEM_PALE_OAK_PLANKS, 4),
        Recipe::shapeless("tabuas de lenha palida descascada", vec![crate::item::ITEM_STRIPPED_PALE_OAK_WOOD], crate::item::ITEM_PALE_OAK_PLANKS, 4),
        Recipe::shaped("lenha de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_LOG);2],&[Some(crate::item::ITEM_PALE_OAK_LOG);2]], crate::item::ITEM_PALE_OAK_WOOD, 3),
        Recipe::shaped("lenha de carvalho palido descascada", &[&[Some(crate::item::ITEM_STRIPPED_PALE_OAK_LOG);2],&[Some(crate::item::ITEM_STRIPPED_PALE_OAK_LOG);2]], crate::item::ITEM_STRIPPED_PALE_OAK_WOOD, 3),
        Recipe::shaped("escada de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_PLANKS),n,n],&[Some(crate::item::ITEM_PALE_OAK_PLANKS),Some(crate::item::ITEM_PALE_OAK_PLANKS),n],&[Some(crate::item::ITEM_PALE_OAK_PLANKS);3]], crate::item::ITEM_PALE_OAK_STAIRS, 4),
        Recipe::shaped("laje de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_PLANKS);3]], crate::item::ITEM_PALE_OAK_SLAB, 6),
        Recipe::shaped("cerca de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_PLANKS),s,Some(crate::item::ITEM_PALE_OAK_PLANKS)],&[Some(crate::item::ITEM_PALE_OAK_PLANKS),s,Some(crate::item::ITEM_PALE_OAK_PLANKS)]], crate::item::ITEM_PALE_OAK_FENCE, 3),
        Recipe::shaped("portao de carvalho palido", &[&[s,Some(crate::item::ITEM_PALE_OAK_PLANKS),s],&[s,Some(crate::item::ITEM_PALE_OAK_PLANKS),s]], crate::item::ITEM_PALE_OAK_FENCE_GATE, 1),
        Recipe::shaped("porta de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_PLANKS);2],&[Some(crate::item::ITEM_PALE_OAK_PLANKS);2],&[Some(crate::item::ITEM_PALE_OAK_PLANKS);2]], crate::item::ITEM_PALE_OAK_DOOR, 3),
        Recipe::shaped("alcapao de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_PLANKS);3],&[Some(crate::item::ITEM_PALE_OAK_PLANKS);3]], crate::item::ITEM_PALE_OAK_TRAPDOOR, 2),
        Recipe::shapeless("botao de carvalho palido", vec![crate::item::ITEM_PALE_OAK_PLANKS], crate::item::ITEM_PALE_OAK_BUTTON, 1),
        Recipe::shaped("placa de pressao de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_PLANKS);2]], crate::item::ITEM_PALE_OAK_PRESSURE_PLATE, 1),
        Recipe::shaped("placa de carvalho palido", &[&[Some(crate::item::ITEM_PALE_OAK_PLANKS);3],&[Some(crate::item::ITEM_PALE_OAK_PLANKS);3],&[n,s,n]], crate::item::ITEM_PALE_OAK_SIGN, 3),
        Recipe::shaped("tapete de musgo palido", &[&[Some(crate::item::ITEM_PALE_MOSS_BLOCK);2]], crate::item::ITEM_PALE_MOSS_CARPET, 3),
        // Resina: bloco de 9 aglomerados (e desfaz), tijolos de 4
        // tijolos de resina (fundidos do aglomerado), escada/laje/muro.
        Recipe::shaped("bloco de resina", &[&[Some(crate::item::ITEM_RESIN_CLUMP);3],&[Some(crate::item::ITEM_RESIN_CLUMP);3],&[Some(crate::item::ITEM_RESIN_CLUMP);3]], crate::item::ITEM_RESIN_BLOCK, 1),
        Recipe::shapeless("aglomerados de resina", vec![crate::item::ITEM_RESIN_BLOCK], crate::item::ITEM_RESIN_CLUMP, 9),
        Recipe::shaped("tijolos de resina", &[&[Some(crate::item::ITEM_RESIN_BRICK);2],&[Some(crate::item::ITEM_RESIN_BRICK);2]], crate::item::ITEM_RESIN_BRICKS, 1),
        Recipe::shaped("escada de tijolos de resina", &[&[Some(crate::item::ITEM_RESIN_BRICKS),n,n],&[Some(crate::item::ITEM_RESIN_BRICKS),Some(crate::item::ITEM_RESIN_BRICKS),n],&[Some(crate::item::ITEM_RESIN_BRICKS);3]], crate::item::ITEM_RESIN_BRICK_STAIRS, 4),
        Recipe::shaped("laje de tijolos de resina", &[&[Some(crate::item::ITEM_RESIN_BRICKS);3]], crate::item::ITEM_RESIN_BRICK_SLAB, 6),
        Recipe::shaped("muro de tijolos de resina", &[&[Some(crate::item::ITEM_RESIN_BRICKS);3],&[Some(crate::item::ITEM_RESIN_BRICKS);3]], crate::item::ITEM_RESIN_BRICK_WALL, 6),
        Recipe::shaped("coracao de creaking", &[&[Some(crate::item::ITEM_PALE_OAK_LOG)],&[Some(crate::item::ITEM_RESIN_BLOCK)],&[Some(crate::item::ITEM_PALE_OAK_LOG)]], crate::item::ITEM_CREAKING_HEART, 1),
        // Ensopado suspeito de flor-olho (fechada ou aberta).
        Recipe::shapeless("ensopado suspeito (flor olho fechada)", vec![crate::item::ITEM_BROWN_MUSHROOM, crate::item::ITEM_RED_MUSHROOM, crate::item::ITEM_CLOSED_EYEBLOSSOM, crate::item::ITEM_BOWL], crate::item::ITEM_EYEBLOSSOM_STEW, 1),
        Recipe::shapeless("ensopado suspeito (flor olho aberta)", vec![crate::item::ITEM_BROWN_MUSHROOM, crate::item::ITEM_RED_MUSHROOM, crate::item::ITEM_OPEN_EYEBLOSSOM, crate::item::ITEM_BOWL], crate::item::ITEM_EYEBLOSSOM_STEW, 1),
        Recipe::shapeless("tabuas (selva)", vec![ITEM_JUNGLE_LOG], ITEM_PLANKS, 4),
        Recipe::shapeless("tabuas (acacia)", vec![ITEM_ACACIA_LOG], ITEM_PLANKS, 4),
        // Arenito 2x2 de areia, bloco de neve 2x2 de bolas (clássico).
        Recipe::shaped(
            "arenito",
            &[&[Some(ITEM_SAND), Some(ITEM_SAND)], &[Some(ITEM_SAND), Some(ITEM_SAND)]],
            ITEM_SANDSTONE,
            1,
        ),
        Recipe::shaped(
            "bloco de neve",
            &[&[Some(ITEM_SNOWBALL), Some(ITEM_SNOWBALL)], &[Some(ITEM_SNOWBALL), Some(ITEM_SNOWBALL)]],
            ITEM_SNOW_BLOCK,
            1,
        ),
        // TNT: pólvora e areia alternadas (clássico); placa: 2 pedras;
        // caldeirão: 7 ferros em U.
        Recipe::shaped(
            "tnt",
            &[
                &[Some(ITEM_GUNPOWDER), Some(ITEM_SAND), Some(ITEM_GUNPOWDER)],
                &[Some(ITEM_SAND), Some(ITEM_GUNPOWDER), Some(ITEM_SAND)],
                &[Some(ITEM_GUNPOWDER), Some(ITEM_SAND), Some(ITEM_GUNPOWDER)],
            ],
            ITEM_TNT,
            1,
        ),
        Recipe::shaped("placa de pressao", &[&[st, st]], ITEM_PRESSURE_PLATE, 1),
        Recipe::shaped(
            "caldeirao",
            &[&[i, n, i], &[i, n, i], &[i, i, i]],
            ITEM_CAULDRON,
            1,
        ),
        Recipe::shaped("armadura de lobo", &[&[Some(crate::item::ITEM_ARMADILLO_SCUTE),None,None],&[Some(crate::item::ITEM_ARMADILLO_SCUTE);3],&[Some(crate::item::ITEM_ARMADILLO_SCUTE),None,Some(crate::item::ITEM_ARMADILLO_SCUTE)]],crate::item::ITEM_WOLF_ARMOR,1),
        Recipe::shaped("pincel", &[&[Some(crate::item::ITEM_FEATHER)],&[Some(crate::item::ITEM_COPPER_INGOT)],&[Some(crate::item::ITEM_STICK)]],crate::item::ITEM_BRUSH,1),
        // Vaso decorado: 4 fragmentos de ceramica (ou tijolos) em
        // cruz, cantos e centro vazios; qualquer mistura serve
        // (ingredient_matches aceita fragmento no lugar do tijolo).
        Recipe::shaped("vaso decorado", &[&[n,Some(crate::item::ITEM_BRICK),n],&[Some(crate::item::ITEM_BRICK),n,Some(crate::item::ITEM_BRICK)],&[n,Some(crate::item::ITEM_BRICK),n]],crate::item::ITEM_DECORATED_POT,1),
        // Lama: terra + agua (o classico usa garrafa de agua, que
        // nao existe cheia como item; o balde faz o papel e volta
        // vazio pelo crafting_remainder).
        Recipe::shapeless("lama", vec![crate::item::ITEM_DIRT, crate::item::ITEM_WATER_BUCKET], crate::item::ITEM_MUD, 1),
        Recipe::shapeless("lama compactada", vec![crate::item::ITEM_MUD, ITEM_WHEAT], crate::item::ITEM_PACKED_MUD, 1),
        Recipe::shaped("tijolos de lama", &[&[Some(crate::item::ITEM_PACKED_MUD),Some(crate::item::ITEM_PACKED_MUD)],&[Some(crate::item::ITEM_PACKED_MUD),Some(crate::item::ITEM_PACKED_MUD)]], crate::item::ITEM_MUD_BRICKS, 4),
        Recipe::shapeless("terra grossa", vec![crate::item::ITEM_DIRT, crate::item::ITEM_DIRT, crate::item::ITEM_GRAVEL, crate::item::ITEM_GRAVEL], crate::item::ITEM_COARSE_DIRT, 4),
        Recipe::shaped("tesoura", &[&[n, i], &[i, n]], crate::item::ITEM_SHEARS, 1),
        Recipe::shaped("gravetos", &[&[p], &[p]], ITEM_STICK, 4),
        Recipe::shaped(
            "vara de pesca",
            &[&[n, n, s], &[n, s, Some(ITEM_STRING)], &[s, n, Some(ITEM_STRING)]],
            ITEM_FISHING_ROD,
            1,
        ),
        Recipe::shaped(
            "bussola", &[&[n, i, n], &[i, r, i], &[n, i, n]], crate::item::ITEM_COMPASS, 1
        ),
        Recipe::shaped(
            "barco de carvalho", &[&[p, n, p], &[p, p, p]], crate::item::ITEM_OAK_BOAT, 1
        ),
        Recipe::shaped(
            "escudo", &[&[p, i, p], &[p, p, p], &[n, p, n]], crate::item::ITEM_SHIELD, 1
        ),
        Recipe::shaped(
            "carrinho de mina", &[&[i, n, i], &[i, i, i]], crate::item::ITEM_MINECART, 1
        ),
        Recipe::shaped(
            "trilho energizado",
            &[&[Some(ITEM_GOLD_INGOT), n, Some(ITEM_GOLD_INGOT)],
              &[Some(ITEM_GOLD_INGOT), s, Some(ITEM_GOLD_INGOT)],
              &[Some(ITEM_GOLD_INGOT), r, Some(ITEM_GOLD_INGOT)]],
            crate::item::ITEM_POWERED_RAIL, 6
        ),
        Recipe::shaped(
            "trilho detector",
            &[&[i, n, i], &[i, Some(ITEM_PRESSURE_PLATE), i], &[i, r, i]],
            crate::item::ITEM_DETECTOR_RAIL, 6
        ),
        Recipe::shaped(
            "trilho ativador",
            &[&[i, s, i], &[i, Some(ITEM_REDSTONE_TORCH), i], &[i, s, i]],
            crate::item::ITEM_ACTIVATOR_RAIL, 6
        ),
        Recipe::shapeless(
            "sopa de beterraba",
            vec![crate::item::ITEM_BEETROOT; 6].into_iter().chain([crate::item::ITEM_BOWL]).collect(),
            crate::item::ITEM_BEETROOT_SOUP, 1,
        ),
        Recipe::shaped("escada de mao", &[&[s, n, s], &[s, s, s], &[s, n, s]], crate::item::ITEM_LADDER, 3),
        // Bambu (clássico): andaime 6 bambus + linha = 6;
        // bloco 9 bambus; tábuas 1 bloco = 2; mosaico sem laje
        // de bambu nesta frente: 2 tábuas empilhadas = 1
        // (aproximação declarada); 2 bambus = 1 graveto.
        Recipe::shaped("andaime", &[&[Some(crate::panda::ITEM_BAMBU), Some(ITEM_STRING), Some(crate::panda::ITEM_BAMBU)], &[Some(crate::panda::ITEM_BAMBU), n, Some(crate::panda::ITEM_BAMBU)], &[Some(crate::panda::ITEM_BAMBU), n, Some(crate::panda::ITEM_BAMBU)]], crate::panda::ITEM_ANDAIME, 6),
        Recipe::shaped("bloco de bambu", &[&[Some(crate::panda::ITEM_BAMBU); 3], &[Some(crate::panda::ITEM_BAMBU); 3], &[Some(crate::panda::ITEM_BAMBU); 3]], crate::panda::ITEM_BLOCO_BAMBU, 1),
        Recipe::shapeless("tabuas de bambu", vec![crate::panda::ITEM_BLOCO_BAMBU], crate::panda::ITEM_TABUAS, 2),
        Recipe::shaped("mosaico de bambu", &[&[Some(crate::panda::ITEM_TABUAS)], &[Some(crate::panda::ITEM_TABUAS)]], crate::panda::ITEM_MOSAICO, 1),
        Recipe::shaped("graveto de bambu", &[&[Some(crate::panda::ITEM_BAMBU)], &[Some(crate::panda::ITEM_BAMBU)]], ITEM_STICK, 1),
        Recipe::shaped("fogueira", &[&[n, s, n], &[s, Some(ITEM_COAL), s], &[Some(ITEM_LOG);3]], crate::item::ITEM_CAMPFIRE, 1),
        Recipe::shaped("tigelas", &[&[p, n, p], &[n, p, n]], crate::item::ITEM_BOWL, 4),
        // Java 1.21.1 pumpkin_pie is shapeless, including the 2x2 grid.
        Recipe::shaped("biscoito",&[&[Some(ITEM_WHEAT),Some(crate::dye_palette::COCOA_BEANS_ITEM),Some(ITEM_WHEAT)]],crate::item::ITEM_COOKIE,8),
        Recipe::shapeless("torta de abobora",vec![crate::item::ITEM_PUMPKIN,ITEM_SUGAR,crate::item::ITEM_EGG],crate::item::ITEM_PUMPKIN_PIE,1),
        // Java 1.21.1 recipes rabbit_stew_from_brown/red_mushroom.
        Recipe::shapeless("ensopado de coelho (marrom)",vec![crate::item::ITEM_BAKED_POTATO,crate::item::ITEM_COOKED_RABBIT,
            crate::item::ITEM_BOWL,crate::item::ITEM_CARROT,crate::item::ITEM_BROWN_MUSHROOM],crate::item::ITEM_RABBIT_STEW,1),
        Recipe::shapeless("ensopado de coelho (vermelho)",vec![crate::item::ITEM_BAKED_POTATO,crate::item::ITEM_COOKED_RABBIT,
            crate::item::ITEM_BOWL,crate::item::ITEM_CARROT,crate::item::ITEM_RED_MUSHROOM],crate::item::ITEM_RABBIT_STEW,1),
        Recipe::shapeless(
            "ensopado de cogumelos",
            vec![crate::item::ITEM_BROWN_MUSHROOM, crate::item::ITEM_RED_MUSHROOM, crate::item::ITEM_BOWL],
            crate::item::ITEM_MUSHROOM_STEW, 1,
        ),
        Recipe::shaped(
            "arco",
            &[
                &[n, s, Some(crate::item::ITEM_STRING)],
                &[s, n, Some(crate::item::ITEM_STRING)],
                &[n, s, Some(crate::item::ITEM_STRING)],
            ],
            crate::item::ITEM_BOW, 1,
        ),
        Recipe::shaped(
            "flechas", &[&[Some(ITEM_FLINT)], &[s], &[Some(crate::item::ITEM_FEATHER)]],
            crate::item::ITEM_ARROW, 4,
        ),
        Recipe::shaped("bancada de trabalho", &[&[p, p], &[p, p]], ITEM_CRAFTING_TABLE, 1),
        Recipe::shaped("tochas", &[&[Some(ITEM_COAL)], &[s]], ITEM_TORCH, 4),
        Recipe::shaped("tochas (carvao vegetal)", &[&[Some(ITEM_CHARCOAL)], &[s]], ITEM_TORCH, 4),
        Recipe::shaped(
            "bolo",
            &[&[milk, milk, milk], &[sugar, Some(ITEM_EGG), sugar], &[wheat, wheat, wheat]],
            ITEM_CAKE,
            1,
        ),
        Recipe::shaped("pao", &[&[Some(ITEM_WHEAT), Some(ITEM_WHEAT), Some(ITEM_WHEAT)]], ITEM_BREAD, 1),
        Recipe::shaped(
            "fornalha",
            &[&[c, c, c], &[c, n, c], &[c, c, c]],
            ITEM_FURNACE,
            1,
        ),
        // Construção/armazenamento (modelo clássico).
        Recipe::shaped("bau", &[&[p, p, p], &[p, n, p], &[p, p, p]], ITEM_CHEST, 1),
        Recipe::shaped("cama", &[&[w, w, w], &[p, p, p]], ITEM_BED, 1),
        Recipe::shaped(
            "porta de madeira",
            &[&[p, p], &[p, p], &[p, p]],
            ITEM_WOODEN_DOOR,
            3,
        ),
        Recipe::shaped("laje de madeira", &[&[p, p, p]], ITEM_WOOD_SLAB, 6),
        Recipe::shaped("laje de pedra", &[&[st, st, st]], ITEM_STONE_SLAB, 6),
        Recipe::shaped(
            "escada de madeira",
            &[&[p, n, n], &[p, p, n], &[p, p, p]],
            ITEM_WOOD_STAIRS,
            4,
        ),
        Recipe::shaped(
            "escada de pedra",
            &[&[c, n, n], &[c, c, n], &[c, c, c]],
            ITEM_STONE_STAIRS,
            4,
        ),
        // Redstone básico.
        Recipe::shaped("tocha de redstone", &[&[r], &[s]], ITEM_REDSTONE_TORCH, 1),
        Recipe::shaped("alavanca", &[&[s], &[c]], ITEM_LEVER, 1),
        Recipe::shaped("comparador de redstone", &[
            &[None, Some(ITEM_REDSTONE_TORCH), None],
            &[Some(ITEM_REDSTONE_TORCH), Some(crate::item::ITEM_QUARTZ), Some(ITEM_REDSTONE_TORCH)],
            &[Some(ITEM_STONE), Some(ITEM_STONE), Some(ITEM_STONE)],
        ], crate::item::ITEM_COMPARATOR, 1),
        Recipe::shaped("ejetor",&[&[c,c,c],&[c,None,c],&[c,r,c]],crate::item::ITEM_DROPPER,1),
        Recipe::shaped("dispensador",&[&[c,c,c],&[c,Some(crate::item::ITEM_BOW),c],&[c,r,c]],crate::item::ITEM_DISPENSER,1),
        Recipe::shaped("observador", &[
            &[c,c,c],
            &[r,r,Some(crate::item::ITEM_QUARTZ)],
            &[c,c,c],
        ],crate::item::ITEM_OBSERVER,1),
        Recipe::shaped("repetidor de redstone", &[
            &[Some(ITEM_REDSTONE_TORCH), Some(ITEM_REDSTONE), Some(ITEM_REDSTONE_TORCH)],
            &[Some(ITEM_STONE), Some(ITEM_STONE), Some(ITEM_STONE)],
        ], crate::item::ITEM_REPEATER, 1),
        Recipe::shapeless("botao de pedra", vec![ITEM_STONE], ITEM_STONE_BUTTON, 1),
        // Sem glowstone ainda: vidro cercado de redstone (substituto
        // documentado; a receita clássica volta com o Nether).
        Recipe::shaped(
            "lampada de redstone",
            &[&[n, r, n], &[r, Some(ITEM_GLASS), r], &[n, r, n]],
            ITEM_REDSTONE_LAMP,
            1,
        ),
        Recipe::shaped(
            "pistao",
            &[&[p, p, p], &[c, i, c], &[c, r, c]],
            ITEM_PISTON,
            1,
        ),
        // Encantamento/preparo: cadeia cana -> papel/acucar -> livro ->
        // estante/mesa; balde; bloco de ferro e bigorna.
        Recipe::shaped(
            "papel",
            &[&[Some(ITEM_SUGAR_CANE), Some(ITEM_SUGAR_CANE), Some(ITEM_SUGAR_CANE)]],
            ITEM_PAPER,
            3,
        ),
        Recipe::shapeless("acucar", vec![ITEM_SUGAR_CANE], ITEM_SUGAR, 1),
        Recipe::shapeless(
            "farinha de osso", vec![crate::item::ITEM_BONE], crate::item::ITEM_BONE_MEAL, 3,
        ),
        Recipe::shapeless(
            "livro",
            vec![ITEM_PAPER, ITEM_PAPER, ITEM_PAPER, ITEM_LEATHER],
            ITEM_BOOK,
            1,
        ),
        Recipe::shaped(
            "estante de livros",
            &[&[p, p, p], &[bk, bk, bk], &[p, p, p]],
            ITEM_BOOKSHELF,
            1,
        ),
        Recipe::shaped(
            "mesa de encantamento",
            &[&[n, bk, n], &[d, o, d], &[o, o, o]],
            ITEM_ENCHANTING_TABLE,
            1,
        ),
        Recipe::shaped(
            "bloco de ferro",
            &[&[i, i, i], &[i, i, i], &[i, i, i]],
            ITEM_IRON_BLOCK,
            1,
        ),
        Recipe::shapeless("barras de ferro", vec![ITEM_IRON_BLOCK], ITEM_IRON_INGOT, 9),
        Recipe::shaped(
            "bigorna",
            &[&[ib, ib, ib], &[n, i, n], &[i, i, i]],
            ITEM_ANVIL,
            1,
        ),
        Recipe::shaped("balde", &[&[i, n, i], &[n, i, n]], ITEM_BUCKET, 1),
        // Portal/infernal: isqueiro clássico (ferro + sílex, sem forma),
        // pedra luminosa e bloco de quartzo em 2x2, pepitas de ouro e a
        // receita clássica da lâmpada (agora que há pedra luminosa).
        Recipe::shapeless(
            "isqueiro",
            vec![ITEM_IRON_INGOT, ITEM_FLINT],
            ITEM_FLINT_AND_STEEL,
            1,
        ),
        Recipe::shaped(
            "pedra luminosa",
            &[
                &[Some(ITEM_GLOWSTONE_DUST), Some(ITEM_GLOWSTONE_DUST)],
                &[Some(ITEM_GLOWSTONE_DUST), Some(ITEM_GLOWSTONE_DUST)],
            ],
            ITEM_GLOWSTONE,
            1,
        ),
        Recipe::shaped(
            "bloco de quartzo",
            &[
                &[Some(ITEM_QUARTZ), Some(ITEM_QUARTZ)],
                &[Some(ITEM_QUARTZ), Some(ITEM_QUARTZ)],
            ],
            ITEM_QUARTZ_BLOCK,
            1,
        ),
        Recipe::shaped(
            "lampada de redstone (pedra luminosa)",
            &[&[n, r, n], &[r, Some(ITEM_GLOWSTONE), r], &[n, r, n]],
            ITEM_REDSTONE_LAMP,
            1,
        ),
        Recipe::shaped(
            "barra de ouro (pepitas)",
            &[
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
            ],
            crate::item::ITEM_GOLD_INGOT,
            1,
        ),
        Recipe::shapeless(
            "pepitas de ouro",
            vec![crate::item::ITEM_GOLD_INGOT],
            ITEM_GOLD_NUGGET,
            9,
        ),
        // Armadura de ferro (formas clássicas).
        Recipe::shaped("capacete de ferro", &[&[i, i, i], &[i, n, i]], ITEM_IRON_HELMET, 1),
        Recipe::shaped(
            "peitoral de ferro",
            &[&[i, n, i], &[i, i, i], &[i, i, i]],
            ITEM_IRON_CHESTPLATE,
            1,
        ),
        Recipe::shaped(
            "calca de ferro",
            &[&[i, i, i], &[i, n, i], &[i, n, i]],
            ITEM_IRON_LEGGINGS,
            1,
        ),
        Recipe::shaped("botas de ferro", &[&[i, n, i], &[i, n, i]], ITEM_IRON_BOOTS, 1),
        // Armaduras de couro/ouro/diamante (formas clássicas).
        // Netherita não tem receita: só melhoria na mesa de ferraria.
        Recipe::shaped("capuz de couro", &[&[Some(ITEM_LEATHER), Some(ITEM_LEATHER), Some(ITEM_LEATHER)], &[Some(ITEM_LEATHER), n, Some(ITEM_LEATHER)]], crate::item::ITEM_LEATHER_HELMET, 1),
        Recipe::shaped("tunica de couro", &[&[Some(ITEM_LEATHER), n, Some(ITEM_LEATHER)], &[Some(ITEM_LEATHER), Some(ITEM_LEATHER), Some(ITEM_LEATHER)], &[Some(ITEM_LEATHER), Some(ITEM_LEATHER), Some(ITEM_LEATHER)]], crate::item::ITEM_LEATHER_CHESTPLATE, 1),
        Recipe::shaped("calca de couro", &[&[Some(ITEM_LEATHER), Some(ITEM_LEATHER), Some(ITEM_LEATHER)], &[Some(ITEM_LEATHER), n, Some(ITEM_LEATHER)], &[Some(ITEM_LEATHER), n, Some(ITEM_LEATHER)]], crate::item::ITEM_LEATHER_LEGGINGS, 1),
        Recipe::shaped("botas de couro", &[&[Some(ITEM_LEATHER), n, Some(ITEM_LEATHER)], &[Some(ITEM_LEATHER), n, Some(ITEM_LEATHER)]], crate::item::ITEM_LEATHER_BOOTS, 1),
        Recipe::shaped("capacete de ouro", &[&[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)], &[Some(ITEM_GOLD_INGOT), n, Some(ITEM_GOLD_INGOT)]], crate::item::ITEM_GOLDEN_HELMET, 1),
        Recipe::shaped("peitoral de ouro", &[&[Some(ITEM_GOLD_INGOT), n, Some(ITEM_GOLD_INGOT)], &[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)], &[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)]], crate::item::ITEM_GOLDEN_CHESTPLATE, 1),
        Recipe::shaped("calca de ouro", &[&[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)], &[Some(ITEM_GOLD_INGOT), n, Some(ITEM_GOLD_INGOT)], &[Some(ITEM_GOLD_INGOT), n, Some(ITEM_GOLD_INGOT)]], crate::item::ITEM_GOLDEN_LEGGINGS, 1),
        Recipe::shaped("botas de ouro", &[&[Some(ITEM_GOLD_INGOT), n, Some(ITEM_GOLD_INGOT)], &[Some(ITEM_GOLD_INGOT), n, Some(ITEM_GOLD_INGOT)]], crate::item::ITEM_GOLDEN_BOOTS, 1),
        Recipe::shaped("capacete de diamante", &[&[d, d, d], &[d, n, d]], crate::item::ITEM_DIAMOND_HELMET, 1),
        Recipe::shaped("peitoral de diamante", &[&[d, n, d], &[d, d, d], &[d, d, d]], crate::item::ITEM_DIAMOND_CHESTPLATE, 1),
        Recipe::shaped("calca de diamante", &[&[d, d, d], &[d, n, d], &[d, n, d]], crate::item::ITEM_DIAMOND_LEGGINGS, 1),
        Recipe::shaped("botas de diamante", &[&[d, n, d], &[d, n, d]], crate::item::ITEM_DIAMOND_BOOTS, 1),
        // Mesa de ferraria: 2 ferros sobre 4 tábuas (clássico).
        Recipe::shaped("mesa de ferraria", &[&[i, i], &[p, p], &[p, p]], crate::item::ITEM_SMITHING_TABLE, 1),
        // Lingote de netherita: 4 fragmentos + 4 ouros, sem forma.
        Recipe::shapeless("lingote de netherita", vec![crate::item::ITEM_NETHERITE_SCRAP, crate::item::ITEM_NETHERITE_SCRAP, crate::item::ITEM_NETHERITE_SCRAP, crate::item::ITEM_NETHERITE_SCRAP, ITEM_GOLD_INGOT, ITEM_GOLD_INGOT, ITEM_GOLD_INGOT, ITEM_GOLD_INGOT], crate::item::ITEM_NETHERITE_INGOT, 1),
        Recipe::shaped("bloco de cobre", &[&[Some(ITEM_COPPER_INGOT), Some(ITEM_COPPER_INGOT), Some(ITEM_COPPER_INGOT)], &[Some(ITEM_COPPER_INGOT), Some(ITEM_COPPER_INGOT), Some(ITEM_COPPER_INGOT)], &[Some(ITEM_COPPER_INGOT), Some(ITEM_COPPER_INGOT), Some(ITEM_COPPER_INGOT)]], crate::item::ITEM_COPPER_BLOCK, 1),
        Recipe::shapeless("lingotes de cobre", vec![crate::item::ITEM_COPPER_BLOCK], ITEM_COPPER_INGOT, 9),
        // ---- tech unificada: materiais e primeira linha ----
        // Placa manual (2 barras -> 1 placa, com perda) destrava o fio
        // antes do compressor; com compressor, 1 barra -> 1 placa.
        Recipe::shapeless("placa de ferro (manual)", vec![ITEM_IRON_INGOT, ITEM_IRON_INGOT], ITEM_IRON_PLATE, 1),
        Recipe::shapeless("placa de cobre (manual)", vec![ITEM_COPPER_INGOT, ITEM_COPPER_INGOT], ITEM_COPPER_PLATE, 1),
        Recipe::shapeless("placa de ouro (manual)", vec![ITEM_GOLD_INGOT, ITEM_GOLD_INGOT], ITEM_GOLD_PLATE, 1),
        Recipe::shapeless("fios de cobre", vec![ITEM_COPPER_PLATE], ITEM_COPPER_WIRE, 2),
        // Circuito básico: placa de ferro + fio + redstone (placeholder
        // de progressão, sem árvore GTCEu completa ainda).
        Recipe::shaped(
            "circuito basico",
            &[
                &[r, Some(ITEM_COPPER_WIRE), r],
                &[Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE)],
                &[r, Some(ITEM_COPPER_WIRE), r],
            ],
            ITEM_BASIC_CIRCUIT,
            1,
        ),
        // Cabo por tier: fio vira cabo de baixa; média/alta sobem o tier
        // com placa do metal do tier.
        Recipe::shaped(
            "cabos de baixa voltagem",
            &[&[Some(ITEM_COPPER_WIRE), Some(ITEM_COPPER_WIRE), Some(ITEM_COPPER_WIRE)]],
            ITEM_CABLE_LV,
            3,
        ),
        Recipe::shapeless(
            "cabo de media voltagem",
            vec![ITEM_CABLE_LV, ITEM_IRON_PLATE],
            ITEM_CABLE_MV,
            1,
        ),
        Recipe::shapeless(
            "cabo de alta voltagem",
            vec![ITEM_CABLE_MV, ITEM_GOLD_PLATE],
            ITEM_CABLE_HV,
            1,
        ),
        // Conduíte único: básico de placa+vidro+redstone; avançado e
        // elite sobem com circuito/placa de ouro.
        Recipe::shaped(
            "conduites basicos",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_GLASS), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_GLASS), r, Some(ITEM_GLASS)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_GLASS), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_CONDUIT_BASIC,
            4,
        ),
        Recipe::shapeless(
            "conduite avancado",
            vec![ITEM_CONDUIT_BASIC, ITEM_BASIC_CIRCUIT],
            ITEM_CONDUIT_ADVANCED,
            1,
        ),
        Recipe::shapeless(
            "conduite elite",
            vec![ITEM_CONDUIT_ADVANCED, ITEM_GOLD_PLATE],
            ITEM_CONDUIT_ELITE,
            1,
        ),
        // Máquinas base (baixa voltagem). Gerador/bateria/compressor não
        // pedem circuito (bootstrap); triturador/fornalha elétrica pedem.
        Recipe::shaped(
            "gerador a carvao",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_COPPER_WIRE), Some(ITEM_FURNACE), Some(ITEM_COPPER_WIRE)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_GENERATOR,
            1,
        ),
        Recipe::shaped(
            "bateria",
            &[
                &[Some(ITEM_IRON_PLATE), r, Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_COPPER_WIRE), r, Some(ITEM_COPPER_WIRE)],
                &[Some(ITEM_IRON_PLATE), r, Some(ITEM_IRON_PLATE)],
            ],
            ITEM_BATTERY,
            1,
        ),
        Recipe::shaped(
            "compressor",
            &[
                &[Some(ITEM_IRON_PLATE), c, Some(ITEM_IRON_PLATE)],
                &[c, Some(ITEM_PISTON), c],
                &[Some(ITEM_IRON_PLATE), c, Some(ITEM_IRON_PLATE)],
            ],
            ITEM_COMPRESSOR,
            1,
        ),
        Recipe::shaped(
            "triturador eletrico",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_FLINT), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_COPPER_WIRE), Some(ITEM_BASIC_CIRCUIT), Some(ITEM_COPPER_WIRE)],
                &[c, Some(ITEM_IRON_PLATE), c],
            ],
            ITEM_CRUSHER,
            1,
        ),
        Recipe::shaped(
            "fornalha eletrica",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_COPPER_WIRE), Some(ITEM_FURNACE), Some(ITEM_COPPER_WIRE)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_BASIC_CIRCUIT), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_ELECTRIC_FURNACE,
            1,
        ),
        // Variantes de média voltagem: máquina comum + circuito + placa
        // de ouro (mais rápidas, consomem na voltagem média).
        Recipe::shapeless("gerador (media voltagem)", vec![ITEM_GENERATOR, ITEM_BASIC_CIRCUIT, ITEM_GOLD_PLATE], ITEM_GENERATOR_MV, 1),
        Recipe::shapeless("bateria (media voltagem)", vec![ITEM_BATTERY, ITEM_BASIC_CIRCUIT, ITEM_GOLD_PLATE], ITEM_BATTERY_MV, 1),
        Recipe::shapeless("compressor (media voltagem)", vec![ITEM_COMPRESSOR, ITEM_BASIC_CIRCUIT, ITEM_GOLD_PLATE], ITEM_COMPRESSOR_MV, 1),
        Recipe::shapeless("triturador (media voltagem)", vec![ITEM_CRUSHER, ITEM_BASIC_CIRCUIT, ITEM_GOLD_PLATE], ITEM_CRUSHER_MV, 1),
        Recipe::shapeless("fornalha eletrica (media voltagem)", vec![ITEM_ELECTRIC_FURNACE, ITEM_BASIC_CIRCUIT, ITEM_GOLD_PLATE], ITEM_ELECTRIC_FURNACE_MV, 1),
        // ---- armazenamento digital unificado ----
        // Tudo depois do circuito básico + conduíte, sem depender do
        // infernal: controlador/drive/terminal/interface/CPU e células.
        Recipe::shaped(
            "controlador de armazenamento",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_BASIC_CIRCUIT), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_COPPER_WIRE), r, Some(ITEM_COPPER_WIRE)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_BASIC_CIRCUIT), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_STORAGE_CONTROLLER,
            1,
        ),
        Recipe::shapeless("controlador (media voltagem)", vec![ITEM_STORAGE_CONTROLLER, ITEM_BASIC_CIRCUIT, ITEM_GOLD_PLATE], ITEM_STORAGE_CONTROLLER_MV, 1),
        Recipe::shaped(
            "drive de celulas",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_GLASS), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_BASIC_CIRCUIT), Some(ITEM_CHEST), Some(ITEM_BASIC_CIRCUIT)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_GLASS), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_STORAGE_DRIVE,
            1,
        ),
        Recipe::shaped(
            "terminal de armazenamento",
            &[
                &[Some(ITEM_GLASS), Some(ITEM_GLASS), Some(ITEM_GLASS)],
                &[Some(ITEM_BASIC_CIRCUIT), Some(ITEM_IRON_PLATE), Some(ITEM_BASIC_CIRCUIT)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_STORAGE_TERMINAL,
            1,
        ),
        Recipe::shaped(
            "interface de armazenamento",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_BASIC_CIRCUIT), Some(ITEM_CONDUIT_BASIC), Some(ITEM_BASIC_CIRCUIT)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_STORAGE_INTERFACE,
            1,
        ),
        Recipe::shaped(
            "cpu de crafting",
            &[
                &[Some(ITEM_BASIC_CIRCUIT), Some(ITEM_GLASS), Some(ITEM_BASIC_CIRCUIT)],
                &[Some(ITEM_GOLD_PLATE), Some(ITEM_BASIC_CIRCUIT), Some(ITEM_GOLD_PLATE)],
                &[Some(ITEM_BASIC_CIRCUIT), Some(ITEM_IRON_PLATE), Some(ITEM_BASIC_CIRCUIT)],
            ],
            ITEM_CRAFTING_CPU,
            1,
        ),
        Recipe::shaped(
            "celula de armazenamento 1k",
            &[
                &[r, Some(ITEM_GLASS), r],
                &[Some(ITEM_COPPER_WIRE), Some(ITEM_BASIC_CIRCUIT), Some(ITEM_COPPER_WIRE)],
                &[r, Some(ITEM_GLASS), r],
            ],
            ITEM_STORAGE_CELL_1K,
            1,
        ),
        Recipe::shapeless("celula de armazenamento 4k", vec![ITEM_STORAGE_CELL_1K, ITEM_BASIC_CIRCUIT, ITEM_GOLD_PLATE], ITEM_STORAGE_CELL_4K, 1),
        Recipe::shapeless("celula de armazenamento 16k", vec![ITEM_STORAGE_CELL_4K, ITEM_BASIC_CIRCUIT, ITEM_DIAMOND], ITEM_STORAGE_CELL_16K, 1),
        // ---- cinética própria: madeira/pedra primeiro, motor depois ----
        // Eixo e engrenagem são de madeira (linha barata sem eletricidade);
        // correia usa lã como lona placeholder; funil é o clássico de ferro.
        Recipe::shaped("eixos", &[&[s], &[p], &[s]], ITEM_SHAFT, 2),
        Recipe::shaped(
            "engrenagem",
            &[&[n, p, n], &[p, s, p], &[n, p, n]],
            ITEM_GEAR,
            1,
        ),
        Recipe::shapeless(
            "engrenagem grande",
            vec![ITEM_GEAR, ITEM_PLANKS, ITEM_PLANKS, ITEM_PLANKS, ITEM_PLANKS],
            ITEM_LARGE_GEAR,
            1,
        ),
        Recipe::shaped(
            "caixa de transmissao",
            &[&[p, Some(ITEM_GEAR), p], &[Some(ITEM_GEAR), Some(ITEM_SHAFT), Some(ITEM_GEAR)], &[p, Some(ITEM_GEAR), p]],
            ITEM_GEARBOX,
            1,
        ),
        Recipe::shaped(
            "roda dagua",
            &[&[p, p, p], &[p, Some(ITEM_SHAFT), p], &[p, p, p]],
            ITEM_WATERWHEEL,
            1,
        ),
        Recipe::shapeless("manivela", vec![ITEM_SHAFT, ITEM_STICK], ITEM_HAND_CRANK, 1),
        Recipe::shaped(
            "motor eletrico",
            &[
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
                &[Some(ITEM_COPPER_WIRE), Some(ITEM_BASIC_CIRCUIT), Some(ITEM_SHAFT)],
                &[Some(ITEM_IRON_PLATE), Some(ITEM_COPPER_WIRE), Some(ITEM_IRON_PLATE)],
            ],
            ITEM_ELECTRIC_MOTOR,
            1,
        ),
        Recipe::shaped(
            "moedor cinetico",
            &[&[c, c, c], &[c, Some(ITEM_SHAFT), c], &[c, c, c]],
            ITEM_MILLSTONE,
            1,
        ),
        Recipe::shaped(
            "prensa mecanica",
            &[&[i, Some(ITEM_SHAFT), i], &[i, n, i], &[Some(ITEM_IRON_PLATE), c, Some(ITEM_IRON_PLATE)]],
            ITEM_PRESS,
            1,
        ),
        Recipe::shaped(
            "misturador cinetico",
            &[&[p, Some(ITEM_SHAFT), p], &[p, Some(ITEM_BUCKET), p], &[p, p, p]],
            ITEM_MIXER,
            1,
        ),
        Recipe::shaped(
            "serraria cinetica",
            &[&[i, i, i], &[p, Some(ITEM_SHAFT), p], &[p, p, p]],
            ITEM_SAW,
            1,
        ),
        Recipe::shaped(
            "correias transportadoras",
            &[&[w, w, w], &[Some(ITEM_SHAFT), n, Some(ITEM_SHAFT)]],
            ITEM_BELT,
            3,
        ),
        Recipe::shaped(
            "funil",
            &[&[i, n, i], &[i, Some(ITEM_CHEST), i], &[n, i, n]],
            ITEM_HOPPER,
            1,
        ),
        // Ferramentas de madeira.
        Recipe::shaped("picareta de madeira", &[&[p, p, p], &[n, s, n], &[n, s, n]], ITEM_WOODEN_PICKAXE, 1),
        Recipe::shaped("machado de madeira", &[&[p, p], &[p, s], &[n, s]], ITEM_WOODEN_AXE, 1),
        Recipe::shaped("pa de madeira", &[&[p], &[s], &[s]], ITEM_WOODEN_SHOVEL, 1),
        Recipe::shaped("espada de madeira", &[&[p], &[p], &[s]], ITEM_WOODEN_SWORD, 1),
        Recipe::shaped("enxada de madeira", &[&[p, p], &[n, s], &[n, s]], ITEM_WOODEN_HOE, 1),
        // Ferramentas de pedra.
        Recipe::shaped("picareta de pedra", &[&[c, c, c], &[n, s, n], &[n, s, n]], ITEM_STONE_PICKAXE, 1),
        Recipe::shaped("machado de pedra", &[&[c, c], &[c, s], &[n, s]], ITEM_STONE_AXE, 1),
        Recipe::shaped("pa de pedra", &[&[c], &[s], &[s]], ITEM_STONE_SHOVEL, 1),
        Recipe::shaped("espada de pedra", &[&[c], &[c], &[s]], ITEM_STONE_SWORD, 1),
        Recipe::shaped("enxada de pedra", &[&[c, c], &[n, s], &[n, s]], ITEM_STONE_HOE, 1),
        // Ferramentas de ferro (a barra vem da fornalha, fase seguinte).
        Recipe::shaped("picareta de ferro", &[&[i, i, i], &[n, s, n], &[n, s, n]], ITEM_IRON_PICKAXE, 1),
        Recipe::shaped("machado de ferro", &[&[i, i], &[i, s], &[n, s]], ITEM_IRON_AXE, 1),
        Recipe::shaped("pa de ferro", &[&[i], &[s], &[s]], ITEM_IRON_SHOVEL, 1),
        Recipe::shaped("espada de ferro", &[&[i], &[i], &[s]], ITEM_IRON_SWORD, 1),
        Recipe::shaped("enxada de ferro", &[&[i, i], &[n, s], &[n, s]], ITEM_IRON_HOE, 1),
        // Ferramentas de diamante (obsidiana exige picareta de diamante).
        Recipe::shaped("picareta de diamante", &[&[d, d, d], &[n, s, n], &[n, s, n]], ITEM_DIAMOND_PICKAXE, 1),
        Recipe::shaped("machado de diamante", &[&[d, d], &[d, s], &[n, s]], ITEM_DIAMOND_AXE, 1),
        Recipe::shaped("pa de diamante", &[&[d], &[s], &[s]], ITEM_DIAMOND_SHOVEL, 1),
        Recipe::shaped("espada de diamante", &[&[d], &[d], &[s]], ITEM_DIAMOND_SWORD, 1),
        Recipe::shaped("enxada de diamante", &[&[d, d], &[n, s], &[n, s]], ITEM_DIAMOND_HOE, 1),
        // ---- vila/aldeões: estações de trabalho e maçã dourada ----
        // Formas clássicas onde existem.
        Recipe::shaped(
            "composteira",
            &[&[Some(ITEM_WOOD_SLAB), n, Some(ITEM_WOOD_SLAB)], &[Some(ITEM_WOOD_SLAB), n, Some(ITEM_WOOD_SLAB)], &[Some(ITEM_WOOD_SLAB), Some(ITEM_WOOD_SLAB), Some(ITEM_WOOD_SLAB)]],
            ITEM_COMPOSTER,
            1,
        ),
        Recipe::shaped(
            "rebolo",
            &[&[s, Some(ITEM_SMOOTH_STONE), s], &[p, n, p]],
            ITEM_GRINDSTONE,
            1,
        ),
        Recipe::shaped(
            "atril",
            &[&[Some(ITEM_WOOD_SLAB), Some(ITEM_WOOD_SLAB), Some(ITEM_WOOD_SLAB)], &[n, Some(ITEM_BOOKSHELF), n], &[n, Some(ITEM_WOOD_SLAB), n]],
            ITEM_LECTERN,
            1,
        ),
        // Suporte de poções clássico: vara de blaze sobre pedregulho.
        Recipe::shaped(
            "suporte de pocoes",
            &[&[n, Some(ITEM_BLAZE_ROD), n], &[c, c, c]],
            ITEM_BREWING_STAND,
            1,
        ),
        Recipe::shaped(
            "maca dourada",
            &[
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_APPLE), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
            ],
            ITEM_GOLDEN_APPLE,
            1,
        ),
        // Progressão final: tijolos da fortaleza, tijolos infernais,
        // pó de blaze e olho do vazio (pérola + pó, sem forma).
        Recipe::shaped("tijolos de pedra", &[&[st, st], &[st, st]], ITEM_STONE_BRICKS, 4),
        Recipe::shaped(
            "tijolos infernais",
            &[&[Some(ITEM_NETHERRACK), Some(ITEM_NETHERRACK)], &[Some(ITEM_NETHERRACK), Some(ITEM_NETHERRACK)]],
            ITEM_INFERNAL_BRICKS,
            4,
        ),
        Recipe::shapeless("po de blaze", vec![ITEM_BLAZE_ROD], ITEM_BLAZE_POWDER, 2),
        Recipe::shapeless(
            "olho do vazio",
            vec![ITEM_ENDER_PEARL, ITEM_BLAZE_POWDER],
            ITEM_EYE_OF_ENDER,
            1,
        ),
        Recipe::shaped("baú do Ender", &[&[o, o, o], &[o, Some(ITEM_EYE_OF_ENDER), o], &[o, o, o]],
            crate::item::ITEM_ENDER_CHEST, 1),
        // ---- alquimia: garrafa e ingredientes preparados ----
        // Garrafa de vidro em V (clássico: 3 garrafas).
        Recipe::shaped(
            "garrafas de vidro",
            &[&[Some(ITEM_GLASS), n, Some(ITEM_GLASS)], &[n, Some(ITEM_GLASS), n]],
            ITEM_GLASS_BOTTLE,
            3,
        ),
        // Melancia reluzente e cenoura dourada: 8 pepitas ao redor.
        Recipe::shaped(
            "fatia de melancia reluzente",
            &[
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_MELON_SLICE), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
            ],
            ITEM_GLISTENING_MELON,
            1,
        ),
        Recipe::shaped(
            "cenoura dourada",
            &[
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_CARROT), Some(ITEM_GOLD_NUGGET)],
                &[Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET), Some(ITEM_GOLD_NUGGET)],
            ],
            ITEM_GOLDEN_CARROT,
            1,
        ),
        // Olho fermentado: olho + açúcar + fungo infernal (substituto
        // contido do cogumelo marrom, que não existe ainda).
        Recipe::shapeless(
            "olho de aranha fermentado",
            vec![ITEM_SPIDER_EYE, ITEM_SUGAR, ITEM_INFERNAL_FUNGUS],
            ITEM_FERMENTED_SPIDER_EYE,
            1,
        ),
        // Creme de magma: bloco de magma + pó de blaze (substituto
        // contido da bola de slime, que não existe ainda).
        Recipe::shapeless(
            "creme de magma",
            vec![ITEM_MAGMA, ITEM_BLAZE_POWDER],
            ITEM_MAGMA_CREAM,
            1,
        ),
        Recipe::shapeless("sementes de abobora",vec![crate::item::ITEM_PUMPKIN],crate::item::ITEM_PUMPKIN_SEEDS,4),
        // Bastião: pedra negra polida e tijolos, como no clássico
        // (2x2 rende 4). Entalhada/lascada e lanterna de alma não
        // têm receita aqui (sem laje polida nem tocha de alma).
        Recipe::shaped("pedra negra polida",&[&[Some(crate::item::ITEM_BLACKSTONE);2],&[Some(crate::item::ITEM_BLACKSTONE);2]],crate::item::ITEM_POLISHED_BLACKSTONE,4),
        Recipe::shaped("tijolos de pedra negra polida",&[&[Some(crate::item::ITEM_POLISHED_BLACKSTONE);2],&[Some(crate::item::ITEM_POLISHED_BLACKSTONE);2]],crate::item::ITEM_POLISHED_BLACKSTONE_BRICKS,4),
        Recipe::shaped("lanterna de abobora",&[&[Some(crate::item::ITEM_CARVED_PUMPKIN)],&[Some(ITEM_TORCH)]],crate::item::ITEM_JACK_O_LANTERN,1),
        Recipe::shapeless("sementes de melancia", vec![ITEM_MELON_SLICE], ITEM_MELON_SEEDS, 1),
        Recipe::shaped(
            "melancia",
            &[
                &[Some(ITEM_MELON_SLICE), Some(ITEM_MELON_SLICE), Some(ITEM_MELON_SLICE)],
                &[Some(ITEM_MELON_SLICE), Some(ITEM_MELON_SLICE), Some(ITEM_MELON_SLICE)],
                &[Some(ITEM_MELON_SLICE), Some(ITEM_MELON_SLICE), Some(ITEM_MELON_SLICE)],
            ],
            ITEM_MELON_BLOCK,
            1,
        ),
        // Farol clássico: vidro ao redor, estrela do vazio no meio,
        // obsidiana embaixo.
        Recipe::shaped(
            "farol",
            &[
                &[Some(ITEM_GLASS), Some(ITEM_GLASS), Some(ITEM_GLASS)],
                &[Some(ITEM_GLASS), Some(ITEM_NETHER_STAR), Some(ITEM_GLASS)],
                &[o, o, o],
            ],
            ITEM_BEACON,
            1,
        ),
        // Blocos minerais da pirâmide do farol (9 = 1 bloco, desfaz).
        Recipe::shaped(
            "bloco de ouro",
            &[
                &[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)],
                &[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)],
                &[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)],
            ],
            ITEM_GOLD_BLOCK,
            1,
        ),
        Recipe::shapeless("barras de ouro", vec![ITEM_GOLD_BLOCK], ITEM_GOLD_INGOT, 9),
        // Monumento oceânico, receitas clássicas (saco de tinta faz
        // o papel do corante preto, que não existe como item aqui).
        Recipe::shaped("prismarina",
            &[&[Some(crate::item::ITEM_PRISMARINE_SHARD);2],&[Some(crate::item::ITEM_PRISMARINE_SHARD);2]],
            crate::item::ITEM_PRISMARINE,1),
        Recipe::shaped("tijolos de prismarina",
            &[&[Some(crate::item::ITEM_PRISMARINE_SHARD);3],&[Some(crate::item::ITEM_PRISMARINE_SHARD);3],&[Some(crate::item::ITEM_PRISMARINE_SHARD);3]],
            crate::item::ITEM_PRISMARINE_BRICKS,1),
        Recipe::shaped("prismarina escura",
            &[&[Some(crate::item::ITEM_PRISMARINE_SHARD);3],
              &[Some(crate::item::ITEM_PRISMARINE_SHARD),Some(crate::item::ITEM_INK_SAC),Some(crate::item::ITEM_PRISMARINE_SHARD)],
              &[Some(crate::item::ITEM_PRISMARINE_SHARD);3]],
            crate::item::ITEM_DARK_PRISMARINE,1),
        Recipe::shaped("lanterna do mar",
            &[&[Some(crate::item::ITEM_PRISMARINE_SHARD),Some(crate::item::ITEM_PRISMARINE_CRYSTALS),Some(crate::item::ITEM_PRISMARINE_SHARD)],
              &[Some(crate::item::ITEM_PRISMARINE_CRYSTALS),Some(crate::item::ITEM_PRISMARINE_SHARD),Some(crate::item::ITEM_PRISMARINE_CRYSTALS)],
              &[Some(crate::item::ITEM_PRISMARINE_SHARD),Some(crate::item::ITEM_PRISMARINE_CRYSTALS),Some(crate::item::ITEM_PRISMARINE_SHARD)]],
            crate::item::ITEM_SEA_LANTERN,1),
        // Condutor oceânico clássico: coração do mar no centro,
        // 8 conchas de náutilo ao redor.
        Recipe::shaped("condutor oceanico",
            &[&[Some(crate::item::ITEM_NAUTILUS_SHELL);3],
              &[Some(crate::item::ITEM_NAUTILUS_SHELL),Some(crate::item::ITEM_HEART_OF_THE_SEA),Some(crate::item::ITEM_NAUTILUS_SHELL)],
              &[Some(crate::item::ITEM_NAUTILUS_SHELL);3]],
            crate::condutor::ITEM,1),
        // Estruturas menores, receitas clássicas.
        Recipe::shaped("grades de ferro",
            &[&[Some(ITEM_IRON_INGOT);3],&[Some(ITEM_IRON_INGOT);3]],
            crate::item::ITEM_IRON_BARS,16),
        Recipe::shapeless("tabuas de carvalho escuro",
            vec![crate::item::ITEM_DARK_OAK_LOG],crate::item::ITEM_DARK_OAK_PLANKS,4),
        Recipe::shaped(
            "bloco de diamante",
            &[&[d, d, d], &[d, d, d], &[d, d, d]],
            ITEM_DIAMOND_BLOCK,
            1,
        ),
        Recipe::shapeless("diamantes", vec![ITEM_DIAMOND_BLOCK], ITEM_DIAMOND, 9),
        Recipe::shaped(
            "bloco de esmeralda",
            &[
                &[Some(ITEM_EMERALD), Some(ITEM_EMERALD), Some(ITEM_EMERALD)],
                &[Some(ITEM_EMERALD), Some(ITEM_EMERALD), Some(ITEM_EMERALD)],
                &[Some(ITEM_EMERALD), Some(ITEM_EMERALD), Some(ITEM_EMERALD)],
            ],
            ITEM_EMERALD_BLOCK,
            1,
        ),
        Recipe::shapeless("esmeraldas", vec![ITEM_EMERALD_BLOCK], ITEM_EMERALD, 9),
        // Blocos faltantes (v12), receitas clássicas: cerca
        // tábua/graveto/tábua ×2 = 3; portão invertido = 1;
        // alçapão 6 tábuas = 2; muro 6 pedregulhos = 6; lanterna
        // pepitas de ferro ao redor da tocha; trilho ferro/
        // graveto/ferro em colunas = 16.
        Recipe::shaped(
            "cerca de carvalho",
            &[&[p, s, p], &[p, s, p]],
            ITEM_OAK_FENCE,
            3,
        ),
        Recipe::shaped(
            "portao de carvalho",
            &[&[s, p, s], &[s, p, s]],
            ITEM_OAK_FENCE_GATE,
            1,
        ),
        Recipe::shaped(
            "alcapao de carvalho",
            &[&[p, p, p], &[p, p, p]],
            ITEM_OAK_TRAPDOOR,
            2,
        ),
        Recipe::shaped(
            "muro de pedregulho",
            &[&[c, c, c], &[c, c, c]],
            ITEM_COBBLESTONE_WALL,
            6,
        ),
        Recipe::shaped(
            "lanterna",
            &[
                &[Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET)],
                &[Some(ITEM_IRON_NUGGET), Some(ITEM_TORCH), Some(ITEM_IRON_NUGGET)],
                &[Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET)],
            ],
            ITEM_LANTERN,
            1,
        ),
        // Pepita de ferro: barra desfaz em 9, 9 refazem a barra.
        Recipe::shapeless("pepitas de ferro", vec![ITEM_IRON_INGOT], ITEM_IRON_NUGGET, 9),
        Recipe::shaped(
            "barra de ferro (pepitas)",
            &[
                &[Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET)],
                &[Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET)],
                &[Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET), Some(ITEM_IRON_NUGGET)],
            ],
            ITEM_IRON_INGOT,
            1,
        ),
        Recipe::shaped(
            "trilho",
            &[&[i, n, i], &[i, s, i], &[i, n, i]],
            ITEM_RAIL,
            16,
        ),
        // Foguete de papel dos élitros: papel + pólvora = 3.
        Recipe::shapeless(
            "foguete de papel",
            vec![ITEM_PAPER, ITEM_GUNPOWDER],
            ITEM_FIREWORK_ROCKET,
            3,
        ),
    ];
    use crate::dye_palette::{DyeColor as C,DANDELION_ITEM,COCOA_BEANS_ITEM};
    let string=Some(ITEM_STRING);
    result.push(Recipe::shaped("la", &[&[string,string],&[string,string]],ITEM_WOOL,1));

    // Desde Java 1.20 uma lã já tingida pode ser recolorida para
    // qualquer outra cor. Não introduz receita que consuma corante
    // para manter a mesma cor.
    for source in C::ALL {
        result.push(Recipe::shaped("quadro",&[&[s,s,s],&[s,Some(source.wool()),s],&[s,s,s]],crate::item::ITEM_PAINTING,1));
        for target in C::ALL {
            if source!=target {
                result.push(Recipe::shapeless(target.art().wool_name,vec![source.wool(),target.dye()],target.wool(),1));
            }
        }
    }
    for (input,color) in [(crate::item::ITEM_BONE_MEAL,C::White),(crate::item::ITEM_FLOWER,C::Red),
        (crate::item::ITEM_BEETROOT,C::Red),(DANDELION_ITEM,C::Yellow),(crate::item::ITEM_LAPIS,C::Blue),
        (COCOA_BEANS_ITEM,C::Brown)] {
        result.push(Recipe::shapeless(color.art().dye_name,vec![input],color.dye(),1));
    }
    // A bolsa de tinta é uma frente separada. Sem o ItemId registrado,
    // não oferecemos uma receita inalcançável neste candidato.
    let ink=ItemId(685);
    if ItemRegistry::new().get(ink).is_some_and(|item|item.name=="bolsa de tinta") {
        result.push(Recipe::shapeless(C::Black.art().dye_name,vec![ink],C::Black.dye(),1));
    }
    for (inputs,out,count) in [
        (vec![C::Red,C::Yellow],C::Orange,2),(vec![C::Red,C::White],C::Pink,2),
        (vec![C::Green,C::White],C::Lime,2),(vec![C::Blue,C::White],C::LightBlue,2),
        (vec![C::Blue,C::Green],C::Cyan,2),(vec![C::Red,C::Blue],C::Purple,2),
        (vec![C::Black,C::White],C::Gray,2),(vec![C::Gray,C::White],C::LightGray,2),
        (vec![C::Black,C::White,C::White],C::LightGray,3),
        (vec![C::Purple,C::Pink],C::Magenta,2),(vec![C::Blue,C::Red,C::Pink],C::Magenta,3),
        (vec![C::Blue,C::Red,C::Red,C::White],C::Magenta,4),
    ] {
        result.push(Recipe::shapeless(out.art().dye_name,inputs.into_iter().map(C::dye).collect(),out.dye(),count));
    }
    #[cfg(feature="experimental-jukebox")]
    {
        let mut recipe=Recipe::shaped("toca-discos",&[&[p,p,p],&[p,d,p],&[p,p,p]],crate::jukebox::JUKEBOX_ITEM,1);
        recipe.initial_planks=Some((true,true));
        result.push(recipe);
    }
    // Vanilla crafting_special_tippedarrow: eight normal arrows
    // surrounding one lingering potion in an exact 3x3 grid.
    let a=Some(crate::item::ITEM_ARROW);
    for potion in crate::lingering::ids(){
        let out=crate::lingering::tipped(potion).unwrap();
        result.push(Recipe::shaped("flecha com efeito",&[&[a,a,a],&[a,Some(potion),a],&[a,a,a]],out,8));
    }
    // Cavernas especiais (receitas do Java).
    {
        use crate::item as it;
        let shard=Some(it::ITEM_AMETHYST_SHARD);
        result.push(Recipe::shaped("bloco de ametista",&[&[shard,shard],&[shard,shard]],it::ITEM_AMETHYST_BLOCK,1));
        result.push(Recipe::shaped("vidro fume",&[&[None,shard,None],&[shard,Some(ITEM_GLASS),shard],&[None,shard,None]],it::ITEM_TINTED_GLASS,2));
        result.push(Recipe::shaped("luneta",&[&[shard],&[Some(ITEM_COPPER_INGOT)],&[Some(ITEM_COPPER_INGOT)]],it::ITEM_SPYGLASS,1));
        result.push(Recipe::shaped("tapete de musgo",&[&[Some(it::ITEM_MOSS_BLOCK),Some(it::ITEM_MOSS_BLOCK)]],it::ITEM_MOSS_CARPET,3));
        let pointed=Some(it::ITEM_POINTED_DRIPSTONE);
        result.push(Recipe::shaped("bloco de gotejamento",&[&[pointed,pointed],&[pointed,pointed]],it::ITEM_DRIPSTONE_BLOCK,1));
        result.push(Recipe::shapeless("terra enraizada",vec![crate::item::ITEM_DIRT,it::ITEM_HANGING_ROOTS],it::ITEM_ROOTED_DIRT,1));
    }
    // Duplicação de molde (clássico): molde + 7 diamantes + bloco
    // base do padrão -> 2 moldes. Vale para enfeite e melhoria.
    {
        let mut templates: Vec<(ItemId, ItemId)> = crate::ferraria::PATTERNS
            .iter().map(|p| (p.template, p.duplication_base)).collect();
        templates.push((crate::item::ITEM_TRIM_NETHERITE_UPGRADE, ITEM_NETHERRACK));
        let registry = ItemRegistry::new();
        for (template, base) in templates {
            let mut ingredients = vec![template, base];
            ingredients.extend([ITEM_DIAMOND; 7]);
            let name = registry.get(template).map(|d| d.name).unwrap_or("molde de ferraria");
            result.push(Recipe::shapeless(name, ingredients, template, 2));
        }
    }
    if crate::block::qa_redstone_block_enabled(){
        result.push(Recipe::shaped("bloco de redstone",&[&[r;3],&[r;3],&[r;3]],crate::item::ITEM_REDSTONE_BLOCK,1));
        result.push(Recipe::shapeless("po de redstone",vec![crate::item::ITEM_REDSTONE_BLOCK],ITEM_REDSTONE,9));
    }
    #[cfg(feature="qa-camaras")]
    {
        use crate::camara_desafio as cd;
        result.push(Recipe::shaped("Maça de impacto", &[&[Some(cd::NUCLEO)], &[Some(crate::item::ITEM_BREEZE_ROD)]], cd::MACA, 1));
        for (i, extra) in [(0,ITEM_STONE_BRICKS),(8,ITEM_IRON_INGOT),(16,ITEM_WOODEN_DOOR),
            (24,ITEM_GLOWSTONE),(32,ITEM_PLANKS),(64,ITEM_SMOOTH_STONE),(72,ITEM_STONE),
            (80,ITEM_COBBLESTONE),(81,ITEM_QUARTZ),(82,ITEM_FLINT)] {
            result.push(Recipe::shapeless(cd::nome(i), vec![ITEM_COPPER_PLATE,extra],
                ItemId(cd::BASE+i), 1));
        }
        for i in (0..80).filter(|&i| i%8 < 4 && cd::fechado(i)==i) {
            result.push(Recipe::shapeless(cd::nome(i),vec![ItemId(cd::BASE+i),crate::item::ITEM_HONEYCOMB],
                ItemId(cd::BASE+i+4),1));
        }
    }
    // Vela/corda/ensopado (classico): vela = fio sobre favo de mel;
    // tingimento de qualquer vela (sem cor ou ja colorida) com
    // corante; trela = 4 fios + bola de slime rende 2; ensopado
    // suspeito = tigela + cogumelos + flor define o efeito;
    // corante das flores novas.
    {
        use crate::item as it;
        result.push(Recipe::shaped("vela",&[&[Some(it::ITEM_STRING)],&[Some(it::ITEM_HONEYCOMB)]],it::ITEM_CANDLE,1));
        for target in C::ALL {
            for source in std::iter::once(None).chain(C::ALL.into_iter().map(Some)) {
                if source!=Some(target) {
                    result.push(Recipe::shapeless(crate::vela_corda::candle_name(target),
                        vec![crate::vela_corda::candle_item(source),target.dye()],
                        crate::vela_corda::candle_item(Some(target)),1));
                }
            }
        }
        let fio=Some(it::ITEM_STRING);
        result.push(Recipe::shaped("trela",
            &[&[fio,fio,None],&[fio,Some(it::ITEM_SLIME_BALL),None],&[None,None,fio]],
            it::ITEM_LEAD,2));
        let flores=[crate::dye_palette::DANDELION_ITEM,it::ITEM_FLOWER]
            .into_iter().chain((0..crate::vela_corda::FLOWERS.len()).map(crate::vela_corda::flower_item));
        for flor in flores {
            if let Some(stew)=crate::vela_corda::stew_from_flower(flor) {
                result.push(Recipe::shapeless("ensopado suspeito",
                    vec![it::ITEM_BOWL,it::ITEM_BROWN_MUSHROOM,it::ITEM_RED_MUSHROOM,flor],stew,1));
            }
        }
        // Azaleia no ensopado: sem efeito (ensopado generico).
        result.push(Recipe::shapeless("ensopado suspeito",
            vec![it::ITEM_BOWL,it::ITEM_BROWN_MUSHROOM,it::ITEM_RED_MUSHROOM,it::ITEM_AZALEA],
            it::ITEM_SUSPICIOUS_STEW,1));
        for (i,flor) in crate::vela_corda::FLOWERS.iter().enumerate() {
            result.push(Recipe::shapeless(flor.dye.art().dye_name,
                vec![crate::vela_corda::flower_item(i)],flor.dye.dye(),1));
        }
    }
    // Cobre completo (clássico): cortado de 4 blocos, escada/laje/
    // grade do cortado, porta/alçapão/para-raios de barras,
    // lâmpada de blocos + vara de blaze + redstone, bloco bruto
    // de 9 cobres brutos e encerar qualquer variante com favo.
    // Cada estágio/cera tem a sua receita com o ingrediente do
    // mesmo estágio/cera, como no clássico.
    {
        use crate::cobre::{item as cobre_item, nome as cobre_nome, Familia as F};
        use crate::item as it;
        for waxed in [false,true] {
            for stage in 0..4u8 {
                let bloco=Some(cobre_item(F::Bloco,stage,waxed));
                let cortado=Some(cobre_item(F::Cortado,stage,waxed));
                result.push(Recipe::shaped(cobre_nome(F::Cortado,stage,waxed),
                    &[&[bloco,bloco],&[bloco,bloco]],
                    cobre_item(F::Cortado,stage,waxed),4));
                result.push(Recipe::shaped(cobre_nome(F::Escada,stage,waxed),
                    &[&[cortado,None,None],&[cortado,cortado,None],&[cortado,cortado,cortado]],
                    cobre_item(F::Escada,stage,waxed),4));
                result.push(Recipe::shaped(cobre_nome(F::Laje,stage,waxed),
                    &[&[cortado,cortado,cortado]],
                    cobre_item(F::Laje,stage,waxed),6));
                result.push(Recipe::shaped(cobre_nome(F::Grade,stage,waxed),
                    &[&[cortado,cortado],&[cortado,cortado]],
                    cobre_item(F::Grade,stage,waxed),1));
                result.push(Recipe::shaped(cobre_nome(F::Lampada,stage,waxed),
                    &[&[bloco,bloco,bloco],&[None,Some(it::ITEM_BLAZE_ROD),None],
                      &[None,Some(ITEM_REDSTONE),None]],
                    cobre_item(F::Lampada,stage,waxed),4));
            }
        }
        let barra=Some(ITEM_COPPER_INGOT);
        result.push(Recipe::shaped(cobre_nome(F::Porta,0,false),
            &[&[barra,barra],&[barra,barra],&[barra,barra]],
            cobre_item(F::Porta,0,false),3));
        result.push(Recipe::shaped(cobre_nome(F::Alcapao,0,false),
            &[&[barra,barra,barra],&[barra,barra,barra]],
            cobre_item(F::Alcapao,0,false),2));
        result.push(Recipe::shaped("para-raios",
            &[&[barra],&[barra],&[barra]],crate::cobre::ITEM_PARA_RAIOS,1));
        let bruto=Some(it::ITEM_RAW_COPPER);
        result.push(Recipe::shaped("bloco de cobre bruto",
            &[&[bruto,bruto,bruto],&[bruto,bruto,bruto],&[bruto,bruto,bruto]],
            crate::cobre::ITEM_BLOCO_BRUTO,1));
        result.push(Recipe::shapeless("cobre bruto",
            vec![crate::cobre::ITEM_BLOCO_BRUTO],it::ITEM_RAW_COPPER,9));
        for familia in F::ALL {
            for stage in 0..4u8 {
                result.push(Recipe::shapeless(cobre_nome(familia,stage,true),
                    vec![cobre_item(familia,stage,false),it::ITEM_HONEYCOMB],
                    cobre_item(familia,stage,true),1));
            }
        }
    }
    #[cfg(feature="qa-hay-native")]
    {
        result.push(Recipe::shaped(crate::hay_native::NAME,&[&[wheat;3],&[wheat;3],&[wheat;3]],crate::hay_native::ITEM,1));
        result.push(Recipe::shapeless("trigo",vec![crate::hay_native::ITEM],ITEM_WHEAT,9));
    }
    result
}

/// Apara bordas vazias de uma grade e devolve (células, largura, altura).
fn trim(grid: &[Option<ItemId>], width: usize, height: usize) -> (Vec<Option<ItemId>>, usize, usize) {
    let mut min_x = width;
    let mut max_x = 0usize;
    let mut min_y = height;
    let mut max_y = 0usize;
    let mut any = false;
    for y in 0..height {
        for x in 0..width {
            if grid.get(y * width + x).copied().flatten().is_some() {
                any = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if !any {
        return (Vec::new(), 0, 0);
    }
    let w = max_x - min_x + 1;
    let h = max_y - min_y + 1;
    let mut out = Vec::with_capacity(w * h);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            out.push(grid[y * width + x]);
        }
    }
    (out, w, h)
}

fn initial_plank_representative((common, spruce): (bool, bool)) -> ItemId {
    if !common && spruce { ITEM_SPRUCE_PLANKS } else { ITEM_PLANKS }
}

/// Usa o mesmo representante do importador para deduplicar as três
/// receitas, mas preserva todos os membros permitidos para o match.
pub(crate) fn recipes_for_initial_planks(allowed: Option<(bool, bool)>) -> Vec<Recipe> {
    let mut own = recipes();
    if let Some(allowed) = allowed {
        let rep = initial_plank_representative(allowed);
        for recipe in &mut own {
            if recipe.initial_planks.is_some() {
                recipe.initial_planks = Some(allowed);
                for cell in &mut recipe.pattern {
                    if *cell == Some(ITEM_PLANKS) {
                        *cell = Some(rep);
                    }
                }
            }
        }
    }
    own
}

#[path = "recipe_book.rs"]
pub mod book;

pub(crate) fn ingredient_matches(recipe: &Recipe, expected: Option<ItemId>, actual: Option<ItemId>) -> bool {
    let expected = expected.map(crate::item::canonical_item_id);
    let actual = actual.map(crate::item::canonical_item_id);
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    if recipe.output==crate::chiseled_bookshelf_runtime::ITEM{return crate::chiseled_bookshelf_runtime::ingredient(expected,actual);}
    let initial_planks = recipe.initial_planks.map(|allowed| {
        (Some(initial_plank_representative(allowed)), allowed)
    });
        if let Some((representative, (common, spruce))) = initial_planks {
            if expected == representative {
                return (common && actual == Some(ITEM_PLANKS))
                    || (spruce && actual == Some(ITEM_SPRUCE_PLANKS));
            }
        }
        // Receitas por espécie (barco de carvalho) continuam exatas.
        expected == actual || (matches!(recipe.output, crate::item::ITEM_BOWL | crate::item::ITEM_SHIELD | crate::item::ITEM_BEEHIVE)
            && expected == Some(ITEM_PLANKS) && actual == Some(ITEM_SPRUCE_PLANKS))
            || (recipe.output == crate::item::ITEM_CAMPFIRE
                && expected == Some(ITEM_COAL) && actual == Some(crate::item::ITEM_CHARCOAL))
            || (recipe.output == crate::item::ITEM_DECORATED_POT
                && expected == Some(crate::item::ITEM_BRICK)
                && actual.is_some_and(crate::arqueologia::is_pot_ingredient))
            || (matches!(recipe.output, crate::item::ITEM_CAMPFIRE | crate::item::ITEM_SMOKER)
                && expected == Some(ITEM_LOG)
                && matches!(actual, Some(crate::item::ITEM_SPRUCE_LOG | crate::item::ITEM_JUNGLE_LOG
                    | crate::item::ITEM_ACACIA_LOG | crate::item::ITEM_DARK_OAK_LOG)))
}

fn pattern_matches_trimmed(recipe: &Recipe, cells: &[Option<ItemId>], w: usize, h: usize) -> bool {
    if w != recipe.width || h != recipe.height { return false; }
    let direct = cells.iter().zip(&recipe.pattern).all(|(&actual, &expected)| ingredient_matches(recipe, expected, actual));
    if direct { return true; }
    // Espelhado na horizontal.
    for y in 0..h {
        for x in 0..w {
            if !ingredient_matches(recipe, recipe.pattern[y * w + (w - 1 - x)], cells[y * w + x]) {
                return false;
            }
        }
    }
    true
}

fn shapeless_matches_sorted(recipe:&Recipe,present:&[ItemId])->bool {
    if present.len()!=recipe.ingredients.len() {return false;}
    // Presentes já ordenados uma vez por busca; compara multiplicidade
    // de cada id sem alocar/reordenar ingredientes por receita.
    let mut i=0;
    while i<present.len() {
        let id=present[i];let mut end=i+1;
        while end<present.len() && present[end]==id {end+=1;}
        if recipe.ingredients.iter().filter(|&&needed|crate::item::canonical_item_id(needed)==id).count()!=end-i {return false;}
        i=end;
    }
    true
}

/// Procura a receita que casa com a grade (células linha a linha).
/// A ordem de prioridade é intacta. Recorte e multiconjunto são
/// preparados só uma vez, não centenas de vezes para cada frame.
pub fn find_recipe<'a>(
    recipes: &'a [Recipe],
    grid: &[Option<ItemId>],
    width: usize,
    height: usize,
) -> Option<&'a Recipe> {
    if width.checked_mul(height)!=Some(grid.len()) {return None;}
    let (cells,w,h)=trim(grid,width,height);
    let mut present:Vec<ItemId>=grid.iter().flatten().copied().map(crate::item::canonical_item_id).collect();
    present.sort_unstable();
    recipes.iter().find(|r| {
        if r.is_shapeless() {shapeless_matches_sorted(r,&present)}
        else {r.width<=width && r.height<=height && pattern_matches_trimmed(r,&cells,w,h)}
    })
}

#[cfg(test)]
mod dye_recipe_search_tests {
    use super::*;
    use crate::dye_palette::DyeColor;

    fn original<'a>(recipes:&'a[Recipe],grid:&[Option<ItemId>],w:usize,h:usize)->Option<&'a Recipe>{
        recipes.iter().find(|r|{
            if r.is_shapeless(){
                let mut present:Vec<ItemId>=grid.iter().flatten().copied().collect();
                let mut need=r.ingredients.clone();
                present.sort();need.sort();present==need
            } else {
                if r.width>w || r.height>h {return false;}
                let (cells,tw,th)=trim(grid,w,h);
                pattern_matches_trimmed(r,&cells,tw,th)
            }
        })
    }

    #[test]
    fn paleta_busca_exata_e_benchmark() {
        use std::{hint::black_box,time::Instant};
        let recipes=recipes();
        let items=ItemRegistry::new();
        let ids:Vec<_>=items.ids().collect();
        let mut grids=Vec::new();
        for source in DyeColor::ALL {for target in DyeColor::ALL {
            grids.push([Some(source.wool()),None,None,Some(target.dye()),None,None,None,None,None]);
        }}
        let mut state=7u64;
        for _ in 0..512{
            let mut grid=[None;9];
            for x in &mut grid {state=state.wrapping_mul(6364136223846793005).wrapping_add(1);
                if state%3==0 {*x=Some(ids[(state>>24) as usize%ids.len()]);}}
            grids.push(grid);
        }
        let mut old=Vec::new();let mut new=Vec::new();
        for _ in 0..5 {
            let t=Instant::now();
            let expected:Vec<_>=grids.iter().map(|g|black_box(original(&recipes,g,3,3))).collect();
            old.push(t.elapsed().as_secs_f64()*1000.);
            let t=Instant::now();
            let actual:Vec<_>=grids.iter().map(|g|black_box(find_recipe(&recipes,g,3,3))).collect();
            new.push(t.elapsed().as_secs_f64()*1000.);
            assert_eq!(expected,actual);
        }
        old.sort_by(f64::total_cmp);new.sort_by(f64::total_cmp);
        println!("DYE_RECIPE_SEARCH_OK grids={} identical=1 old_p50_ms={:.3} new_p50_ms={:.3}",grids.len(),old[2],new[2]);
    }
}

/// Grade de crafting com pilhas de verdade (a UI mexe aqui; a lógica de
/// consumir/produzir fica testável sem janela).
#[derive(Clone, Debug, PartialEq)]
pub struct CraftingGrid {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<Option<ItemStack>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftResult {
    pub output: ItemStack,
    /// Recipientes que não caberam na própria célula. O chamador
    /// precisa encaminhar ao inventário e derrubar o restante.
    pub overflow: Vec<ItemStack>,
}

impl CraftingGrid {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, cells: vec![None; width * height] }
    }

    fn item_grid(&self) -> Vec<Option<ItemId>> {
        self.cells.iter().map(|c| c.map(|s| s.item)).collect()
    }

    /// A receita que efetivamente corresponde à grade, não apenas
    /// seu item de saída (receitas diferentes podem produzir o mesmo).
    pub fn matched_recipe<'a>(&self, recipes: &'a [Recipe]) -> Option<&'a Recipe> {
        if self.cells.iter().flatten().any(|stack| stack.count == 0) {
            return None;
        }
        find_recipe(recipes, &self.item_grid(), self.width, self.height)
    }

    /// O que sairia agora, sem consumir nada.
    pub fn preview(&self, recipes: &[Recipe], registry: &ItemRegistry) -> Option<ItemStack> {
        let recipe = self.matched_recipe(recipes)?;
        Some(ItemStack::new(registry, recipe.output, recipe.output_count))
    }

    /// Rota legada: nunca perde restos, recusa por completo se algum não
    /// couber na própria célula. Use a rota explícita se puder devolver overflow.
    pub fn craft_once(
        &mut self,
        recipes: &[Recipe],
        registry: &ItemRegistry,
    ) -> Option<ItemStack> {
        if self.cells.iter().flatten().any(|stack| {
            stack.count > 1 && registry.crafting_remainder(stack.item).is_some()
        }) {
            return None;
        }
        self.craft_once_with_remainders(recipes, registry).map(|made| made.output)
    }

    /// Consome um ingrediente por célula e devolve a saída mais os restos
    /// de recipientes que não cabem na grade. Nada muda se não há receita.
    pub fn craft_once_with_remainders(
        &mut self,
        recipes: &[Recipe],
        registry: &ItemRegistry,
    ) -> Option<CraftResult> {
        let output = self.preview(recipes, registry)?;
        Some(self.consume_preview(output, registry))
    }

    fn consume_preview(&mut self, output: ItemStack, registry: &ItemRegistry) -> CraftResult {
        let mut overflow = Vec::new();
        for cell in &mut self.cells {
            let Some(stack) = cell.as_mut() else { continue };
            let remainder = registry.crafting_remainder(stack.item).map(|id| {
                ItemStack::new(registry, id, 1)
            });
            stack.count -= 1;
            if stack.count == 0 {
                *cell = remainder;
            } else if let Some(remainder) = remainder {
                overflow.push(remainder);
            }
        }
        CraftResult { output, overflow }
    }

    /// Shift + clique na saída: repete a mesma saída enquanto ao
    /// menos um item couber. Se o último lote couber só em parte,
    /// consome uma receita e devolve a sobra daquele lote para o chão.
    /// Sem espaço, não consome nem toca no cursor. Restos de recipientes
    /// que não voltam à grade seguem inventário → chão, na mesma operação.
    pub fn quick_move_output(
        &mut self,
        inventory: &mut Inventory,
        recipes: &[Recipe],
        registry: &ItemRegistry,
    ) -> Vec<ItemStack> {
        self.quick_move_output_observed(inventory,recipes,registry,|_|{})
    }

    /// Observador chamado depois do consumo e entrega reais, nunca pelo
    /// preview ou por clique recusado. Sem observador, a rota é a mesma.
    pub fn quick_move_output_observed(
        &mut self,inventory:&mut Inventory,recipes:&[Recipe],registry:&ItemRegistry,
        mut on_craft:impl FnMut(&Recipe),
    )->Vec<ItemStack>{
        let mut drops = Vec::new();
        let mut first = None;
        while let Some(recipe) = self.matched_recipe(recipes) {
            let preview=ItemStack::new(registry,recipe.output,recipe.output_count);
            if *first.get_or_insert(preview.item) != preview.item
                || inventory.room_for(&preview, registry) == 0
            {
                break;
            }
            let result = self.consume_preview(preview, registry);
            let partial = inventory.add(result.output, registry);
            for remainder in result.overflow {
                if let Some(left) = inventory.add(remainder, registry) {
                    drops.push(left);
                }
            }
            on_craft(recipe);
            if let Some(left) = partial {
                drops.push(left);
                break;
            }
        }
        drops
    }

    /// Devolve tudo que está na grade (fechar a UI sem perder item).
    pub fn take_all(&mut self) -> Vec<ItemStack> {
        self.cells.iter_mut().filter_map(|c| c.take()).collect()
    }
}


/// Pilhas apenas da interface: grade pessoal/bancada, grade da CPU e cursor.
/// Entradas de fornalhas, baús e outros blocos ficam no armazenamento deles.
pub fn take_menu_stacks(
    grid: &mut CraftingGrid, scratch: &mut [Option<ItemStack>], cursor: &mut Option<ItemStack>,
) -> Vec<ItemStack> {
    let mut stacks = grid.take_all();
    stacks.extend(scratch.iter_mut().filter_map(Option::take));
    stacks.extend(cursor.take());
    stacks
}

#[cfg(test)]
#[test]
fn lectern_java_four_slabs_exact_grid_and_transaction(){
    // Mojang, Taking Inventory: Lectern, 2023-11-23: four slabs,
    // three across the top, one underneath the central bookshelf.
    let recipes=recipes();let items=ItemRegistry::new();
    let slab=Some(ITEM_WOOD_SLAB);let book=Some(ITEM_BOOKSHELF);
    let grid=[slab,slab,slab,None,book,None,None,slab,None];
    let hit=|g:&[Option<ItemId>]|find_recipe(&recipes,g,3,3).is_some_and(|r|r.output==ITEM_LECTERN);
    let recipe=find_recipe(&recipes,&grid,3,3).unwrap();
    assert_eq!((recipe.output,recipe.output_count,recipe.width,recipe.height),(ITEM_LECTERN,1,3,3));
    assert_eq!(grid.iter().flatten().filter(|&&id|id==ITEM_WOOD_SLAB).count(),4);
    for i in [0,1,2,4,7]{let mut bad=grid;bad[i]=None;assert!(!hit(&bad));}
    for i in [3,5,6,8]{
        for extra in [ITEM_WOOD_SLAB,ITEM_BOOKSHELF,ITEM_STONE]{let mut bad=grid;bad[i]=Some(extra);assert!(!hit(&bad));}
    }
    for i in [6,8]{let mut bad=grid;bad[7]=None;bad[i]=slab;assert!(!hit(&bad));}
    let old=[slab,slab,slab,None,book,None,slab,None,slab];
    assert!(!hit(&old));
    assert!(find_recipe(&recipes,&[slab,slab,book,slab],2,2).is_none_or(|r|r.output!=ITEM_LECTERN));
    let mut c=CraftingGrid::new(3,3);c.cells=grid.iter().map(|id|id.map(|id|ItemStack::new(&items,id,2))).collect();
    let before=c.clone();assert_eq!(c.preview(&recipes,&items).unwrap().item,ITEM_LECTERN);assert_eq!(c,before);
    for remaining in [1,0]{
        let hit=c.craft_once_with_remainders(&recipes,&items).unwrap();
        assert_eq!((hit.output.item,hit.output.count),(ITEM_LECTERN,1));assert!(hit.overflow.is_empty());
        for (slot,id) in c.cells.iter().zip(grid){assert_eq!(*slot,id.and_then(|i|if remaining==0{None}else{Some(ItemStack::new(&items,i,remaining))}));}
    }
    assert!(c.craft_once(&recipes,&items).is_none());
    c.cells=old.iter().map(|id|id.map(|id|ItemStack::new(&items,id,1))).collect();let before=c.clone();
    assert!(c.craft_once(&recipes,&items).is_none());assert_eq!(c,before);
    println!("LECTERN_JAVA_RECIPE_OK slabs=4 bookshelf=1 exact=1 missing=5 extra=12 misplaced=2 old_refused=1 small_refused=1 crafts=2 preview_no_debit=1");
}
