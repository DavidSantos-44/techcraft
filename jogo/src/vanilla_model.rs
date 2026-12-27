//! Modelos de bloco reais (models + blockstates do arquivo do David),
//! bakeados uma vez na abertura para quads compactos próprios.
//!
//! Decisão do David (2026-12-12): "pega oq dá e adapta oq não dá".
//! A forma oficial do bloco não-cubo (escada, laje, porta, tocha,
//! planta, pistão, caldeirão, bigorna, atril, rebolo, suporte de
//! poções, funil, composteira, farol, mesa de encantamento...) mora
//! em `assets/minecraft/models/block/*.json` +
//! `assets/minecraft/blockstates/*.json` do jar/`assets.zip` dele.
//! Este módulo lê esses JSON **em runtime, do arquivo que ele colocou
//! ao lado do executável** (descoberta em `vanilla_data.rs`), resolve
//! a cadeia de `parent`, variáveis de textura `#...`, `elements`
//! (caixas com faces/UV/rotação), `cullface`, `shade`/`tintindex` e
//! o blockstate (`variants`/`multipart`) para os estados que os
//! nossos blocos realmente têm — e assa só os blocos nossos do mapa
//! explícito abaixo. Nada da Mojang é embutido, copiado para o
//! repositório/pacotes ou publicado; `.class` nunca é lido; colisão
//! continua nossa (`block::shape_boxes`).
//!
//! Regra dura, igual ao loot: bloco só usa o modelo se converter
//! **inteiro** (blockstate achado, cadeia de parent completa, toda
//! textura com tile nosso equivalente, todo element válido). Senão
//! cai para a geometria própria atual daquele bloco, contado e com
//! motivo no `jogo.log`. Sem arquivo, comportamento anterior intacto
//! e o caminho rápido do cubo (greedy) não muda: o meshing só desvia
//! para os quads bakeados nos blocos do mapa, que já eram desenhados
//! caixa a caixa fora do greedy (mais meia dúzia de estações de cubo
//! cheio com faces distintas: bancada, fornalha, estante, pistão,
//! farol — raras por chunk).
//!
//! Fora do mapa de propósito (fallback próprio, documentado):
//! baú/cama/crânio/portal final/cristal (no vanilla são entidade,
//! o model JSON não tem `elements`), fluidos (renderização própria),
//! tech/cinética/digital/cabo/conduíte (sem equivalente), laje dupla
//! (cubo cheio: fica no greedy), caule do coro (multipart por
//! vizinho; a flor converte) e cubos comuns (greedy já é o certo).

use std::collections::HashMap;

use crate::block::{
    anvil_damage, bed_block, door_info, gate_info, piston_info, stairs_info, trapdoor_info,
    BlockId, ANVIL, BEACON, BOOKSHELF, BREWING_STAND, BUTTON_OFF, BUTTON_ON, CACTUS, CARROT_0,
    CAULDRON, CAULDRON_WATER, CAULDRON_WATER_1, CAULDRON_WATER_2, CHEST, CHORUS_FLOWER, CHORUS_STEM, COBBLESTONE_WALL, COMPOSTER,
    CRAFTING_TABLE, DEAD_BUSH, DIRT_PATH, DRAGON_EGG, END_CRYSTAL, ENCHANTING_TABLE, FARMLAND,
    FINAL_FRAME, FINAL_FRAME_EYE, FINAL_PORTAL, FLOWER, FURNACE, GRINDSTONE, HOPPER,
    INFERNAL_FUNGUS, LANTERN, LANTERN_HANGING, LECTERN, LEVER_OFF, LEVER_ON, MELON_STEM_0,
    NETHER_WART_0, OAK_FENCE, PISTON, PORTAL_X, PORTAL_Z, PRESSURE_PLATE, RAIL,
    REDSTONE_TORCH_OFF, REDSTONE_TORCH_ON, SAPLING, SMOKER, SNOW_LAYER, SUGAR_CANE, TALL_GRASS, TORCH,
    WITHER_SKULL,
};
use crate::texpack::tile_for_texture_path;
use crate::vanilla_data::Json;

/// Quad bakeado em coordenadas locais da célula (0..1, com a folga
/// que o modelo tiver: planta cruzada passa da diagonal, cabeça do
/// pistão avança para a célula da frente — igual ao vanilla).
/// Compacto de propósito: o meshing só translada, tinge e emite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakedQuad {
    /// Cantos em ordem anti-horária vista de fora (front-face CCW do
    /// pipeline opaco), como as caixas de forma do meshing.
    pub corners: [[f32; 3]; 4],
    /// UV em unidades de tile (0..1 = tile inteiro; o recorte do
    /// modelo, nunca o tile esticado).
    pub uv: [[f32; 2]; 4],
    /// Tile nosso equivalente à textura do modelo.
    pub tile: u16,
    /// Normal unitária (pode ser diagonal em elemento rotacionado).
    pub normal: [f32; 3],
    /// Sombreamento direcional já resolvido (1.0 se `shade: false`).
    pub shade: f32,
    /// Direção de culling do modelo, se houver: (eixo, sinal). O
    /// meshing só descarta se o vizinho nessa direção é cubo opaco
    /// cheio — nunca abre buraco contra forma parcial.
    pub cull: Option<(usize, i32)>,
    /// `tintindex` presente: recebe o tint de bioma (ou a potência,
    /// no fio de redstone) no meshing.
    pub tinted: bool,
    /// Elemento com `shade: false` (planta, tocha, fio): o
    /// sombreamento fica 1,0 mesmo depois de rotação de blockstate.
    pub unshaded: bool,
}

/// Braços do fio de redstone: o multipart do vanilla monta o fio por
/// vizinho conectado, então os braços são bakeados à parte e o
/// meshing escolhe pelos vizinhos reais. Ordem: norte, sul, leste,
/// oeste (a mesma de `block::facing_offset`).
#[derive(Clone, Debug, Default)]
pub struct WireArms {
    pub arms: [Vec<BakedQuad>; 4],
}

/// Braços de cerca/muro: o multipart do vanilla monta por vizinho
/// conectado, então os braços são bakeados à parte (modelo lateral
/// girado para cada direção, ordem norte/sul/leste/oeste) e o
/// meshing escolhe pelos vizinhos reais — igual aos braços do fio.
#[derive(Clone, Debug, Default)]
pub struct ConnectorArms {
    pub fence: [Vec<BakedQuad>; 4],
    pub wall: [Vec<BakedQuad>; 4],
}

/// Formas do trilho além da base norte-sul (que é o modelo do
/// bloco no mapa): leste-oeste e as quatro curvas, escolhidas no
/// meshing pelos vizinhos.
#[derive(Clone, Debug, Default)]
pub struct RailShapes {
    pub east_west: Vec<BakedQuad>,
    /// Curvas por canto: 0 nordeste, 1 sudeste, 2 sudoeste,
    /// 3 noroeste (mesma ordem de `block::RailShape::Curve`).
    pub curves: [Vec<BakedQuad>; 4],
}

impl RailShapes {
    pub fn for_shape(&self, shape: crate::block::RailShape) -> Option<&[BakedQuad]> {
        use crate::block::RailShape;
        match shape {
            RailShape::NorthSouth | RailShape::Ascending(_) => None, // base ou rampa procedural
            RailShape::EastWest => Some(&self.east_west),
            RailShape::Curve(corner) => Some(&self.curves[(corner % 4) as usize]),
        }
    }
}

/// Resultado do bake de modelos + cobertura para o log.
#[derive(Clone, Debug, Default)]
pub struct ModelBake {
    /// Quads por `BlockId` (índice = id); `None` = fallback próprio.
    by_block: Vec<Option<Vec<BakedQuad>>>,
    #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))]
    composter_levels:Option<Vec<Vec<BakedQuad>>>,
    #[cfg(feature="qa-composter-common-mesh")]
    common_composter_levels:Option<Vec<Vec<BakedQuad>>>,
    barrel_open: [Option<Vec<BakedQuad>>;6],
    // Geometria sem vizinhos dos itens, independente do blockstate.
    connector_drops: [Vec<BakedQuad>; 2],
    /// Entidade de moldura, bakeada do modelo local e não de blockstate.
    item_frame:Vec<BakedQuad>,
    glow_frame:Vec<BakedQuad>,
    /// Braços do fio, se o modelo do fio converteu.
    pub wire_arms: Option<WireArms>,
    /// Braços de cerca/muro, se os modelos laterais converteram.
    /// Sem eles, cerca/muro caem inteiros no fallback procedural
    /// (poste sozinho sem braço seria pior que a forma própria).
    pub connector_arms: Option<ConnectorArms>,
    /// Formas do trilho; sem elas o trilho cai no fallback.
    pub rail_shapes: Option<RailShapes>,
    /// Blocos nossos no mapa explícito (alvo da conversão).
    pub mapped: usize,
    /// Quantos converteram inteiros.
    pub converted: usize,
    /// Total de quads bakeados (memória/custo de meshing).
    pub quads_total: usize,
    /// Modelos/blockstates lidos da fonte (só os necessários).
    pub files_read: usize,
    /// Fallbacks com motivo, para o log: "bau (modelo sem elements…)".
    pub fallback_reasons: Vec<String>,
}

