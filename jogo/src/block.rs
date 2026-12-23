//! Registro de blocos orientado a dados.
//!
//! Um bloco é só um `BlockId` (u16) guardado no chunk; tudo o que ele *é*
//! (sólido, opaco, cor, textura, luz que emite) mora na tabela
//! `BlockRegistry`. Adicionar bloco novo = adicionar uma linha de dados,
//! sem tocar no motor.
//!
//! As cores são a cor média de cada face (usada na hotbar e como reserva);
//! o visual de verdade vem das texturas procedurais próprias de
//! `texture.rs`, referenciadas aqui pelo índice do tile no atlas.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u16);

impl BlockId {
    pub const AIR: Self = Self(0);
    pub fn is_air(self) -> bool {
        self == Self::AIR
    }
}

/// Tipo de ferramenta que quebra o bloco rápido (e, nos minérios, é
/// exigida para o drop cair). Espada não quebra bloco rápido — é combate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Pickaxe,
    Axe,
    Shovel,
    Sword,
    Hoe,
    /// Isqueiro (ferro + sílex): acende portal, não quebra bloco rápido.
    Igniter,
    /// Tesoura: tosquia e ferramentas de coleta; não é espada.
    Shears,
    Brush,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockDef {
    pub name: &'static str,
    /// Colide com o jogador.
    pub solid: bool,
    /// Esconde a face do vizinho no meshing e bloqueia a luz.
    pub opaque: bool,
    /// Quebrável pelo jogador (bedrock não é).
    pub breakable: bool,
    /// Cores RGB médias: [topo, lado, fundo] (hotbar/reserva).
    pub colors: [[f32; 3]; 3],
    /// Opacidade na renderização (1.0 = opaco; água/vidro < 1.0).
    pub alpha: f32,
    /// Luz que o bloco emite (0–15; tocha/lava emitem, o resto não).
    pub emission: u8,
    /// Quanto a luz perde ao atravessar este bloco (1 = normal;
    /// água e folhas absorvem mais, como no Minecraft).
    pub light_attenuation: u8,
    /// Tile da textura procedural por face: [topo, lado, fundo]
    /// (índices definidos em `texture.rs`).
    pub tiles: [u16; 3],
    /// Dureza no modelo clássico (tempo de quebra deriva daqui).
    /// Negativa = inquebrável no survival (bedrock).
    pub hardness: f32,
    /// Ferramenta que acelera a quebra, se houver.
    pub preferred_tool: Option<ToolKind>,
    /// Tier mínimo da ferramenta para o drop cair (0 = mão basta,
    /// 1 madeira, 2 pedra, 3 ferro).
    pub min_tool_tier: u8,
    /// Drop ao quebrar: (item, mínimo, máximo). None = não dropa nada
    /// (vidro, por exemplo). A quantidade sorteia por hash da posição.
    pub drop: Option<(crate::item::ItemId, u8, u8)>,
    /// XP (mínimo, máximo) ao quebrar colhendo — minérios de gema dão
    /// XP direto; ferro/ouro/cobre dão na fundição, como no clássico.
    pub xp_drop: (u8, u8),
}

impl BlockDef {
    pub fn face_color(&self, normal_y: i32) -> [f32; 3] {
        match normal_y {
            1 => self.colors[0],
            -1 => self.colors[2],
            _ => self.colors[1],
        }
    }
    pub fn face_tile(&self, normal_y: i32) -> u16 {
        match normal_y {
            1 => self.tiles[0],
            -1 => self.tiles[2],
            _ => self.tiles[1],
        }
    }
}

#[derive(Clone)]
pub struct BlockRegistry {
    defs: Vec<BlockDef>,
}

// IDs estáveis: fazem parte do formato de save. Não reordenar; só acrescentar.
pub const AIR: BlockId = BlockId(0);
pub const GRASS: BlockId = BlockId(1);
pub const DIRT: BlockId = BlockId(2);
pub const STONE: BlockId = BlockId(3);
pub const SAND: BlockId = BlockId(4);
pub const LOG: BlockId = BlockId(5);
pub const LEAVES: BlockId = BlockId(6);
pub const PLANKS: BlockId = BlockId(7);
pub const GLASS: BlockId = BlockId(8);
pub const BEDROCK: BlockId = BlockId(9);
pub const WATER: BlockId = BlockId(10);
pub const COBBLESTONE: BlockId = BlockId(11);
// Subsolo (etapa 3): ardósia profunda, bolsões e minérios próprios.
pub const DEEPSLATE: BlockId = BlockId(12);
pub const GRAVEL: BlockId = BlockId(13);
pub const COAL_ORE: BlockId = BlockId(14);
pub const COPPER_ORE: BlockId = BlockId(15);
pub const IRON_ORE: BlockId = BlockId(16);
pub const GOLD_ORE: BlockId = BlockId(17);
pub const LAPIS_ORE: BlockId = BlockId(18);
pub const REDSTONE_ORE: BlockId = BlockId(19);
pub const DIAMOND_ORE: BlockId = BlockId(20);
// Emissivos placeholder para a iluminação por bloco.
pub const TORCH: BlockId = BlockId(21);
pub const LAVA: BlockId = BlockId(22);
// Survival: bancada (crafting 3x3) e fornalha.
pub const CRAFTING_TABLE: BlockId = BlockId(23);
pub const FURNACE: BlockId = BlockId(24);
// Progressão/agricultura: pedra lisa, terra arada, trigo e muda.
pub const SMOOTH_STONE: BlockId = BlockId(25);
pub const FARMLAND: BlockId = BlockId(26);
pub const WHEAT_0: BlockId = BlockId(27);
pub const WHEAT_1: BlockId = BlockId(28);
pub const WHEAT_2: BlockId = BlockId(29);
pub const WHEAT_3: BlockId = BlockId(30);
pub const SAPLING: BlockId = BlockId(31);
// Construção/armazenamento/redstone. Estados viram variantes de bloco
// (sem mapa de estado por posição): o estado persiste no próprio chunk
// e no save sem formato novo para ele. Direções: 0 norte (-Z), 1 sul
// (+Z), 2 leste (+X), 3 oeste (-X) — ver `facing_offset`.
pub const CHEST: BlockId = BlockId(32);
pub const WOOL: BlockId = BlockId(33);
/// Cama: pés 34..38, cabeceira 38..42 (direção = do pé para a cabeça).
pub const BED_FOOT: BlockId = BlockId(34);
pub const BED_HEAD: BlockId = BlockId(38);
/// Porta de madeira: metade de baixo fechada 42..46, de cima fechada
/// 46..50, de baixo aberta 50..54, de cima aberta 54..58.
pub const DOOR_LOWER_CLOSED: BlockId = BlockId(42);
pub const DOOR_UPPER_CLOSED: BlockId = BlockId(46);
pub const DOOR_LOWER_OPEN: BlockId = BlockId(50);
pub const DOOR_UPPER_OPEN: BlockId = BlockId(54);
pub const WOOD_SLAB_BOTTOM: BlockId = BlockId(58);
pub const WOOD_SLAB_TOP: BlockId = BlockId(59);
pub const WOOD_SLAB_DOUBLE: BlockId = BlockId(60);
pub const STONE_SLAB_BOTTOM: BlockId = BlockId(61);
pub const STONE_SLAB_TOP: BlockId = BlockId(62);
pub const STONE_SLAB_DOUBLE: BlockId = BlockId(63);
/// Escadas (só de baixo por enquanto): madeira 64..68, pedra 68..72.
/// A direção é para onde a escada sobe (degrau alto desse lado).
pub const WOOD_STAIRS: BlockId = BlockId(64);
pub const STONE_STAIRS: BlockId = BlockId(68);
/// Pó de redstone: 72 + potência (0..15) = 72..88.
pub const REDSTONE_WIRE: BlockId = BlockId(72);
pub const REDSTONE_TORCH_ON: BlockId = BlockId(88);
pub const REDSTONE_TORCH_OFF: BlockId = BlockId(89);
pub const LEVER_OFF: BlockId = BlockId(90);
pub const LEVER_ON: BlockId = BlockId(91);
pub const BUTTON_OFF: BlockId = BlockId(92);
pub const BUTTON_ON: BlockId = BlockId(93);
pub const REDSTONE_LAMP_OFF: BlockId = BlockId(94);
pub const REDSTONE_LAMP_ON: BlockId = BlockId(95);
/// Pistão: recolhido 96..100, estendido 100..104, cabeça 104..108.
pub const PISTON: BlockId = BlockId(96);
pub const PISTON_EXTENDED: BlockId = BlockId(100);
pub const PISTON_HEAD: BlockId = BlockId(104);
// Encantamento/preparo (IDs 108..): estante, mesa, bigorna (3 desgastes),
// obsidiana, cana-de-açúcar, bloco de ferro e fluidos correndo.
// Fluido: fonte continua WATER(10)/LAVA(22); correndo tem nível
// (água 1..7, lava 1..3) e variante caindo (nível máximo visual).
pub const BOOKSHELF: BlockId = BlockId(108);
pub const ENCHANTING_TABLE: BlockId = BlockId(109);
/// Bigorna: 110 nova, 111 lascada, 112 muito danificada.
pub const ANVIL: BlockId = BlockId(110);
pub const OBSIDIAN: BlockId = BlockId(113);
pub const SUGAR_CANE: BlockId = BlockId(114);
pub const IRON_BLOCK: BlockId = BlockId(115);
/// Água correndo nível 1..7 = 116..123; caindo = 123.
pub const WATER_FLOWING: BlockId = BlockId(116);
pub const WATER_FALLING: BlockId = BlockId(123);
/// Lava correndo nível 1..3 = 124..127; caindo = 127.
pub const LAVA_FLOWING: BlockId = BlockId(124);
pub const LAVA_FALLING: BlockId = BlockId(127);
// Dimensão infernal (IDs 128..): rocha/minérios próprios, árvore e
// fungo carmesim, bloco de quartzo e o interior do portal em dois
// eixos (plano ao longo de X = fino em Z; ao longo de Z = fino em X).
pub const NETHERRACK: BlockId = BlockId(128);
pub const QUARTZ_ORE: BlockId = BlockId(129);
pub const GLOWSTONE: BlockId = BlockId(130);
pub const SOUL_SAND: BlockId = BlockId(131);
pub const MAGMA: BlockId = BlockId(132);
pub const CRIMSON_STEM: BlockId = BlockId(133);
pub const CRIMSON_LEAVES: BlockId = BlockId(134);
pub const INFERNAL_FUNGUS: BlockId = BlockId(135);
pub const QUARTZ_BLOCK: BlockId = BlockId(136);
/// Interior do portal: plano corre ao longo do eixo X (moldura em X/Y).
pub const PORTAL_X: BlockId = BlockId(137);
/// Interior do portal: plano corre ao longo do eixo Z (moldura em Z/Y).
pub const PORTAL_Z: BlockId = BlockId(138);

// Tech unificada (IDs 139..150): máquinas base, cabo de energia por
// tier de voltagem e conduíte único empilhável por tier. O estado
// (slots, energia, configuração) mora em `tech.rs`, por posição.
pub const GENERATOR: BlockId = BlockId(139);
pub const BATTERY: BlockId = BlockId(140);
pub const CRUSHER: BlockId = BlockId(141);
pub const ELECTRIC_FURNACE: BlockId = BlockId(142);
pub const COMPRESSOR: BlockId = BlockId(143);
/// Cabo de energia: 144 baixa, 145 média, 146 alta voltagem.
pub const CABLE: BlockId = BlockId(144);
/// Conduíte único: 147 básico, 148 avançado, 149 elite.
pub const CONDUIT: BlockId = BlockId(147);
/// Armazenamento digital unificado (IDs 150..155): controlador (é uma
/// máquina da rede de energia), drive de células, terminal, interface
/// importar/exportar e CPU de autocrafting. O estado mora em
/// `digital.rs`, por posição; a ligação de dados é pelo conduíte único.
pub const STORAGE_CONTROLLER: BlockId = BlockId(150);
pub const STORAGE_DRIVE: BlockId = BlockId(151);
pub const STORAGE_TERMINAL: BlockId = BlockId(152);
pub const STORAGE_INTERFACE: BlockId = BlockId(153);
pub const CRAFTING_CPU: BlockId = BlockId(154);

// Cinética própria (IDs 155..180): eixo/engrenagem/caixa por eixo
// (0=X, 1=Y, 2=Z), roda d'água por eixo horizontal, fontes/máquinas
// sem eixo fixo, correia por direção de viagem (0 norte, 1 sul,
// 2 leste, 3 oeste, igual a `facing_offset`) e funil. O estado
// (velocidade, stress, slots, itens da correia) mora em `kinetic.rs`.
pub const SHAFT: BlockId = BlockId(155);
pub const GEAR: BlockId = BlockId(158);
pub const LARGE_GEAR: BlockId = BlockId(161);
pub const GEARBOX: BlockId = BlockId(164);
pub const WATERWHEEL: BlockId = BlockId(167); // 167 eixo X, 168 eixo Z
pub const HAND_CRANK: BlockId = BlockId(169);
pub const ELECTRIC_MOTOR: BlockId = BlockId(170);
pub const MILLSTONE: BlockId = BlockId(171);
pub const PRESS: BlockId = BlockId(172);
pub const MIXER: BlockId = BlockId(173);
pub const SAW: BlockId = BlockId(174);
pub const BELT: BlockId = BlockId(175); // 175..179 direção
pub const HOPPER: BlockId = BlockId(179);

// Vila/aldeões (IDs 180..185): estações de trabalho por profissão e
// caminho de terra batida. O estado do aldeão mora em `village.rs`.
pub const COMPOSTER: BlockId = BlockId(180);
pub const GRINDSTONE: BlockId = BlockId(181);
pub const LECTERN: BlockId = BlockId(182);
pub const BREWING_STAND: BlockId = BlockId(183);
pub const DIRT_PATH: BlockId = BlockId(184);

// Dimensão final/progressão (IDs 185..196): fortaleza subterrânea,
// ilha do vazio, moldura/portal final, cristal do chefe, coro,
// fortaleza infernal, ovo decorativo e gerador de blaze. Itens destes
// blocos moram em faixa própria (430+/440+), nunca no número do bloco.
pub const STONE_BRICKS: BlockId = BlockId(185);
pub const VOID_STONE: BlockId = BlockId(186);
pub const FINAL_FRAME: BlockId = BlockId(187);
pub const FINAL_FRAME_EYE: BlockId = BlockId(188);
/// QA reserved, separate ItemId970; 941..945 reserved for shulker directions.
pub const REDSTONE_BLOCK:BlockId=BlockId(946);

/// Process-local QA authorization, fixed at the first registry/atlas
/// access. A normal executable (even built with the QA feature) remains
/// off; only a signed disposable working root may enable the inventory.
pub fn qa_redstone_block_enabled()->bool{
    #[cfg(not(feature="qa-redstone-block"))]
    {false}
    #[cfg(feature="qa-redstone-block")]
    {
        #[cfg(test)]
        if std::env::var_os("TECHCRAFT_QA_REDSTONE_BLOCK").is_none()&&std::env::var_os("TECHCRAFT_QA_REDSTONE_BLOCK_ROOT").is_none(){
            return true;
        }
        crate::launch_root::authenticated_redstone_scope()
    }
}

pub const FINAL_PORTAL: BlockId = BlockId(189);
pub const END_CRYSTAL: BlockId = BlockId(190);
pub const CHORUS_STEM: BlockId = BlockId(191);
pub const CHORUS_FLOWER: BlockId = BlockId(192);
pub const INFERNAL_BRICKS: BlockId = BlockId(193);
pub const DRAGON_EGG: BlockId = BlockId(194);
pub const BLAZE_SPAWNER: BlockId = BlockId(195);

// Biomas/clima/estruturas (IDs 196..216): neve/gelo, plantas e
// madeiras de bioma, arenito do templo, TNT/placa da armadilha,
// caldeirão (chuva enche), musgo do navio e plantas de superfície.
pub const SNOW_BLOCK: BlockId = BlockId(196);
pub const SNOW_LAYER: BlockId = BlockId(197);
pub const ICE: BlockId = BlockId(198);
pub const CACTUS: BlockId = BlockId(199);
pub const DEAD_BUSH: BlockId = BlockId(200);
pub const SPRUCE_LOG: BlockId = BlockId(201);
pub const SPRUCE_LEAVES: BlockId = BlockId(202);
pub const JUNGLE_LOG: BlockId = BlockId(203);
pub const JUNGLE_LEAVES: BlockId = BlockId(204);
pub const ACACIA_LOG: BlockId = BlockId(205);
pub const ACACIA_LEAVES: BlockId = BlockId(206);
pub const SANDSTONE: BlockId = BlockId(207);
pub const TNT: BlockId = BlockId(208);
pub const PRESSURE_PLATE: BlockId = BlockId(209);
pub const CAULDRON: BlockId = BlockId(210);
pub const CAULDRON_WATER: BlockId = BlockId(211);
pub const MOSSY_COBBLESTONE: BlockId = BlockId(212);
pub const SPRUCE_PLANKS: BlockId = BlockId(213);
pub const TALL_GRASS: BlockId = BlockId(214);
pub const FLOWER: BlockId = BlockId(215);

// Alquimia/agricultura (IDs 216..229): verruga infernal cultivável em
// areia de almas, cenoura e caule de melancia em terra arada (4
// estágios cada) e o bloco de melancia que o caule maduro produz.
pub const NETHER_WART_0: BlockId = BlockId(216);
pub const NETHER_WART_1: BlockId = BlockId(217);
pub const NETHER_WART_2: BlockId = BlockId(218);
pub const NETHER_WART_3: BlockId = BlockId(219);
pub const CARROT_0: BlockId = BlockId(220);
pub const CARROT_1: BlockId = BlockId(221);
pub const CARROT_2: BlockId = BlockId(222);
pub const CARROT_3: BlockId = BlockId(223);
pub const MELON_STEM_0: BlockId = BlockId(224);
pub const MELON_STEM_1: BlockId = BlockId(225);
pub const MELON_STEM_2: BlockId = BlockId(226);
pub const MELON_STEM_3: BlockId = BlockId(227);
pub const MELON_BLOCK: BlockId = BlockId(228);

// Chefe wither/farol (IDs 229..234): crânio colocável da invocação,
// farol emissivo e blocos minerais da pirâmide. Itens em 485+.
pub const WITHER_SKULL: BlockId = BlockId(229);
pub const BEACON: BlockId = BlockId(230);
pub const GOLD_BLOCK: BlockId = BlockId(231);
pub const DIAMOND_BLOCK: BlockId = BlockId(232);
pub const EMERALD_BLOCK: BlockId = BlockId(233);

// Novos minérios (IDs 234..243, append-only): esmeralda em pedra e
// as variantes de ardósia profunda de todos os minérios de pedra.
// Itens em 584..593 (faixa pós-poções, ver item.rs); a geração
// (onde cada um nasce) é frente separada.
pub const EMERALD_ORE: BlockId = BlockId(234);
pub const DEEPSLATE_COAL_ORE: BlockId = BlockId(235);
pub const DEEPSLATE_COPPER_ORE: BlockId = BlockId(236);
pub const DEEPSLATE_IRON_ORE: BlockId = BlockId(237);
pub const DEEPSLATE_GOLD_ORE: BlockId = BlockId(238);
pub const DEEPSLATE_LAPIS_ORE: BlockId = BlockId(239);
pub const DEEPSLATE_REDSTONE_ORE: BlockId = BlockId(240);
pub const DEEPSLATE_DIAMOND_ORE: BlockId = BlockId(241);
pub const DEEPSLATE_EMERALD_ORE: BlockId = BlockId(242);

