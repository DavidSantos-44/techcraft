//! Bloco musical Java: 25 semitons, estado de energia e instrumento
//! derivado. QA isolada até confrontar o conjunto completo de instrumentos.
//! Referências: https://www.minecraft.net/en-us/article/block-week-note-block
//! e Yarn Java 1.21.1 NoteBlock / NoteBlockInstrument.
use crate::{block::{self,BlockId},math::IVec3,world::World,dimension::Dimension};

pub const FIRST:u16=833;
pub const LAST:u16=882;
pub const NOTES:u8=25;
pub const QA_SEED:u64=93101;
const MARKERS:[(IVec3,BlockId);3]=[
    (IVec3::new(1,143,1),block::DIAMOND_BLOCK),
    (IVec3::new(2,143,1),block::GOLD_BLOCK),
    (IVec3::new(3,143,1),block::EMERALD_BLOCK),
];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for(p,id)in MARKERS{w.set_block_quiet(p,id);}}
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{pub note:u8,pub powered:bool}
pub fn state(id:BlockId)->Option<State>{
    let raw=id.0.checked_sub(FIRST)?;
    (raw<50).then_some(State{note:(raw%25)as u8,powered:raw>=25})
}
pub fn block(s:State)->BlockId{assert!(s.note<NOTES);BlockId(FIRST+s.note as u16+25*u16::from(s.powered))}
pub fn is_note(id:BlockId)->bool{(FIRST..=LAST).contains(&id.0)}
pub fn next_note(n:u8)->u8{assert!(n<NOTES);(n+1)%NOTES}
pub fn pitch(n:u8)->f32{assert!(n<NOTES);2f64.powf((n as f64-12.)/12.) as f32}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum Instrument{Harp,Bass,Bell,Guitar,Flute,BaseDrum,Dragon,Snare,Hat,IronXylophone,CowBell,Didgeridoo,Bit,Pling,Chime,Xylophone,Banjo,WitherSkeleton}
impl Instrument {
    pub const ALL:[Self;18]=[Self::Harp,Self::Bass,Self::Bell,Self::Guitar,Self::Flute,Self::BaseDrum,Self::Dragon,Self::Snare,Self::Hat,Self::IronXylophone,Self::CowBell,Self::Didgeridoo,Self::Bit,Self::Pling,Self::Chime,Self::Xylophone,Self::Banjo,Self::WitherSkeleton];
    pub fn event(self)->&'static [&'static str]{match self{
        Self::Harp=>&["block.note_block.harp"],
        Self::Bass=>&["block.note_block.bass"],
        Self::Bell=>&["block.note_block.bell"],
        Self::Guitar=>&["block.note_block.guitar"],
        Self::Flute=>&["block.note_block.flute"],
        Self::BaseDrum=>&["block.note_block.basedrum"],
        Self::Dragon=>&["block.note_block.imitate.ender_dragon"],
        Self::Snare=>&["block.note_block.snare"],
        Self::Hat=>&["block.note_block.hat"],
        Self::IronXylophone=>&["block.note_block.iron_xylophone"],
        Self::CowBell=>&["block.note_block.cow_bell"],
        Self::Didgeridoo=>&["block.note_block.didgeridoo"],
        Self::Bit=>&["block.note_block.bit"],
        Self::Pling=>&["block.note_block.pling"],
        Self::Chime=>&["block.note_block.chime"],
        Self::Xylophone=>&["block.note_block.xylophone"],
        Self::Banjo=>&["block.note_block.banjo"],
        Self::WitherSkeleton=>&["block.note_block.imitate.wither_skeleton"],
    }}
    pub fn tunable(self)->bool{!matches!(self,Self::Dragon|Self::WitherSkeleton)}
}
/// Auditado no registro de blocos da JVM 1.21.1 (Properties.instrument,
/// cópia integral/legada e fábricas de propriedades) e, para o jardim
/// pálido, 1.21.4. Lista restrita aos equivalentes do TechCraft; nenhum
/// material é inferido pela textura. Padrão JE sem override é Harp
/// (ex.: grades de ferro, tapete, detritos antigos, cobre pré-trompete,
/// vela, bolo com vela, flores, musgo pálido, flor-olho, aglomerado de
/// resina e botão de madeira — Bass só na BE); coração de creaking é
/// BaseDrum na JE (Bass só na BE), placa de pressão de madeira é Bass
/// e bloco/tijolos de resina são BaseDrum na JE (bloco é Flute na BE).
fn instrument_by_name(name:&str)->Option<Instrument>{
    Some(match name{
        "infested_stone"|"infested_cobblestone"|"infested_stone_bricks"|"infested_mossy_stone_bricks"|"infested_cracked_stone_bricks"|"infested_chiseled_stone_bricks"|"acacia_leaves"|"activator_rail"|"air"|"cake"|"brown_mushroom"|"red_mushroom"|"pumpkin_stem"|"flower_pot"|"shulker_box"|"anvil"|"beetroots"|"brewing_stand"|"cactus"|"carrots"|"carved_pumpkin"|"cauldron"|"chain"|"chipped_anvil"|"chorus_flower"|"chorus_plant"|"comparator"|"copper_block"|"crimson_fungus"|"warped_fungus"|"bamboo_sapling"|"podzol"|"birch_leaves"|"birch_sapling"|"damaged_anvil"|"dandelion"|"dark_oak_leaves"|"dead_bush"|"detector_rail"|"diamond_block"|"dirt"|"dirt_path"|"dragon_egg"|"dragon_head"|"dragon_wall_head"|"end_gateway"|"end_portal"|"end_rod"|"farmland"|"fire"|"grass_block"|"grindstone"|"honey_block"|"honeycomb_block"|"hopper"|"ice"|"jack_o_lantern"|"jungle_leaves"|"ladder"|"lantern"|"soul_lantern"|"cobweb"|"lava"|"lever"|"melon"|"melon_stem"|"nether_portal"|"nether_wart"|"nether_wart_block"|"oak_leaves"|"oak_sapling"|"piston"|"piston_head"|"poppy"|"potatoes"|"potted_acacia_sapling"|"potted_allium"|"potted_azalea"|"potted_azure_bluet"|"potted_bamboo"|"potted_birch_sapling"|"potted_blue_orchid"|"potted_brown_mushroom"|"potted_cactus"|"potted_cherry_sapling"|"potted_cornflower"|"potted_crimson_fungus"|"potted_crimson_roots"|"potted_dandelion"|"potted_dark_oak_sapling"|"potted_dead_bush"|"potted_fern"|"potted_flowering_azalea"|"potted_jungle_sapling"|"potted_lily_of_the_valley"|"potted_mangrove_propagule"|"potted_oak_sapling"|"potted_orange_tulip"|"potted_oxeye_daisy"|"potted_pink_tulip"|"potted_poppy"|"potted_red_mushroom"|"potted_red_tulip"|"potted_spruce_sapling"|"potted_torchflower"|"potted_warped_fungus"|"potted_warped_roots"|"potted_white_tulip"|"potted_wither_rose"|"powered_rail"|"rail"|"red_bed"|"redstone_block"|"redstone_lamp"|"redstone_torch"|"redstone_wire"|"repeater"|"short_grass"|"snow"|"snow_block"|"soul_fire"|"spruce_leaves"|"stone_button"|"sugar_cane"|"tall_grass"|"tnt"|"torch"|"water"|"water_cauldron"|"wheat"|"wither_skeleton_skull"|"iron_bars"|"pale_oak_leaves"|"pale_moss_block"|"sniffer_egg"|"torchflower_crop"|"pitcher_crop"|"red_carpet"|"decorated_pot"|"packed_mud"|"coarse_dirt"|"mud"|"ancient_debris"|"candle"|"candle_cake"|"blue_orchid"|"allium"|"red_tulip"|"orange_tulip"|"white_tulip"|"pink_tulip"|"oxeye_daisy"|"cornflower"|"lily_of_the_valley"|"lily_pad"|"vine"|"wither_rose"|"azure_bluet"|"turtle_egg"|"seagrass"|"exposed_copper"|"weathered_copper"|"oxidized_copper"|"cut_copper"|"exposed_cut_copper"|"weathered_cut_copper"|"oxidized_cut_copper"|"copper_grate"|"exposed_copper_grate"|"weathered_copper_grate"|"oxidized_copper_grate"|"copper_bulb"|"exposed_copper_bulb"|"weathered_copper_bulb"|"oxidized_copper_bulb"|"copper_door"|"exposed_copper_door"|"weathered_copper_door"|"oxidized_copper_door"|"copper_trapdoor"|"exposed_copper_trapdoor"|"weathered_copper_trapdoor"|"oxidized_copper_trapdoor"|"lightning_rod"|"chiseled_copper"|"sculk_vein"|"sculk_sensor"|"sculk_shrieker"|"sculk_catalyst"|"bell"|"bamboo"|"scaffolding"|"mycelium"=>Instrument::Harp,
        "acacia_log"|"bamboo_block"|"bamboo_planks"|"bamboo_mosaic"|"birch_log"|"birch_planks"|"bee_nest"|"beehive"|"barrel"|"bookshelf"|"campfire"|"chest"|"composter"|"crafting_table"|"crimson_stem"|"dark_oak_log"|"dark_oak_planks"|"dark_oak_slab"|"dark_oak_stairs"|"jukebox"|"jungle_log"|"lectern"|"note_block"|"oak_door"|"oak_fence"|"oak_fence_gate"|"oak_hanging_sign"|"oak_log"|"oak_planks"|"oak_sign"|"oak_slab"|"oak_stairs"|"oak_trapdoor"|"oak_wall_hanging_sign"|"oak_wall_sign"|"spruce_log"|"spruce_planks"|"stripped_oak_log"|"pale_oak_log"|"stripped_pale_oak_log"|"pale_oak_wood"|"stripped_pale_oak_wood"|"pale_oak_planks"|"pale_oak_stairs"|"pale_oak_slab"|"pale_oak_fence"|"pale_oak_fence_gate"|"pale_oak_door"|"pale_oak_trapdoor"|"pale_oak_sign"|"pale_oak_wall_sign"|"white_banner"|"smithing_table"|"pale_oak_pressure_plate"=>Instrument::Bass,
        "conduit"|"beacon"|"glass"|"magenta_stained_glass"|"tinted_glass"|"sea_lantern"=>Instrument::Hat,
        "bedrock"|"coal_ore"|"cobblestone"|"cobblestone_stairs"|"cobblestone_wall"|"copper_ore"|"deepslate"|"deepslate_coal_ore"|"deepslate_copper_ore"|"deepslate_diamond_ore"|"deepslate_emerald_ore"|"deepslate_gold_ore"|"deepslate_iron_ore"|"deepslate_lapis_ore"|"deepslate_redstone_ore"|"diamond_ore"|"dispenser"|"dropper"|"emerald_ore"|"enchanting_table"|"end_portal_frame"|"ender_chest"|"end_stone"|"end_stone_bricks"|"furnace"|"gold_ore"|"iron_ore"|"lapis_ore"|"magma_block"|"mossy_cobblestone"|"nether_bricks"|"nether_quartz_ore"|"netherrack"|"observer"|"obsidian"|"purpur_block"|"purpur_pillar"|"purpur_slab"|"purpur_stairs"|"quartz_block"|"redstone_ore"|"sandstone"|"smoker"|"smooth_stone"|"smooth_stone_slab"|"spawner"|"stone"|"stone_bricks"|"stone_pressure_plate"|"stone_slab"|"stonecutter"|"smooth_basalt"|"calcite"|"dripstone_block"|"pointed_dripstone"|"blackstone"|"polished_blackstone"|"polished_blackstone_bricks"|"cracked_polished_blackstone_bricks"|"chiseled_polished_blackstone"|"basalt"|"gilded_blackstone"|"prismarine"|"prismarine_bricks"|"dark_prismarine"|"resin_bricks"|"resin_brick_stairs"|"resin_brick_slab"|"resin_brick_wall"|"crying_obsidian"|"mossy_stone_bricks"|"chiseled_stone_bricks"|"creaking_heart"|"chiseled_sandstone"|"cut_sandstone"|"smooth_sandstone"|"cracked_stone_bricks"|"orange_terracotta"|"blue_terracotta"|"mud_bricks"|"terracotta"|"cobbled_deepslate"|"resin_block"|"raw_copper_block"|"polished_tuff"|"tuff_bricks"|"chiseled_tuff"|"trial_spawner"|"vault"=>Instrument::BaseDrum,
        "black_wool"|"blue_wool"|"brown_wool"|"cyan_wool"|"gray_wool"|"green_wool"|"light_blue_wool"|"light_gray_wool"|"lime_wool"|"magenta_wool"|"orange_wool"|"pink_wool"|"purple_wool"|"red_wool"|"white_wool"|"yellow_wool"=>Instrument::Guitar,
        "clay"=>Instrument::Flute,
        "cocoa"|"sweet_berry_bush"|"cave_vines"|"cave_vines_plant"|"amethyst_block"|"budding_amethyst"|"small_amethyst_bud"|"medium_amethyst_bud"|"large_amethyst_bud"|"amethyst_cluster"|"moss_block"|"moss_carpet"|"rooted_dirt"|"hanging_roots"|"azalea"|"flowering_azalea"|"azalea_leaves"|"flowering_azalea_leaves"|"big_dripleaf"|"big_dripleaf_stem"|"small_dripleaf"|"spore_blossom"|"sponge"|"wet_sponge"|"pale_moss_carpet"|"pale_hanging_moss"|"closed_eyeblossom"|"open_eyeblossom"|"pale_oak_sapling"|"pale_oak_button"|"resin_clump"=>Instrument::Harp,
        "emerald_block"=>Instrument::Bit,
        "glowstone"=>Instrument::Pling,
        "gold_block"=>Instrument::Bell,
        "gravel"|"sand"|"suspicious_sand"|"suspicious_gravel"=>Instrument::Snare,
        "iron_block"=>Instrument::IronXylophone,
        "pumpkin"=>Instrument::Didgeridoo,
        "soul_sand"=>Instrument::CowBell,
        "packed_ice"=>Instrument::Chime,
        "bone_block"=>Instrument::Xylophone,
        "hay_block"=>Instrument::Banjo,
        _=>return None,
    })
}
/// Resolve os mapas de equivalência existentes uma vez. Nunca consulta
/// arquivos ou reconstrói a tabela durante um toque.
fn instrument_table()->&'static [Option<Instrument>]{
    static TABLE:std::sync::OnceLock<Vec<Option<Instrument>>>=std::sync::OnceLock::new();
    TABLE.get_or_init(||{
        use block::*;
        let mut table=vec![None;BlockRegistry::new().len()];
        let table_len=table.len();
        let mut set=|id:BlockId,name:&str|{if let Some(ins)=instrument_by_name(name){table[id.0 as usize]=Some(ins);}};
        for n in 0..table_len {let id=BlockId(n as u16);if let Some(name)=crate::vanilla_loot::block_vanilla_id(id){set(id,name);}}
        for m in crate::vanilla_model::block_mappings(){set(m.block,m.blockstate);}
        for (id,name) in [(AIR,"air"),(BEDROCK,"bedrock"),(ICE,"ice"),(MAGENTA_GLASS,"magenta_stained_glass"),
            (END_GATEWAY,"end_gateway"),(END_STONE_BRICKS,"end_stone_bricks"),(PURPUR_BLOCK,"purpur_block"),
            (END_ROD,"end_rod"),(SHULKER_BOX_QA,"shulker_box"),(FLOWER_POT,"flower_pot"),(BROWN_MUSHROOM,"brown_mushroom"),(RED_MUSHROOM,"red_mushroom"),(FINAL_FRAME,"end_portal_frame"),(FINAL_FRAME_EYE,"end_portal_frame"),(FINAL_PORTAL,"end_portal")]{
            set(id,name);
        }
        for (start,end,name) in [
            (272,278,"cake"),(279,282,"potatoes"),(317,320,"pumpkin_stem"),
            (512,514,"purpur_pillar"),(515,517,"purpur_slab"),(518,557,"purpur_stairs"),
            (558,563,"end_rod"),(566,569,"ender_chest"),(614,621,"bee_nest"),(622,629,"beehive"),
        ]{for n in start..=end{set(BlockId(n),name);}}
        // Selected configured cage has the same source block identity as
        // a normal spawner, whose audited property is BaseDrum.
        #[cfg(feature="qa-spawn-egg-spawner-profile")]
        set(EGG_CONFIGURED_SPAWNER,"spawner");
        for n in WATER_FLOWING.0..=WATER_FALLING.0{set(BlockId(n),"water");}
        for n in LAVA_FLOWING.0..=LAVA_FALLING.0{set(BlockId(n),"lava");}
        for n in [WATER,LAVA]{set(n,if n==WATER{"water"}else{"lava"});}
        for n in DRAGON_HEAD.0..=DRAGON_HEAD_LAST.0{set(BlockId(n),"dragon_head");}
        for n in FIRST..=LAST{set(BlockId(n),"note_block");}
        // Java 1.21.1: these registrations use fresh Properties with
        // default HARP, no instrument override. Cover every age/berry state.
        for n in crate::sweet_berry::FIRST.0..=crate::sweet_berry::LAST.0 {set(BlockId(n),"sweet_berry_bush");}
        for n in crate::cave_vine::FIRST.0..=crate::cave_vine::LAST.0 {
            let id=BlockId(n);
            let state=crate::cave_vine::State::from_id(id).expect("registered cave vine");
            set(id,if state.age.is_some(){"cave_vines"}else{"cave_vines_plant"});
        }
        // Mobs novos/jardim pálido (1700..=1713) e ferraria
        // (2100..=2103) ainda não têm nome via loot/modelo; sem esta
        // ligação direta ficariam sem instrumento auditado.
        for n in crate::mobs_novos::PALE_OAK_LOG.0..=crate::mobs_novos::LAST.0{
            let id=BlockId(n);
            if let Some(name)=crate::mobs_novos::vanilla_name(id){set(id,name);}
        }
        for (id,name) in [(crate::ferraria::SMITHING_TABLE,"smithing_table"),
            (crate::ferraria::ANCIENT_DEBRIS,"ancient_debris"),
            (crate::ferraria::COPPER_BLOCK,"copper_block"),
            (crate::ferraria::DEEPSLATE_COBBLED,"cobbled_deepslate")]{set(id,name);}
        // Vela/corda (2200..=2220) e jardim pálido (2300..=2399):
        // vela e flores já têm nome pelo modelo, o jardim pelo loot
        // (jardim_palido::vanilla_name); só o bolo com vela
        // (2208/2209) não tem nome vanilla ligado, daí a ligação
        // direta no mesmo padrão acima.
        for id in [crate::vela_corda::CAKE_CANDLE,crate::vela_corda::CAKE_CANDLE_LIT]{
            set(id,"candle_cake");
        }
        // Tartaruga (2600..=2612) e cobre completo (2900..=2982):
        // sem nome via loot/modelo; ligação direta por família.
        // Java 1.21.1: cobre trabalhado/oxidado Harp, bruto BaseDrum.
        for n in crate::tartaruga::EGG_FIRST.0..=crate::tartaruga::EGG_LAST.0{
            set(BlockId(n),"turtle_egg");
        }
        set(crate::tartaruga::SEAGRASS,"seagrass");
        for n in crate::cobre::BLOCO_FIRST.0..=crate::cobre::LAST.0{
            let id=BlockId(n);
            let name=match crate::cobre::familia_de(id){
                Some((crate::cobre::Familia::Bloco,Some(stage)))=>["copper_block","exposed_copper","weathered_copper","oxidized_copper"][stage as usize],
                Some((crate::cobre::Familia::Cortado,Some(stage)))
                |Some((crate::cobre::Familia::Escada,Some(stage)))
                |Some((crate::cobre::Familia::Laje,Some(stage)))=>["cut_copper","exposed_cut_copper","weathered_cut_copper","oxidized_cut_copper"][stage as usize],
                Some((crate::cobre::Familia::Grade,Some(stage)))=>["copper_grate","exposed_copper_grate","weathered_copper_grate","oxidized_copper_grate"][stage as usize],
                Some((crate::cobre::Familia::Lampada,Some(stage)))=>["copper_bulb","exposed_copper_bulb","weathered_copper_bulb","oxidized_copper_bulb"][stage as usize],
                Some((crate::cobre::Familia::Porta,_))=>"copper_door",
                Some((crate::cobre::Familia::Alcapao,_))=>"copper_trapdoor",
                _ if id==crate::cobre::BLOCO_BRUTO=>"raw_copper_block",
                _=>"lightning_rod",
            };
            set(id,name);
        }
        // Bétula (3000..=3003) e fungo distorcido (3500, fauna
        // infernal): sem nome via loot/modelo; ligação direta.
        for (id,name) in [(crate::betula::LOG,"birch_log"),
            (crate::betula::LEAVES,"birch_leaves"),
            (crate::betula::PLANKS,"birch_planks"),
            (crate::betula::SAPLING,"birch_sapling"),
            (crate::fauna_infernal::BLOCO_FUNGO_DISTORCIDO,"warped_fungus"),
            (crate::cerco::BLOCO_SINO,"bell"),
            // Panda/bambu (3400..=3413): broto/caule/andaime/podzol
            // Harp, apenas madeira bloca/tabuas/mosaico Bass.
            (crate::panda::BROTO,"bamboo_sapling"),
            (crate::panda::CAULE,"bamboo"),
            (crate::panda::CAULE_FOLHOSO,"bamboo"),
            (crate::panda::TABUAS,"bamboo_planks"),
            (crate::panda::MOSAICO,"bamboo_mosaic"),
            (crate::panda::BLOCO_BAMBU,"bamboo_block"),
            (crate::panda::PODZOL,"podzol")]{set(id,name);}
        for n in crate::panda::ANDAIME_FIRST.0..=crate::panda::ANDAIME_LAST.0{
            set(BlockId(n),"scaffolding");
        }
        // Official Java server 1.21.1 defaultBlockState.instrument:
        // all 8 oxidation/wax variants of each represented copper family
        // are HARP. Open/lit/powered copies preserve that block property.
        // Tuff/polished tuff/bricks/chiseled tuff and both trial
        // spawner/vault variants are BASEDRUM. No QA IDs in the default build.
        #[cfg(feature="qa-camaras")]
        {
            use crate::camara_desafio as cd;
            let families=["chiseled_copper","copper_grate","copper_door","copper_bulb","copper_trapdoor",
                "copper_door","copper_bulb","copper_trapdoor","copper_block","cut_copper"];
            for i in 0..80 {set(BlockId(cd::BASE+i),families[(i/8) as usize]);}
            for (i,name) in ["polished_tuff","tuff_bricks","chiseled_tuff","trial_spawner","vault","vault"].into_iter().enumerate(){
                set(BlockId(cd::BASE+80+i as u16),name);
            }
            for i in 0..48 {set(BlockId(cd::ENERGIZADO+i),families[(i/8+2) as usize]);}
        }
        #[cfg(feature="qa-cidade-ancestral")]
        {
            use crate::cidade_ancestral as c;
            for (id,name) in [(c::VEIA,"sculk_vein"),(c::SENSOR,"sculk_sensor"),(c::GRITADOR,"sculk_shrieker"),
                (c::CATALISADOR,"sculk_catalyst"),(c::VELA,"candle")]{set(id,name);}
        }
        #[cfg(feature="qa-masmorra")]
        {
            // Official Java 1.21.1 Block.defaultBlockState().instrument():
            // spawner BASEDRUM; all six infested variants HARP, unlike stone.
            set(crate::masmorra::GERADOR,"spawner");
            for (i,name) in ["infested_stone","infested_cobblestone","infested_stone_bricks","infested_mossy_stone_bricks","infested_cracked_stone_bricks","infested_chiseled_stone_bricks"].into_iter().enumerate(){set(crate::masmorra::infestada(i),name); }
        }
        // Conduit reports HAT in the official Java 1.21.1 registry.
        set(crate::condutor::BLOCO,"conduit");
        // Porta de ferro da fortaleza (3630..=3633): Harp, como no
        // classico; musgoso/rachado ja tem instrumento pelo nome.
        for n in 3630..=3633 {table[n]=Some(Instrument::Harp);}
        table
    })
}
pub fn below(id:BlockId)->Option<Instrument>{
    instrument_table().get(id.0 as usize).copied().flatten()
}
pub fn top(id:BlockId)->Option<Instrument>{
    // A cabeça no chão tem instrument explícito; o registro da variante
    // de parede só referencia o drop, não herda esse instrumento.
    if (block::DRAGON_HEAD.0..block::DRAGON_HEAD.0+4).contains(&id.0){Some(Instrument::Dragon)}
    else if id==block::WITHER_SKULL{Some(Instrument::WitherSkeleton)}
    else{None}
}
/// O estado lógico depende do topo apenas quando ele é mob head.
pub fn selected(base:BlockId,cover:BlockId)->Option<Instrument>{top(cover).or_else(||below(base))}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Play{pub at:IVec3,pub instrument:Instrument,pub note:u8}
fn known(w:&World,p:IVec3)->bool{!(0..crate::chunk::WORLD_HEIGHT).contains(&p.y)||w.is_resident(p)}
/// Emite somente quando a posição e os vizinhos relevantes são conhecidos.
/// O bloqueio por qualquer bloco comum voltou em 22w15a; exceção mob heads
/// documentada em 1.20. Cabeças de dragão e wither no chão são representadas.
pub fn event(w:&World,p:IVec3)->Option<Play>{
    if !qa_scope(w)||!w.is_resident(p){return None;}
    let s=state(w.get_block(p))?;
    let a=p+IVec3::new(0,1,0);let b=p+IVec3::new(0,-1,0);
    if !known(w,a)||!known(w,b){return None;}
    let cover=w.get_block(a);
    if cover!=block::AIR&&top(cover).is_none(){return None;}
    let instrument=selected(w.get_block(b),cover)?;
    Some(Play{at:p,instrument,note:if instrument.tunable(){s.note}else{12}})
}
pub fn tune(w:&mut World,p:IVec3)->Option<Play>{
    if !qa_scope(w)||!w.is_resident(p){return None;}
    let mut s=state(w.get_block(p))?;s.note=next_note(s.note);
    w.set_block_quiet(p,block(s));event(w,p)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::redstone::{Redstone,power_at};
    #[test]
    fn note_block_ids_pitch_instrument_and_muting(){
        for n in 0..NOTES{for powered in [false,true]{let s=State{note:n,powered};assert_eq!(state(block(s)),Some(s));}}
        assert_eq!(pitch(0),0.5);assert_eq!(pitch(12),1.);assert_eq!(pitch(24),2.);
        assert_eq!(next_note(24),0);
        let mut w=World::new(QA_SEED);mark_arena(&mut w);
        let p=IVec3::new(8,150,8);let a=p+IVec3::new(0,1,0);let b=p+IVec3::new(0,-1,0);
        w.set_block_quiet(p,block(State{note:24,powered:false}));w.set_block_quiet(a,block::AIR);w.set_block_quiet(b,block::GOLD_BLOCK);
        assert_eq!(event(&w,p).unwrap().instrument,Instrument::Bell);
        assert_eq!(tune(&mut w,p).unwrap().note,0);
        for (id,i) in [(block::AIR,Instrument::Harp),(block::PLANKS,Instrument::Bass),(block::WOOL,Instrument::Guitar),(block::CLAY,Instrument::Flute),(block::SMOKER,Instrument::BaseDrum),(crate::barrel::Facing(1).id(),Instrument::Bass)]{
            w.set_block_quiet(b,id);assert_eq!(event(&w,p).unwrap().instrument,i);
        }
        w.set_block_quiet(a,block::WOOL);assert!(event(&w,p).is_none());assert!(tune(&mut w,p).is_none());assert_eq!(state(w.get_block(p)).unwrap().note,1);
        w.set_block_quiet(a,block::DRAGON_HEAD);assert_eq!(event(&w,p),Some(Play{at:p,instrument:Instrument::Dragon,note:12}));
        w.set_block_quiet(a,block::AIR);w.set_block_quiet(b,block::STONE);assert_eq!(event(&w,p).unwrap().instrument,Instrument::BaseDrum);
        w.set_block_quiet(MARKERS[1].0,block::AIR);assert!(tune(&mut w,p).is_none());assert_eq!(state(w.get_block(p)).unwrap().note,1);
    }
    #[test]
    fn note_block_instruments_represented_and_heads(){
        use block::*;
        use Instrument::*;
        let examples=[(AIR,Harp),(STONE,BaseDrum),(SAND,Snare),(GRAVEL,Snare),(GLASS,Hat),(MAGENTA_GLASS,Hat),
            (LOG,Bass),(WOOL,Guitar),(CLAY,Flute),(GOLD_BLOCK,Bell),(IRON_BLOCK,IronXylophone),(SOUL_SAND,CowBell),
            (PUMPKIN,Didgeridoo),(EMERALD_BLOCK,Bit),(GLOWSTONE,Pling),(DIAMOND_BLOCK,Harp),(ICE,Harp),
            (WITHER_SKULL,Harp),(DRAGON_HEAD,Harp),(BARREL,Bass),(NOTE_BLOCK,Bass),
            (crate::estruturas_menores::CRYING_OBSIDIAN,BaseDrum),(crate::estruturas_menores::IRON_BARS,Harp),
            (crate::estruturas_menores::OMINOUS_BANNER,Bass),(crate::mobs_novos::PALE_OAK_LOG,Bass),
            (crate::mobs_novos::CREAKING_HEART,BaseDrum),(crate::estruturas_restantes::PACKED_ICE,Chime),
            (crate::estruturas_restantes::BONE_BLOCK,Xylophone),(crate::estruturas_restantes::RED_CARPET,Harp),
            (crate::arqueologia::DECORATED_POT,Harp),(crate::ferraria::SMITHING_TABLE,Bass),
            (crate::ferraria::ANCIENT_DEBRIS,Harp),(crate::ferraria::COPPER_BLOCK,Harp),
            (crate::ferraria::DEEPSLATE_COBBLED,BaseDrum),
            (crate::cobre::BLOCO_BRUTO,BaseDrum),(crate::cerco::BLOCO_SINO,Harp),
            (crate::panda::CAULE,Harp),(crate::panda::CAULE_FOLHOSO,Harp),(crate::panda::ANDAIME_FIRST,Harp),
            (crate::panda::BLOCO_BAMBU,Bass),(crate::panda::TABUAS,Bass),(crate::panda::MOSAICO,Bass)];
        for (id,want) in examples{assert_eq!(below(id),Some(want),"{id:?}");}
        #[cfg(feature="qa-spawn-egg-spawner-profile")]
        {
            assert_eq!(below(EGG_CONFIGURED_SPAWNER),Some(BaseDrum));
            assert_eq!(below(EGG_CONFIGURED_SPAWNER),below(BLAZE_SPAWNER));
        }
        for n in crate::arqueologia::SUSPICIOUS_FIRST.0..crate::arqueologia::DECORATED_POT.0{
            assert_eq!(below(BlockId(n)),Some(Snare),"suspeito auditado");
        }
        // Vela/corda (2200..=2220): vela, bolo com vela e flores
        // novas sem override na JE.
        for n in crate::vela_corda::CANDLE_FIRST.0..=crate::vela_corda::LAST.0{
            assert_eq!(below(BlockId(n)),Some(Harp),"vela/flor auditada {n}");
        }
        // Jardim pálido (2300..=2399): nenhum id sem instrumento;
        // madeira Bass, botão Harp (JE), placa Bass, resina
        // BaseDrum (aglomerado Harp), musgo/flor-olho/muda Harp.
        for n in crate::jardim_palido::PALE_LOG_X.0..=crate::jardim_palido::LAST.0{
            assert!(below(BlockId(n)).is_some(),"jardim palido sem instrumento {n}");
        }
        for (id,want) in [(crate::jardim_palido::PALE_LOG_X,Bass),
            (crate::jardim_palido::PALE_WOOD,Bass),(crate::jardim_palido::FENCE,Bass),
            (crate::jardim_palido::BUTTON_OFF,Harp),(crate::jardim_palido::BUTTON_ON,Harp),
            (crate::jardim_palido::PLATE_OFF,Bass),(crate::jardim_palido::PLATE_ON,Bass),
            (crate::jardim_palido::RESIN_CLUMP_FIRST,Harp),
            (crate::jardim_palido::RESIN_BRICKS,BaseDrum),
            (crate::jardim_palido::RESIN_BRICK_WALL,BaseDrum),
            (crate::jardim_palido::RESIN_BLOCK,BaseDrum),
            (crate::jardim_palido::HANGING_MOSS,Harp),
            (crate::jardim_palido::MOSS_CARPET,Harp),
            (crate::jardim_palido::EYEBLOSSOM_CLOSED,Harp),
            (crate::jardim_palido::EYEBLOSSOM_OPEN,Harp),
            (crate::jardim_palido::SAPLING,Harp)]{
            assert_eq!(below(id),Some(want),"{id:?}");
        }
        for n in crate::cocoa::FIRST.0..=crate::cocoa::LAST.0{
            assert_eq!(below(BlockId(n)),Some(Harp),"cacau preservado");
        }
        for n in crate::sweet_berry::FIRST.0..=crate::cave_vine::LAST.0 {assert_eq!(below(BlockId(n)),Some(Harp),"flora auditada");}
        for n in 0..4{assert_eq!(top(BlockId(DRAGON_HEAD.0+n)),Some(Dragon));}
        for n in 4..8{assert_eq!(top(BlockId(DRAGON_HEAD.0+n)),None);}
        assert_eq!(top(WITHER_SKULL),Some(WitherSkeleton));
        assert_eq!(below(crate::condutor::BLOCO),Some(Hat));
        #[cfg(feature="qa-masmorra")]
        {
            assert_eq!(below(crate::masmorra::GERADOR),Some(BaseDrum));
            for i in 0..6 {assert_eq!(below(crate::masmorra::infestada(i)),Some(Harp));}
        }
        assert_eq!(below(GENERATOR),None);
        assert_eq!(below(BlockId(u16::MAX)),None);
        #[cfg(feature="qa-camaras")]
        {
            use crate::camara_desafio as cd;
            for raw in cd::BASE..cd::BASE+80{assert_eq!(below(BlockId(raw)),Some(Harp),"cobre QA {raw}");}
            for raw in cd::BASE+80..cd::BASE+86{assert_eq!(below(BlockId(raw)),Some(BaseDrum),"tufo/matriz/cofre QA {raw}");}
            for raw in cd::ENERGIZADO..cd::ENERGIZADO+48{assert_eq!(below(BlockId(raw)),Some(Harp),"cobre QA energizado {raw}");}
        }
        #[cfg(not(feature="qa-camaras"))]
        for raw in 1000..=1133{assert_eq!(below(BlockId(raw)),None,"reserva CAM1 sem feature {raw}");}
        #[cfg(feature="qa-cidade-ancestral")]
        for id in crate::cidade_ancestral::BLOCOS{assert_eq!(below(id),Some(Harp),"escopo QA cidade {id:?}");}
        #[cfg(not(feature="qa-cidade-ancestral"))]
        for raw in 3100..=3104{assert_eq!(below(BlockId(raw)),None,"reserva CTS1 sem feature {raw}");}
        #[cfg(feature="qa-lily-pad")] assert_eq!(below(crate::block::LILY_PAD),Some(Harp));
        let reg=BlockRegistry::new();
        let skipped=(0..reg.len() as u16).map(BlockId).filter(|&id|below(id).is_none()).collect::<Vec<_>>();
        println!("NOTE_INSTRUMENTS total={} mapped={} skipped={} table_bytes={}",reg.len(),reg.len()-skipped.len(),skipped.len(),std::mem::size_of_val(instrument_table()));
        for id in skipped{
            assert!((139..=178).contains(&id.0)||id==END_CRYSTAL||matches!(reg.get(id).name,"ar"|"reserva isolada"),
                "bloco representado não auditado: {} {}",id.0,reg.get(id).name);
        }
    }
    #[test]
    fn note_block_geral_recipe_and_native_ids(){
        use crate::{crafting::{CraftingGrid,recipes},item::{ItemRegistry,ItemStack,ITEM_NOTE_BLOCK,ITEM_PLANKS,ITEM_REDSTONE}};
        let items=ItemRegistry::new();let mut grid=CraftingGrid::new(3,3);
        for n in 0..9 {grid.cells[n]=Some(ItemStack::new(&items,if n==4{ITEM_REDSTONE}else{ITEM_PLANKS},1));}
        assert_eq!(grid.craft_once(&recipes(),&items),Some(ItemStack::new(&items,ITEM_NOTE_BLOCK,1)));
        assert!(grid.cells.iter().all(Option::is_none));
        for n in FIRST..=LAST{let id=BlockId(n);assert_eq!(items.item_for_block(id),Some(ITEM_NOTE_BLOCK));assert_eq!(items.pick_item_for_block(id),Some(ITEM_NOTE_BLOCK));}
        println!("NOTE_GERAL_RECIPE_OK planks=8 redstone=1 outcome=1 states=50");
    }
    #[test]
    fn note_block_particle_color_lifetime_and_cap(){
        use crate::anim::ParticleSystem;
        let mut pool=ParticleSystem::new(25,7);let at=IVec3::new(8,150,8);
        for n in 0..25 {assert!(pool.spawn_note(at,n));}
        assert!(!pool.spawn_note(at,25));assert!(!pool.spawn_note(at,0));
        let p=pool.particles();
        assert_eq!(p.len(),25);assert!((p[0].pos.y-151.2).abs()<0.001);
        assert!((p[0].tint[0]-0.35).abs()<0.001);
        assert!((p[0].tint[1]-0.9129165).abs()<0.001);assert_eq!(p[0].tint[2],0.);
        for (a,b) in p[0].tint.into_iter().zip(p[24].tint){assert!((a-b).abs()<0.001);}
        for _ in 0..5{pool.update(0.05);}
        assert_eq!(pool.particles().len(),25);assert!(pool.particles()[0].pos.y>151.2);
        pool.update(0.05);assert!(pool.particles().is_empty());
        println!("NOTE_PARTICLE_OK phases=25 cap=25 life_ticks=6");
    }
    #[test]
    fn note_block_power_edges_and_conduction(){
        let mut w=World::new(QA_SEED);mark_arena(&mut w);
        let p=IVec3::new(8,150,8);let a=p+IVec3::new(0,1,0);let b=p+IVec3::new(0,-1,0);let source=p+IVec3::new(1,0,0);let lamp=p+IVec3::new(-1,0,0);
        w.set_block_quiet(p,block(State{note:6,powered:false}));w.set_block_quiet(a,block::AIR);w.set_block_quiet(b,block::GOLD_BLOCK);w.set_block_quiet(source,block::LEVER_OFF);w.set_block_quiet(lamp,block::REDSTONE_LAMP_OFF);
        let mut r=Redstone::new();
        assert_eq!(r.toggle_lever(&mut w,source),Some(true));r.tick(&mut w,0.05);
        assert_eq!(r.take_note_events(),vec![Play{at:p,instrument:Instrument::Bell,note:6}]);
        assert_eq!(state(w.get_block(p)),Some(State{note:6,powered:true}));
        // A alavanca legada do motor é fonte fraca sem orientação.
        // Um repetidor direcionado comprova a transmissão por cubo sólido.
        let into=(0..4).find(|&f|block::facing_offset(f)==(-1,0)).unwrap();
        w.set_block_quiet(source,block::repeater_block(into,1,true));assert!(power_at(&w,lamp)>0);
        w.set_block_quiet(source,block::LEVER_ON);
        for _ in 0..20{r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());}
        assert_eq!(r.toggle_lever(&mut w,source),Some(false));r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());assert!(!state(w.get_block(p)).unwrap().powered);
        w.set_block_quiet(a,block::WOOL);
        assert_eq!(r.toggle_lever(&mut w,source),Some(true));r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());assert!(state(w.get_block(p)).unwrap().powered);
        w.set_block_quiet(a,block::AIR);r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());
        assert_eq!(r.toggle_lever(&mut w,source),Some(false));r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());
        assert_eq!(r.toggle_lever(&mut w,source),Some(true));r.tick(&mut w,0.05);assert_eq!(r.take_note_events().len(),1);
        println!("NOTE_POWER_OK rise=2 falling=0 held=20 muted=1 unmute=0 conductor=1");
    }
}