impl ModelBake {
    #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))]
    pub(crate) fn install_composter_catalog(&mut self,catalog:&crate::composter_local_catalog::Catalog)->bool{
        if self.composter_levels.is_some(){return false;}
        let rows:Option<Vec<_>>=(0..=8).map(|i|catalog.quads(i).filter(|q|!q.is_empty()).map(<[_]>::to_vec)).collect();
        let Some(rows)=rows else{return false;};
        self.composter_levels=Some(rows);true
    }
    #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))]
    pub(crate) fn composter_level(&self,level:u8)->Option<&[BakedQuad]>{
        if let Some(q)=self.composter_levels.as_ref().and_then(|v|v.get(level as usize)){return Some(q);}
        #[cfg(feature="qa-composter-common-mesh")]
        {self.common_composter_levels.as_ref()?.get(level as usize).map(Vec::as_slice)}
        #[cfg(not(feature="qa-composter-common-mesh"))]
        {None}
    }
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    pub(crate) fn install_shelf_catalog(&mut self,catalog:&crate::chiseled_bookshelf_catalog_qa::Catalog)->bool{
        use crate::chiseled_bookshelf_catalog_qa::{FIRST,LAST};
        let rows:Option<Vec<_>>=(FIRST..=LAST).map(|raw|{
            let q=catalog.quads(BlockId(raw))?;
            (!q.is_empty()&&!self.has_model(BlockId(raw))).then(||q.to_vec())
        }).collect();
        let Some(rows)=rows else{return false;};
        if self.by_block.len()<LAST as usize+1{self.by_block.resize(LAST as usize+1,None);}
        for (i,q) in rows.into_iter().enumerate(){
            self.quads_total+=q.len();self.by_block[FIRST as usize+i]=Some(q);
        }
        self.mapped+=256;self.converted+=256;true
    }
    pub fn is_empty(&self) -> bool {
        #[cfg(feature="qa-composter-runtime")]
        if self.composter_levels.is_some(){return false;}
        self.converted == 0
    }

    /// Quads bakeados do bloco, se ele converteu.
    pub fn quads(&self, id: BlockId) -> Option<&[BakedQuad]> {
        let id=if crate::note_block::is_note(id){crate::block::NOTE_BLOCK}else{id};
        self.by_block
            .get(id.0 as usize)
            .and_then(|entry| entry.as_deref())
    }

    pub fn connector_drop(&self, id: BlockId) -> Option<&[BakedQuad]> {
        let index = match id {
            OAK_FENCE => 0,
            COBBLESTONE_WALL => 1,
            _ => return None,
        };
        let quads = &self.connector_drops[index];
        (!quads.is_empty()).then_some(quads.as_slice())
    }

    pub fn glow_frame(&self)->Option<&[BakedQuad]>{
        (!self.glow_frame.is_empty()).then_some(self.glow_frame.as_slice())
    }
    pub fn item_frame(&self)->Option<&[BakedQuad]>{
        (!self.item_frame.is_empty()).then_some(self.item_frame.as_slice())
    }

    pub fn barrel_open(&self,id:BlockId)->Option<&[BakedQuad]>{self.barrel_open[crate::barrel::Facing::from_id(id)?.0 as usize].as_deref()}

    pub fn has_model(&self, id: BlockId) -> bool {
        self.quads(id).is_some()
    }
}

// ------------------------------------------------------------------
// Mapa explícito bloco nosso -> blockstate + estado vanilla
// ------------------------------------------------------------------

/// Um alvo de conversão: bloco nosso, nome do blockstate vanilla e
/// as propriedades de estado que o nosso bloco carrega (direção,
/// metade, aberto/fechado, ligado...). Propriedade que não temos
/// (dobradiça da porta, forma da escada, nível da composteira)
/// entra com o valor que corresponde ao nosso comportamento.
pub struct BlockMapping {
    pub block: BlockId,
    pub blockstate: &'static str,
    pub state: Vec<(&'static str, &'static str)>,
}

fn facing_name(facing: u8) -> &'static str {
    // Nossa direção: 0 norte (-z), 1 sul (+z), 2 leste (+x), 3 oeste.
    match facing % 4 {
        0 => "north",
        1 => "south",
        2 => "east",
        _ => "west",
    }
}