// Blocos faltantes (IDs 243..272, v12 v-blocos): cerca, muro,
// portão, alçapão, lanterna e trilho. Cerca/muro/trilho são um ID
// só: a conexão com os vizinhos (braços, curva) é derivada no
// meshing/colisão, como cabo/conduíte — sem estado por posição.
// Portão: fechado 245..249, aberto 249..253 (direção = para onde o
// jogador olhava ao colocar; o painel fechado é fino nesse eixo).
// Alçapão: metade (baixo/cima) × aberto × direção da dobradiça
// (a borda onde o painel aberto fica em pé), 253..269.
// Lanterna em pé 269, pendurada 270. Trilho 271 (sem colisão).
// Itens em 593..599 (ver item.rs).
pub const OAK_FENCE: BlockId = BlockId(243);
pub const COBBLESTONE_WALL: BlockId = BlockId(244);
pub const FENCE_GATE_CLOSED: BlockId = BlockId(245);
pub const FENCE_GATE_OPEN: BlockId = BlockId(249);
pub const TRAPDOOR_BOTTOM_CLOSED: BlockId = BlockId(253);
pub const TRAPDOOR_TOP_CLOSED: BlockId = BlockId(257);
pub const TRAPDOOR_BOTTOM_OPEN: BlockId = BlockId(261);
pub const TRAPDOOR_TOP_OPEN: BlockId = BlockId(265);
pub const LANTERN: BlockId = BlockId(269);
pub const LANTERN_HANGING: BlockId = BlockId(270);
pub const RAIL: BlockId = BlockId(271);
/// Bolo inteiro e seis geometrias de consumo. Sete fatias removem o bloco.
pub const CAKE: BlockId = BlockId(272);
pub const CAKE_LAST: BlockId = BlockId(278);
/// Quatro estágios visuais no mesmo contrato das demais culturas.
pub const POTATO_0: BlockId = BlockId(279);
pub const POTATO_LAST: BlockId = BlockId(282);
pub const BROWN_MUSHROOM: BlockId = BlockId(283);
pub const RED_MUSHROOM: BlockId = BlockId(284);
pub const CAULDRON_WATER_1: BlockId = BlockId(285);
pub const CAULDRON_WATER_2: BlockId = BlockId(286);
pub const POWERED_RAIL_OFF: BlockId = BlockId(287);
pub const POWERED_RAIL_ON: BlockId = BlockId(288);
pub const DETECTOR_RAIL_OFF: BlockId = BlockId(289);
pub const DETECTOR_RAIL_ON: BlockId = BlockId(290);
pub const ACTIVATOR_RAIL_OFF: BlockId = BlockId(291);
pub const ACTIVATOR_RAIL_ON: BlockId = BlockId(292);
pub const BEETROOT_0: BlockId = BlockId(293);
pub const BEETROOT_LAST: BlockId = BlockId(296);
pub const LADDER_NORTH: BlockId = BlockId(297);
pub const LADDER_SOUTH: BlockId = BlockId(298);
pub const LADDER_EAST: BlockId = BlockId(299);
pub const LADDER_WEST: BlockId = BlockId(300);

/// Direção de frente da escada (para fora da parede).
pub fn ladder_facing(id: BlockId) -> Option<u8> {
    (LADDER_NORTH.0..=LADDER_WEST.0).contains(&id.0)
        .then(|| (id.0-LADDER_NORTH.0) as u8)
}

pub fn ladder_block(facing: u8) -> Option<BlockId> {
    (facing < 4).then(|| BlockId(LADDER_NORTH.0+u16::from(facing)))
}

pub fn ladder_bounds(facing: u8) -> ([f32;3],[f32;3]) {
    let mut min=[0.,0.,0.];
    let mut max=[1.,1.,1.];
    match facing {
        0 => min[2]=0.875,
        1 => max[2]=0.125,
        2 => max[0]=0.125,
        _ => min[0]=0.875,
    }
    (min,max)
}
pub const CAMPFIRE_LIT: BlockId = BlockId(301);
pub const CAMPFIRE_UNLIT: BlockId = BlockId(302);
pub const DARK_OAK_LOG: BlockId = BlockId(303);
pub const DARK_OAK_LEAVES: BlockId = BlockId(304);
/// Estados do mesmo baú, 4 orientações × simples/esquerda/direita.
pub const CHEST_STATE_FIRST: BlockId = BlockId(305);
pub const CHEST_STATE_LAST: BlockId = BlockId(316);
pub const REPEATER_FIRST: BlockId = BlockId(330);
pub const REPEATER_LAST: BlockId = BlockId(361);
pub const COMPARATOR_FIRST: BlockId = BlockId(362);
pub const COMPARATOR_LAST: BlockId = BlockId(489);
pub const SMOKER: BlockId = BlockId(490);

/// Fallback das estações sem estado de orientação: a frente olha para -Z,
/// como o JSON padrão. A mesma regra serve a mundo e representações de item.
pub(crate) fn furnace_front_tile(id: BlockId, axis: usize, sign: i32) -> Option<u16> {
    if (axis, sign) != (2, -1) { return None; }
    match id {
        FURNACE => Some(crate::texture::TILE_FURNACE),
        SMOKER => Some(crate::texture::TILE_SMOKER_FRONT),
        _ => None,
    }
}
/// Placa funcional fabricada; nunca confundir com o gatilho legado 209.
pub const STONE_PLATE_OFF: BlockId = BlockId(491);
pub const STONE_PLATE_ON: BlockId = BlockId(492);
pub const POWERED_DOOR_FIRST: BlockId = BlockId(493);
pub const POWERED_DOOR_LAST: BlockId = BlockId(508);
pub const END_GATEWAY: BlockId = BlockId(509);
pub const END_STONE_BRICKS: BlockId = BlockId(510);
pub const PURPUR_BLOCK: BlockId = BlockId(511);
pub const PURPUR_PILLAR_X: BlockId = BlockId(512);
pub const PURPUR_PILLAR_Y: BlockId = BlockId(513);
pub const PURPUR_PILLAR_Z: BlockId = BlockId(514);
pub const PURPUR_SLAB: BlockId = BlockId(515);
pub const PURPUR_SLAB_TOP: BlockId = BlockId(516);
pub const PURPUR_SLAB_DOUBLE: BlockId = BlockId(517);
pub const PURPUR_STAIRS: BlockId = BlockId(518);
// 518..557: direção + metade + cinco formas.
pub const END_ROD: BlockId = BlockId(558);
// 558..563: seis direções (norte/sul/leste/oeste/cima/baixo).
pub const MAGENTA_GLASS: BlockId = BlockId(564);
pub const SHULKER_BOX_QA: BlockId = BlockId(565);
pub const ENDER_CHEST: BlockId = BlockId(566);
pub const ENDER_CHEST_LAST: BlockId = BlockId(569);
pub const DRAGON_HEAD: BlockId = BlockId(570);
pub const DRAGON_HEAD_LAST: BlockId = BlockId(577);
pub const OAK_SIGN_FIRST:BlockId=BlockId(578);
pub const OAK_WALL_SIGN_FIRST:BlockId=BlockId(594);
pub const OAK_SIGN_LAST:BlockId=BlockId(597);
pub const DANDELION:BlockId=crate::dye_palette::DANDELION_BLOCK;
pub const HONEYCOMB_BLOCK:BlockId=BlockId(630);
pub const HONEY_BLOCK:BlockId=BlockId(631);
pub const CHAIN_X:BlockId=BlockId(646);
pub const CHAIN_Y:BlockId=BlockId(647);
pub const CHAIN_Z:BlockId=BlockId(648);
pub const STRIPPED_OAK_X:BlockId=BlockId(650);
pub const STRIPPED_OAK_Y:BlockId=BlockId(651);
pub const STRIPPED_OAK_Z:BlockId=BlockId(652);
pub const OAK_LOG_X:BlockId=BlockId(653);
pub const OAK_LOG_Z:BlockId=BlockId(654);
pub const HANGING_OAK_FIRST:BlockId=BlockId(crate::hanging_sign::FIRST);
pub const HANGING_OAK_LAST:BlockId=BlockId(crate::hanging_sign::LAST);
/// O carvalho já existente (LOG) é Y, sem migração dos troncos gerados.
pub fn oak_log_state(id:BlockId)->Option<(bool,u8)>{
    match id{LOG=>Some((false,1)),OAK_LOG_X=>Some((false,0)),OAK_LOG_Z=>Some((false,2)),
        STRIPPED_OAK_X=>Some((true,0)),STRIPPED_OAK_Y=>Some((true,1)),STRIPPED_OAK_Z=>Some((true,2)),_=>None}
}
pub fn oak_log_block(stripped:bool,axis:u8)->Option<BlockId>{
    Some(match (stripped,axis){
        (false,0)=>OAK_LOG_X,(false,1)=>LOG,(false,2)=>OAK_LOG_Z,
        (true,0)=>STRIPPED_OAK_X,(true,1)=>STRIPPED_OAK_Y,(true,2)=>STRIPPED_OAK_Z,_=>return None,
    })
}
pub fn oak_axis_from_normal(n:crate::math::IVec3)->Option<u8>{
    match (n.x,n.y,n.z){(-1|1,0,0)=>Some(0),(0,-1|1,0)=>Some(1),(0,0,-1|1)=>Some(2),_=>None}
}
/// Somente IDs novos; LOG/Y continua na via antiga do mesher.
pub fn oak_axis_tile(id:BlockId,face_axis:usize)->Option<u16>{
    if !(650..=654).contains(&id.0){return None;}
    let (stripped,axis)=oak_log_state(id)?;
    Some(match (stripped,face_axis==axis as usize){
        (false,true)=>crate::texture::TILE_LOG_TOP,(false,false)=>crate::texture::TILE_LOG_SIDE,
        (true,true)=>crate::texture::TILE_STRIPPED_OAK_TOP,(true,false)=>crate::texture::TILE_STRIPPED_OAK_SIDE,
    })
}
/// No fallback, o V segue a fibra no eixo horizontal do tronco.
/// Os modelos Java locais fornecem UV exato quando disponíveis.
pub fn oak_grain_uv(id:BlockId,face_axis:usize,p:[f32;3])->Option<[f32;2]>{
    if !(650..=654).contains(&id.0){return None;}
    let (_,axis)=oak_log_state(id)?;let axis=axis as usize;
    if axis==1||axis==face_axis{return None;}
    let other=3-axis-face_axis;Some([p[other],-p[axis]])
}
/// Java 1.16.2 all orientations; ChainBlock 1.21.1 X/Y/Z shapes.
pub fn chain_axis(id:BlockId)->Option<u8>{let n=id.0.checked_sub(CHAIN_X.0)?;(n<3).then_some(n as u8)}
pub fn chain_block(axis:u8)->BlockId{BlockId(CHAIN_X.0+(axis.min(2)as u16))}
pub fn chain_bounds(id:BlockId)->Option<([f32;3],[f32;3])>{
    let axis=chain_axis(id)? as usize;
    // ChainBlock.field_31054=6.5f, field_31055=9.5f (Yarn 1.21.1 build.3).
    // https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/constant-values.html
    let mut lo=[6.5/16.;3];let mut hi=[9.5/16.;3];lo[axis]=0.;hi[axis]=1.;Some((lo,hi))
}
pub fn chain_from_normal(normal:crate::math::IVec3)->Option<BlockId>{
    match (normal.x,normal.y,normal.z){
        (-1|1,0,0)=>Some(CHAIN_X),(0,-1|1,0)=>Some(CHAIN_Y),(0,0,-1|1)=>Some(CHAIN_Z),_=>None
    }
}
pub const FLOWER_POT:BlockId=BlockId(crate::flower_pot::FIRST);
pub const CLAY:BlockId=BlockId(796);
pub const BARREL:BlockId=BlockId(crate::barrel::FIRST);
pub const NOTE_BLOCK:BlockId=BlockId(crate::note_block::FIRST);
pub fn beehive_front_tile(id:BlockId,axis:usize,sign:i32)->Option<u16>{
    let h=crate::bee::HivePose::from_id(id)?;
    let (x,z)=facing_offset(h.facing);
    if !((axis==0&&x==sign)||(axis==2&&z==sign)){return None;}
    Some(match(h.nest,h.full){
        (true,false)=>crate::texture::TILE_BEE_NEST_FRONT,(true,true)=>crate::texture::TILE_BEE_NEST_FULL,
        (false,false)=>crate::texture::TILE_BEEHIVE_FRONT,(false,true)=>crate::texture::TILE_BEEHIVE_FULL})
}

pub fn door_powered(id: BlockId) -> bool {
    (POWERED_DOOR_FIRST.0..=POWERED_DOOR_LAST.0).contains(&id.0)
}