/// O mapa completo. Gerado por código para as famílias com variantes
/// (porta 16, escada 8, pistão 12, fio 16...) não virarem tabela
/// manual sujeita a erro de digitação.
pub fn block_mappings() -> Vec<BlockMapping> {
    let mut out: Vec<BlockMapping> = Vec::new();
    let mut push = |block: BlockId, blockstate: &'static str, state: Vec<(&'static str, &'static str)>| {
        out.push(BlockMapping { block, blockstate, state });
    };

    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    if crate::stonecutter_station_qa::active(){
        for (id,name) in crate::stonecutter_station_qa::MAPPINGS {push(id,"stonecutter",vec![("facing",name)]);}
    }
    #[cfg(feature="qa-stonecutter-native")]
    for (id,name) in crate::stonecutter_native::MAPPINGS {push(id,"stonecutter",vec![("facing",name)]);}
    #[cfg(feature="qa-hay-native")]
    for (id,name) in crate::hay_native::MAPPINGS {push(id,"hay_block",vec![("axis",name)]);}
    #[cfg(feature="qa-mycelium-native")]
    for(id,snowy) in crate::mycelium_native::STATES{push(id,"mycelium",vec![("snowy",snowy)]);}
    // Tochas, plantas e culturas (cross/crop do modelo real).
    push(TORCH, "torch", vec![]);
    push(REDSTONE_TORCH_ON, "redstone_torch", vec![("lit", "true")]);
    push(REDSTONE_TORCH_OFF, "redstone_torch", vec![("lit", "false")]);
    push(SAPLING, "oak_sapling", vec![]);
    push(TALL_GRASS, "short_grass", vec![]);
    push(FLOWER, "poppy", vec![]);
    #[cfg(feature="qa-vine-native")]
    for mask in 1..32u8{let vine=crate::vine_native::Vine::from_mask(mask).unwrap();push(vine.block(),"vine",vine.properties().into_iter().map(|(key,on)|(key,if on{"true"}else{"false"})).collect());}
    #[cfg(feature="qa-lily-pad")]
    push(crate::block::LILY_PAD,"lily_pad",vec![]);
    for n in 0..=8u8{let pot=crate::flower_pot::Pot(n);push(pot.id(),pot.model(),vec![]);}
    push(crate::block::CLAY,"clay",vec![]);
    for i in 0..6 {let f=crate::barrel::Facing(i);push(f.id(),"barrel",vec![("facing",f.name()),("open","false")]);}
    push(crate::block::NOTE_BLOCK,"note_block",vec![]);
    push(crate::block::DANDELION,"dandelion",vec![]);
    for face in 0..6 {
        let name=match face{4=>"up",5=>"down",_=>facing_name(face)};
        for powered in [false,true]{
            push(crate::observer::block(face,powered),"observer",vec![
                ("facing",name),("powered",if powered{"true"}else{"false"})]);
        }
    }
    for raw in crate::dispenser::FIRST.0..=crate::dispenser::LAST.0{
        let id=BlockId(raw);let s=crate::dispenser::state(id).unwrap();
        let face=match s.facing{4=>"up",5=>"down",_=>facing_name(s.facing)};
        push(id,if s.kind==crate::dispenser::Kind::Dropper{"dropper"}else{"dispenser"},
             vec![("facing",face),("triggered",if s.triggered{"true"}else{"false"})]);
    }
    for c in crate::dye_palette::DyeColor::ALL {
        push(c.block(),c.art().block_id,vec![]);
    }
    push(DEAD_BUSH, "dead_bush", vec![]);
    push(SUGAR_CANE, "sugar_cane", vec![]);
    push(INFERNAL_FUNGUS, "crimson_fungus", vec![]);
    for raw in crate::cave_vine::FIRST.0..=crate::cave_vine::LAST.0{let id=BlockId(raw);let s=crate::cave_vine::State::from_id(id).unwrap();push(id,s.model(),vec![("berries",s.berry_property())]);}
    for raw in crate::cavernas::SMOOTH_BASALT.0..=crate::cavernas::LAST.0{
        let id=BlockId(raw);
        if let Some(name)=crate::cavernas::vanilla_name(id){
            push(id,name,crate::cavernas::state_props(id));
        }
    }
    for a in 0..=3{push(crate::sweet_berry::id(a),"sweet_berry_bush",vec![("age",["0","1","2","3"][a as usize])]);}
    for raw in crate::cocoa::FIRST.0..=crate::cocoa::LAST.0{
        let b=BlockId(raw);let s=crate::cocoa::State::from_id(b).unwrap();
        push(b,"cocoa",s.properties().to_vec());
    }
    // Idades escolhidas para casar com os tiles de estágio que já
    // usávamos (trigo 0/2/5/7, cenoura 0/2/4/7, verruga 0..3).
    for stage in 0..4u8 {
        let wheat_age = ["0", "2", "5", "7"][stage as usize];
        push(
            crate::block::wheat_block(stage),
            "wheat",
            vec![("age", wheat_age)],
        );
        let carrot_age = ["0", "2", "4", "7"][stage as usize];
        push(
            BlockId(CARROT_0.0 + stage as u16),
            "carrots",
            vec![("age", carrot_age)],
        );
        let wart_age = ["0", "1", "2", "3"][stage as usize];
        push(
            BlockId(NETHER_WART_0.0 + stage as u16),
            "nether_wart",
            vec![("age", wart_age)],
        );
        // Caule de melancia: estágios de crescimento do modelo;
        // o último nosso é o caule ligado à fruta no vanilla só
        // quando há fruta ao lado — sem esse estado, crescimento 7.
        let stem_age = ["0", "2", "4", "7"][stage as usize];
        push(
            BlockId(MELON_STEM_0.0 + stage as u16),
            "melon_stem",
            vec![("age", stem_age)],
        );
    }

    // Porta: metade/aberta/direção nossos; dobradiça esquerda (a
    // nossa colisão simplificada não distingue dobradiça).
    for id in (42..58u16).chain(crate::block::POWERED_DOOR_FIRST.0..=crate::block::POWERED_DOOR_LAST.0).chain(3630..=3633) {
        let block = BlockId(id);
        let (upper, open, facing) = door_info(block).expect("porta");
        // Nossa direção é a borda onde o painel fechado encosta
        // (colisão); no vanilla `facing` é o lado para onde a porta
        // abre e o painel fica na borda oposta — daí o inverso.
        push(
            block,
            if crate::endgame::fortaleza::ferro(block){"iron_door"}else{"oak_door"},
            vec![
                ("facing", facing_name(facing ^ 1)),
                ("half", if upper { "upper" } else { "lower" }),
                ("hinge", "left"),
                ("open", if open { "true" } else { "false" }),
                ("powered", if crate::block::door_powered(block) { "true" } else { "false" }),
            ],
        );
    }
    // Lajes (dupla é cubo cheio: fica no greedy, fora do mapa).
    for (block, name, kind) in [
        (crate::block::WOOD_SLAB_BOTTOM, "oak_slab", "bottom"),
        (crate::block::WOOD_SLAB_TOP, "oak_slab", "top"),
        (crate::block::STONE_SLAB_BOTTOM, "smooth_stone_slab", "bottom"),
        (crate::block::STONE_SLAB_TOP, "smooth_stone_slab", "top"),
    ] {
        push(block, name, vec![("type", kind)]);
    }
    // Escadas retas (sem estado de canto interno/externo nosso).
    for id in 64..72u16 {
        let block = BlockId(id);
        let (stone, facing) = stairs_info(block).expect("escada");
        push(
            block,
            if stone { "cobblestone_stairs" } else { "oak_stairs" },
            vec![
                ("facing", facing_name(facing)),
                ("half", "bottom"),
                ("shape", "straight"),
            ],
        );
    }
    // Fio de redstone: o multipart com tudo desconectado dá o ponto
    // central; os braços por vizinho são bakeados à parte.
    for power in 0..16u8 {
        push(
            crate::block::wire_block(power),
            "redstone_wire",
            vec![
                ("east", "none"),
                ("north", "none"),
                ("south", "none"),
                ("west", "none"),
                ("power", "0"),
            ],
        );
    }
    push(LEVER_OFF, "lever", vec![("face", "floor"), ("facing", "north"), ("powered", "false")]);
    push(LEVER_ON, "lever", vec![("face", "floor"), ("facing", "north"), ("powered", "true")]);
    push(BUTTON_OFF, "stone_button", vec![("face", "floor"), ("facing", "north"), ("powered", "false")]);
    push(BUTTON_ON, "stone_button", vec![("face", "floor"), ("facing", "north"), ("powered", "true")]);
    push(PRESSURE_PLATE, "stone_pressure_plate", vec![("powered", "false")]);
    push(crate::block::STONE_PLATE_OFF, "stone_pressure_plate", vec![("powered", "false")]);
    push(crate::block::STONE_PLATE_ON, "stone_pressure_plate", vec![("powered", "true")]);

    // Pistão: recolhido/estendido/cabeça × direção. O nosso só gira
    // na horizontal; a cabeça é sempre a curta (encostada na base).
    for id in PISTON.0..PISTON.0 + 12 {
        let block = BlockId(id);
        let (state, facing) = piston_info(block).expect("pistao");
        match state {
            0 => push(block, "piston", vec![("extended", "false"), ("facing", facing_name(facing))]),
            1 => push(block, "piston", vec![("extended", "true"), ("facing", facing_name(facing))]),
            _ => push(
                block,
                "piston_head",
                vec![("facing", facing_name(facing)), ("short", "true"), ("type", "normal")],
            ),
        }
    }

    // Estações e blocos de forma especial.
    push(CRAFTING_TABLE, "crafting_table", vec![]);
    push(crate::block::HONEY_BLOCK,"honey_block",vec![]);
    // LOG/Y legado continua greedy; apenas estados que o jogador cria.
    for (id,axis) in [(crate::block::OAK_LOG_X,"x"),(crate::block::OAK_LOG_Z,"z")]{
        push(id,"oak_log",vec![("axis",axis)]);
    }
    for (id,axis) in [(crate::block::STRIPPED_OAK_X,"x"),(crate::block::STRIPPED_OAK_Y,"y"),(crate::block::STRIPPED_OAK_Z,"z")]{
        push(id,"stripped_oak_log",vec![("axis",axis)]);
    }
    for (id,axis) in [(crate::block::CHAIN_X,"x"),(crate::block::CHAIN_Y,"y"),(crate::block::CHAIN_Z,"z")]{
        push(id,"chain",vec![("axis",axis),("waterlogged","false")]);
    }
    // Fornalha sem estado de direção nosso: frente para o norte,
    // como o modelo sem rotação. Lado/topo param de repetir a frente.
    push(FURNACE, "furnace", vec![("facing", "north"), ("lit", "false")]);
    push(SMOKER, "smoker", vec![("facing", "north"), ("lit", "false")]);
    push(BOOKSHELF, "bookshelf", vec![]);
    push(ENCHANTING_TABLE, "enchanting_table", vec![]);
    for damage in 0..3u16 {
        let block = BlockId(ANVIL.0 + damage);
        debug_assert_eq!(anvil_damage(block), Some(damage as u8));
        // facing=east gira o eixo longo do modelo para X, igual à
        // nossa caixa de colisão (sem estado de direção nosso).
        push(
            block,
            ["anvil", "chipped_anvil", "damaged_anvil"][damage as usize],
            vec![("facing", "east")],
        );
    }
    // Composteira com composto em nível médio (não temos nível;
    // a forma própria já desenhava composto assentado dentro).
    push(COMPOSTER, "composter", vec![("level", "4")]);
    // facing=east: disco largo em X, igual à nossa colisão.
    push(GRINDSTONE, "grindstone", vec![("face", "floor"), ("facing", "east")]);
    push(LECTERN, "lectern", vec![("facing", "north"), ("has_book", "true"), ("powered", "false")]);
    push(
        BREWING_STAND,
        "brewing_stand",
        vec![("has_bottle_0", "false"), ("has_bottle_1", "false"), ("has_bottle_2", "false")],
    );
    push(HOPPER, "hopper", vec![("facing", "down"), ("enabled", "true")]);
    #[cfg(feature="qa-common-hopper-oriented-block")]
    for (i,name) in ["north","south","east","west"].into_iter().enumerate(){
        push(BlockId(4190+i as u16),"hopper",vec![("facing",name),("enabled","true")]);
    }

    push(CAULDRON, "cauldron", vec![]);
    push(CAULDRON_WATER, "water_cauldron", vec![("level", "3")]);
    push(CAULDRON_WATER_1, "water_cauldron", vec![("level", "1")]);
    push(CAULDRON_WATER_2, "water_cauldron", vec![("level", "2")]);
    push(BEACON, "beacon", vec![]);
    push(FARMLAND, "farmland", vec![("moisture", "7")]);
    push(DIRT_PATH, "dirt_path", vec![]);
    push(SNOW_LAYER, "snow", vec![("layers", "1")]);
    push(CACTUS, "cactus", vec![]);
    push(DRAGON_EGG, "dragon_egg", vec![]);
    push(CHORUS_FLOWER, "chorus_flower", vec![("age", "0")]);
    push(FINAL_FRAME, "end_portal_frame", vec![("eye", "false"), ("facing", "south")]);
    push(FINAL_FRAME_EYE, "end_portal_frame", vec![("eye", "true"), ("facing", "south")]);
    push(PORTAL_X, "nether_portal", vec![("axis", "x")]);
    push(PORTAL_Z, "nether_portal", vec![("axis", "z")]);

    // Blocos faltantes (v12). Cerca/muro: multipart com tudo
    // desconectado dá só o poste; os braços são bakeados à parte
    // (`connector_arms`). Muro com `up=true` mantém o poste sempre
    // (a nossa forma própria também tem poste sempre).
    push(
        OAK_FENCE,
        "oak_fence",
        vec![
            ("east", "false"),
            ("north", "false"),
            ("south", "false"),
            ("west", "false"),
        ],
    );
    push(
        COBBLESTONE_WALL,
        "cobblestone_wall",
        vec![
            ("east", "none"),
            ("north", "none"),
            ("south", "none"),
            ("up", "true"),
            ("west", "none"),
        ],
    );
    // Portão: direção/aberto nossos; `in_wall` falso (não temos o
    // estado de portão rebaixado em muro).
    for id in 245..253u16 {
        let block = BlockId(id);
        let (open, facing) = gate_info(block).expect("portao");
        push(
            block,
            "oak_fence_gate",
            vec![
                ("facing", facing_name(facing)),
                ("in_wall", "false"),
                ("open", if open { "true" } else { "false" }),
            ],
        );
    }
    // Alçapão: a nossa direção é a borda da dobradiça; no vanilla
    // `facing` é o lado oposto (o painel aberto fica contra a
    // borda contrária ao facing) — daí o inverso, igual à porta.
    for id in 253..269u16 {
        let block = BlockId(id);
        let (top, open, facing) = trapdoor_info(block).expect("alcapao");
        push(
            block,
            "oak_trapdoor",
            vec![
                ("facing", facing_name(facing ^ 1)),
                ("half", if top { "top" } else { "bottom" }),
                ("open", if open { "true" } else { "false" }),
            ],
        );
    }
    // Vela: quantidade/acesa no blockstate; a cor tinge no meshing
    // (mapa por posicao), entao o modelo e o da vela sem cor.
    for count in 1..=4u8 {
        for lit in [false, true] {
            push(crate::vela_corda::candle_block(count, lit), "candle", vec![
                ("candles", match count { 1 => "1", 2 => "2", 3 => "3", _ => "4" }),
                ("lit", if lit { "true" } else { "false" }),
                ("waterlogged", "false"),
            ]);
        }
    }
    // Flores novas: modelo cruzado do arquivo local.
    for (i, flor) in crate::vela_corda::FLOWERS.iter().enumerate() {
        push(crate::vela_corda::flower_block(i), flor.asset_id, vec![]);
    }
    push(LANTERN, "lantern", vec![("hanging", "false")]);
    push(LANTERN_HANGING, "lantern", vec![("hanging", "true")]);
    // Trilho base norte-sul; as outras formas vêm de `rail_shapes`.
    push(RAIL, "rail", vec![("shape", "north_south")]);

    // Jardim pálido completo (jardim_palido): mesmos estados das
    // famílias de carvalho, com os nomes pálidos/resina. Cerca e
    // muro de resina ficam no fallback procedural de propósito: os
    // braços bakeados são os da cerca de carvalho/muro de pedregulho
    // e misturariam textura; poste+braços próprios usam o tile certo.
    {
        use crate::jardim_palido as jp;
        for (id, axis) in [(jp::PALE_LOG_X, "x"), (jp::PALE_LOG_Z, "z")] {
            push(id, "pale_oak_log", vec![("axis", axis)]);
        }
        for axis in 0..3u8 {
            push(
                jp::log_block(true, axis),
                "stripped_pale_oak_log",
                vec![("axis", ["x", "y", "z"][axis as usize])],
            );
        }
        for id in jp::DOOR_FIRST.0..jp::DOOR_FIRST.0 + 16 {
            let block = BlockId(id);
            let (upper, open, facing) = door_info(block).expect("porta palida");
            push(
                block,
                "pale_oak_door",
                vec![
                    ("facing", facing_name(facing ^ 1)),
                    ("half", if upper { "upper" } else { "lower" }),
                    ("hinge", "left"),
                    ("open", if open { "true" } else { "false" }),
                    ("powered", "false"),
                ],
            );
        }
        for (block, name, kind) in [
            (jp::slab(0), "pale_oak_slab", "bottom"),
            (jp::slab(1), "pale_oak_slab", "top"),
            (jp::resin_brick_slab(0), "resin_brick_slab", "bottom"),
            (jp::resin_brick_slab(1), "resin_brick_slab", "top"),
        ] {
            push(block, name, vec![("type", kind)]);
        }
        for facing in 0..4u8 {
            for (block, name) in [
                (jp::stairs(facing), "pale_oak_stairs"),
                (jp::resin_brick_stairs(facing), "resin_brick_stairs"),
            ] {
                push(
                    block,
                    name,
                    vec![
                        ("facing", facing_name(facing)),
                        ("half", "bottom"),
                        ("shape", "straight"),
                    ],
                );
            }
        }
        for id in jp::GATE_CLOSED_FIRST.0..jp::GATE_OPEN_FIRST.0 + 4 {
            let block = BlockId(id);
            let (open, facing) = gate_info(block).expect("portao palido");
            push(
                block,
                "pale_oak_fence_gate",
                vec![
                    ("facing", facing_name(facing)),
                    ("in_wall", "false"),
                    ("open", if open { "true" } else { "false" }),
                ],
            );
        }
        for id in jp::TRAPDOOR_FIRST.0..jp::TRAPDOOR_FIRST.0 + 16 {
            let block = BlockId(id);
            let (top, open, facing) = trapdoor_info(block).expect("alcapao palido");
            push(
                block,
                "pale_oak_trapdoor",
                vec![
                    ("facing", facing_name(facing ^ 1)),
                    ("half", if top { "top" } else { "bottom" }),
                    ("open", if open { "true" } else { "false" }),
                ],
            );
        }
        push(jp::BUTTON_OFF, "pale_oak_button", vec![("face", "floor"), ("facing", "north"), ("powered", "false")]);
        push(jp::BUTTON_ON, "pale_oak_button", vec![("face", "floor"), ("facing", "north"), ("powered", "true")]);
        push(jp::PLATE_OFF, "pale_oak_pressure_plate", vec![("powered", "false")]);
        push(jp::PLATE_ON, "pale_oak_pressure_plate", vec![("powered", "true")]);
        // Aglomerado de uma face só: multiface com a face do apoio.
        for dir in 0..6u8 {
            let face = ["north", "south", "east", "west", "up", "down"][dir as usize];
            let mut state: Vec<(&'static str, &'static str)> = ["north", "south", "east", "west", "up", "down"]
                .into_iter()
                .map(|f| (f, if f == face { "true" } else { "false" }))
                .collect();
            state.push(("waterlogged", "false"));
            push(jp::resin_clump(dir), "resin_clump", state);
        }
        push(jp::HANGING_MOSS, "pale_hanging_moss", vec![("tip", "false")]);
        push(jp::MOSS_CARPET, "pale_moss_carpet", vec![]);
        push(jp::EYEBLOSSOM_CLOSED, "closed_eyeblossom", vec![]);
        push(jp::EYEBLOSSOM_OPEN, "open_eyeblossom", vec![]);
        push(jp::SAPLING, "pale_oak_sapling", vec![]);
    }

    out
}