pub fn is_stone_plate(id: BlockId) -> bool { matches!(id, STONE_PLATE_OFF | STONE_PLATE_ON) }

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ComparatorState {
    pub facing:u8,
    pub subtract:bool,
    pub output:u8,
}
pub fn comparator_state(id:BlockId)->Option<ComparatorState> {
    let d=id.0.checked_sub(COMPARATOR_FIRST.0)?;
    (d<128).then_some(ComparatorState{facing:(d/32) as u8,subtract:d&16!=0,output:(d%16) as u8})
}
pub fn comparator_block(facing:u8,subtract:bool,output:u8)->BlockId {
    BlockId(COMPARATOR_FIRST.0+u16::from(facing%4)*32+u16::from(subtract)*16+u16::from(output.min(15)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeaterState {
    /// Lado por onde o sinal sai (0 norte, 1 sul, 2 leste, 3 oeste).
    pub facing: u8,
    pub delay: u8,
    pub powered: bool,
}

pub fn repeater_state(id: BlockId) -> Option<RepeaterState> {
    let d = id.0.checked_sub(REPEATER_FIRST.0)?;
    if d >= 32 { return None; }
    Some(RepeaterState { facing: (d / 8) as u8, delay: ((d / 2) % 4 + 1) as u8, powered: d & 1 != 0 })
}

pub fn repeater_block(facing: u8, delay: u8, powered: bool) -> BlockId {
    BlockId(REPEATER_FIRST.0 + u16::from(facing % 4) * 8
        + u16::from(delay.clamp(1, 4) - 1) * 2 + u16::from(powered))
}

pub const PUMPKIN_STEM_0: BlockId = BlockId(317);
pub const PUMPKIN_STEM_LAST: BlockId = BlockId(320);
pub const PUMPKIN: BlockId = BlockId(321);
pub const CARVED_PUMPKIN_FIRST: BlockId = BlockId(322);
pub const JACK_O_LANTERN_FIRST: BlockId = BlockId(326);
pub const JACK_O_LANTERN_LAST: BlockId = BlockId(329);
/// Norte, sul, leste, oeste, primeiro no piso e depois na parede.
pub fn dragon_head_pose(id: BlockId) -> Option<(bool, u8)> {
    let i=id.0.checked_sub(DRAGON_HEAD.0)?;
    (i < 8).then_some((i >= 4, (i % 4) as u8))
}
pub fn dragon_head_block(wall: bool, facing: u8) -> BlockId {
    BlockId(DRAGON_HEAD.0 + 4 * u16::from(wall) + u16::from(facing % 4))
}
pub fn dragon_head_support(pos: crate::math::IVec3, id: BlockId) -> Option<crate::math::IVec3> {
    use crate::math::IVec3;
    let (wall, facing)=dragon_head_pose(id)?;
    let (dx,dz)=facing_offset(facing);
    Some(pos + if wall { IVec3::new(-dx,0,-dz) } else { IVec3::new(0,-1,0) })
}

pub fn is_ender_chest(id: BlockId) -> bool {
    (ENDER_CHEST.0..=ENDER_CHEST_LAST.0).contains(&id.0)
}

pub fn is_chest(id: BlockId) -> bool {
    id == CHEST || (CHEST_STATE_FIRST.0..=CHEST_STATE_LAST.0).contains(&id.0)
}

pub const fn activator_rail_state(id: BlockId) -> Option<bool> {
    match id.0 {
        291 => Some(false),
        292 => Some(true),
        _ => None,
    }
}

pub const fn detector_rail_state(id: BlockId) -> Option<bool> {
    match id.0 {
        289 => Some(false),
        290 => Some(true),
        _ => None,
    }
}

pub const fn powered_rail_state(id: BlockId) -> Option<bool> {
    match id.0 {
        287 => Some(false),
        288 => Some(true),
        _ => None,
    }
}

pub const fn is_rail(id: BlockId) -> bool {
    id.0 == RAIL.0 || powered_rail_state(id).is_some() || detector_rail_state(id).is_some()
        || activator_rail_state(id).is_some()
}

/// Nível da água contida. Não é um bloco do solver de fluidos.
pub const fn cauldron_level(id: BlockId) -> Option<u8> {
    match id.0 {
        210 => Some(0),
        285 => Some(1),
        286 => Some(2),
        211 => Some(3),
        _ => None,
    }
}

pub const fn cauldron_block(level: u8) -> Option<BlockId> {
    match level {
        0 => Some(CAULDRON),
        1 => Some(CAULDRON_WATER_1),
        2 => Some(CAULDRON_WATER_2),
        3 => Some(CAULDRON_WATER),
        _ => None,
    }
}

pub fn cake_bites(id: BlockId) -> Option<u8> {
    (CAKE.0..=CAKE_LAST.0).contains(&id.0).then(|| (id.0 - CAKE.0) as u8)
}

pub fn cake_block(bites: u8) -> Option<BlockId> {
    (bites < crate::cake::SLICES).then(|| BlockId(CAKE.0 + u16::from(bites)))
}

/// Bloco mineral que conta para a pirâmide do farol.
pub fn is_beacon_mineral(id: BlockId) -> bool {
    matches!(id, IRON_BLOCK | GOLD_BLOCK | DIAMOND_BLOCK | EMERALD_BLOCK)
}

/// Portão de cerca: (aberto?, direção).
pub fn gate_info(id: BlockId) -> Option<(bool, u8)> {
    match id.0 {
        245..=248 => Some((false, (id.0 - 245) as u8)),
        249..=252 => Some((true, (id.0 - 249) as u8)),
        _ => None,
    }
}
pub fn gate_block(open: bool, facing: u8) -> BlockId {
    let base = if open { FENCE_GATE_OPEN.0 } else { FENCE_GATE_CLOSED.0 };
    BlockId(base + (facing % 4) as u16)
}
pub fn is_fence_gate(id: BlockId) -> bool {
    gate_info(id).is_some()
}

/// Alçapão: (metade de cima?, aberto?, direção da dobradiça).
pub fn trapdoor_info(id: BlockId) -> Option<(bool, bool, u8)> {
    match id.0 {
        253..=256 => Some((false, false, (id.0 - 253) as u8)),
        257..=260 => Some((true, false, (id.0 - 257) as u8)),
        261..=264 => Some((false, true, (id.0 - 261) as u8)),
        265..=268 => Some((true, true, (id.0 - 265) as u8)),
        _ => None,
    }
}
pub fn trapdoor_block(top: bool, open: bool, facing: u8) -> BlockId {
    let base = match (top, open) {
        (false, false) => TRAPDOOR_BOTTOM_CLOSED.0,
        (true, false) => TRAPDOOR_TOP_CLOSED.0,
        (false, true) => TRAPDOOR_BOTTOM_OPEN.0,
        (true, true) => TRAPDOOR_TOP_OPEN.0,
    };
    BlockId(base + (facing % 4) as u16)
}
pub fn is_trapdoor(id: BlockId) -> bool {
    trapdoor_info(id).is_some()
}

/// Caixa local da folha, compartilhada pela colisão e seleção.
pub fn trapdoor_bounds(id: BlockId) -> Option<([f32; 3], [f32; 3])> {
    let (top, open, facing) = trapdoor_info(id)?;
    let t = 3.0 / 16.0;
    if !open {
        return Some(if top {
            ([0.0, 1.0 - t, 0.0], [1.0, 1.0, 1.0])
        } else {
            ([0.0, 0.0, 0.0], [1.0, t, 1.0])
        });
    }
    let (dx, dz) = facing_offset(facing);
    Some(if dz < 0 {
        ([0.0, 0.0, 0.0], [1.0, 1.0, t])
    } else if dz > 0 {
        ([0.0, 0.0, 1.0 - t], [1.0, 1.0, 1.0])
    } else if dx > 0 {
        ([1.0 - t, 0.0, 0.0], [1.0, 1.0, 1.0])
    } else {
        ([0.0, 0.0, 0.0], [t, 1.0, 1.0])
    })
}


pub fn is_lantern(id: BlockId) -> bool {
    id == LANTERN || id == LANTERN_HANGING
}

/// O vizinho recebe braço de cerca/muro? Cerca, muro e portão
/// ligam entre si; bloco opaco de cubo cheio também recebe braço
/// (a cerca encosta na parede, como no clássico). Portões só recebem
/// os braços nas pontas, não na frente/trás, inclusive quando abertos.
pub fn connector_connects(neighbor: BlockId, neighbor_opaque_full: bool, direction: u8) -> bool {
    if let Some((_, facing)) = gate_info(neighbor) {
        return gate_axis_is_x(facing) == (direction >= 2);
    }
    neighbor == OAK_FENCE || neighbor == COBBLESTONE_WALL || neighbor_opaque_full
}

/// Eixo do painel (perpendicular ao eixo de passagem).
fn gate_axis_is_x(facing: u8) -> bool { facing < 2 }

/// Caixas visuais de cerca/muro: poste central + braços até a borda
/// para cada vizinho conectado. `neighbors`/`opaque_full` na ordem
/// das direções (0 norte, 1 sul, 2 leste, 3 oeste). Cerca: poste
/// 4/16 e duas travessas finas por braço; muro: poste 8/16 e braço
/// 6/16 de largura por 14/16 de altura.
pub fn connector_boxes(
    id: BlockId,
    neighbors: [BlockId; 4],
    opaque_full: [bool; 4],
) -> Vec<([f32; 3], [f32; 3])> {
    let mut boxes = Vec::new();
    if id == OAK_FENCE {
        boxes.push(([0.375, 0.0, 0.375], [0.625, 1.0, 0.625]));
        for (facing, neighbor) in neighbors.iter().enumerate() {
            if !connector_connects(*neighbor, opaque_full[facing], facing as u8) {
                continue;
            }
            let (dx, dz) = facing_offset(facing as u8);
            for (y0, y1) in [(0.375, 0.5625), (0.75, 0.9375)] {
                let (mut min, mut max) = ([0.4375, y0, 0.4375], [0.5625, y1, 0.5625]);
                if dx > 0 {
                    max[0] = 1.0;
                } else if dx < 0 {
                    min[0] = 0.0;
                }
                if dz > 0 {
                    max[2] = 1.0;
                } else if dz < 0 {
                    min[2] = 0.0;
                }
                boxes.push((min, max));
            }
        }
    } else if id == COBBLESTONE_WALL {
        boxes.push(([0.25, 0.0, 0.25], [0.75, 1.0, 0.75]));
        for (facing, neighbor) in neighbors.iter().enumerate() {
            if !connector_connects(*neighbor, opaque_full[facing], facing as u8) {
                continue;
            }
            let (dx, dz) = facing_offset(facing as u8);
            let (mut min, mut max) = ([0.3125, 0.0, 0.3125], [0.6875, 0.875, 0.6875]);
            if dx > 0 {
                max[0] = 1.0;
            } else if dx < 0 {
                min[0] = 0.0;
            }
            if dz > 0 {
                max[2] = 1.0;
            } else if dz < 0 {
                min[2] = 0.0;
            }
            boxes.push((min, max));
        }
    }
    boxes
}

/// Forma do trilho derivada dos vizinhos (ordem norte, sul, leste,
/// oeste). Curva guarda o canto para onde dobra: 0 nordeste,
/// 1 sudeste, 2 sudoeste, 3 noroeste. Cruz/T vira reta no eixo
/// com os dois lados (simplificação documentada: sem junção).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailShape {
    NorthSouth,
    EastWest,
    Curve(u8),
    /// Direção da ponta que está um bloco acima (N,S,E,W).
    Ascending(u8),
}

impl RailShape {
    pub fn sides(self) -> [u8; 2] {
        match self {
            Self::NorthSouth | Self::Ascending(0 | 1) => [0,1],
            Self::EastWest | Self::Ascending(2 | 3) => [2,3],
            Self::Curve(0) => [0,2],
            Self::Curve(1) => [1,2],
            Self::Curve(2) => [1,3],
            Self::Curve(_) => [0,3],
            Self::Ascending(_) => [0,1],
        }
    }

    pub fn edge_height(self, side: u8) -> u8 {
        u8::from(matches!(self, Self::Ascending(high) if high == side))
    }

    /// Altura adicional do quad em coordenadas locais da célula.
    pub fn rise_at(self, x: f32, z: f32) -> f32 {
        match self {
            Self::Ascending(0) => 1.0 - z,
            Self::Ascending(1) => z,
            Self::Ascending(2) => x,
            Self::Ascending(3) => 1.0 - x,
            _ => 0.0,
        }
    }
}

/// Consulta única para malha, mira e simulação; o getter já é
/// responsável pelo halo de chunks. Ligações horizontais existentes
/// (inclusive T/curva) ganham da inferência de rampa.
pub fn rail_shape_at<F: Fn([i32; 3]) -> BlockId>(get: F, cell: [i32; 3]) -> RailShape {
    let same = rail_level_neighbors(&get, cell);
    if let Some(high) = rising_side(&get, cell, same) {
        return RailShape::Ascending(high);
    }
    let mut links = same;
    if same.iter().filter(|&&b| is_rail(b)).count() < 2 {
        for side in 0..4u8 {
            let below = rail_adjacent(cell, side, -1);
            if !is_rail(links[side as usize]) && is_rail(get(below))
                && rising_side(&get, below, rail_level_neighbors(&get, below)) == Some(side ^ 1)
            {
                links[side as usize] = RAIL;
            }
        }
    }
    let planar = rail_shape(links);
    if get(cell) == RAIL || !matches!(planar, RailShape::Curve(_)) {
        return planar;
    }
    // Num canto não cabe trilho energizado: prioriza o eixo com
    // apoio nas duas direções, e N/S no empate (sem junção/curva).
    let ns = usize::from(is_rail(links[0])) + usize::from(is_rail(links[1]));
    let ew = usize::from(is_rail(links[2])) + usize::from(is_rail(links[3]));
    if ew > ns { RailShape::EastWest } else { RailShape::NorthSouth }
}

/// Consulta a célula ligada pela borda, na altura correspondente
/// e com a direção inversa de volta. O getter também limita residência.
pub fn rail_connection<F: Fn([i32; 3]) -> BlockId>(
    get: F, cell: [i32; 3], shape: RailShape, side: u8,
) -> Option<([i32; 3], RailShape)> {
    let edge = cell[1] + i32::from(shape.edge_height(side));
    let [x, _, z] = rail_adjacent(cell, side, 0);
    for y in [edge, edge - 1] {
        let next = [x,y,z];
        if !is_rail(get(next)) { continue; }
        let target = rail_shape_at(&get,next);
        let back = side ^ 1;
        if target.sides().contains(&back) && y+i32::from(target.edge_height(back)) == edge {
            return Some((next,target));
        }
    }
    None
}

pub const RAIL_BASE_HEIGHT: f32 = 0.0625;

fn rail_adjacent(cell: [i32; 3], side: u8, dy: i32) -> [i32; 3] {
    let (dx, dz) = facing_offset(side);
    [cell[0] + dx, cell[1] + dy, cell[2] + dz]
}

fn rail_level_neighbors<F: Fn([i32; 3]) -> BlockId>(get: &F, cell: [i32; 3]) -> [BlockId; 4] {
    std::array::from_fn(|side| get(rail_adjacent(cell, side as u8, 0)))
}

fn rising_side<F: Fn([i32; 3]) -> BlockId>(
    get: &F, cell: [i32; 3], same: [BlockId; 4],
) -> Option<u8> {
    let mut one = None;
    for side in 0..4u8 {
        let support = same[side as usize];
        if support.is_air() || is_fluid(support) || !is_full_cube(support)
            || !is_rail(get(rail_adjacent(cell, side, 1)))
            || (0..4u8).any(|i| i != side ^ 1 && is_rail(same[i as usize]))
        {
            continue;
        }
        if one.is_some() { return None; }
        one = Some(side);
    }
    one
}

pub fn rail_shape(neighbors: [BlockId; 4]) -> RailShape {
    let (n, s, e, w) = (
        is_rail(neighbors[0]),
        is_rail(neighbors[1]),
        is_rail(neighbors[2]),
        is_rail(neighbors[3]),
    );
    match (n, s, e, w) {
        (true, true, _, _) => RailShape::NorthSouth,
        (_, _, true, true) => RailShape::EastWest,
        (true, _, true, _) => RailShape::Curve(0),
        (_, true, true, _) => RailShape::Curve(1),
        (_, true, _, true) => RailShape::Curve(2),
        (true, _, _, true) => RailShape::Curve(3),
        (_, _, true, _) | (_, _, _, true) => RailShape::EastWest,
        _ => RailShape::NorthSouth,
    }
}

/// Caixas de colisão locais (podem passar de 1,0 em Y): cerca,
/// muro e portão fechado colidem até 1,5 de altura efetiva, como
/// no clássico — pulo comum (ápice ~1,13) não atravessa. A forma
/// visual continua com 1,0 (`shape_boxes`/`connector_boxes`); só a
/// colisão sobe. O resto colide pela forma visual.
pub fn collision_shape_boxes(
    id: BlockId,
    neighbors: [BlockId; 4],
    opaque_full: [bool; 4],
) -> Vec<([f32; 3], [f32; 3])> {
    // A seleção e a arte preservam 1 bloco de altura; a colisão do
    // cacto termina 1/16 abaixo do topo, dentro da célula de contato.
    if id == CACTUS {
        return vec![([0.0625, 0.0, 0.0625], [0.9375, 0.9375, 0.9375])];
    }
    if id == OAK_FENCE || id == COBBLESTONE_WALL {
        return connector_boxes(id, neighbors, opaque_full)
            .into_iter()
            .map(|(min, mut max)| {
                max[1] = 1.5;
                (min, max)
            })
            .collect();
    }
    if let Some((open, _)) = gate_info(id) {
        // As abas visuais giradas não são sólidas quando abertas.
        // Com elas, um vão de bloco deixava 13/16, menor que uma vaca.
        if open {
            return Vec::new();
        }
        return shape_boxes(id)
            .into_iter()
            .map(|(min, mut max)| {
                max[1] = 1.5;
                (min, max)
            })
            .collect();
    }
    shape_boxes(id)
}

/// Estágio (0..3) de cultura nova, com a base do bloco.
pub fn crop_stage(id: BlockId) -> Option<(BlockId, u8)> {
    for base in [NETHER_WART_0, CARROT_0, MELON_STEM_0, POTATO_0, BEETROOT_0, PUMPKIN_STEM_0] {
        if (base.0..base.0 + 4).contains(&id.0) {
            return Some((base, (id.0 - base.0) as u8));
        }
    }
    None
}
pub fn crop_block(base: BlockId, stage: u8) -> BlockId {
    BlockId(base.0 + stage.min(3) as u16)
}
pub fn is_crop(id: BlockId) -> bool {
    crop_stage(id).is_some()
}

/// Planta fina sem colisão (arbusto seco, grama alta, flor).
pub fn is_plant(id: BlockId) -> bool {
    id == DEAD_BUSH || id == TALL_GRASS || id == FLOWER || id == DANDELION || is_small_mushroom(id) || crate::sweet_berry::age(id).is_some()
}

pub fn is_small_mushroom(id: BlockId) -> bool {
    matches!(id, BROWN_MUSHROOM | RED_MUSHROOM)
}

/// Bloco desenhado como dois planos diagonais cruzados com textura
/// recortada (cutout): plantas, culturas, muda, cana e fungo. A caixa
/// de `shape_boxes` continua valendo para colisão/raycast; quem muda
/// é só o desenho (ver `meshing::push_cross_plant`). O alpha destes
/// blocos é 1,0 de propósito: cutout vai no passe opaco (depth +
/// discard pelo alpha da textura), não no translúcido com blend.
pub fn is_cross_plant(id: BlockId) -> bool {
    is_plant(id)
        || crate::cave_vine::State::from_id(id).is_some()
        || wheat_stage(id).is_some()
        || is_crop(id)
        || id == SAPLING
        || id == SUGAR_CANE
        || id == INFERNAL_FUNGUS
}

/// Planta que a água corrente quebra ao entrar na célula, como no
/// vanilla (não é waterloggable): arbusto seco, grama alta, flor,
/// trigo/cenoura/caule de melancia/verruga, muda, cana e fungo.
/// Folha/tronco/cacto/melancia são sólidos ou waterloggables: ficam.
pub fn water_breaks_plant(id: BlockId) -> bool {
    is_cross_plant(id)||crate::cocoa::State::from_id(id).is_some()
}
/// Folha de qualquer árvore (drop de muda/maçã e tint de bioma).
pub fn is_leaves(id: BlockId) -> bool {
    id == LEAVES || id == SPRUCE_LEAVES || id == JUNGLE_LEAVES || id == ACACIA_LEAVES || id == DARK_OAK_LEAVES
}
/// Tronco de qualquer árvore (receita de tábuas aceita todos).
pub fn is_log(id: BlockId) -> bool {
    id == LOG || id == SPRUCE_LOG || id == JUNGLE_LOG || id == ACACIA_LOG || id == DARK_OAK_LOG || matches!(id,STRIPPED_OAK_X|STRIPPED_OAK_Y|STRIPPED_OAK_Z|OAK_LOG_X|OAK_LOG_Z)
}

pub fn is_final_frame(id: BlockId) -> bool {
    id == FINAL_FRAME || id == FINAL_FRAME_EYE
}
pub fn is_final_portal(id: BlockId) -> bool {
    id == FINAL_PORTAL
}

/// É uma estação de trabalho de aldeão?
pub fn is_workstation(id: BlockId) -> bool {
    (COMPOSTER.0..=BREWING_STAND.0).contains(&id.0)
}

pub fn is_kinetic_block(id: BlockId) -> bool {
    (SHAFT.0..=HOPPER.0).contains(&id.0)
}
/// Eixo de rotação (0=X, 1=Y, 2=Z) dos blocos orientados por eixo.
pub fn kinetic_axis(id: BlockId) -> Option<u8> {
    match id.0 {
        155..=166 => Some(((id.0 - 155) % 3) as u8),
        167 => Some(0),
        168 => Some(2),
        _ => None,
    }
}
pub const fn shaft_block(axis: u8) -> BlockId { BlockId(SHAFT.0 + (axis % 3) as u16) }
pub const fn gear_block(axis: u8) -> BlockId { BlockId(GEAR.0 + (axis % 3) as u16) }
pub const fn large_gear_block(axis: u8) -> BlockId {
    BlockId(LARGE_GEAR.0 + (axis % 3) as u16)
}
pub const fn gearbox_block(axis: u8) -> BlockId {
    BlockId(GEARBOX.0 + (axis % 3) as u16)
}
pub const fn waterwheel_block(axis: u8) -> BlockId {
    if axis == 2 { BlockId(168) } else { WATERWHEEL }
}
/// Direção de viagem da correia (0..4), se for correia.
pub fn belt_facing(id: BlockId) -> Option<u8> {
    if (BELT.0..BELT.0 + 4).contains(&id.0) {
        Some((id.0 - BELT.0) as u8)
    } else {
        None
    }
}
pub const fn belt_block(facing: u8) -> BlockId {
    BlockId(BELT.0 + (facing % 4) as u16)
}

pub fn is_digital_device(id: BlockId) -> bool {
    (STORAGE_CONTROLLER.0..=CRAFTING_CPU.0).contains(&id.0)
}

pub fn is_machine(id: BlockId) -> bool {
    (GENERATOR.0..=COMPRESSOR.0).contains(&id.0) || id == STORAGE_CONTROLLER
}
/// Tier do cabo (0 baixa, 1 média, 2 alta), se for cabo.
pub fn cable_tier(id: BlockId) -> Option<u8> {
    if (CABLE.0..CABLE.0 + 3).contains(&id.0) {
        Some((id.0 - CABLE.0) as u8)
    } else {
        None
    }
}
pub const fn cable_block(tier: u8) -> BlockId {
    BlockId(CABLE.0 + (if tier > 2 { 2 } else { tier }) as u16)
}
/// Tier do conduíte (0 básico, 1 avançado, 2 elite), se for conduíte.
pub fn conduit_tier(id: BlockId) -> Option<u8> {
    if (CONDUIT.0..CONDUIT.0 + 3).contains(&id.0) {
        Some((id.0 - CONDUIT.0) as u8)
    } else {
        None
    }
}
pub const fn conduit_block(tier: u8) -> BlockId {
    BlockId(CONDUIT.0 + (if tier > 2 { 2 } else { tier }) as u16)
}

pub fn is_portal(id: BlockId) -> bool {
    id == PORTAL_X || id == PORTAL_Z
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FluidKind { Water, Lava }

/// (tipo, nível 0=fonte, caindo?) se o bloco for fluido.
pub fn fluid_info(id: BlockId) -> Option<(FluidKind, u8, bool)> {
    match id {
        WATER => Some((FluidKind::Water, 0, false)),
        LAVA => Some((FluidKind::Lava, 0, false)),
        WATER_FALLING => Some((FluidKind::Water, 1, true)),
        LAVA_FALLING => Some((FluidKind::Lava, 1, true)),
        _ if (WATER_FLOWING.0..WATER_FLOWING.0 + 7).contains(&id.0) => {
            Some((FluidKind::Water, (id.0 - WATER_FLOWING.0 + 1) as u8, false))
        }
        _ if (LAVA_FLOWING.0..LAVA_FLOWING.0 + 3).contains(&id.0) => {
            Some((FluidKind::Lava, (id.0 - LAVA_FLOWING.0 + 1) as u8, false))
        }
        _ => None,
    }
}
pub fn fluid_block(kind: FluidKind, level: u8, falling: bool) -> BlockId {
    match (kind, level, falling) {
        (FluidKind::Water, 0, _) => WATER,
        (FluidKind::Lava, 0, _) => LAVA,
        (FluidKind::Water, _, true) => WATER_FALLING,
        (FluidKind::Lava, _, true) => LAVA_FALLING,
        (FluidKind::Water, l, false) => BlockId(WATER_FLOWING.0 + l.clamp(1, 7) as u16 - 1),
        (FluidKind::Lava, l, false) => BlockId(LAVA_FLOWING.0 + l.clamp(1, 3) as u16 - 1),
    }
}
pub fn is_fluid(id: BlockId) -> bool { fluid_info(id).is_some() }
pub fn is_water(id: BlockId) -> bool { matches!(fluid_info(id), Some((FluidKind::Water, _, _))) }
pub fn is_lava(id: BlockId) -> bool { matches!(fluid_info(id), Some((FluidKind::Lava, _, _))) }
pub fn fluid_max_level(kind: FluidKind) -> u8 {
    match kind { FluidKind::Water => 7, FluidKind::Lava => 3 }
}
/// Altura visual 0..1 do fluido (fonte/caindo quase cheios).
pub fn fluid_height(id: BlockId) -> Option<f32> {
    let (kind, level, falling) = fluid_info(id)?;
    if level == 0 || falling { return Some(0.875); }
    let max = fluid_max_level(kind) as f32;
    Some(0.875 - (level as f32 - 1.0) * (0.75 / max))
}
pub fn is_anvil(id: BlockId) -> bool { (ANVIL.0..ANVIL.0 + 3).contains(&id.0) }
pub fn anvil_damage(id: BlockId) -> Option<u8> {
    if is_anvil(id) { Some((id.0 - ANVIL.0) as u8) } else { None }
}

/// Deslocamento (dx, dz) de uma direção 0..4 (norte, sul, leste, oeste).
pub fn facing_offset(facing: u8) -> (i32, i32) {
    match facing % 4 {
        0 => (0, -1),
        1 => (0, 1),
        2 => (1, 0),
        _ => (-1, 0),
    }
}

/// Direção dominante de um vetor de olhar horizontal.
pub fn facing_from_look(dir: crate::math::Vec3) -> u8 {
    if dir.x.abs() > dir.z.abs() {
        if dir.x > 0.0 { 2 } else { 3 }
    } else if dir.z > 0.0 {
        1
    } else {
        0
    }
}

pub fn is_bed(id: BlockId) -> bool {
    (BED_FOOT.0..BED_HEAD.0 + 4).contains(&id.0)
}
pub fn is_bed_head(id: BlockId) -> bool {
    (BED_HEAD.0..BED_HEAD.0 + 4).contains(&id.0)
}
pub fn bed_facing(id: BlockId) -> u8 {
    ((id.0 - BED_FOOT.0) % 4) as u8
}
pub fn bed_block(head: bool, facing: u8) -> BlockId {
    let base = if head { BED_HEAD.0 } else { BED_FOOT.0 };
    BlockId(base + (facing % 4) as u16)
}

/// Porta: (metade de cima?, aberta?, direção).
pub fn door_info(id: BlockId) -> Option<(bool, bool, u8)> {
    let id = if door_powered(id) {
        BlockId(DOOR_LOWER_CLOSED.0 + id.0 - POWERED_DOOR_FIRST.0)
    } else { id };
    match id.0 {
        42..=45 => Some((false, false, (id.0 - 42) as u8)),
        46..=49 => Some((true, false, (id.0 - 46) as u8)),
        50..=53 => Some((false, true, (id.0 - 50) as u8)),
        54..=57 => Some((true, true, (id.0 - 54) as u8)),
        _ => None,
    }
}
pub fn door_block(upper: bool, open: bool, facing: u8) -> BlockId {
    let base = match (upper, open) {
        (false, false) => DOOR_LOWER_CLOSED.0,
        (true, false) => DOOR_UPPER_CLOSED.0,
        (false, true) => DOOR_LOWER_OPEN.0,
        (true, true) => DOOR_UPPER_OPEN.0,
    };
    BlockId(base + (facing % 4) as u16)
}

pub fn door_block_with_power(upper: bool, open: bool, facing: u8, powered: bool) -> BlockId {
    let id = door_block(upper, open, facing);
    if powered { BlockId(POWERED_DOOR_FIRST.0 + id.0 - DOOR_LOWER_CLOSED.0) } else { id }
}

/// Laje: (de pedra?, posição 0 baixo / 1 cima / 2 dupla).
pub fn slab_info(id: BlockId) -> Option<(bool, u8)> {
    match id {
        WOOD_SLAB_BOTTOM => Some((false, 0)),
        WOOD_SLAB_TOP => Some((false, 1)),
        WOOD_SLAB_DOUBLE => Some((false, 2)),
        STONE_SLAB_BOTTOM => Some((true, 0)),
        STONE_SLAB_TOP => Some((true, 1)),
        STONE_SLAB_DOUBLE => Some((true, 2)),
        _ => None,
    }
}
pub fn slab_block(stone: bool, position: u8) -> BlockId {
    let base = if stone { STONE_SLAB_BOTTOM.0 } else { WOOD_SLAB_BOTTOM.0 };
    BlockId(base + position.min(2) as u16)
}

/// Laje da estrutura para render/seleção; sem fundir com pedra ou madeira.
pub fn slab_half(id: BlockId) -> Option<u8> {
    match id {
        PURPUR_SLAB => Some(0),
        PURPUR_SLAB_TOP => Some(1),
        PURPUR_SLAB_DOUBLE => Some(2),
        _ => slab_info(id).map(|(_, half)| half),
    }
}

/// Escada: (de pedra?, direção para onde sobe).
pub fn stairs_info(id: BlockId) -> Option<(bool, u8)> {
    match id.0 {
        64..=67 => Some((false, (id.0 - 64) as u8)),
        68..=71 => Some((true, (id.0 - 68) as u8)),
        _ => None,
    }
}
pub fn stairs_block(stone: bool, facing: u8) -> BlockId {
    let base = if stone { STONE_STAIRS.0 } else { WOOD_STAIRS.0 };
    BlockId(base + (facing % 4) as u16)
}

/// Potência do pó de redstone (0..15), se for fio.
pub fn wire_power(id: BlockId) -> Option<u8> {
    if (REDSTONE_WIRE.0..REDSTONE_WIRE.0 + 16).contains(&id.0) {
        Some((id.0 - REDSTONE_WIRE.0) as u8)
    } else {
        None
    }
}
pub fn wire_block(power: u8) -> BlockId {
    BlockId(REDSTONE_WIRE.0 + power.min(15) as u16)
}
pub fn is_wire(id: BlockId) -> bool {
    wire_power(id).is_some()
}

/// Pistão: (estado 0 recolhido / 1 estendido / 2 cabeça, direção).
pub fn piston_info(id: BlockId) -> Option<(u8, u8)> {
    match id.0 {
        96..=99 => Some((0, (id.0 - 96) as u8)),
        100..=103 => Some((1, (id.0 - 100) as u8)),
        104..=107 => Some((2, (id.0 - 104) as u8)),
        _ => None,
    }
}
pub fn piston_block(state: u8, facing: u8) -> BlockId {
    let base = match state {
        1 => PISTON_EXTENDED.0,
        2 => PISTON_HEAD.0,
        _ => PISTON.0,
    };
    BlockId(base + (facing % 4) as u16)
}

/// Caixas da forma do bloco em coordenadas locais 0..1: servem para
/// colisão e para o meshing de formas não cúbicas. Cubo cheio devolve
/// a caixa unitária. É aqui que porta fina, laje, escada, cama e fio
/// de redstone ganham corpo sem complicar o chunk (só o ID muda).
pub fn shape_boxes(id: BlockId) -> Vec<([f32; 3], [f32; 3])> {
    #[cfg(feature="qa-camaras")]
    if let Some(bounds) = crate::camara_desafio::folha(id) { return vec![bounds]; }
    if let Some(s)=crate::cave_vine::State::from_id(id){return vec![s.bounds()];}
    if let Some(a)=crate::sweet_berry::age(id){return vec![crate::sweet_berry::bounds(a)];}
    if let Some(pot)=crate::flower_pot::Pot::from_id(id){return vec![pot.bounds_qa()];}
    if let Some(s)=crate::cocoa::State::from_id(id){return vec![s.bounds()];}
    // A placa usa a mesma caixa fina da seleção. Sua definição não
    // é sólida, então collision_shape_boxes continua sem colisão.
    if let Some(pose)=crate::sign::SignPose::from_id(id) {
        return vec![pose.selection()];
    }
    if let Some(bounds)=chain_bounds(id){return vec![bounds];}
    if repeater_state(id).is_some() || comparator_state(id).is_some() {
        return vec![([0.; 3], [1., 0.125, 1.])];
    }
    if let Some(bites) = cake_bites(id) {
        // Margem de 1 texel em cada ponta e 2 texels por fatia.
        return vec![([(1 + 2 * bites) as f32 / 16.0, 0.0, 1.0 / 16.0],
                     [15.0 / 16.0, 0.5, 15.0 / 16.0])];
    }
    let full = vec![([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])];
    if id == WITHER_SKULL {
        // Crânio menor que o bloco, apoiado na base.
        return vec![([0.25, 0.0, 0.25], [0.75, 0.5, 0.75])];
    }
    if let Some((wall,facing))=dragon_head_pose(id) {
        let (lo,hi) = if wall {
            match facing {
                0 => ([0.20,0.12,0.28],[0.80,0.87,1.0]),
                1 => ([0.20,0.12,0.0],[0.80,0.87,0.72]),
                2 => ([0.0,0.12,0.20],[0.72,0.87,0.80]),
                _ => ([0.28,0.12,0.20],[1.0,0.87,0.80]),
            }
        } else if facing <= 1 { ([0.20,0.,0.14],[0.80,0.75,0.86]) }
          else { ([0.14,0.,0.20],[0.86,0.75,0.80]) };
        return vec![(lo,hi)];
    }
    if is_ender_chest(id) {
        return vec![([0.0625, 0., 0.0625], [0.9375, 0.875, 0.9375])];
    }
    if let Some(pose) = crate::storage::chest_pose(id) {
        let (mut min,mut max)=([0.0625,0.0,0.0625],[0.9375,0.875,0.9375]);
        if let Some(d)=crate::storage::chest_mate_offset(pose) {
            if d.x>0 {max[0]=1.;} else if d.x<0 {min[0]=0.;}
            if d.z>0 {max[2]=1.;} else if d.z<0 {min[2]=0.;}
        }
        return vec![(min,max)];
    }
    if is_bed(id) {
        return vec![([0.0, 0.0, 0.0], [1.0, 0.5625, 1.0])];
    }
    if let Some((_, open, facing)) = door_info(id) {
        // Painel fino: fechado encosta na borda da direção; aberto gira
        // 90° e encosta na borda lateral (dobradiça simplificada).
        let t = 0.1875;
        let (dx, dz) = facing_offset(facing);
        let (min, max) = if !open {
            if dz != 0 {
                let z0 = if dz > 0 { 1.0 - t } else { 0.0 };
                ([0.0, 0.0, z0], [1.0, 1.0, z0 + t])
            } else {
                let x0 = if dx > 0 { 1.0 - t } else { 0.0 };
                ([x0, 0.0, 0.0], [x0 + t, 1.0, 1.0])
            }
        } else if dz != 0 {
            ([0.0, 0.0, 0.0], [t, 1.0, 1.0])
        } else {
            ([0.0, 0.0, 0.0], [1.0, 1.0, t])
        };
        return vec![(min, max)];
    }
    if let Some(position) = slab_half(id) {
        return match position {
            0 => vec![([0.0, 0.0, 0.0], [1.0, 0.5, 1.0])],
            1 => vec![([0.0, 0.5, 0.0], [1.0, 1.0, 1.0])],
            _ => full,
        };
    }
    if let Some(geometry) = crate::end_city::shape_boxes(id) {
        return geometry;
    }
    if let Some((_, facing)) = stairs_info(id) {
        // Degrau de baixo inteiro + metade de cima do lado para onde sobe.
        let (dx, dz) = facing_offset(facing);
        let top = if dz < 0 {
            ([0.0, 0.5, 0.0], [1.0, 1.0, 0.5])
        } else if dz > 0 {
            ([0.0, 0.5, 0.5], [1.0, 1.0, 1.0])
        } else if dx > 0 {
            ([0.5, 0.5, 0.0], [1.0, 1.0, 1.0])
        } else {
            ([0.0, 0.5, 0.0], [0.5, 1.0, 1.0])
        };
        return vec![([0.0, 0.0, 0.0], [1.0, 0.5, 1.0]), top];
    }
    if is_wire(id) {
        return vec![([0.0, 0.0, 0.0], [1.0, 0.0625, 1.0])];
    }
    if id == TORCH || id == REDSTONE_TORCH_ON || id == REDSTONE_TORCH_OFF {
        return vec![([0.4, 0.0, 0.4], [0.6, 0.7, 0.6])];
    }
    if id == LEVER_OFF || id == LEVER_ON {
        return vec![
            ([0.25, 0.0, 0.25], [0.75, 0.25, 0.75]),
            ([0.42, 0.25, 0.42], [0.58, 0.85, 0.58]),
        ];
    }
    if id == BUTTON_OFF {
        return vec![([0.31, 0.0, 0.31], [0.69, 0.25, 0.69])];
    }
    if id == BUTTON_ON {
        return vec![([0.31, 0.0, 0.31], [0.69, 0.125, 0.69])];
    }
    if let Some((2, facing)) = piston_info(id) {
        // Cabeça do pistão: placa na frente + braço até a base.
        let (dx, dz) = facing_offset(facing);
        let plate = if dz < 0 {
            ([0.0, 0.0, 0.0], [1.0, 1.0, 0.25])
        } else if dz > 0 {
            ([0.0, 0.0, 0.75], [1.0, 1.0, 1.0])
        } else if dx > 0 {
            ([0.75, 0.0, 0.0], [1.0, 1.0, 1.0])
        } else {
            ([0.0, 0.0, 0.0], [0.25, 1.0, 1.0])
        };
        return vec![plate, ([0.375, 0.375, 0.375], [0.625, 0.625, 0.625])];
    }
    if id == ENCHANTING_TABLE {
        return vec![([0.0, 0.0, 0.0], [1.0, 0.75, 1.0])];
    }
    if is_anvil(id) {
        // Base larga, cintura fina e topo largo (forma clássica).
        return vec![
            ([0.125, 0.0, 0.25], [0.875, 0.25, 0.75]),
            ([0.375, 0.25, 0.375], [0.625, 0.625, 0.625]),
            ([0.0, 0.625, 0.1875], [1.0, 1.0, 0.8125]),
        ];
    }
    if id == SUGAR_CANE {
        return vec![([0.125, 0.0, 0.125], [0.875, 1.0, 0.875])];
    }
    if let Some(h) = fluid_height(id) {
        if fluid_info(id).map(|(_, level, _)| level) != Some(0) {
            return vec![([0.0, 0.0, 0.0], [1.0, h, 1.0])];
        }
    }
    if id == FARMLAND {
        return vec![([0.0, 0.0, 0.0], [1.0, 0.9375, 1.0])];
    }
    if wheat_stage(id).is_some() || is_crop(id) || id == SAPLING {
        return vec![([0.15, 0.0, 0.15], [0.85, 0.85, 0.85])];
    }
    if id == INFERNAL_FUNGUS {
        return vec![([0.25, 0.0, 0.25], [0.75, 0.75, 0.75])];
    }
    if id == PORTAL_X {
        // Plano fino no meio da célula, correndo ao longo de X.
        return vec![([0.0, 0.0, 0.4375], [1.0, 1.0, 0.5625])];
    }
    if id == PORTAL_Z {
        return vec![([0.4375, 0.0, 0.0], [0.5625, 1.0, 1.0])];
    }
    if id == COMPOSTER {
        // Caixa de ripas: paredes até quase o topo do bloco, fundo e
        // o composto dentro (topo usa TILE_COMPOSTER_TOP). Antes as
        // paredes paravam em 0,875 com o interior vazio e a faixa
        // verde do tile único aparecia flutuando nas bordas.
        return vec![
            ([0.0, 0.0, 0.0], [1.0, 0.125, 1.0]),
            ([0.0, 0.0, 0.0], [0.125, 0.9375, 1.0]),
            ([0.875, 0.0, 0.0], [1.0, 0.9375, 1.0]),
            ([0.125, 0.0, 0.0], [0.875, 0.9375, 0.125]),
            ([0.125, 0.0, 0.875], [0.875, 0.9375, 1.0]),
            // Composto assentado dentro da caixa.
            ([0.125, 0.125, 0.125], [0.875, 0.625, 0.875]),
        ];
    }
    if id == GRINDSTONE {
        return vec![
            ([0.125, 0.0, 0.25], [0.875, 0.25, 0.75]),
            ([0.25, 0.25, 0.375], [0.75, 0.875, 0.625]),
        ];
    }
    if id == LECTERN {
        return vec![
            ([0.25, 0.0, 0.25], [0.75, 0.625, 0.75]),
            ([0.0, 0.625, 0.125], [1.0, 0.9375, 0.875]),
        ];
    }
    if id == BREWING_STAND {
        return vec![
            ([0.125, 0.0, 0.125], [0.875, 0.125, 0.875]),
            ([0.4375, 0.125, 0.4375], [0.5625, 0.875, 0.5625]),
            ([0.125, 0.75, 0.4375], [0.875, 0.875, 0.5625]),
        ];
    }
    if id == FINAL_FRAME || id == FINAL_FRAME_EYE {
        // Moldura um pouco mais baixa que o cubo (o olho fica no topo).
        return vec![([0.0, 0.0, 0.0], [1.0, 0.8125, 1.0])];
    }
    if id == FINAL_PORTAL {
        // Lâmina horizontal de céu estrelado; sem colisão (solid=false).
        return vec![([0.0, 0.375, 0.0], [1.0, 0.625, 1.0])];
    }
    if id == END_CRYSTAL {
        return vec![([0.1875, 0.0, 0.1875], [0.8125, 1.0, 0.8125])];
    }
    if id == CHORUS_STEM || id == CHORUS_FLOWER {
        return vec![([0.1875, 0.0, 0.1875], [0.8125, 1.0, 0.8125])];
    }
    if id == DRAGON_EGG {
        return vec![([0.125, 0.0, 0.125], [0.875, 1.0, 0.875])];
    }
    if id == DIRT_PATH {
        // Caminho um pouco abaixo do bloco cheio, como no clássico.
        return vec![([0.0, 0.0, 0.0], [1.0, 0.9375, 1.0])];
    }
    if id == SNOW_LAYER {
        return vec![([0.0, 0.0, 0.0], [1.0, 0.125, 1.0])];
    }
    if id == CACTUS {
        return vec![([0.0625, 0.0, 0.0625], [0.9375, 1.0, 0.9375])];
    }
    if is_small_mushroom(id) {
        return vec![([0.20, 0.0, 0.20], [0.80, 0.48, 0.80])];
    }
    if is_plant(id) {
        return vec![([0.15, 0.0, 0.15], [0.85, 0.9, 0.85])];
    }
    if id == PRESSURE_PLATE || is_stone_plate(id) {
        let height = if id == STONE_PLATE_ON { 0.03125 } else { 0.0625 };
        return vec![([0.0625, 0.0, 0.0625], [0.9375, height, 0.9375])];
    }
    if cauldron_level(id).is_some() {
        // Paredes finas, fundo e borda; a água é o topo da caixa interna
        // desenhada pelo tile de cima (forma simples, sem nível parcial).
        return vec![
            ([0.0, 0.0, 0.0], [1.0, 0.25, 1.0]),
            ([0.0, 0.25, 0.0], [0.125, 1.0, 1.0]),
            ([0.875, 0.25, 0.0], [1.0, 1.0, 1.0]),
            ([0.125, 0.25, 0.0], [0.875, 1.0, 0.125]),
            ([0.125, 0.25, 0.875], [0.875, 1.0, 1.0]),
        ];
    }
    if is_kinetic_block(id) {
        // Formas próprias: eixo fino ao longo do eixo, disco de
        // engrenagem/roda fino no eixo, correia baixa, funil afunilando.
        // A rotação visual é dinâmica (render), a caixa é colisão/raycast.
        if let Some(axis) = kinetic_axis(id) {
            let (lo, hi) = if (GEAR.0..GEARBOX.0).contains(&id.0) {
                (0.0625, 0.9375) // disco da engrenagem
            } else if id == WATERWHEEL || id.0 == 168 {
                (0.0, 1.0)
            } else if (GEARBOX.0..WATERWHEEL.0).contains(&id.0) {
                return full;
            } else {
                (0.3125, 0.6875) // eixo
            };
            let thick = if (SHAFT.0..GEAR.0).contains(&id.0) { (0.0, 1.0) } else { (0.3125, 0.6875) };
            let mut min = [lo, lo, lo];
            let mut max = [hi, hi, hi];
            min[axis as usize] = thick.0;
            max[axis as usize] = thick.1;
            if (SHAFT.0..GEAR.0).contains(&id.0) {
                min = [0.3125; 3];
                max = [0.6875; 3];
                min[axis as usize] = 0.0;
                max[axis as usize] = 1.0;
            }
            return vec![(min, max)];
        }
        if belt_facing(id).is_some() {
            return vec![([0.0, 0.0, 0.0], [1.0, 0.25, 1.0])];
        }
        if id == HOPPER {
            return vec![
                ([0.0, 0.625, 0.0], [1.0, 1.0, 1.0]),
                ([0.25, 0.25, 0.25], [0.75, 0.625, 0.75]),
                ([0.375, 0.0, 0.375], [0.625, 0.25, 0.625]),
            ];
        }
        if id == HAND_CRANK {
            return vec![
                ([0.375, 0.375, 0.375], [0.625, 0.625, 0.625]),
                ([0.4375, 0.625, 0.4375], [0.5625, 1.0, 0.5625]),
            ];
        }
        return full; // motor e máquinas cinéticas: cubo cheio
    }
    if cable_tier(id).is_some() {
        // Cabo fino no centro da célula (os braços até o vizinho são
        // visual futuro; a conexão lógica é por adjacência).
        return vec![([0.375, 0.375, 0.375], [0.625, 0.625, 0.625])];
    }
    if conduit_tier(id).is_some() {
        // Conduíte mais grosso que o cabo: carrega item+fluido+energia.
        return vec![([0.25, 0.25, 0.25], [0.75, 0.75, 0.75])];
    }
    if id == OAK_FENCE {
        // Só o poste: os braços dependem dos vizinhos e vêm de
        // `connector_boxes` no meshing/colisão.
        return vec![([0.375, 0.0, 0.375], [0.625, 1.0, 0.625])];
    }
    if id == COBBLESTONE_WALL {
        return vec![([0.25, 0.0, 0.25], [0.75, 1.0, 0.75])];
    }
    if let Some((open, facing)) = gate_info(id) {
        // Poste nas duas pontas, tanto fechado quanto aberto. A travessa
        // fecha perpendicular à passagem. No fallback aberto as folhas
        // giram junto aos postes e continuam sem colisão.
        let panel_x = gate_axis_is_x(facing);
        let box_at = |s0: f32, s1: f32, t0: f32, t1: f32, y0: f32, y1: f32| {
            if panel_x { ([s0,y0,t0], [s1,y1,t1]) }
            else { ([t0,y0,s0], [t1,y1,s1]) }
        };
        let mut boxes = vec![
            box_at(0.,0.125,0.40625,0.59375,0.,1.),
            box_at(0.875,1.,0.40625,0.59375,0.,1.),
        ];
        for (lo,hi) in [(0.3125,0.5),(0.6875,0.875)] {
            if open {
                let (start,end) = if matches!(facing, 0 | 3) { (0.,0.5) } else { (0.5,1.) };
                boxes.push(box_at(0.0625,0.1875,start,end,lo,hi));
                boxes.push(box_at(0.8125,0.9375,start,end,lo,hi));
            } else {
                boxes.push(box_at(0.125,0.875,0.40625,0.59375,lo,hi));
            }
        }
        return boxes;
    }
    if let Some(bounds) = trapdoor_bounds(id) {
        return vec![bounds];
    }
    if id == LANTERN {
        return vec![([0.3125, 0.0, 0.3125], [0.6875, 0.625, 0.6875])];
    }
    if id == LANTERN_HANGING {
        return vec![([0.3125, 0.375, 0.3125], [0.6875, 1.0, 0.6875])];
    }
    if let Some(facing) = ladder_facing(id) {
        return vec![ladder_bounds(facing)]; // seleção; não sólida
    }
    if crate::campfire::is_campfire(id) {
        return vec![([0.,0.,0.],[1.,crate::campfire::CONTACT_TOP,1.])];
    }
    if is_rail(id) {
        // Lâmina no chão; sem colisão (solid=false no registro).
        return vec![([0.0, 0.0, 0.0], [1.0, 0.0625, 1.0])];
    }
    full
}

/// Direções dos 6 vizinhos, na ordem usada por `conductor_boxes`:
/// +X, -X, +Y, -Y, +Z, -Z.
pub const NEIGHBOR_DIRS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// O vizinho conta como conectado para o braço visual deste condutor?
/// Cabo liga em cabo/conduíte/máquina; conduíte também liga em baú e
/// fornalha (canais de item/fluido). É só visual: a conexão lógica da
/// rede continua sendo por adjacência em `tech.rs`.
pub fn conductor_connects(id: BlockId, neighbor: BlockId) -> bool {
    if cable_tier(id).is_some() {
        cable_tier(neighbor).is_some()
            || conduit_tier(neighbor).is_some()
            || is_machine(neighbor)
            || is_digital_device(neighbor)
    } else if conduit_tier(id).is_some() {
        conduit_tier(neighbor).is_some()
            || cable_tier(neighbor).is_some()
            || is_machine(neighbor)
            || is_digital_device(neighbor)
            || is_chest(neighbor)
            || neighbor == FURNACE
    } else {
        false
    }
}

/// Caixas visuais de cabo/conduíte: núcleo central (o mesmo de
/// `shape_boxes`, que continua valendo para colisão/raycast) mais um
/// braço até a borda da célula para cada vizinho conectado, na ordem
/// de `NEIGHBOR_DIRS`. Braço é só desenho: não muda colisão, raycast
/// nem a lógica da rede.
pub fn conductor_boxes(
    id: BlockId,
    neighbors: [BlockId; 6],
) -> Vec<([f32; 3], [f32; 3])> {
    let (lo, hi) = if conduit_tier(id).is_some() {
        (0.25, 0.75)
    } else {
        (0.375, 0.625)
    };
    let mut boxes = vec![([lo, lo, lo], [hi, hi, hi])];
    for (dir, neighbor) in NEIGHBOR_DIRS.iter().zip(neighbors.iter()) {
        if !conductor_connects(id, *neighbor) {
            continue;
        }
        let (mut min, mut max) = ([lo, lo, lo], [hi, hi, hi]);
        for axis in 0..3 {
            if dir[axis] > 0 {
                max[axis] = 1.0;
            } else if dir[axis] < 0 {
                min[axis] = 0.0;
            }
        }
        boxes.push((min, max));
    }
    boxes
}

/// O bloco ocupa o cubo inteiro? (meshing greedy e oclusão só para esses)
///
/// Tabela direta, sem alocar: o meshing pergunta isto por célula
/// (antes chamava `shape_boxes`, alocando um Vec por célula do
/// chunk — custo real no caminho quente). A equivalência com
/// `shape_boxes` para todos os IDs é travada por teste
/// (`tests/modelos_bloco.rs`); bloco novo não-cubo entra aqui e lá.
pub fn is_full_cube(id: BlockId) -> bool {
    const COMMON: usize = 1024;
    static TABLE: [bool; COMMON] = {
        let mut table = [false; COMMON];
        let mut id = 0;
        while id < COMMON {
            table[id] = is_full_cube_reference(BlockId(id as u16));
            id += 1;
        }
        table
    };
    TABLE.get(id.0 as usize).copied().unwrap_or_else(|| is_full_cube_reference(id))
}

const fn is_full_cube_reference(id: BlockId) -> bool {
    #[cfg(feature="qa-camaras")]
    if crate::camara_desafio::folha(id).is_some() { return false; }
    !matches!(
        id.0,
        21          // tocha
        | 26        // terra arada (15/16)
        | 27..=32   // trigo, muda, baú
        | 34..=59   // cama, porta, laje de madeira (baixo/cima)
        | 61..=62   // laje de pedra (baixo/cima)
        | 64..=93   // escadas, fio, tocha de redstone, alavanca, botão
        | 104..=107 // cabeça do pistão
        | 109..=112 // mesa de encantamento, bigorna
        | 114       // cana-de-açúcar
        | 116..=127 // fluidos correndo/caindo (fonte é cubo)
        | 135       // fungo infernal
        | 137..=138 // portal
        | 144..=149 // cabo/conduíte
        | 155..=163 // eixo/engrenagens cinéticas
        | 167..=169 // roda d'água, manivela
        | 175..=184 // correia, funil, estações de vila, caminho
        | 187..=192 // moldura/portal final, cristal, coro
        | 194       // ovo do dragão
        | 197       // camada de neve
        | 199..=200 // cacto, arbusto seco
        | 209..=211 // placa de pressão, caldeirão
        | 285..=286 // caldeirão parcial
        | 287..=292 // trilhos especiais
        | 293..=296 // beterraba
        | 297..=300 // escada de mão
        | 301..=302 // fogueira
        | 305..=316 // estados de baú
        | 317..=320 // caule de abóbora
        | 491..=492 // placa de pedra funcional
        | 493..=508 // porta de madeira energizada
        | 515..=516 // lajes purpur
        | 518..=563 // escadas purpur e varas do End
        | 566..=569 // orientações do baú do Ender
        | 570..=577 // cabeça no piso ou na parede
        | 578..=597 // placas finas não colidíveis
        | 613       // dente-de-leão, planta cruzada
        | 646..=648 // correntes de ferro, três eixos
        | 684..=719 // placas suspensas secas
        | 756..=764 // vasos de flor secos
        | 821..=832 // cacau: três idades e quatro faces
        | 883..=886 // arbusto de bagas, quatro idades
        | 887..=940 // trepadeira de bagas luminosas, ponta/corpo
        | 330..=361 // repetidor
        | 362..=489 // comparador
        | 214..=227 // grama alta, flor, culturas
        | 229       // crânio de wither
        | 243..=278 // cerca, muro, portão, alçapão, lanterna, trilho, bolo
        | 279..=284 // batata, por estágio, e cogumelos pequenos
    )
}

/// Estágio do trigo (0..3) se o bloco for trigo.
pub fn wheat_stage(id: BlockId) -> Option<u8> {
    match id {
        WHEAT_0 => Some(0),
        WHEAT_1 => Some(1),
        WHEAT_2 => Some(2),
        WHEAT_3 => Some(3),
        _ => None,
    }
}
pub fn wheat_block(stage: u8) -> BlockId {
    BlockId(WHEAT_0.0 + stage.min(3) as u16)
}

impl Default for BlockRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Atalho para montar a tabela sem repetir os padrões (sem emissão,
/// atenuação 1) em cada linha.
struct Def {
    name: &'static str,
    solid: bool,
    opaque: bool,
    breakable: bool,
    colors: [[f32; 3]; 3],
    alpha: f32,
    emission: u8,
    light_attenuation: u8,
    tiles: [u16; 3],
    hardness: f32,
    preferred_tool: Option<ToolKind>,
    min_tool_tier: u8,
    drop: Option<(crate::item::ItemId, u8, u8)>,
    xp_drop: (u8, u8),
}

impl Def {
    fn solid(name: &'static str, color: [f32; 3], tile: u16) -> Self {
        Self {
            name,
            solid: true,
            opaque: true,
            breakable: true,
            colors: [color; 3],
            alpha: 1.0,
            emission: 0,
            light_attenuation: 1,
            tiles: [tile; 3],
            hardness: 1.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: None,
            xp_drop: (0, 0),
        }
    }

    fn hardness(mut self, hardness: f32) -> Self {
        self.hardness = hardness;
        self
    }
    /// Ferramenta certa + tier mínimo para dropar.
    fn tool(mut self, kind: ToolKind, min_tier: u8) -> Self {
        self.preferred_tool = Some(kind);
        self.min_tool_tier = min_tier;
        self
    }
    fn drop(mut self, item: crate::item::ItemId, min: u8, max: u8) -> Self {
        self.drop = Some((item, min, max));
        self
    }
    fn xp(mut self, min: u8, max: u8) -> Self {
        self.xp_drop = (min, max);
        self
    }
    /// Dropa ele mesmo (1 item de bloco).
    fn drop_self(self, id: BlockId) -> Self {
        self.drop(crate::item::ItemId(id.0), 1, 1)
    }
}

impl BlockRegistry {
    pub fn new() -> Self {
        use crate::texture as tex;
        let mut r = Self { defs: Vec::new() };
        let convert = |d: Def| BlockDef {
                name: d.name,
                solid: d.solid,
                opaque: d.opaque,
                breakable: d.breakable,
                colors: d.colors,
                alpha: d.alpha,
                emission: d.emission,
                light_attenuation: d.light_attenuation,
                tiles: d.tiles,
                hardness: d.hardness,
                preferred_tool: d.preferred_tool,
                min_tool_tier: d.min_tool_tier,
                drop: d.drop,
                xp_drop: d.xp_drop,
        };
        let mut add = |d: Def| r.defs.push(convert(d));

        // Dureza/ferramenta/drop seguem o modelo clássico do gênero:
        // pedra e minérios pedem picareta (tier mínimo por minério),
        // madeira pede machado, terra/areia/cascalho pedem pá.
        use crate::item as it;
        let base = |name: &'static str, color: [f32; 3], tile: u16| Def::solid(name, color, tile);
        add(Def {
            name: "ar",
            solid: false,
            opaque: false,
            breakable: false,
            colors: [[0.0; 3]; 3],
            alpha: 0.0,
            emission: 0,
            light_attenuation: 1,
            tiles: [tex::TILE_STONE; 3],
            hardness: -1.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: None,
            xp_drop: (0, 0),
        });
        add(Def {
            colors: [[0.36, 0.72, 0.25], [0.55, 0.38, 0.22], [0.55, 0.38, 0.22]],
            tiles: [tex::TILE_GRASS_TOP, tex::TILE_GRASS_SIDE, tex::TILE_DIRT],
            ..base("grama", [0.36, 0.72, 0.25], tex::TILE_GRASS_TOP)
        }
        .hardness(0.6)
        .tool(ToolKind::Shovel, 0)
        .drop(it::ITEM_DIRT, 1, 1));
        add(base("terra", [0.55, 0.38, 0.22], tex::TILE_DIRT)
            .hardness(0.5)
            .tool(ToolKind::Shovel, 0)
            .drop_self(DIRT));
        add(base("pedra", [0.52, 0.52, 0.55], tex::TILE_STONE)
            .hardness(1.5)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_COBBLESTONE, 1, 1));
        add(base("areia", [0.86, 0.80, 0.55], tex::TILE_SAND)
            .hardness(0.5)
            .tool(ToolKind::Shovel, 0)
            .drop_self(SAND));
        add(Def {
            colors: [[0.62, 0.50, 0.30], [0.42, 0.32, 0.18], [0.62, 0.50, 0.30]],
            tiles: [tex::TILE_LOG_TOP, tex::TILE_LOG_SIDE, tex::TILE_LOG_TOP],
            ..base("tronco", [0.42, 0.32, 0.18], tex::TILE_LOG_SIDE)
        }
        .hardness(2.0)
        .tool(ToolKind::Axe, 0)
        .drop_self(LOG));
        add(Def {
            opaque: false,
            light_attenuation: 2,
            ..base("folhas", [0.20, 0.50, 0.16], tex::TILE_LEAVES)
        }
        .hardness(0.2));
        add(base("tabuas", [0.72, 0.58, 0.34], tex::TILE_PLANKS)
            .hardness(2.0)
            .tool(ToolKind::Axe, 0)
            .drop_self(PLANKS));
        add(Def {
            opaque: false,
            // Alpha de vértice quase 1: quem manda na translucidez é o
            // alpha da TEXTURA (moldura opaca, centro ~0,05). Com 0,35
            // multiplicando tudo, até a moldura virava fantasma e a
            // janela parecia uma faixa cinza flutuando (foto 2026-12-12).
            // 0,99 (não 1) mantém o vidro no passe translúcido e fora
            // do discard de cutout do shader (que exige alpha == 1).
            alpha: 0.99,
            ..base("vidro", [0.80, 0.92, 0.95], tex::TILE_GLASS)
        }
        .hardness(0.3));
        add(Def {
            breakable: false,
            ..base("bedrock", [0.16, 0.16, 0.18], tex::TILE_BEDROCK)
        }
        .hardness(-1.0));
        add(Def {
            name: "agua",
            solid: false,
            opaque: false,
            breakable: false,
            colors: [[0.15, 0.35, 0.85]; 3],
            // 0.80 (era 0.65): lagoa rasa sobre areia clara lavava
            // para cinza-azulado palido na foto real de 2026-12-12.
            alpha: 0.80,
            emission: 0,
            light_attenuation: 2,
            tiles: [tex::TILE_WATER; 3],
            hardness: -1.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: None,
            xp_drop: (0, 0),
        });
        add(base("pedregulho", [0.45, 0.45, 0.47], tex::TILE_COBBLESTONE)
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop_self(COBBLESTONE));
        add(base("ardosia profunda", [0.30, 0.30, 0.34], tex::TILE_DEEPSLATE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop_self(DEEPSLATE));
        add(base("cascalho", [0.52, 0.48, 0.46], tex::TILE_GRAVEL)
            .hardness(0.6)
            .tool(ToolKind::Shovel, 0)
            .drop_self(GRAVEL));
        add(base("minerio de carvao", [0.35, 0.35, 0.37], tex::TILE_COAL_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_COAL, 1, 1)
            .xp(0, 2));
        add(base("minerio de cobre", [0.55, 0.42, 0.35], tex::TILE_COPPER_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 2)
            .drop(it::ITEM_RAW_COPPER, 2, 5));
        add(base("minerio de ferro", [0.58, 0.50, 0.44], tex::TILE_IRON_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 2)
            .drop(it::ITEM_RAW_IRON, 1, 1));
        add(base("minerio de ouro", [0.62, 0.55, 0.30], tex::TILE_GOLD_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 3)
            .drop(it::ITEM_RAW_GOLD, 1, 1));
        add(base("minerio de lapis", [0.35, 0.40, 0.62], tex::TILE_LAPIS_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 2)
            .drop(it::ITEM_LAPIS, 4, 8)
            .xp(2, 5));
        add(base("minerio de redstone", [0.55, 0.30, 0.28], tex::TILE_REDSTONE_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 3)
            .drop(it::ITEM_REDSTONE, 4, 5)
            .xp(1, 5));
        add(base("minerio de diamante", [0.45, 0.65, 0.66], tex::TILE_DIAMOND_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 3)
            .drop(it::ITEM_DIAMOND, 1, 1)
            .xp(3, 7));
        add(Def {
            name: "tocha",
            solid: false,
            opaque: false,
            breakable: true,
            colors: [[0.95, 0.75, 0.35]; 3],
            alpha: 1.0,
            emission: 14,
            light_attenuation: 1,
            tiles: [tex::TILE_TORCH; 3],
            hardness: 0.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: Some((it::ITEM_TORCH, 1, 1)),
            xp_drop: (0, 0),
        });
        add(Def {
            name: "lava",
            solid: false,
            opaque: false,
            breakable: false,
            colors: [[0.95, 0.42, 0.10]; 3],
            alpha: 0.85,
            emission: 15,
            light_attenuation: 1,
            tiles: [tex::TILE_LAVA; 3],
            hardness: -1.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: None,
            xp_drop: (0, 0),
        });
        add(Def {
            tiles: [tex::TILE_CRAFTING_TABLE_TOP, tex::TILE_CRAFTING_TABLE, tex::TILE_PLANKS],
            ..base("bancada de trabalho", [0.65, 0.50, 0.30], tex::TILE_CRAFTING_TABLE)
        }
        .hardness(2.5)
        .tool(ToolKind::Axe, 0)
        .drop_self(CRAFTING_TABLE));
        add(Def {
            tiles: [tex::TILE_FURNACE_TOP, tex::TILE_FURNACE_SIDE, tex::TILE_FURNACE_TOP],
            ..base("fornalha", [0.42, 0.42, 0.45], tex::TILE_FURNACE)
        }
        .hardness(3.5)
        .tool(ToolKind::Pickaxe, 1)
        .drop_self(FURNACE));
        add(base("pedra lisa", [0.58, 0.58, 0.61], tex::TILE_SMOOTH_STONE)
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop_self(SMOOTH_STONE));
        add(Def {
            tiles: [tex::TILE_FARMLAND_TOP, tex::TILE_FARMLAND_SIDE, tex::TILE_DIRT],
            ..base("terra arada", [0.47, 0.32, 0.18], tex::TILE_FARMLAND_TOP)
        }
        .hardness(0.6)
        .tool(ToolKind::Shovel, 0)
        .drop(it::ITEM_DIRT, 1, 1));
        // Trigo em 4 estágios: não sólido, quebra instantâneo, drop é
        // tratado à parte (maduro dá trigo+sementes; verde, só sementes).
        for stage in 0..4u16 {
            add(Def {
                name: "trigo",
                solid: false,
                opaque: false,
                breakable: true,
                colors: [[0.55, 0.68, 0.28]; 3],
                alpha: 1.0, // cutout: passe opaco, recorte pelo alpha da textura
                emission: 0,
                light_attenuation: 1,
                tiles: [tex::TILE_WHEAT_0 + stage; 3],
                hardness: 0.0,
                preferred_tool: None,
                min_tool_tier: 0,
                drop: None,
                xp_drop: (0, 0),
            });
        }
        add(Def {
            name: "muda",
            solid: false,
            opaque: false,
            breakable: true,
            colors: [[0.30, 0.60, 0.24]; 3],
            alpha: 1.0, // cutout: passe opaco, recorte pelo alpha da textura
            emission: 0,
            light_attenuation: 1,
            tiles: [tex::TILE_SAPLING; 3],
            hardness: 0.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: Some((it::ITEM_SAPLING, 1, 1)),
            xp_drop: (0, 0),
        });
        // ---- construção/armazenamento/redstone (IDs 32..108) ----
        // Formas não cúbicas são não-opacas (luz passa, face do vizinho
        // não some) e o meshing desenha as caixas de `shape_boxes`.
        let custom = |name: &'static str, color: [f32; 3], tile: u16, solid: bool| Def {
            name,
            solid,
            opaque: false,
            breakable: true,
            colors: [color; 3],
            alpha: 1.0,
            emission: 0,
            light_attenuation: 1,
            tiles: [tile; 3],
            hardness: 1.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: None,
            xp_drop: (0, 0),
        };
        add(Def {
            tiles: [tex::TILE_CHEST_TOP, tex::TILE_CHEST_SIDE, tex::TILE_CHEST_TOP],
            ..custom("bau", [0.62, 0.44, 0.24], tex::TILE_CHEST_SIDE, true)
        }
        .hardness(2.5)
        .tool(ToolKind::Axe, 0)
        .drop_self(CHEST));
        add(base("la", [0.92, 0.92, 0.90], tex::TILE_WOOL)
            .hardness(0.8)
            .drop_self(WOOL));
        // Cama: 8 variantes (pé/cabeça × direção), dropa o item cama.
        for _ in 0..8 {
            add(Def {
                tiles: [tex::TILE_BED_TOP, tex::TILE_BED_SIDE, tex::TILE_PLANKS],
                ..custom("cama", [0.78, 0.20, 0.20], tex::TILE_BED_SIDE, true)
            }
            .hardness(0.2)
            .drop(it::ITEM_BED, 1, 1));
        }
        // Porta: 16 variantes (baixo/cima × fechada/aberta × direção).
        for i in 0..16 {
            let tile = if (i / 4) % 2 == 1 { tex::TILE_DOOR_UPPER } else { tex::TILE_DOOR_LOWER };
            add(custom("porta de madeira", [0.72, 0.58, 0.34], tile, true)
                .hardness(3.0)
                .tool(ToolKind::Axe, 0)
                .drop(it::ITEM_WOODEN_DOOR, 1, 1));
        }
        // Lajes: madeira e pedra (baixo/cima/dupla; dupla é cubo cheio).
        for (stone, tile, color) in [
            (false, tex::TILE_PLANKS, [0.72, 0.58, 0.34]),
            (true, tex::TILE_SMOOTH_STONE, [0.58, 0.58, 0.61]),
        ] {
            for position in 0..3u8 {
                let item = if stone { it::ITEM_STONE_SLAB } else { it::ITEM_WOOD_SLAB };
                let count = if position == 2 { 2 } else { 1 };
                let mut def = if position == 2 {
                    base(if stone { "laje dupla de pedra" } else { "laje dupla de madeira" }, color, tile)
                } else {
                    custom(if stone { "laje de pedra" } else { "laje de madeira" }, color, tile, true)
                };
                if stone && position != 2 {
                    def.tiles[1] = tex::TILE_SMOOTH_STONE_SLAB_SIDE;
                }
                def = def.hardness(2.0).drop(item, count, count);
                def = if stone {
                    def.tool(ToolKind::Pickaxe, 1)
                } else {
                    def.tool(ToolKind::Axe, 0)
                };
                add(def);
            }
        }
        // Escadas: madeira e pedra × 4 direções.
        for (stone, tile, color) in [
            (false, tex::TILE_PLANKS, [0.72, 0.58, 0.34]),
            (true, tex::TILE_COBBLESTONE, [0.45, 0.45, 0.47]),
        ] {
            for _ in 0..4 {
                let item = if stone { it::ITEM_STONE_STAIRS } else { it::ITEM_WOOD_STAIRS };
                let mut def = custom(
                    if stone { "escada de pedra" } else { "escada de madeira" },
                    color,
                    tile,
                    true,
                )
                .hardness(2.0)
                .drop(item, 1, 1);
                def = if stone {
                    def.tool(ToolKind::Pickaxe, 1)
                } else {
                    def.tool(ToolKind::Axe, 0)
                };
                add(def);
            }
        }
        // Pó de redstone: 16 potências, sem colisão, dropa o pó.
        for _ in 0..16 {
            add(custom("po de redstone", [0.85, 0.14, 0.10], tex::TILE_REDSTONE_WIRE, false)
                .hardness(0.0)
                .drop(it::ITEM_REDSTONE, 1, 1));
        }
        add(Def {
            emission: 7,
            ..custom("tocha de redstone", [0.92, 0.16, 0.12], tex::TILE_REDSTONE_TORCH, false)
        }
        .hardness(0.0)
        .drop(it::ITEM_REDSTONE_TORCH, 1, 1));
        add(custom("tocha de redstone", [0.45, 0.12, 0.10], tex::TILE_REDSTONE_TORCH, false)
            .hardness(0.0)
            .drop(it::ITEM_REDSTONE_TORCH, 1, 1));
        for _ in 0..2 {
            add(custom("alavanca", [0.60, 0.48, 0.32], tex::TILE_LEVER, false)
                .hardness(0.5)
                .drop(it::ITEM_LEVER, 1, 1));
        }
        for _ in 0..2 {
            add(custom("botao de pedra", [0.55, 0.55, 0.58], tex::TILE_BUTTON, false)
                .hardness(0.5)
                .tool(ToolKind::Pickaxe, 0)
                .drop(it::ITEM_STONE_BUTTON, 1, 1));
        }
        add(base("lampada de redstone", [0.62, 0.50, 0.36], tex::TILE_LAMP_OFF)
            .hardness(0.3)
            .drop(it::ITEM_REDSTONE_LAMP, 1, 1));
        add(Def {
            emission: 15,
            ..base("lampada de redstone", [0.98, 0.80, 0.42], tex::TILE_LAMP_ON)
        }
        .hardness(0.3)
        .drop(it::ITEM_REDSTONE_LAMP, 1, 1));
        // Pistão recolhido/estendido (cubo) e cabeça (forma própria).
        for _ in 0..8 {
            add(Def {
                tiles: [tex::TILE_PISTON_SIDE, tex::TILE_PISTON_SIDE, tex::TILE_PISTON_SIDE],
                ..base("pistao", [0.60, 0.55, 0.45], tex::TILE_PISTON_SIDE)
            }
            .hardness(1.5)
            .tool(ToolKind::Pickaxe, 0)
            .drop(it::ITEM_PISTON, 1, 1));
        }
        for _ in 0..4 {
            add(custom("cabeca do pistao", [0.72, 0.58, 0.34], tex::TILE_PISTON_HEAD, true)
                .hardness(1.5)
                .tool(ToolKind::Pickaxe, 0));
        }
        // ---- encantamento/preparo (IDs 108..128) ----
        add(Def {
            tiles: [tex::TILE_PLANKS, tex::TILE_BOOKSHELF, tex::TILE_PLANKS],
            ..base("estante de livros", [0.62, 0.44, 0.24], tex::TILE_BOOKSHELF)
        }
        .hardness(1.5)
        .tool(ToolKind::Axe, 0)
        .drop(it::ITEM_BOOKSHELF, 1, 1));
        add(Def {
            tiles: [tex::TILE_ENCHANTING_TABLE_TOP, tex::TILE_ENCHANTING_TABLE, tex::TILE_OBSIDIAN],
            ..custom("mesa de encantamento", [0.30, 0.16, 0.42], tex::TILE_ENCHANTING_TABLE, true)
        }
        .hardness(5.0)
        .tool(ToolKind::Pickaxe, 1)
        .drop(it::ITEM_ENCHANTING_TABLE, 1, 1));
        for damage in 0..3 {
            let _ = damage;
            add(Def {
                tiles: [tex::TILE_ANVIL_TOP, tex::TILE_ANVIL, tex::TILE_ANVIL],
                ..custom("bigorna", [0.32, 0.32, 0.36], tex::TILE_ANVIL, true)
            }
            .hardness(5.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_ANVIL, 1, 1));
        }
        add(base("obsidiana", [0.16, 0.10, 0.28], tex::TILE_OBSIDIAN)
            .hardness(50.0)
            .tool(ToolKind::Pickaxe, 4)
            .drop(it::ITEM_OBSIDIAN, 1, 1));
        add(Def {
            name: "cana-de-acucar",
            solid: false,
            opaque: false,
            breakable: true,
            colors: [[0.55, 0.78, 0.32]; 3],
            alpha: 1.0, // cutout: passe opaco, recorte pelo alpha da textura
            emission: 0,
            light_attenuation: 1,
            tiles: [tex::TILE_SUGAR_CANE; 3],
            hardness: 0.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: Some((it::ITEM_SUGAR_CANE, 1, 1)),
            xp_drop: (0, 0),
        });
        add(base("bloco de ferro", [0.86, 0.87, 0.90], tex::TILE_IRON_BLOCK)
            .hardness(5.0)
            .tool(ToolKind::Pickaxe, 2)
            .drop(it::ITEM_IRON_BLOCK, 1, 1));
        // Fluidos correndo: mesmo visual da fonte, altura menor (forma).
        for _ in 0..8 {
            add(Def {
                name: "agua",
                solid: false,
                opaque: false,
                breakable: false,
                colors: [[0.15, 0.35, 0.85]; 3],
                // 0.80 (era 0.65): lagoa rasa sobre areia clara lavava
                // para cinza-azulado palido na foto real de 2026-12-12.
                alpha: 0.80,
                emission: 0,
                light_attenuation: 2,
                tiles: [tex::TILE_WATER; 3],
                hardness: -1.0,
                preferred_tool: None,
                min_tool_tier: 0,
                drop: None,
                xp_drop: (0, 0),
            });
        }
        for _ in 0..4 {
            add(Def {
                name: "lava",
                solid: false,
                opaque: false,
                breakable: false,
                colors: [[0.95, 0.42, 0.10]; 3],
                alpha: 0.85,
                emission: 15,
                light_attenuation: 1,
                tiles: [tex::TILE_LAVA; 3],
                hardness: -1.0,
                preferred_tool: None,
                min_tool_tier: 0,
                drop: None,
                xp_drop: (0, 0),
            });
        }
        // ---- dimensão infernal (IDs 128..139) ----
        add(base("rocha infernal", [0.42, 0.14, 0.11], tex::TILE_NETHERRACK)
            .hardness(0.4)
            .tool(ToolKind::Pickaxe, 1)
            .drop_self(NETHERRACK));
        add(base("minerio de quartzo", [0.62, 0.34, 0.28], tex::TILE_QUARTZ_ORE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_QUARTZ, 1, 1)
            .xp(2, 5));
        add(Def {
            emission: 15,
            ..base("pedra luminosa", [0.98, 0.72, 0.30], tex::TILE_GLOWSTONE)
        }
        .hardness(0.3)
        .drop(it::ITEM_GLOWSTONE_DUST, 2, 4));
        add(base("areia de almas", [0.42, 0.34, 0.27], tex::TILE_SOUL_SAND)
            .hardness(0.5)
            .tool(ToolKind::Shovel, 0)
            .drop_self(SOUL_SAND));
        add(Def {
            emission: 3,
            ..base("magma", [0.55, 0.24, 0.12], tex::TILE_MAGMA)
        }
        .hardness(0.5)
        .tool(ToolKind::Pickaxe, 1)
        .drop_self(MAGMA));
        add(Def {
            colors: [[0.58, 0.24, 0.26], [0.48, 0.16, 0.20], [0.58, 0.24, 0.26]],
            tiles: [tex::TILE_CRIMSON_STEM_TOP, tex::TILE_CRIMSON_STEM, tex::TILE_CRIMSON_STEM_TOP],
            ..base("tronco carmesim", [0.48, 0.16, 0.20], tex::TILE_CRIMSON_STEM)
        }
        .hardness(2.0)
        .tool(ToolKind::Axe, 0)
        .drop_self(CRIMSON_STEM));
        add(Def {
            opaque: false,
            light_attenuation: 2,
            ..base("folhas carmesim", [0.55, 0.14, 0.18], tex::TILE_CRIMSON_LEAVES)
        }
        .hardness(0.2));
        add(Def {
            name: "fungo infernal",
            solid: false,
            opaque: false,
            breakable: true,
            colors: [[0.72, 0.20, 0.22]; 3],
            alpha: 1.0, // cutout: passe opaco, recorte pelo alpha da textura
            emission: 1,
            light_attenuation: 1,
            tiles: [tex::TILE_INFERNAL_FUNGUS; 3],
            hardness: 0.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: Some((it::ITEM_INFERNAL_FUNGUS, 1, 1)),
            xp_drop: (0, 0),
        });
        add(base("bloco de quartzo", [0.94, 0.90, 0.84], tex::TILE_QUARTZ_BLOCK)
            .hardness(0.8)
            .tool(ToolKind::Pickaxe, 1)
            .drop_self(QUARTZ_BLOCK));
        // Interior do portal (dois eixos): translúcido, emite luz 11,
        // sem colisão e inquebrável direto — apaga quebrando a moldura.
        for _ in 0..2 {
            add(Def {
                name: "portal",
                solid: false,
                opaque: false,
                breakable: false,
                colors: [[0.55, 0.25, 0.95]; 3],
                alpha: 0.65,
                emission: 11,
                light_attenuation: 1,
                tiles: [tex::TILE_PORTAL; 3],
                hardness: -1.0,
                preferred_tool: None,
                min_tool_tier: 0,
                drop: None,
                xp_drop: (0, 0),
            });
        }

        // ---- tech unificada (IDs 139..150) ----
        // Máquinas são cubo cheio; cabo/conduíte têm forma fina central
        // (não-opacos, luz passa). Drop é o item próprio de cada um
        // (IDs de item em faixa separada, ver item.rs).
        for (name, color, tile, drop) in [
            ("gerador a carvao", [0.62, 0.48, 0.34], tex::TILE_GENERATOR, it::ITEM_GENERATOR),
            ("bateria", [0.40, 0.62, 0.42], tex::TILE_BATTERY, it::ITEM_BATTERY),
            ("triturador eletrico", [0.42, 0.52, 0.68], tex::TILE_CRUSHER, it::ITEM_CRUSHER),
            ("fornalha eletrica", [0.66, 0.40, 0.36], tex::TILE_ELECTRIC_FURNACE, it::ITEM_ELECTRIC_FURNACE),
            ("compressor", [0.56, 0.46, 0.68], tex::TILE_COMPRESSOR, it::ITEM_COMPRESSOR),
        ] {
            add(base(name, color, tile)
                .hardness(3.5)
                .tool(ToolKind::Pickaxe, 1)
                .drop(drop, 1, 1));
        }
        for (name, drop) in [
            ("cabo de baixa voltagem", it::ITEM_CABLE_LV),
            ("cabo de media voltagem", it::ITEM_CABLE_MV),
            ("cabo de alta voltagem", it::ITEM_CABLE_HV),
        ] {
            add(custom(name, [0.20, 0.20, 0.24], tex::TILE_CABLE, true)
                .hardness(0.8)
                .tool(ToolKind::Pickaxe, 0)
                .drop(drop, 1, 1));
        }
        for (name, drop) in [
            ("conduite basico", it::ITEM_CONDUIT_BASIC),
            ("conduite avancado", it::ITEM_CONDUIT_ADVANCED),
            ("conduite elite", it::ITEM_CONDUIT_ELITE),
        ] {
            add(custom(name, [0.58, 0.62, 0.70], tex::TILE_CONDUIT, true)
                .hardness(1.2)
                .tool(ToolKind::Pickaxe, 0)
                .drop(drop, 1, 1));
        }

        for (name, color, tile, drop) in [
            ("controlador de armazenamento", [0.20, 0.55, 0.65], tex::TILE_STORAGE_CONTROLLER, it::ITEM_STORAGE_CONTROLLER),
            ("drive de celulas", [0.25, 0.35, 0.68], tex::TILE_STORAGE_DRIVE, it::ITEM_STORAGE_DRIVE),
            ("terminal de armazenamento", [0.25, 0.62, 0.42], tex::TILE_STORAGE_TERMINAL, it::ITEM_STORAGE_TERMINAL),
            ("interface de armazenamento", [0.68, 0.55, 0.25], tex::TILE_STORAGE_INTERFACE, it::ITEM_STORAGE_INTERFACE),
            ("cpu de crafting", [0.55, 0.30, 0.68], tex::TILE_CRAFTING_CPU, it::ITEM_CRAFTING_CPU),
        ] {
            add(base(name, color, tile)
                .hardness(3.5)
                .tool(ToolKind::Pickaxe, 1)
                .drop(drop, 1, 1));
        }
        // ---- cinética própria (IDs 155..180) ----
        // Eixo/engrenagem/roda/correia/funil não são opacos (luz passa
        // ao redor da forma fina); motor/máquinas são cubo cheio.
        for (name, color, tile, drop) in [
            ("eixo", [0.72, 0.55, 0.32], tex::TILE_SHAFT, it::ITEM_SHAFT),
            ("eixo", [0.72, 0.55, 0.32], tex::TILE_SHAFT, it::ITEM_SHAFT),
            ("eixo", [0.72, 0.55, 0.32], tex::TILE_SHAFT, it::ITEM_SHAFT),
            ("engrenagem", [0.78, 0.60, 0.34], tex::TILE_GEAR, it::ITEM_GEAR),
            ("engrenagem", [0.78, 0.60, 0.34], tex::TILE_GEAR, it::ITEM_GEAR),
            ("engrenagem", [0.78, 0.60, 0.34], tex::TILE_GEAR, it::ITEM_GEAR),
            ("engrenagem grande", [0.70, 0.52, 0.28], tex::TILE_LARGE_GEAR, it::ITEM_LARGE_GEAR),
            ("engrenagem grande", [0.70, 0.52, 0.28], tex::TILE_LARGE_GEAR, it::ITEM_LARGE_GEAR),
            ("engrenagem grande", [0.70, 0.52, 0.28], tex::TILE_LARGE_GEAR, it::ITEM_LARGE_GEAR),
        ] {
            add(custom(name, color, tile, true)
                .hardness(1.2)
                .tool(ToolKind::Axe, 0)
                .drop(drop, 1, 1));
        }
        for _ in 0..3 {
            add(base("caixa de transmissao", [0.62, 0.47, 0.30], tex::TILE_GEARBOX)
                .hardness(2.0)
                .tool(ToolKind::Axe, 0)
                .drop(it::ITEM_GEARBOX, 1, 1));
        }
        for _ in 0..2 {
            add(custom("roda dagua", [0.55, 0.38, 0.20], tex::TILE_WATERWHEEL, true)
                .hardness(1.5)
                .tool(ToolKind::Axe, 0)
                .drop(it::ITEM_WATERWHEEL, 1, 1));
        }
        add(custom("manivela", [0.72, 0.55, 0.32], tex::TILE_HAND_CRANK, true)
            .hardness(1.0)
            .tool(ToolKind::Axe, 0)
            .drop(it::ITEM_HAND_CRANK, 1, 1));
        for (name, color, tile, drop) in [
            ("motor eletrico", [0.35, 0.45, 0.62], tex::TILE_ELECTRIC_MOTOR, it::ITEM_ELECTRIC_MOTOR),
            ("moedor cinetico", [0.55, 0.55, 0.58], tex::TILE_MILLSTONE, it::ITEM_MILLSTONE),
            ("prensa mecanica", [0.62, 0.42, 0.30], tex::TILE_PRESS, it::ITEM_PRESS),
            ("misturador cinetico", [0.40, 0.58, 0.45], tex::TILE_MIXER, it::ITEM_MIXER),
            ("serraria cinetica", [0.62, 0.52, 0.35], tex::TILE_SAW, it::ITEM_SAW),
        ] {
            add(base(name, color, tile)
                .hardness(3.0)
                .tool(ToolKind::Pickaxe, 1)
                .drop(drop, 1, 1));
        }
        for _ in 0..4 {
            add(custom("correia transportadora", [0.20, 0.19, 0.22], tex::TILE_BELT, true)
                .hardness(1.0)
                .tool(ToolKind::Axe, 0)
                .drop(it::ITEM_BELT, 1, 1));
        }
        add(custom("funil", [0.42, 0.44, 0.50], tex::TILE_HOPPER, true)
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_HOPPER, 1, 1));

        // ---- vila/aldeões (IDs 180..185) ----
        // Estações de trabalho têm forma própria (não-opacas); o caminho
        // é quase cubo cheio. Drop é o item próprio (faixa 423..).
        add(Def {
            tiles: [tex::TILE_COMPOSTER_TOP, tex::TILE_COMPOSTER, tex::TILE_COMPOSTER],
            ..custom("composteira", [0.52, 0.40, 0.24], tex::TILE_COMPOSTER, true)
        }
            .hardness(0.6)
            .tool(ToolKind::Axe, 0)
            .drop(it::ITEM_COMPOSTER, 1, 1));
        add(custom("rebolo", [0.55, 0.56, 0.60], tex::TILE_GRINDSTONE, true)
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_GRINDSTONE, 1, 1));
        add(custom("atril", [0.62, 0.46, 0.28], tex::TILE_LECTERN, true)
            .hardness(2.5)
            .tool(ToolKind::Axe, 0)
            .drop(it::ITEM_LECTERN, 1, 1));
        add(custom("suporte de pocoes", [0.40, 0.36, 0.44], tex::TILE_BREWING_STAND, true)
            .hardness(0.5)
            .tool(ToolKind::Pickaxe, 0)
            .drop(it::ITEM_BREWING_STAND, 1, 1));
        add(Def {
            tiles: [tex::TILE_DIRT_PATH, tex::TILE_DIRT, tex::TILE_DIRT],
            ..custom("caminho de terra", [0.72, 0.58, 0.38], tex::TILE_DIRT_PATH, true)
        }
        .hardness(0.65)
        .tool(ToolKind::Shovel, 0)
        .drop(it::ITEM_DIRT, 1, 1));

        // ---- dimensão final/progressão (IDs 185..196) ----
        add(base("tijolos de pedra", [0.48, 0.48, 0.51], tex::TILE_STONE_BRICKS)
            .hardness(1.5)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_STONE_BRICKS, 1, 1));
        add(base("pedra do vazio", [0.86, 0.84, 0.62], tex::TILE_VOID_STONE)
            .hardness(3.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_VOID_STONE, 1, 1));
        // Moldura inquebrável no survival (como no clássico): o olho
        // entra com botão direito; no criativo a paleta coloca vazia.
        for (name, tile) in [
            ("moldura do portal final", tex::TILE_FINAL_FRAME),
            ("moldura do portal final com olho", tex::TILE_FINAL_FRAME_EYE),
        ] {
            add(Def {
                breakable: false,
                ..custom(name, [0.28, 0.52, 0.48], tile, true)
            }
            .hardness(-1.0));
        }
        add(Def {
            name: "portal final",
            solid: false,
            opaque: false,
            breakable: false,
            colors: [[0.10, 0.06, 0.28]; 3],
            alpha: 0.92,
            emission: 15,
            light_attenuation: 1,
            tiles: [tex::TILE_FINAL_PORTAL; 3],
            hardness: -1.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: None,
            xp_drop: (0, 0),
        });
        add(Def {
            emission: 15,
            ..custom("cristal do vazio", [0.82, 0.36, 0.95], tex::TILE_CRYSTAL, true)
        }
        .hardness(0.0));
        add(custom("caule do coro", [0.56, 0.42, 0.68], tex::TILE_CHORUS_STEM, true)
            .hardness(0.4)
            // Sem loot local, mantém a quantidade anterior e corrige o item.
            .drop(it::ITEM_CHORUS_FRUIT, 1, 1));
        add(custom("flor do coro", [0.72, 0.56, 0.86], tex::TILE_CHORUS_FLOWER, true)
            .hardness(0.4)
            .drop(it::ITEM_CHORUS_FLOWER, 1, 1));
        add(base("tijolos infernais", [0.34, 0.16, 0.15], tex::TILE_INFERNAL_BRICKS)
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_INFERNAL_BRICKS, 1, 1));
        add(custom("ovo do dragao do vazio", [0.12, 0.08, 0.18], tex::TILE_DRAGON_EGG, true)
            .hardness(0.0)
            .drop(it::ITEM_DRAGON_EGG, 1, 1));
        add(Def {
            emission: 8,
            ..base("gerador de blaze", [0.36, 0.38, 0.44], tex::TILE_BLAZE_SPAWNER)
        }
        .hardness(5.0)
        .tool(ToolKind::Pickaxe, 1)
        .drop(it::ITEM_BLAZE_SPAWNER, 1, 1));

        // ---- biomas/clima/estruturas (IDs 196..216, nesta ordem) ----
        add(base("bloco de neve", [0.94, 0.96, 0.99], tex::TILE_SNOW)
            .hardness(0.2)
            .tool(ToolKind::Shovel, 0)
            .drop(it::ITEM_SNOWBALL, 4, 4));
        add(custom("camada de neve", [0.94, 0.96, 0.99], tex::TILE_SNOW, true)
            .hardness(0.1)
            .tool(ToolKind::Shovel, 0)
            .drop(it::ITEM_SNOWBALL, 1, 1));
        add(Def {
            opaque: false,
            alpha: 0.82,
            ..base("gelo", [0.62, 0.80, 0.94], tex::TILE_ICE)
        }
        .hardness(0.5)
        .tool(ToolKind::Pickaxe, 0));
        add(Def {
            tiles: [tex::TILE_CACTUS_TOP, tex::TILE_CACTUS_SIDE, tex::TILE_CACTUS_TOP],
            ..custom("cacto", [0.20, 0.56, 0.22], tex::TILE_CACTUS_SIDE, true)
        }
        .hardness(0.4)
        .drop(it::ITEM_CACTUS, 1, 1));
        // Planta fina sem colisão (arbusto seco aqui; grama alta e flor
        // fecham a faixa, IDs 214/215).
        let plant = |name: &'static str, color: [f32; 3], tile: u16, drop: it::ItemId, min: u8| Def {
            name,
            solid: false,
            opaque: false,
            breakable: true,
            colors: [color; 3],
            alpha: 1.0, // cutout: passe opaco, recorte pelo alpha da textura
            emission: 0,
            light_attenuation: 1,
            tiles: [tile; 3],
            hardness: 0.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: Some((drop, min, 1)),
            xp_drop: (0, 0),
        };
        add(plant("arbusto seco", [0.52, 0.40, 0.24], tex::TILE_DEAD_BUSH, it::ITEM_DEAD_BUSH, 1));
        // Madeiras de bioma intercaladas tronco/folhas, na ordem dos IDs.
        for (log_name, log_color, log_side, log_top, log_drop, leaf_name, leaf_color, leaf_tile) in [
            ("tronco de pinheiro", [0.30, 0.22, 0.14], tex::TILE_SPRUCE_LOG_SIDE, tex::TILE_SPRUCE_LOG_TOP, it::ITEM_SPRUCE_LOG, "folhas de pinheiro", [0.14, 0.40, 0.22], tex::TILE_SPRUCE_LEAVES),
            ("tronco de selva", [0.38, 0.28, 0.16], tex::TILE_JUNGLE_LOG_SIDE, tex::TILE_LOG_TOP, it::ITEM_JUNGLE_LOG, "folhas de selva", [0.18, 0.58, 0.18], tex::TILE_JUNGLE_LEAVES),
            ("tronco de acacia", [0.48, 0.38, 0.28], tex::TILE_ACACIA_LOG_SIDE, tex::TILE_LOG_TOP, it::ITEM_ACACIA_LOG, "folhas de acacia", [0.42, 0.56, 0.20], tex::TILE_ACACIA_LEAVES),
        ] {
            add(Def {
                colors: [[0.62, 0.50, 0.30], log_color, [0.62, 0.50, 0.30]],
                tiles: [log_top, log_side, log_top],
                ..base(log_name, log_color, log_side)
            }
            .hardness(2.0)
            .tool(ToolKind::Axe, 0)
            .drop(log_drop, 1, 1));
            add(Def {
                opaque: false,
                light_attenuation: 2,
                ..base(leaf_name, leaf_color, leaf_tile)
            }
            .hardness(0.2));
        }
        add(Def {
            tiles: [tex::TILE_SANDSTONE_TOP, tex::TILE_SANDSTONE_SIDE, tex::TILE_SANDSTONE_TOP],
            ..base("arenito", [0.86, 0.78, 0.56], tex::TILE_SANDSTONE_SIDE)
        }
        .hardness(0.8)
        .tool(ToolKind::Pickaxe, 0)
        .drop(it::ITEM_SANDSTONE, 1, 1));
        add(Def {
            tiles: [tex::TILE_TNT_TOP, tex::TILE_TNT_SIDE, tex::TILE_TNT_TOP],
            ..base("tnt", [0.86, 0.24, 0.14], tex::TILE_TNT_SIDE)
        }
        .hardness(0.0)
        .drop(it::ITEM_TNT, 1, 1));
        add(custom("placa de pressao de pedra", [0.58, 0.58, 0.61], tex::TILE_PRESSURE_PLATE, true)
            .hardness(0.5)
            .tool(ToolKind::Pickaxe, 0)
            .drop(it::ITEM_PRESSURE_PLATE, 1, 1));
        for (name, top) in [
            ("caldeirao", tex::TILE_CAULDRON_TOP),
            ("caldeirao com agua", tex::TILE_WATER),
        ] {
            add(Def {
                tiles: [top, tex::TILE_CAULDRON_SIDE, tex::TILE_CAULDRON_SIDE],
                ..custom(name, [0.36, 0.36, 0.39], tex::TILE_CAULDRON_SIDE, true)
            }
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 0)
            .drop(it::ITEM_CAULDRON, 1, 1));
        }
        add(base("pedregulho musgoso", [0.40, 0.48, 0.38], tex::TILE_MOSSY_COBBLESTONE)
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_MOSSY_COBBLESTONE, 1, 1));
        add(base("tabuas de pinheiro", [0.54, 0.40, 0.24], tex::TILE_SPRUCE_PLANKS)
            .hardness(2.0)
            .tool(ToolKind::Axe, 0)
            .drop(it::ITEM_SPRUCE_PLANKS, 1, 1));
        add(plant("grama alta", [0.30, 0.62, 0.22], tex::TILE_TALL_GRASS, it::ITEM_SEEDS, 0));
        add(plant("flor", [0.92, 0.30, 0.36], tex::TILE_FLOWER, it::ITEM_FLOWER, 1));
        // Culturas da alquimia: colheita madura rende mais (lógica em
        // farming/render); o drop da tabela é o mínimo garantido.
        for (name, color, tile) in [
            ("verruga infernal", [0.66, 0.20, 0.22], tex::TILE_NETHER_WART_0),
            ("verruga infernal", [0.66, 0.20, 0.22], tex::TILE_NETHER_WART_1),
            ("verruga infernal", [0.66, 0.20, 0.22], tex::TILE_NETHER_WART_2),
            ("verruga infernal madura", [0.74, 0.16, 0.18], tex::TILE_NETHER_WART_3),
        ] {
            add(plant(name, color, tile, it::ITEM_NETHER_WART, 1));
        }
        for (name, tile) in [
            ("cenoura", tex::TILE_CARROT_0),
            ("cenoura", tex::TILE_CARROT_1),
            ("cenoura", tex::TILE_CARROT_2),
            ("cenoura madura", tex::TILE_CARROT_3),
        ] {
            add(plant(name, [0.95, 0.52, 0.14], tile, it::ITEM_CARROT, 1));
        }
        for (name, tile) in [
            ("caule de melancia", tex::TILE_MELON_STEM_0),
            ("caule de melancia", tex::TILE_MELON_STEM_1),
            ("caule de melancia", tex::TILE_MELON_STEM_2),
            ("caule de melancia maduro", tex::TILE_MELON_STEM_3),
        ] {
            add(plant(name, [0.36, 0.62, 0.26], tile, it::ITEM_MELON_SEEDS, 1));
        }
        add(Def {
            tiles: [tex::TILE_MELON_TOP, tex::TILE_MELON_SIDE, tex::TILE_MELON_TOP],
            ..base("melancia", [0.32, 0.64, 0.28], tex::TILE_MELON_SIDE)
        }
        .hardness(1.0)
        .tool(ToolKind::Axe, 0)
        .drop(it::ITEM_MELON_SLICE, 3, 7));
        // Chefe wither/farol: ordem exata dos IDs 229..233.
        add(Def {
            tiles: [tex::TILE_WITHER_SKULL; 3],
            ..custom("cranio de wither", [0.16, 0.15, 0.17], tex::TILE_WITHER_SKULL, true)
        }
        .hardness(1.0)
        .drop(it::ITEM_WITHER_SKULL, 1, 1));
        add(Def {
            tiles: [tex::TILE_BEACON_TOP, tex::TILE_BEACON_SIDE, tex::TILE_BEACON_SIDE],
            emission: 15,
            alpha: 0.85,
            ..custom("farol", [0.55, 0.85, 0.92], tex::TILE_BEACON_SIDE, true)
        }
        .hardness(3.0)
        .tool(ToolKind::Pickaxe, 0)
        .drop(it::ITEM_BEACON, 1, 1));
        for (name, color, tile, item) in [
            ("bloco de ouro", [0.98, 0.80, 0.22], tex::TILE_GOLD_BLOCK, it::ITEM_GOLD_BLOCK),
            ("bloco de diamante", [0.45, 0.90, 0.92], tex::TILE_DIAMOND_BLOCK, it::ITEM_DIAMOND_BLOCK),
            ("bloco de esmeralda", [0.12, 0.82, 0.42], tex::TILE_EMERALD_BLOCK, it::ITEM_EMERALD_BLOCK),
        ] {
            add(base(name, color, tile)
                .hardness(3.0)
                .tool(ToolKind::Pickaxe, 1)
                .drop(item, 1, 1));
        }
        // Novos minérios (IDs 234..243): esmeralda em pedra (dureza e
        // tier do diamante, XP de gema) e variantes de ardósia —
        // mesmo drop/XP/tier da versão em pedra, dureza 4,5 (a
        // ardósia é mais dura que a pedra, como no clássico).
        // (nome, cor, tile, dureza, tier, drop, min, max, xp min, xp max)
        for (name, color, tile, hardness, tier, drop, min, max, xp_min, xp_max) in [
            ("minerio de esmeralda", [0.42, 0.62, 0.48], tex::TILE_EMERALD_ORE, 3.0, 3, it::ITEM_EMERALD, 1, 1, 3, 7),
            ("minerio de carvao de ardosia", [0.24, 0.24, 0.27], tex::TILE_DEEPSLATE_COAL_ORE, 4.5, 1, it::ITEM_COAL, 1, 1, 0, 2),
            ("minerio de cobre de ardosia", [0.42, 0.34, 0.30], tex::TILE_DEEPSLATE_COPPER_ORE, 4.5, 2, it::ITEM_RAW_COPPER, 2, 5, 0, 0),
            ("minerio de ferro de ardosia", [0.45, 0.40, 0.37], tex::TILE_DEEPSLATE_IRON_ORE, 4.5, 2, it::ITEM_RAW_IRON, 1, 1, 0, 0),
            ("minerio de ouro de ardosia", [0.50, 0.44, 0.26], tex::TILE_DEEPSLATE_GOLD_ORE, 4.5, 3, it::ITEM_RAW_GOLD, 1, 1, 0, 0),
            ("minerio de lapis de ardosia", [0.28, 0.32, 0.52], tex::TILE_DEEPSLATE_LAPIS_ORE, 4.5, 2, it::ITEM_LAPIS, 4, 8, 2, 5),
            ("minerio de redstone de ardosia", [0.45, 0.24, 0.24], tex::TILE_DEEPSLATE_REDSTONE_ORE, 4.5, 3, it::ITEM_REDSTONE, 4, 5, 1, 5),
            ("minerio de diamante de ardosia", [0.36, 0.54, 0.55], tex::TILE_DEEPSLATE_DIAMOND_ORE, 4.5, 3, it::ITEM_DIAMOND, 1, 1, 3, 7),
            ("minerio de esmeralda de ardosia", [0.30, 0.52, 0.38], tex::TILE_DEEPSLATE_EMERALD_ORE, 4.5, 3, it::ITEM_EMERALD, 1, 1, 3, 7),
        ] {
            add(base(name, color, tile)
                .hardness(hardness)
                .tool(ToolKind::Pickaxe, tier)
                .drop(drop, min, max)
                .xp(xp_min, xp_max));
        }
        // Blocos faltantes (IDs 243..272, v12): formas não cúbicas
        // não-opacas; cerca/portão/alçapão de madeira (machado),
        // muro/lanterna/trilho de pedra/ferro (picareta). Lanterna
        // emite 15 (mais que a tocha, como no clássico); trilho
        // não colide. Durezas do modelo clássico.
        add(custom("cerca de carvalho", [0.72, 0.58, 0.34], tex::TILE_PLANKS, true)
            .hardness(2.0)
            .tool(ToolKind::Axe, 0)
            .drop(it::ITEM_OAK_FENCE, 1, 1));
        add(custom("muro de pedregulho", [0.45, 0.45, 0.47], tex::TILE_COBBLESTONE, true)
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 1)
            .drop(it::ITEM_COBBLESTONE_WALL, 1, 1));
        for _ in 0..8 {
            add(custom("portao de carvalho", [0.72, 0.58, 0.34], tex::TILE_PLANKS, true)
                .hardness(2.0)
                .tool(ToolKind::Axe, 0)
                .drop(it::ITEM_OAK_FENCE_GATE, 1, 1));
        }
        for _ in 0..16 {
            add(custom("alcapao de carvalho", [0.66, 0.50, 0.28], tex::TILE_OAK_TRAPDOOR, true)
                .hardness(3.0)
                .tool(ToolKind::Axe, 0)
                .drop(it::ITEM_OAK_TRAPDOOR, 1, 1));
        }
        for _ in 0..2 {
            add(Def {
                emission: 15,
                ..custom("lanterna", [0.95, 0.72, 0.35], tex::TILE_LANTERN, true)
            }
            .hardness(3.5)
            .tool(ToolKind::Pickaxe, 0)
            .drop(it::ITEM_LANTERN, 1, 1));
        }
        add(custom("trilho", [0.55, 0.52, 0.50], tex::TILE_RAIL, false)
            .hardness(0.7)
            .tool(ToolKind::Pickaxe, 0)
            .drop(it::ITEM_RAIL, 1, 1));
        for _ in CAKE.0..=CAKE_LAST.0 {
            add(Def {
                tiles: [tex::TILE_CAKE_TOP, tex::TILE_CAKE_SIDE, tex::TILE_CAKE_BOTTOM],
                ..custom("bolo", [0.89, 0.76, 0.56], tex::TILE_CAKE_SIDE, true)
            }.hardness(0.5));
        }
        for stage in 0..4u16 {
            let name = if stage == 3 { "batateira madura" } else { "batateira" };
            add(plant(name, [0.31, 0.57, 0.22], tex::TILE_POTATO_CROP_0 + stage, it::ITEM_POTATO, 1));
        }
        add(Def { emission: 1, ..plant(
            "cogumelo marrom", [0.52, 0.36, 0.25], tex::TILE_BROWN_MUSHROOM, it::ITEM_BROWN_MUSHROOM, 1
        )});
        add(Def { light_attenuation: 1, ..plant(
            "cogumelo vermelho", [0.69, 0.25, 0.18], tex::TILE_RED_MUSHROOM, it::ITEM_RED_MUSHROOM, 1
        )});

        for _ in 0..2 {
            add(Def {
                tiles: [tex::TILE_WATER, tex::TILE_CAULDRON_SIDE, tex::TILE_CAULDRON_SIDE],
                ..custom("caldeirao com agua", [0.36, 0.36, 0.39], tex::TILE_CAULDRON_SIDE, true)
            }
            .hardness(2.0)
            .tool(ToolKind::Pickaxe, 0)
            .drop(it::ITEM_CAULDRON, 1, 1));
        }

        for tile in [tex::TILE_POWERED_RAIL_OFF, tex::TILE_POWERED_RAIL_ON] {
            add(custom("trilho energizado", [0.74, 0.52, 0.25], tile, false)
                .hardness(0.7)
                .tool(ToolKind::Pickaxe, 0)
                .drop(it::ITEM_POWERED_RAIL, 1, 1));
        }

        for tile in [tex::TILE_DETECTOR_RAIL_OFF, tex::TILE_DETECTOR_RAIL_ON] {
            add(custom("trilho detector", [0.59, 0.51, 0.47], tile, false)
                .hardness(0.7)
                .tool(ToolKind::Pickaxe, 0)
                .drop(it::ITEM_DETECTOR_RAIL, 1, 1));
        }

        for tile in [tex::TILE_ACTIVATOR_RAIL_OFF, tex::TILE_ACTIVATOR_RAIL_ON] {
            add(custom("trilho ativador", [0.58, 0.46, 0.42], tile, false)
                .hardness(0.7)
                .tool(ToolKind::Pickaxe, 0)
                .drop(it::ITEM_ACTIVATOR_RAIL, 1, 1));
        }

        for stage in 0..4u16 {
            let name=if stage==3{"beterraba madura"}else{"beterraba em crescimento"};
            add(plant(name, [0.46,0.54,0.26], tex::TILE_BEETROOT_CROP_0+stage,it::ITEM_BEETROOT_SEEDS,1));
        }

        for _ in 0..4 {
            add(custom("escada de mao", [0.63, 0.45, 0.24], tex::TILE_LADDER, false)
                .hardness(0.4).tool(ToolKind::Axe,0).drop(it::ITEM_LADDER,1,1));
        }
        for (name, emission, top) in [
            ("fogueira",15,tex::TILE_CAMPFIRE_LIT),
            ("fogueira apagada",0,tex::TILE_CAMPFIRE_UNLIT),
        ] {
            add(Def {
                tiles:[top,tex::TILE_CAMPFIRE_UNLIT,tex::TILE_CAMPFIRE_UNLIT],
                emission,
                ..custom(name,[0.55,0.34,0.20],tex::TILE_CAMPFIRE_UNLIT,true)
            }.hardness(2.0).tool(ToolKind::Axe,0));
        }

        add(Def {
            tiles: [tex::TILE_DARK_OAK_LOG_TOP, tex::TILE_DARK_OAK_LOG_SIDE, tex::TILE_DARK_OAK_LOG_TOP],
            ..base("tronco de carvalho escuro", [0.27, 0.19, 0.11], tex::TILE_DARK_OAK_LOG_SIDE)
        }
        .hardness(2.0)
        .tool(ToolKind::Axe, 0)
        .drop(it::ITEM_DARK_OAK_LOG, 1, 1));
        add(Def {
            opaque: false,
            light_attenuation: 2,
            ..base("folhas de carvalho escuro", [0.19, 0.34, 0.14], tex::TILE_DARK_OAK_LEAVES)
        }
        .hardness(0.2));

        for _ in CHEST_STATE_FIRST.0..=CHEST_STATE_LAST.0 {
        add(Def {
            tiles: [tex::TILE_CHEST_TOP, tex::TILE_CHEST_SIDE, tex::TILE_CHEST_TOP],
            ..custom("bau", [0.62, 0.44, 0.24], tex::TILE_CHEST_SIDE, true)
        }
        .hardness(2.5)
        .tool(ToolKind::Axe, 0)
        .drop_self(CHEST));
        }

        for stage in 0..4 {
            let name=if stage==3{"caule de abobora maduro"}else{"caule de abobora"};
            add(plant(name,[0.46,0.64,0.28],tex::TILE_PUMPKIN_STEM_0+stage,it::ITEM_PUMPKIN_SEEDS,1));
        }
        for (name,emission,item,n) in [
            ("abobora",0,it::ITEM_PUMPKIN,1),
            ("abobora esculpida",0,it::ITEM_CARVED_PUMPKIN,4),
            ("lanterna de abobora",15,it::ITEM_JACK_O_LANTERN,4),
        ] {
            for _ in 0..n {
                add(Def{tiles:[tex::TILE_PUMPKIN_TOP,tex::TILE_PUMPKIN_SIDE,tex::TILE_PUMPKIN_TOP],emission,
                    ..base(name,[0.85,0.48,0.15],tex::TILE_PUMPKIN_SIDE)}
                    .hardness(1.0).tool(ToolKind::Axe,0).drop(item,1,1));
            }
        }

        for _ in REPEATER_FIRST.0..=REPEATER_LAST.0 {
            add(custom("repetidor de redstone", [0.64, 0.59, 0.57], tex::TILE_STONE, true)
                .hardness(0.0).drop(it::ITEM_REPEATER, 1, 1));
        }

        for _ in COMPARATOR_FIRST.0..=COMPARATOR_LAST.0 {
            add(custom("comparador de redstone", [0.64,0.59,0.57], tex::TILE_STONE,true)
                .hardness(0.0).drop(it::ITEM_COMPARATOR,1,1));
        }

        add(Def {
            tiles: [tex::TILE_SMOKER_TOP, tex::TILE_SMOKER_SIDE, tex::TILE_SMOKER_BOTTOM],
            ..base("defumador", [0.42, 0.36, 0.31], tex::TILE_SMOKER_SIDE)
        }
        .hardness(3.5)
        .tool(ToolKind::Pickaxe, 1)
        .drop(it::ITEM_SMOKER, 1, 1));

        for _ in [STONE_PLATE_OFF, STONE_PLATE_ON] {
            add(custom("placa de pressao de pedra", [0.58, 0.58, 0.61], tex::TILE_PRESSURE_PLATE, false)
                .hardness(0.5).drop(it::ITEM_PRESSURE_PLATE, 1, 1));
        }

        for i in 0..16 {
            let tile = if (i / 4) % 2 == 1 { tex::TILE_DOOR_UPPER } else { tex::TILE_DOOR_LOWER };
            add(custom("porta de madeira", [0.72, 0.58, 0.34], tile, true)
                .hardness(3.0).tool(ToolKind::Axe, 0).drop(it::ITEM_WOODEN_DOOR, 1, 1));
        }

        add(Def {
            name: "passagem do End",
            solid: false,
            opaque: false,
            breakable: false,
            colors: [[0.12, 0.07, 0.30]; 3],
            alpha: 0.96,
            emission: 15,
            light_attenuation: 1,
            tiles: [tex::TILE_FINAL_PORTAL; 3],
            hardness: -1.0,
            preferred_tool: None,
            min_tool_tier: 0,
            drop: None,
            xp_drop: (0, 0),
        });
        let pc = [0.67, 0.48, 0.67];
        add(base("tijolos de pedra do End", [0.85, 0.83, 0.60], tex::TILE_END_STONE_BRICKS)
            .hardness(3.0).tool(ToolKind::Pickaxe, 1).drop(it::ITEM_END_STONE_BRICKS, 1, 1));
        add(base("bloco de purpur", pc, tex::TILE_PURPUR)
            .hardness(1.5).tool(ToolKind::Pickaxe, 1).drop(it::ITEM_PURPUR_BLOCK, 1, 1));
        for _ in [PURPUR_PILLAR_X, PURPUR_PILLAR_Y, PURPUR_PILLAR_Z] {
            add(Def {
                tiles: [tex::TILE_PURPUR_PILLAR_TOP, tex::TILE_PURPUR_PILLAR, tex::TILE_PURPUR_PILLAR_TOP],
                ..base("pilar de purpur", pc, tex::TILE_PURPUR_PILLAR)
            }.hardness(1.5).tool(ToolKind::Pickaxe, 1).drop(it::ITEM_PURPUR_PILLAR, 1, 1));
        }
        for (count, opaque) in [(1, false), (1, false), (2, true)] {
            add(Def {
                opaque, ..custom("laje de purpur", pc, tex::TILE_PURPUR, true)
            }.hardness(2.0).tool(ToolKind::Pickaxe, 1).drop(it::ITEM_PURPUR_SLAB, count, count));
        }
        for _ in 0..40 {
            add(custom("escadas de purpur", pc, tex::TILE_PURPUR, true)
                .hardness(1.5).tool(ToolKind::Pickaxe, 1).drop(it::ITEM_PURPUR_STAIRS, 1, 1));
        }
        for _ in 0..6 {
            add(Def {
                emission: 14, ..custom("vara do End", [0.89, 0.83, 0.91], tex::TILE_END_ROD, true)
            }.hardness(0.0).drop(it::ITEM_END_ROD, 1, 1));
        }
        add(Def {
            alpha: 0.70, ..custom("vidro magenta", [0.70, 0.24, 0.61], tex::TILE_MAGENTA_GLASS, true)
        }.hardness(0.3));
        add(custom("caixa de shulker", [0.62, 0.43, 0.64], tex::TILE_SHULKER_SHELL, true)
            .hardness(2.0).tool(ToolKind::Pickaxe, 0));
        for _ in ENDER_CHEST.0..=ENDER_CHEST_LAST.0 {
            add(Def {
                emission: 7, ..custom("baú do Ender", [0.17, 0.25, 0.24], tex::TILE_OBSIDIAN, true)
            }.hardness(22.5).tool(ToolKind::Pickaxe, 0));
        }
        for _ in DRAGON_HEAD.0..=DRAGON_HEAD_LAST.0 {
            add(custom("cabeça de dragão",[0.23,0.16,0.28],tex::TILE_DRAGON_FACE,true)
                .hardness(1.0).drop(it::ITEM_DRAGON_HEAD,1,1));
        }
        for _ in OAK_SIGN_FIRST.0..=OAK_SIGN_LAST.0{
            add(custom("placa de carvalho",[0.68,0.50,0.29],tex::TILE_PLANKS,false)
                .hardness(1.).tool(ToolKind::Axe,0).drop(it::ITEM_OAK_SIGN,1,1));
        }
        debug_assert_eq!(r.defs.len(), OAK_SIGN_LAST.0 as usize + 1);
        let wool=r.defs[WOOL.0 as usize];
        let flower=r.defs[FLOWER.0 as usize];
        assert_eq!(r.defs.len(),crate::dye_palette::COLORED_WOOL_BLOCK_FIRST as usize);
        for color in crate::dye_palette::DyeColor::ALL.into_iter().skip(1) {
            assert_eq!(r.defs.len(),color.block().0 as usize);
            r.defs.push(BlockDef{name:color.art().wool_name,colors:[color.rgb();3],
                tiles:[color.tile();3],drop:Some((color.wool(),1,1)),..wool});
        }
        assert_eq!(r.defs.len(),DANDELION.0 as usize);
        r.defs.push(BlockDef{name:"dente-de-leao",colors:[[0.82,0.74,0.16];3],
            tiles:[tex::TILE_DANDELION;3],drop:Some((crate::dye_palette::DANDELION_ITEM,1,1)),..flower});
        assert_eq!(r.defs.len(), 614);
        for nest in [true,false] { for _full in [false,true] { for _face in 0..4 {
            let (name,top,side,bottom,item)=if nest{("ninho de abelhas",tex::TILE_BEE_NEST_TOP,tex::TILE_BEE_NEST_SIDE,tex::TILE_BEE_NEST_BOTTOM,it::ITEM_BEE_NEST)}
                else{("colmeia",tex::TILE_BEEHIVE_END,tex::TILE_BEEHIVE_SIDE,tex::TILE_BEEHIVE_END,it::ITEM_BEEHIVE)};
            let mut d=custom(name,[0.86,0.64,0.30],side,true).hardness(0.6).tool(ToolKind::Axe,0);
            d.tiles=[top,side,bottom];
            if !nest {d=d.drop(item,1,1);}
            r.defs.push(convert(d));
        }}}
        r.defs.push(convert(custom("bloco de favo de mel",[0.90,0.58,0.13],tex::TILE_HONEYCOMB_BLOCK,true).hardness(0.6).drop(it::ITEM_HONEYCOMB_BLOCK,1,1)));
        r.defs.push(convert(Def{tiles:[tex::TILE_HONEY_BLOCK_TOP,tex::TILE_HONEY_BLOCK_SIDE,tex::TILE_HONEY_BLOCK_BOTTOM],alpha:0.999,
            ..custom("bloco de mel",[0.95,0.62,0.10],tex::TILE_HONEY_BLOCK_SIDE,true)}
            .hardness(0.5).drop(it::ITEM_HONEY_BLOCK,1,1)));
        debug_assert_eq!(r.defs.len(),HONEY_BLOCK.0 as usize+1);
        // Lacuna 632–633 reservada, após os blocos de abelha.
        // Sem itens/geração; preservar IDs futuros.
        let reserved=r.defs[AIR.0 as usize];
        while r.defs.len()<crate::observer::FIRST.0 as usize{r.defs.push(reserved);}
        let stone=r.defs[STONE.0 as usize];
        for _ in crate::observer::FIRST.0..=crate::observer::LAST.0 {
            r.defs.push(BlockDef{name:"observador",colors:[[0.48,0.48,0.49];3],
                tiles:[tex::TILE_OBSERVER_TOP,tex::TILE_OBSERVER_SIDE,tex::TILE_OBSERVER_TOP],
                hardness:3.,preferred_tool:Some(ToolKind::Pickaxe),min_tool_tier:1,
                drop:Some((it::ITEM_OBSERVER,1,1)),xp_drop:(0,0),..stone});
        }
        let mut add=|d:Def|r.defs.push(convert(d));
        for _ in 0..3{
            // Dureza/tempo de quebra requer comparação no original.
            add(custom("corrente de ferro",[0.35,0.37,0.39],tex::TILE_CHAIN_BLOCK,true)
                .hardness(5.).tool(ToolKind::Pickaxe,1).drop(it::ITEM_CHAIN,1,1));
        }
        // ID649 jukebox reservado a outra frente. LOG/Y original ficou intacto.
        add(custom("reserva isolada", [0.,0.,0.],tex::TILE_STONE,false));
        for _axis in 0..3{
            add(Def{tiles:[tex::TILE_STRIPPED_OAK_TOP,tex::TILE_STRIPPED_OAK_SIDE,tex::TILE_STRIPPED_OAK_TOP],
                ..base("tronco de carvalho descascado",[0.72,0.58,0.34],tex::TILE_STRIPPED_OAK_SIDE)}
                .hardness(2.).tool(ToolKind::Axe,0).drop(it::ITEM_STRIPPED_OAK_LOG,1,1));
        }
        for _ in 0..2{
            add(Def{colors:[[0.62,0.50,0.30],[0.42,0.32,0.18],[0.62,0.50,0.30]],
                tiles:[tex::TILE_LOG_TOP,tex::TILE_LOG_SIDE,tex::TILE_LOG_TOP],
                ..base("tronco",[0.42,0.32,0.18],tex::TILE_LOG_SIDE)}
                .hardness(2.).tool(ToolKind::Axe,0).drop(it::ITEM_LOG,1,1));
        }
        for _ in 655..684{add(custom("reserva isolada",[0.,0.,0.],tex::TILE_STONE,false));}
        for _ in 684..=719{add(custom("placa suspensa de carvalho",[0.68,0.50,0.29],tex::TILE_PLANKS,false).hardness(1.).tool(ToolKind::Axe,0).drop(it::ITEM_OAK_HANGING_SIGN,1,1));}
        debug_assert_eq!(r.defs.len(),HANGING_OAK_LAST.0 as usize+1);
        for _ in 720..756 {r.defs.push(convert(custom("reserva isolada",[0.,0.,0.],tex::TILE_STONE,false)));}
        for _ in 756..=764{r.defs.push(convert(custom("vaso de flor",[0.70,0.40,0.25],tex::TILE_FLOWER_POT,true).hardness(0.).drop(it::ITEM_FLOWER_POT,1,1)));}
        for _ in 765..796{r.defs.push(convert(custom("reserva isolada",[0.,0.,0.],tex::TILE_STONE,false)));}
        r.defs.push(convert(base("argila",[0.62,0.66,0.70],tex::TILE_CLAY).hardness(0.6).tool(ToolKind::Shovel,0).drop(it::ITEM_CLAY_BALL,4,4)));
        debug_assert_eq!(r.defs.len(),CLAY.0 as usize+1);
        #[cfg(feature="experimental-jukebox")]
        {
            // Preencher somente ID reservado, sem renumerar.
            let planks=r.defs[PLANKS.0 as usize];
            r.defs[crate::jukebox::JUKEBOX_BLOCK.0 as usize]=BlockDef{name:"toca-discos",colors:[[0.55,0.43,0.33];3],
                tiles:[tex::TILE_JUKEBOX_TOP,tex::TILE_JUKEBOX_SIDE,tex::TILE_JUKEBOX_SIDE],
                hardness:2.,preferred_tool:Some(ToolKind::Axe),min_tool_tier:0,
                drop:Some((crate::jukebox::JUKEBOX_ITEM,1,1)),..planks};
        }
        for raw in crate::dispenser::FIRST.0..=crate::dispenser::LAST.0 {
            let s=crate::dispenser::state(BlockId(raw)).unwrap();
            r.defs[raw as usize]=BlockDef{name:if s.kind==crate::dispenser::Kind::Dropper{"ejetor"}else{"dispensador"},colors:[[0.5,0.5,0.5];3],
                tiles:[tex::TILE_FURNACE_TOP,tex::TILE_FURNACE_SIDE,tex::TILE_FURNACE_TOP],
                hardness:3.5,preferred_tool:Some(ToolKind::Pickaxe),min_tool_tier:1,
                drop:Some((crate::dispenser::item(s.kind),1,1)),xp_drop:(0,0),..stone};
        }
        debug_assert_eq!(r.defs.len(),797);
        for _ in 797..=802 {r.defs.push(convert(Def{tiles:[tex::TILE_BARREL_TOP,tex::TILE_BARREL_SIDE,tex::TILE_BARREL_BOTTOM],
            ..base("barril",[0.64,0.49,0.27],tex::TILE_BARREL_SIDE)}.hardness(2.5).tool(ToolKind::Axe,0).drop(it::ITEM_BARREL,1,1)));}
        debug_assert_eq!(r.defs.len(),crate::barrel::LAST as usize+1);
        // IDs 803..820 permanecem reservados para integração com outras
        // frentes, não são novos blocos jogáveis.
        while r.defs.len()<crate::cocoa::FIRST.0 as usize{r.defs.push(reserved);}
        for raw in crate::cocoa::FIRST.0..=crate::cocoa::LAST.0{
            let s=crate::cocoa::State::from_id(BlockId(raw)).unwrap();
            r.defs.push(BlockDef{name:"cacau",opaque:false,light_attenuation:1,
                colors:[[0.57,0.35,0.16];3],tiles:[s.tile();3],hardness:0.2,
                preferred_tool:Some(ToolKind::Axe),min_tool_tier:0,
                drop:Some((crate::dye_palette::COCOA_BEANS_ITEM,s.count(),s.count())),xp_drop:(0,0),..stone});
        }
        debug_assert_eq!(r.defs.len(),crate::note_block::FIRST as usize);
        for _ in crate::note_block::FIRST..=crate::note_block::LAST {
            r.defs.push(convert(base("bloco musical",[0.63,0.47,0.31],tex::TILE_NOTE_BLOCK)
                .hardness(0.8).tool(ToolKind::Axe,0).drop(it::ITEM_NOTE_BLOCK,1,1)));
        }
        debug_assert_eq!(r.defs.len(),crate::note_block::LAST as usize+1);
        // Os estados de bagas seguem os 50 estados do bloco musical.
        for a in 0..=3{
            let tile=crate::sweet_berry::tile(a);
            r.defs.push(BlockDef{name:"arbusto de bagas doces",solid:false,opaque:false,light_attenuation:1,
                colors:[[0.38,0.64,0.24];3],tiles:[tile;3],hardness:0.,preferred_tool:None,
                min_tool_tier:0,drop:None,xp_drop:(0,0),..stone});
        }
        for raw in crate::cave_vine::FIRST.0..=crate::cave_vine::LAST.0{
            let s=crate::cave_vine::State::from_id(BlockId(raw)).unwrap();
            r.defs.push(BlockDef{name:"trepadeira de caverna",solid:false,opaque:false,emission:s.emission(),light_attenuation:1,
                colors:[[0.54,0.68,0.28];3],tiles:[s.tile();3],hardness:0.,preferred_tool:None,min_tool_tier:0,
                drop:if s.berries{Some((it::ITEM_GLOW_BERRIES,1,1))}else{None},xp_drop:(0,0),..stone});
        }
        if qa_redstone_block_enabled(){
            debug_assert_eq!(r.defs.len(),941);
            // Reserved 941..945 have precisely the previous unknown-ID fallback.
            r.defs.resize(REDSTONE_BLOCK.0 as usize,r.defs[0]);
            r.defs.push(convert(base("bloco de redstone",[0.68,0.06,0.08],tex::TILE_REDSTONE_BLOCK)
                .hardness(5.0).tool(ToolKind::Pickaxe,1).drop(it::ITEM_REDSTONE_BLOCK,1,1)));
        }
        #[cfg(feature="qa-camaras")]
        {
            use crate::camara_desafio as cd;
            assert!(r.defs.len() <= cd::BASE as usize);
            r.defs.resize(cd::BASE as usize, r.defs[0]);
            for i in 0..86 {
                let aberto = matches!(i / 8, 5 | 7);
                let vazado = i / 8 == 1 || cd::folha(BlockId(cd::BASE+i)).is_some();
                r.defs.push(BlockDef {
                    name: cd::nome(i), solid: !aberto, opaque: !vazado,
                    light_attenuation: if vazado { 1 } else { 15 },
                    tiles: [cd::tile(i); 3], breakable: i < 83,
                    emission: match i { 48..=55 => 15 - (i % 4) as u8 * 4, 83..=85 => 6, _ => 0 },
                    drop: (i < 83).then_some((it::ItemId(cd::BASE + cd::fechado(i)), 1, 1)),
                    ..stone
                });
            }
            r.defs.extend_from_within((cd::BASE+16) as usize..(cd::BASE+64) as usize);
        }
        r
    }

    pub fn get(&self, id: BlockId) -> &BlockDef {
        // ID desconhecido (save de versão futura) vira ar em vez de crashar.
        self.defs.get(id.0 as usize).unwrap_or(&self.defs[0])
    }

    #[cfg(feature = "experimental-mesh-sections-app")]
    pub(crate) fn same_definitions(&self, other:&Self)->bool {
        // Rejeita até diferenças de sinal do zero; a equivalência da
        // malha é de bytes, não apenas igualdade numérica de floats.
        self.defs.len()==other.defs.len() && self.defs.iter().zip(&other.defs).all(|(a,b)| {
            a==b && a.alpha.to_bits()==b.alpha.to_bits()
                && a.hardness.to_bits()==b.hardness.to_bits()
                && a.colors.iter().flatten().zip(b.colors.iter().flatten())
                    .all(|(a,b)|a.to_bits()==b.to_bits())
        })
    }

    pub fn len(&self) -> usize {
        self.defs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}

#[cfg(test)]
#[test]
fn tabela_de_cubo_totalmente_equivalente_para_todos_os_ids() {
    for raw in u16::MIN..=u16::MAX {
        let id = BlockId(raw);
        assert_eq!(is_full_cube(id), is_full_cube_reference(id), "id {raw}");
    }
}