/// Blocos não-cubo nossos fora do mapa, com o motivo — para o log e
/// para o relatório de cobertura não esconder fallback. (Cubos
/// comuns não entram: greedy é o caminho certo deles.)
pub fn known_fallbacks() -> Vec<(BlockId, &'static str)> {
    let mut out = vec![
        (CHEST, "modelo de entidade no vanilla (sem elements)"),
        (WITHER_SKULL, "modelo de entidade no vanilla (sem elements)"),
        (FINAL_PORTAL, "modelo de entidade no vanilla (sem elements)"),
        (END_CRYSTAL, "entidade no vanilla, sem modelo de bloco"),
        (CHORUS_STEM, "multipart por vizinho do coro (flor converte)"),
    ];
    for facing in 0..4 {
        out.push((bed_block(false, facing), "modelo de entidade no vanilla (sem elements)"));
        out.push((bed_block(true, facing), "modelo de entidade no vanilla (sem elements)"));
    }
    out
}

// ------------------------------------------------------------------
// Resolução de modelo (parent, texturas, elements)
// ------------------------------------------------------------------

/// Modelo já resolvido: elements da folha da cadeia + texturas
/// mescladas (filho vence pai) + ambientocclusion efetivo.
struct ResolvedModel {
    elements: Vec<Json>,
    textures: HashMap<String, String>,
    /// `ambientocclusion` efetivo do modelo. Hoje o meshing de
    /// formas não aplica AO por vértice (igual às caixas próprias);
    /// o valor fica resolvido para quando o AO de quad arbitrário
    /// entrar, sem mudar a conversão.
    #[allow(dead_code)]
    ambient_occlusion: bool,
}

const MAX_PARENT_DEPTH: usize = 16;
const MAX_ELEMENTS: usize = 128;
const MAX_QUADS_PER_BLOCK: usize = 512;

/// Normaliza referência de modelo/textura: tira namespace
/// (`minecraft:`) — só aceitamos o namespace vanilla; outro
/// namespace é conversão incompleta (fallback), nunca chute.
fn strip_namespace(reference: &str) -> Option<&str> {
    match reference.split_once(':') {
        Some(("minecraft", rest)) => Some(rest),
        Some(_) => None,
        None => Some(reference),
    }
}

/// Resolve a cadeia de `parent` a partir dos modelos crus
/// (chave = caminho sem namespace, ex. `block/oak_stairs`).
/// `overrides` são texturas injetadas pelo chamador (o fio de
/// redstone referencia `#line`, que o vanilla injeta por código).
fn resolve_model(
    models: &HashMap<String, Json>,
    reference: &str,
    overrides: &HashMap<String, String>,
) -> Result<ResolvedModel, String> {
    let mut chain: Vec<&Json> = Vec::new();
    let mut current = strip_namespace(reference)
        .ok_or_else(|| format!("namespace nao suportado em {reference}"))?
        .to_string();
    loop {
        if chain.len() >= MAX_PARENT_DEPTH {
            return Err(format!("cadeia de parent longa demais em {reference}"));
        }
        let json = models
            .get(&current)
            .ok_or_else(|| format!("modelo {current} nao encontrado"))?;
        chain.push(json);
        match json.get("parent").and_then(Json::as_str) {
            Some(parent) => {
                current = strip_namespace(parent)
                    .ok_or_else(|| format!("namespace nao suportado em {parent}"))?
                    .to_string();
            }
            None => break,
        }
    }
    // Texturas: pai primeiro, filho sobrescreve. Elements: o mais
    // próximo da folha que tiver (filho sem elements herda do pai).
    let mut textures: HashMap<String, String> = HashMap::new();
    let mut elements: Option<Vec<Json>> = None;
    let mut ambient_occlusion = true;
    for json in chain.iter().rev() {
        if let Some(obj) = json.get("textures").and_then(Json::as_obj) {
            for (key, value) in obj {
                if let Some(value) = value.as_str() {
                    textures.insert(key.clone(), value.to_string());
                }
            }
        }
        if let Some(ao) = json.get("ambientocclusion") {
            if let Json::Bool(value) = ao {
                ambient_occlusion = *value;
            }
        }
    }
    for json in chain.iter() {
        if let Some(arr) = json.get("elements").and_then(Json::as_arr) {
            elements = Some(arr.to_vec());
            break;
        }
    }
    for (key, value) in overrides {
        textures.insert(key.clone(), value.clone());
    }
    let elements = elements.ok_or_else(|| format!("modelo {reference} sem elements"))?;
    if elements.is_empty() {
        return Err(format!("modelo {reference} sem elements (entidade no vanilla)"));
    }
    if elements.len() > MAX_ELEMENTS {
        return Err(format!("modelo {reference} com elements demais"));
    }
    Ok(ResolvedModel { elements, textures, ambient_occlusion })
}

/// Resolve variável de textura (`#all` -> `#side` -> caminho final),
/// com teto de saltos e detecção de ciclo.
fn resolve_texture(textures: &HashMap<String, String>, reference: &str) -> Result<String, String> {
    let mut current = reference.to_string();
    for _ in 0..16 {
        if let Some(variable) = current.strip_prefix('#') {
            current = textures
                .get(variable)
                .cloned()
                .ok_or_else(|| format!("variavel de textura #{variable} nao definida"))?;
        } else {
            let path = strip_namespace(&current)
                .ok_or_else(|| format!("namespace nao suportado em {current}"))?;
            return Ok(path.to_string());
        }
    }
    Err(format!("ciclo de variavel de textura em {reference}"))
}

fn json_f32(value: Option<&Json>) -> Option<f32> {
    match value {
        Some(Json::Num(n)) if n.is_finite() => Some(*n as f32),
        _ => None,
    }
}

fn json_vec3(value: Option<&Json>) -> Option<[f32; 3]> {
    let arr = value?.as_arr()?;
    if arr.len() != 3 {
        return None;
    }
    Some([
        json_f32(arr.first())?,
        json_f32(arr.get(1))?,
        json_f32(arr.get(2))?,
    ])
}

/// Direção nomeada -> (eixo, sinal).
fn direction(name: &str) -> Option<(usize, i32)> {
    Some(match name {
        "west" => (0, -1),
        "east" => (0, 1),
        "down" => (1, -1),
        "up" => (1, 1),
        "north" => (2, -1),
        "south" => (2, 1),
        _ => return None,
    })
}

fn shade_for_normal(normal: [f32; 3], shade: bool) -> f32 {
    if !shade {
        return 1.0;
    }
    // Mesmo sombreamento direcional do meshing de caixas:
    // topo 1,0 / fundo 0,55 / x 0,80 / z 0,68; diagonal interpola
    // pelos pesos quadrados dos componentes (planta cruzada tem
    // shade:false, então isto é para alavanca/atril e afins).
    let weights = [
        normal[0] * normal[0],
        normal[1] * normal[1],
        normal[2] * normal[2],
    ];
    let y_shade = if normal[1] >= 0.0 { 1.0 } else { 0.55 };
    weights[0] * 0.80 + weights[1] * y_shade + weights[2] * 0.68
}

/// Rotaciona ponto ao redor de um eixo (graus, regra da mão direita
/// no sistema x=leste, y=cima, z=sul).
pub(crate) fn rotate_axis(point: [f32; 3], origin: [f32; 3], axis: usize, degrees: f32) -> [f32; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let p = [
        point[0] - origin[0],
        point[1] - origin[1],
        point[2] - origin[2],
    ];
    let rotated = match axis {
        0 => [p[0], p[1] * cos - p[2] * sin, p[1] * sin + p[2] * cos],
        1 => [p[0] * cos + p[2] * sin, p[1], -p[0] * sin + p[2] * cos],
        _ => [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos, p[2]],
    };
    [
        rotated[0] + origin[0],
        rotated[1] + origin[1],
        rotated[2] + origin[2],
    ]
}

/// Cantos + UV de uma face de element, antes de rotações.
/// Ordem CCW vista de fora, igual às caixas do meshing; o UV segue
/// a orientação vanilla de cada face (u/v por direção da face).
fn face_geometry(
    face: &str,
    from: [f32; 3],
    to: [f32; 3],
    uv: [f32; 4],
) -> Option<([[f32; 3]; 4], [[f32; 2]; 4])> {
    let (f, t) = (from, to);
    let (u1, v1, u2, v2) = (uv[0] / 16.0, uv[1] / 16.0, uv[2] / 16.0, uv[3] / 16.0);
    // Laterais: cantos [baixo-u1, baixo-u2, topo-u2, topo-u1].
    let side_uv = [[u1, v2], [u2, v2], [u2, v1], [u1, v1]];
    // Topo/fundo: cantos seguem (u,v) em volta do retângulo.
    let flat_uv = [[u1, v1], [u1, v2], [u2, v2], [u2, v1]];
    Some(match face {
        "up" => (
            [
                [f[0], t[1], f[2]],
                [f[0], t[1], t[2]],
                [t[0], t[1], t[2]],
                [t[0], t[1], f[2]],
            ],
            flat_uv,
        ),
        "down" => (
            [
                [f[0], f[1], t[2]],
                [f[0], f[1], f[2]],
                [t[0], f[1], f[2]],
                [t[0], f[1], t[2]],
            ],
            flat_uv,
        ),
        "north" => (
            [
                [t[0], f[1], f[2]],
                [f[0], f[1], f[2]],
                [f[0], t[1], f[2]],
                [t[0], t[1], f[2]],
            ],
            side_uv,
        ),
        "south" => (
            [
                [f[0], f[1], t[2]],
                [t[0], f[1], t[2]],
                [t[0], t[1], t[2]],
                [f[0], t[1], t[2]],
            ],
            side_uv,
        ),
        "west" => (
            [
                [f[0], f[1], f[2]],
                [f[0], f[1], t[2]],
                [f[0], t[1], t[2]],
                [f[0], t[1], f[2]],
            ],
            side_uv,
        ),
        "east" => (
            [
                [t[0], f[1], t[2]],
                [t[0], f[1], f[2]],
                [t[0], t[1], f[2]],
                [t[0], t[1], t[2]],
            ],
            side_uv,
        ),
        _ => return None,
    })
}

/// UV padrão vanilla quando a face não declara `uv` (recorte pela
/// posição do element, em 16 avos).
fn default_uv(face: &str, from: [f32; 3], to: [f32; 3]) -> [f32; 4] {
    let (f, t) = (from, to);
    match face {
        "up" => [f[0], f[2], t[0], t[2]],
        "down" => [f[0], 16.0 - t[2], t[0], 16.0 - f[2]],
        "north" => [16.0 - t[0], 16.0 - t[1], 16.0 - f[0], 16.0 - f[1]],
        "south" => [f[0], 16.0 - t[1], t[0], 16.0 - f[1]],
        "west" => [f[2], 16.0 - t[1], t[2], 16.0 - f[1]],
        _ => [16.0 - t[2], 16.0 - t[1], 16.0 - f[2], 16.0 - f[1]], // east
    }
}

/// Aplica rotação de UV da face (0/90/180/270) girando os pontos ao
/// redor do centro. Sentido conferido na prévia com o pacote real:
/// a faixa de madeira da lateral do pistão (topo da textura) tem
/// que ficar encostada na plataforma; com o sentido inverso ela
/// ia para o fundo. O mesmo sentido acerta o `uvlock` (contra-
/// rotação de `-y` no blockstate mantém a textura alinhada ao
/// mundo no topo da escada).
fn rotate_uv(uv: [[f32; 2]; 4], degrees: i32) -> [[f32; 2]; 4] {
    let steps = ((degrees % 360) + 360) % 360 / 90;
    let mut out = uv;
    for _ in 0..steps {
        for point in out.iter_mut() {
            // (u, v) -> (v, 1-u) ao redor de (0.5, 0.5), v para baixo.
            *point = [point[1], 1.0 - point[0]];
        }
    }
    out
}

/// Converte os elements resolvidos em quads bakeados (sem rotação
/// de blockstate ainda). Erro = conversão incompleta (fallback).
fn elements_to_quads(model: &ResolvedModel) -> Result<Vec<BakedQuad>, String> {
    elements_to_quads_with(model, tile_for_texture_path, false)
}

fn elements_to_quads_with(
    model: &ResolvedModel,
    mut texture_index: impl FnMut(&str) -> Option<u16>,
    inventory: bool,
) -> Result<Vec<BakedQuad>, String> {
    let mut quads = Vec::new();
    for element in &model.elements {
        let from = json_vec3(element.get("from")).ok_or("element sem from valido")?;
        let to = json_vec3(element.get("to")).ok_or("element sem to valido")?;
        if from.iter().chain(to.iter()).any(|v| !(-32.0..=48.0).contains(v)) {
            return Err("element fora da faixa esperada".into());
        }
        let shade = match element.get("shade") {
            Some(Json::Bool(value)) => *value,
            _ => true,
        };
        // Rotação do element (alavanca, planta cruzada, atril...).
        let rotation = element.get("rotation").and_then(|rot| {
            let origin = json_vec3(rot.get("origin"))?;
            let axis = match rot.get("axis").and_then(Json::as_str)? {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                _ => return None,
            };
            let angle = json_f32(rot.get("angle"))?;
            let rescale = matches!(rot.get("rescale"), Some(Json::Bool(true)));
            Some((origin, axis, angle, rescale))
        });
        if element.get("rotation").is_some() && rotation.is_none() {
            return Err("rotacao de element invalida".into());
        }
        let faces = element
            .get("faces")
            .and_then(Json::as_obj)
            .ok_or("element sem faces")?;
        for (face_name, face) in faces {
            let (axis, sign) = direction(face_name)
                .ok_or_else(|| format!("face desconhecida {face_name}"))?;
            let texture_ref = face
                .get("texture")
                .and_then(Json::as_str)
                .ok_or("face sem texture")?;
            let texture_path = resolve_texture(&model.textures, texture_ref)?;
            let tile = texture_index(&texture_path)
                .ok_or_else(|| format!("textura {texture_path} sem tile nosso"))?;
            let uv = match face.get("uv").and_then(Json::as_arr) {
                Some(arr) if arr.len() == 4 => {
                    let mut values = [0.0f32; 4];
                    for (i, value) in arr.iter().enumerate() {
                        values[i] = json_f32(Some(value)).ok_or("uv invalido")?;
                    }
                    values
                }
                Some(_) => return Err("uv com tamanho invalido".into()),
                None => default_uv(face_name, from, to),
            };
            let (mut corners, mut uvs) =
                face_geometry(face_name, from, to, uv).ok_or("face invalida")?;
            let uv_rotation = json_f32(face.get("rotation")).unwrap_or(0.0) as i32;
            if uv_rotation % 90 != 0 {
                return Err("rotacao de uv nao multipla de 90".into());
            }
            if inventory {
                uvs.rotate_left((uv_rotation.rem_euclid(360) / 90) as usize);
            } else {
                uvs = rotate_uv(uvs, uv_rotation);
            }
            let mut normal = [0.0f32; 3];
            normal[axis] = sign as f32;
            // Cullface só vale sem rotação de element (com rotação a
            // face sai do plano da célula; desenhar sempre é seguro).
            let mut cull = if rotation.is_none() {
                match face.get("cullface").and_then(Json::as_str) {
                    Some(name) => Some(
                        direction(name)
                            .ok_or_else(|| format!("cullface desconhecida {name}"))?,
                    ),
                    None => None,
                }
            } else {
                None
            };
            if let Some((origin, rot_axis, angle, rescale)) = rotation {
                let origin = [origin[0] / 16.0, origin[1] / 16.0, origin[2] / 16.0];
                let scale = if rescale {
                    let cos = angle.to_radians().cos();
                    if cos.abs() < 0.2 {
                        return Err("rescale com angulo extremo".into());
                    }
                    1.0 / cos
                } else {
                    1.0
                };
                let transform = |point: [f32; 3]| -> [f32; 3] {
                    let mut p = point;
                    if rescale {
                        for a in 0..3 {
                            if a != rot_axis {
                                p[a] = origin[a] + (p[a] - origin[a]) * scale;
                            }
                        }
                    }
                    rotate_axis(p, origin, rot_axis, angle)
                };
                for corner in corners.iter_mut() {
                    *corner = transform([
                        corner[0] / 16.0,
                        corner[1] / 16.0,
                        corner[2] / 16.0,
                    ]);
                }
                normal = rotate_axis(normal, [0.0; 3], rot_axis, angle);
                cull = None;
            } else {
                for corner in corners.iter_mut() {
                    *corner = [corner[0] / 16.0, corner[1] / 16.0, corner[2] / 16.0];
                }
            }
            let _ = cull;
            quads.push(BakedQuad {
                corners,
                uv: uvs,
                tile,
                normal,
                shade: shade_for_normal(normal, shade),
                cull,
                tinted: face.get("tintindex").is_some(),
                unshaded: !shade,
            });
            if quads.len() > MAX_QUADS_PER_BLOCK {
                return Err("quads demais para um bloco".into());
            }
        }
    }
    if quads.is_empty() {
        return Err("modelo sem nenhum quad".into());
    }
    Ok(quads)
}

/// GUI effective (rotation, translation, scale) + geometry. The desktop
/// renderer supplies a private index of source PNGs, not world-atlas tiles.
pub(crate) fn inventory_geometry(
    models: &HashMap<String, Json>,
    reference: &str,
    texture_index: impl FnMut(&str) -> Option<u16>,
) -> Option<(Vec<BakedQuad>, [[f32; 3]; 3])> {
    let model = resolve_model(models, reference, &HashMap::new()).ok()?;
    let mut gui = [[0.; 3], [0.; 3], [1.; 3]];
    let mut current = reference;
    for _ in 0..MAX_PARENT_DEPTH {
        let json = models.get(strip_namespace(current)?)?;
        if let Some(display) = json.get("display").and_then(|v| v.get("gui")) {
            for (i, key) in ["rotation", "translation", "scale"].into_iter().enumerate() {
                if let Some(v) = display.get(key) {
                    let vec = json_vec3(Some(v))?;
                    if !vec.iter().all(|v| v.is_finite()) { return None; }
                    gui[i] = match i {
                        1 => vec.map(|n| n.clamp(-80.,80.)/16.),
                        2 => vec.map(|n| n.clamp(-4.,4.)),
                        _ => vec,
                    };
                }
            }
            break;
        }
        match json.get("parent").and_then(Json::as_str) {
            Some(parent) => current = parent,
            None => break,
        }
    }
    Some((elements_to_quads_with(&model, texture_index, true).ok()?, gui))
}

/// Aplica rotação de blockstate (x/y em múltiplos de 90 ao redor do
/// centro da célula) aos quads. `uvlock` contra-gira o UV das faces
/// de topo/fundo na rotação Y, para a textura ficar alinhada ao
/// mundo (escada de tábuas não gira o desenho com a direção).
fn apply_blockstate_rotation(quads: &mut [BakedQuad], x_deg: i32, y_deg: i32, uvlock: bool) {
    if x_deg % 90 != 0 || y_deg % 90 != 0 {
        return;
    }
    let center = [0.5, 0.5, 0.5];
    for quad in quads.iter_mut() {
        let was_flat = quad.normal[1].abs() > 0.99;
        for corner in quad.corners.iter_mut() {
            let mut p = *corner;
            if y_deg != 0 {
                // Blockstate Y do vanilla gira no sentido horário
                // visto de cima (facing east = modelo norte girado
                // 90): no nosso sistema (z sul) é ângulo negativo
                // na regra da mão direita ao redor de +y... conferir:
                // modelo da escada tem o degrau alto em +x (leste) e
                // facing=east é y=0; facing=south é y=90 e o degrau
                // tem que ir para +z (sul): rotação de +x para +z
                // ao redor de y é -90 na mão direita. Logo, -y_deg.
                p = rotate_axis(p, center, 1, -y_deg as f32);
            }
            if x_deg != 0 {
                p = rotate_axis(p, center, 0, x_deg as f32);
            }
            *corner = p;
        }
        let mut normal = quad.normal;
        if y_deg != 0 {
            normal = rotate_axis(normal, [0.0; 3], 1, -y_deg as f32);
        }
        if x_deg != 0 {
            normal = rotate_axis(normal, [0.0; 3], 0, x_deg as f32);
        }
        quad.normal = normal;
        quad.shade = shade_for_normal(normal, !quad.unshaded);
        if let Some((axis, sign)) = quad.cull {
            let mut dir = [0.0f32; 3];
            dir[axis] = sign as f32;
            if y_deg != 0 {
                dir = rotate_axis(dir, [0.0; 3], 1, -y_deg as f32);
            }
            if x_deg != 0 {
                dir = rotate_axis(dir, [0.0; 3], 0, x_deg as f32);
            }
            // Só mantém cull se continuar alinhado a um eixo.
            let mut found = None;
            for a in 0..3 {
                if dir[a].abs() > 0.99 {
                    found = Some((a, if dir[a] > 0.0 { 1 } else { -1 }));
                }
            }
            quad.cull = found;
        }
        if uvlock && y_deg != 0 && was_flat {
            quad.uv = rotate_uv(quad.uv, -y_deg);
        }
    }
}

// ------------------------------------------------------------------
// Blockstate (variants / multipart)
// ------------------------------------------------------------------

/// Uma aplicação de modelo do blockstate já escolhida.
struct AppliedModel {
    model: String,
    x: i32,
    y: i32,
    uvlock: bool,
}

fn parse_applied(json: &Json) -> Result<AppliedModel, String> {
    // Variante pode ser lista ponderada (caminho de terra gira
    // aleatório): pegamos a primeira — determinístico, sem sorteio
    // por posição no meshing.
    let json = match json {
        Json::Arr(items) => items.first().ok_or("variante vazia")?,
        other => other,
    };
    let model = json
        .get("model")
        .and_then(Json::as_str)
        .ok_or("aplicacao sem model")?
        .to_string();
    Ok(AppliedModel {
        model,
        x: json_f32(json.get("x")).unwrap_or(0.0) as i32,
        y: json_f32(json.get("y")).unwrap_or(0.0) as i32,
        uvlock: matches!(json.get("uvlock"), Some(Json::Bool(true))),
    })
}

/// Condição `when` do multipart: objeto de propriedades (AND),
/// `OR`/`AND` com lista, valores com alternativas `a|b`.
fn when_matches(when: &Json, state: &HashMap<&str, &str>) -> bool {
    let Some(obj) = when.as_obj() else {
        return false;
    };
    for (key, value) in obj {
        match key.as_str() {
            "OR" => {
                let Some(items) = value.as_arr() else { return false };
                if !items.iter().any(|item| when_matches(item, state)) {
                    return false;
                }
            }
            "AND" => {
                let Some(items) = value.as_arr() else { return false };
                if !items.iter().all(|item| when_matches(item, state)) {
                    return false;
                }
            }
            property => {
                let Some(expected) = value.as_str() else { return false };
                let Some(actual) = state.get(property) else {
                    return false;
                };
                if !expected.split('|').any(|option| option == *actual) {
                    return false;
                }
            }
        }
    }
    true
}

/// Escolhe as aplicações do blockstate para o estado dado.
fn select_applied(
    blockstate: &Json,
    state: &[(&str, &str)],
) -> Result<Vec<AppliedModel>, String> {
    let state_map: HashMap<&str, &str> = state.iter().copied().collect();
    if let Some(variants) = blockstate.get("variants").and_then(Json::as_obj) {
        // Chave "prop=valor,prop=valor" (ordem alfabética no arquivo,
        // mas casamos por conjunto, não por string montada).
        // Melhor casamento: variante cujas propriedades todas batem
        // com o estado declarado, preferindo a mais específica
        // (mais propriedades) — sem exigir propriedade que o nosso
        // bloco não tem.
        let mut best: Option<(usize, &Json)> = None;
        for (key, value) in variants {
            if key.is_empty() {
                if best.is_none() {
                    best = Some((0, value));
                }
                continue;
            }
            let pairs: Vec<&str> = key.split(',').collect();
            let matches = pairs.iter().all(|pair| {
                let Some((property, expected)) = pair.split_once('=') else {
                    return false;
                };
                state_map.get(property) == Some(&expected)
            });
            if matches && best.map(|(score, _)| pairs.len() > score).unwrap_or(true) {
                best = Some((pairs.len(), value));
            }
        }
        if let Some((_, value)) = best {
            return Ok(vec![parse_applied(value)?]);
        }
        return Err("nenhuma variante casa com o estado".into());
    }
    if let Some(parts) = blockstate.get("multipart").and_then(Json::as_arr) {
        let mut applied = Vec::new();
        for part in parts {
            let applies = match part.get("when") {
                None => true,
                Some(when) => when_matches(when, &state_map),
            };
            if applies {
                let apply = part.get("apply").ok_or("multipart sem apply")?;
                applied.push(parse_applied(apply)?);
            }
        }
        if applied.is_empty() {
            return Err("multipart sem nenhuma parte aplicavel".into());
        }
        return Ok(applied);
    }
    Err("blockstate sem variants nem multipart".into())
}

// ------------------------------------------------------------------
// Bake completo a partir dos arquivos crus
// ------------------------------------------------------------------

/// Modelos que o fallback de inventário precisa ler da mesma fonte
/// local, reaproveitando a seleção dos estados feita pelo mundo.
pub(crate) fn inventory_block_references(blockstate: &Json, state: &[(&str, &str)])
    -> Option<Vec<String>>
{
    Some(select_applied(blockstate,state).ok()?.into_iter().map(|a| a.model).collect())
}

pub(crate) fn inventory_block_geometry(
    blockstate: &Json, state: &[(&str, &str)], models: &HashMap<String, Json>,
    mut tile: impl FnMut(&str) -> Option<u16>,
) -> Option<Vec<BakedQuad>> {
    let overrides = HashMap::new();
    let mut quads = Vec::new();
    for application in select_applied(blockstate,state).ok()? {
        let model = resolve_model(models,&application.model,&overrides).ok()?;
        let mut part = elements_to_quads_with(&model,&mut tile,false).ok()?;
        apply_blockstate_rotation(&mut part,application.x,application.y,application.uvlock);
        quads.extend(part);
        if quads.len() > MAX_QUADS_PER_BLOCK { return None; }
    }
    (!quads.is_empty()).then_some(quads)
}

/// Nomes de blockstate/modelo de que o bake precisa, para a leitura
/// da fonte extrair só o necessário (não os 3.894 modelos).
/// Devolve (blockstates, modelos-semente): os pais são descobertos
/// durante o bake e pedidos via `bake_models` com o mapa completo
/// dos que a fonte tiver — ver `vanilla_data.rs`, que extrai todos
/// os `models/block/*.json` referenciáveis por nome conhecido e os
/// pais iterativamente.
pub fn needed_blockstates() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = block_mappings().iter().map(|m| m.blockstate).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// Modelos dedicados dos dois itens no Java 1.21.1. O bloco colocado
/// carrega multipart por vizinho e não substitui estes modelos.
pub(crate) const CONNECTOR_DROP_MODELS: [&str; 2] = ["item/oak_fence", "item/cobblestone_wall"];
pub(crate) const ITEM_FRAME_MODEL:&str="block/item_frame";
pub(crate) const GLOW_FRAME_MODEL:&str="block/glow_item_frame";
pub(crate) const MAX_CONNECTOR_DROP_QUADS: usize = 36;

/// Bakeia todos os blocos do mapa a partir dos JSON crus:
/// `blockstates` por nome (`oak_door`), `models` por caminho
/// (`block/oak_door_bottom_left`). Puro e testável com fixtures.
pub fn bake_models(
    blockstates: &HashMap<String, Json>,
    models: &HashMap<String, Json>,
    registry_len: usize,
) -> ModelBake {
    let mappings = block_mappings();
    let mut bake = ModelBake {
        by_block: vec![None; registry_len.max(256)],
        mapped: mappings.len(),
        files_read: blockstates.len() + models.len(),
        ..ModelBake::default()
    };
    let no_overrides: HashMap<String, String> = HashMap::new();
    // Cache por (blockstate, estado): fio 16 potências e porta
    // repetem o mesmo bake; quads são clonados (baratos, uma vez).
    let mut cache: HashMap<String, Result<Vec<BakedQuad>, String>> = HashMap::new();
    for mapping in &mappings {
        let cache_key = format!(
            "{}|{}",
            mapping.blockstate,
            mapping
                .state
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        let result = cache.entry(cache_key).or_insert_with(|| {
            let blockstate = blockstates
                .get(mapping.blockstate)
                .ok_or_else(|| format!("blockstate {} nao encontrado", mapping.blockstate))?;
            let applied = select_applied(blockstate, &mapping.state)?;
            let mut quads = Vec::new();
            for application in applied {
                let resolved = resolve_model(models, &application.model, &no_overrides)?;
                let mut part = elements_to_quads(&resolved)?;
                if matches!(mapping.blockstate,"chain"|"oak_log"|"stripped_oak_log"){
                    // Pillar/chain: inclina o eixo Y pelo X, e então
                    // orienta horizontal pelo Y. O caminho legado Y→X
                    // fazia axis=x (90,90) aparecer com o corpo em Z.
                    // Não mexemos nos modelos já aprovados de outros blocos.
                    apply_blockstate_rotation(&mut part,application.x,0,false);
                    apply_blockstate_rotation(&mut part,0,application.y,application.uvlock);
                }else{
                    apply_blockstate_rotation(&mut part, application.x, application.y, application.uvlock);
                }
                quads.extend(part);
            }
            if quads.len() > MAX_QUADS_PER_BLOCK {
                return Err("quads demais para um bloco".into());
            }
            Ok(quads)
        });
        match result {
            Ok(quads) => {
                bake.converted += 1;
                bake.quads_total += quads.len();
                if (mapping.block.0 as usize) < bake.by_block.len() {
                    bake.by_block[mapping.block.0 as usize] = Some(quads.clone());
                }
            }
            Err(reason) => {
                bake.fallback_reasons.push(format!(
                    "{} ({}): {reason}",
                    mapping.block.0, mapping.blockstate
                ));
            }
        }
    }
    #[cfg(feature="qa-composter-common-mesh")]
    if let Some(state)=blockstates.get("composter"){
        let rows:Option<Vec<_>>=(0..=8).map(|i|{
            let level=i.to_string();
            let q=inventory_block_geometry(state,&[("level",level.as_str())],models,|raw|{
                let path=raw.strip_prefix("minecraft:").unwrap_or(raw);
                tile_for_texture_path(path)
            })?;
            if q.iter().any(|r|r.tinted||r.corners.iter().flatten().chain(r.uv.iter().flatten()).any(|n|!n.is_finite()||!(-0.001..=1.001).contains(n))){return None;}
            Some(q)
        }).collect();
        if let Some(rows)=rows.filter(|r|r[8].iter().any(|q|q.tile==crate::texture::TILE_COMPOSTER_READY)
            &&(0..9).all(|i|(0..i).all(|j|r[i]!=r[j]))){
            bake.common_composter_levels=Some(rows);
        }else{bake.fallback_reasons.push("composteira: nove modelos locais incompletos; fallback por nível".into());}
    }
    // OPEN é uma variante visual, não um novo BlockId serializável.
    // Só aceitamos se o estado fechado também converteu; mantém os
    // critérios de culling/skip do cubo e fallback fechado.
    if let Some(state)=blockstates.get("barrel"){
        for i in 0..6 {
            let f=crate::barrel::Facing(i);
            if !bake.has_model(f.id()){continue;}
            let result=(||->Result<Vec<BakedQuad>,String>{
                let mut quads=Vec::new();
                for app in select_applied(state,&[("facing",f.name()),("open","true")])?{
                    let model=resolve_model(models,&app.model,&no_overrides)?;
                    let mut part=elements_to_quads(&model)?;
                    apply_blockstate_rotation(&mut part,app.x,app.y,app.uvlock);
                    quads.extend(part);
                }
                if quads.len()>MAX_QUADS_PER_BLOCK || !quads.iter().any(|q|q.tile==crate::texture::TILE_BARREL_OPEN){return Err("modelo aberto sem tampa local".into());}
                Ok(quads)
            })();
            if let Ok(quads)=result{bake.barrel_open[i as usize]=Some(quads);}
        }
    }
    // Braços do fio: modelo lateral do multipart, girado para cada
    // direção. `#line` é injetado (o vanilla faz isso por código).
    bake.wire_arms = bake_wire_arms(models).ok();
    // Braços de cerca/muro e formas do trilho. Se qualquer peça
    // faltar, o bloco inteiro cai no fallback procedural (poste
    // sem braço ou trilho só norte-sul seria regressão visual).
    bake.connector_arms = bake_connector_arms(models).ok();
    if bake.connector_arms.is_none() {
        for block in [OAK_FENCE, COBBLESTONE_WALL] {
            if let Some(entry) = bake.by_block.get_mut(block.0 as usize) {
                if entry.take().is_some() {
                    bake.converted -= 1;
                    bake.fallback_reasons
                        .push(format!("{}: braco lateral nao converteu", block.0));
                }
            }
        }
    }
    for (index, model) in CONNECTOR_DROP_MODELS.into_iter().enumerate() {
        if let Ok(baked) = resolve_model(models, model, &no_overrides)
            .and_then(|resolved| elements_to_quads(&resolved))
        {
            if !baked.is_empty() && baked.len() <= MAX_CONNECTOR_DROP_QUADS {
                bake.quads_total += baked.len();
                bake.connector_drops[index] = baked;
            }
        }
    }
    if let Ok(quads)=bake_item_frame(models){
        bake.quads_total+=quads.len();
        bake.item_frame=quads;
    }
    if let Ok(quads)=bake_frame_variant(models,GLOW_FRAME_MODEL,crate::texture::TILE_GLOW_FRAME_BACK){
        bake.quads_total+=quads.len();bake.glow_frame=quads;
    }
    bake.rail_shapes = blockstates
        .get("rail")
        .and_then(|blockstate| bake_rail_shapes(blockstate, models).ok());
    if bake.rail_shapes.is_none() {
        if let Some(entry) = bake.by_block.get_mut(RAIL.0 as usize) {
            if entry.take().is_some() {
                bake.converted -= 1;
                bake.fallback_reasons
                    .push(format!("{}: formas do trilho nao converteram", RAIL.0));
            }
        }
    }
    bake
}

/// Resolve a moldura inteira pelo parent local. O lado revestido de
/// couro identifica a normal para fora; não presume a orientação Z
/// do arquivo. Mantém UVs/medidas, mas centraliza no AABB da entidade.
fn bake_item_frame(models:&HashMap<String,Json>)->Result<Vec<BakedQuad>,String>{
    bake_frame_variant(models,ITEM_FRAME_MODEL,crate::texture::TILE_ITEM_FRAME_BACK)
}
fn bake_frame_variant(models:&HashMap<String,Json>,key:&str,back_tile:u16)->Result<Vec<BakedQuad>,String>{
    let resolved=resolve_model(models,key,&HashMap::new())?;
    let mut quads=elements_to_quads(&resolved)?;
    if quads.is_empty()||quads.len()>MAX_QUADS_PER_BLOCK{return Err("geometria de moldura inválida".into());}
    let mut min=[f32::INFINITY;3];let mut max=[f32::NEG_INFINITY;3];
    for q in &quads{
        for p in q.corners{
            for axis in 0..3{
                if !p[axis].is_finite(){return Err("vértice de moldura inválido".into());}
                min[axis]=min[axis].min(p[axis]);max[axis]=max[axis].max(p[axis]);
            }
        }
    }
    if max[0]-min[0]>1.0||max[1]-min[1]>1.0||max[2]-min[2]>0.25{
        return Err("moldura sem plano reconhecido".into());
    }
    let mut front=0.;let mut inset=f32::NEG_INFINITY;
    for q in quads.iter().filter(|q|q.tile==back_tile&&q.normal[2].abs()>0.99){
        let sign=q.normal[2].signum();
        let depth=if sign>0.{max[2]-q.corners[0][2]}else{q.corners[0][2]-min[2]};
        // Se a textura cobre ambos os lados, a frente é o fundo
        // recuado em relação ao aro, não a face externa do suporte.
        if depth>inset+1e-6{front=sign;inset=depth;}
        else if (depth-inset).abs()<=1e-6&&front!=sign{front=0.;}
    }
    if front==0.{return Err("sem face frontal inequívoca do couro".into());}
    let center_x=(min[0]+max[0])*0.5;let center_y=(min[1]+max[1])*0.5;
    let back=if front>0.{min[2]}else{max[2]};
    for q in &mut quads{
        for p in &mut q.corners{
            *p=[front*(p[0]-center_x),p[1]-center_y,front*(p[2]-back)-1./32.];
        }
        q.normal=[front*q.normal[0],q.normal[1],front*q.normal[2]];
    }
    Ok(quads)
}

/// Gira um modelo lateral (braço norte) para as 4 direções, na
/// ordem nossa (norte, sul, leste, oeste).
fn rotated_arms(base: &[BakedQuad]) -> [Vec<BakedQuad>; 4] {
    let mut arms: [Vec<BakedQuad>; 4] = Default::default();
    for (index, y_deg) in [0, 180, 90, 270].into_iter().enumerate() {
        let mut quads = base.to_vec();
        apply_blockstate_rotation(&mut quads, 0, y_deg, false);
        arms[index] = quads;
    }
    arms
}

fn bake_connector_arms(models: &HashMap<String, Json>) -> Result<ConnectorArms, String> {
    let no_overrides: HashMap<String, String> = HashMap::new();
    let fence = elements_to_quads(&resolve_model(models, "block/oak_fence_side", &no_overrides)?)?;
    let wall = elements_to_quads(&resolve_model(
        models,
        "block/cobblestone_wall_side",
        &no_overrides,
    )?)?;
    Ok(ConnectorArms {
        fence: rotated_arms(&fence),
        wall: rotated_arms(&wall),
    })
}

fn bake_rail_shapes(
    blockstate: &Json,
    models: &HashMap<String, Json>,
) -> Result<RailShapes, String> {
    let no_overrides: HashMap<String, String> = HashMap::new();
    let shape_quads = |shape: &str| -> Result<Vec<BakedQuad>, String> {
        let applied = select_applied(blockstate, &[("shape", shape)])?;
        let mut quads = Vec::new();
        for application in applied {
            let resolved = resolve_model(models, &application.model, &no_overrides)?;
            let mut part = elements_to_quads(&resolved)?;
            apply_blockstate_rotation(&mut part, application.x, application.y, application.uvlock);
            quads.extend(part);
        }
        Ok(quads)
    };
    Ok(RailShapes {
        east_west: shape_quads("east_west")?,
        curves: [
            shape_quads("north_east")?,
            shape_quads("south_east")?,
            shape_quads("south_west")?,
            shape_quads("north_west")?,
        ],
    })
}

fn bake_wire_arms(models: &HashMap<String, Json>) -> Result<WireArms, String> {
    let mut overrides = HashMap::new();
    overrides.insert("line".to_string(), "block/redstone_dust_line0".to_string());
    let resolved = resolve_model(models, "block/redstone_dust_side", &overrides)?;
    let base = elements_to_quads(&resolved)?;
    // O modelo lateral cobre a metade norte (z 0..8): braço norte é
    // ele mesmo; os outros giram ao redor do centro.
    let mut arms: [Vec<BakedQuad>; 4] = Default::default();
    for (index, y_deg) in [0, 180, 90, 270].into_iter().enumerate() {
        // Ordem nossa: norte, sul, leste, oeste. Girar o braço norte
        // para leste (+x) é y=90 no sentido do blockstate.
        let mut quads = base.clone();
        apply_blockstate_rotation(&mut quads, 0, y_deg, false);
        arms[index] = quads;
    }
    Ok(WireArms { arms })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Json {
        crate::vanilla_data::parse_json(text.as_bytes()).expect("json de teste")
    }

    #[test]
    fn parent_e_texturas_resolvem() {
        let mut models = HashMap::new();
        models.insert(
            "block/cube_all".to_string(),
            parse(r##"{"parent":"block/cube","textures":{"particle":"#all","down":"#all","up":"#all","north":"#all","east":"#all","south":"#all","west":"#all"}}"##),
        );
        models.insert(
            "block/cube".to_string(),
            parse(r##"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"down":{"texture":"#down","cullface":"down"},"up":{"texture":"#up","cullface":"up"},"north":{"texture":"#north","cullface":"north"},"south":{"texture":"#south","cullface":"south"},"west":{"texture":"#west","cullface":"west"},"east":{"texture":"#east","cullface":"east"}}}]}"##),
        );
        models.insert(
            "block/pedra".to_string(),
            parse(r##"{"parent":"block/cube_all","textures":{"all":"block/stone"}}"##),
        );
        let resolved = resolve_model(&models, "minecraft:block/pedra", &HashMap::new())
            .expect("resolve");
        let quads = elements_to_quads(&resolved).expect("quads");
        assert_eq!(quads.len(), 6);
        assert!(quads.iter().all(|q| q.tile == crate::texture::TILE_STONE));
        assert!(quads.iter().all(|q| q.cull.is_some()));
    }
}

#[cfg(test)]
mod frame_local_bake_test{
    use super::*;
    #[test]
    fn moldura_modelo_parent_local_preserva_medidas_uv_e_texturas(){
        let child=crate::vanilla_data::parse_json(br#"{"parent":"minecraft:block/fixture_frame","textures":{"wood":"minecraft:block/birch_planks","back":"minecraft:block/item_frame"}}"#).unwrap();
        // Fixture criada para este teste; não é o JSON da Mojang.
        let parent=crate::vanilla_data::parse_json(br##"{"elements":[{"from":[3,4,12],"to":[13,12,14],"faces":{"south":{"texture":"#back","uv":[2,3,12,11]},"north":{"texture":"#wood"}}}]}"##).unwrap();
        let mut models=HashMap::from([(ITEM_FRAME_MODEL.to_string(),child),("block/fixture_frame".into(),parent)]);
        let quads=bake_item_frame(&models).unwrap();
        assert_eq!(quads.len(),2);
        let front=quads.iter().find(|q|q.tile==crate::texture::TILE_ITEM_FRAME_BACK).unwrap();
        assert_eq!(front.normal,[0.,0.,1.]);
        assert!(front.corners.iter().all(|p|p[2]==0.09375));
        assert!(front.uv.iter().any(|uv|uv[0]==2./16.));
        assert!(front.uv.iter().any(|uv|uv[0]==12./16.));
        assert_eq!(quads.iter().filter(|q|q.tile==crate::texture::TILE_ITEM_FRAME_WOOD).count(),1);
        let bake=bake_models(&HashMap::new(),&models,0);
        assert_eq!(bake.item_frame(),Some(quads.as_slice()));
        models.remove("block/fixture_frame");
        assert!(bake_item_frame(&models).is_err());
        assert!(bake_models(&HashMap::new(),&models,0).item_frame().is_none());
        println!("GENERAL_FRAME_LOCAL_MODEL_OK quads=2 parent=1 uv=1 missing_fallback=1");
    }
}

#[cfg(test)]
mod glow_model_tests{
    use super::*;
    #[test]
    fn glow_and_normal_bake_same_parent_different_local_texture(){
        let parent=crate::vanilla_data::parse_json(br##"{"elements":[{"from":[3,4,12],"to":[13,12,14],"faces":{"south":{"texture":"#back","uv":[2,3,12,11]},"north":{"texture":"#wood"}}}]}"##).unwrap();
        let normal=crate::vanilla_data::parse_json(br#"{"parent":"minecraft:block/fixture_frame","textures":{"wood":"minecraft:block/birch_planks","back":"minecraft:block/item_frame"}}"#).unwrap();
        let glow=crate::vanilla_data::parse_json(br#"{"parent":"minecraft:block/fixture_frame","textures":{"wood":"minecraft:block/birch_planks","back":"minecraft:block/glow_item_frame"}}"#).unwrap();
        let models=HashMap::from([(ITEM_FRAME_MODEL.to_string(),normal),(GLOW_FRAME_MODEL.to_string(),glow),("block/fixture_frame".into(),parent)]);
        let baked=bake_models(&HashMap::new(),&models,0);
        let a=baked.item_frame().unwrap();let b=baked.glow_frame().unwrap();
        assert_eq!(a.len(),2);assert_eq!(b.len(),2);
        assert!(a.iter().zip(b).any(|(a,b)|a.tile!=b.tile));
        for (a,b) in a.iter().zip(b){assert_eq!(a.corners,b.corners);assert_eq!(a.uv,b.uv);}
        assert!(b.iter().any(|q|q.tile==crate::texture::TILE_GLOW_FRAME_BACK));
        println!("GLOW_FRAME_LOCAL_MODEL_OK parent=1 variants=2 quads=2 uv_equal=1");
    }
}

#[cfg(all(test,feature="qa-composter-common-mesh"))]
#[test]
fn common_composter_local_models_bake_all_or_fallback_without_new_ids(){
    use crate::texture::*;
    let fixture=crate::composter_local_catalog::tests::fixture();
    let mut models=HashMap::new();let mut states=HashMap::new();
    for (k,v) in fixture{
        if let Some(name)=k.strip_prefix("assets/minecraft/models/").and_then(|s|s.strip_suffix(".json")){
            let mapped=String::from_utf8(v).unwrap().replace("qa_side","composter_side").replace("qa_fill","composter_compost").replace("qa_ready","composter_ready");
            models.insert(name.to_string(),crate::vanilla_data::parse_json(mapped.as_bytes()).unwrap());
        }else if k=="assets/minecraft/blockstates/composter.json"{states.insert("composter".into(),crate::vanilla_data::parse_json(&v).unwrap());}
    }
    let baked=bake_models(&states,&models,200);
    assert_eq!(baked.composter_level(0).unwrap().len(),5);
    for level in 1..=8{
        let q=baked.composter_level(level).unwrap();assert_eq!(q.len(),6);
        assert_eq!(q.last().unwrap().tile,if level==8{TILE_COMPOSTER_READY}else{TILE_COMPOSTER_COMPOST});
    }
    assert_eq!(crate::texpack::tile_for_texture_path("block/composter_ready"),Some(TILE_COMPOSTER_READY));
    models.remove("block/qa_level_8");let missing=bake_models(&states,&models,200);
    assert!((0..=8).all(|l|missing.composter_level(l).is_none()));
    let atlas=crate::texture::generate_atlas();assert_eq!(atlas.len(),(crate::texture::atlas_layers()*TILE_SIZE*TILE_SIZE*4)as usize);
    println!("COMPOSTER_COMMON_MAPPED_MODEL_OK levels=9 distinct_ready=1 missing_level_fallback=1 append_only=1 startup_optional=1");
}
