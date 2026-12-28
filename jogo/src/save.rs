//! Salvamento em formato binário próprio, versionado e com checksum.
//!
//! Layout (little-endian):
//!   magic "DVXL" | versão u32 | seed u64 | nº de chunks u32
//!   por chunk: pos.x i32, pos.z i32, nº de runs u32,
//!              runs RLE de (quantidade u32, bloco u16)
//!   [v2] jogador: modo u8, vida/fome/saturação f32, posição/olhar f32,
//!        spawn f32, slot selecionado u8, 36 slots de inventário
//!        (item u16, quantidade u8, durabilidade u16; 0xFFFF = sem)
//!   [v3] XP do jogador (nível/pontos/total u32) dentro da seção dele +
//!        fornalhas: nº u32 e, por fornalha, posição xyz i32, 3 slots
//!        (entrada/combustível/saída), queima/progresso/XP guardado f32
//!   [v4] baús: nº u32 e, por baú, posição xyz i32 + 27 slots;
//!        botões de redstone apertados: nº u32 e, por botão, posição
//!        xyz i32 + segundos restantes f32. O resto do estado de
//!        redstone/construção mora nas variantes de bloco do chunk.
//!   [v5] slot ganha encantamentos empacotados u32 + nome (len u8 +
//!        bytes); jogador ganha armadura (4 slots), seed de encantamento
//!        u64, fogo/ar f32 e contador de usos u64; mesas de encantamento
//!        e bigornas: nº u32 e, por uma, posição + slots (+ nome na bigorna)
//!   [v6] duas dimensões: seed vira a seed base, vem o id da dimensão
//!        ativa, a seção dela igual à v5 (chunks/jogador/extras) e a
//!        seção da outra dimensão (id + chunks editados + extras, sem
//!        jogador). Seed de cada dimensão é derivada da base.
//!   [v7] tech unificada por dimensão, no fim dos extras de cada uma:
//!        máquinas (posição, tipo/tier, slots, energia, progresso,
//!        queima, fusível) e conduítes (posição, 6 faces com modo e
//!        filtro, buffers de item/fluido, cooldown)
//!   [v8] armazenamento digital por dimensão, depois da tech: drives
//!        (posição, células com tier e conteúdo item→quantidade),
//!        interfaces (modo, filtro, cooldown, buffer), CPUs (padrões
//!        e trabalho com reservado/saída/faltantes) e terminais.
//!        O controlador é máquina tipo 5 na seção tech; o estado da
//!        rede (ligada/custo) é recalculado no primeiro tick.
//!   [v17] ecossistema (chave de desenvolvimento): depois do clima,
//!        flag u8 + tamanho u32 + snapshot textual do ecossistema
//!        (ecossistema.rs, com checksum próprio). Só é gravada quando
//!        o mundo tem estado ecológico; sem ele o save continua v16
//!        byte a byte (chave desligada = comportamento da v9, e a v9
//!        continua abrindo o mundo). Save v16 ou menos carrega sem
//!        ecossistema; ao salvar com a chave ligada pela primeira vez,
//!        a casca copia o arquivo anterior para `.bak` (sem
//!        sobrescrever) antes da gravação v17. Com a chave desligada,
//!        um estado ecológico já gravado é preservado intacto.
//!   [v16] mundo alto: altura interna 256 (y 0..255; o Y exibido ao
//!        jogador é interno-64). O layout é o da v15, mas cada chunk
//!        editado guarda o volume novo (16×256×16 = 65536 blocos) e
//!        toda posição Y persistida já está nas coordenadas novas.
//!        Save v15 ou menos (altura 128, volume 32768) migra na
//!        leitura deslocando tudo +96 em Y: o chunk editado antigo
//!        ocupa y96..223, acima é ar e abaixo (y0..95) entra o
//!        subsolo novo — no mundo principal, gerado na hora da mesma
//!        seed/posição (`generation::generate_chunk` com a seed da
//!        dimensão); no infernal/final, ar. A bedrock das duas
//!        camadas inferiores antigas do mundo principal vira ardósia
//!        profunda (DEEPSLATE) para dar para cavar até o subsolo
//!        novo; bedrock em qualquer outra altura (inclusive o piso/
//!        teto do infernal) fica como está. Posições persistidas
//!        (jogador/spawn, fornalhas, baús, botões, mesas, bigornas,
//!        tech/digital/cinética, aldeões/golem, dragão, suportes de
//!        poções, wither, faróis, baús de vila/estrutura entregues)
//!        sobem +96 junto. `load_game` de arquivo v15 ou menos copia
//!        o original para `<arquivo>.bak` ao lado (sem sobrescrever
//!        um `.bak` existente) antes de qualquer gravação futura
//!        poder substituí-lo; save v16 não cria backup. Entidades
//!        que já não persistiam (mob comum, projéteis em voo, alvo
//!        atual do aldeão) continuam sem persistir.
//!   [v15] chefe wither e faróis por dimensão, no fim dos extras de
//!        cada uma: chefe vivo (vida/posição/velocidade/carga) e
//!        faróis (posição, efeito escolhido, regeneração secundária).
//!        Save v14 ou menos carrega sem chefe e sem farol escolhido
//!        (o bloco do farol continua lá, só sem efeito pago). Efeitos
//!        novos (murcha/pressa/resistência) usam IDs no fim da tabela
//!        de efeitos, então o save v14 de efeitos continua válido.
//!   [v14] alquimia: efeitos ativos do jogador (tipo, nível, segundos
//!        restantes) no fim da seção dele e, no fim dos extras de cada
//!        dimensão, os suportes de poções (posição, ingrediente,
//!        combustível, 3 garrafas, cargas e preparo em andamento).
//!        Save v13 ou menos carrega sem efeitos e sem suportes.
//!   [v13] biomas/clima/estruturas: no fim dos extras de cada dimensão
//!        vão os baús de estrutura já entregues (templo/navio, saque
//!        uma vez só) e, depois das dimensões inativas, o clima global
//!        da dimensão principal (tipo, segundos restantes, RNG) para
//!        salvar no meio da chuva e voltar chovendo. Save v12 ou menos
//!        carrega com clima limpo e nenhum baú entregue. Terreno não
//!        editado regenera com os biomas novos (chunk editado fica).
//!   [v12] três dimensões + progressão final: depois da ativa vem a
//!        contagem de dimensões inativas (infernal/final) e, no fim
//!        dos extras de cada dimensão, o estado final (chefe derrotado,
//!        portal de saída, máscara de cristais vivos e chefe vivo com
//!        vida/posição/fase). Projéteis em voo não persistem.
//!   [v11] vila/aldeões por dimensão, depois da cinética: aldeões e
//!        golem vivos (id, posição, vida, profissão, nível, XP, casa/
//!        cama/estação, usos das trocas, descanso) + estado da vila
//!        (quem já nasceu, baús de saque já entregues) para não duplicar
//!        população nem reencher saque ao recarregar.
//!   [v10] cinética própria por dimensão, depois do digital: nós
//!        (posição, manivela restante, slots de máquina, progresso,
//!        itens da correia com progresso, buffer/cooldown do funil,
//!        ângulo visual). Velocidade/stress são recalculados no tick.
//!   [v9] mesmo layout da v8, mais as etapas do plano de autocrafting
//!        recursivo no trabalho da CPU (saída/contagem/lotes/progresso/
//!        reservado/saída pronta por etapa). A versão nova também marca
//!        a correção da colisão de IDs de item (ver migração abaixo).
//!   [v34] progresso global do livro: payload limitado, tamanho e versão
//!        interna anterior, seguidos da marca RCP1. Só existe com progresso.
//!        O CRC protege o conjunto e os guardas antigos usam a versão interna.
//!   crc32 u32 de tudo o que veio antes
//!
//! Saves v1 (sem jogador), v2 (sem XP/fornalhas), v3 (sem baús/botões),
//! v4 (sem encantamentos/armadura), v5 (uma dimensão só), v6 (sem
//! tech), v7 (sem armazenamento digital), v8 (autocrafting de um
//! nível), v9 (sem cinética), v10 (sem aldeões) e v11 (duas
//! dimensões, sem progressão final) continuam carregando: a dimensão
//! final nasce nova da seed derivada e o chefe nasce vivo.
//! o que falta volta padrão/vazio, a
//! dimensão infernal nasce nova da seed derivada, tech/digital nascem
//! vazias e trabalho antigo vira plano de uma etapa só.
//!
//! Migração da colisão de IDs (v8 ou menos): os itens dos blocos de
//! encantamento/preparo usavam o número do bloco (108 estante, 109
//! mesa, 110 bigorna, 113 obsidiana, 114 cana, 115 bloco de ferro),
//! colidindo com materiais mais antigos (108 barra de ferro, 109 barra
//! de cobre, 110 barra de ouro, 113 trigo, 114 sementes, 115 muda).
//! Os itens de bloco foram para 400..405 e os materiais ficaram, então
//! pilha antiga com esses números carrega como o **material**, com a
//! quantidade preservada — nada some nem duplica em contagem. Bloco já
//! colocado no mundo não muda (ID de bloco é outro espaço) e ao
//! quebrar dropa o item novo. A ambiguidade inevitável: pilha de
//! estante/mesa/bigorna/obsidiana/cana/bloco de ferro guardada em
//! inventário/baú/célula de save v5–v8 volta como o material de mesmo
//! número, porque o arquivo não guarda como distinguir. Exceção
//! resgatável: padrão de autocrafting antigo é casado com as receitas
//! conhecidas nas duas interpretações e, se só uma casa, ela vence
//! (ex.: padrão com tábuas+livros saindo 108 é estante, não ferro).
//!
//! RLE funciona muito bem aqui: pedra/ar em sequência viram um run só,
//! então um chunk típico salva em poucos KB.


pub mod end_city_profile;
pub mod shulker_box_archive;
pub mod shulker_box_profile;
#[cfg(feature="qa-composter-hopper-carrier")]
pub mod composter_hopper_profile;
mod arrow_pickup_profile;
mod redstone_block_profile;
mod trim_profile;
mod tartaruga_profile;
mod golfinho_profile;
mod cobre_profile;
mod abelha_profile;
mod raposa_profile;
mod urso_profile;
mod panda_profile;
mod fauna_infernal_profile;
mod cerco_profile;
mod condutor_profile;
pub mod slow_fall_profile;

use std::fmt;
use std::path::Path;

use crate::alchemy::{BrewingStandState, EffectKind};
use crate::block::{BlockId, AIR, BEDROCK, DEEPSLATE};
use crate::chunk::{Chunk, ChunkPos};
use std::collections::HashMap;

use crate::dimension::Dimension;
use crate::endgame::{DragonBoss, DragonPhase, EndgameState};
use crate::enchant::{AnvilState, EnchantSet, EnchantingState};
use crate::furnace::FurnaceState;
use crate::block::FluidKind;
use crate::storage::ChestState;
use crate::digital::{
    CpuState, CraftJob, CraftStep, DriveState, InterfaceMode, InterfaceState, Pattern,
    StorageCell,
};
use crate::kinetic::{BeltItem, KineticNodeState};
use crate::tech::{
    ConduitState, FaceConfig, FaceMode, MachineKind, MachineState, TechState, VoltageTier,
};
use crate::item::{Inventory, ItemId, ItemName, ItemStack, ItemRegistry, INVENTORY_SLOTS};
use crate::math::IVec3;
use crate::math::Vec3;
use crate::survival::{GameMode, SurvivalState};
use crate::mobs::{Mob, MobKind};
use crate::structures::StructureState;
use crate::village::{Profession, VillagerData, VillageState, OFFERS_PER_PROFESSION};
use crate::weather::{Weather, WeatherKind};
use crate::world::World;

const MAGIC: &[u8; 4] = b"DVXL";
/// Versão gravada por padrão (sem estado de ecossistema).
pub const SAVE_VERSION: u32 = 16;
/// Versão gravada quando o mundo tem estado de ecossistema (v10,
/// chave de desenvolvimento). Leitura aceita até esta.
pub const SAVE_VERSION_ECO: u32 = 17;
/// Emitida apenas quando é necessário gravar uma mão secundária:
/// executáveis antigos recusam o arquivo em vez de perder a pilha.
pub const SAVE_VERSION_OFFHAND: u32 = 18;
/// Cavalos presentes: builds antigos rejeitam em vez de perder o animal.
pub const SAVE_VERSION_HORSE: u32 = 19;
pub const SAVE_VERSION_CAMPFIRE: u32 = 20;
pub const SAVE_VERSION_COD: u32 = 21;
// Proveniência que não pode ser reconstruída depois de encher a célula com balde.
pub const SAVE_VERSION_RIVER_SURFACE: u32 = 22;
/// Só quando blocos de baú com pose já usam IDs que o leitor v22
/// não sabe renderizar/interagir. Corpo continua nos chunks RLE.
pub const SAVE_VERSION_CHEST_POSE: u32 = 23;
/// Não permita ao leitor antigo abrir um save cujo voxel já foi
/// transferido para uma entidade em queda ou ficou pendente.
pub const SAVE_VERSION_FALLING: u32 = 24;
/// Comparadores nos chunks editados; impede abrir os IDs como ar.
pub const SAVE_VERSION_COMPARATOR: u32 = 25;
/// Item de comparador em armazenamento vanilla. O escritor v25
/// antigo aceitava sobrescrever um arquivo marcado como v25.
pub const SAVE_VERSION_COMPARATOR_ITEM: u32 = 26;
/// Defumador no chunk ou em estoque vanilla. Usa o FUR existente;
/// o marcador impede leitor antigo de tratar o bloco como ar.
pub const SAVE_VERSION_SMOKER: u32 = 27;
/// Placa de pressão nova em chunk editado; o contato não é persistido.
pub const SAVE_VERSION_STONE_PLATE: u32 = 28;
pub const SAVE_VERSION_POWERED_DOOR: u32 = 29;
pub const SAVE_VERSION_ITEM_FRAME: u32 = 30;
pub const SAVE_VERSION_SHIP_TREASURE: u32 = 31;
pub const SAVE_VERSION_SHULKER: u32 = 32;
pub const SAVE_VERSION_HORSE_ARMOR: u32 = 33;
pub const SAVE_VERSION_DISCOVERY: u32 = 34;
pub const SAVE_VERSION_ENDER_STORAGE: u32 = 38;
pub const SAVE_VERSION_DRAGON_TROPHY: u32 = 39;
pub const SAVE_VERSION_CHORUS_FLOWER: u32 = 40;
pub const SAVE_VERSION_ELYTRA_REPAIR: u32 = 41;
pub const SAVE_VERSION_PHANTOM_REST: u32 = 42;
// 43–45 reservados para perfis QA; este footer é independente deles.
pub const SAVE_VERSION_AQUIFER_PERIMETER: u32 = 46;
// 47 e 48 são envelopes experimentais do relógio/phantom.
pub const SAVE_VERSION_FOOD_EXHAUSTION: u32 = 49;
const FOOD_EXHAUSTION_FOOTER: &[u8;4] = b"FEX1";
pub const SAVE_VERSION_ABSORPTION: u32 = 50;
const ABSORPTION_FOOTER: &[u8;4] = b"ABS1";
// v51 reservado para molduras genéricas na frente paralela.
pub const SAVE_VERSION_EFFECT_PHASE: u32 = 52;
const EFFECT_PHASE_FOOTER: &[u8;4] = b"EPH1";
pub const SAVE_VERSION_GENERAL_ITEM_FRAME:u32=51;
pub const SAVE_VERSION_BEES:u32=56;
pub const SAVE_VERSION_BEE_AGES:u32=57;
pub const SAVE_VERSION_HIVE_BUNDLES:u32=60;
pub const SAVE_VERSION_SIGN_STYLE:u32=61;
pub const SAVE_VERSION_BARREL:u32=77;
pub const SAVE_VERSION_NOTE_BLOCK:u32=93;
pub const SAVE_VERSION_HONEY_BLOCK:u32=64;
pub const SAVE_VERSION_CHAINS:u32=65;
pub const SAVE_VERSION_OAK_AXES:u32=68;
pub const SAVE_VERSION_HANGING_SIGNS:u32=72;
pub const SAVE_VERSION_ARMOR_STANDS:u32=74;
pub const SAVE_VERSION_CLAY_POTS:u32=75;
const GENERAL_ITEM_FRAME_FOOTER:&[u8;4]=b"IFM2";
pub const SAVE_VERSION_SQUID:u32=53;
const SQUID_FOOTER:&[u8;4]=b"SQI1";
const SQUID_ARCHIVE:&[u8;4]=b"SQD1";
pub const SAVE_VERSION_GLOW_FRAME:u32=54;
const GLOW_FRAME_FOOTER:&[u8;4]=b"GFI1";
const GLOW_FRAME_ARCHIVE:&[u8;4]=b"GFR1";
pub const SAVE_VERSION_SIGNS:u32=55;
pub const SAVE_VERSION_SHEEP_COLORS:u32=58;
pub const SAVE_VERSION_MOOSHROOM:u32=66;
pub const SAVE_VERSION_PIG_SADDLE:u32=73;
pub const SAVE_VERSION_WOLVES:u32=76;
const MOOSHROOM_FOOTER:&[u8;4]=b"MCF4";
/// WLF2: same record length, only non-default wolf collars need this version.
pub const SAVE_VERSION_WOLF_COLLARS:u32=79;
pub const SAVE_VERSION_WOLF_VARIANTS:u32=82;
pub const SAVE_VERSION_ARMADILLOS:u32=81;
pub const SAVE_VERSION_ARMADILLO_AGES:u32=85;
pub const SAVE_VERSION_WOLF_ARMOR:u32=88;
const SHEEP_COLOR_FOOTER:&[u8;4]=b"SCF3";
pub const SAVE_VERSION_VILLAGER_RESTOCK:u32=62;
pub const SAVE_VERSION_VILLAGER_INVENTORY:u32=80;
pub const SAVE_VERSION_VILLAGER_BREED:u32=84;
pub const SAVE_VERSION_FISH_BUCKET:u32=94;
mod fish_bucket_profile;
pub const SAVE_VERSION_FISH_SPECIES:u32=96;
mod fish_species_profile;
pub const SAVE_VERSION_PUFFERFISH:u32=99;
pub const SAVE_VERSION_TROPICAL_FISH:u32=102;
/// Camelo/farejador no curral (payload FAR5 em farm_save.rs).
pub const SAVE_VERSION_NEW_MOBS:u32=112; // 103-111 são wrappers externos (husk..redstone QA)
/// Vela/corda: cor por posicao + cordas arquivadas (envelope
/// condicional v115; a frente propôs v113, mas v113 é a nativa
/// do allay/axolote/cabra e v114 a do enfeite — renumerada no
/// merge, envolve v114/v113 e fica dentro das camaras QA).
pub const SAVE_VERSION_VELA_CORDA:u32=115;
const NEW_MOBS_FOOTER:&[u8;4]=b"MOB1";
/// Cabra/axolote/allay no curral (kinds 10..=12 + sufixo ALG1
/// no FAR5); envolve o v112 quando os dois coexistem.
pub const SAVE_VERSION_RESTANTES:u32=113;
const RESTANTES_FOOTER:&[u8;4]=b"MOB2";
mod puffer_profile;
mod tropical_profile;
mod vela_corda_profile;
const VILLAGER_BREED_FOOTER:&[u8;4]=b"VBL4";
const VILLAGER_BREED_ARCHIVE:&[u8;4]=b"VBL1";
const VILLAGER_INVENTORY_FOOTER:&[u8;4]=b"VIN8";
const VILLAGER_INVENTORY_ARCHIVE:&[u8;4]=b"VIN1";
const VILLAGER_RESTOCK_FOOTER:&[u8;4]=b"VRC2";
const VILLAGER_RESTOCK_ARCHIVE:&[u8;4]=b"VRC1";
// Reserved QA envelope: only explicit beacon secondary choices.
#[cfg(feature="experimental-beacon-parity")]
pub const SAVE_VERSION_BEACON_SELECTION:u32=83;
#[cfg(feature="experimental-beacon-parity")]
const BEACON_SELECTION_ARCHIVE:&[u8;4]=b"BCS1";
#[cfg(feature="experimental-beacon-parity")]
const BEACON_SELECTION_FOOTER:&[u8;4]=b"BCS2";
#[cfg(feature="experimental-beacon-parity")]
const MAX_BEACON_SELECTIONS:usize=16384;
#[cfg(feature="experimental-hidden-effects")]
pub const SAVE_VERSION_HIDDEN_EFFECTS:u32=92;
#[cfg(feature="experimental-hidden-effects")]
const HIDDEN_EFFECTS_ARCHIVE:&[u8;4]=b"HEF1";
#[cfg(feature="experimental-hidden-effects")]
const HIDDEN_EFFECTS_FOOTER:&[u8;4]=b"HEF2";
#[cfg(feature="experimental-hidden-effects")]
const MAX_HIDDEN_EFFECTS_BYTES:usize=8+6*(1+8+2+256*5);
pub const SAVE_VERSION_PAINTINGS:u32=63;
const PAINTING_FOOTER:&[u8;4]=b"PNF1";
const PAINTING_ARCHIVE:&[u8;4]=b"PNT1";
const SIGN_FOOTER:&[u8;4]=b"SGN1";
const SIGN_ARCHIVE:&[u8;4]=b"SGT1";
pub const SAVE_VERSION_OBSERVER:u32=59;
pub const SAVE_VERSION_DISPENSER:u32=70;
const OBSERVER_FOOTER:&[u8;4]=b"OBS1";
const OBSERVER_ARCHIVE:&[u8;4]=b"OBT1";
const AQUIFER_FOOTER: &[u8;4] = b"AQF1";
const PHANTOM_REST_FOOTER: &[u8;4] = b"RST1";
const ELYTRA_REPAIR_FOOTER: &[u8; 4] = b"MEM1";
const CHORUS_FLOWER_FOOTER: &[u8; 4] = b"CHR1";
const DRAGON_TROPHY_FOOTER: &[u8; 4] = b"HED1";
const ENDER_STORAGE_FOOTER: &[u8; 4] = b"END1";
// Native wrappers have their own explicit precedence; numeric IDs
// reflect reservation dates and need not increase through the chain.
pub(crate) fn native_save_version(version: u32) -> bool {
    (1..=SAVE_VERSION_DISCOVERY).contains(&version)
        || matches!(version, SAVE_VERSION_ENDER_STORAGE | SAVE_VERSION_DRAGON_TROPHY | SAVE_VERSION_CHORUS_FLOWER | SAVE_VERSION_ELYTRA_REPAIR | SAVE_VERSION_PHANTOM_REST)
        || matches!(version, SAVE_VERSION_AQUIFER_PERIMETER | SAVE_VERSION_FOOD_EXHAUSTION | SAVE_VERSION_ABSORPTION | SAVE_VERSION_GENERAL_ITEM_FRAME | SAVE_VERSION_EFFECT_PHASE | SAVE_VERSION_SQUID | SAVE_VERSION_GLOW_FRAME | SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS | SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK|SAVE_VERSION_NEW_MOBS|SAVE_VERSION_RESTANTES)
}
fn supported_save_version(version:u32)->bool{
    #[cfg(feature="experimental-jukebox")]
    if version==crate::jukebox_archive::VERSION{return true;}
    native_save_version(version)||version==SAVE_VERSION_DISPENSER
}
// Explicit precedence: V92 -> V83 -> V96 -> V94 -> V95 -> V84 -> V80 -> V98 -> V78 -> 70 -> 67 -> native.
// Native, machine and jukebox cannot wrap flight or villager state.
fn supported_pre_farm_version(version:u32)->bool{
    supported_save_version(version)||version==crate::projectile_archive::VERSION||version==arrow_pickup_profile::VERSION
}
fn supported_pre_witch_version(version:u32)->bool{
    supported_pre_farm_version(version)||matches!(version,SAVE_VERSION_VILLAGER_INVENTORY|SAVE_VERSION_VILLAGER_BREED)
}
fn supported_pre_slime_version(version:u32)->bool{supported_pre_witch_version(version)||version==crate::witch::VERSION}
fn supported_pre_husk_version(version:u32)->bool{supported_pre_slime_version(version)||version==crate::slime::VERSION}
fn supported_pre_cave_spider_version(version:u32)->bool{supported_pre_husk_version(version)||version==crate::husk::VERSION}
fn supported_pre_arrow_metadata_version(version:u32)->bool{supported_pre_cave_spider_version(version)||version==crate::cave_spider::VERSION}
fn supported_pre_lingering_version(version:u32)->bool{supported_pre_arrow_metadata_version(version)||version==crate::tipped_arrow::VERSION}
fn supported_pre_fish_version(version:u32)->bool{supported_pre_lingering_version(version)||version==crate::lingering::VERSION}
// The disk API can encounter the two new top-level wrappers, never use
// this predicate for checking an older wrapper's inner version.
#[cfg(feature="qa-camaras")]
mod camaras;
#[cfg(feature="qa-cidade-ancestral")]
mod cidade;
#[cfg(feature="qa-masmorra")]
mod masmorra;
#[cfg(feature="qa-tridente")]
mod tridente;
#[cfg(feature="qa-aldeia")] mod aldeia;
mod brasa;
#[cfg(feature="qa-creeper-archive-native")] mod creeper_native_profile;
#[cfg(feature="qa-creeper-egg-direct")] pub(crate) mod creeper_egg_profile;
#[cfg(feature="qa-creeper-ignite-archive")] mod creeper_ignite_profile;
#[cfg(feature="qa-horse-life-native")] mod horse_life_profile;
#[cfg(feature="qa-equine-cargo-profile")] mod equine_cargo_profile;
#[cfg(feature="qa-skeleton-trap-profile")] mod skeleton_trap_profile;
#[cfg(feature="qa-skeleton-trap-gear-profile")] mod skeleton_gear_profile;
#[cfg(feature="qa-skeleton-trap-arrow-profile")] mod skeleton_arrow_profile;
#[cfg(feature="qa-skeleton-trap-embedded-arrow")] mod embedded_arrow_profile;
#[cfg(feature="qa-ordinary-plain-bow-room")] pub(crate) mod ordinary_plain_bow_profile;
#[cfg(feature="qa-skeleton-trap-items")] pub(crate) mod skeleton_item_profile;
#[cfg(feature="qa-spawn-egg-profile")] pub(crate) mod spawn_egg_profile;
#[cfg(feature="qa-spawn-egg-spawner-profile")] pub(crate) mod egg_spawner_profile;
#[cfg(feature="qa-mycelium-native")] pub(crate) mod mycelium_profile;
#[cfg(feature="qa-skeleton-trap-player-bow")] mod player_gear_arrow_profile;
#[cfg(feature="qa-contact-hostile-archive")] mod contact_hostile_profile;
#[cfg(feature="qa-armadillo-scute-archive")] mod armadillo_scute_profile;
#[cfg(feature="qa-goat-cooldown-profile")] mod goat_cooldown_profile;
#[cfg(feature="qa-parrot-archive")] mod parrot_profile;
#[cfg(feature="qa-ocelot-profile")] mod ocelot_profile;
#[cfg(feature="qa-ocelot-breed-profile")] mod ocelot_breed_profile;
#[cfg(feature="qa-parrot-shoulder-profile")] mod parrot_shoulder_profile;
#[cfg(feature="qa-goat-ram-memory-profile")] mod goat_ram_memory_profile;
fn supported_disk_version(version:u32)->bool{
    #[cfg(feature="qa-spawn-egg-profile")] if version==spawn_egg_profile::VERSION{return true;}
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if version==egg_spawner_profile::VERSION{return true;}
    #[cfg(feature="qa-mycelium-native")] if version==mycelium_profile::VERSION{return true;}
    #[cfg(feature="qa-goat-ram-memory-profile")] if version==goat_ram_memory_profile::VERSION{return true;}
    #[cfg(feature="qa-ocelot-profile")] if version==ocelot_profile::VERSION{return true;}
    #[cfg(feature="qa-ocelot-breed-profile")] if version==ocelot_breed_profile::VERSION{return true;}
    #[cfg(feature="qa-goat-cooldown-profile")] if version==goat_cooldown_profile::VERSION{return true;}
    #[cfg(feature="qa-parrot-shoulder-profile")] if version==parrot_shoulder_profile::VERSION{return true;}
    #[cfg(feature="qa-parrot-archive")] if version==parrot_profile::VERSION{return true;}
    #[cfg(feature="qa-armadillo-scute-archive")] if version==armadillo_scute_profile::VERSION{return true;}
    #[cfg(feature="qa-contact-hostile-archive")] if version==contact_hostile_profile::VERSION{return true;}
    #[cfg(feature="qa-slime-origin-native")] if version==slime_origin_profile::VERSION{return true;}
    #[cfg(feature="qa-slime-occupation-native")] if version==occupation_profile::VERSION{return true;}
    #[cfg(feature="qa-pearl-end-transit-native")] if version==pearl_transit_profile::VERSION{return true;}
    #[cfg(feature="qa-hut-cat-native")] if version==hut_cat_profile::VERSION{return true;}
    #[cfg(feature="qa-native-world-clock")] if version==native_clock_profile::VERSION{return true;}
    #[cfg(feature="qa-endermite-ordinary")] if version==endermite_ordinary_profile::VERSION{return true;}
    #[cfg(feature="qa-pearl-ordinary-archive")] if version==pearl_ordinary_profile::VERSION{return true;}
    #[cfg(feature="qa-composter-common-native")] if version==composter_common_profile::VERSION{return true;}
    #[cfg(feature="qa-common-hopper-native")] if version==common_hopper_profile::VERSION{return true;}
    #[cfg(feature="qa-horse-life-native")] if version==horse_life_profile::VERSION{return true;}
    #[cfg(feature="qa-equine-cargo-profile")] if version==equine_cargo_profile::VERSION{return true;}
    #[cfg(feature="qa-skeleton-egg-app")] if matches!(version,equine_egg_profile::VERSION|equine_egg_profile::ORIGIN_VERSION){return true;}
    #[cfg(feature="qa-skeleton-trap-profile")] if version==skeleton_trap_profile::VERSION{return true;}
    #[cfg(feature="qa-skeleton-trap-gear-profile")] if version==skeleton_gear_profile::VERSION{return true;}
    #[cfg(feature="qa-skeleton-trap-arrow-profile")] if version==skeleton_arrow_profile::VERSION{return true;}
    #[cfg(feature="qa-skeleton-trap-items")] if version==skeleton_item_profile::VERSION{return true;}
    #[cfg(feature="qa-skeleton-trap-player-bow")] if version==player_gear_arrow_profile::VERSION{return true;}
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if version==embedded_arrow_profile::VERSION{return true;}
    if version==brasa::VERSION{return true;}
    #[cfg(feature="qa-creeper-archive-native")] if version==creeper_native_profile::VERSION{return true;}
    #[cfg(feature="qa-creeper-egg-direct")] if version==creeper_egg_profile::VERSION{return true;}
    #[cfg(feature="qa-creeper-ignite-archive")] if version==creeper_ignite_profile::VERSION{return true;}
    #[cfg(feature="qa-aldeia")] if version==aldeia::VERSAO{return true;}
    if version==SAVE_VERSION_VELA_CORDA{return true;}
    #[cfg(feature="qa-camaras")]
    if version == camaras::VERSION { return true; }
    // Sem qa-cidade-ancestral o CTS1 nao e versao suportada: o
    // save da Cidade Ancestral QA e recusado, nunca lido parcial.
    #[cfg(feature="qa-cidade-ancestral")]
    if version==cidade::VERSAO {return true;}
    #[cfg(feature="qa-masmorra")]
    if version==masmorra::VERSAO{return true;}
    #[cfg(feature="qa-tridente")]
    if version==tridente::VERSAO{return true;}
    if crate::block::qa_redstone_block_enabled() && version==redstone_block_profile::VERSION{return true;}
    if version==trim_profile::VERSION{return true;}
    if version==tartaruga_profile::VERSION{return true;}
    if version==golfinho_profile::VERSION{return true;}
    if version==cobre_profile::VERSION{return true;}
    if version==abelha_profile::VERSION{return true;}
    if version==raposa_profile::VERSION{return true;}
    if version==urso_profile::VERSION{return true;}
    if version==panda_profile::VERSION{return true;}
    if version==fauna_infernal_profile::VERSION{return true;}
    if version==cerco_profile::VERSION{return true;}
    if version==condutor_profile::VERSION{return true;}
    #[cfg(feature="experimental-hidden-effects")]
    if version==SAVE_VERSION_HIDDEN_EFFECTS{return true;}
    #[cfg(feature="experimental-beacon-parity")]
    if version==SAVE_VERSION_BEACON_SELECTION{return true;}
    supported_outer_save_version(version)
}
fn supported_outer_save_version(version:u32)->bool{
    supported_pre_tropical_version(version)||version==SAVE_VERSION_TROPICAL_FISH
}
fn supported_pre_tropical_version(version:u32)->bool{supported_pre_puffer_version(version)||version==SAVE_VERSION_PUFFERFISH}
fn supported_pre_puffer_version(version:u32)->bool{supported_pre_fish_species_version(version)||version==SAVE_VERSION_FISH_SPECIES}
fn supported_pre_fish_species_version(version:u32)->bool{supported_pre_fish_version(version)||version==SAVE_VERSION_FISH_BUCKET}
const DISCOVERY_FOOTER: &[u8;4] = b"RCP1";
use crate::vanilla_data::recipe_discovery::DiscoverySave;
const SAVE_FEATURE_CHEST_POSE: u16 = 1;
const SAVE_FEATURE_COMPARATOR: u16 = 2;
const SAVE_FEATURE_SMOKER: u16 = 4;
const SAVE_FEATURE_STONE_PLATE: u16 = 8;
const SAVE_FEATURE_POWERED_DOOR: u16 = 16;
const SAVE_FEATURE_ENDER_CHEST: u16 = 32;
const SAVE_FEATURE_DRAGON_TROPHY: u16 = 64;
const SAVE_FEATURE_SIGN:u16=128;
const SAVE_FEATURE_OBSERVER:u16=256;
const SAVE_FEATURE_DISPENSER:u16=512;

/// Altura do mundo até a v15 (y interno 0..127).
pub const LEGACY_WORLD_HEIGHT: i32 = crate::chunk::LEGACY_WORLD_HEIGHT;
/// Altura do mundo da v16 em diante (y interno 0..255; o Y exibido
/// ao jogador é interno-64, ou seja, -64..191).
pub const MIGRATED_WORLD_HEIGHT: i32 = crate::chunk::WORLD_HEIGHT;
/// Deslocamento em Y aplicado a tudo o que um save v15 ou menos
/// guardava: o mundo antigo (128 de altura) pousa em y96..223 do
/// novo, com 96 camadas de subsolo novo embaixo e 32 de ar acima.
pub const MIGRATION_Y_SHIFT: i32 = crate::chunk::MIGRATION_Y_OFFSET;
/// Blocos por chunk no formato antigo (16×128×16).
pub const LEGACY_CHUNK_VOLUME: usize = 16 * LEGACY_WORLD_HEIGHT as usize * 16;
/// Blocos por chunk no formato v16 (16×256×16).
pub const MIGRATED_CHUNK_VOLUME: usize = 16 * MIGRATED_WORLD_HEIGHT as usize * 16;

/// Deslocamento em Y das posições lidas de um save desta versão:
/// +96 migrando da v15 ou menos, zero já na v16.
fn migration_dy(version: u32) -> i32 {
    if version < 16 {
        MIGRATION_Y_SHIFT
    } else {
        0
    }
}

/// Converte os blocos de um chunk editado antigo (volume 32768,
/// altura 128) para o volume novo (65536, altura 256), deslocando o
/// conteúdo antigo +96 em Y.
///
/// - `generated`: blocos de um chunk recém-gerado na mesma
///   seed/posição, de onde saem as camadas y0..95 do subsolo novo.
///   Só o mundo principal passa `Some`; infernal/final passam `None`
///   e o subsolo nasce ar (o piso/teto antigo continua deslocado).
///   Camadas do gerado acima de y95 são ignoradas de propósito: quem
///   manda em y96..223 é o chunk editado antigo.
/// - No mundo principal, a bedrock das duas camadas inferiores
///   antigas (y0/y1, que pousam em y96/y97) vira DEEPSLATE, senão o
///   piso antigo selaria o subsolo novo. Bedrock em qualquer outra
///   altura antiga — e em qualquer altura das outras dimensões —
///   é preservada.
/// - Acima do conteúdo antigo (y224..255) é ar.
///
/// Devolve `None` se `old` não tiver o volume antigo exato ou se
/// `generated` não tiver camadas suficientes para o subsolo.
pub fn migrate_legacy_chunk_blocks(
    old: &[BlockId],
    dimension: Dimension,
    generated: Option<&[BlockId]>,
) -> Option<Vec<BlockId>> {
    if old.len() != LEGACY_CHUNK_VOLUME {
        return None;
    }
    const LAYER: usize = 16 * 16;
    let shift = MIGRATION_Y_SHIFT as usize;
    let mut blocks = vec![AIR; MIGRATED_CHUNK_VOLUME];
    if dimension == Dimension::Overworld {
        if let Some(generated) = generated {
            let underground = shift * LAYER;
            if generated.len() < underground {
                return None;
            }
            blocks[..underground].copy_from_slice(&generated[..underground]);
        }
    }
    for y in 0..LEGACY_WORLD_HEIGHT as usize {
        let src = &old[y * LAYER..(y + 1) * LAYER];
        let dst_at = (y + shift) * LAYER;
        let dst = &mut blocks[dst_at..dst_at + LAYER];
        dst.copy_from_slice(src);
        if dimension == Dimension::Overworld && y < 2 {
            for block in dst.iter_mut() {
                if *block == BEDROCK {
                    *block = DEEPSLATE;
                }
            }
        }
    }
    Some(blocks)
}

/// Identify the isolated contact carrier without decoding a save.
#[cfg(feature="qa-armadillo-scute-archive")]
pub(crate) fn armadillo_scute_header(path:&Path)->bool{
    let Ok(mut f)=std::fs::File::open(path)else{return false;};
    let mut head=[0u8;8];
    std::io::Read::read_exact(&mut f,&mut head).is_ok()&&save_version_of(&head)==Some(armadillo_scute_profile::VERSION)
}
#[cfg(feature="qa-contact-hostile-archive")]
pub(crate) fn contact_hostile_header(path:&Path)->bool{
    let Ok(mut f)=std::fs::File::open(path)else{return false;};
    let mut head=[0;8];
    std::io::Read::read_exact(&mut f,&mut head).is_ok()&&save_version_of(&head)==Some(contact_hostile_profile::VERSION)
}
/// Versão gravada no cabeçalho de um save em bytes, se o cabeçalho
/// for reconhecível (magic + versão). Não valida CRC nem conteúdo.
pub fn save_version_of(data: &[u8]) -> Option<u32> {
    if data.len() < 8 || &data[..4] != MAGIC {
        return None;
    }
    Some(u32::from_le_bytes(data[4..8].try_into().unwrap()))
}

/// Caminho do backup de migração de um save: o mesmo nome com
/// `.bak` acrescentado, ao lado do original (`mundo.dvxl` vira
/// `mundo.dvxl.bak`, preservando o nome inteiro).
pub fn backup_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".bak");
    std::path::PathBuf::from(name)
}

/// Estado do jogador gravado no save v2 (posição, olhar, spawn, survival).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerSave {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub spawn: Vec3,
    pub survival: SurvivalState,
    #[cfg(feature="qa-parrot-shoulder-profile")] pub(crate) parrot_shoulders:crate::parrot_shoulders::Shoulders,
}

impl PlayerSave {
    pub fn new(pos: Vec3, yaw: f32, pitch: f32, spawn: Vec3, survival: SurvivalState) -> Self {
        Self { pos, yaw, pitch, spawn, survival, #[cfg(feature="qa-parrot-shoulder-profile")] parrot_shoulders:Default::default() }
    }
}

/// Resultado de carregar um save: mundo + jogador (None em save v1).
pub struct SaveGame {
    /// Seed base do save (a de cada dimensão é derivada dela).
    pub base_seed: u64,
    /// Dimensão em que o jogador estava ao salvar.
    pub dimension: Dimension,
    /// Mundo da dimensão ativa (onde o jogador está).
    pub world: World,
    pub player: Option<PlayerSave>,
    /// Fornalhas colocadas no mundo, por posição do bloco.
    pub furnaces: HashMap<IVec3, FurnaceState>,
    /// Baús colocados no mundo, por posição do bloco (v4).
    pub chests: HashMap<IVec3, ChestState>,
    /// Botões de redstone apertados: posição → segundos restantes (v4).
    pub button_timers: HashMap<IVec3, f32>,
    /// Conteúdo das mesas de encantamento por posição (v5).
    pub enchanting: HashMap<IVec3, EnchantingState>,
    /// Conteúdo das bigornas por posição (v5).
    pub anvils: HashMap<IVec3, AnvilState>,
    /// Tech unificada da dimensão ativa (v7; vazia em save antigo).
    pub tech: TechState,
    /// Estado da vila da dimensão ativa (v11; vazio em save antigo).
    pub village_state: VillageState,
    /// Aldeões/golem vivos da dimensão ativa (v11).
    pub village_mobs: Vec<Mob>,
    /// Progressão final da dimensão ativa (v12; padrão em save antigo).
    pub endgame: EndgameState,
    /// Baús de estrutura já entregues na dimensão ativa (v13).
    pub structures: StructureState,
    /// Suportes de poções da dimensão ativa (v14).
    pub brewing: HashMap<IVec3, BrewingStandState>,
    /// Chefe wither vivo na dimensão ativa (v15).
    pub wither: Option<crate::wither::WitherBoss>,
    /// Faróis e efeito escolhido na dimensão ativa (v15).
    pub beacons: HashMap<IVec3, crate::beacon::BeaconState>,
    /// Clima global da dimensão principal (v13; limpo em save antigo).
    pub weather: Weather,
    /// Snapshot textual do ecossistema (v17; None em save antigo ou
    /// mundo que nunca ligou a chave de desenvolvimento).
    pub ecossistema: Option<String>,
    /// Versão do arquivo carregado (para backup antes de regravar).
    pub versao: u32,
    /// Progresso global do jogador, vazio em saves anteriores.
    pub recipe_discovery: DiscoverySave,
    /// Dimensões inativas salvas (v12: infernal+final; v6–v11: uma só;
    /// v5 ou menos: nenhuma, a casca cria as que faltam da seed).
    pub others: Vec<DimensionSave>,
}

/// Mundo + extras de uma dimensão salva (a inativa, no v6).
pub struct DimensionSave {
    pub dimension: Dimension,
    pub world: World,
    pub furnaces: HashMap<IVec3, FurnaceState>,
    pub chests: HashMap<IVec3, ChestState>,
    pub button_timers: HashMap<IVec3, f32>,
    pub enchanting: HashMap<IVec3, EnchantingState>,
    pub anvils: HashMap<IVec3, AnvilState>,
    /// Tech unificada desta dimensão (v7).
    pub tech: TechState,
    /// Estado da vila desta dimensão (v11).
    pub village_state: VillageState,
    /// Aldeões/golem vivos desta dimensão (v11).
    pub village_mobs: Vec<Mob>,
    /// Progressão final desta dimensão (v12).
    pub endgame: EndgameState,
    /// Baús de estrutura já entregues nesta dimensão (v13).
    pub structures: StructureState,
    /// Suportes de poções desta dimensão (v14).
    pub brewing: HashMap<IVec3, BrewingStandState>,
    /// Chefe wither vivo nesta dimensão (v15).
    pub wither: Option<crate::wither::WitherBoss>,
    /// Faróis e efeito escolhido nesta dimensão (v15).
    pub beacons: HashMap<IVec3, crate::beacon::BeaconState>,
}

/// Vila para gravar: estado de materialização + entidades vivas
/// (só aldeão/golem entram; mob comum continua sem persistir).
pub struct VillageSave<'a> {
    pub state: &'a VillageState,
    pub mobs: &'a [Mob],
}

/// Extras do mundo além dos chunks/jogador, agrupados para a assinatura
/// do save não crescer a cada sistema novo.
pub struct SaveExtras<'a> {
    pub furnaces: &'a HashMap<IVec3, FurnaceState>,
    pub chests: &'a HashMap<IVec3, ChestState>,
    pub button_timers: &'a HashMap<IVec3, f32>,
    pub enchanting: &'a HashMap<IVec3, EnchantingState>,
    pub anvils: &'a HashMap<IVec3, AnvilState>,
    /// Tech unificada (v7); None grava vazia.
    pub tech: Option<&'a TechState>,
    /// Vila/aldeões (v11); None grava vazia.
    pub village: Option<VillageSave<'a>>,
    /// Progressão final (v12); None grava padrão (chefe vivo).
    pub endgame: Option<&'a EndgameState>,
    /// Baús de estrutura entregues (v13); None grava nenhum.
    pub structures: Option<&'a StructureState>,
    /// Suportes de poções (v14); None grava nenhum.
    pub brewing: Option<&'a HashMap<IVec3, BrewingStandState>>,
    /// Chefe wither vivo (v15); None grava nenhum.
    pub wither: Option<&'a crate::wither::WitherBoss>,
    /// Faróis (v15); None grava nenhum.
    pub beacons: Option<&'a HashMap<IVec3, crate::beacon::BeaconState>>,
}

#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    BadMagic,
    UnsupportedVersion(u32),
    Truncated,
    ChecksumMismatch,
    CorruptChunk,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "erro de arquivo: {e}"),
            Self::BadMagic => write!(f, "arquivo não é um save deste jogo"),
            Self::UnsupportedVersion(v) => write!(f, "versão de save não suportada: {v}"),
            Self::Truncated => write!(f, "save truncado/corrompido"),
            Self::ChecksumMismatch => write!(f, "checksum do save não confere (corrompido)"),
            Self::CorruptChunk => write!(f, "chunk corrompido no save"),
        }
    }
}
impl std::error::Error for SaveError {}
impl From<std::io::Error> for SaveError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

#[path = "save_phantom_natural.rs"]
mod phantom_natural;
pub use phantom_natural::{load_natural_phantom, save_natural_phantom, split_natural_phantom,
    wrap_natural_phantom, PhantomNaturalSnapshot};

// Ensaio de preservação do relógio natural. A carga normal ainda
// rejeita esta versão para impedir que o App descarte o estado ao salvar.
const EXPERIMENTAL_TIMING_VERSION: u32 = 47;
const EXPERIMENTAL_TIMING_TAG: &[u8; 4] = b"JTM1";

fn timing_body(bytes: &[u8]) -> Result<(&[u8], u32), SaveError> {
    let end = bytes.len().checked_sub(4).filter(|&len| len >= 8).ok_or(SaveError::Truncated)?;
    let (body, checksum) = bytes.split_at(end);
    if body.get(..4) != Some(MAGIC) { return Err(SaveError::BadMagic); }
    if crc32(body) != u32::from_le_bytes(checksum.try_into().unwrap()) {
        return Err(SaveError::ChecksumMismatch);
    }
    Ok((body,u32::from_le_bytes(body[4..8].try_into().unwrap())))
}

/// Anexa metadados a um save já produzido; não altera a API que o
/// jogo usa hoje. A chamada é explícita e mantém os footers internos.
pub fn wrap_experimental_timing(
    mut bytes: Vec<u8>,
    clock: crate::phantom_attempt::JavaWorldClock,
    occupied: &crate::phantom_attempt::JavaChunkOccupation,
) -> Result<Vec<u8>,SaveError> {
    let (body, inner) = timing_body(&bytes)?;
    if !supported_outer_save_version(inner) { return Err(SaveError::UnsupportedVersion(inner)); }
    let timing = crate::phantom_attempt::encode_java_world_timing(clock, occupied)
        .ok_or(SaveError::CorruptChunk)?;
    bytes.truncate(body.len());
    bytes[4..8].copy_from_slice(&EXPERIMENTAL_TIMING_VERSION.to_le_bytes());
    bytes.extend_from_slice(&timing);
    bytes.extend_from_slice(&(timing.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&inner.to_le_bytes());
    bytes.extend_from_slice(EXPERIMENTAL_TIMING_TAG);
    bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
    Ok(bytes)
}

/// Extrai o save byte a byte e devolve o estado separado. Só o
/// chamador que também persiste esse estado deve abrir este envelope.
pub fn split_experimental_timing(
    bytes: &[u8],
) -> Result<(Vec<u8>, crate::phantom_attempt::JavaWorldClock, crate::phantom_attempt::JavaChunkOccupation), SaveError> {
    let (body, outer) = timing_body(bytes)?;
    if outer != EXPERIMENTAL_TIMING_VERSION { return Err(SaveError::UnsupportedVersion(outer)); }
    let foot = body.len().checked_sub(12).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
    if &body[foot+8..] != EXPERIMENTAL_TIMING_TAG { return Err(SaveError::CorruptChunk); }
    let len = u32::from_le_bytes(body[foot..foot+4].try_into().unwrap()) as usize;
    let inner = u32::from_le_bytes(body[foot+4..foot+8].try_into().unwrap());
    if !supported_outer_save_version(inner) { return Err(SaveError::UnsupportedVersion(inner)); }
    let start = foot.checked_sub(len).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
    let (clock, occupied) = crate::phantom_attempt::decode_java_world_timing(&body[start..foot])
        .ok_or(SaveError::CorruptChunk)?;
    let mut plain = body[..start].to_vec();
    plain[4..8].copy_from_slice(&inner.to_le_bytes());
    plain.extend_from_slice(&crc32(&plain).to_le_bytes());
    Ok((plain,clock,occupied))
}

pub fn world_to_bytes(world: &World) -> Vec<u8> {
    game_to_bytes(world, None, &HashMap::new())
}

/// Slot no formato v5: item, quantidade, durabilidade, encantamentos
/// empacotados e nome da bigorna.
fn write_slot(out: &mut Vec<u8>, slot: Option<ItemStack>) {
    #[cfg(feature="qa-item-components-live")]
    assert!(slot.is_none_or(|s|s.components.is_empty()),"typed slot must have authenticated projection");
    match slot {
        None => {
            out.extend_from_slice(&0u16.to_le_bytes());
            out.push(0);
            out.extend_from_slice(&0xFFFFu16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.push(0);
        }
        Some(stack) => {
            out.extend_from_slice(&stack.item.0.to_le_bytes());
            out.push(stack.count);
            // Campo de desgaste sempre FFFF para colmeia/ninho;
            // v60 reserva os demais valores desses IDs para identidade.
            // Fish payload has a disjoint, item-specific tagged encoding.
            // V94 checks every claim and refuses a bare tagged legacy save.
            let raw=stack.fish_bucket_health.map(|h|h.encode())
                .or_else(||stack.hive_payload.map(|id|id.get())).unwrap_or_else(||stack.durability.unwrap_or(0xFFFF));
            out.extend_from_slice(&raw.to_le_bytes());
            // Enfeite de armadura no byte alto livre do campo de
            // encantamentos (bits 24..32); 0 = sem enfeite, entao
            // pilha comum grava identico ao formato antigo.
            let packed = stack.enchants.pack()
                | (stack.trim.map(|t| t.code() as u32).unwrap_or(0) << 24);
            out.extend_from_slice(&packed.to_le_bytes());
            match stack.name {
                Some(name) => {
                    out.push(name.as_str().len() as u8);
                    out.extend_from_slice(name.as_str().as_bytes());
                }
                None => out.push(0),
            }
        }
    }
}

#[cfg(feature="qa-equine-cargo-core")]
pub(crate) fn equine_cargo_slot_valid(s:ItemStack,items:&crate::item::ItemRegistry)->bool{
    // This selected carrier supports only stacks with an exact native slot
    // representation and no external owner ID. Fish health is encoded in
    // the slot itself and is retained only when the exact roundtrip matches.
    if !crate::item::persistable_stack(s,items)||s.hive_payload.is_some()||s.shulker_box.is_some()
        ||matches!(s.item.0,3700|3800|4100|4101){return false;}
    let mut bytes=Vec::with_capacity(34);write_slot(&mut bytes,Some(s));
    let mut r=Reader{data:&bytes,at:0};
    r.slot(5).ok().flatten()==Some(s)&&r.at==bytes.len()
}
/// ALZ1 cargo uses legacy v5 slots and no auxiliary item claims.
#[cfg(feature="qa-aldeia")]
pub(crate) fn alz1_cargo_stack(s:ItemStack,items:&crate::item::ItemRegistry)->bool{
    // The typed/noncanonical stack must never reach write_slot's
    // authenticated-component assertion or silently lose a sidecar.
    if !crate::item::persistable_stack(s,items)||s.hive_payload.is_some()
        ||s.shulker_box.is_some()||s.fish_bucket_health.is_some()
        ||matches!(s.item.0,3700|3800|4100|4101){return false;}
    let mut bytes=Vec::with_capacity(34);write_slot(&mut bytes,Some(s));
    let mut r=Reader{data:&bytes,at:0};
    r.slot(5).ok().flatten()==Some(s)&&r.at==bytes.len()
}

pub fn game_to_bytes(
    world: &World,
    player: Option<&PlayerSave>,
    furnaces: &HashMap<IVec3, FurnaceState>,
) -> Vec<u8> {
    let empty_chests = HashMap::new();
    let empty_buttons = HashMap::new();
    let empty_enchanting = HashMap::new();
    let empty_anvils = HashMap::new();
    game_to_bytes_extras(
        world,
        player,
        &SaveExtras {
            furnaces,
            chests: &empty_chests,
            button_timers: &empty_buttons,
            enchanting: &empty_enchanting,
            anvils: &empty_anvils,
            tech: None,
            village: None,
            endgame: None,
        structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        },
    )
}

pub fn game_to_bytes_extras(
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
) -> Vec<u8> {
    // API antiga (uma dimensão ativa): a seed do mundo vira a seed base
    // e as outras duas dimensões vão vazias (terreno nasce da seed
    // derivada ao entrar). Quem tem os estados usa a de baixo.
    let empty_worlds: Vec<World> = Dimension::ALL
        .into_iter()
        .filter(|dim| *dim != world.dimension)
        .map(|dim| World::new_dimension(world.seed, dim))
        .collect();
    let empty_furnaces = HashMap::new();
    let empty_chests = HashMap::new();
    let empty_buttons = HashMap::new();
    let empty_enchanting = HashMap::new();
    let empty_anvils = HashMap::new();
    let empty_extras = SaveExtras {
        furnaces: &empty_furnaces,
        chests: &empty_chests,
        button_timers: &empty_buttons,
        enchanting: &empty_enchanting,
        anvils: &empty_anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let others: Vec<(&World, &SaveExtras)> =
        empty_worlds.iter().map(|w| (w, &empty_extras)).collect();
    game_to_bytes_dimensions(world.seed, world, player, extras, &others)
}

/// Save completo sem clima explícito (API antiga/testes): grava clima
/// limpo inicial da seed. A casca usa a variante com clima abaixo.
pub fn game_to_bytes_dimensions(
    base_seed: u64,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
) -> Vec<u8> {
    game_to_bytes_dimensions_weather(
        base_seed,
        world,
        player,
        extras,
        others,
        &Weather::new(base_seed),
    )
}

/// Save v16 completo: seed base + dimensão ativa (mundo/jogador/extras)
/// + contagem e seção de cada dimensão inativa + clima global.
pub fn game_to_bytes_dimensions_weather(
    base_seed: u64,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
    weather: &Weather,
) -> Vec<u8> {
    game_to_bytes_dimensions_weather_ecossistema(
        base_seed, world, player, extras, others, weather, None,
    )
}

/// Somente estoques vanilla que já têm serialização. Não busca blocos,
/// não percorre chunks e não consulta inventários da automação Tech.
struct VanillaSavedSlots<'a> {
    furnaces: &'a HashMap<IVec3, FurnaceState>,
    chests: &'a HashMap<IVec3, ChestState>,
    enchanting: &'a HashMap<IVec3, EnchantingState>,
    anvils: &'a HashMap<IVec3, AnvilState>,
    brewing: Option<&'a HashMap<IVec3, BrewingStandState>>,
}

impl<'a> From<&SaveExtras<'a>> for VanillaSavedSlots<'a> {
    fn from(extras: &SaveExtras<'a>) -> Self {
        Self { furnaces: extras.furnaces, chests: extras.chests, enchanting: extras.enchanting,
            anvils: extras.anvils, brewing: extras.brewing }
    }
}

fn saved_item_matches(slot: Option<ItemStack>, item: ItemId) -> bool {
    slot.is_some_and(|stack| stack.item == item && stack.count > 0)
}




/// Resumo conservador antes de olhar os voxels. IDs acima da
/// máscara sinalizam "talvez"; o trecho real ainda é a prova.
fn world_references_honey_block(world:&World)->bool{
    world.chunks().any(|c|c.section_summaries().iter().enumerate().any(|(n,summary)|
        summary.any_id(|id|id==crate::block::HONEY_BLOCK)
        &&c.blocks()[n*crate::chunk::SECTION_VOLUME..(n+1)*crate::chunk::SECTION_VOLUME].contains(&crate::block::HONEY_BLOCK)))
}
/// Só os cinco estados novos; LOG/Y e item LOG antigos não mudam versão.
fn world_references_axial_oak(world:&World)->bool{
    let axial=|id:BlockId|(650..=654).contains(&id.0);
    world.chunks().any(|c|c.section_summaries().iter().enumerate().any(|(n,summary)|
        summary.any_id(axial)&&c.blocks()[n*crate::chunk::SECTION_VOLUME..(n+1)*crate::chunk::SECTION_VOLUME].iter().any(|&id|axial(id))))
}
fn world_references_chain(world:&World)->bool{
    world.chunks().any(|c|c.section_summaries().iter().enumerate().any(|(n,summary)|
        summary.any_id(|id|crate::block::chain_axis(id).is_some())
        &&c.blocks()[n*crate::chunk::SECTION_VOLUME..(n+1)*crate::chunk::SECTION_VOLUME].iter().any(|&id|crate::block::chain_axis(id).is_some())))
}
fn world_references_note_block(w:&World)->bool{
    w.chunks().any(|c|c.section_summaries().iter().enumerate().filter(|(_,s)|s.any_id(crate::note_block::is_note)).any(|(n,_)|
        c.blocks()[n*crate::chunk::SECTION_VOLUME..(n+1)*crate::chunk::SECTION_VOLUME].iter().any(|&id|crate::note_block::is_note(id))))
}
fn world_references_barrel(w:&World)->bool{
    w.chunks().any(|c|c.section_summaries().iter().enumerate().filter(|(_,s)|s.any_id(crate::barrel::is_barrel)).any(|(n,_)|
        c.blocks()[n*crate::chunk::SECTION_VOLUME..(n+1)*crate::chunk::SECTION_VOLUME].iter().any(|&id|crate::barrel::is_barrel(id))))
}

pub(crate) fn tech_references_item(tech:&TechState,item:ItemId)->bool{
    let slot=|s|saved_item_matches(s,item);
    let amounts=|a:&[(ItemId,u32)]|a.iter().any(|&(id,_)|id==item);
    let buffer=|s:Option<(ItemId,u32)>|s.is_some_and(|(id,_)|id==item);
    tech.machines.values().any(|m|[m.input,m.fuel,m.output].into_iter().any(slot))
        ||tech.conduits.values().any(|c|slot(c.item_buffer)||c.faces.iter().any(|f|f.filter==Some(item)))
        ||tech.kinetic.nodes.values().any(|n|slot(n.input)||slot(n.output)||slot(n.hopper_buffer)
            ||n.progress_item==Some(item)||n.belt_items.iter().any(|b|slot(Some(b.stack))))
        ||tech.digital.drives.values().any(|d|d.cells.iter().any(|c|c.contents.contains_key(&item)))
        ||tech.digital.interfaces.values().any(|i|slot(i.buffer)||i.filter==Some(item))
        ||tech.digital.cpus.values().any(|cpu|
            cpu.patterns.iter().any(|p|p.output==item||amounts(&p.inputs))
            ||cpu.job.as_ref().is_some_and(|j|j.output==item||amounts(&j.inputs)||amounts(&j.reserved)
                ||amounts(&j.missing)||buffer(j.output_buffer)||j.steps.iter().any(|s|s.output==item
                    ||amounts(&s.inputs)||amounts(&s.reserved)||buffer(s.output_buffer))))
}
fn world_references_clay_pots(w:&World)->bool{
    let valid=|id:BlockId|id==crate::block::CLAY||crate::flower_pot::Pot::from_id(id).is_some();
    // Only edited chunks are serialized. A generated clay bank in a
    // resident cold chunk is not a POT1 claim and is regenerated later.
    w.chunks().filter(|c| c.edited).any(|c|c.section_summaries().iter().enumerate().any(|(n,sum)|
        sum.any_id(valid)&&c.blocks()[n*crate::chunk::SECTION_VOLUME..(n+1)*crate::chunk::SECTION_VOLUME].iter().any(|&id|valid(id))))
}


fn player_save_has_item(player: Option<&PlayerSave>, item: ItemId) -> bool {
    player.is_some_and(|p| {
        let s = &p.survival;
        saved_item_matches(s.offhand(), item)
            || s.inventory.slots.iter().chain(&s.armor).any(|&slot| saved_item_matches(slot, item))
    })
}

impl VanillaSavedSlots<'_> {
    fn has_item(&self, world: &World, item: ItemId) -> bool {
        let matches = |slot| saved_item_matches(slot, item);
        world.drop_records().iter().any(|drop| matches(Some(drop.stack)))
            ||world.dispensers.inventories.values().any(|i|i.slots.iter().copied().any(matches))
            || self.chests.values().any(|chest| chest.slots.iter().copied().any(matches))
            || self.anvils.values().any(|a| matches(a.left) || matches(a.right))
            || self.furnaces.values().any(|f| f.inventory_slots().into_iter().any(matches))
            || self.enchanting.values().any(|e| matches(e.item) || matches(e.lapis))
            || self.brewing.is_some_and(|stands| stands.values().any(|s|
                matches(s.ingredient) || matches(s.fuel) || s.bottles.into_iter().any(matches)))
    }
}


fn push_component_claim(out:&mut Vec<ItemStack>,slot:Option<ItemStack>,accept:fn(ItemStack)->bool){
    if let Some(s)=slot.filter(|s|accept(*s)){out.push(s);}
}
fn push_hive_claim(out:&mut Vec<ItemStack>,slot:Option<ItemStack>){push_component_claim(out,slot,|s|s.hive_payload.is_some());}
fn collect_survival_component_claims(s:&SurvivalState,out:&mut Vec<ItemStack>,accept:fn(ItemStack)->bool){
    push_component_claim(out,s.offhand(),accept);
    for &slot in s.inventory.slots.iter().chain(&s.armor){push_component_claim(out,slot,accept);}
    if let Some(c)=s.ender_storage(){for &slot in &c.slots{push_component_claim(out,slot,accept);}}
}
pub(crate) fn collect_survival_hive_claims(s:&SurvivalState,out:&mut Vec<ItemStack>){collect_survival_component_claims(s,out,|s|s.hive_payload.is_some());}
fn player_hive_claims(player:Option<&PlayerSave>,out:&mut Vec<ItemStack>){
    if let Some(p)=player{collect_survival_hive_claims(&p.survival,out);}
}
fn dimension_component_claims(world:&World,slots:&VanillaSavedSlots<'_>,tech:Option<&TechState>,live_drops:Option<&[crate::drops::DroppedItem]>,out:&mut Vec<ItemStack>,accept:fn(ItemStack)->bool,include_extra:bool){
    for d in live_drops.unwrap_or_else(||world.drop_records()){push_component_claim(out,Some(d.stack),accept);}
    for machine in world.dispensers.inventories.values(){for &slot in &machine.slots{push_component_claim(out,slot,accept);}}
    if live_drops.is_some(){for &(_,stack) in &world.dispensers.orphaned{push_component_claim(out,Some(stack),accept);}}

    for f in world.item_frames(){push_component_claim(out,f.content,accept);}
    for c in world.campfire_records(){for slot in c.slots.iter().flatten(){push_component_claim(out,Some(slot.input),accept);}}
    for c in slots.chests.values(){for &s in &c.slots{push_component_claim(out,s,accept);}}
    for f in slots.furnaces.values(){for s in f.inventory_slots(){push_component_claim(out,s,accept);}}
    for a in slots.anvils.values(){push_component_claim(out,a.left,accept);push_component_claim(out,a.right,accept);}
    for e in slots.enchanting.values(){push_component_claim(out,e.item,accept);push_component_claim(out,e.lapis,accept);}
    if let Some(brewing)=slots.brewing{for b in brewing.values(){
        push_component_claim(out,b.ingredient,accept);push_component_claim(out,b.fuel,accept);for s in b.bottles{push_component_claim(out,s,accept);}
    }}
    if let Some(tech)=tech{
        for m in tech.machines.values(){for s in [m.input,m.fuel,m.output]{push_component_claim(out,s,accept);}}
        for c in tech.conduits.values(){push_component_claim(out,c.item_buffer,accept);}
        for i in tech.digital.interfaces.values(){push_component_claim(out,i.buffer,accept);}
        for k in tech.kinetic.nodes.values(){
            for s in [k.input,k.output,k.hopper_buffer]{push_component_claim(out,s,accept);}
            for b in &k.belt_items{push_component_claim(out,Some(b.stack),accept);}
            if include_extra{if let Some(tail)=&k.hopper_extra_qa{for &s in tail.iter(){push_component_claim(out,s,accept);}}}
        }
    }
}

#[cfg(feature="qa-item-components-live")]
fn typed_slot(s:ItemStack)->bool{!s.components.is_empty()}
#[cfg(feature="qa-item-components-live")]
pub(crate) fn collect_typed_survival(s:&SurvivalState,out:&mut Vec<ItemStack>){
    collect_survival_component_claims(s,out,typed_slot);
}
#[cfg(feature="qa-item-components-live")]
pub(crate) fn collect_typed_dim(w:&World,e:&SaveExtras<'_>,live:Option<&[crate::drops::DroppedItem]>,out:&mut Vec<ItemStack>){
    dimension_component_claims(w,&VanillaSavedSlots::from(e),e.tech,live,out,typed_slot,true);
    for stand in w.armor_stands(){for &s in &stand.armor{push_component_claim(out,s,typed_slot);}}
    for row in w.wolf_records(){push_component_claim(out,row.armor,typed_slot);}
    for row in w.farm_records(){match row.extra{
        Some(crate::farm_save::FarmExtra::Allay{given,carry})=>{push_component_claim(out,given,typed_slot);push_component_claim(out,carry,typed_slot);}
        Some(crate::farm_save::FarmExtra::Fox{held,..})=>push_component_claim(out,held,typed_slot),
        _=>{}
    }}
    if let Some(farm)=&w.villager_farm{for inv in farm.inventories.values(){for &s in &inv.slots{push_component_claim(out,s,typed_slot);}}}
    if let Some(v)=&e.village{for m in v.mobs{
        for s in [m.allay_given(),m.allay_carry(),m.fox_held(),m.wolf_armor()]{push_component_claim(out,s,typed_slot);}
    }}
    if let Some(end)=e.endgame{for projectile in &end.projectiles{push_component_claim(out,projectile.arrow_pickup,typed_slot);}}
    #[cfg(feature="experimental-jukebox")]
    for r in w.jukeboxes.occupied.values(){push_component_claim(out,Some(r.stack),typed_slot);}
}
#[cfg(feature="qa-item-components-live")]
fn typed_claims(player:Option<&PlayerSave>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<ItemStack>{
    let mut out=Vec::new();
    if let Some(p)=player{collect_typed_survival(&p.survival,&mut out);}
    collect_typed_dim(world,extras,None,&mut out);
    for (w,e) in others{collect_typed_dim(w,e,None,&mut out);}
    out
}
fn dimension_hive_claims(world:&World,slots:&VanillaSavedSlots<'_>,tech:Option<&TechState>,live_drops:Option<&[crate::drops::DroppedItem]>,out:&mut Vec<ItemStack>){
    dimension_component_claims(world,slots,tech,live_drops,out,|s|s.hive_payload.is_some(),true);
}
pub(crate) fn collect_live_hive_dimension(world:&World,extras:&SaveExtras<'_>,drops:&[crate::drops::DroppedItem],out:&mut Vec<ItemStack>){
    dimension_hive_claims(world,&VanillaSavedSlots::from(extras),extras.tech,Some(drops),out);
}
pub(crate) fn collect_shulker_hive_claims(boxes:&crate::shulker_box::ShulkerBoxes,out:&mut Vec<ItemStack>){
    for row in boxes.records.values(){for &slot in &row.chest.slots{push_hive_claim(out,slot);}}
}
fn live_hive_claims(player:Option<&PlayerSave>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<ItemStack>{
    let mut out=Vec::new();player_hive_claims(player,&mut out);
    dimension_hive_claims(world,&VanillaSavedSlots::from(extras),extras.tech,None,&mut out);
    for (w,e) in others{dimension_hive_claims(w,&VanillaSavedSlots::from(*e),e.tech,None,&mut out);}
    out
}
fn validate_live_hives_mode(packed:bool,player:Option<&PlayerSave>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Result<(),SaveError>{
    let claims=live_hive_claims(player,world,extras,others);
    let valid=player.map_or(claims.is_empty(),|p|p.survival.hive_bundles.validate_claims(claims));
    if !valid{return Err(SaveError::CorruptChunk);}
    let items=ItemRegistry::new();
    trim_profile::validate_live(player,world,extras,others,&items)?;
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        if !w.bees.hive_names.is_empty()&&!w.bees.valid(w){return Err(SaveError::CorruptChunk);}
        if !w.dispensers.valid_with_packed(w,&items,packed){return Err(SaveError::CorruptChunk);}
    }
    Ok(())
}
fn validate_live_hives(player:Option<&PlayerSave>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Result<(),SaveError>{
    validate_live_hives_mode(false,player,world,extras,others)
}
pub(crate) fn validate_hive_bundle_game(game:&SaveGame,boxes:Option<&crate::shulker_box::ShulkerBoxes>)->Result<(),SaveError>{
    let mut claims=Vec::new();
    player_hive_claims(game.player.as_ref(),&mut claims);
    let slots=VanillaSavedSlots{furnaces:&game.furnaces,chests:&game.chests,enchanting:&game.enchanting,
        anvils:&game.anvils,brewing:Some(&game.brewing)};
    dimension_hive_claims(&game.world,&slots,Some(&game.tech),None,&mut claims);
    for d in &game.others{
        let s=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        dimension_hive_claims(&d.world,&s,Some(&d.tech),None,&mut claims);
    }
    if let Some(boxes)=boxes{collect_shulker_hive_claims(boxes,&mut claims);}
    if !game.player.as_ref().map_or(claims.is_empty(),|p|p.survival.hive_bundles.validate_claims(claims)){return Err(SaveError::CorruptChunk);}
    Ok(())
}


#[cfg(feature="experimental-jukebox")]
fn jukebox_item(id:ItemId)->bool{id==crate::jukebox::JUKEBOX_ITEM||crate::jukebox::disc_name(id).is_some()}
#[cfg(feature="experimental-jukebox")]
fn jukebox_slot(s:Option<ItemStack>)->bool{s.is_some_and(|s|s.count>0&&jukebox_item(s.item))}
#[cfg(feature="experimental-jukebox")]
fn jukebox_player_content(player:Option<&PlayerSave>)->bool{
    player.is_some_and(|p|{
        let s=&p.survival;
        jukebox_slot(s.offhand())||s.inventory.slots.iter().chain(&s.armor).copied().any(jukebox_slot)
            ||s.ender_storage().is_some_and(|c|c.slots.iter().copied().any(jukebox_slot))
    })
}
#[cfg(feature="experimental-jukebox")]
fn jukebox_tech_content(tech:&TechState)->bool{
    tech.machines.values().any(|n|[n.input,n.fuel,n.output].into_iter().any(jukebox_slot))
        ||tech.conduits.values().any(|n|jukebox_slot(n.item_buffer)||n.faces.iter().any(|f|f.filter.is_some_and(jukebox_item)))
        ||tech.kinetic.nodes.values().any(|n|[n.input,n.output,n.hopper_buffer].into_iter().any(jukebox_slot)
            ||n.hopper_slots_qa().into_iter().any(jukebox_slot)
            ||n.progress_item.is_some_and(jukebox_item)
            ||n.belt_items.iter().any(|b|jukebox_slot(Some(b.stack))))
        ||tech.digital.drives.values().any(|d|d.cells.iter().any(|c|c.contents.keys().copied().any(jukebox_item)))
        ||tech.digital.interfaces.values().any(|i|i.filter.is_some_and(jukebox_item)||jukebox_slot(i.buffer))
        ||tech.digital.cpus.values().any(|cpu|{
            let entries=|v:&[(ItemId,u32)]|v.iter().any(|(id,_)|jukebox_item(*id));
            cpu.patterns.iter().any(|p|jukebox_item(p.output)||entries(&p.inputs))
                ||cpu.job.as_ref().is_some_and(|j|jukebox_item(j.output)||entries(&j.inputs)||entries(&j.reserved)||entries(&j.missing)
                    ||j.output_buffer.is_some_and(|(id,_)|jukebox_item(id))
                    ||j.steps.iter().any(|s|jukebox_item(s.output)||entries(&s.inputs)||entries(&s.reserved)||s.output_buffer.is_some_and(|(id,_)|jukebox_item(id))))
        })
}
#[cfg(feature="experimental-jukebox")]
fn jukebox_world_content(world:&World,slots:VanillaSavedSlots<'_>,tech:Option<&TechState>)->bool{
    if !world.jukeboxes.is_empty()||world.chunks().filter(|c|c.edited).any(|c|c.blocks().contains(&crate::jukebox::JUKEBOX_BLOCK))
        ||world.item_frames().iter().any(|f|jukebox_slot(f.content))||tech.is_some_and(jukebox_tech_content){return true;}
    (crate::jukebox::JUKEBOX_ITEM.0..=crate::jukebox::DISC_LAST).any(|id|slots.has_item(world,ItemId(id)))
}
#[cfg(feature="experimental-jukebox")]
fn jukebox_loaded_content(g:&SaveGame)->bool{
    if jukebox_player_content(g.player.as_ref()){return true;}
    let slots=VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)};
    jukebox_world_content(&g.world,slots,Some(&g.tech))||g.others.iter().any(|d|{
        let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        jukebox_world_content(&d.world,slots,Some(&d.tech))
    })
}
/// Como a de cima, com o snapshot do ecossistema: com estado, grava
/// v17 (seção depois do clima); sem estado, grava v16 idêntico ao da
/// v9. É o que mantém a chave desligada sem efeito no formato.
#[allow(clippy::too_many_arguments)]
pub fn game_to_bytes_dimensions_weather_ecossistema(
    base_seed: u64,
    world: &World,
    player: Option<&PlayerSave>,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
    weather: &Weather,
    ecossistema: Option<&str>,
) -> Vec<u8> {
    #[cfg(feature="qa-item-components-live")]
    if !typed_claims(player,world,extras,others).is_empty(){return Vec::new();}
    #[cfg(feature="qa-ordinary-plain-bow-room")] if !ordinary_plain_bow_profile::valid_write(base_seed,world,player,extras,others){return Vec::new()}
    let base=game_to_bytes_body(base_seed,world,player,extras,others,weather,ecossistema,None,false);
    wrap_beacon_effects(tropical_profile::wrap_game(puffer_profile::wrap_game(fish_species_profile::wrap_game(fish_bucket_profile::wrap_game(wrap_lingering(wrap_arrow_metadata(wrap_slime_witch(wrap_villager_inventory(wrap_projectiles(base,world,extras,others),world,others),world,others),world,extras,others),world,extras,others),world,player,extras,others), world,player,extras,others),world,player,extras,others),world,player,extras,others),world,player,extras,others,false)
}
#[allow(unused_variables,unused_mut)]
fn wrap_beacon_effects(mut out:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Vec<u8>{
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{ordinary_plain_bow_profile::trace_bytes("before_outer_profiles",&out);}
    #[cfg(feature="qa-mycelium-native")]
    let mycelium_guard=match mycelium_profile::begin_writer_inner(world,player,extras,others,packed){Ok(v)=>v,Err(_)=>return Vec::new()};
    #[cfg(feature="qa-creeper-egg-direct")]
    let creeper_egg_guard=match creeper_egg_profile::begin_writer_inner(world,player,extras,others,packed){Ok(v)=>v,Err(_)=>return Vec::new()};
    #[cfg(feature="qa-spawn-egg-spawner-profile")]
    let station_guard=match egg_spawner_profile::begin_writer_inner(world,others,packed){Ok(v)=>v,Err(_)=>return Vec::new()};
    #[cfg(feature="qa-skeleton-egg-app")]
    let equine_egg_guard=match equine_egg_profile::begin_writer_inner(world,player,extras,others,packed){Ok(v)=>v,Err(_)=>return Vec::new()};
    #[cfg(feature="experimental-beacon-parity")]
    {
        let mut selected:Vec<_>=std::iter::once((world,extras)).chain(others.iter().copied())
            .flat_map(|(w,e)|e.beacons.into_iter().flat_map(|map|map.iter())
                .filter_map(move |(pos,state)|state.explicit_secondary.map(|choice|(w.dimension.id(),*pos,state.effect,choice))))
            .collect();
        selected.sort_by_key(|(d,p,_,_)|(*d,p.x,p.y,p.z));
        if !selected.is_empty(){
            out.truncate(out.len()-4);
            let start=out.len();out.extend_from_slice(BEACON_SELECTION_ARCHIVE);
            out.extend_from_slice(&(selected.len() as u32).to_le_bytes());
            for (dim,pos,primary,secondary) in selected{
                out.push(dim);for n in [pos.x,pos.y,pos.z]{out.extend_from_slice(&n.to_le_bytes());}
                out.push(primary.map(|e|e.id()).unwrap_or(255));
                out.push(match secondary{crate::beacon::BeaconSecondary::None=>0,crate::beacon::BeaconSecondary::Regeneration=>1,crate::beacon::BeaconSecondary::Upgrade=>2});
            }
            let size=(out.len()-start) as u32;
            let inner:[u8;4]=out[4..8].try_into().unwrap();
            out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(BEACON_SELECTION_FOOTER);
            out[4..8].copy_from_slice(&SAVE_VERSION_BEACON_SELECTION.to_le_bytes());
            let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());
        }
    }
    #[cfg(feature="experimental-hidden-effects")]
    if let Some(hidden)=player.and_then(|p|p.survival.hidden_effects.as_deref()){
        out.truncate(out.len()-4);
        let start=out.len();out.extend_from_slice(HIDDEN_EFFECTS_ARCHIVE);
        out.extend_from_slice(&(hidden.tracks.len()as u32).to_le_bytes());
        for track in &hidden.tracks{
            out.push(track.kind.id());out.extend_from_slice(&track.phase.to_bits().to_le_bytes());
            out.extend_from_slice(&(track.layers.len()as u16).to_le_bytes());
            for layer in &track.layers{out.push(layer.amplifier);out.extend_from_slice(&layer.ticks.to_le_bytes());}
        }
        let size=(out.len()-start)as u32;let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(HIDDEN_EFFECTS_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_HIDDEN_EFFECTS.to_le_bytes());
        let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());
    }
    let out = if crate::block::qa_redstone_block_enabled(){redstone_block_profile::wrap(out,world,player,extras,others)}
    else{out};
    // Ordem dos envelopes, de dentro para fora: resto/v113 nativa
    // -> v114 enfeite -> v115 vela/corda -> v116 tartaruga ->
    // v118 golfinho -> v119 cobre -> v120 abelha/betula ->
    // v121 raposa -> v122 urso -> v124 fauna infernal ->
    // v125 cerco -> CAM1 camaras QA -> CTS1 cidade QA (o mais
    // externo, como no PR #154). A leitura espelha esta ordem.
    let out = trim_profile::wrap(out,world,player,extras,others);
    let out = vela_corda_profile::wrap_game(out,world,others);
    // Tartaruga (v116) por fora da vela/corda, dentro das camaras.
    let out = tartaruga_profile::wrap(out,world,player,extras,others);
    // Golfinho (v118) por fora da tartaruga, dentro das camaras.
    let out = golfinho_profile::wrap(out,world,player,others);
    // Cobre (v119) por fora do golfinho, dentro das camaras.
    let out = cobre_profile::wrap(out,world,player,extras,others);
    // Abelha/betula (v120) por fora do cobre, dentro das camaras.
    let out = abelha_profile::wrap(out,world,player,extras,others);
    // Raposa (v121) por fora da abelha, dentro das camaras.
    let out = raposa_profile::wrap(out,world,others);
    // Urso polar (v122) por fora da raposa, dentro das camaras.
    let out = urso_profile::wrap(out,world,others);
    // Panda (v123) por fora do urso, dentro das camaras.
    let out = panda_profile::wrap(out,world,others);
    // Fauna infernal (v124) por fora do panda (v123), dentro das camaras.
    let out = fauna_infernal_profile::wrap(out,world,player,extras,others);
    // Cerco a vila (v125) por fora da fauna (v124), dentro das camaras.
    let out = cerco_profile::wrap(out,world,player,extras,others);
    // Condutor oceanico (v126) por fora do cerco (v125), dentro das camaras.
    let out = condutor_profile::wrap(out,world,player,extras,others);
    #[cfg(feature="qa-camaras")]
    let out = camaras::wrap(out, world, player, extras, others, packed);
    #[cfg(feature="qa-cidade-ancestral")]
    let out = cidade::gravar(out,world,player,extras,others,packed);
    // Masmorra QA (MSR1) por fora de tudo, como no PR #157.
    #[cfg(feature="qa-masmorra")] let out=masmorra::gravar(out,world,others);
    // Tridente QA (TRI1) por fora da masmorra (porte PR #158).
    #[cfg(feature="qa-tridente")] let out=tridente::gravar(out,world,player,extras,others);
    // Aldeia zumbi QA (ALZ1) por fora de tudo (porte PR #159):
    // a leitura desembrulha primeiro e recorre na cadeia G35.
    #[cfg(feature="qa-aldeia")] let out=aldeia::gravar(out,world,extras,others);
    #[cfg(feature="qa-composter-common-native")] let out=composter_common_profile::wrap(out,world,others);
    #[cfg(feature="qa-common-hopper-native")] let out=common_hopper_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-hut-cat-native")] let out=hut_cat_profile::wrap(out,world,others);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{ordinary_plain_bow_profile::trace_bytes("pre_NWC1",&out);}
    #[cfg(feature="qa-native-world-clock")] let out=native_clock_profile::wrap(out,world,others);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{ordinary_plain_bow_profile::trace_bytes("post_NWC1",&out);}
    #[cfg(feature="qa-slime-occupation-native")] let out=occupation_profile::wrap(out,world,others);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{ordinary_plain_bow_profile::trace_bytes("post_OCC1",&out);}
    #[cfg(feature="qa-slime-origin-native")] let out=slime_origin_profile::wrap(out,world,others);
    let out=brasa::wrap(out,world,extras,others);
    #[cfg(feature="qa-creeper-archive-native")] let out=creeper_native_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-creeper-ignite-archive")] let out=creeper_ignite_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-horse-life-native")] let out=horse_life_profile::wrap(out,world,others);
    #[cfg(feature="qa-endermite-ordinary")] let out=endermite_ordinary_profile::wrap(out,world,others);
    #[cfg(feature="qa-pearl-ordinary-archive")] let out=pearl_ordinary_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-pearl-end-transit-native")] let out=pearl_transit_profile::wrap(out,world,others);
    #[cfg(feature="qa-contact-hostile-archive")] let out=contact_hostile_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-armadillo-scute-archive")] let out=armadillo_scute_profile::wrap(out,world,others);
    // The signed goat and parrot scopes cannot share one live save.
    #[cfg(all(feature="qa-goat-cooldown-profile",feature="qa-parrot-archive"))]
    if std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|!w.goat_cooldowns.is_empty()){
        let bodies=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|!w.parrot_records().is_empty());
        #[cfg(feature="qa-parrot-shoulder-profile")] let bodies=bodies||player.is_some_and(|p|p.parrot_shoulders.slots.iter().any(Option::is_some));
        if bodies{return Vec::new();}
    }
    #[cfg(feature="qa-goat-ram-memory-profile")]
    if std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|!w.goat_ram_memories.is_empty())
        &&std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|!w.goat_cooldowns.is_empty()){return Vec::new();}
    #[cfg(all(feature="qa-goat-ram-memory-profile",feature="qa-parrot-archive"))]
    if std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|!w.goat_ram_memories.is_empty()){
        let birds=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|!w.parrot_records().is_empty());
        #[cfg(feature="qa-parrot-shoulder-profile")] let birds=birds||player.is_some_and(|p|p.parrot_shoulders.slots.iter().any(Option::is_some));
        if birds{return Vec::new();}
    }
    #[cfg(feature="qa-goat-cooldown-profile")] let out=goat_cooldown_profile::wrap(out,world,others);
    #[cfg(feature="qa-parrot-archive")] let out=parrot_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-parrot-shoulder-profile")] let out=parrot_shoulder_profile::wrap(out,world,player,extras,others);
    #[cfg(feature="qa-goat-ram-memory-profile")] let out=goat_ram_memory_profile::wrap(out,world,others);
    #[cfg(feature="qa-ocelot-profile")] let out=ocelot_profile::wrap(out,world,player,extras,others);
    #[cfg(feature="qa-ocelot-breed-profile")] let out=ocelot_breed_profile::wrap(out,world,others);
    #[cfg(feature="qa-equine-cargo-profile")] let out=equine_cargo_profile::wrap(out,world,others);
    #[cfg(feature="qa-skeleton-trap-profile")] let out=skeleton_trap_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-skeleton-trap-gear-profile")] let out=skeleton_gear_profile::wrap(out,world,extras,others);
    #[cfg(all(feature="qa-skeleton-trap-arrows",not(feature="qa-skeleton-trap-arrow-profile")))] if std::iter::once(extras).chain(others.iter().map(|(_,e)|*e)).filter_map(|e|e.endgame).any(|s|s.projectiles.iter().any(|p|p.trap_arrow.is_some())){return Vec::new();}
    #[cfg(feature="qa-skeleton-trap-arrow-profile")] let out=skeleton_arrow_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-skeleton-trap-player-bow")] let out=player_gear_arrow_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] let out=embedded_arrow_profile::wrap(out,world,extras,others);
    #[cfg(feature="qa-spawn-egg-profile")] let out=spawn_egg_profile::wrap(out,world,player,extras,others,packed);
    #[cfg(feature="qa-spawn-egg-spawner-profile")] drop(station_guard);
    #[cfg(feature="qa-spawn-egg-spawner-profile")] let out=egg_spawner_profile::wrap(out,world,others,packed);
    #[cfg(feature="qa-creeper-egg-direct")] drop(creeper_egg_guard);
    #[cfg(feature="qa-creeper-egg-direct")] let out=creeper_egg_profile::wrap(out,world,player,extras,others,packed);
    #[cfg(feature="qa-mycelium-native")] drop(mycelium_guard);
    #[cfg(feature="qa-mycelium-native")] let out=mycelium_profile::wrap(out,world,player,extras,others,packed);
    #[cfg(feature="qa-skeleton-egg-app")] drop(equine_egg_guard);
    #[cfg(feature="qa-skeleton-egg-app")] let out=equine_egg_profile::wrap(out,world,player,extras,others,packed);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{ordinary_plain_bow_profile::trace_bytes("before_OBP1",&out);}
    #[cfg(feature="qa-ordinary-plain-bow-room")] let out=ordinary_plain_bow_profile::wrap(out,world,extras);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{ordinary_plain_bow_profile::trace_bytes("after_OBP1",&out);}
    out
}
fn wrap_slime_witch(base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    let worlds=||std::iter::once(world).chain(others.iter().map(|(w,_)|*w));
    crate::cave_spider::wrap(crate::husk::wrap(crate::slime::wrap(crate::witch::wrap(base,worlds()),worlds()),worlds()),worlds())
}
fn wrap_lingering(base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    let states=std::iter::once((world,extras)).chain(others.iter().copied()).filter_map(|(w,e)|e.endgame.map(|s|(w.dimension,s)));
    crate::lingering::wrap(base,states)
}
fn wrap_arrow_metadata(base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    let states=std::iter::once((world,extras)).chain(others.iter().copied()).filter_map(|(w,e)|e.endgame.map(|s|(w.dimension,s)));
    crate::tipped_arrow::wrap(base,states,std::iter::once(world).chain(others.iter().map(|(w,_)|*w)))
}
fn wrap_projectiles(base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    let states:Vec<_>=std::iter::once((world,extras)).chain(others.iter().copied())
        .filter_map(|(w,e)|e.endgame.map(|s|(w.dimension,s))).collect();
    #[cfg(feature="qa-ordinary-plain-bow-room")] if world.ordinary_plain_bow_owner {
        #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] ordinary_plain_bow_profile::trace_bytes("pre_PRJ1",&base);
        let flight=crate::projectile_archive::wrap_plain_bow(base,states.iter().copied());
        #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] {
            ordinary_plain_bow_profile::trace_bytes("post_PRJ1",&flight);
            if let Ok((_,raw))=crate::projectile_archive::split_game(&flight){eprintln!("OBP_TRACE PRJ1 payload={} dims={:?}",raw.len(),raw.get(4));}
        }
        let flight=arrow_pickup_profile::wrap_game(flight,states);
        #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] ordinary_plain_bow_profile::trace_bytes("post_pickup",&flight);
        return flight;
    }
    let flight=crate::projectile_archive::wrap_game(base,states.iter().copied());
    arrow_pickup_profile::wrap_game(flight,states)
}

// The v70 machine payload remains outermost. The v67 digest is over the
// exact DVXL below that jukebox wrapper, never over a reconstructed machine.
#[cfg(feature="experimental-jukebox")]
fn split_machine_outer(data:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if data.len()<24||save_version_of(data)!=Some(SAVE_VERSION_DISPENSER){return Err(SaveError::CorruptChunk);}
    let (body,checksum)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;
    if &body[f+8..]!=b"DPT1"{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if n<8||inner<SAVE_VERSION||(!native_save_version(inner)&&inner!=crate::jukebox_archive::VERSION){return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    if &body[start..start+4]!=b"DPR1"{return Err(SaveError::CorruptChunk);}
    let mut base=body[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    Ok((base,&body[start..f]))
}
#[cfg(feature="experimental-jukebox")]
fn wrap_machine_payload(mut base:Vec<u8>,payload:&[u8])->Result<Vec<u8>,SaveError>{
    let inner=save_version_of(&base).filter(|&v|native_save_version(v)||v==crate::jukebox_archive::VERSION).ok_or(SaveError::CorruptChunk)?;
    let len=u32::try_from(payload.len()).map_err(|_|SaveError::CorruptChunk)?;
    base.truncate(base.len()-4);base.extend_from_slice(payload);
    base.extend_from_slice(&len.to_le_bytes());base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(b"DPT1");
    base[4..8].copy_from_slice(&SAVE_VERSION_DISPENSER.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());Ok(base)
}

/// Preserve the existing VIN1/VIN8 encoding. The base is the complete
/// byte-exact game, including machine/jukebox when enabled; no older
/// native envelope may wrap V80 or accept V80 as an inner version.
fn wrap_villager_inventory(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let farms:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter(|w|w.villager_farm.is_some()).collect();
    if farms.is_empty(){return wrap_villager_breed(base,world,others);}
    let inner:[u8;4]=base[4..8].try_into().unwrap();
    base.truncate(base.len()-4);let start=base.len();base.extend_from_slice(VILLAGER_INVENTORY_ARCHIVE);
    base.push(farms.len()as u8);
    for w in farms{
        base.push(w.dimension.id());
        let state=w.villager_farm.as_ref().unwrap();
        let mut records:Vec<_>=state.inventories.iter().filter(|(_,v)|!v.is_empty()).collect();
        records.sort_unstable_by_key(|(id,_)|**id);
        base.extend_from_slice(&(records.len()as u32).to_le_bytes());
        for (id,inv) in records{
            base.extend_from_slice(&id.to_le_bytes());
            for slot in inv.slots{write_slot(&mut base,slot);}
        }
    }
    let size=(base.len()-start)as u32;
    base.extend_from_slice(&size.to_le_bytes());base.extend_from_slice(&inner);base.extend_from_slice(VILLAGER_INVENTORY_FOOTER);
    base[4..8].copy_from_slice(&SAVE_VERSION_VILLAGER_INVENTORY.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());wrap_villager_breed(base,world,others)
}

fn wrap_villager_breed(mut out:Vec<u8>,world:&World,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let births:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter(|w|w.villager_breed.is_some()).collect();
    if !births.is_empty(){
        out.truncate(out.len()-4);let start=out.len();out.extend_from_slice(VILLAGER_BREED_ARCHIVE);
        out.push(births.len()as u8);
        for w in births{
            let b=w.villager_breed.as_ref().unwrap();out.push(w.dimension.id());
            out.extend_from_slice(&b.serial.to_le_bytes());out.extend_from_slice(&b.rng.to_le_bytes());
            let mut records:Vec<_>=b.records.iter().filter(|(_,v)|!v.empty()).collect();
            records.sort_unstable_by_key(|(id,_)|**id);
            out.extend_from_slice(&(records.len()as u32).to_le_bytes());
            for (id,life) in records{
                out.extend_from_slice(&id.to_le_bytes());out.extend_from_slice(&life.age.to_le_bytes());out.push(life.food);
            }
        }
        let size=(out.len()-start)as u32;
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(VILLAGER_BREED_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_VILLAGER_BREED.to_le_bytes());
        let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn game_to_bytes_with_discoveries(
    base_seed:u64, world:&World, player:&PlayerSave, extras:&SaveExtras,
    others:&[(&World,&SaveExtras)], weather:&Weather, ecossistema:Option<&str>, progress:&DiscoverySave,
) -> Result<Vec<u8>,SaveError> {
    game_to_bytes_with_discoveries_mode(base_seed,world,player,extras,others,weather,ecossistema,progress,false)
}
/// Hidden V36/V37/V105 payloads cannot independently claim CAM1/CTS1.
/// Used by transfer preflight and the archive readers/writers.
pub(crate) fn shulker_optional_qa_stack_supported(_stack:ItemStack)->bool{
    #[cfg(feature="qa-spawn-egg-catalog")] if crate::spawn_egg::catalog_by_item(_stack.item).is_some(){return false;}
    #[cfg(feature="qa-camaras")]
    if camaras::qa_stack(_stack){return false;}
    #[cfg(feature="qa-cidade-ancestral")]
    if cidade::qa_stack(_stack){return false;}
    true
}
/// A signed shulker scope is distinct from the Astra scenes. A legacy
/// conservative empty CAM1/CTS1 wrapper may be opened, but a real claim
/// (including active scene state) cannot be smuggled under the SHK header.
fn validate_shulker_astra_scope(_game:&SaveGame)->Result<(),SaveError>{
    // ALG1 stores canonical item/count in separate farm extras; ordinary
    // dimension_component_claims does not walk them. Reject actual Astra
    // items here, not ordinary compact carriers or their existing codec.
    #[cfg(any(feature="qa-camaras",feature="qa-cidade-ancestral"))]
    if std::iter::once(&_game.world).chain(_game.others.iter().map(|d|&d.world))
        .flat_map(|w|w.farm_records()).any(|r|match r.extra{
            Some(crate::farm_save::FarmExtra::Allay{given,carry})=>[given,carry].into_iter().flatten().any(|s|!shulker_optional_qa_stack_supported(s)),
            Some(crate::farm_save::FarmExtra::Fox{held,..})=>held.is_some_and(|s|!shulker_optional_qa_stack_supported(s)),
            _=>false,
        }){return Err(SaveError::CorruptChunk);}
    // Private OMN1/2 is an actual Astra claim even with no chamber item
    // or room state. SHK archives have an independent signed scope.
    #[cfg(feature="qa-omen-app")]
    if std::iter::once(&_game.world).chain(_game.others.iter().map(|d|&d.world))
        .any(|w|w.camaras.saved_omen.is_some()){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-camaras")]
    if camaras::has_claims(_game)||std::iter::once(&_game.world).chain(_game.others.iter().map(|d|&d.world))
        .any(|w|w.camaras.pressagio||w.camaras.agouro!=0||!w.camaras.salas.is_empty()){
        return Err(SaveError::CorruptChunk);
    }
    #[cfg(feature="qa-cidade-ancestral")]
    if cidade::has_claims(_game)||std::iter::once(&_game.world).chain(_game.others.iter().map(|d|&d.world))
        .any(|w|cidade::estado_ativo(&w.cidade)){return Err(SaveError::CorruptChunk);}
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn game_to_bytes_shulker_projection(
    base_seed:u64, world:&World, player:&PlayerSave, extras:&SaveExtras,
    others:&[(&World,&SaveExtras)], weather:&Weather, ecossistema:Option<&str>, progress:&DiscoverySave,
) -> Result<Vec<u8>,SaveError> {
    game_to_bytes_with_discoveries_mode(base_seed,world,player,extras,others,weather,ecossistema,progress,true)
}
#[allow(clippy::too_many_arguments)]
fn game_to_bytes_with_discoveries_mode(
    base_seed:u64, world:&World, player:&PlayerSave, extras:&SaveExtras,
    others:&[(&World,&SaveExtras)], weather:&Weather, ecossistema:Option<&str>, progress:&DiscoverySave,packed:bool,
) -> Result<Vec<u8>,SaveError> {
    #[cfg(feature="qa-ordinary-plain-bow-room")] {
        let valid=ordinary_plain_bow_profile::valid_write(base_seed,world,Some(player),extras,others);
        #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{ordinary_plain_bow_profile::trace_write(base_seed,world,extras,others,valid);}
        if !valid{return Err(SaveError::CorruptChunk)}
    }
    let base=game_to_bytes_with_discoveries_inner(base_seed,world,player,extras,others,weather,ecossistema,progress,packed);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] if world.ordinary_plain_bow_owner{match &base{Ok(bytes)=>ordinary_plain_bow_profile::trace_bytes("discovery_inner",bytes),Err(err)=>eprintln!("OBP_TRACE discovery_inner_error {err:?}")}}
    let base=base?;
    Ok(wrap_beacon_effects(tropical_profile::wrap_game(puffer_profile::wrap_game(fish_species_profile::wrap_game(fish_bucket_profile::wrap_game(wrap_lingering(wrap_arrow_metadata(wrap_slime_witch(wrap_villager_inventory(wrap_projectiles(base,world,extras,others),world,others),world,others),world,extras,others),world,extras,others),world,Some(player),extras,others),world,Some(player),extras,others),world,Some(player),extras,others),world,Some(player),extras,others),world,Some(player),extras,others,packed))
}
#[allow(clippy::too_many_arguments)]
fn game_to_bytes_with_discoveries_inner(
    base_seed:u64, world:&World, player:&PlayerSave, extras:&SaveExtras,
    others:&[(&World,&SaveExtras)], weather:&Weather, ecossistema:Option<&str>, progress:&DiscoverySave, packed:bool,
) -> Result<Vec<u8>,SaveError> {
    #[cfg(feature="qa-item-components-live")]
    if !typed_claims(Some(player),world,extras,others).is_empty(){return Err(SaveError::CorruptChunk);}
    validate_live_hives_mode(packed,Some(player),world,extras,others)?;
    cerco_profile::validate_mansion_live(world,extras,others)?;
    #[cfg(feature="qa-omen-app")]
    camaras::validate_live_omen(world,others)?;
    let encoded=if progress.known.is_empty() && progress.criteria.is_empty() { None }
        else { Some(progress.encode().ok_or(SaveError::CorruptChunk)?) };
    let base=game_to_bytes_body(base_seed,world,Some(player),extras,others,weather,ecossistema,encoded.as_deref(),packed);
    #[cfg(feature="experimental-jukebox")]
    {
        use crate::jukebox::Jukeboxes;
        let mut boxes=Jukeboxes::default();
        let mut content=jukebox_player_content(Some(player));
        for (w,e) in std::iter::once((world,extras)).chain(others.iter().copied()){
            // O App arquiva a ejeção como drop antes do snapshot;
            // impedir callers diretos de perder esse conteúdo em trânsito.
            if w.has_jukebox_removals(){return Err(SaveError::CorruptChunk);}
            content |= jukebox_world_content(w,VanillaSavedSlots::from(e),e.tech);
            for (&a,&r) in &w.jukeboxes.occupied{
                if a.dimension!=w.dimension||boxes.occupied.insert(a,r).is_some(){return Err(SaveError::CorruptChunk);}
            }
        }
        if !content&&boxes.is_empty(){return Ok(base);}
        let wrap=|bytes|crate::jukebox_archive::wrap_game(bytes,&boxes,content,|a|{
            std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
                w.dimension==a.dimension&&w.is_resident(a.pos)&&w.get_block(a.pos)==crate::jukebox::JUKEBOX_BLOCK)
        }).map_err(|_|SaveError::CorruptChunk);
        if save_version_of(&base)==Some(SAVE_VERSION_DISPENSER){
            let (inner,payload)=split_machine_outer(&base)?;
            return wrap_machine_payload(wrap(inner)?,payload);
        }
        return wrap(base);
    }
    #[cfg(not(feature="experimental-jukebox"))]
    Ok(base)
}

#[allow(clippy::too_many_arguments)]
fn game_to_bytes_body(
    base_seed:u64, world:&World, player:Option<&PlayerSave>, extras:&SaveExtras,
    others:&[(&World,&SaveExtras)], weather:&Weather, ecossistema:Option<&str>, discovery:Option<&[u8]>, packed:bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    let offhand = player.and_then(|player| player.survival.offhand());
    let horses = !world.horse_records().is_empty() || others.iter().any(|(w,_)| !w.horse_records().is_empty());
    let cooking = !world.campfire_records().is_empty()
        || others.iter().any(|(w,_)|!w.campfire_records().is_empty());
    let cod = !world.cod_records().is_empty() || others.iter().any(|(w,_)|!w.cod_records().is_empty());
    let river_world = std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .find(|w| w.dimension == Dimension::Overworld && w.chunks().any(|chunk| {
            chunk.edited && chunk.river_columns().is_some_and(|c|c.iter().any(|&code|code!=0))
        }));
    let mut version = if river_world.is_some() {
        SAVE_VERSION_RIVER_SURFACE
    } else if cod {
        SAVE_VERSION_COD
    } else if cooking {
        SAVE_VERSION_CAMPFIRE
    } else if horses {
        SAVE_VERSION_HORSE
    } else if offhand.is_some() {
        SAVE_VERSION_OFFHAND
    } else if ecossistema.is_some() {
        SAVE_VERSION_ECO
    } else {
        SAVE_VERSION
    };
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&base_seed.to_le_bytes());
    out.push(world.dimension.id());
    let mut chunk_features = write_chunks(&mut out, world);
    write_player(&mut out, player);
    write_extras(&mut out, extras);
    out.push(others.len().min(255) as u8);
    for (other_world, other_extras) in others {
        out.push(other_world.dimension.id());
        chunk_features |= write_chunks(&mut out, other_world);
        write_extras(&mut out, other_extras);
    }
    let has_vanilla_item = |item| player_save_has_item(player, item)
        || VanillaSavedSlots::from(extras).has_item(world, item)
        || others.iter().any(|(w, extra)| VanillaSavedSlots::from(*extra).has_item(w, item));
    let sentries = std::iter::once((world, extras))
        .chain(others.iter().copied())
        .find(|(w, _)| w.dimension == Dimension::Final)
        .and_then(|(_, e)| e.endgame.map(|end| &end.shulkers))
        .filter(|shulkers| !shulkers.guards.is_empty());
    let horses_v2 = std::iter::once(world).chain(others.iter().map(|(w, _)| *w))
        .flat_map(World::horse_records).any(|h| h.armor.is_some() || h.health.fract() != 0.);
    if horses_v2 {
        version = SAVE_VERSION_HORSE_ARMOR;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if sentries.is_some() {
        version = SAVE_VERSION_SHULKER;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if !world.ship_treasures().is_empty() || others.iter().any(|(w,_)| !w.ship_treasures().is_empty()) {
        version = SAVE_VERSION_SHIP_TREASURE;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if !world.item_frames().is_empty() || others.iter().any(|(w,_)| !w.item_frames().is_empty()) {
        version = SAVE_VERSION_ITEM_FRAME;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if chunk_features & SAVE_FEATURE_POWERED_DOOR != 0 {
        version = SAVE_VERSION_POWERED_DOOR;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if chunk_features & SAVE_FEATURE_STONE_PLATE != 0 {
        version = SAVE_VERSION_STONE_PLATE;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if chunk_features & SAVE_FEATURE_SMOKER != 0 || has_vanilla_item(crate::item::ITEM_SMOKER) {
        version = SAVE_VERSION_SMOKER;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if has_vanilla_item(crate::item::ITEM_COMPARATOR) {
        version = SAVE_VERSION_COMPARATOR_ITEM;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if chunk_features & SAVE_FEATURE_COMPARATOR != 0 {
        version = SAVE_VERSION_COMPARATOR;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if !world.falling_records().is_empty() || others.iter().any(|(w,_)|!w.falling_records().is_empty()) {
        version = SAVE_VERSION_FALLING;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    } else if chunk_features & SAVE_FEATURE_CHEST_POSE != 0 {
        version = SAVE_VERSION_CHEST_POSE;
        out[4..8].copy_from_slice(&version.to_le_bytes());
    }
    // Clima global (v13): tipo, segundos restantes e estado do RNG.
    out.push(weather.kind.id());
    out.extend_from_slice(&weather.remaining.to_le_bytes());
    out.extend_from_slice(&weather.rng_state().to_le_bytes());
    // Ecossistema (v17): flag + tamanho + snapshot textual.
    if let Some(texto) = ecossistema {
        out.push(1);
        out.extend_from_slice(&(texto.len() as u32).to_le_bytes());
        out.extend_from_slice(texto.as_bytes());
    } else if version >= SAVE_VERSION_OFFHAND {
        out.push(0); // v18 mantém a flag ecológica do layout v17
    }
    write_farm_archives(&mut out, world, others);
    write_ground_archives(&mut out, DROP_ARCHIVES, world, others, World::drop_records, write_drop);
    write_ground_archives(&mut out, ORB_ARCHIVES, world, others, World::orb_records, write_orb);
    write_ground_archives(&mut out, BOAT_ARCHIVES, world, others, World::boat_records, write_boat);
    write_ground_archives(&mut out, CART_ARCHIVES, world, others, World::cart_records, write_cart);
    if horses_v2 {
        write_ground_archives(&mut out, HORSE_ARMOR_ARCHIVES, world, others, World::horse_records, write_horse_v2);
    } else {
        write_ground_archives(&mut out, HORSE_ARCHIVES, world, others, World::horse_records, write_horse);
    }
    write_ground_archives(&mut out, CAMPFIRE_ARCHIVES, world, others, World::campfire_records, write_campfire);
    write_ground_archives(&mut out, COD_ARCHIVES, world, others, World::cod_records, write_cod);
    write_ground_archives(&mut out, FALL_ARCHIVES, world, others, World::falling_records, write_fall);
    let modern_frames=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .any(|w|w.item_frames().len()>crate::item_frame::MAX_LEGACY_FRAMES
            || w.item_frames().iter().any(|&f|!f.legacy_compatible()));
    if modern_frames {
        write_ground_archives(&mut out, GENERAL_ITEM_FRAME_ARCHIVE, world, others, World::item_frames, write_general_item_frame);
    }else{
        write_ground_archives(&mut out, ITEM_FRAME_ARCHIVE, world, others, World::item_frames, write_item_frame);
    }
    write_ground_archives(&mut out, SHIP_TREASURE_ARCHIVE, world, others, World::ship_treasures, write_ship_treasure);
    if let Some(sentries) = sentries { write_shulkers(&mut out, sentries); }
    if let Some(w) = river_world { write_river_surface(&mut out,w); }
    if let Some(stack) = offhand {
        out.extend_from_slice(OFFHAND_ARCHIVE);
        let size_at = out.len();
        out.push(0);
        let payload_at = out.len();
        write_slot(&mut out, Some(stack));
        out[size_at] = (out.len() - payload_at) as u8;
    }
    if let Some(payload)=discovery {
        // Mantém a versão interna original: os guardas estritos dos
        // arquivos HOR2/SHK1 e das demais extensões continuam valendo.
        out.extend_from_slice(payload);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(DISCOVERY_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_DISCOVERY.to_le_bytes());
    }
    let ender_storage = player.and_then(|p| p.survival.ender_storage());
    if ender_storage.is_some() || chunk_features & SAVE_FEATURE_ENDER_CHEST != 0
        || has_vanilla_item(crate::item::ITEM_ENDER_CHEST)
    {
        let payload_at = out.len();
        if let Some(chest) = ender_storage {
            for &slot in &chest.slots {
                write_slot(&mut out, slot);
            }
        }
        let size = (out.len() - payload_at) as u32;
        let inner_version: [u8; 4] = out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&inner_version);
        out.extend_from_slice(ENDER_STORAGE_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_ENDER_STORAGE.to_le_bytes());
    }
    let head = crate::item::ITEM_DRAGON_HEAD;
    if chunk_features & SAVE_FEATURE_DRAGON_TROPHY != 0 || has_vanilla_item(head)
        || ender_storage.is_some_and(|c|c.slots.iter().any(|&stack|saved_item_matches(stack,head)))
    {
        let inner_version: [u8; 4] = out[4..8].try_into().unwrap();
        out.extend_from_slice(&inner_version);
        out.extend_from_slice(DRAGON_TROPHY_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_DRAGON_TROPHY.to_le_bytes());
    }
    let flower=crate::item::ITEM_CHORUS_FLOWER;
    if has_vanilla_item(flower)
        || ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,flower)))
    {
        let base: [u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&base);
        out.extend_from_slice(CHORUS_FLOWER_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_CHORUS_FLOWER.to_le_bytes());
    }
    let membrane=crate::item::ITEM_PHANTOM_MEMBRANE;
    if has_vanilla_item(membrane)
        || ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,membrane)))
    {
        let base: [u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&base);
        out.extend_from_slice(ELYTRA_REPAIR_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_ELYTRA_REPAIR.to_le_bytes());
    }
    if let Some(nanos) = player.map(|p| p.survival.phantom_rest.persisted()).filter(|&ns|ns!=0) {
        let base: [u8;4] = out[4..8].try_into().unwrap();
        out.extend_from_slice(&nanos.to_le_bytes());
        out.extend_from_slice(&base);
        out.extend_from_slice(PHANTOM_REST_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_PHANTOM_REST.to_le_bytes());
    }
    if let Some(overworld) = std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .find(|w| w.dimension == Dimension::Overworld)
    {
        write_aquifer_perimeter(&mut out, overworld);
    }
    // A exaustão anterior a v49 era esquecida ao sair do mundo.
    // O footer externo preserva os layouts internos, e impede que um
    // leitor antigo descarte silenciosamente o efeito Fome ou o esforço.
    if let Some(st) = player.map(|p| &p.survival).filter(|st| {
        st.exhaustion != 0.0 || st.effects.has(EffectKind::Hunger)
    }) {
        let inner: [u8;4] = out[4..8].try_into().unwrap();
        out.extend_from_slice(&st.exhaustion.to_le_bytes());
        out.extend_from_slice(&inner);
        out.extend_from_slice(FOOD_EXHAUSTION_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_FOOD_EXHAUSTION.to_le_bytes());
    }
    if let Some(st) = player.map(|p| &p.survival).filter(|st| st.effects.has(EffectKind::Absorption)) {
        let inner: [u8;4] = out[4..8].try_into().unwrap();
        out.extend_from_slice(&st.absorption().to_le_bytes());
        out.extend_from_slice(&inner);
        out.extend_from_slice(ABSORPTION_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_ABSORPTION.to_le_bytes());
    }
    let frame_item=crate::item::ITEM_ITEM_FRAME;
    if modern_frames || has_vanilla_item(frame_item)
        || ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,frame_item))) {
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&inner);
        out.extend_from_slice(GENERAL_ITEM_FRAME_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_GENERAL_ITEM_FRAME.to_le_bytes());
    }
    if let Some(st) = player.map(|p| &p.survival) {
        let mask = st.effects.java_periodic_mask();
        if mask != 0 || st.effects.has(EffectKind::Nausea) {
            let inner: [u8;4] = out[4..8].try_into().unwrap();
            out.extend_from_slice(&mask.to_le_bytes());
            out.extend_from_slice(&inner);
            out.extend_from_slice(EFFECT_PHASE_FOOTER);
            out[4..8].copy_from_slice(&SAVE_VERSION_EFFECT_PHASE.to_le_bytes());
        }
    }
    let squid_item=[crate::item::ITEM_INK_SAC,crate::item::ITEM_GLOW_INK_SAC].into_iter().any(|item|
        has_vanilla_item(item)||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,item))));
    let sq_start=out.len();
    write_ground_archives(&mut out,SQUID_ARCHIVE,world,others,World::squid_records,write_squid);
    if out.len()!=sq_start||squid_item{
        let size=(out.len()-sq_start)as u32;
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(SQUID_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_SQUID.to_le_bytes());
    }
    let glow_item=crate::item::ITEM_GLOW_ITEM_FRAME;
    let glow_inventory=has_vanilla_item(glow_item)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,glow_item)))
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,glow_item)));
    let mut glow:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .flat_map(|w|w.item_frames().iter().filter(|f|f.glow).map(|f|(w.dimension.id(),f.at.x,f.at.y,f.at.z,f.facing)))
        .collect();
    glow.sort_unstable();
    if !glow.is_empty()||glow_inventory{
        let start=out.len();
        out.extend_from_slice(GLOW_FRAME_ARCHIVE);
        out.extend_from_slice(&(glow.len() as u16).to_le_bytes());
        for (dim,x,y,z,facing) in glow{
            out.push(dim);
            for c in [x,y,z]{out.extend_from_slice(&c.to_le_bytes());}
            out.push(facing);
        }
        let size=(out.len()-start)as u32;
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(GLOW_FRAME_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_GLOW_FRAME.to_le_bytes());
    }
    let sign_item=crate::item::ITEM_OAK_SIGN;
    let sign_inventory=has_vanilla_item(sign_item)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,sign_item)))
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,sign_item)));
    let mut records:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .flat_map(|w|w.sign_texts().iter().map(|(&p,t)|(w.dimension.id(),p,w.get_block(p),t)))
        .collect();
    records.sort_unstable_by_key(|(d,p,_,_)|(*d,p.x,p.y,p.z));
    if !records.is_empty()||sign_inventory||chunk_features&SAVE_FEATURE_SIGN!=0{
        let start=out.len();out.extend_from_slice(SIGN_ARCHIVE);
        out.extend_from_slice(&(records.len()as u16).to_le_bytes());
        for (dim,pos,id,text) in records{
            out.push(dim);for c in [pos.x,pos.y,pos.z]{out.extend_from_slice(&c.to_le_bytes());}
            out.extend_from_slice(&id.0.to_le_bytes());
            for line in text.sides.iter().flatten(){
                out.extend_from_slice(&(line.len()as u16).to_le_bytes());out.extend_from_slice(line.as_bytes());
            }
        }
        let size=(out.len()-start)as u32;
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(SIGN_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_SIGNS.to_le_bytes());
    }
    let bees_data=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|!w.bees.hives.is_empty()||!w.bees.bees.is_empty()||w.chunks().any(|c|c.blocks().iter().any(|&id|matches!(id,crate::block::HONEYCOMB_BLOCK|crate::block::HONEY_BLOCK))));
    let bee_items=[crate::item::ITEM_HONEYCOMB,crate::item::ITEM_HONEY_BOTTLE,crate::item::ITEM_BEE_NEST,crate::item::ITEM_BEEHIVE,crate::item::ITEM_HONEYCOMB_BLOCK,crate::item::ITEM_HONEY_BLOCK];
    if bees_data||bee_items.into_iter().any(|item|has_vanilla_item(item)
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|w.item_frames().iter().any(|f|saved_item_matches(f.content,item)))
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))) {
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        let mut payload=Vec::new();
        let all:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).filter(|w|!w.bees.hives.is_empty()||!w.bees.bees.is_empty()).collect();
        payload.push(all.len() as u8);
        for w in all{let b=crate::bee::encode(&w.bees);payload.push(w.dimension.id());payload.extend_from_slice(&(b.len()as u32).to_le_bytes());payload.extend_from_slice(&b);}
        out.extend_from_slice(&payload);out.extend_from_slice(&(payload.len()as u32).to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(b"BEE2");
        out[4..8].copy_from_slice(&SAVE_VERSION_BEES.to_le_bytes());
    }
    let ages:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).filter(|w|!w.bees.ages.is_empty()).collect();
    if !ages.is_empty(){
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        let mut payload=vec![ages.len() as u8];
        for w in ages{let b=crate::bee::encode_ages(&w.bees);payload.push(w.dimension.id());payload.extend_from_slice(&(b.len()as u32).to_le_bytes());payload.extend_from_slice(&b);}
        out.extend_from_slice(&payload);out.extend_from_slice(&(payload.len()as u32).to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(b"BGR2");
        out[4..8].copy_from_slice(&SAVE_VERSION_BEE_AGES.to_le_bytes());
    }
    if std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .any(|w|crate::farm_save::has_sheep_color(w.farm_archive())) {
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&inner);
        out.extend_from_slice(SHEEP_COLOR_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_SHEEP_COLORS.to_le_bytes());
    }
    let observer_item=crate::item::ITEM_OBSERVER;
    let observer_inventory=has_vanilla_item(observer_item)
        ||extras.tech.is_some_and(|t|tech_references_item(t,observer_item))
        ||others.iter().any(|(_,e)|e.tech.is_some_and(|t|tech_references_item(t,observer_item)))
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,observer_item)))
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,observer_item)));
    if observer_inventory||chunk_features&SAVE_FEATURE_OBSERVER!=0 {
        let mut records:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
            .flat_map(|w|w.observers.records().map(|(p,left)|(w.dimension.id(),p,w.get_block(p),left))).collect();
        records.sort_unstable_by_key(|(d,p,_,_)|(*d,p.x,p.y,p.z));
        let start=out.len();out.extend_from_slice(OBSERVER_ARCHIVE);
        out.extend_from_slice(&(records.len()as u32).to_le_bytes());
        for (dim,pos,id,left) in records{
            out.push(dim);
            for n in [pos.x,pos.y,pos.z]{out.extend_from_slice(&n.to_le_bytes());}
            out.extend_from_slice(&id.0.to_le_bytes());out.extend_from_slice(&left.to_le_bytes());
        }
        let size=(out.len()-start)as u32;let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(OBSERVER_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_OBSERVER.to_le_bytes());
    }
    // O candidato vive somente no Overworld marcado. O relógio e
    // contador não substituem o restock_timer legado (mesmos bytes).
    let scopes:Vec<_>=std::iter::once((world,extras)).chain(others.iter().copied())
        .filter(|(w,_)|w.restock_clock.is_some()).collect();
    if !scopes.is_empty(){
        let start=out.len();out.extend_from_slice(VILLAGER_RESTOCK_ARCHIVE);
        out.push(scopes.len() as u8);
        for (w,e) in scopes{
            let clock=w.restock_clock.unwrap();
            out.push(w.dimension.id());
            out.extend_from_slice(&clock.day.to_le_bytes());
            out.extend_from_slice(&clock.phase.to_le_bytes());
            let mut records:Vec<_>=e.village.as_ref().into_iter().flat_map(|v|v.mobs)
                .filter(|m|m.kind==MobKind::Villager&&m.health>0.)
                .filter_map(|m|m.villager.and_then(|v|v.daily_restock).map(|d|(m.id,d))).collect();
            records.sort_unstable_by_key(|r|r.0);
            out.extend_from_slice(&(records.len() as u32).to_le_bytes());
            for (id,d) in records{
                out.extend_from_slice(&id.to_le_bytes());
                out.extend_from_slice(&d.day.to_le_bytes());out.push(d.count);
            }
        }
        let size=(out.len()-start)as u32;
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);
        out.extend_from_slice(VILLAGER_RESTOCK_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_VILLAGER_RESTOCK.to_le_bytes());
    }
    let painting_item=crate::item::ITEM_PAINTING;
    let painting_inventory=has_vanilla_item(painting_item)
        ||extras.tech.is_some_and(|t|tech_references_item(t,painting_item))
        ||others.iter().any(|(_,e)|e.tech.is_some_and(|t|tech_references_item(t,painting_item)))
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,painting_item)))
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,painting_item)));
    let mut paintings:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .flat_map(|w|w.paintings().iter().map(|p|(w.dimension.id(),p))).collect();
    paintings.sort_by_key(|(d,p)|(*d,p.at.x,p.at.y,p.at.z,p.facing));
    if painting_inventory||!paintings.is_empty(){
        let start=out.len();out.extend_from_slice(PAINTING_ARCHIVE);
        out.extend_from_slice(&(paintings.len()as u32).to_le_bytes());
        for (dim,p) in paintings {
            out.push(dim);for n in [p.at.x,p.at.y,p.at.z]{out.extend_from_slice(&n.to_le_bytes());}
            out.extend_from_slice(&[p.facing,p.width,p.height,p.variant.len()as u8]);
            out.extend_from_slice(p.variant.as_bytes());
        }
        let size=(out.len()-start)as u32;let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(PAINTING_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_PAINTINGS.to_le_bytes());
    }
    let names:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).filter(|w|!w.bees.hive_names.is_empty()).collect();
    let store=player.map(|p|&p.survival.hive_bundles);
    if store.is_some_and(|s|s.has_archive())||!names.is_empty()||!live_hive_claims(player,world,extras,others).is_empty(){
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        let empty=crate::hive_bundle::HiveBundles::default();let encoded=crate::hive_bundle::encode(store.unwrap_or(&empty));
        let mut payload=Vec::new();payload.extend_from_slice(&(encoded.len()as u32).to_le_bytes());payload.extend_from_slice(&encoded);
        payload.push(names.len() as u8);
        for w in names{
            payload.push(w.dimension.id());payload.extend_from_slice(&(w.bees.hive_names.len()as u32).to_le_bytes());
            let mut rows:Vec<_>=w.bees.hive_names.iter().collect();rows.sort_by_key(|(p,_)|(p.x,p.y,p.z));
            for (&p,name) in rows{for x in [p.x,p.y,p.z]{payload.extend_from_slice(&x.to_le_bytes());}
                payload.push(name.as_str().len()as u8);payload.extend_from_slice(name.as_str().as_bytes());}
        }
        out.extend_from_slice(&payload);out.extend_from_slice(&(payload.len()as u32).to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(b"HVB2");
        out[4..8].copy_from_slice(&SAVE_VERSION_HIVE_BUNDLES.to_le_bytes());
    }
    let mut styles:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).flat_map(|w|
        w.sign_texts().iter().filter(|(_,t)|t.decorated()).map(|(&p,t)|(w.dimension.id(),p,w.get_block(p),t))).collect();
    if !styles.is_empty(){
        styles.sort_by_key(|(dim,p,_,_)|(*dim,p.x,p.y,p.z));
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        let mut payload=b"SGS1".to_vec();
        payload.extend_from_slice(&(styles.len() as u16).to_le_bytes());
        for (dim,p,id,t) in styles{
            payload.push(dim);for n in [p.x,p.y,p.z]{payload.extend_from_slice(&n.to_le_bytes());}
            payload.extend_from_slice(&id.0.to_le_bytes());payload.push(u8::from(t.waxed));
            for style in t.styles{payload.extend_from_slice(&[style.color as u8,u8::from(style.glowing)]);}
        }
        out.extend_from_slice(&payload);out.extend_from_slice(&(payload.len()as u32).to_le_bytes());
        out.extend_from_slice(&inner);out.extend_from_slice(b"SGS2");out[4..8].copy_from_slice(&SAVE_VERSION_SIGN_STYLE.to_le_bytes());
    }
    let honey=crate::item::ITEM_HONEY_BLOCK;
    let honey_refs=has_vanilla_item(honey)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,honey)))
        ||std::iter::once((world,extras)).chain(others.iter().copied()).any(|(w,e)|
            world_references_honey_block(w)
            ||w.item_frames().iter().any(|f|saved_item_matches(f.content,honey))
            ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==honey))
            ||e.tech.is_some_and(|t|tech_references_item(t,honey)));
    if honey_refs{
        let inner:[u8;4]=out[4..8].try_into().unwrap();out.extend_from_slice(&inner);out.extend_from_slice(b"HNY1");
        out[4..8].copy_from_slice(&SAVE_VERSION_HONEY_BLOCK.to_le_bytes());
    }
    let chain=crate::item::ITEM_CHAIN;
    let chain_refs=has_vanilla_item(chain)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,chain)))
        ||std::iter::once((world,extras)).chain(others.iter().copied()).any(|(w,e)|
            world_references_chain(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,chain))
            ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==chain))
            ||e.tech.is_some_and(|t|tech_references_item(t,chain)));
    if chain_refs{
        let inner:[u8;4]=out[4..8].try_into().unwrap();out.extend_from_slice(&inner);out.extend_from_slice(b"CHN1");
        out[4..8].copy_from_slice(&SAVE_VERSION_CHAINS.to_le_bytes());
    }
    let oak=crate::item::ITEM_STRIPPED_OAK_LOG;
    let oak_refs=has_vanilla_item(oak)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,oak)))
        ||std::iter::once((world,extras)).chain(others.iter().copied()).any(|(w,e)|
            world_references_axial_oak(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,oak))
            ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==oak))
            ||e.tech.is_some_and(|t|tech_references_item(t,oak)));
    if oak_refs{
        let inner:[u8;4]=out[4..8].try_into().unwrap();out.extend_from_slice(&inner);out.extend_from_slice(b"OAX1");
        out[4..8].copy_from_slice(&SAVE_VERSION_OAK_AXES.to_le_bytes());
    }
    let hanging=crate::item::ITEM_OAK_HANGING_SIGN;
    let hanging_refs=has_vanilla_item(hanging)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,hanging)))
        ||std::iter::once((world,extras)).chain(others.iter().copied()).any(|(w,e)|
            w.sign_texts().keys().any(|&p|crate::hanging_sign::HangingPose::from_raw(w.get_block(p).0).is_some())
            ||w.item_frames().iter().any(|f|saved_item_matches(f.content,hanging))
            ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==hanging))
            ||e.tech.is_some_and(|t|tech_references_item(t,hanging)));
    if hanging_refs{
        let inner:[u8;4]=out[4..8].try_into().unwrap();out.extend_from_slice(&inner);out.extend_from_slice(b"HSG1");
        out[4..8].copy_from_slice(&SAVE_VERSION_HANGING_SIGNS.to_le_bytes());
    }
    let stand_item=crate::item::ITEM_ARMOR_STAND;
    let stand_inventory=has_vanilla_item(stand_item)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,stand_item)))
        ||std::iter::once((world,extras)).chain(others.iter().copied()).any(|(w,e)|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,stand_item))
            ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==stand_item))
            ||e.tech.is_some_and(|t|tech_references_item(t,stand_item)));
    let start=out.len();
    write_ground_archives(&mut out,ARMOR_STAND_ARCHIVE,world,others,World::armor_stands,write_armor_stand);
    if out.len()!=start||stand_inventory{
        let inner:[u8;4]=out[4..8].try_into().unwrap();let size=(out.len()-start)as u32;
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(b"AST2");
        out[4..8].copy_from_slice(&SAVE_VERSION_ARMOR_STANDS.to_le_bytes());
    }
    let clay_items=[crate::item::ITEM_FLOWER_POT,crate::item::ITEM_BRICK,crate::item::ITEM_CLAY_BALL,crate::item::ITEM_CLAY];
    let clay_refs=clay_items.into_iter().any(|item|has_vanilla_item(item)
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))
        ||std::iter::once((world,extras)).chain(others.iter().copied()).any(|(w,e)|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,item))
            ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==item))
            ||e.tech.is_some_and(|t|tech_references_item(t,item))))
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(world_references_clay_pots);
    if clay_refs{let inner:[u8;4]=out[4..8].try_into().unwrap();out.extend_from_slice(&inner);out.extend_from_slice(b"POT1");out[4..8].copy_from_slice(&SAVE_VERSION_CLAY_POTS.to_le_bytes());}
    if std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .any(|w|w.farm_archive().starts_with(crate::farm_save::MAGIC_MOOSHROOM)){
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&inner);out.extend_from_slice(MOOSHROOM_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_MOOSHROOM.to_le_bytes());
    }
    let mut pigs:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter(|w|!w.pig_saddle_ids().is_empty()).collect();
    if !pigs.is_empty(){
        pigs.sort_by_key(|w|w.dimension.id());
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        let mut payload=vec![pigs.len() as u8];
        for w in pigs{
            payload.push(w.dimension.id());
            payload.extend_from_slice(&(w.pig_saddle_ids().len() as u16).to_le_bytes());
            for id in w.pig_saddle_ids(){payload.extend_from_slice(&id.to_le_bytes());}
        }
        out.extend_from_slice(&payload);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&inner);out.extend_from_slice(b"PGS1");
        out[4..8].copy_from_slice(&SAVE_VERSION_PIG_SADDLE.to_le_bytes());
    }
    let mut wolves:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter(|w|!w.wolf_records().is_empty()).collect();
    if !wolves.is_empty(){
        wolves.sort_by_key(|w|w.dimension.id());
        let varied=wolves.iter().any(|w|w.wolf_records().iter().any(|r|r.variant!=crate::wolf_variant::WolfVariant::Pale));
        let colored=wolves.iter().any(|w|w.wolf_records().iter().any(|r|r.collar!=crate::dye_palette::DyeColor::Red));
        let inner:[u8;4]=out[4..8].try_into().unwrap();let mut payload=vec![wolves.len()as u8];
        for w in wolves{
            let rows=crate::wolf::encode(w.wolf_records()).expect("validated wolf records");
            payload.push(w.dimension.id());payload.extend_from_slice(&(rows.len()as u32).to_le_bytes());
            payload.extend_from_slice(&rows);
        }
        out.extend_from_slice(&payload);out.extend_from_slice(&(payload.len()as u32).to_le_bytes());
        out.extend_from_slice(&inner);out.extend_from_slice(if varied{b"WLF3"}else if colored{b"WLF2"}else{b"WLF1"});
        out[4..8].copy_from_slice(&(if varied{SAVE_VERSION_WOLF_VARIANTS}else if colored{SAVE_VERSION_WOLF_COLLARS}else{SAVE_VERSION_WOLVES}).to_le_bytes());
    }
    let mut armadillos:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter(|w|!w.armadillo_records().is_empty()).collect();
    if !armadillos.is_empty(){
        armadillos.sort_by_key(|w|w.dimension.id());
        let ages=armadillos.iter().any(|w|w.armadillo_records().iter().any(|r|r.juvenile_ticks>0||r.cooldown_ticks>0));
        let inner:[u8;4]=out[4..8].try_into().unwrap();let mut payload=vec![armadillos.len()as u8];
        for w in armadillos{
            let rows=crate::armadillo::encode(w.armadillo_records()).expect("validated armadillo records");
            payload.push(w.dimension.id());payload.extend_from_slice(&(rows.len()as u32).to_le_bytes());
            payload.extend_from_slice(&rows);
        }
        out.extend_from_slice(&payload);out.extend_from_slice(&(payload.len()as u32).to_le_bytes());
        out.extend_from_slice(&inner);out.extend_from_slice(if ages{b"ARD2"}else{b"ARD1"});
        out[4..8].copy_from_slice(&(if ages{SAVE_VERSION_ARMADILLO_AGES}else{SAVE_VERSION_ARMADILLOS}).to_le_bytes());
    }
    // Independent armor footer keeps WLF1 (and future variants) unchanged.
    let mut equipped:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter(|w|w.wolf_records().iter().any(|r|r.armor.is_some())).collect();
    if !equipped.is_empty(){
        equipped.sort_by_key(|w|w.dimension.id());
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        let mut payload=vec![equipped.len() as u8];
        for w in equipped{
            let mut rows=w.wolf_records().iter().filter(|r|r.armor.is_some()).collect::<Vec<_>>();
            rows.sort_by_key(|r|r.id);
            payload.push(w.dimension.id());payload.extend_from_slice(&(rows.len()as u16).to_le_bytes());
            for r in rows{payload.extend_from_slice(&r.id.to_le_bytes());write_slot(&mut payload,r.armor);}
        }
        out.extend_from_slice(&payload);out.extend_from_slice(&(payload.len()as u32).to_le_bytes());
        out.extend_from_slice(&inner);out.extend_from_slice(b"WFA1");
        out[4..8].copy_from_slice(&SAVE_VERSION_WOLF_ARMOR.to_le_bytes());
    }
    let barrel=crate::item::ITEM_BARREL;
    let barrel_refs=has_vanilla_item(barrel)
      ||extras.tech.is_some_and(|t|tech_references_item(t,barrel))
      ||others.iter().any(|(_,e)|e.tech.is_some_and(|t|tech_references_item(t,barrel)))
      ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,barrel)))
      ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
          world_references_barrel(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,barrel))
          ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==barrel)));
    if barrel_refs{
        let inner:[u8;4]=out[4..8].try_into().unwrap();out.extend_from_slice(&inner);out.extend_from_slice(b"BAR1");
        out[4..8].copy_from_slice(&SAVE_VERSION_BARREL.to_le_bytes());
    }
    let note=crate::item::ITEM_NOTE_BLOCK;
    let note_refs=has_vanilla_item(note)
      ||extras.tech.is_some_and(|t|tech_references_item(t,note))
      ||others.iter().any(|(_,e)|e.tech.is_some_and(|t|tech_references_item(t,note)))
      ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,note)))
      ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|
          world_references_note_block(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,note))
          ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==note)));
    if note_refs{
        let inner:[u8;4]=out[4..8].try_into().unwrap();out.extend_from_slice(&inner);out.extend_from_slice(b"NTE1");
        out[4..8].copy_from_slice(&SAVE_VERSION_NOTE_BLOCK.to_le_bytes());
    }
    let dispenser_item=[crate::item::ITEM_DROPPER,crate::item::ITEM_DISPENSER].into_iter().any(|item|
        has_vanilla_item(item)||extras.tech.is_some_and(|t|tech_references_item(t,item))
        ||others.iter().any(|(_,e)|e.tech.is_some_and(|t|tech_references_item(t,item)))
        ||ender_storage.is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))
        ||std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).any(|w|w.item_frames().iter().any(|f|saved_item_matches(f.content,item))));
    if dispenser_item||chunk_features&SAVE_FEATURE_DISPENSER!=0{
        // A temple can be edited/saved before the near-player activation
        // supplies its arrows. Only generator-certified, unchanged voxels
        // in serialized chunks get an empty DPR1 row; no loot or timer.
        // The reader still requires exact coverage of every saved machine.
        let empty=crate::dispenser::Inventory::default();
        let mut entries=Vec::new();
        for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)) {
            let timers:HashMap<_,_>=w.dispensers.records().map(|(p,left,_)|(p,left)).collect();
            entries.extend(w.dispensers.inventories.iter().map(|(&p,inv)|(w.dimension.id(),p,w.get_block(p),timers.get(&p).copied(),inv)));
            for c in w.chunks().filter(|c|c.edited) {
                entries.extend(c.natural_dispensers().filter(|p|!w.dispensers.inventories.contains_key(p))
                    .map(|p|(w.dimension.id(),p,w.get_block(p),None,&empty)));
            }
        }
        entries.sort_unstable_by_key(|(d,p,_,_,_)|(*d,p.x,p.y,p.z));
        let start=out.len();out.extend_from_slice(b"DPR1");out.extend_from_slice(&(entries.len()as u32).to_le_bytes());
        for (dim,p,id,timer,inv) in entries{
            out.push(dim);for n in [p.x,p.y,p.z]{out.extend_from_slice(&n.to_le_bytes());}
            out.extend_from_slice(&id.0.to_le_bytes());out.extend_from_slice(&timer.unwrap_or(u32::MAX).to_le_bytes());
            for slot in inv.slots{write_slot(&mut out,slot.filter(|s|!packed||s.shulker_box.is_none()));}
        }
        let len=(out.len()-start)as u32;let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&len.to_le_bytes());out.extend_from_slice(&inner);out.extend_from_slice(b"DPT1");
        out[4..8].copy_from_slice(&SAVE_VERSION_DISPENSER.to_le_bytes());
    }
    // Mobs novos no curral: FAR5 só existe com camelo/farejador;
    // o wrapper marca a versão para build antiga recusar o save
    // em vez de ler o curral errado. Fica fora do dispenser.
    if std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .any(|w|crate::farm_save::new_mobs_format(w.farm_archive())){
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&inner);out.extend_from_slice(NEW_MOBS_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_NEW_MOBS.to_le_bytes());
    }
    // Mobs restantes envolvem o v112 (build antiga recusa em vez
    // de tropeçar nos kinds 10..=12 do FAR5).
    if std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .any(|w|crate::farm_save::has_restantes(w.farm_archive())){
        let inner:[u8;4]=out[4..8].try_into().unwrap();
        out.extend_from_slice(&inner);out.extend_from_slice(RESTANTES_FOOTER);
        out[4..8].copy_from_slice(&SAVE_VERSION_RESTANTES.to_le_bytes());
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

const ARMOR_STAND_ARCHIVE:&[u8;4]=b"AST1";
fn write_armor_stand(out:&mut Vec<u8>,stand:&crate::armor_stand::Stand){
    for n in [stand.pos.x,stand.pos.y,stand.pos.z,stand.vertical]{out.extend_from_slice(&n.to_le_bytes());}
    out.push(stand.rotation);out.push(stand.hit_window);
    for slot in stand.armor{write_slot(out,slot);}
}
fn read_armor_stands(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError>{
    let reg=crate::item::ItemRegistry::new();
    read_ground_archives(reader,world,others,crate::armor_stand::MAX_STANDS,58,58+4*crate::item::ITEM_NAME_BYTES,|r,count,w|{
        let mut rows=Vec::with_capacity(count);
        for _ in 0..count{
            let pos=Vec3::new(r.f32()?,r.f32()?,r.f32()?);let vertical=r.f32()?;let rotation=r.u8()?;let hit_window=r.u8()?;
            let mut armor=[None;4];for slot in &mut armor{*slot=r.slot(5)?;}
            rows.push(crate::armor_stand::Stand{pos,vertical,rotation,hit_window,armor});
        }
        if !w.restore_armor_stands(rows,&reg){return Err(SaveError::CorruptChunk);}Ok(())
    })
}
const FARM_ARCHIVES: &[u8;4] = b"FAC1";
const COD_ARCHIVES: &[u8;4] = b"COD1";
const FALL_ARCHIVES: &[u8;4] = b"FAL1";
const CAMPFIRE_ARCHIVES: &[u8;4] = b"CFI1";
const ITEM_FRAME_ARCHIVE: &[u8;4] = b"FRM1";
const GENERAL_ITEM_FRAME_ARCHIVE:&[u8;4]=b"FRM2";
const SHULKER_ARCHIVE: &[u8; 4] = b"SHK1";
#[cfg(feature="visual-shulker-astra")] const SHULKER_EXTENSION_ARCHIVE:&[u8;4]=b"SHK2";
const SHIP_TREASURE_ARCHIVE: &[u8;4] = b"SHP1";
const CAMPFIRE_MIN:usize = 13 + 6 + SLOT_MIN_BYTES;
const CAMPFIRE_MAX:usize = 13 + crate::campfire::SLOTS * (6 + SLOT_MAX_BYTES);

fn write_farm_archives(out:&mut Vec<u8>, world:&World, others:&[(&World,&SaveExtras)]) {
    // No máximo três dimensões válidas; sem heap se não há currais.
    let mut sections = [None;3];
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)) {
        if !w.farm_archive().is_empty() {
            if let Some(slot)=sections.get_mut(w.dimension.id() as usize) {
                *slot=Some(w.farm_archive());
            }
        }
    }
    let n=sections.iter().flatten().count();
    if n==0 { return; }
    out.extend_from_slice(FARM_ARCHIVES);
    out.push(n as u8);
    for (id,slot) in sections.into_iter().enumerate() {
        if let Some(payload)=slot {
            out.push(id as u8);
            out.extend_from_slice(payload);
        }
    }
}

fn read_farm_archives(r:&mut Reader<'_>, world:&mut World, others:&mut [DimensionSave]) -> Result<(),SaveError> {
    r.take(4)?;
    let count=r.u8()?;
    if !(1..=3).contains(&count) { return Err(SaveError::CorruptChunk); }
    let mut previous=None;
    for _ in 0..count {
        let id=r.u8()?;
        if previous.is_some_and(|old|id<=old) { return Err(SaveError::CorruptChunk); }
        previous=Some(id);
        let dim=Dimension::from_id(id).ok_or(SaveError::CorruptChunk)?;
        let (records,size)=crate::farm_save::decode(&r.data[r.at..])
            .map_err(|_|SaveError::CorruptChunk)?;
        if records.is_empty() { return Err(SaveError::CorruptChunk); }
        r.take(size)?;
        let dest=if dim==world.dimension {
            &mut *world
        } else {
            &mut others.iter_mut().find(|s|s.dimension==dim).ok_or(SaveError::CorruptChunk)?.world
        };
        dest.set_farm_records(&records).map_err(|_|SaveError::CorruptChunk)?;
    }
    Ok(())
}

const DROP_ARCHIVES: &[u8; 4] = b"DRP1";
const ORB_ARCHIVES: &[u8; 4] = b"XPO1";
const BOAT_ARCHIVES: &[u8; 4] = b"BOT1";
const HORSE_ARCHIVES: &[u8; 4] = b"HOR1";
const HORSE_ARMOR_ARCHIVES: &[u8; 4] = b"HOR2";
const CART_ARCHIVES: &[u8; 4] = b"CRT1";
const OFFHAND_ARCHIVE: &[u8; 4] = b"OFF1";
const VEHICLE_ROW_BYTES: usize = 5 * 4;
const GROUND_STATE_BYTES: usize = 8 * 4;
const ORB_ROW_BYTES: usize = 4 + GROUND_STATE_BYTES;
const SLOT_MIN_BYTES: usize = 10;
const SLOT_MAX_BYTES: usize = SLOT_MIN_BYTES + 24; // ItemName no codec de slot

/// Moldura compartilhada: seção opcional, dimensões em ordem de ID,
/// comprimento explícito e contagem u16. DRP1 mantém seu layout original.
fn write_ground_archives<T>(
    out: &mut Vec<u8>,
    magic: &[u8; 4],
    world: &World,
    others: &[(&World, &SaveExtras)],
    records: for<'w> fn(&'w World) -> &'w [T],
    write_record: fn(&mut Vec<u8>, &T),
) {
    let mut sections = [None; 3];
    for w in std::iter::once(world).chain(others.iter().map(|(w, _)| *w)) {
        let rows = records(w);
        if !rows.is_empty() {
            sections[w.dimension.id() as usize] = Some(rows);
        }
    }
    let count = sections.iter().flatten().count();
    if count == 0 {
        return;
    }
    out.extend_from_slice(magic);
    out.push(count as u8);
    for (id, rows) in sections.into_iter().enumerate() {
        let Some(rows) = rows else { continue };
        out.push(id as u8);
        let len_at = out.len();
        out.extend_from_slice(&[0; 4]);
        let from = out.len();
        out.extend_from_slice(&(rows.len() as u16).to_le_bytes());
        for row in rows {
            write_record(out, row);
        }
        let size = (out.len() - from) as u32;
        out[len_at..from].copy_from_slice(&size.to_le_bytes());
    }
}

fn write_ground_state(out: &mut Vec<u8>, pos: Vec3, vel: Vec3, age: f32, pickup_delay: f32) {
    for value in [pos.x, pos.y, pos.z, vel.x, vel.y, vel.z, age, pickup_delay] {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn write_drop(out: &mut Vec<u8>, drop: &crate::drops::DroppedItem) {
    write_slot(out, Some(drop.stack));
    write_ground_state(out, drop.pos, drop.vel, drop.age, drop.pickup_delay);
}

fn write_orb(out: &mut Vec<u8>, orb: &crate::drops::XpOrb) {
    out.extend_from_slice(&orb.amount.to_le_bytes());
    write_ground_state(out, orb.pos, orb.vel, orb.age, orb.pickup_delay);
}

fn write_vehicle(out: &mut Vec<u8>, id: u32, pos: Vec3, yaw: f32) {
    out.extend_from_slice(&id.to_le_bytes());
    for value in [pos.x, pos.y, pos.z, yaw] {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn read_vehicle(r: &mut Reader<'_>) -> Result<(u32, Vec3, f32), SaveError> {
    Ok((r.u32()?, Vec3::new(r.f32()?, r.f32()?, r.f32()?), r.f32()?))
}

fn write_boat(out: &mut Vec<u8>, boat: &crate::boat::BoatRecord) {
    write_vehicle(out, boat.id, boat.pos, boat.yaw);
}

fn write_horse(out: &mut Vec<u8>, h: &crate::horse::HorseRecord) {
    write_vehicle(out, h.id, h.pos, h.yaw);
    out.push(h.temper);
    out.push(h.health as u8);
    out.push(u8::from(h.tamed) | (u8::from(h.saddled) << 1));
}

fn write_horse_v2(out: &mut Vec<u8>, h: &crate::horse::HorseRecord) {
    write_vehicle(out, h.id, h.pos, h.yaw);
    out.push(h.temper);
    out.push(u8::from(h.tamed) | (u8::from(h.saddled) << 1));
    out.extend_from_slice(&h.health.to_le_bytes());
    out.push(h.armor.map_or(0, |armor| armor as u8));
}

fn write_cart(out: &mut Vec<u8>, cart: &crate::minecart::CartRecord) {
    write_vehicle(out, cart.id, cart.pos, cart.yaw);
}

fn read_ground_archives(
    reader: &mut Reader<'_>,
    world: &mut World,
    others: &mut [DimensionSave],
    limit: usize,
    min_row: usize,
    max_row: usize,
    mut read_records: impl FnMut(&mut Reader<'_>, usize, &mut World) -> Result<(), SaveError>,
) -> Result<(), SaveError> {
    reader.take(4)?;
    let count = reader.u8()?;
    if !(1..=3).contains(&count) {
        return Err(SaveError::CorruptChunk);
    }
    let mut previous = None;
    for _ in 0..count {
        let id = reader.u8()?;
        if previous.is_some_and(|old| id <= old) {
            return Err(SaveError::CorruptChunk);
        }
        previous = Some(id);
        let dim = Dimension::from_id(id).ok_or(SaveError::CorruptChunk)?;
        let size = reader.u32()? as usize;
        if size > 2 + limit * max_row {
            return Err(SaveError::CorruptChunk);
        }
        let mut payload = Reader { data: reader.take(size)?, at: 0 };
        let rows = payload.u16()? as usize;
        if !(1..=limit).contains(&rows) {
            return Err(SaveError::CorruptChunk);
        }
        if size < 2 + rows * min_row {
            return Err(SaveError::Truncated);
        }
        if size > 2 + rows * max_row {
            return Err(SaveError::CorruptChunk);
        }
        let dest = if dim == world.dimension {
            &mut *world
        } else {
            &mut others.iter_mut().find(|s| s.dimension == dim).ok_or(SaveError::CorruptChunk)?.world
        };
        read_records(&mut payload, rows, dest)?;
        if payload.at != size {
            return Err(SaveError::CorruptChunk);
        }
    }
    Ok(())
}

// Lê sem transladar Y ou normalizar -0.0: o save novo já vive na altura atual.
fn read_ground_state(r: &mut Reader<'_>) -> Result<(Vec3, Vec3, f32, f32), SaveError> {
    let pos = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
    let vel = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
    Ok((pos, vel, r.f32()?, r.f32()?))
}

fn read_drop_archives(
    reader: &mut Reader<'_>,
    world: &mut World,
    others: &mut [DimensionSave],
) -> Result<(), SaveError> {
    use crate::drops::{DroppedItem, DROP_ARCHIVE_LIMIT};
    let registry = crate::item::ItemRegistry::new();
    let mut canonical_slot = Vec::with_capacity(SLOT_MAX_BYTES);
    read_ground_archives(
        reader, world, others, DROP_ARCHIVE_LIMIT,
        GROUND_STATE_BYTES + SLOT_MIN_BYTES, GROUND_STATE_BYTES + SLOT_MAX_BYTES,
        |payload, rows, dest| {
            let mut drops = Vec::with_capacity(rows);
            for _ in 0..rows {
                let at = payload.at;
                let stack = payload.slot(5)?.ok_or(SaveError::CorruptChunk)?;
                // Slot legado é tolerante; preserve a recusa de conteúdo
                // não canônico no chão, sem alterar o leitor do inventário.
                canonical_slot.clear();
                write_slot(&mut canonical_slot, Some(stack));
                if canonical_slot.as_slice() != &payload.data[at..payload.at] {
                    return Err(SaveError::CorruptChunk);
                }
                let (pos, vel, age, pickup_delay) = read_ground_state(payload)?;
                drops.push(DroppedItem { stack, pos, vel, age, pickup_delay });
            }
            dest.set_drop_records(&drops, &registry).map_err(|_| SaveError::CorruptChunk)
        },
    )
}

fn read_orb_archives(
    reader: &mut Reader<'_>,
    world: &mut World,
    others: &mut [DimensionSave],
) -> Result<(), SaveError> {
    use crate::drops::{XpOrb, XP_ORB_ARCHIVE_LIMIT};
    read_ground_archives(
        reader, world, others, XP_ORB_ARCHIVE_LIMIT, ORB_ROW_BYTES, ORB_ROW_BYTES,
        |payload, rows, dest| {
            let mut orbs = Vec::with_capacity(rows);
            for _ in 0..rows {
                let amount = payload.u32()?;
                let (pos, vel, age, pickup_delay) = read_ground_state(payload)?;
                orbs.push(XpOrb { amount, pos, vel, age, pickup_delay });
            }
            dest.set_orb_records(&orbs).map_err(|_| SaveError::CorruptChunk)
        },
    )
}

fn read_ender_storage(payload: &[u8], survival: &mut SurvivalState) -> Result<(), SaveError> {
    let items = crate::item::ItemRegistry::new();
    let mut reader = Reader { data: payload, at: 0 };
    let mut canonical = Vec::with_capacity(SLOT_MAX_BYTES);
    for slot in 0..crate::storage::CHEST_SLOTS {
        let start = reader.at;
        let stack = reader.slot(SAVE_VERSION_ENDER_STORAGE)?;
        canonical.clear();
        write_slot(&mut canonical, stack);
        if canonical != payload[start..reader.at] {
            return Err(SaveError::CorruptChunk);
        }
        survival.replace_ender_slot(slot, stack, &items).map_err(|_| SaveError::CorruptChunk)?;
    }
    if reader.at != payload.len() || survival.ender_storage().is_none() {
        return Err(SaveError::CorruptChunk);
    }
    Ok(())
}

fn read_offhand_archive(reader: &mut Reader<'_>, player: &mut PlayerSave) -> Result<(), SaveError> {
    reader.take(4)?;
    let size = reader.u8()? as usize;
    if !(SLOT_MIN_BYTES..=SLOT_MAX_BYTES).contains(&size) {
        return Err(SaveError::CorruptChunk);
    }
    let raw = reader.take(size)?;
    let mut payload = Reader { data: raw, at: 0 };
    let stack = payload.slot(SAVE_VERSION_OFFHAND)?.ok_or(SaveError::CorruptChunk)?;
    let mut canonical = Vec::with_capacity(SLOT_MAX_BYTES);
    write_slot(&mut canonical, Some(stack));
    if canonical != raw || payload.at != raw.len() {
        return Err(SaveError::CorruptChunk);
    }
    player.survival.set_offhand(Some(stack), &crate::item::ItemRegistry::new())
        .map_err(|_| SaveError::CorruptChunk)
}

fn read_boat_archives(
    reader: &mut Reader<'_>,
    world: &mut World,
    others: &mut [DimensionSave],
) -> Result<(), SaveError> {
    use crate::boat::{BoatRecord, MAX_BOATS};
    read_ground_archives(reader, world, others, MAX_BOATS, VEHICLE_ROW_BYTES, VEHICLE_ROW_BYTES,
        |payload, rows, dest| {
            let mut boats = Vec::with_capacity(rows);
            for _ in 0..rows {
                let (id, pos, yaw) = read_vehicle(payload)?;
                boats.push(BoatRecord { id, pos, yaw });
            }
            dest.set_boat_records(&boats).map_err(|_| SaveError::CorruptChunk)
        },
    )
}

fn read_horse_archives(
    reader: &mut Reader<'_>, world: &mut World, others: &mut [DimensionSave], extended: bool,
) -> Result<(), SaveError> {
    use crate::horse::{HorseArmor, HorseRecord, CAP};
    let len = VEHICLE_ROW_BYTES + if extended { 7 } else { 3 };
    read_ground_archives(reader, world, others, CAP, len, len, |payload, count, dest| {
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            let (id, pos, yaw) = read_vehicle(payload)?;
            let temper = payload.u8()?;
            let (health, flags, armor) = if extended {
                let flags = payload.u8()?;
                let health = payload.f32()?;
                let armor = match payload.u8()? {
                    0 => None,
                    code => Some(HorseArmor::from_code(code).ok_or(SaveError::CorruptChunk)?),
                };
                (health, flags, armor)
            } else {
                (f32::from(payload.u8()?), payload.u8()?, None)
            };
            if flags & !3 != 0 { return Err(SaveError::CorruptChunk); }
            rows.push(HorseRecord { id, pos, yaw, temper, health,
                tamed: flags & 1 != 0, saddled: flags & 2 != 0, armor });
        }
        dest.set_horse_records(&rows).then_some(()).ok_or(SaveError::CorruptChunk)
    })
}

fn read_cart_archives(
    reader: &mut Reader<'_>, world: &mut World, others: &mut [DimensionSave],
) -> Result<(), SaveError> {
    use crate::minecart::{CartRecord, CAP};
    read_ground_archives(reader, world, others, CAP, VEHICLE_ROW_BYTES, VEHICLE_ROW_BYTES,
        |payload, rows, dest| {
            let mut carts = Vec::with_capacity(rows);
            for _ in 0..rows {
                let (id, pos, yaw) = read_vehicle(payload)?;
                carts.push(CartRecord { id, pos, yaw });
            }
            dest.set_cart_records(&carts).then_some(()).ok_or(SaveError::CorruptChunk)
        },
    )
}

fn write_squid(out:&mut Vec<u8>,r:&crate::squid::SquidRecord){
    out.extend_from_slice(&r.id.to_le_bytes());out.extend_from_slice(&r.rng.to_le_bytes());
    out.push(u8::from(r.glow));out.push(u8::from(r.ink_pending));
    for f in r.data {out.extend_from_slice(&f.to_le_bytes());}
}
fn read_squid_archives(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError>{
    const LEN:usize=86;
    read_ground_archives(reader,world,others,crate::squid::ARCHIVE_CAP,LEN,LEN,|payload,count,dest|{
        let mut rows=Vec::with_capacity(count);
        for _ in 0..count{
            let id=payload.u64()?;let rng=payload.u64()?;
            let glow=payload.u8()?;let ink=payload.u8()?;
            if glow>1||ink>1{return Err(SaveError::CorruptChunk);}
            let mut data=[0.;17];for f in &mut data{*f=payload.f32()?;}
            rows.push(crate::squid::SquidRecord{id,rng,glow:glow!=0,ink_pending:ink!=0,data});
        }
        dest.set_squid_records(&rows).then_some(()).ok_or(SaveError::CorruptChunk)
    })
}

fn write_cod(out:&mut Vec<u8>, r:&crate::cod::CodRecord) {
    write_vehicle(out,r.id,r.pos,r.yaw);
    // COD1 health byte: 0..3 unchanged; 0xE1..E3 marks a salmon
    // record explicitly. V96 certifies dimension + ID + species.
    out.push(match r.species{
        crate::cod::FishSpecies::Cod=>r.health,
        crate::cod::FishSpecies::Salmon=>0xE0|r.health,
        crate::cod::FishSpecies::Pufferfish=>0xD0|((r.puff as u8)<<2)|r.health,
        crate::cod::FishSpecies::Tropical=>0xC0|r.health
    });
}

fn read_cod_archives(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError> {
    const LEN:usize=VEHICLE_ROW_BYTES+1;
    read_ground_archives(reader,world,others,crate::cod::ARCHIVE_CAP,LEN,LEN,
      |payload,count,dest| {
        let mut rows=Vec::with_capacity(count);
        for _ in 0..count {
            let (id,pos,yaw)=read_vehicle(payload)?;
            let raw=payload.u8()?;
            use crate::{cod::FishSpecies,pufferfish::PuffState};
            let (species,puff,health)=match raw{
                0..=3=>(FishSpecies::Cod,PuffState::Small,raw),
                0xE1..=0xE3=>(FishSpecies::Salmon,PuffState::Small,raw&0x0F),
                0xC1..=0xC3=>(FishSpecies::Tropical,PuffState::Small,raw&3),
                0xD1..=0xD3|0xD5..=0xD7|0xD9..=0xDB=>(FishSpecies::Pufferfish,PuffState::from_id((raw&0x0F)>>2).ok_or(SaveError::CorruptChunk)?,raw&3),
                _=>return Err(SaveError::CorruptChunk)
            };
            rows.push(crate::cod::CodRecord{species,puff,tropical:(species==FishSpecies::Tropical).then_some(Default::default()),id,pos,yaw,health,name:None});
        }
        dest.set_cod_records(&rows).then_some(()).ok_or(SaveError::CorruptChunk)
      })
}

fn write_fall(out:&mut Vec<u8>,row:&crate::falling_blocks::FallRecord) {
    use crate::falling_blocks::FallRecord::*;
    match *row {
        Flying{piece,paused} => {
            out.push(u8::from(paused));
            out.extend_from_slice(&piece.serial.to_le_bytes());
            out.extend_from_slice(&piece.block.0.to_le_bytes());
            out.extend_from_slice(&piece.column.0.to_le_bytes());
            out.extend_from_slice(&piece.column.1.to_le_bytes());
            out.extend_from_slice(&piece.y.to_le_bytes());
            out.extend_from_slice(&piece.vy.to_le_bytes());
        }
        Pending{pos,ticks_left,paused} => {
            out.push(2+u8::from(paused));
            for c in [pos.x,pos.y,pos.z] {out.extend_from_slice(&c.to_le_bytes());}
            out.push(ticks_left);
        }
    }
}

fn read_fall_archives(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError> {
    use crate::falling_blocks::{FallRecord,FallingBlock,FALL_ARCHIVE_CAP};
    read_ground_archives(reader,world,others,FALL_ARCHIVE_CAP,14,27,
        |payload,count,dest| {
            let mut rows=Vec::with_capacity(count);
            for _ in 0..count {
                let tag=payload.u8()?;
                rows.push(match tag {
                    0|1=>FallRecord::Flying{paused:tag==1,piece:FallingBlock{
                        serial:payload.u64()?,block:BlockId(payload.u16()?),
                        column:(payload.i32()?,payload.i32()?),y:payload.f32()?,vy:payload.f32()?,
                    }},
                    2|3=>FallRecord::Pending{paused:tag==3,pos:IVec3::new(payload.i32()?,payload.i32()?,payload.i32()?),
                        ticks_left:payload.u8()?},
                    _=>return Err(SaveError::CorruptChunk),
                });
            }
            dest.set_falling_records(&rows).then_some(()).ok_or(SaveError::CorruptChunk)
        })
}

// Um arquivo opcional só para o End, 24 bytes por sentinela.
fn write_shulkers(out: &mut Vec<u8>, sentries: &crate::shulker::Sentries) {
    let rows = sentries.records();
    #[cfg(feature="visual-shulker-astra")] let extensions=sentries.extensions();
    #[cfg(feature="visual-shulker-astra")]
    out.extend_from_slice(if extensions.is_empty(){SHULKER_ARCHIVE}else{SHULKER_EXTENSION_ARCHIVE});
    #[cfg(not(feature="visual-shulker-astra"))] out.extend_from_slice(SHULKER_ARCHIVE);
    out.push(rows.len() as u8);
    for row in rows {
        for v in [row.marker.x, row.marker.y, row.marker.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&[row.dy as u8, row.side]);
        out.extend_from_slice(&row.health.to_le_bytes());
        out.extend_from_slice(&row.cooldown.to_le_bytes());
        out.extend_from_slice(&row.sequence.to_le_bytes());
    }
    #[cfg(feature="visual-shulker-astra")] if !extensions.is_empty(){out.push(extensions.len() as u8);for e in extensions{e.write(out);}}
}

fn read_shulkers(r: &mut Reader<'_>,extended:bool) -> Result<crate::shulker::Sentries, SaveError> {
    use crate::shulker::{Sentries, SentryRecord, CAP};
    r.take(SHULKER_ARCHIVE.len())?;
    let count = usize::from(r.u8()?);
    if !(1..=CAP).contains(&count) {
        return Err(SaveError::CorruptChunk);
    }
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(SentryRecord {
            marker: IVec3::new(r.i32()?, r.i32()?, r.i32()?),
            dy: r.u8()? as i8,
            side: r.u8()?,
            health: r.f32()?,
            cooldown: r.u16()?,
            sequence: r.u32()?,
        });
    }
    if extended{
        #[cfg(feature="visual-shulker-astra")] {
            use crate::shulker::SentryExtension;
            let n=usize::from(r.u8()?);
            if !(1..=count).contains(&n){return Err(SaveError::CorruptChunk);}
            let mut ext=Vec::with_capacity(n);
            for _ in 0..n{ext.push(SentryExtension::read(r.take(SentryExtension::WIDTH)?).ok_or(SaveError::CorruptChunk)?);}
            return Sentries::restore_extended(rows,&ext).ok_or(SaveError::CorruptChunk);
        }
        #[cfg(not(feature="visual-shulker-astra"))] return Err(SaveError::CorruptChunk);
    }
    Sentries::restore(rows).ok_or(SaveError::CorruptChunk)
}

fn write_ship_treasure(out:&mut Vec<u8>,r:&crate::ship_treasure::ShipTreasure) {
    for coordinate in [r.at.x,r.at.y,r.at.z] {out.extend_from_slice(&coordinate.to_le_bytes());}
    out.push(u8::from(r.resolved));
}

fn read_ship_treasure_archive(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError> {
    use crate::ship_treasure::{ShipTreasure,MAX_SHIP_TREASURES};
    read_ground_archives(reader,world,others,MAX_SHIP_TREASURES,13,13,|payload,count,dest|{
        let mut rows=Vec::with_capacity(count);
        for _ in 0..count {
            let at=IVec3::new(payload.i32()?,payload.i32()?,payload.i32()?);
            let resolved=match payload.u8()? {0=>false,1=>true,_=>return Err(SaveError::CorruptChunk)};
            rows.push(ShipTreasure{at,resolved});
        }
        dest.restore_ship_treasures(rows).then_some(()).ok_or(SaveError::CorruptChunk)
    })
}

fn write_item_frame(out: &mut Vec<u8>, frame: &crate::item_frame::ItemFrame) {
    for coordinate in [frame.at.x,frame.at.y,frame.at.z] {
        out.extend_from_slice(&coordinate.to_le_bytes());
    }
    out.extend_from_slice(&[frame.facing,frame.state as u8]);
}

fn read_item_frame_archive(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError> {
    use crate::item_frame::{FrameState,ItemFrame,MAX_LEGACY_FRAMES};
    read_ground_archives(reader,world,others,MAX_LEGACY_FRAMES,14,14,|payload,count,dest|{
        let mut frames=Vec::with_capacity(count);
        for _ in 0..count {
            let at=IVec3::new(payload.i32()?,payload.i32()?,payload.i32()?);
            let facing=payload.u8()?;
            let state=FrameState::from_id(payload.u8()?).ok_or(SaveError::CorruptChunk)?;
            if state==FrameState::Displayed {return Err(SaveError::CorruptChunk);}
            frames.push(ItemFrame::legacy(at,facing,state));
        }
        dest.restore_item_frames(frames).then_some(()).ok_or(SaveError::CorruptChunk)
    })
}

fn write_general_item_frame(out:&mut Vec<u8>,frame:&crate::item_frame::ItemFrame){
    write_item_frame(out,frame);
    out.extend_from_slice(&[u8::from(frame.ship_marker),frame.rotation]);
    write_slot(out,frame.content);
}

fn read_general_item_frames(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError>{
    use crate::item_frame::{FrameState,ItemFrame,MAX_FRAMES};
    read_ground_archives(reader,world,others,MAX_FRAMES,16+SLOT_MIN_BYTES,16+SLOT_MAX_BYTES,|payload,count,dest|{
        let mut frames=Vec::with_capacity(count);
        let mut canonical=Vec::with_capacity(SLOT_MAX_BYTES);
        for _ in 0..count{
            let at=IVec3::new(payload.i32()?,payload.i32()?,payload.i32()?);
            let facing=payload.u8()?;
            let state=FrameState::from_id(payload.u8()?).ok_or(SaveError::CorruptChunk)?;
            let ship_marker=match payload.u8()?{0=>false,1=>true,_=>return Err(SaveError::CorruptChunk)};
            let rotation=payload.u8()?;
            let start=payload.at;
            let content=payload.slot(5)?;
            canonical.clear();write_slot(&mut canonical,content);
            if canonical.as_slice()!=&payload.data[start..payload.at]{return Err(SaveError::CorruptChunk);}
            frames.push(ItemFrame{at,facing,state,ship_marker,glow:false,rotation,content});
        }
        dest.restore_item_frames(frames).then_some(()).ok_or(SaveError::CorruptChunk)
    })
}

fn write_campfire(out:&mut Vec<u8>, fire:&crate::campfire::CampfireRecord){
    for value in [fire.pos.x,fire.pos.y,fire.pos.z]{out.extend_from_slice(&value.to_le_bytes());}
    let mask=fire.slots.iter().enumerate().fold(0u8,|mask,(i,slot)|mask|(u8::from(slot.is_some())<<i));
    out.push(mask);
    for slot in fire.slots.iter().flatten(){
        write_slot(out,Some(slot.input));
        for n in [slot.recipe.output.0,slot.recipe.ticks,slot.elapsed]{
            out.extend_from_slice(&n.to_le_bytes());
        }
    }
}

fn read_campfire_archives(reader:&mut Reader<'_>,world:&mut World,others:&mut [DimensionSave])->Result<(),SaveError>{
    use crate::campfire::{CampfireRecord,CookRecipe,FoodSlot,MAX_FIRES,SLOTS};
    let registry=crate::item::ItemRegistry::new();
    let mut canonical=Vec::with_capacity(SLOT_MAX_BYTES);
    read_ground_archives(reader,world,others,MAX_FIRES,CAMPFIRE_MIN,CAMPFIRE_MAX,
        |payload,rows,dest|{
            let mut fires=Vec::with_capacity(rows);
            for _ in 0..rows{
                let pos=IVec3::new(payload.i32()?,payload.i32()?,payload.i32()?);
                let mask=payload.u8()?;
                if !((1u8)..(1u8<<SLOTS)).contains(&mask){return Err(SaveError::CorruptChunk);}
                let mut slots=[None;SLOTS];
                for (index,slot) in slots.iter_mut().enumerate(){
                    if mask&(1<<index)==0{continue;}
                    let at=payload.at;
                    let input=payload.slot(SAVE_VERSION_CAMPFIRE)?.ok_or(SaveError::CorruptChunk)?;
                    canonical.clear();
                    write_slot(&mut canonical,Some(input));
                    if canonical.as_slice()!=&payload.data[at..payload.at]{return Err(SaveError::CorruptChunk);}
                    let recipe=CookRecipe{output:ItemId(payload.u16()?),ticks:payload.u16()?};
                    if matches!(recipe.output.0,3800|4100|4101){return Err(SaveError::CorruptChunk);}
                    let elapsed=payload.u16()?;
                    *slot=Some(FoodSlot{input,recipe,elapsed});
                }
                fires.push(CampfireRecord{pos,slots});
            }
            dest.set_campfire_records(&fires,&registry).then_some(()).ok_or(SaveError::CorruptChunk)
        }
    )
}

const RIVER_SURFACE_TAG: &[u8; 4] = b"RIV1";

/// Guarda só colunas não vazias de chunks editados. Nos chunks
/// naturais a seed já reconstrói essas marcas; saves antigos não
/// recebem inferências sobre água colocada pelo jogador.
fn write_aquifer_perimeter(out: &mut Vec<u8>, world: &World) {
    let mut relevant: Vec<_> = world.chunks().filter_map(|chunk| {
        let masks = chunk.aquifer_perimeter()?;
        let count = masks.iter().filter(|&&m|m!=0).count() as u8;
        (chunk.edited && count != 0).then_some((chunk.pos,masks,count))
    }).collect();
    if relevant.is_empty() { return; }
    relevant.sort_unstable_by_key(|(pos,_,_)|(pos.x,pos.z));
    let base: [u8;4] = out[4..8].try_into().unwrap();
    let start = out.len();
    out.extend_from_slice(&(relevant.len() as u32).to_le_bytes());
    for (pos,masks,count) in relevant {
        out.extend_from_slice(&pos.x.to_le_bytes());
        out.extend_from_slice(&pos.z.to_le_bytes());
        out.push(count);
        for (column,&mask) in masks.iter().enumerate().filter(|(_,mask)|**mask!=0) {
            out.push(column as u8);
            out.extend_from_slice(&mask.to_le_bytes());
        }
    }
    let len = u32::try_from(out.len()-start).expect("tamanho do mapa de bordas");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&base);
    out.extend_from_slice(AQUIFER_FOOTER);
    out[4..8].copy_from_slice(&SAVE_VERSION_AQUIFER_PERIMETER.to_le_bytes());
}

fn read_aquifer_perimeter(payload: &[u8], world: &mut World) -> Result<(), SaveError> {
    let mut r=Reader { data:payload, at:0 };
    let count=r.u32()? as usize;
    if count==0 || count>world.chunk_count() { return Err(SaveError::CorruptChunk); }
    let mut last=None;
    for _ in 0..count {
        let pos=ChunkPos::new(r.i32()?,r.i32()?);
        let key=(pos.x,pos.z);
        if last.is_some_and(|prev|key<=prev) { return Err(SaveError::CorruptChunk); }
        last=Some(key);
        let columns=r.u8()?;
        if columns==0 || columns>60 {return Err(SaveError::CorruptChunk);}
        let mut prev=None;
        for _ in 0..columns {
            let column=r.u8()?;
            let mask=u128::from_le_bytes(r.take(16)?.try_into().unwrap());
            if prev.is_some_and(|last|column<=last)
                || !world.restore_aquifer_column(pos,column,mask) { return Err(SaveError::CorruptChunk); }
            prev=Some(column);
        }
    }
    if r.at!=payload.len() {return Err(SaveError::CorruptChunk);}
    Ok(())
}

fn write_river_surface(out: &mut Vec<u8>, world: &World) {
    let mut relevant: Vec<_> = world.chunks().filter_map(|chunk| {
        let columns = chunk.river_columns()?;
        let count = columns.iter().filter(|&&c| c != 0).count();
        (chunk.edited && count != 0).then_some((chunk.pos, columns, count as u16))
    }).collect();
    if relevant.is_empty() { return; }
    relevant.sort_unstable_by_key(|(pos,_,_)| (pos.x,pos.z));
    out.extend_from_slice(RIVER_SURFACE_TAG);
    out.extend_from_slice(&(relevant.len() as u32).to_le_bytes());
    for (pos, columns, count) in relevant {
        out.extend_from_slice(&pos.x.to_le_bytes());
        out.extend_from_slice(&pos.z.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        for (column, &code) in columns.iter().enumerate().filter(|(_,c)| **c != 0) {
            out.push(column as u8);
            out.extend_from_slice(&code.to_le_bytes());
        }
    }
}

fn read_river_surface(r: &mut Reader<'_>, world: &mut World) -> Result<(), SaveError> {
    r.take(RIVER_SURFACE_TAG.len())?;
    let sections = r.u32()? as usize;
    if sections == 0 || sections > world.chunk_count() { return Err(SaveError::CorruptChunk); }
    let mut last_pos = None;
    for _ in 0..sections {
        let pos = ChunkPos::new(r.i32()?, r.i32()?);
        let key = (pos.x,pos.z);
        if last_pos.is_some_and(|last| key <= last) { return Err(SaveError::CorruptChunk); }
        last_pos = Some(key);
        let count = r.u16()?;
        if count == 0 || count > 256 { return Err(SaveError::CorruptChunk); }
        let mut last_column = None;
        for _ in 0..count {
            let column = r.u8()?;
            let code = r.u16()?;
            if last_column.is_some_and(|last| column <= last)
                || !world.restore_river_surface(pos,column,code) {
                return Err(SaveError::CorruptChunk);
            }
            last_column = Some(column);
        }
    }
    Ok(())
}

fn write_chunks(out: &mut Vec<u8>, world: &World) -> u16 {
let mut chunk_features = 0;
// Só chunks editados vão para o save: o terreno gerado a seed recria
// igual na volta (streaming), então gravar tudo só inchava o arquivo
// conforme o jogador explorava. Saves antigos (v1, Fase 1) trazem todos
// os chunks; ao carregar eles entram como "editados" e são preservados.
// Ordena os chunks para o save ser determinístico.
let mut chunks: Vec<&Chunk> = world.chunks().filter(|c| c.edited).collect();
chunks.sort_by_key(|c| (c.pos.x, c.pos.z));
out.extend_from_slice(&(chunks.len() as u32).to_le_bytes());

for chunk in chunks {
    out.extend_from_slice(&chunk.pos.x.to_le_bytes());
    out.extend_from_slice(&chunk.pos.z.to_le_bytes());
    // RLE
    let mut runs: Vec<(u32, u16)> = Vec::new();
    for &b in chunk.blocks() {
        let b = if b == crate::block::STONE_PLATE_ON { crate::block::STONE_PLATE_OFF } else if b == crate::jardim_palido::PLATE_ON { crate::jardim_palido::PLATE_OFF } else { b };
        match runs.last_mut() {
            Some((count, id)) if *id == b.0 => *count += 1,
            _ => runs.push((1, b.0)),
        }
    }
    out.extend_from_slice(&(runs.len() as u32).to_le_bytes());
    for (count, id) in runs {
        // O escritor já visita cada run para gravar; não varre os
        // voxels de novo e não toca no caminho de render/simulação.
        chunk_features |= save_feature_bits(id);
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
    }
}

chunk_features
}

fn save_feature_bits(id:u16)->u16 {
    use crate::block::{CHEST_STATE_FIRST,CHEST_STATE_LAST,COMPARATOR_FIRST,COMPARATOR_LAST};
    if (CHEST_STATE_FIRST.0..=CHEST_STATE_LAST.0).contains(&id) {SAVE_FEATURE_CHEST_POSE}
    else if (COMPARATOR_FIRST.0..=COMPARATOR_LAST.0).contains(&id) {SAVE_FEATURE_COMPARATOR}
    else if id == crate::block::SMOKER.0 {SAVE_FEATURE_SMOKER}
    else if crate::block::is_stone_plate(BlockId(id)) {SAVE_FEATURE_STONE_PLATE}
    else if crate::block::door_powered(BlockId(id)) {SAVE_FEATURE_POWERED_DOOR}
    else if crate::block::is_ender_chest(BlockId(id)) {SAVE_FEATURE_ENDER_CHEST}
    else if crate::block::dragon_head_pose(BlockId(id)).is_some() {SAVE_FEATURE_DRAGON_TROPHY}
    else if crate::sign::SignPose::from_id(BlockId(id)).is_some(){SAVE_FEATURE_SIGN}
    else if crate::observer::state(BlockId(id)).is_some(){SAVE_FEATURE_OBSERVER}
    else if crate::dispenser::state(BlockId(id)).is_some(){SAVE_FEATURE_DISPENSER}
    else {0}
}

fn write_player(out: &mut Vec<u8>, player: Option<&PlayerSave>) {
// Seção do jogador (v2): flag + dados, ou só a flag zerada.
match player {
    None => out.push(0),
    Some(player) => {
        let st = &player.survival;
        #[cfg(feature="qa-recovery-compass-runtime")]
        let recovery_room=crate::recovery_qa::active();
        #[cfg(not(feature="qa-recovery-compass-runtime"))]
        let recovery_room=false;
        #[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native"))]
        if st.last_death.is_some()||recovery_room{
            // Distinct ordinary record: a signed RCP1 room never borrows
            // native authority, and old ordinary readers still refuse it.
            let native=cfg!(feature="qa-recovery-death-native")&&!recovery_room;
            out.push(if native{3}else{2});
            out.extend_from_slice(if native{b"RCD1"}else{b"RCP1"});
            if let Some(death)=st.last_death{
                out.push(death.dimension.id());
                for coordinate in [death.block.x,death.block.y,death.block.z]{
                    out.extend_from_slice(&coordinate.to_le_bytes());
                }
            }else{out.push(255);out.extend_from_slice(&[0;12]);}
        }else{out.push(1);}
        #[cfg(not(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native")))]
        {let _=recovery_room;out.push(1);}
        out.push(match st.mode {
            GameMode::Survival => 0,
            GameMode::Creative => 1,
        });
        for v in [
            st.health,
            st.hunger,
            st.saturation,
            player.pos.x,
            player.pos.y,
            player.pos.z,
            player.yaw,
            player.pitch,
            player.spawn.x,
            player.spawn.y,
            player.spawn.z,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(st.inventory.selected.min(8) as u8);
        for slot in st.inventory.slots.iter() {
            write_slot(out, *slot);
        }
        // XP (v3).
        for v in [st.experience.level, st.experience.points, st.experience.total] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        // Armadura, seed da mesa, fogo/ar e contador de usos (v5).
        for piece in st.armor.iter() {
            write_slot(out, *piece);
        }
        out.extend_from_slice(&st.enchant_seed.to_le_bytes());
        out.extend_from_slice(&st.fire_timer.to_le_bytes());
        out.extend_from_slice(&st.air_timer.to_le_bytes());
        out.extend_from_slice(&st.use_counter.to_le_bytes());
        // Efeitos de poção ativos (v14), com o tempo restante.
        let effects: Vec<_> = st.effects.iter().collect();
        out.push(effects.len().min(255) as u8);
        for effect in effects {
            out.push(effect.kind.id());
            out.push(effect.amplifier);
            out.extend_from_slice(&effect.remaining.to_le_bytes());
            out.extend_from_slice(&effect.tick_accum.to_le_bytes());
        }
    }
}

}

fn write_extras(out: &mut Vec<u8>, extras: &SaveExtras) {
let furnaces = extras.furnaces;
// Fornalhas (v3), ordenadas para o save ser determinístico.
let mut furnace_list: Vec<(&IVec3, &FurnaceState)> = furnaces.iter().collect();
furnace_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
out.extend_from_slice(&(furnace_list.len() as u32).to_le_bytes());
for (pos, furnace) in furnace_list {
    for v in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for slot in [furnace.input, furnace.fuel, furnace.output] {
        write_slot(out, slot);
    }
    for v in [
        furnace.burn_remaining,
        furnace.burn_total,
        furnace.cook_progress,
        furnace.xp_pending,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

// Baús (v4), ordenados para o save ser determinístico.
let mut chest_list: Vec<(&IVec3, &ChestState)> = extras.chests.iter().collect();
chest_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
out.extend_from_slice(&(chest_list.len() as u32).to_le_bytes());
for (pos, chest) in chest_list {
    for v in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for slot in chest.slots.iter() {
        write_slot(out, *slot);
    }
}
// Botões apertados (v4).
let mut button_list: Vec<(&IVec3, &f32)> = extras.button_timers.iter().collect();
button_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
out.extend_from_slice(&(button_list.len() as u32).to_le_bytes());
for (pos, left) in button_list {
    for v in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&left.to_le_bytes());
}

// Mesas de encantamento e bigornas (v5), conteúdo por posição.
let mut enchanting_list: Vec<(&IVec3, &EnchantingState)> = extras.enchanting.iter().collect();
enchanting_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
out.extend_from_slice(&(enchanting_list.len() as u32).to_le_bytes());
for (pos, state) in enchanting_list {
    for v in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    write_slot(out, state.item);
    write_slot(out, state.lapis);
}
let mut anvil_list: Vec<(&IVec3, &AnvilState)> = extras.anvils.iter().collect();
anvil_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
out.extend_from_slice(&(anvil_list.len() as u32).to_le_bytes());
for (pos, state) in anvil_list {
    for v in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    write_slot(out, state.left);
    write_slot(out, state.right);
    let rename = crate::item::item_name_prefix(&state.rename);
    out.push(rename.len() as u8);
    out.extend_from_slice(rename.as_bytes());
}

// Tech unificada (v7): máquinas e conduítes por posição, ordenados.
let empty_tech = TechState::new();
let tech = extras.tech.unwrap_or(&empty_tech);
let mut machine_list: Vec<(&IVec3, &MachineState)> = tech.machines.iter().collect();
machine_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
out.extend_from_slice(&(machine_list.len() as u32).to_le_bytes());
for (pos, machine) in machine_list {
    for v in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.push(match machine.kind {
        MachineKind::Generator => 0,
        MachineKind::Battery => 1,
        MachineKind::Crusher => 2,
        MachineKind::ElectricFurnace => 3,
        MachineKind::Compressor => 4,
        MachineKind::StorageController => 5,
    });
    out.push(machine.tier as u8);
    for slot in [machine.input, machine.fuel, machine.output] {
        write_slot(out, slot);
    }
    out.extend_from_slice(&machine.energy.to_le_bytes());
    out.extend_from_slice(&machine.progress_ticks.to_le_bytes());
    out.extend_from_slice(&machine.burn_remaining_ticks.to_le_bytes());
    out.extend_from_slice(&machine.burn_total_ticks.to_le_bytes());
    out.push(machine.fuse_burned as u8);
}
let mut conduit_list: Vec<(&IVec3, &ConduitState)> = tech.conduits.iter().collect();
conduit_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
out.extend_from_slice(&(conduit_list.len() as u32).to_le_bytes());
for (pos, conduit) in conduit_list {
    for v in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for face in conduit.faces {
        out.push(face.mode as u8);
        out.extend_from_slice(&face.filter.map(|f| f.0).unwrap_or(0).to_le_bytes());
    }
    write_slot(out, conduit.item_buffer);
    match conduit.fluid_buffer {
        None => {
            out.push(0);
            out.extend_from_slice(&0u32.to_le_bytes());
        }
        Some((kind, amount)) => {
            out.push(match kind {
                FluidKind::Water => 1,
                FluidKind::Lava => 2,
            });
            out.extend_from_slice(&amount.to_le_bytes());
        }
    }
    out.extend_from_slice(&conduit.item_cooldown.to_le_bytes());
}

    // Armazenamento digital (v8): drives, interfaces, CPUs, terminais.
    let digital = &tech.digital;
    let mut drive_list: Vec<(&IVec3, &DriveState)> = digital.drives.iter().collect();
    drive_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(drive_list.len() as u32).to_le_bytes());
    for (pos, drive) in drive_list {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(drive.cells.len().min(255) as u8);
        for cell in &drive.cells {
            out.push(cell.tier);
            out.extend_from_slice(&(cell.contents.len() as u32).to_le_bytes());
            for (item, count) in &cell.contents {
                out.extend_from_slice(&item.0.to_le_bytes());
                out.extend_from_slice(&count.to_le_bytes());
            }
        }
    }
    let mut interface_list: Vec<(&IVec3, &InterfaceState)> =
        digital.interfaces.iter().collect();
    interface_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(interface_list.len() as u32).to_le_bytes());
    for (pos, interface) in interface_list {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(interface.mode as u8);
        out.extend_from_slice(&interface.filter.map(|f| f.0).unwrap_or(0).to_le_bytes());
        out.extend_from_slice(&interface.cooldown.to_le_bytes());
        write_slot(out, interface.buffer);
    }
    let mut cpu_list: Vec<(&IVec3, &CpuState)> = digital.cpus.iter().collect();
    cpu_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(cpu_list.len() as u32).to_le_bytes());
    for (pos, cpu) in cpu_list {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(cpu.patterns.len().min(255) as u8);
        for pattern in &cpu.patterns {
            write_pattern(out, pattern);
        }
        match &cpu.job {
            None => out.push(0),
            Some(job) => {
                out.push(1);
                out.extend_from_slice(&job.output.0.to_le_bytes());
                out.push(job.output_count);
                out.extend_from_slice(&job.batches_left.to_le_bytes());
                out.extend_from_slice(&job.progress_ticks.to_le_bytes());
                write_amounts(out, &job.inputs);
                write_amounts(out, &job.reserved);
                match job.output_buffer {
                    None => out.push(0),
                    Some((item, count)) => {
                        out.push(1);
                        out.extend_from_slice(&item.0.to_le_bytes());
                        out.extend_from_slice(&count.to_le_bytes());
                    }
                }
                write_amounts(out, &job.missing);
                // Etapas do plano recursivo (v9).
                out.push(job.steps.len().min(255) as u8);
                for step in job.steps.iter().take(255) {
                    out.extend_from_slice(&step.output.0.to_le_bytes());
                    out.push(step.output_count);
                    out.extend_from_slice(&step.batches_left.to_le_bytes());
                    out.extend_from_slice(&step.progress_ticks.to_le_bytes());
                    write_amounts(out, &step.inputs);
                    write_amounts(out, &step.reserved);
                    match step.output_buffer {
                        None => out.push(0),
                        Some((item, count)) => {
                            out.push(1);
                            out.extend_from_slice(&item.0.to_le_bytes());
                            out.extend_from_slice(&count.to_le_bytes());
                        }
                    }
                }
            }
        }
    }
    let mut terminal_list: Vec<&IVec3> = digital.terminals.iter().collect();
    terminal_list.sort_by_key(|pos| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(terminal_list.len() as u32).to_le_bytes());
    for pos in terminal_list {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    // Cinética própria (v10): nós por posição, ordenados.
    let mut kinetic_list: Vec<(&IVec3, &KineticNodeState)> =
        tech.kinetic.nodes.iter().collect();
    kinetic_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(kinetic_list.len() as u32).to_le_bytes());
    for (pos, node) in kinetic_list {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&node.crank_ticks.to_le_bytes());
        write_slot(out, node.input);
        write_slot(out, node.output);
        out.extend_from_slice(&node.progress_ticks.to_le_bytes());
        out.extend_from_slice(&node.progress_item.map(|i| i.0).unwrap_or(0).to_le_bytes());
        out.push(node.belt_items.len().min(255) as u8);
        for item in node.belt_items.iter().take(255) {
            write_slot(out, Some(item.stack));
            out.extend_from_slice(&item.progress.to_le_bytes());
        }
        write_slot(out, node.hopper_buffer);
        out.extend_from_slice(&node.hopper_cooldown.to_le_bytes());
        out.extend_from_slice(&node.angle.to_le_bytes());
    }

    // Vila/aldeões (v11): estado de materialização + aldeões/golem
    // vivos, ordenados para o save ser determinístico.
    let empty_state = VillageState::default();
    let (village_state, village_mobs): (&VillageState, &[Mob]) = match &extras.village {
        Some(v) => (v.state, v.mobs),
        None => (&empty_state, &[]),
    };
    let mut spawned: Vec<(i32, i32, u8)> = village_state.spawned.iter().copied().collect();
    spawned.sort();
    out.extend_from_slice(&(spawned.len() as u32).to_le_bytes());
    for (rx, rz, index) in spawned {
        out.extend_from_slice(&rx.to_le_bytes());
        out.extend_from_slice(&rz.to_le_bytes());
        out.push(index);
    }
    let mut claimed: Vec<IVec3> = village_state.claimed_chests.iter().copied().collect();
    claimed.sort_by_key(|pos| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(claimed.len() as u32).to_le_bytes());
    for pos in claimed {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    let mut mobs: Vec<&Mob> = village_mobs
        .iter()
        .filter(|m| (m.kind.is_village_mob() || (cfg!(feature="qa-aldeia") && matches!(m.kind,MobKind::Zombie|MobKind::ZombieVillager) && m.villager.is_some())) && m.health > 0.0)
        .collect();
    mobs.sort_by_key(|m| m.id);
    out.extend_from_slice(&(mobs.len() as u32).to_le_bytes());
    for mob in mobs {
        out.push(match mob.kind {
            MobKind::Golem => 1,
            _ => 0,
        });
        out.extend_from_slice(&mob.id.to_le_bytes());
        for v in [mob.pos.x, mob.pos.y, mob.pos.z, mob.vel.x, mob.vel.y, mob.vel.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&mob.yaw.to_le_bytes());
        out.extend_from_slice(&mob.health.to_le_bytes());
        match mob.home_center {
            Some(center) => {
                out.push(1);
                for v in [center.x, center.y, center.z] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            None => out.push(0),
        }
        if mob.kind != MobKind::Golem {
            let data = mob.villager.unwrap_or(VillagerData::new(
                None,
                IVec3::new(0, 0, 0),
                IVec3::new(0, 0, 0),
                IVec3::new(0, 0, 0),
                IVec3::new(0, 0, 0),
            ));
            out.push(data.profession.map(|p| p.id() + 1).unwrap_or(0));
            out.push(data.level);
            out.extend_from_slice(&data.xp.to_le_bytes());
            for pos in [data.home, data.bed, data.workstation, data.village_center] {
                for v in [pos.x, pos.y, pos.z] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            out.extend_from_slice(&data.uses);
            out.extend_from_slice(&data.restock_timer.to_le_bytes());
        }
    }

    // Progressão final (v12): chefe derrotado/saída/cristais/chefe vivo.
    let default_endgame = EndgameState::default();
    let endgame = extras.endgame.unwrap_or(&default_endgame);
    out.push(endgame.boss_defeated as u8);
    out.push(endgame.exit_portal_built as u8);
    out.extend_from_slice(&endgame.crystal_mask.to_le_bytes());
    match &endgame.boss {
        Some(boss) if boss.health > 0.0 && !endgame.boss_defeated => {
            out.push(1);
            for v in [
                boss.health,
                boss.pos.x,
                boss.pos.y,
                boss.pos.z,
                boss.vel.x,
                boss.vel.y,
                boss.vel.z,
                boss.yaw,
                boss.phase_timer,
                boss.angle,
            ] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.push(boss.phase.id());
        }
        _ => out.push(0),
    }
    // Baús de estrutura entregues (v13), ordenados (save determinístico).
    let empty_structures = StructureState::default();
    let structures = extras.structures.unwrap_or(&empty_structures);
    let mut delivered: Vec<&IVec3> = structures.delivered.iter().collect();
    delivered.sort_by_key(|pos| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(delivered.len() as u32).to_le_bytes());
    for pos in delivered {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    // Suportes de poções (v14), ordenados (save determinístico).
    let empty_brewing = HashMap::new();
    let brewing = extras.brewing.unwrap_or(&empty_brewing);
    let mut brewing_list: Vec<(&IVec3, &BrewingStandState)> = brewing.iter().collect();
    brewing_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(brewing_list.len() as u32).to_le_bytes());
    for (pos, stand) in brewing_list {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        write_slot(out, stand.ingredient);
        write_slot(out, stand.fuel);
        for bottle in stand.bottles {
            write_slot(out, bottle);
        }
        out.push(stand.fuel_charges);
        out.extend_from_slice(&stand.remaining_for_save().to_le_bytes());
    }
    // Chefe wither vivo (v15): flag + estado para retomar a luta.
    match extras.wither {
        Some(boss) if boss.health > 0.0 => {
            out.push(1);
            for v in [
                boss.health,
                boss.pos.x,
                boss.pos.y,
                boss.pos.z,
                boss.vel.x,
                boss.vel.y,
                boss.vel.z,
                boss.yaw,
                boss.charge_timer,
            ] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        _ => out.push(0),
    }
    // Faróis (v15), ordenados: posição, efeito (255 = nenhum) e
    // regeneração secundária.
    let empty_beacons = HashMap::new();
    let beacons = extras.beacons.unwrap_or(&empty_beacons);
    let mut beacon_list: Vec<(&IVec3, &crate::beacon::BeaconState)> = beacons.iter().collect();
    beacon_list.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    out.extend_from_slice(&(beacon_list.len() as u32).to_le_bytes());
    for (pos, state) in beacon_list {
        for v in [pos.x, pos.y, pos.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(state.effect.map(|e| e.id()).unwrap_or(255));
        out.push(state.secondary_regen as u8);
    }
}

fn write_amounts(out: &mut Vec<u8>, amounts: &[(ItemId, u32)]) {
    out.push(amounts.len().min(255) as u8);
    for (item, count) in amounts.iter().take(255) {
        out.extend_from_slice(&item.0.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
    }
}

fn write_pattern(out: &mut Vec<u8>, pattern: &Pattern) {
    out.extend_from_slice(&pattern.output.0.to_le_bytes());
    out.push(pattern.output_count);
    write_amounts(out, &pattern.inputs);
}

/// IDs ambíguos de save antigo: (número gravado, item de bloco novo).
/// O material de mesmo número é o próprio número (ficou onde estava).
const LEGACY_AMBIGUOUS: [(u16, u16); 6] = [
    (108, 400), // barra de ferro x estante de livros
    (109, 401), // barra de cobre x mesa de encantamento
    (110, 402), // barra de ouro x bigorna
    (113, 403), // trigo x obsidiana
    (114, 404), // sementes x cana-de-açúcar
    (115, 405), // muda x bloco de ferro
];

/// Resgata padrão de save antigo (v8 ou menos) casando saída +
/// ingredientes agregados com as receitas conhecidas nas duas
/// interpretações de cada ID ambíguo. Só troca se exatamente uma
/// interpretação casa com uma receita; senão fica o material
/// (resolução padrão documentada no topo do módulo).
fn migrate_legacy_pattern(version: u32, pattern: Pattern) -> Pattern {
    if version >= 9 {
        return pattern;
    }
    let ambiguous: Vec<u16> = LEGACY_AMBIGUOUS
        .iter()
        .map(|(old, _)| *old)
        .filter(|old| {
            pattern.output.0 == *old || pattern.inputs.iter().any(|(item, _)| item.0 == *old)
        })
        .collect();
    if ambiguous.is_empty() {
        return pattern;
    }
    let recipes = crate::crafting::recipes();
    let mut matches: Vec<Pattern> = Vec::new();
    for mask in 0..(1u32 << ambiguous.len()) {
        let map = |id: ItemId| -> ItemId {
            for (i, old) in ambiguous.iter().enumerate() {
                if id.0 == *old && mask & (1 << i) != 0 {
                    let new = LEGACY_AMBIGUOUS
                        .iter()
                        .find(|(o, _)| o == old)
                        .map(|(_, n)| *n)
                        .unwrap_or(*old);
                    return ItemId(new);
                }
            }
            id
        };
        let candidate = Pattern {
            output: map(pattern.output),
            output_count: pattern.output_count,
            inputs: pattern
                .inputs
                .iter()
                .map(|(item, count)| (map(*item), *count))
                .collect(),
        };
        let is_recipe = recipes.iter().any(|recipe| {
            if recipe.output != candidate.output
                || recipe.output_count != candidate.output_count
            {
                return false;
            }
            let mut needed: Vec<(ItemId, u32)> = Vec::new();
            let cells: Vec<ItemId> = if recipe.is_shapeless() {
                recipe.ingredients.clone()
            } else {
                recipe.pattern.iter().flatten().copied().collect()
            };
            for item in cells {
                match needed.iter_mut().find(|(i, _)| *i == item) {
                    Some((_, n)) => *n += 1,
                    None => needed.push((item, 1)),
                }
            }
            needed.sort();
            let mut have = candidate.inputs.clone();
            have.sort();
            needed == have
        });
        if is_recipe && !matches.contains(&candidate) {
            matches.push(candidate);
        }
    }
    if matches.len() == 1 {
        matches.remove(0)
    } else {
        pattern
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], SaveError> {
        let end = self.at.checked_add(n).ok_or(SaveError::Truncated)?;
        let slice = self.data.get(self.at..end).ok_or(SaveError::Truncated)?;
        self.at = end;
        Ok(slice)
    }
    fn u32(&mut self) -> Result<u32, SaveError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, SaveError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, SaveError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn u16(&mut self) -> Result<u16, SaveError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u8(&mut self) -> Result<u8, SaveError> {
        Ok(self.take(1)?[0])
    }
    fn f32(&mut self) -> Result<f32, SaveError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    /// Posição de bloco persistida, já com o deslocamento de
    /// migração em Y (`dy` = +96 vindo da v15 ou menos, 0 na v16).
    /// Toda posição lida do arquivo passa por aqui — é o que garante
    /// que nenhum extra fique para trás na migração.
    fn ivec3(&mut self, dy: i32) -> Result<IVec3, SaveError> {
        Ok(IVec3::new(self.i32()?, self.i32()? + dy, self.i32()?))
    }
    /// Posição contínua persistida (jogador, aldeão, chefes), com o
    /// mesmo deslocamento. Velocidade NÃO passa por aqui: lê f32
    /// cru, porque velocidade não é posição.
    fn vec3_pos(&mut self, dy: i32) -> Result<Vec3, SaveError> {
        Ok(Vec3::new(self.f32()?, self.f32()? + dy as f32, self.f32()?))
    }
    fn slot(&mut self, version: u32) -> Result<Option<ItemStack>, SaveError> {
        let item = ItemId(self.u16()?);
        if item.0==5008&&!cfg!(feature="qa-parrot-egg-native"){return Err(SaveError::CorruptChunk);}
        if item.0==5009&&!cfg!(feature="qa-ocelot-egg-native"){return Err(SaveError::CorruptChunk);}
        if item.0==5010&&!cfg!(feature="qa-creeper-egg-direct"){return Err(SaveError::CorruptChunk);}
        if item.0==3641&&!cfg!(feature="qa-vine-native"){return Err(SaveError::CorruptChunk);}
        if item.0==3690&&!cfg!(feature="qa-lily-pad"){return Err(SaveError::CorruptChunk);}
        if matches!(item.0,4100|4101){
            #[cfg(feature="qa-recovery-compass-runtime")]
            let allowed=crate::recovery_qa::private_read();
            #[cfg(not(feature="qa-recovery-compass-runtime"))]
            let allowed=false;
            if !allowed{return Err(SaveError::CorruptChunk);}
        }
        if item.0==3800{
            #[cfg(feature="qa-chiseled-bookshelf-runtime")]
            let allowed=crate::chiseled_bookshelf_app_carrier::private_read()&&crate::chiseled_bookshelf_runtime::craft_enabled();
            #[cfg(not(feature="qa-chiseled-bookshelf-runtime"))]
            let allowed=false;
            if !allowed{return Err(SaveError::CorruptChunk);}
        }
        if item.0==4194&&!cfg!(feature="qa-stonecutter-native"){return Err(SaveError::CorruptChunk);}
        if (4198..=4199).contains(&item.0)&&!cfg!(feature="qa-recovery-native-items"){return Err(SaveError::CorruptChunk);}
        if item.0==4200&&!cfg!(feature="qa-hay-native"){return Err(SaveError::CorruptChunk);}
        if !mycelium_item_read_allowed(item.0){return Err(SaveError::CorruptChunk);}
        if item.0==3700{
            #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
            let permitted=crate::stonecutter_station_qa::private_read();
            #[cfg(not(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime"))))]
            let permitted=false;
            if !permitted{return Err(SaveError::CorruptChunk);}
        }
        let count = self.u8()?;
        let durability_raw = self.u16()?;
        let (enchants, name, canonical_name, empty_packed, trim) = if version >= 5 {
            let packed = self.u32()?;
            let name_len = self.u8()? as usize;
            let name_bytes = self.take(name_len)?;
            let name = std::str::from_utf8(name_bytes).ok().and_then(ItemName::new);
            // Byte alto = enfeite, mas so em peca de armadura: nos
            // demais itens aqueles bits sao dos encantamentos QA
            // (camaras) e continuam lidos como encantamento.
            let trimmable = crate::ferraria::is_trimmable_item(item);
            let trim = if trimmable {
                let code=(packed >> 24) as u8;
                if code==0{None}else{Some(crate::ferraria::Trim::from_code(code).ok_or(SaveError::CorruptChunk)?)}
            } else { None };
            // Em armadura o byte alto e do enfeite, nao dos
            // encantamentos QA (de arma, impossiveis numa peca).
            let packed_enchants = if trimmable { packed & 0x00FF_FFFF } else { packed };
            (EnchantSet::unpack(packed_enchants), name, name.map(|n| n.as_str().as_bytes()==name_bytes).unwrap_or(name_bytes.is_empty()), packed==0, trim)
        } else {
            (EnchantSet::new(), None,true,true,None)
        };
        if matches!(item.0,3700|3800)&&(!(1..=64).contains(&count)||durability_raw!=0xFFFF||!canonical_name||name.is_some()||!empty_packed){return Err(SaveError::CorruptChunk);}
        if matches!(item.0,4100|4101)&&(!(1..=64).contains(&count)||durability_raw!=0xFFFF||!canonical_name||!empty_packed){return Err(SaveError::CorruptChunk);}
        if crate::cod::FishSpecies::from_bucket(item).is_some()&&durability_raw!=0xFFFF&&(count!=1||!canonical_name||!empty_packed) {return Err(SaveError::CorruptChunk);}
        if item.is_none() || count == 0 {
            return Ok(None);
        }
        let hive_payload=if crate::hive_bundle::hive_item(item)&&durability_raw!=0xFFFF{
            Some(crate::hive_bundle::HiveBundleId::new(durability_raw).ok_or(SaveError::CorruptChunk)?)
        }else{None};
        let fish_bucket_health=if crate::cod::FishSpecies::from_bucket(item).is_some()&&durability_raw!=0xFFFF{
            if count!=1||!enchants.is_empty(){return Err(SaveError::CorruptChunk);}
            Some(crate::cod::BucketFishHealth::decode(durability_raw,item).ok_or(SaveError::CorruptChunk)?)
        }else{None};
        Ok(Some(ItemStack {
            item,
            count,
            durability: if durability_raw == 0xFFFF||hive_payload.is_some()||fish_bucket_health.is_some() { None } else { Some(durability_raw) },
            enchants,
            name,
            trim,
            shulker_box: None,
            hive_payload,
            fish_bucket_health,
            #[cfg(feature="qa-item-components-live")]
            components:crate::item::ItemComponents::EMPTY,
        }))
    }
    fn amounts(&mut self) -> Result<Vec<(ItemId, u32)>, SaveError> {
        let count = self.u8()?;
        let mut out = Vec::new();
        for _ in 0..count {
            let item = ItemId(self.u16()?);
            if matches!(item.0,3700|3800|4100|4101|5008|5009|5010)||(item.0==4194&&!cfg!(feature="qa-stonecutter-native"))||((4198..=4199).contains(&item.0)&&!cfg!(feature="qa-recovery-native-items"))||(item.0==4200&&!cfg!(feature="qa-hay-native"))||!mycelium_item_read_allowed(item.0){return Err(SaveError::CorruptChunk);}
            let amount = self.u32()?;
            if !item.is_none() && amount > 0 {
                out.push((item, amount));
            }
        }
        Ok(out)
    }
    fn pattern(&mut self, version: u32) -> Result<Pattern, SaveError> {
        let output = ItemId(self.u16()?);
        if matches!(output.0,3700|3800|4100|4101|5008|5009|5010)||(output.0==4194&&!cfg!(feature="qa-stonecutter-native"))||((4198..=4199).contains(&output.0)&&!cfg!(feature="qa-recovery-native-items"))||(output.0==4200&&!cfg!(feature="qa-hay-native"))||!mycelium_item_read_allowed(output.0){return Err(SaveError::CorruptChunk);}
        let output_count = self.u8()?;
        let inputs = self.amounts()?;
        Ok(migrate_legacy_pattern(version, Pattern { output, output_count, inputs }))
    }
}

pub fn world_from_bytes(data: &[u8]) -> Result<World, SaveError> {
    Ok(game_from_bytes(data)?.world)
}

fn split_villager_inventory(data:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    let (body,outer)=timing_body(data)?;
    if outer!=SAVE_VERSION_VILLAGER_INVENTORY{return Err(SaveError::CorruptChunk);}
    let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
    if &body[f+8..]!=VILLAGER_INVENTORY_FOOTER{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    // supported_save_version excludes V80, all signed QA types and unknown
    // versions; do not recurse through nested or reversed farm envelopes.
    if n<10||inner<SAVE_VERSION||!supported_pre_farm_version(inner){return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());Ok((base,&body[start..f]))
}
fn apply_villager_inventory(loaded:&mut SaveGame,payload:&[u8],allow_breed_food:bool)->Result<(),SaveError>{
    use crate::villager_farm::{FarmState,PrivateInventory,SLOTS};
    if !payload.starts_with(VILLAGER_INVENTORY_ARCHIVE){return Err(SaveError::CorruptChunk);}
    let mut r=Reader{data:payload,at:4};
    if r.u8()?!=1||r.u8()?!=Dimension::Overworld.id(){return Err(SaveError::CorruptChunk);}
    let(surface,mobs)=if loaded.world.dimension==Dimension::Overworld{(&mut loaded.world,&loaded.village_mobs)}
    else{let d=loaded.others.iter_mut().find(|d|d.dimension==Dimension::Overworld).ok_or(SaveError::CorruptChunk)?;
        (&mut d.world,&d.village_mobs)};
    let count=r.u32()? as usize;
    if count>mobs.len()||count>(payload.len().saturating_sub(10))/(8+SLOTS*10){return Err(SaveError::CorruptChunk);}
    let mut ids=std::collections::HashSet::new();
    for m in mobs.iter().filter(|m|m.kind==MobKind::Villager&&m.villager.is_some()&&m.health>0.){
        if !ids.insert(m.id){return Err(SaveError::CorruptChunk);}
    }
    let mut state=FarmState::default();let mut previous=None;
    for _ in 0..count{
        let id=r.u64()?;
        if previous.is_some_and(|p|p>=id)||!ids.contains(&id){return Err(SaveError::CorruptChunk);}
        previous=Some(id);
        let mut inv=PrivateInventory::default();
        for slot in &mut inv.slots{
            let start=r.at;let s=r.slot(SAVE_VERSION_VILLAGER_INVENTORY)?;
            // Reject non-canonical empty records or discarded invalid
            // metadata rather than silently losing a stack.
            let mut canonical=Vec::new();write_slot(&mut canonical,s);
            if canonical!=payload[start..r.at]{return Err(SaveError::CorruptChunk);}
            if !allow_breed_food&&s.is_some_and(|s|matches!(s.item,crate::item::ITEM_BREAD|crate::item::ITEM_BEETROOT)){return Err(SaveError::CorruptChunk);}
            *slot=s;
        }
        if inv.is_empty()||!inv.valid(){return Err(SaveError::CorruptChunk);}
        state.inventories.insert(id,inv);
    }
    if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    surface.villager_farm=Some(state);
    Ok(())
}
fn split_villager_breed(data:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    let (body,outer)=timing_body(data)?;
    if outer!=SAVE_VERSION_VILLAGER_BREED{return Err(SaveError::CorruptChunk);}
    let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
    if &body[f+8..]!=VILLAGER_BREED_FOOTER{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    // supported_save_version excludes V80, all signed QA types and unknown
    // versions; do not recurse through nested or reversed farm envelopes.
    if n<26||inner!=SAVE_VERSION_VILLAGER_INVENTORY{return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());Ok((base,&body[start..f]))
}
fn apply_villager_breed(loaded:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
        use crate::villager_breed::{BreedState,Life};
        if !payload.starts_with(VILLAGER_BREED_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};
        if r.u8()?!=1||r.u8()?!=Dimension::Overworld.id(){return Err(SaveError::CorruptChunk);}
        let serial=r.u64()?;let rng=r.u64()?;let count=r.u32()?as usize;
        if rng==0||payload.len()!=26usize.checked_add(13usize.checked_mul(count).ok_or(SaveError::CorruptChunk)?).ok_or(SaveError::CorruptChunk)?{return Err(SaveError::CorruptChunk);}
        let(surface,mobs)=if loaded.world.dimension==Dimension::Overworld{(&mut loaded.world,&mut loaded.village_mobs)}
        else{let d=loaded.others.iter_mut().find(|d|d.dimension==Dimension::Overworld).ok_or(SaveError::CorruptChunk)?;
            (&mut d.world,&mut d.village_mobs)};
        if surface.villager_farm.is_none()||count>mobs.len(){return Err(SaveError::CorruptChunk);}
        let mut ids=HashMap::new();
        for (i,m) in mobs.iter().enumerate(){
            if m.kind==MobKind::Villager&&m.villager.is_some()&&m.health>0.&&ids.insert(m.id,i).is_some(){
                return Err(SaveError::CorruptChunk);
            }
        }
        let mut state=BreedState::default();state.serial=serial;state.rng=rng;
        let mut previous=None;
        for _ in 0..count{
            let id=r.u64()?;let life=Life{age:r.i32()?,food:r.u8()?};
            if previous.is_some_and(|p|p>=id)||!life.valid()||life.empty(){return Err(SaveError::CorruptChunk);}
            previous=Some(id);let i=*ids.get(&id).ok_or(SaveError::CorruptChunk)?;
            if life.age<0{
                let v=mobs[i].villager.ok_or(SaveError::CorruptChunk)?;
                if v.profession.is_some()||v.xp!=0||v.uses.iter().any(|&u|u!=0)||u64::MAX-id>=serial{return Err(SaveError::CorruptChunk);}
            }
            state.records.insert(id,life);
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
        state.sync_loaded(mobs);surface.villager_breed=Some(state);
    Ok(())
}
fn read_villager_inventory_envelope(data:&[u8],allow_breed_food:bool)->Result<SaveGame,SaveError>{
    let (base,payload)=split_villager_inventory(data)?;
    let mut loaded=game_from_bytes_body(&base)?;
    apply_villager_inventory(&mut loaded,payload,allow_breed_food)?;
    loaded.versao=SAVE_VERSION_VILLAGER_INVENTORY;Ok(loaded)
}
#[cfg(feature="qa-composter-common-native")]
mod composter_common_profile;
#[cfg(feature="qa-common-hopper-native")]
mod common_hopper_profile;
#[cfg(feature="qa-hut-cat-native")]
mod hut_cat_profile;
#[cfg(feature="qa-native-world-clock")]
mod native_clock_profile;
#[cfg(feature="qa-slime-occupation-native")] mod occupation_profile;
#[cfg(feature="qa-slime-origin-native")] mod slime_origin_profile;
#[cfg(feature="qa-endermite-ordinary")]
mod endermite_ordinary_profile;
#[cfg(feature="qa-pearl-ordinary-archive")] mod pearl_ordinary_profile;
#[cfg(feature="qa-pearl-end-transit-native")] mod pearl_transit_profile;
#[cfg(feature="qa-skeleton-egg-app")] pub(crate) mod equine_egg_profile;
pub fn game_from_bytes(data:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-ordinary-plain-bow-room")] if save_version_of(data)==Some(ordinary_plain_bow_profile::VERSION){return Err(SaveError::UnsupportedVersion(ordinary_plain_bow_profile::VERSION));}
    let game=game_from_bytes_dispatch(data)?;
    #[cfg(feature="qa-ordinary-plain-bow-room")] if game.world.ordinary_plain_bow_owner&&!ordinary_plain_bow_profile::decoding_inner(){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-skeleton-egg-app")] if save_version_of(data)!=Some(equine_egg_profile::VERSION)&&!equine_egg_profile::decoding_inner()&&equine_egg_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-spawn-egg-profile")]
    let egg_outer=save_version_of(data)==Some(spawn_egg_profile::VERSION);
    #[cfg(feature="qa-spawn-egg-spawner-profile")]
    let egg_outer=egg_outer||save_version_of(data)==Some(egg_spawner_profile::VERSION);
    #[cfg(feature="qa-mycelium-native")]
    let egg_outer=egg_outer||mycelium_profile::owns_inner(data,spawn_egg_profile::VERSION)||mycelium_profile::owns_inner(data,egg_spawner_profile::VERSION);
    #[cfg(feature="qa-creeper-egg-direct")]
    let egg_outer=egg_outer||creeper_egg_profile::owns_inner(data,spawn_egg_profile::VERSION);
    #[cfg(all(feature="qa-creeper-egg-direct",feature="qa-spawn-egg-spawner-profile"))]
    let egg_outer=egg_outer||creeper_egg_profile::owns_inner(data,egg_spawner_profile::VERSION);
    #[cfg(feature="qa-general79-composite")] let egg_outer=egg_outer||selected_egg_chain_owns(data,spawn_egg_profile::VERSION)||selected_egg_chain_owns(data,egg_spawner_profile::VERSION);
    #[cfg(feature="qa-spawn-egg-profile")]
    if !egg_outer&&!spawn_egg_profile::decoding_inner()&&spawn_egg_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-spawn-egg-spawner-profile")]
    if !egg_station_outer(data)&&!composite_cage_outer(data)&&!egg_spawner_profile::decoding_inner()&&egg_spawner_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-creeper-egg-direct")]
    if save_version_of(data)!=Some(creeper_egg_profile::VERSION)&&!creeper_egg_profile::decoding_inner()&&!composite_creeper_outer(data)&&creeper_egg_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-mycelium-native")]
    if save_version_of(data)!=Some(mycelium_profile::VERSION)&&!mycelium_profile::decoding_inner()&&mycelium_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-ocelot-profile")] let ocelot_outer=save_version_of(data)==Some(ocelot_profile::VERSION);
    #[cfg(feature="qa-ocelot-breed-profile")] let ocelot_outer=ocelot_outer||save_version_of(data)==Some(ocelot_breed_profile::VERSION);
    #[cfg(feature="qa-ocelot-egg-native")] let ocelot_outer=ocelot_outer||((egg_outer||composite_ocelot_outer(data))&&spawn_egg_profile::ocelot_claims_valid(&game));
    #[cfg(feature="qa-equine-cargo-profile")] {
        let mut equine_outer=save_version_of(data)==Some(equine_cargo_profile::VERSION);
        #[cfg(feature="qa-skeleton-trap-profile")] if save_version_of(data)==Some(skeleton_trap_profile::VERSION){equine_outer=true;}
        #[cfg(feature="qa-skeleton-trap-gear-profile")] if save_version_of(data)==Some(skeleton_gear_profile::VERSION){equine_outer=true;}
        #[cfg(feature="qa-skeleton-trap-arrow-profile")] if save_version_of(data)==Some(skeleton_arrow_profile::VERSION){equine_outer=true;}
        #[cfg(feature="qa-skeleton-trap-items")] if save_version_of(data)==Some(skeleton_item_profile::VERSION){equine_outer=true;}
        #[cfg(feature="qa-skeleton-trap-player-bow")] if save_version_of(data)==Some(player_gear_arrow_profile::VERSION){equine_outer=true;}
        #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if save_version_of(data)==Some(embedded_arrow_profile::VERSION){equine_outer=true;}
        #[cfg(feature="qa-skeleton-egg-app")] if (save_version_of(data)==Some(equine_egg_profile::VERSION)||(save_version_of(data)==Some(equine_egg_profile::ORIGIN_VERSION)&&equine_egg_profile::origin_owned()))&&equine_egg_profile::valid_scope(&game){equine_outer=true;}
        if !equine_outer&&std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.equine_archive().is_empty()){return Err(SaveError::CorruptChunk);}
    }
    #[cfg(feature="qa-skeleton-trap-profile")] {
        let mut trap_outer=save_version_of(data)==Some(skeleton_trap_profile::VERSION);
        #[cfg(feature="qa-skeleton-trap-gear-profile")] if save_version_of(data)==Some(skeleton_gear_profile::VERSION){trap_outer=true;}
        #[cfg(feature="qa-skeleton-trap-arrow-profile")] if save_version_of(data)==Some(skeleton_arrow_profile::VERSION){trap_outer=true;}
        #[cfg(feature="qa-skeleton-trap-items")] if save_version_of(data)==Some(skeleton_item_profile::VERSION){trap_outer=true;}
        #[cfg(feature="qa-skeleton-trap-player-bow")] if save_version_of(data)==Some(player_gear_arrow_profile::VERSION){trap_outer=true;}
        #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if save_version_of(data)==Some(embedded_arrow_profile::VERSION){trap_outer=true;}
        if !trap_outer&&std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.skeleton_trap_archive().is_empty()){return Err(SaveError::CorruptChunk);}
    }
    #[cfg(feature="qa-skeleton-trap-gear-profile")] {
        #[allow(unused_mut)] let mut gear_outer=save_version_of(data)==Some(skeleton_gear_profile::VERSION);
        #[cfg(feature="qa-skeleton-trap-arrow-profile")] if save_version_of(data)==Some(skeleton_arrow_profile::VERSION){gear_outer=true;}
        #[cfg(feature="qa-skeleton-trap-items")] if save_version_of(data)==Some(skeleton_item_profile::VERSION){gear_outer=true;}
        #[cfg(feature="qa-skeleton-trap-player-bow")] if save_version_of(data)==Some(player_gear_arrow_profile::VERSION){gear_outer=true;}
        #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if save_version_of(data)==Some(embedded_arrow_profile::VERSION){gear_outer=true;}
        if !gear_outer&&std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.skeleton_gear_archive().is_empty()){return Err(SaveError::CorruptChunk);}
    }
    #[cfg(feature="qa-skeleton-trap-arrow-profile")] let arrow_outer=save_version_of(data)==Some(skeleton_arrow_profile::VERSION);
    #[cfg(feature="qa-skeleton-trap-items")] let arrow_outer=arrow_outer||save_version_of(data)==Some(skeleton_item_profile::VERSION);
    #[cfg(feature="qa-skeleton-trap-player-bow")] let arrow_outer=arrow_outer||save_version_of(data)==Some(player_gear_arrow_profile::VERSION);
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] let arrow_outer=arrow_outer||save_version_of(data)==Some(embedded_arrow_profile::VERSION);
    #[cfg(feature="qa-skeleton-trap-arrow-profile")] if !arrow_outer&&std::iter::once(&game.endgame).chain(game.others.iter().map(|d|&d.endgame)).any(|s|s.projectiles.iter().any(|p|p.trap_arrow.is_some())){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-skeleton-trap-player-bow")] let player_gear_outer=matches!(save_version_of(data),Some(player_gear_arrow_profile::VERSION|skeleton_item_profile::VERSION));
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] let player_gear_outer=player_gear_outer||save_version_of(data)==Some(embedded_arrow_profile::VERSION);
    #[cfg(feature="qa-skeleton-trap-player-bow")] if !player_gear_outer&&std::iter::once(&game.endgame).chain(game.others.iter().map(|d|&d.endgame)).any(|s|s.projectiles.iter().any(|p|p.player_gear_arrow.is_some())){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if !matches!(save_version_of(data),Some(embedded_arrow_profile::VERSION|skeleton_item_profile::VERSION))&&std::iter::once(&game.endgame).chain(game.others.iter().map(|d|&d.endgame)).any(|s|s.projectiles.iter().any(|p|p.player_gear_ground.is_some())){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-ocelot-profile")]
    if !ocelot_outer&&(!game.world.ocelot_records().is_empty()||game.others.iter().any(|d|!d.world.ocelot_records().is_empty())){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-ocelot-breed-profile")]
    if save_version_of(data)!=Some(ocelot_breed_profile::VERSION)&&(!game.world.ocelot_lifecycles().is_empty()||game.others.iter().any(|d|!d.world.ocelot_lifecycles().is_empty())){return Err(SaveError::CorruptChunk);}
    #[cfg(all(feature="qa-goat-cooldown-profile",feature="qa-parrot-archive"))]
    if std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.goat_cooldowns.is_empty()){
        let bodies=std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.parrot_records().is_empty());
        #[cfg(feature="qa-parrot-shoulder-profile")] let bodies=bodies||game.player.as_ref().is_some_and(|p|p.parrot_shoulders.slots.iter().any(Option::is_some));
        if bodies{return Err(SaveError::CorruptChunk);}
    }
    #[cfg(feature="qa-parrot-shoulder-profile")] let shoulder_outer=save_version_of(data)==Some(parrot_shoulder_profile::VERSION);
    #[cfg(not(feature="qa-parrot-shoulder-profile"))] let shoulder_outer=false;
    #[cfg(feature="qa-parrot-shoulder-profile")]
    if !shoulder_outer&&game.player.as_ref().is_some_and(|p|p.parrot_shoulders.slots.iter().any(Option::is_some)){return Err(SaveError::CorruptChunk);}
    #[cfg(feature="qa-parrot-archive")] let parrot_outer=shoulder_outer||save_version_of(data)==Some(parrot_profile::VERSION);
    #[cfg(not(feature="qa-parrot-archive"))] let parrot_outer=false;
    #[cfg(feature="qa-parrot-archive")]
    if !parrot_outer&&(!game.world.parrot_records().is_empty()||game.others.iter().any(|d|!d.world.parrot_records().is_empty())){
        #[cfg(feature="qa-parrot-egg-native")] let egg_birds={
            #[cfg(feature="qa-mycelium-native")] let owned_myc_parrot=mycelium_profile::owns_inner(data,parrot_profile::VERSION);
            #[cfg(not(feature="qa-mycelium-native"))] let owned_myc_parrot=false;
            (egg_outer||owned_myc_parrot||composite_parrot_outer(data))&&spawn_egg_profile::parrot_claims_valid(&game)
        };
        #[cfg(not(feature="qa-parrot-egg-native"))] let egg_birds=false;
        if !egg_birds{return Err(SaveError::CorruptChunk);}
    }

    #[cfg(feature="qa-goat-ram-memory-profile")]
    if std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.goat_ram_memories.is_empty())
        &&std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.goat_cooldowns.is_empty()){return Err(SaveError::CorruptChunk);}
    #[cfg(all(feature="qa-goat-ram-memory-profile",feature="qa-parrot-archive"))]
    if std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.goat_ram_memories.is_empty()){
        let birds=std::iter::once(&game.world).chain(game.others.iter().map(|d|&d.world)).any(|w|!w.parrot_records().is_empty());
        #[cfg(feature="qa-parrot-shoulder-profile")] let birds=birds||game.player.as_ref().is_some_and(|p|p.parrot_shoulders.slots.iter().any(Option::is_some));
        if birds{return Err(SaveError::CorruptChunk);}
    }
    #[cfg(feature="qa-contact-hostile-archive")]
    let contact_outer=save_version_of(data)==Some(contact_hostile_profile::VERSION);
    #[cfg(not(feature="qa-contact-hostile-archive"))]
    let contact_outer=false;
    #[cfg(feature="qa-contact-hostile-archive")]
    if game.village_mobs.iter().chain(game.others.iter().flat_map(|d|&d.village_mobs))
        .any(Mob::contact_hostile_archive_marked)&&!contact_outer&&!parrot_outer{return Err(SaveError::CorruptChunk);}

    #[cfg(feature="qa-pearl-end-transit-native")]
    let transit_outer=save_version_of(data)==Some(pearl_transit_profile::VERSION);
    #[cfg(not(feature="qa-pearl-end-transit-native"))]
    let transit_outer=false;
    #[cfg(feature="qa-pearl-ordinary-archive")]
    if !contact_outer&&!transit_outer&&!parrot_outer&&save_version_of(data)!=Some(pearl_ordinary_profile::VERSION)
        &&(game.world.native_pearl_archive().is_some()||game.others.iter().any(|d|d.world.native_pearl_archive().is_some())){
        return Err(SaveError::CorruptChunk);
    }
    #[cfg(all(feature="qa-endermite-ordinary",feature="qa-pearl-ordinary-archive"))]
    let endermite_outer=matches!(save_version_of(data),Some(endermite_ordinary_profile::VERSION|pearl_ordinary_profile::VERSION));
    #[cfg(all(feature="qa-endermite-ordinary",not(feature="qa-pearl-ordinary-archive")))]
    let endermite_outer=save_version_of(data)==Some(endermite_ordinary_profile::VERSION);
    #[cfg(feature="qa-endermite-ordinary")]
    if !contact_outer&&!endermite_outer&&!transit_outer&&!parrot_outer
        &&(!game.world.ordinary_endermite_records().is_empty()||game.others.iter().any(|d|!d.world.ordinary_endermite_records().is_empty())){
        return Err(SaveError::CorruptChunk); // an EMD1 body cannot be hidden inside older native wrappers
    }

    #[cfg(feature="qa-creeper-archive-native")]
    if game.village_mobs.iter().chain(game.others.iter().flat_map(|d|&d.village_mobs)).any(crate::creeper_native_archive::confirmed){
        let v=save_version_of(data);
        let mut outer=v==Some(creeper_native_profile::VERSION);
        #[cfg(feature="qa-creeper-ignite-archive")] {outer|=v==Some(creeper_ignite_profile::VERSION);}
        #[cfg(feature="qa-horse-life-native")] {outer|=v==Some(horse_life_profile::VERSION);}
        #[cfg(feature="qa-endermite-ordinary")] {outer|=v==Some(endermite_ordinary_profile::VERSION);}
        #[cfg(feature="qa-pearl-ordinary-archive")] {outer|=v==Some(pearl_ordinary_profile::VERSION);}
        #[cfg(feature="qa-pearl-end-transit-native")] {outer|=v==Some(pearl_transit_profile::VERSION);}
        if !outer&&!contact_outer&&!parrot_outer{return Err(SaveError::CorruptChunk);}
    }
    #[cfg(feature="qa-creeper-ignite-archive")]
    if game.village_mobs.iter().chain(game.others.iter().flat_map(|d|&d.village_mobs))
        .any(|m|m.native_creeper_fuse_state().is_some_and(|s|s.ignited)){
        let v=save_version_of(data);let mut outer=v==Some(creeper_ignite_profile::VERSION);
        #[cfg(feature="qa-horse-life-native")] {outer|=v==Some(horse_life_profile::VERSION);}
        #[cfg(feature="qa-endermite-ordinary")] {outer|=v==Some(endermite_ordinary_profile::VERSION);}
        #[cfg(feature="qa-pearl-ordinary-archive")] {outer|=v==Some(pearl_ordinary_profile::VERSION);}
        #[cfg(feature="qa-pearl-end-transit-native")] {outer|=v==Some(pearl_transit_profile::VERSION);}
        if !outer&&!contact_outer&&!parrot_outer{return Err(SaveError::CorruptChunk);}
    }
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if !common_hopper_profile::decoding_inner()&&!common_hopper_profile::oriented_claims_valid(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
fn game_from_bytes_dispatch(data:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-creeper-egg-direct")] if save_version_of(data)==Some(creeper_egg_profile::VERSION){return creeper_egg_profile::open(data);}
    #[cfg(feature="qa-skeleton-egg-app")] if save_version_of(data)==Some(equine_egg_profile::VERSION){return equine_egg_profile::open(data);}
    #[cfg(feature="qa-skeleton-egg-app")] if save_version_of(data)==Some(equine_egg_profile::ORIGIN_VERSION){return equine_egg_profile::open_origin(data);}
    #[cfg(feature="qa-mycelium-native")] if save_version_of(data)==Some(mycelium_profile::VERSION){return mycelium_profile::open(data);}
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if save_version_of(data)==Some(egg_spawner_profile::VERSION){return egg_spawner_profile::open(data);}
    #[cfg(feature="qa-spawn-egg-profile")] if save_version_of(data)==Some(spawn_egg_profile::VERSION){return spawn_egg_profile::open(data);}
    #[cfg(feature="qa-goat-ram-memory-profile")] if save_version_of(data)==Some(goat_ram_memory_profile::VERSION){return goat_ram_memory_profile::open(data);}
    #[cfg(feature="qa-ocelot-breed-profile")] if save_version_of(data)==Some(ocelot_breed_profile::VERSION){return ocelot_breed_profile::open(data);}
    #[cfg(feature="qa-ocelot-profile")] if save_version_of(data)==Some(ocelot_profile::VERSION){return ocelot_profile::open(data);}
    #[cfg(feature="qa-goat-cooldown-profile")] if save_version_of(data)==Some(goat_cooldown_profile::VERSION){return goat_cooldown_profile::open(data);}
    #[cfg(feature="qa-parrot-shoulder-profile")] if save_version_of(data)==Some(parrot_shoulder_profile::VERSION){return parrot_shoulder_profile::open(data);}
    #[cfg(feature="qa-parrot-archive")] if save_version_of(data)==Some(parrot_profile::VERSION){return parrot_profile::open(data);}
    #[cfg(feature="qa-armadillo-scute-archive")] if save_version_of(data)==Some(armadillo_scute_profile::VERSION){return armadillo_scute_profile::open(data);}
    #[cfg(feature="qa-contact-hostile-archive")] if save_version_of(data)==Some(contact_hostile_profile::VERSION){return contact_hostile_profile::open(data);}
    #[cfg(feature="qa-slime-origin-native")] if save_version_of(data)==Some(slime_origin_profile::VERSION){return slime_origin_profile::open(data);}
    #[cfg(feature="qa-slime-occupation-native")]
    if save_version_of(data)==Some(occupation_profile::VERSION){return occupation_profile::open(data);}
    #[cfg(feature="qa-pearl-end-transit-native")] if save_version_of(data)==Some(pearl_transit_profile::VERSION){return pearl_transit_profile::open(data);}
    #[cfg(feature="qa-pearl-ordinary-archive")]
    if save_version_of(data)==Some(pearl_ordinary_profile::VERSION){return pearl_ordinary_profile::open(data);}
    #[cfg(feature="qa-endermite-ordinary")]
    if save_version_of(data)==Some(endermite_ordinary_profile::VERSION){return endermite_ordinary_profile::open(data);}
    #[cfg(feature="qa-native-world-clock")]
    if save_version_of(data)==Some(native_clock_profile::VERSION){return native_clock_profile::open(data);}
    #[cfg(feature="qa-hut-cat-native")]
    if save_version_of(data)==Some(hut_cat_profile::VERSION){return hut_cat_profile::open(data);}
    #[cfg(feature="qa-common-hopper-native")]
    if save_version_of(data)==Some(common_hopper_profile::VERSION){return common_hopper_profile::open(data);}
    #[cfg(feature="qa-composter-common-native")]
    if save_version_of(data)==Some(composter_common_profile::VERSION){return composter_common_profile::open(data);}
    #[cfg(feature="qa-horse-life-native")] if save_version_of(data)==Some(horse_life_profile::VERSION){return horse_life_profile::open(data);}
    #[cfg(feature="qa-equine-cargo-profile")] if save_version_of(data)==Some(equine_cargo_profile::VERSION){return equine_cargo_profile::open(data);}
    #[cfg(feature="qa-skeleton-trap-profile")] if save_version_of(data)==Some(skeleton_trap_profile::VERSION){return skeleton_trap_profile::open(data);}
    #[cfg(feature="qa-skeleton-trap-gear-profile")] if save_version_of(data)==Some(skeleton_gear_profile::VERSION){return skeleton_gear_profile::open(data);}
    #[cfg(feature="qa-skeleton-trap-arrow-profile")] if save_version_of(data)==Some(skeleton_arrow_profile::VERSION){return skeleton_arrow_profile::open(data);}
    #[cfg(feature="qa-skeleton-trap-items")] if save_version_of(data)==Some(skeleton_item_profile::VERSION){return skeleton_item_profile::open(data);}
    #[cfg(feature="qa-skeleton-trap-player-bow")] if save_version_of(data)==Some(player_gear_arrow_profile::VERSION){return player_gear_arrow_profile::open(data);}
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if save_version_of(data)==Some(embedded_arrow_profile::VERSION){return embedded_arrow_profile::open(data);}
    #[cfg(feature="qa-creeper-ignite-archive")] if save_version_of(data)==Some(creeper_ignite_profile::VERSION){return creeper_ignite_profile::open(data);}
    #[cfg(feature="qa-creeper-archive-native")] if save_version_of(data)==Some(creeper_native_profile::VERSION){return creeper_native_profile::open(data);}
    if save_version_of(data)==Some(brasa::VERSION){return brasa::open(data);}
    // Aldeia zumbi QA (ALZ1) e o envelope mais externo (porte
    // PR #159); ler() desembrulha e recorre em game_from_bytes,
    // entao TRI1/MSR1/CTS1/CAM1 internos seguem a cadeia G35.
    #[cfg(feature="qa-aldeia")]
    if save_version_of(data)==Some(aldeia::VERSAO){return aldeia::ler(data);}
    // Tridente QA (TRI1) e o envelope mais externo; sem a
    // feature a versao cai na cadeia comum e e recusada.
    #[cfg(feature="qa-tridente")]
    if save_version_of(data)==Some(tridente::VERSAO){return tridente::ler(data).and_then(reject_private_station_item_references);}
    let game=game_from_bytes_sem_tridente(data)?;
    // Claim de tridente sem o envelope TRI1: recusado, nao perde
    // o item em silencio.
    #[cfg(feature="qa-tridente")]
    if tridente::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
fn game_from_bytes_sem_tridente(data:&[u8])->Result<SaveGame,SaveError>{
    // MSR1 is written OUTSIDE CTS1/CAM1 and all the native claim
    // envelopes. Unwrap it here so inner certificates are verified once
    // by masmorra::ler, not reinterpreted as bare claims afterwards.
    #[cfg(feature="qa-masmorra")]
    if save_version_of(data)==Some(masmorra::VERSAO){return masmorra::ler(data).and_then(reject_private_station_item_references);}
    // Espelho da escrita: cidade ancestral QA (CTS1) -> camaras
    // QA (CAM1) -> v125 cerco -> v124 fauna infernal -> v123 panda ->
    // v122 urso -> v121 raposa -> v120 abelha ->
    // v118 golfinho -> v116 tartaruga -> v115 vela/corda ->
    // v114 enfeite -> resto (v113 nativa). Sem
    // qa-cidade-ancestral o CTS1 cai na cadeia comum e e
    // recusado como versao nao suportada.
    #[cfg(feature="qa-cidade-ancestral")]
    if save_version_of(data)==Some(cidade::VERSAO) {return cidade::ler(data).and_then(reject_private_station_item_references);}
    let game=game_from_bytes_sem_cidade(data)?;
    #[cfg(feature="qa-cidade-ancestral")]
    if cidade::has_claims(&game) {return Err(SaveError::CorruptChunk);}
    reject_private_station_item_references(game)
}
pub(crate) fn private_station_no_extra_claims(w:&World)->bool{
    no_reserved_extra_claims(w,3700,3700..=3703)
        && no_reserved_extra_claims(w,4100,1..=0)
        && no_reserved_extra_claims(w,4101,1..=0)
}
fn no_reserved_extra_claims(w:&World,item:u16,block_range:std::ops::RangeInclusive<u16>)->bool{
    use crate::farm_save::FarmExtra;
    let reserved_item=|s:Option<ItemStack>|s.is_some_and(|s|s.item.0==item);
    let reserved_block=|b:BlockId|block_range.contains(&b.0);
    !w.farm_records().iter().any(|r|match r.extra{
        Some(FarmExtra::Allay{given,carry})=>reserved_item(given)||reserved_item(carry),
        Some(FarmExtra::Fox{held,..})=>reserved_item(held),_=>false})
    &&!w.armor_stands().iter().any(|a|a.armor.iter().copied().any(reserved_item))
    &&!w.villager_farm.as_ref().is_some_and(|f|f.inventories.values().any(|i|i.slots.iter().copied().any(reserved_item)))
    &&!w.falling_records().iter().any(|r|match *r{crate::falling_blocks::FallRecord::Flying{piece,..}=>reserved_block(piece.block),crate::falling_blocks::FallRecord::Pending{pos,..}=>reserved_block(w.get_block(pos))})
}
fn reject_private_station_item_references(game:SaveGame)->Result<SaveGame,SaveError>{
    if !private_station_no_extra_claims(&game.world)||[3700,4100,4101].into_iter().any(|id|tech_references_item(&game.tech,ItemId(id)))||game.others.iter().any(|d|!private_station_no_extra_claims(&d.world)||[3700,4100,4101].into_iter().any(|id|tech_references_item(&d.tech,ItemId(id)))){return Err(SaveError::CorruptChunk);}
    let shelf=ItemId(3800);
    if !no_reserved_extra_claims(&game.world,3800,3800..=4055)||tech_references_item(&game.tech,shelf)
        ||game.others.iter().any(|d|!no_reserved_extra_claims(&d.world,3800,3800..=4055)||tech_references_item(&d.tech,shelf)){
        return Err(SaveError::CorruptChunk);
    }
    Ok(game)
}
fn game_from_bytes_sem_cidade(data:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-camaras")]
    if save_version_of(data) == Some(camaras::VERSION) { return camaras::open(data); }
    let game=game_from_bytes_sem_camaras(data)?;
    #[cfg(feature="qa-camaras")]
    if camaras::has_claims(&game) { return Err(SaveError::CorruptChunk); }
    Ok(game)
}
fn game_from_bytes_sem_camaras(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(condutor_profile::VERSION){
        return condutor_profile::open(data);
    }
    let game=game_from_bytes_sem_condutor(data)?;
    // Claim do condutor sem o envelope v126: recusado, nao perde
    // bloco/item/efeito em silencio.
    if condutor_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim do condutor: o envelope v126
/// ja certificou por fora. Dentro dela, o cerco (v125).
fn game_from_bytes_sem_condutor(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(cerco_profile::VERSION){
        return cerco_profile::open(data);
    }
    let game=game_from_bytes_sem_cerco(data)?;
    // Claim do cerco sem o envelope v125: recusado, nao perde
    // sino em silencio.
    if cerco_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim do cerco: o envelope v125
/// ja certificou por fora. Dentro dela, a fauna (v124).
fn game_from_bytes_sem_cerco(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(fauna_infernal_profile::VERSION){
        return fauna_infernal_profile::open(data);
    }
    let game=game_from_bytes_sem_fauna(data)?;
    // Claim da fauna infernal sem o envelope v124: recusado,
    // nao perde hoglin/strider/item novo em silencio.
    if fauna_infernal_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim da fauna infernal: o
/// envelope v124 ja certificou por fora. Dentro dela, o panda
/// (v123) por fora do urso.
fn game_from_bytes_sem_fauna(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(panda_profile::VERSION){
        return panda_profile::open(data);
    }
    let game=game_from_bytes_sem_panda(data)?;
    // Claim de panda sem o envelope v123: recusado, nao perde
    // panda em silencio.
    if panda_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim do panda: o envelope v123 ja
/// certificou por fora.
fn game_from_bytes_sem_panda(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(urso_profile::VERSION){
        return urso_profile::open(data);
    }
    let game=game_from_bytes_sem_urso(data)?;
    // Claim de urso sem o envelope v122: recusado, nao perde
    // urso em silencio.
    if urso_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim do urso: o envelope v122 ja
/// certificou por fora.
fn game_from_bytes_sem_urso(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(raposa_profile::VERSION){
        return raposa_profile::open(data);
    }
    let game=game_from_bytes_sem_raposa(data)?;
    // Claim de raposa sem o envelope v121: recusado, não perde
    // raposa em silêncio.
    if raposa_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim da raposa: o envelope v121 já
/// certificou por fora.
fn game_from_bytes_sem_raposa(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(abelha_profile::VERSION){
        return abelha_profile::open(data);
    }
    let game=game_from_bytes_sem_abelha(data)?;
    // Claim de betula sem o envelope v120: recusado, não perde
    // bloco/item novo em silêncio.
    if abelha_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim da abelha: o envelope v120 já
/// certificou por fora.
fn game_from_bytes_sem_abelha(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(cobre_profile::VERSION){
        return cobre_profile::open(data);
    }
    let game=game_from_bytes_sem_cobre(data)?;
    if cobre_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim do cobre: o envelope v119 já
/// certificou por fora.
fn game_from_bytes_sem_cobre(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(golfinho_profile::VERSION){
        return golfinho_profile::open(data);
    }
    let game=game_from_bytes_sem_golfinho(data)?;
    // Claim de golfinho sem o envelope v118: recusado, não perde
    // golfinho/efeito novo em silêncio.
    if golfinho_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia sem a checagem de claim do golfinho: o envelope v118
/// já certificou por fora.
fn game_from_bytes_sem_golfinho(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(tartaruga_profile::VERSION){
        return tartaruga_profile::open(data);
    }
    let game=game_from_bytes_chain(data)?;
    // Claim de tartaruga sem o envelope v116: recusado, não perde
    // tartaruga/item/bloco novo em silêncio.
    if tartaruga_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
/// Cadeia interna (v115 -> v114 -> resto), sem a checagem de claim
/// da tartaruga: o envelope v116 já certificou por fora, e a vela
/// recursa aqui p/ não disparar a checagem no meio da abertura.
fn game_from_bytes_chain(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(SAVE_VERSION_VELA_CORDA){return vela_corda_profile::open(data);}
    let game=if save_version_of(data)==Some(trim_profile::VERSION){
        trim_profile::open(data)?
    }else{
        let g=game_from_bytes_without_trim(data)?;
        if trim_profile::has_claims(&g){return Err(SaveError::CorruptChunk);}
        g
    };
    if vela_corda_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    if !crate::tipped_arrow::valid_loaded_flight(&game)||!crate::lingering::valid_loaded_flight(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
fn game_from_bytes_without_trim(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(redstone_block_profile::VERSION){
        if !crate::block::qa_redstone_block_enabled(){return Err(SaveError::UnsupportedVersion(redstone_block_profile::VERSION));}
        redstone_block_profile::open(data)
    }else{
        let g=game_from_bytes_outer(data)?;
        if redstone_block_profile::has_claims(&g){return Err(SaveError::CorruptChunk);}
        Ok(g)
    }
}
fn game_from_bytes_outer(data:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="experimental-beacon-parity")]
    if save_version_of(data)==Some(SAVE_VERSION_BEACON_SELECTION){return read_beacon_effects(data);}
    #[cfg(feature="experimental-hidden-effects")]
    if save_version_of(data)==Some(SAVE_VERSION_HIDDEN_EFFECTS){return read_beacon_effects(data);}
    if save_version_of(data)==Some(SAVE_VERSION_TROPICAL_FISH){return tropical_profile::open(data);}
    let g=game_from_bytes_without_tropical(data)?;
    if tropical_profile::has_claims(&g){return Err(SaveError::CorruptChunk);}
    Ok(g)
}
fn game_from_bytes_without_tropical(data:&[u8])->Result<SaveGame,SaveError>{
    if save_version_of(data)==Some(SAVE_VERSION_PUFFERFISH){return puffer_profile::open(data);}
    let game=game_from_bytes_without_puffer(data)?;
    if puffer_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
fn game_from_bytes_without_puffer(data:&[u8])->Result<SaveGame,SaveError>{
    let version=save_version_of(data);
    if version==Some(SAVE_VERSION_FISH_SPECIES){return fish_species_profile::open(data);}
    let game=if version==Some(SAVE_VERSION_FISH_BUCKET){fish_bucket_profile::open(data)?}
        else{let g=game_from_bytes_body(data)?;if fish_bucket_profile::has_claims(&g){return Err(SaveError::CorruptChunk);}g};
    if fish_species_profile::has_claims(&game){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
// Cada envelope abaixo recursa em game_from_bytes_body. Os ramos ficam
// em helpers #[inline(never)] para o frame de body nao somar, em debug,
// os temporarios de todos os envelopes a cada nivel de recursao: o
// frame unico era de ~360 KiB e saves com varios envelopes (ex.:
// lingering v108 sobre tipped v106 sobre flecha v98) estouravam a
// pilha de 2 MiB da thread de teste. Comportamento e erros identicos.
#[inline(never)]
fn open_typed_envelope(data:&[u8],supported:fn(u32)->bool,missing:fn()->SaveError,
    split:fn(&[u8])->Result<(Vec<u8>,&[u8]),SaveError>,
    restore:fn(&mut SaveGame,&[u8])->Result<(),SaveError>)->Result<SaveGame,SaveError>{
    let (base,payload)=split(data)?;
    let version=save_version_of(&base).ok_or_else(missing)?;
    if !supported(version){return Err(SaveError::CorruptChunk);}
    let mut game=game_from_bytes_body(&base)?;restore(&mut game,payload)?;Ok(game)
}
#[inline(never)]
fn open_villager_breed_envelope(data:&[u8])->Result<SaveGame,SaveError>{
    let (base,payload)=split_villager_breed(data)?;
    let mut loaded=read_villager_inventory_envelope(&base,true)?;
    apply_villager_breed(&mut loaded,payload)?;
    loaded.versao=SAVE_VERSION_VILLAGER_BREED;Ok(loaded)
}
#[inline(never)]
fn open_arrow_pickup_envelope(data:&[u8])->Result<SaveGame,SaveError>{
    let (base,payload)=arrow_pickup_profile::split_game(data)?;
    let mut loaded=game_from_bytes_body(&base)?;
    arrow_pickup_profile::restore_game(&mut loaded,payload)?;
    Ok(loaded)
}
#[inline(never)]
fn open_projectile_envelope(data:&[u8])->Result<SaveGame,SaveError>{
    let (base,payload)=crate::projectile_archive::split_game(data)?;
    let inner=save_version_of(&base).ok_or(SaveError::BadMagic)?;
    if inner==crate::projectile_archive::VERSION||!supported_save_version(inner){return Err(SaveError::CorruptChunk);}
    let mut loaded=game_from_bytes_body(&base)?;
    crate::projectile_archive::restore_game(&mut loaded,payload)?;
    Ok(loaded)
}
#[cfg(feature="experimental-jukebox")]
#[inline(never)]
fn read_jukebox_or_inner(data:&[u8])->Result<SaveGame,SaveError>{
    let machine=if save_version_of(data)==Some(SAVE_VERSION_DISPENSER)
        &&data.len()>=24&&data.get(data.len()-12..data.len()-8)==Some(&crate::jukebox_archive::VERSION.to_le_bytes()) {
        Some(split_machine_outer(data)?)
    }else{None};
    let jukebox_bytes=match &machine{
        Some((base,_)) if save_version_of(base)==Some(crate::jukebox_archive::VERSION)=>Some(base.as_slice()),
        _ if save_version_of(data)==Some(crate::jukebox_archive::VERSION)=>Some(data),
        _=>None,
    };
    if let Some(jukebox_bytes)=jukebox_bytes{
        let split=crate::jukebox_archive::split_game(jukebox_bytes).map_err(|_|SaveError::CorruptChunk)?;
        // Restore machine slots before checking inner item-carrier
        // requirements (observer, painting, and finally the discs).
        let mut loaded=if let Some((_,payload))=&machine{
            let machine_without_jukebox=wrap_machine_payload(split.base.as_ref().to_vec(),payload)?;
            game_from_bytes_inner(&machine_without_jukebox)?
        }else{game_from_bytes_inner(split.base.as_ref())?};
        let records=crate::jukebox_archive::decode(split.base.as_ref(),split.archive,|a|{
            std::iter::once(&loaded.world).chain(loaded.others.iter().map(|d|&d.world)).any(|w|
                w.dimension==a.dimension&&w.is_resident(a.pos)&&w.get_block(a.pos)==crate::jukebox::JUKEBOX_BLOCK)
        }).map_err(|_|SaveError::CorruptChunk)?;
        for (a,record) in records.occupied{
            let w=if a.dimension==loaded.world.dimension{&mut loaded.world}else{
                &mut loaded.others.iter_mut().find(|d|d.dimension==a.dimension).ok_or(SaveError::CorruptChunk)?.world
            };
            if w.jukeboxes.occupied.insert(a,record).is_some(){return Err(SaveError::CorruptChunk);}
        }
        if !jukebox_loaded_content(&loaded){return Err(SaveError::CorruptChunk);}
        loaded.versao=if machine.is_some(){SAVE_VERSION_DISPENSER}else{crate::jukebox_archive::VERSION};
        return Ok(loaded);
    }
    let loaded=game_from_bytes_inner(data)?;
    if jukebox_loaded_content(&loaded){return Err(SaveError::CorruptChunk);}
    return Ok(loaded);
}
fn game_from_bytes_body(data:&[u8])->Result<SaveGame,SaveError>{
    match save_version_of(data){
        Some(v) if v==crate::lingering::VERSION=>open_typed_envelope(data,
            supported_pre_lingering_version,||SaveError::CorruptChunk,
            crate::lingering::split,crate::lingering::restore_save),
        Some(v) if v==crate::tipped_arrow::VERSION=>open_typed_envelope(data,
            supported_pre_arrow_metadata_version,||SaveError::CorruptChunk,
            crate::tipped_arrow::split,crate::tipped_arrow::restore_save),
        Some(v) if v==crate::cave_spider::VERSION=>open_typed_envelope(data,
            supported_pre_cave_spider_version,||SaveError::CorruptChunk,
            crate::cave_spider::split,crate::cave_spider::restore_save),
        Some(v) if v==crate::husk::VERSION=>open_typed_envelope(data,
            supported_pre_husk_version,||SaveError::CorruptChunk,
            crate::husk::split,crate::husk::restore_save),
        Some(v) if v==crate::slime::VERSION=>open_typed_envelope(data,
            supported_pre_slime_version,||SaveError::BadMagic,
            crate::slime::split,crate::slime::restore_save),
        Some(v) if v==crate::witch::VERSION=>open_typed_envelope(data,
            supported_pre_witch_version,||SaveError::BadMagic,
            crate::witch::split,crate::witch::restore_save),
        Some(SAVE_VERSION_VILLAGER_BREED)=>open_villager_breed_envelope(data),
        Some(SAVE_VERSION_VILLAGER_INVENTORY)=>read_villager_inventory_envelope(data,false),
        Some(v) if v==arrow_pickup_profile::VERSION=>open_arrow_pickup_envelope(data),
        Some(v) if v==crate::projectile_archive::VERSION=>open_projectile_envelope(data),
        _=>{
            #[cfg(feature="experimental-jukebox")]
            {read_jukebox_or_inner(data)}
            #[cfg(not(feature="experimental-jukebox"))]
            {game_from_bytes_inner(data)}
        }
    }
}
#[cfg(feature="experimental-beacon-parity")]
fn read_beacon_effects(data:&[u8])->Result<SaveGame,SaveError>{
    if data.len()<12{return Err(SaveError::Truncated);}
    let (body,crc_bytes)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(crc_bytes.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    if body.get(..4)!=Some(MAGIC){return Err(SaveError::BadMagic);}
    let actual_version=u32::from_le_bytes(body[4..8].try_into().unwrap());
    #[cfg(feature="experimental-hidden-effects")]
    if actual_version==SAVE_VERSION_HIDDEN_EFFECTS{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=HIDDEN_EFFECTS_FOOTER{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
        if !(29..=MAX_HIDDEN_EFFECTS_BYTES).contains(&size){return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||!(supported_outer_save_version(inner)||inner==SAVE_VERSION_BEACON_SELECTION){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(size).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        let payload=&body[start..footer];if !payload.starts_with(HIDDEN_EFFECTS_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
        let mut game=game_from_bytes_outer(&base)?;
        let player=game.player.as_mut().ok_or(SaveError::CorruptChunk)?;
        if player.survival.hidden_effects.is_some(){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};let count=r.u32()? as usize;
        if !(1..=6).contains(&count){return Err(SaveError::CorruptChunk);}
        let mut hidden=crate::hidden_effects::HiddenEffects::default();
        for _ in 0..count{
            let kind=EffectKind::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
            let phase=f64::from_bits(r.u64()?);let n=r.u16()? as usize;
            if !(2..=256).contains(&n){return Err(SaveError::CorruptChunk);}
            let mut layers=Vec::with_capacity(n);
            for _ in 0..n{layers.push(crate::beacon_overlap::Layer{amplifier:r.u8()?,ticks:r.u32()?});}
            hidden.tracks.push(crate::hidden_effects::Track{kind,phase,layers});
        }
        if r.at!=size||!hidden.valid_for(&player.survival.effects){return Err(SaveError::CorruptChunk);}
        player.survival.hidden_effects=Some(Box::new(hidden));game.versao=SAVE_VERSION_HIDDEN_EFFECTS;return Ok(game);
    }
    #[cfg(feature="experimental-beacon-parity")]
    if actual_version==SAVE_VERSION_BEACON_SELECTION{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=BEACON_SELECTION_FOOTER{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
        if !(23..=8+15*MAX_BEACON_SELECTIONS).contains(&size){return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||!supported_outer_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(size).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        let payload=&body[start..footer];
        if !payload.starts_with(BEACON_SELECTION_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
        let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
        let mut game=game_from_bytes_outer(&base)?;
        let mut r=Reader{data:payload,at:4};
        let count=r.u32()? as usize;
        if count==0||count>MAX_BEACON_SELECTIONS||size!=8+15*count{return Err(SaveError::CorruptChunk);}
        let mut previous=None;
        for _ in 0..count{
            let dim=r.u8()?;let pos=IVec3::new(r.i32()?,r.i32()?,r.i32()?);
            let key=(dim,pos.x,pos.y,pos.z);
            if previous.is_some_and(|prev|prev>=key)||!(0..crate::chunk::WORLD_HEIGHT).contains(&pos.y){return Err(SaveError::CorruptChunk);}
            previous=Some(key);
            let primary=EffectKind::from_id(r.u8()?).filter(|e|crate::beacon::primary_min_level(*e).is_some()).ok_or(SaveError::CorruptChunk)?;
            let secondary=match r.u8()?{0=>crate::beacon::BeaconSecondary::None,1=>crate::beacon::BeaconSecondary::Regeneration,2=>crate::beacon::BeaconSecondary::Upgrade,_=>return Err(SaveError::CorruptChunk)};
            let (world,map)=if dim==game.dimension.id(){(&game.world,&mut game.beacons)}
                else{let state=game.others.iter_mut().find(|d|d.dimension.id()==dim).ok_or(SaveError::CorruptChunk)?;(&state.world,&mut state.beacons)};
            if world.is_resident(pos)&&world.get_block(pos)!=crate::block::BEACON{return Err(SaveError::CorruptChunk);}
            let state=map.get_mut(&pos).ok_or(SaveError::CorruptChunk)?;
            if state.effect!=Some(primary)||state.secondary_regen!=(secondary==crate::beacon::BeaconSecondary::Regeneration)||state.explicit_secondary.is_some(){return Err(SaveError::CorruptChunk);}
            state.explicit_secondary=Some(secondary);
        }
        game.versao=SAVE_VERSION_BEACON_SELECTION;return Ok(game);
    }
    Err(SaveError::UnsupportedVersion(actual_version))
}
fn game_from_bytes_inner(data: &[u8]) -> Result<SaveGame, SaveError> {
    #[cfg(feature="qa-recovery-compass-runtime")]
    let recovery_read=crate::recovery_qa::ReadGuard::begin();
    if data.len() < 4 + 4 {
        return Err(SaveError::Truncated);
    }
    let (body, crc_bytes) = data.split_at(data.len() - 4);
    let expected = u32::from_le_bytes(crc_bytes.try_into().unwrap());
    if crc32(body) != expected {
        return Err(SaveError::ChecksumMismatch);
    }

    if body.get(..4)!=Some(MAGIC) { return Err(SaveError::BadMagic); }
    let actual_version=u32::from_le_bytes(body.get(4..8).ok_or(SaveError::Truncated)?.try_into().unwrap());
    if !supported_save_version(actual_version) {
        return Err(SaveError::UnsupportedVersion(actual_version));
    }
    let outermost_version=actual_version;
    // Mobs restantes (V113) envolve o V112.
    let (body,actual_version)=if actual_version==SAVE_VERSION_RESTANTES{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=RESTANTES_FOOTER{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if inner==SAVE_VERSION_RESTANTES
            ||!(native_save_version(inner)||inner==SAVE_VERSION_DISPENSER){
            return Err(SaveError::CorruptChunk);
        }
        (&body[..f],inner)
    }else{(body,actual_version)};
    // Mobs novos (V112) envolve o dispenser e os wrappers nativos.
    let (body,actual_version)=if actual_version==SAVE_VERSION_NEW_MOBS{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=NEW_MOBS_FOOTER{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if inner==SAVE_VERSION_NEW_MOBS
            ||!(native_save_version(inner)||inner==SAVE_VERSION_DISPENSER){
            return Err(SaveError::CorruptChunk);
        }
        (&body[..f],inner)
    }else{(body,actual_version)};
    let (body,actual_version,dispenser_payload)=if actual_version==SAVE_VERSION_DISPENSER{
        let f=body.len().checked_sub(12).filter(|&n|n>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=b"DPT1"{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if inner<SAVE_VERSION||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(size).filter(|&n|n>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,actual_version,None)};
    // V93 is native and sits just outside BAR1; JBX, machine, flight and
    // villager wrappers remain external. No instrument is stored.
    let note_version=actual_version==SAVE_VERSION_NOTE_BLOCK;
    let (body,version_before_note)=if note_version{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=b"NTE1"{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if inner==SAVE_VERSION_NOTE_BLOCK||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..f],inner)
    }else{(body,actual_version)};
    let actual_version=version_before_note;
    let barrel_version=actual_version==SAVE_VERSION_BARREL;
    let (body,version_before_barrel)=if barrel_version{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=b"BAR1"{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..f],inner)
    }else{(body,actual_version)};
    let actual_version=version_before_barrel;
    let (body,inner_armor,armor_payload)=if actual_version==SAVE_VERSION_WOLF_ARMOR{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=b"WFA1"{return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        if !(22..=1+3*(3+42*crate::wolf::CAP)).contains(&len){return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if inner<SAVE_VERSION||matches!(inner,SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,actual_version,None)};
    let actual_version=inner_armor;
    let armadillo_ages_version=actual_version==SAVE_VERSION_ARMADILLO_AGES;
    let armadillos_version=actual_version==SAVE_VERSION_ARMADILLOS||armadillo_ages_version;
    let (body,inner_armadillo,armadillo_payload)=if armadillos_version{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=(if armadillo_ages_version{b"ARD2"}else{b"ARD1"}){return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        if len<52||len>1+3*(11+(if armadillo_ages_version{44}else{40})*crate::armadillo::CAP){return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if inner<SAVE_VERSION||matches!(inner,SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,actual_version,None)};
    let actual_version=inner_armadillo;
    let variants_version=actual_version==SAVE_VERSION_WOLF_VARIANTS;
    let collars_version=actual_version==SAVE_VERSION_WOLF_COLLARS;
    let wolves_version=actual_version==SAVE_VERSION_WOLVES||collars_version||variants_version;
    let (body,inner_wolf,wolf_payload)=if wolves_version{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=(if variants_version{b"WLF3"}else if collars_version{b"WLF2"}else{b"WLF1"}){return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        if len<53||len>1+3*(11+(if variants_version{42}else{41})*crate::wolf::CAP){return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if inner<SAVE_VERSION||inner>=SAVE_VERSION_WOLVES||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,actual_version,None)};
    let pig_version=inner_wolf==SAVE_VERSION_PIG_SADDLE;
    let (body,pig_inner,pig_payload)=if pig_version{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=b"PGS1"{return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap()) as usize;
        if len<12||len>1+3*(3+8*crate::farm_save::CAP){return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if inner<SAVE_VERSION||matches!(inner,SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,inner_wolf,None)};
    let mooshroom_version=pig_inner==SAVE_VERSION_MOOSHROOM;
    let (body,actual_version)=if mooshroom_version{
        let footer=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+4..]!=MOOSHROOM_FOOTER{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        if inner<SAVE_VERSION||matches!(inner,SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..footer],inner)
    }else{(body,pig_inner)};
    let clay_version=actual_version==SAVE_VERSION_CLAY_POTS;
    let (body,version_before_pots)=if clay_version{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=b"POT1"{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..f],inner)
    }else{(body,actual_version)};
    let (body,version_before_stands,stand_payload)=if version_before_pots==SAVE_VERSION_ARMOR_STANDS{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=b"AST2"{return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,version_before_pots,None)};
    let hanging_version=version_before_stands==SAVE_VERSION_HANGING_SIGNS;
    let (body,version_before_hanging)=if hanging_version{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=b"HSG1"{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..f],inner)
    }else{(body,version_before_stands)};
    let oak_version=version_before_hanging==SAVE_VERSION_OAK_AXES;
    let (body,version_before_oak)=if oak_version{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=b"OAX1"{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_OAK_AXES|SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..f],inner)
    }else{(body,version_before_hanging)};
    let chain_version=version_before_oak==SAVE_VERSION_CHAINS;
    let (body,version_before_chains)=if chain_version{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=b"CHN1"{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_CHAINS|SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..f],inner)
    }else{(body,version_before_oak)};
    let honey_version=version_before_chains==SAVE_VERSION_HONEY_BLOCK;
    let (body,version_before_honey)=if honey_version{
        let f=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+4..]!=b"HNY1"{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f..f+4].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_HONEY_BLOCK|SAVE_VERSION_CHAINS|SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..f],inner)
    }else{(body,version_before_chains)};
    let (body,version_before_style,style_payload)=if version_before_honey==SAVE_VERSION_SIGN_STYLE{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=b"SGS2"{return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if !native_save_version(inner)||matches!(inner,SAVE_VERSION_SIGN_STYLE|SAVE_VERSION_HONEY_BLOCK|SAVE_VERSION_CHAINS|SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK){return Err(SaveError::CorruptChunk);}
        if len<26||len>6+3*crate::sign::MAX_SIGNS*20{return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,version_before_honey,None)};
    let hive_bundle_version=version_before_style==SAVE_VERSION_HIVE_BUNDLES;
    let (body,version_before_bundles,hive_bundle_payload)=if hive_bundle_version{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=b"HVB2"{return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if matches!(inner,SAVE_VERSION_HIVE_BUNDLES|SAVE_VERSION_SIGN_STYLE|SAVE_VERSION_HONEY_BLOCK|SAVE_VERSION_CHAINS|SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,version_before_style,None)};
    let actual_version=version_before_bundles;
    let (body,actual_version,painting_payload)=if actual_version==SAVE_VERSION_PAINTINGS{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=PAINTING_FOOTER{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
        if size<8||size>8+3*crate::painting::MAX_PAINTINGS*(17+crate::painting::MAX_PAINTING_ID){return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||inner>=SAVE_VERSION_PAINTINGS||matches!(inner,SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES|SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(size).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        (&body[..start],inner,Some(&body[start..footer]))
    }else{(body,actual_version,None)};
    let (body,actual_version,restock_payload)=if actual_version==SAVE_VERSION_VILLAGER_RESTOCK{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=VILLAGER_RESTOCK_FOOTER{return Err(SaveError::CorruptChunk);}
        let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if n<22||inner<SAVE_VERSION||inner>=SAVE_VERSION_VILLAGER_RESTOCK||matches!(inner,SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES|SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,actual_version,None)};
    let (body,actual_version,observer_payload)=if actual_version==SAVE_VERSION_OBSERVER{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=OBSERVER_FOOTER{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
        if size<8||size>8+19*crate::observer::MAX_RECORDS{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||inner>=SAVE_VERSION_OBSERVER||matches!(inner,SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES|SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(size).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        (&body[..start],inner,Some(&body[start..footer]))
    }else{(body,actual_version,None)};
    let sheep_version=actual_version==SAVE_VERSION_SHEEP_COLORS;
    let (body,inner_version)=if sheep_version{
        let footer=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+4..]!=SHEEP_COLOR_FOOTER{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        if inner<SAVE_VERSION||inner>=SAVE_VERSION_SHEEP_COLORS||matches!(inner,SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES|SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..footer],inner)
    }else{(body,actual_version)};
    let bee_ages_version=inner_version==SAVE_VERSION_BEE_AGES;
    let (body,outer_bee_version,bee_ages_payload)=if bee_ages_version{
        let f=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[f+8..]!=b"BGR2"{return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if inner!=SAVE_VERSION_BEES{return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..f]))
    }else{(body,inner_version,None)};
    let bee_version=outer_bee_version==SAVE_VERSION_BEES;
    let (body,sign_version,bee_payload)=if bee_version{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=b"BEE2"{return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap()) as usize;
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||inner>=SAVE_VERSION_BEES||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        (&body[..start],inner,Some(&body[start..footer]))
    }else{(body,outer_bee_version,None)};
    let (body,glow_version,sign_payload)=if sign_version==SAVE_VERSION_SIGNS{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=SIGN_FOOTER{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
        if size<6||size>6+3*crate::sign::MAX_SIGNS*(15+8*(2+crate::sign::MAX_LINE_BYTES)){
            return Err(SaveError::CorruptChunk);
        }
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||matches!(inner,SAVE_VERSION_SIGNS|SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(size).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        (&body[..start],inner,Some(&body[start..footer]))
    }else{(body,sign_version,None)};
    let (body,squid_version,glow_payload)=if glow_version==SAVE_VERSION_GLOW_FRAME{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=GLOW_FRAME_FOOTER{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
        if size<6||size>6+14*crate::item_frame::MAX_FRAMES*3{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||matches!(inner,SAVE_VERSION_GLOW_FRAME|SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(size).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        (&body[..start],inner,Some(&body[start..footer]))
    }else{(body,glow_version,None)};
    let (body,effect_version,squid_payload)=if squid_version==SAVE_VERSION_SQUID{
        let footer=body.len().checked_sub(12).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=SQUID_FOOTER{return Err(SaveError::CorruptChunk);}
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner<SAVE_VERSION||matches!(inner,SAVE_VERSION_SQUID|SAVE_VERSION_GLOW_FRAME|SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK)||!native_save_version(inner){return Err(SaveError::CorruptChunk);}
        let start=footer.checked_sub(size).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        (&body[..start],inner,Some(&body[start..footer]))
    }else{(body,squid_version,None)};
    let (body, frame_outer_version, java_mask) = if effect_version == SAVE_VERSION_EFFECT_PHASE {
        let footer = body.len().checked_sub(12).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..] != EFFECT_PHASE_FOOTER {return Err(SaveError::CorruptChunk);}
        let mask = u32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        let inner = u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if inner < SAVE_VERSION || matches!(inner,SAVE_VERSION_EFFECT_PHASE | SAVE_VERSION_SQUID | SAVE_VERSION_GLOW_FRAME | SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK) || !native_save_version(inner) {
            return Err(SaveError::CorruptChunk);
        }
        (&body[..footer],inner,Some(mask))
    } else { (body,effect_version,None) };
    let general_frame_version=frame_outer_version==SAVE_VERSION_GENERAL_ITEM_FRAME;
    let (body, absorption_version)=if general_frame_version{
        let footer=body.len().checked_sub(8).filter(|&i|i>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+4..]!=GENERAL_ITEM_FRAME_FOOTER{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        if inner<SAVE_VERSION || matches!(inner,SAVE_VERSION_GENERAL_ITEM_FRAME|SAVE_VERSION_EFFECT_PHASE|SAVE_VERSION_SQUID | SAVE_VERSION_GLOW_FRAME | SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK) || !native_save_version(inner){return Err(SaveError::CorruptChunk);}
        (&body[..footer],inner)
    }else{(body,frame_outer_version)};
    let (body, food_version, absorption) = if absorption_version == SAVE_VERSION_ABSORPTION {
        let footer = body.len().checked_sub(12).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..] != ABSORPTION_FOOTER { return Err(SaveError::CorruptChunk); }
        let amount = f32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        let inner = u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if !(0.0..=1024.0).contains(&amount) || inner < SAVE_VERSION
            || matches!(inner,SAVE_VERSION_ABSORPTION | SAVE_VERSION_GENERAL_ITEM_FRAME | SAVE_VERSION_EFFECT_PHASE | SAVE_VERSION_SQUID | SAVE_VERSION_GLOW_FRAME | SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK) || !native_save_version(inner) { return Err(SaveError::CorruptChunk); }
        (&body[..footer], inner, Some(amount))
    } else { (body, absorption_version, None) };
    let (body, aquifer_version, food_exhaustion) = if food_version == SAVE_VERSION_FOOD_EXHAUSTION {
        let footer = body.len().checked_sub(12).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..] != FOOD_EXHAUSTION_FOOTER { return Err(SaveError::CorruptChunk); }
        let value = f32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        let inner = u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if !(0.0..4.0).contains(&value) || inner < SAVE_VERSION
            || matches!(inner, SAVE_VERSION_FOOD_EXHAUSTION | SAVE_VERSION_ABSORPTION | SAVE_VERSION_GENERAL_ITEM_FRAME | SAVE_VERSION_EFFECT_PHASE | SAVE_VERSION_SQUID | SAVE_VERSION_GLOW_FRAME | SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK) || !native_save_version(inner) {
            return Err(SaveError::CorruptChunk);
        }
        (&body[..footer], inner, Some(value))
    } else { (body, food_version, None) };
    let (body, rest_version, aquifer_payload) = if aquifer_version == SAVE_VERSION_AQUIFER_PERIMETER {
        let footer=body.len().checked_sub(12).filter(|&at|at>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+8..] != AQUIFER_FOOTER {return Err(SaveError::CorruptChunk);}
        let len=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap()) as usize;
        let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if len<30 || inner<SAVE_VERSION || matches!(inner, SAVE_VERSION_AQUIFER_PERIMETER | SAVE_VERSION_FOOD_EXHAUSTION | SAVE_VERSION_ABSORPTION | SAVE_VERSION_GENERAL_ITEM_FRAME | SAVE_VERSION_EFFECT_PHASE | SAVE_VERSION_SQUID | SAVE_VERSION_GLOW_FRAME | SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK) || !native_save_version(inner) {
            return Err(SaveError::CorruptChunk);
        }
        let start=footer.checked_sub(len).filter(|&at|at>=8).ok_or(SaveError::Truncated)?;
        (&body[..start],inner,Some(&body[start..footer]))
    } else { (body,aquifer_version,None) };
    let (body, repair_version, phantom_rest) = if rest_version == SAVE_VERSION_PHANTOM_REST {
        let footer = body.len().checked_sub(16).filter(|&p| p>=8).ok_or(SaveError::Truncated)?;
        if &body[footer+12..] != PHANTOM_REST_FOOTER { return Err(SaveError::CorruptChunk); }
        let ns=u64::from_le_bytes(body[footer..footer+8].try_into().unwrap());
        let inner=u32::from_le_bytes(body[footer+8..footer+12].try_into().unwrap());
        if ns==0 || inner<SAVE_VERSION || matches!(inner, SAVE_VERSION_PHANTOM_REST | SAVE_VERSION_AQUIFER_PERIMETER | SAVE_VERSION_FOOD_EXHAUSTION | SAVE_VERSION_ABSORPTION | SAVE_VERSION_GENERAL_ITEM_FRAME | SAVE_VERSION_EFFECT_PHASE | SAVE_VERSION_SQUID | SAVE_VERSION_GLOW_FRAME | SAVE_VERSION_SIGNS | SAVE_VERSION_BEES | SAVE_VERSION_BEE_AGES | SAVE_VERSION_SHEEP_COLORS | SAVE_VERSION_OBSERVER | SAVE_VERSION_VILLAGER_RESTOCK | SAVE_VERSION_PAINTINGS | SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK) || !native_save_version(inner) {
            return Err(SaveError::CorruptChunk);
        }
        let rest=crate::phantom_rest::RestClock::from_persisted(ns).ok_or(SaveError::CorruptChunk)?;
        (&body[..footer],inner,Some(rest))
    } else { (body,rest_version,None) };
    let (body, chorus_version) = if repair_version == SAVE_VERSION_ELYTRA_REPAIR {
        let footer = body.len().checked_sub(8).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        if &body[footer + 4..] != ELYTRA_REPAIR_FOOTER { return Err(SaveError::CorruptChunk); }
        let inner = u32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        if !((SAVE_VERSION..=SAVE_VERSION_DISCOVERY).contains(&inner)
            || matches!(inner, SAVE_VERSION_ENDER_STORAGE | SAVE_VERSION_DRAGON_TROPHY | SAVE_VERSION_CHORUS_FLOWER)) {
            return Err(SaveError::CorruptChunk);
        }
        (&body[..footer], inner)
    } else { (body,repair_version) };
    let (body, outer_version) = if chorus_version == SAVE_VERSION_CHORUS_FLOWER {
        let footer = body.len().checked_sub(8).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        if &body[footer + 4..] != CHORUS_FLOWER_FOOTER { return Err(SaveError::CorruptChunk); }
        let inner = u32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        if !((SAVE_VERSION..=SAVE_VERSION_DISCOVERY).contains(&inner)
            || matches!(inner, SAVE_VERSION_ENDER_STORAGE | SAVE_VERSION_DRAGON_TROPHY)) {
            return Err(SaveError::CorruptChunk);
        }
        (&body[..footer], inner)
    } else { (body,chorus_version) };
    let (body, active_version) = if outer_version == SAVE_VERSION_DRAGON_TROPHY {
        let footer = body.len().checked_sub(8).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        if &body[footer + 4..] != DRAGON_TROPHY_FOOTER { return Err(SaveError::CorruptChunk); }
        let inner = u32::from_le_bytes(body[footer..footer+4].try_into().unwrap());
        if !((SAVE_VERSION..=SAVE_VERSION_DISCOVERY).contains(&inner) || inner == SAVE_VERSION_ENDER_STORAGE) {
            return Err(SaveError::CorruptChunk);
        }
        (&body[..footer], inner)
    } else { (body,outer_version) };
    let (body, inner_version, ender_payload) = if active_version == SAVE_VERSION_ENDER_STORAGE {
        let footer = body.len().checked_sub(12).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        if &body[footer + 8..] != ENDER_STORAGE_FOOTER {
            return Err(SaveError::CorruptChunk);
        }
        let size = u32::from_le_bytes(body[footer..footer + 4].try_into().unwrap()) as usize;
        let base = u32::from_le_bytes(body[footer + 4..footer + 8].try_into().unwrap());
        use crate::storage::CHEST_SLOTS;
        if !(SAVE_VERSION..=SAVE_VERSION_DISCOVERY).contains(&base)
            || (size != 0 && !(CHEST_SLOTS * SLOT_MIN_BYTES..=CHEST_SLOTS * SLOT_MAX_BYTES).contains(&size))
        {
            return Err(SaveError::CorruptChunk);
        }
        let start = footer.checked_sub(size).filter(|&at| at >= 8).ok_or(SaveError::Truncated)?;
        (&body[..start], base, Some(&body[start..footer]))
    } else {
        (body, active_version, None)
    };
    let (body,version,recipe_discovery)=if inner_version==SAVE_VERSION_DISCOVERY {
        let footer=body.len().checked_sub(12).ok_or(SaveError::Truncated)?;
        if &body[footer+8..]!=DISCOVERY_FOOTER { return Err(SaveError::CorruptChunk); }
        let size=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap()) as usize;
        let base=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());
        if !(SAVE_VERSION..=SAVE_VERSION_HORSE_ARMOR).contains(&base) { return Err(SaveError::CorruptChunk); }
        let start=footer.checked_sub(size).filter(|&start|start>=8).ok_or(SaveError::Truncated)?;
        let progress=DiscoverySave::decode(&body[start..footer]).ok_or(SaveError::CorruptChunk)?;
        if progress.known.is_empty() && progress.criteria.is_empty() { return Err(SaveError::CorruptChunk); }
        (&body[..start],base,progress)
    } else { (body,inner_version,DiscoverySave::default()) };
    let mut r = Reader { data: body, at: 8 };
    // Migração v16: save antigo tinha altura 128; chunks e toda
    // posição Y sobem +96 (ver migrate_legacy_chunk_blocks).
    let dy = migration_dy(version);
    let seed = r.u64()?;
    // v6: seed é a base e vem o id da dimensão ativa; antes, a seed
    // era a do mundo principal mesmo.
    let (base_seed, dimension) = if version >= 6 {
        let dim = Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        (seed, dim)
    } else {
        (seed, Dimension::Overworld)
    };
    let mut world = World::new_dimension(base_seed, dimension);
    let mut chunk_features = read_chunks_into(&mut r, &mut world, version)?;
    // Jogador: só existe na v2 com a flag ligada; v1 volta padrão.
    let mut player = None;
    let player_flag=if version>=2{r.u8()?}else{0};
    #[cfg(feature="qa-recovery-compass-runtime")]
    let recovery_room=crate::recovery_qa::active();
    #[cfg(not(feature="qa-recovery-compass-runtime"))]
    let recovery_room=false;
    if player_flag>3||player_flag==3&&(!cfg!(feature="qa-recovery-death-native")||recovery_room)
        ||player_flag==2&&!recovery_room&&!cfg!(all(test,feature="qa-recovery-compass-death")){
        return Err(SaveError::CorruptChunk);
    }
    if player_flag!=0{
        #[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native"))]
        let last_death=if player_flag==2||player_flag==3{
            let magic=if player_flag==3{b"RCD1"}else{b"RCP1"};
            if version<SAVE_VERSION||dy!=0||r.take(4)?!=magic{return Err(SaveError::CorruptChunk);}
            let dim=r.u8()?;
            let block=IVec3::new(r.i32()?,r.i32()?,r.i32()?);
            let death=if dim==255&&recovery_room&&block==IVec3::new(0,0,0){None}
                else{Some(crate::compass::LastDeath::new(Dimension::from_id(dim).ok_or(SaveError::CorruptChunk)?,block).ok_or(SaveError::CorruptChunk)?)};
            #[cfg(feature="qa-recovery-compass-runtime")]
            if recovery_room{recovery_read.mark();}
            death
        }else{None};
        let mode = if r.u8()? == 1 { GameMode::Creative } else { GameMode::Survival };
        let health = r.f32()?;
        let hunger = r.f32()?;
        let saturation = r.f32()?;
        let pos = r.vec3_pos(dy)?;
        let yaw = r.f32()?;
        let pitch = r.f32()?;
        let spawn = r.vec3_pos(dy)?;
        let selected = (r.u8()? as usize).min(8);
        let mut inventory = Inventory::new();
        inventory.selected = selected;
        for slot in inventory.slots.iter_mut().take(INVENTORY_SLOTS) {
            *slot = r.slot(version)?;
        }
        let mut survival = SurvivalState::new();
        #[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native"))]
        { survival.last_death=last_death; }
        survival.mode = mode;
        survival.health = health;
        survival.hunger = hunger;
        survival.saturation = saturation;
        survival.inventory = inventory;
        if version >= 3 {
            survival.experience.level = r.u32()?;
            survival.experience.points = r.u32()?;
            survival.experience.total = r.u32()?;
        }
        if version >= 5 {
            for piece in survival.armor.iter_mut() {
                *piece = r.slot(version)?;
            }
            survival.enchant_seed = r.u64()?;
            survival.fire_timer = r.f32()?;
            survival.air_timer = r.f32()?;
            survival.use_counter = r.u64()?;
        }
        if version >= 14 {
            let count = r.u8()?;
            for _ in 0..count {
                let kind = EffectKind::from_id(r.u8()?);
                let amplifier = r.u8()?;
                let remaining = r.f32()?;
                let tick_accum = r.f32()?;
                if let Some(kind) = kind {
                    if java_mask.is_some_and(|mask|mask & (1u32 << kind.id()) != 0)
                        && (!(0.0..0.050001).contains(&tick_accum) || !remaining.is_finite() || remaining <= 0.0)
                    { return Err(SaveError::CorruptChunk); }
                    if remaining > 0.0 && !kind.is_instant() {
                        survival
                            .effects
                            .restore(kind, amplifier, remaining, tick_accum);
                    }
                }
            }
        }
        player = Some(PlayerSave::new(pos,yaw,pitch,spawn,survival));
    }

    let (furnaces, chests, button_timers, enchanting, anvils, tech, village_state, mut village_mobs, mut endgame, structures, brewing, wither, beacons) =
        read_extras(&mut r, version)?;
    // Dimensões inativas: v12 traz contagem + seções; v6–v11 trazem
    // uma seção só; v5 ou menos nenhuma (nascem novas na casca).
    let mut others: Vec<DimensionSave> = Vec::new();
    if version >= 12 {
        let count = r.u8()?;
        for _ in 0..count {
            let other_dim = Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
            let mut other_world = World::new_dimension(base_seed, other_dim);
            chunk_features |= read_chunks_into(&mut r, &mut other_world, version)?;
            let (furnaces, chests, button_timers, enchanting, anvils, tech, village_state, village_mobs, endgame, structures, brewing, wither, beacons) =
                read_extras(&mut r, version)?;
            others.push(DimensionSave {
                dimension: other_dim,
                world: other_world,
                furnaces,
                chests,
                button_timers,
                enchanting,
                anvils,
                tech,
                village_state,
                village_mobs,
                endgame,
                structures,
                brewing,
                wither,
                beacons,
            });
        }
    } else if version >= 6 {
        let other_dim = Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        let mut other_world = World::new_dimension(base_seed, other_dim);
        chunk_features |= read_chunks_into(&mut r, &mut other_world, version)?;
        let (furnaces, chests, button_timers, enchanting, anvils, tech, village_state, village_mobs, endgame, structures, brewing, wither, beacons) =
            read_extras(&mut r, version)?;
        others.push(DimensionSave {
            dimension: other_dim,
            world: other_world,
            furnaces,
            chests,
            button_timers,
            enchanting,
            anvils,
            tech,
            village_state,
            village_mobs,
            endgame,
            structures,
            brewing,
            wither,
            beacons,
        });
    }
    // Clima global: só na v13; save antigo nasce limpo da seed base.
    let weather = if version >= 13 {
        let kind = WeatherKind::from_id(r.u8()?);
        let remaining = r.f32()?;
        let rng = r.u64()?;
        Weather::from_save(kind, remaining, rng)
    } else {
        Weather::new(base_seed)
    };
    // Ecossistema: só na v17; save antigo abre sem estado ecológico
    // (mundo antigo sem ecossistema abre normal, migração segura).
    let ecossistema = if version >= SAVE_VERSION_ECO {
        let flag = r.u8()?;
        if version >= SAVE_VERSION_OFFHAND && flag > 1 {
            return Err(SaveError::CorruptChunk);
        }
        if flag == 1 {
            let len = r.u32()? as usize;
            if len > 48 * 1024 * 1024 {
                return Err(SaveError::CorruptChunk);
            }
            let bytes = r.take(len)?;
            Some(String::from_utf8(bytes.to_vec()).map_err(|_| SaveError::CorruptChunk)?)
        } else {
            None
        }
    } else {
        None
    };
    if version >= SAVE_VERSION && body.get(r.at..).is_some_and(|tail|tail.starts_with(FARM_ARCHIVES)) {
        read_farm_archives(&mut r, &mut world, &mut others)?;
    }
    if version >= SAVE_VERSION {
        let (mut drops, mut orbs, mut boats, mut carts, mut horses, mut offhand, mut fires, mut cod, mut river_surface) = (false, false, false, false, false, false, false, false, false);
        let mut falling=false;
        let mut frames=false;
        let mut ship_treasures=false;
        let mut shulkers = false;
        let mut armor_horses = false;
        loop {
            let tail = &body[r.at..];
            if tail.is_empty() {
                break;
            }
            if tail.starts_with(DROP_ARCHIVES) && !drops {
                read_drop_archives(&mut r, &mut world, &mut others)?;
                drops = true;
            } else if tail.starts_with(ORB_ARCHIVES) && !orbs {
                read_orb_archives(&mut r, &mut world, &mut others)?;
                orbs = true;
            } else if tail.starts_with(BOAT_ARCHIVES) && !boats {
                read_boat_archives(&mut r, &mut world, &mut others)?;
                boats = true;
            } else if tail.starts_with(CART_ARCHIVES) && !carts {
                read_cart_archives(&mut r, &mut world, &mut others)?;
                carts = true;
            } else if tail.starts_with(HORSE_ARMOR_ARCHIVES) {
                if version != SAVE_VERSION_HORSE_ARMOR || armor_horses || horses { return Err(SaveError::CorruptChunk); }
                read_horse_archives(&mut r, &mut world, &mut others, true)?;
                armor_horses = true;
            } else if tail.starts_with(HORSE_ARCHIVES) {
                if !(SAVE_VERSION_HORSE..SAVE_VERSION_HORSE_ARMOR).contains(&version) || horses {
                    return Err(SaveError::CorruptChunk);
                }
                read_horse_archives(&mut r, &mut world, &mut others, false)?;
                horses = true;
            } else if tail.starts_with(CAMPFIRE_ARCHIVES) {
                if version < SAVE_VERSION_CAMPFIRE || fires { return Err(SaveError::CorruptChunk); }
                read_campfire_archives(&mut r, &mut world, &mut others)?;
                fires = true;
            } else if tail.starts_with(COD_ARCHIVES) {
                if version < SAVE_VERSION_COD || cod { return Err(SaveError::CorruptChunk); }
                read_cod_archives(&mut r, &mut world, &mut others)?;
                cod = true;
            } else if tail.starts_with(FALL_ARCHIVES) {
                if version < SAVE_VERSION_FALLING || falling { return Err(SaveError::CorruptChunk); }
                read_fall_archives(&mut r,&mut world,&mut others)?;
                falling=true;
            } else if tail.starts_with(SHULKER_ARCHIVE) || (cfg!(feature="visual-shulker-astra")&&tail.starts_with(b"SHK2")) {
                if version < SAVE_VERSION_SHULKER || shulkers { return Err(SaveError::CorruptChunk); }
                let mut ends = std::iter::once((&world, &mut endgame))
                    .chain(others.iter_mut().map(|d| (&d.world, &mut d.endgame)))
                    .filter_map(|(w, state)| (w.dimension == Dimension::Final).then_some(state));
                let end = ends.next().ok_or(SaveError::CorruptChunk)?;
                if ends.next().is_some() { return Err(SaveError::CorruptChunk); }
                end.shulkers = read_shulkers(&mut r,tail.starts_with(b"SHK2"))?;
                shulkers = true;
            } else if tail.starts_with(SHIP_TREASURE_ARCHIVE) {
                if version < SAVE_VERSION_SHIP_TREASURE || ship_treasures { return Err(SaveError::CorruptChunk); }
                read_ship_treasure_archive(&mut r,&mut world,&mut others)?;
                ship_treasures=true;
            } else if tail.starts_with(GENERAL_ITEM_FRAME_ARCHIVE) {
                if !general_frame_version||version<SAVE_VERSION_ITEM_FRAME||frames{return Err(SaveError::CorruptChunk);}
                read_general_item_frames(&mut r,&mut world,&mut others)?;
                frames=true;
            } else if tail.starts_with(ITEM_FRAME_ARCHIVE) {
                if version < SAVE_VERSION_ITEM_FRAME || frames { return Err(SaveError::CorruptChunk); }
                read_item_frame_archive(&mut r,&mut world,&mut others)?;
                frames=true;
            } else if tail.starts_with(RIVER_SURFACE_TAG) {
                if version < SAVE_VERSION_RIVER_SURFACE || river_surface { return Err(SaveError::CorruptChunk); }
                let dest=if world.dimension == Dimension::Overworld {&mut world} else {
                    &mut others.iter_mut().find(|d|d.world.dimension == Dimension::Overworld)
                        .ok_or(SaveError::CorruptChunk)?.world
                };
                read_river_surface(&mut r,dest)?;
                river_surface = true;
            } else if tail.starts_with(OFFHAND_ARCHIVE) {
                if version < SAVE_VERSION_OFFHAND || offhand {
                    return Err(SaveError::CorruptChunk);
                }
                read_offhand_archive(&mut r, player.as_mut().ok_or(SaveError::CorruptChunk)?)?;
                offhand = true;
            } else if DROP_ARCHIVES.starts_with(tail) || ORB_ARCHIVES.starts_with(tail)
                || BOAT_ARCHIVES.starts_with(tail) || CART_ARCHIVES.starts_with(tail)
                || HORSE_ARCHIVES.starts_with(tail) || HORSE_ARMOR_ARCHIVES.starts_with(tail) || OFFHAND_ARCHIVE.starts_with(tail)
                || CAMPFIRE_ARCHIVES.starts_with(tail) || COD_ARCHIVES.starts_with(tail)
                || RIVER_SURFACE_TAG.starts_with(tail) || FALL_ARCHIVES.starts_with(tail) || ITEM_FRAME_ARCHIVE.starts_with(tail) || GENERAL_ITEM_FRAME_ARCHIVE.starts_with(tail) || SHIP_TREASURE_ARCHIVE.starts_with(tail) || SHULKER_ARCHIVE.starts_with(tail) || (cfg!(feature="visual-shulker-astra")&&b"SHK2".starts_with(tail)) {
                return Err(SaveError::Truncated);
            } else if drops || orbs || boats || carts || horses || version >= SAVE_VERSION_OFFHAND {
                return Err(SaveError::CorruptChunk);
            } else {
                // Mantém tolerância de saves anteriores a caudas antigas
                // desconhecidas, desde que não sejam as seções acima.
                break;
            }
        }
        if (version == SAVE_VERSION_OFFHAND && !offhand)
            || (version == SAVE_VERSION_HORSE && !horses) || (version == SAVE_VERSION_CAMPFIRE && !fires)
            || (version == SAVE_VERSION_COD && !cod)
            || (version == SAVE_VERSION_RIVER_SURFACE && !river_surface)
            || (version == SAVE_VERSION_FALLING && !falling)
            || (version == SAVE_VERSION_ITEM_FRAME && !frames)
            || (version == SAVE_VERSION_SHIP_TREASURE && !ship_treasures)
            || (version == SAVE_VERSION_SHULKER && !shulkers)
            || (version == SAVE_VERSION_HORSE_ARMOR && !armor_horses) {
            return Err(SaveError::Truncated);
        }
    }
    if version == SAVE_VERSION_HORSE_ARMOR && !std::iter::once(&world)
        .chain(others.iter().map(|other| &other.world)).flat_map(World::horse_records)
        .any(|h| h.armor.is_some() || h.health.fract() != 0.)
    {
        return Err(SaveError::CorruptChunk);
    }
    // A prévia #78 anterior ao marcador já encodava os IDs brutos:
    // permita seu v16–22, que será protegido no próximo save. Uma
    // v23 sem ao menos um desses IDs, porém, não é canônica.
    if version == SAVE_VERSION_CHEST_POSE && chunk_features & SAVE_FEATURE_CHEST_POSE == 0
        || version == SAVE_VERSION_COMPARATOR && chunk_features & SAVE_FEATURE_COMPARATOR == 0
        || version == SAVE_VERSION_STONE_PLATE && chunk_features & SAVE_FEATURE_STONE_PLATE == 0
        || (version < SAVE_VERSION_ITEM_FRAME && ((version == SAVE_VERSION_POWERED_DOOR) != (chunk_features & SAVE_FEATURE_POWERED_DOOR != 0)))
    {
        return Err(SaveError::CorruptChunk);
    }
    if let Some(payload)=dispenser_payload{
        if !payload.starts_with(b"DPR1"){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};let count=r.u32()?as usize;
        if count>100_000||count>payload.len()/109{return Err(SaveError::CorruptChunk);}
        let items=ItemRegistry::new();let mut prev=None;
        for _ in 0..count{
            let dim=r.u8()?;let p=IVec3::new(r.i32()?,r.i32()?,r.i32()?);let id=BlockId(r.u16()?);let timer=r.u32()?;
            let key=(dim,p.x,p.y,p.z);if prev.is_some_and(|old|old>=key){return Err(SaveError::CorruptChunk);}prev=Some(key);
            let d=Dimension::from_id(dim).ok_or(SaveError::CorruptChunk)?;
            let w=if world.dimension==d{&mut world}else{&mut others.iter_mut().find(|w|w.dimension==d).ok_or(SaveError::CorruptChunk)?.world};
            let state=crate::dispenser::state(id).ok_or(SaveError::CorruptChunk)?;
            if !w.is_resident(p)||w.get_block(p)!=id{return Err(SaveError::CorruptChunk);}
            let mut inv=crate::dispenser::Inventory::default();
            for slot in &mut inv.slots{
                let offset=r.at;*slot=r.slot(70)?;
                let mut canonical=Vec::new();write_slot(&mut canonical,*slot);
                if canonical.as_slice()!=&payload[offset..r.at]{return Err(SaveError::CorruptChunk);}
                if slot.is_some_and(|s|!crate::item::persistable_stack(s,&items)||s.shulker_box.is_some()){return Err(SaveError::CorruptChunk);}
            }
            if w.dispensers.inventories.insert(p,inv).is_some(){return Err(SaveError::CorruptChunk);}
            if timer!=u32::MAX&&!w.dispensers.restore(p,timer,state.kind){return Err(SaveError::CorruptChunk);}
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
        for w in std::iter::once(&world).chain(others.iter().map(|o|&o.world)){
            if w.chunks().flat_map(|c|c.blocks()).filter(|&&id|crate::dispenser::state(id).is_some()).count()!=w.dispensers.inventories.len(){return Err(SaveError::CorruptChunk);}
        }
    }
    let mandatory_item = match version {
        SAVE_VERSION_COMPARATOR_ITEM => Some(crate::item::ITEM_COMPARATOR),
        SAVE_VERSION_SMOKER if chunk_features & SAVE_FEATURE_SMOKER == 0 =>
            Some(crate::item::ITEM_SMOKER),
        _ => None,
    };
    if let Some(item) = mandatory_item {
        let active = VanillaSavedSlots { furnaces: &furnaces, chests: &chests, enchanting: &enchanting,
            anvils: &anvils, brewing: Some(&brewing) };
        let present = player_save_has_item(player.as_ref(), item) || active.has_item(&world, item)
            || others.iter().any(|d| VanillaSavedSlots { furnaces: &d.furnaces, chests: &d.chests,
                enchanting: &d.enchanting, anvils: &d.anvils, brewing: Some(&d.brewing) }
                .has_item(&d.world, item));
        if !present { return Err(SaveError::CorruptChunk); }
    }
    if (inner_version == SAVE_VERSION_DISCOVERY && player.is_none())
        || ((inner_version == SAVE_VERSION_DISCOVERY || ender_payload.is_some() || outer_version == SAVE_VERSION_DRAGON_TROPHY
            || chorus_version == SAVE_VERSION_CHORUS_FLOWER
            || repair_version == SAVE_VERSION_ELYTRA_REPAIR || phantom_rest.is_some() || food_exhaustion.is_some() || absorption.is_some() || java_mask.is_some() || general_frame_version || squid_payload.is_some() || glow_payload.is_some() || sign_payload.is_some() || bee_payload.is_some() || bee_ages_payload.is_some() || sheep_version || observer_payload.is_some() || dispenser_payload.is_some()) && r.at != body.len())
        || (outer_version != SAVE_VERSION_DRAGON_TROPHY && chunk_features & SAVE_FEATURE_DRAGON_TROPHY != 0)
        || (ender_payload.is_none() && chunk_features & SAVE_FEATURE_ENDER_CHEST != 0)
    {
        return Err(SaveError::CorruptChunk);
    }
    if let Some(payload) = ender_payload {
        if !payload.is_empty() {
            let player = player.as_mut().ok_or(SaveError::CorruptChunk)?;
            read_ender_storage(payload, &mut player.survival)?;
        } else if chunk_features & SAVE_FEATURE_ENDER_CHEST == 0 {
            let item = crate::item::ITEM_ENDER_CHEST;
            let active = VanillaSavedSlots { furnaces: &furnaces, chests: &chests,
                enchanting: &enchanting, anvils: &anvils, brewing: Some(&brewing) };
            if !player_save_has_item(player.as_ref(), item) && !active.has_item(&world, item)
                && !others.iter().any(|d| VanillaSavedSlots { furnaces: &d.furnaces, chests: &d.chests,
                    enchanting: &d.enchanting, anvils: &d.anvils, brewing: Some(&d.brewing) }
                    .has_item(&d.world, item))
            {
                return Err(SaveError::CorruptChunk);
            }
        }
    }
    if let Some(payload)=aquifer_payload {
        let overworld=if world.dimension==Dimension::Overworld { &mut world }
            else { &mut others.iter_mut().find(|w|w.dimension==Dimension::Overworld)
                .ok_or(SaveError::CorruptChunk)?.world };
        read_aquifer_perimeter(payload,overworld)?;
    }
    if let Some(rest)=phantom_rest {
        player.as_mut().ok_or(SaveError::CorruptChunk)?.survival.phantom_rest=rest;
    }
    if let Some(exhaustion) = food_exhaustion {
        let st = &mut player.as_mut().ok_or(SaveError::CorruptChunk)?.survival;
        if exhaustion == 0.0 && !st.effects.has(EffectKind::Hunger) { return Err(SaveError::CorruptChunk); }
        st.exhaustion = exhaustion;
    }
    if let Some(amount) = absorption {
        let st = &mut player.as_mut().ok_or(SaveError::CorruptChunk)?.survival;
        if !st.restore_absorption(amount) { return Err(SaveError::CorruptChunk); }
    } else if player.as_ref().is_some_and(|p| p.survival.effects.has(EffectKind::Absorption)) {
        return Err(SaveError::CorruptChunk);
    }
    if let Some(mask) = java_mask {
        let st = &mut player.as_mut().ok_or(SaveError::CorruptChunk)?.survival;
        if (mask == 0 && !st.effects.has(EffectKind::Nausea)) || !st.effects.restore_java_periodic_mask(mask) {
            return Err(SaveError::CorruptChunk);
        }
    } else if player.as_ref().is_some_and(|p|p.survival.effects.has(EffectKind::Nausea)) {
        return Err(SaveError::CorruptChunk);
    }
    if let Some(payload)=squid_payload.filter(|p|!p.is_empty()){
        if !payload.starts_with(SQUID_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:0};
        read_squid_archives(&mut r,&mut world,&mut others)?;
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
        let unique=|w:&World,mobs:&[Mob]|!w.squid_records().iter().any(|r|
            mobs.iter().any(|m|m.id==r.id)||w.farm_records().iter().any(|m|m.id==r.id));
        if !unique(&world,&village_mobs)||others.iter().any(|d|!unique(&d.world,&d.village_mobs)){
            return Err(SaveError::CorruptChunk);
        }
    }
    if let Some(payload)=pig_payload{
        let mut r=Reader{data:payload,at:0};
        let dims=r.u8()?;if !(1..=3).contains(&dims){return Err(SaveError::CorruptChunk);}
        let mut last=None;
        for _ in 0..dims{
            let d=r.u8()?;if last.is_some_and(|i|i>=d){return Err(SaveError::CorruptChunk);}last=Some(d);
            let dim=Dimension::from_id(d).ok_or(SaveError::CorruptChunk)?;
            let count=r.u16()? as usize;
            if count==0||count>crate::farm_save::CAP{return Err(SaveError::CorruptChunk);}
            let mut ids=Vec::with_capacity(count);
            for _ in 0..count{
                let id=r.u64()?;
                if ids.last().is_some_and(|&old|old>=id){return Err(SaveError::CorruptChunk);}
                ids.push(id);
            }
            let dest=if dim==world.dimension {&mut world}
                else{&mut others.iter_mut().find(|o|o.dimension==dim).ok_or(SaveError::CorruptChunk)?.world};
            if !dest.set_pig_saddle_ids(&ids){return Err(SaveError::CorruptChunk);}
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    }
    if let Some(payload)=wolf_payload{
        let mut r=Reader{data:payload,at:0};
        let dims=r.u8()?;if !(1..=3).contains(&dims){return Err(SaveError::CorruptChunk);}
        let mut last=None;let mut has_colored=false;let mut has_variant=false;
        for _ in 0..dims{
            let d=r.u8()?;if last.is_some_and(|i|i>=d){return Err(SaveError::CorruptChunk);}last=Some(d);
            let dim=Dimension::from_id(d).ok_or(SaveError::CorruptChunk)?;
            let n=r.u32()? as usize;let rows=crate::wolf::decode(r.take(n)?).filter(|v|!v.is_empty()).ok_or(SaveError::CorruptChunk)?;
            has_colored|=rows.iter().any(|w|w.collar!=crate::dye_palette::DyeColor::Red);
            has_variant|=rows.iter().any(|w|w.variant!=crate::wolf_variant::WolfVariant::Pale);
            let (dest,mobs)=if dim==world.dimension {(&mut world,&village_mobs)}
                else{let entry=others.iter_mut().find(|o|o.dimension==dim).ok_or(SaveError::CorruptChunk)?;(&mut entry.world,&entry.village_mobs)};
            let farm=dest.farm_records();
            if rows.iter().any(|w|mobs.iter().any(|m|m.id==w.id)||farm.iter().any(|m|m.id==w.id)||dest.squid_records().iter().any(|m|m.id==w.id)){
                return Err(SaveError::CorruptChunk);
            }
            if !dest.set_wolf_records(&rows){return Err(SaveError::CorruptChunk);}
        }
        if r.at!=payload.len()||has_variant!=variants_version||(!has_variant&&has_colored!=collars_version){return Err(SaveError::CorruptChunk);}
    }
    if let Some(payload)=armadillo_payload{
        let mut r=Reader{data:payload,at:0};
        let dims=r.u8()?;if !(1..=3).contains(&dims){return Err(SaveError::CorruptChunk);}
        let mut last=None;let mut has_ages=false;
        for _ in 0..dims{
            let d=r.u8()?;if last.is_some_and(|i|i>=d){return Err(SaveError::CorruptChunk);}last=Some(d);
            let dim=Dimension::from_id(d).ok_or(SaveError::CorruptChunk)?;
            let n=r.u32()? as usize;let rows=crate::armadillo::decode(r.take(n)?).filter(|v|!v.is_empty()).ok_or(SaveError::CorruptChunk)?;
            has_ages|=rows.iter().any(|w|w.juvenile_ticks>0||w.cooldown_ticks>0);
            let (dest,mobs)=if dim==world.dimension {(&mut world,&village_mobs)}
                else{let entry=others.iter_mut().find(|o|o.dimension==dim).ok_or(SaveError::CorruptChunk)?;(&mut entry.world,&entry.village_mobs)};
            let farm=dest.farm_records();
            if rows.iter().any(|w|mobs.iter().any(|m|m.id==w.id)||farm.iter().any(|m|m.id==w.id)||dest.squid_records().iter().any(|m|m.id==w.id)||dest.wolf_records().iter().any(|m|m.id==w.id)){
                return Err(SaveError::CorruptChunk);
            }
            if !dest.set_armadillo_records(&rows){return Err(SaveError::CorruptChunk);}
        }
        if r.at!=payload.len()||has_ages!=armadillo_ages_version{return Err(SaveError::CorruptChunk);}
    }
    if let Some(payload)=armor_payload{
        let mut r=Reader{data:payload,at:0};
        let dims=r.u8()?;if !(1..=3).contains(&dims){return Err(SaveError::CorruptChunk);}
        let mut prior=None;
        for _ in 0..dims{
            let d=r.u8()?;if prior.is_some_and(|p|p>=d){return Err(SaveError::CorruptChunk);}prior=Some(d);
            let dim=Dimension::from_id(d).ok_or(SaveError::CorruptChunk)?;
            let dest=if dim==world.dimension{&mut world}
                else{&mut others.iter_mut().find(|o|o.dimension==dim).ok_or(SaveError::CorruptChunk)?.world};
            let mut rows=dest.wolf_records().to_vec();
            let n=r.u16()? as usize;if !(1..=rows.len()).contains(&n){return Err(SaveError::CorruptChunk);}
            let mut last=0;
            for _ in 0..n{
                let id=r.u64()?;if id<=last{return Err(SaveError::CorruptChunk);}last=id;
                let begin=r.at;let armor=r.slot(SAVE_VERSION)?.filter(|s|crate::wolf::valid_armor(*s)).ok_or(SaveError::CorruptChunk)?;
                // Reject truncated, hidden/invalid metadata, not silently normalize.
                let mut exact=Vec::new();write_slot(&mut exact,Some(armor));
                if exact!=payload[begin..r.at]{return Err(SaveError::CorruptChunk);}
                let row=rows.iter_mut().find(|w|w.id==id&&w.tamed).ok_or(SaveError::CorruptChunk)?;
                if row.armor.replace(armor).is_some(){return Err(SaveError::CorruptChunk);}
            }
            if !dest.set_wolf_records(&rows){return Err(SaveError::CorruptChunk);}
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    }
    let has_color_data=std::iter::once(&world).chain(others.iter().map(|d|&d.world))
        .any(|w|crate::farm_save::has_sheep_color(w.farm_archive()));
    if sheep_version!=has_color_data{return Err(SaveError::CorruptChunk);}
    let mooshroom_data=std::iter::once(&world).chain(others.iter().map(|d|&d.world))
        .any(|w|w.farm_archive().starts_with(crate::farm_save::MAGIC_MOOSHROOM));
    if mooshroom_version!=mooshroom_data{return Err(SaveError::CorruptChunk);}
    let frame_item=crate::item::ITEM_ITEM_FRAME;
    let active_frame_slots=VanillaSavedSlots { furnaces:&furnaces,chests:&chests,enchanting:&enchanting,
        anvils:&anvils,brewing:Some(&brewing) };
    let modern_frame_data=std::iter::once(&world).chain(others.iter().map(|d|&d.world))
        .any(|w|w.item_frames().len()>crate::item_frame::MAX_LEGACY_FRAMES
            || w.item_frames().iter().any(|&f|!f.legacy_compatible()));
    let frame_item_present=player_save_has_item(player.as_ref(),frame_item)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|chest|
            chest.slots.iter().any(|&slot|saved_item_matches(slot,frame_item)))
        ||active_frame_slots.has_item(&world,frame_item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,
            enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,frame_item));
    if general_frame_version!=(modern_frame_data||frame_item_present){return Err(SaveError::CorruptChunk);}
    let has_squid_data=std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|!w.squid_records().is_empty());
    let has_squid_item=[crate::item::ITEM_INK_SAC,crate::item::ITEM_GLOW_INK_SAC].into_iter().any(|item|
        player_save_has_item(player.as_ref(),item)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))
        ||active_frame_slots.has_item(&world,item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,
            anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,item))
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,item))));
    if squid_payload.is_some()!=(has_squid_data||has_squid_item){return Err(SaveError::CorruptChunk);}
    let mut glowing_count=0;
    if let Some(payload)=glow_payload{
        if !payload.starts_with(GLOW_FRAME_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};
        let count=r.u16()? as usize;
        if count>crate::item_frame::MAX_FRAMES*3||payload.len()!=6+14*count{return Err(SaveError::CorruptChunk);}
        let mut previous=None;
        for _ in 0..count{
            let dim=r.u8()?;let x=r.i32()?;let y=r.i32()?;let z=r.i32()?;let facing=r.u8()?;
            let key=(dim,x,y,z,facing);
            if previous.is_some_and(|last|last>=key){return Err(SaveError::CorruptChunk);}
            previous=Some(key);
            let dimension=Dimension::from_id(dim).ok_or(SaveError::CorruptChunk)?;
            let dest=if dimension==world.dimension{&mut world}else{
                &mut others.iter_mut().find(|d|d.dimension==dimension).ok_or(SaveError::CorruptChunk)?.world};
            if !dest.restore_glow_frame(IVec3::new(x,y,z),facing){return Err(SaveError::CorruptChunk);}
            glowing_count+=1;
        }
    }
    let glow_item=crate::item::ITEM_GLOW_ITEM_FRAME;
    let active_slots=VanillaSavedSlots{furnaces:&furnaces,chests:&chests,enchanting:&enchanting,anvils:&anvils,brewing:Some(&brewing)};
    let glow_inventory=player_save_has_item(player.as_ref(),glow_item)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,glow_item)))
        ||active_slots.has_item(&world,glow_item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,glow_item))
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,glow_item)));
    if glow_payload.is_some()!=(glowing_count>0||glow_inventory){return Err(SaveError::CorruptChunk);}
    let sign_item=crate::item::ITEM_OAK_SIGN;
    let sign_inventory=player_save_has_item(player.as_ref(),sign_item)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,sign_item)))
        ||active_frame_slots.has_item(&world,sign_item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,
            anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,sign_item))
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,sign_item)));
    if sign_payload.is_some()!=(sign_inventory||chunk_features&SAVE_FEATURE_SIGN!=0){return Err(SaveError::CorruptChunk);}
    if let Some(payload)=sign_payload{
        if !payload.starts_with(SIGN_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};let count=r.u16()? as usize;
        if count>3*crate::sign::MAX_SIGNS{return Err(SaveError::CorruptChunk);}
        let mut maps:[HashMap<IVec3,crate::sign::SignText>;3]=Default::default();
        let mut previous=None;
        for _ in 0..count{
            let dim=r.u8()?;let x=r.i32()?;let y=r.i32()?;let z=r.i32()?;let raw=BlockId(r.u16()?);
            let key=(dim,x,y,z);
            if previous.is_some_and(|last|last>=key){return Err(SaveError::CorruptChunk);}
            previous=Some(key);
            let d=Dimension::from_id(dim).ok_or(SaveError::CorruptChunk)?;
            let p=IVec3::new(x,y,z);
            let dest=if d==world.dimension{&world}else{&others.iter().find(|o|o.dimension==d).ok_or(SaveError::CorruptChunk)?.world};
            if !dest.is_resident(p)||dest.get_block(p)!=raw||crate::sign::SignPose::from_id(raw).is_none(){return Err(SaveError::CorruptChunk);}
            let mut text=crate::sign::SignText::default();
            for line in text.sides.iter_mut().flatten(){
                let len=r.u16()? as usize;
                if len>crate::sign::MAX_LINE_BYTES{return Err(SaveError::CorruptChunk);}
                let s=std::str::from_utf8(r.take(len)?).map_err(|_|SaveError::CorruptChunk)?;
                if !crate::sign::valid_line(s){return Err(SaveError::CorruptChunk);}
                *line=s.to_string();
            }
            maps[dim as usize].insert(p,text);
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
        for w in std::iter::once(&mut world).chain(others.iter_mut().map(|d|&mut d.world)){
            // Somente em leitura de mundos com placas; nenhum custo
            // na simulação/mundo legado. Todo bloco tem texto, mesmo vazio.
            let total=w.chunks().flat_map(|c|c.blocks()).filter(|&&b|crate::sign::SignPose::from_id(b).is_some()).count();
            let data=std::mem::take(&mut maps[w.dimension.id()as usize]);
            if total!=data.len()||!w.restore_sign_texts(data){return Err(SaveError::CorruptChunk);}
        }
    }
    if let Some(payload)=style_payload{
        use crate::{sign::SignStyle,dye_palette::DyeColor};
        if sign_payload.is_none()||!payload.starts_with(b"SGS1"){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};
        let n=r.u16()?as usize;if n==0||n>3*crate::sign::MAX_SIGNS||payload.len()!=6+n*20{return Err(SaveError::CorruptChunk);}
        let mut previous=None;
        for _ in 0..n{
            let dim=r.u8()?;let p=IVec3::new(r.i32()?,r.i32()?,r.i32()?);let id=BlockId(r.u16()?);
            let key=(dim,p.x,p.y,p.z);if previous.is_some_and(|old|old>=key){return Err(SaveError::CorruptChunk);}previous=Some(key);
            let waxed=match r.u8()?{0=>false,1=>true,_=>return Err(SaveError::CorruptChunk)};
            let mut styles=[SignStyle::default();2];
            for style in &mut styles{
                style.color=*DyeColor::ALL.get(r.u8()?as usize).ok_or(SaveError::CorruptChunk)?;
                style.glowing=match r.u8()?{0=>false,1=>true,_=>return Err(SaveError::CorruptChunk)};
            }
            if !waxed&&styles==[SignStyle::default();2]{return Err(SaveError::CorruptChunk);}
            let d=Dimension::from_id(dim).ok_or(SaveError::CorruptChunk)?;
            let w=if d==world.dimension{&mut world}else{&mut others.iter_mut().find(|o|o.dimension==d).ok_or(SaveError::CorruptChunk)?.world};
            if w.get_block(p)!=id||!w.restore_sign_style(p,styles,waxed){return Err(SaveError::CorruptChunk);}
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    }
    if let Some(payload)=bee_payload{
        let mut r=Reader{data:payload,at:0};let n=r.u8()?;if n>3{return Err(SaveError::CorruptChunk);}
        let mut seen=[false;3];
        for _ in 0..n{
            let dim=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
            let i=dim.id()as usize;if seen[i]{return Err(SaveError::CorruptChunk);}seen[i]=true;
            let len=r.u32()?as usize;let bytes=r.take(len)?;
            let target=if world.dimension==dim{&mut world}else{&mut others.iter_mut().find(|d|d.dimension==dim).ok_or(SaveError::CorruptChunk)?.world};
            target.bees=crate::bee::decode(bytes,target).ok_or(SaveError::CorruptChunk)?;
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    }
    if let Some(payload)=bee_ages_payload{
        let mut r=Reader{data:payload,at:0};let n=r.u8()?;if n==0||n>3{return Err(SaveError::CorruptChunk);}
        let mut seen=[false;3];
        for _ in 0..n{
            let dim=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
            let i=dim.id()as usize;if seen[i]{return Err(SaveError::CorruptChunk);}seen[i]=true;
            let len=r.u32()?as usize;let bytes=r.take(len)?;
            let target=if world.dimension==dim{&mut world}else{&mut others.iter_mut().find(|d|d.dimension==dim).ok_or(SaveError::CorruptChunk)?.world};
            target.bees.ages=crate::bee::decode_ages(bytes,&target.bees).ok_or(SaveError::CorruptChunk)?;
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    }
    if let Some(payload)=hive_bundle_payload{
        let mut r=Reader{data:payload,at:0};let len=r.u32()?as usize;
        let store=crate::hive_bundle::decode(r.take(len)?).ok_or(SaveError::CorruptChunk)?;
        if let Some(player)=player.as_mut(){player.survival.hive_bundles=store;}
        else if store.has_archive(){return Err(SaveError::CorruptChunk);}
        let n=r.u8()?;if n>3{return Err(SaveError::CorruptChunk);}let mut seen=[false;3];
        for _ in 0..n{
            let dim=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
            let i=dim.id()as usize;if seen[i]{return Err(SaveError::CorruptChunk);}seen[i]=true;
            let target=if world.dimension==dim{&mut world}else{&mut others.iter_mut().find(|d|d.dimension==dim).ok_or(SaveError::CorruptChunk)?.world};
            let count=r.u32()?as usize;if count==0||count>crate::bee::MAX_HIVES{return Err(SaveError::CorruptChunk);}
            for _ in 0..count{
                let pos=IVec3::new(r.i32()?,r.i32()?,r.i32()?);let len=r.u8()?as usize;
                let text=std::str::from_utf8(r.take(len)?).map_err(|_|SaveError::CorruptChunk)?;
                let name=ItemName::new(text).ok_or(SaveError::CorruptChunk)?;
                if name.as_str()!=text||!target.bees.hives.contains_key(&pos)||target.bees.hive_names.insert(pos,name).is_some(){return Err(SaveError::CorruptChunk);}
            }
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    }
    let mut bee_data=false;
    for w in std::iter::once(&world).chain(others.iter().map(|d|&d.world)){
        let mut hives=0usize;
        for &id in w.chunks().flat_map(|c|c.blocks()){
            if crate::bee::HivePose::from_id(id).is_some(){hives+=1;bee_data=true;}
            if matches!(id,crate::block::HONEYCOMB_BLOCK|crate::block::HONEY_BLOCK){bee_data=true;}
        }
        if hives!=w.bees.hives.len()||!w.bees.valid(w){return Err(SaveError::CorruptChunk);}
        bee_data|=!w.bees.bees.is_empty();
    }
    let bee_ids=[crate::item::ITEM_HONEYCOMB,crate::item::ITEM_HONEY_BOTTLE,crate::item::ITEM_BEE_NEST,crate::item::ITEM_BEEHIVE,crate::item::ITEM_HONEYCOMB_BLOCK,crate::item::ITEM_HONEY_BLOCK];
    let bee_items=bee_ids.into_iter().any(|item|player_save_has_item(player.as_ref(),item)
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|w.item_frames().iter().any(|f|saved_item_matches(f.content,item)))
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))
        ||active_frame_slots.has_item(&world,item)||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,item)));
    if bee_version!=(bee_data||bee_items){return Err(SaveError::CorruptChunk);}
    let observer_item=crate::item::ITEM_OBSERVER;
    let observer_inventory=player_save_has_item(player.as_ref(),observer_item)
        ||tech_references_item(&tech,observer_item)
        ||others.iter().any(|d|tech_references_item(&d.tech,observer_item))
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,observer_item)))
        ||active_frame_slots.has_item(&world,observer_item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,
            anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,observer_item))
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,observer_item)));
    if observer_payload.is_some()!=(observer_inventory||chunk_features&SAVE_FEATURE_OBSERVER!=0){return Err(SaveError::CorruptChunk);}
    if let Some(payload)=observer_payload{
        if !payload.starts_with(OBSERVER_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};let count=r.u32()? as usize;
        if count>crate::observer::MAX_RECORDS||payload.len()!=8+19*count{return Err(SaveError::CorruptChunk);}
        let mut previous=None;
        for _ in 0..count{
            let dim=r.u8()?;let x=r.i32()?;let y=r.i32()?;let z=r.i32()?;
            let id=BlockId(r.u16()?);let left=r.u32()?;
            let key=(dim,x,y,z);
            if previous.is_some_and(|last|last>=key){return Err(SaveError::CorruptChunk);}previous=Some(key);
            let d=Dimension::from_id(dim).ok_or(SaveError::CorruptChunk)?;
            let p=IVec3::new(x,y,z);
            let dest=if d==world.dimension{&mut world}else{&mut others.iter_mut().find(|o|o.dimension==d).ok_or(SaveError::CorruptChunk)?.world};
            if !dest.is_resident(p)||dest.get_block(p)!=id||crate::observer::state(id).is_none()||!dest.observers.restore(p,left){return Err(SaveError::CorruptChunk);}
        }
        for w in std::iter::once(&world).chain(others.iter().map(|d|&d.world)){
            if !w.observers.valid(|p|w.get_block(p)){return Err(SaveError::CorruptChunk);}
        }
    }
    if let Some(payload)=restock_payload{
        use crate::village_restock::{DailyRestock,DayStamp};
        if !payload.starts_with(VILLAGER_RESTOCK_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};
        if r.u8()?!=1||r.u8()?!=Dimension::Overworld.id(){return Err(SaveError::CorruptChunk);}
        let clock=DayStamp::new(r.u64()?,r.f32()?).ok_or(SaveError::CorruptChunk)?;
        let (surface,mobs)=if world.dimension==Dimension::Overworld{(&mut world,&mut village_mobs)}
        else{let d=others.iter_mut().find(|d|d.dimension==Dimension::Overworld).ok_or(SaveError::CorruptChunk)?;
            (&mut d.world,&mut d.village_mobs)};
        let count=r.u32()? as usize;
        if count>mobs.len()||payload.len()!=22usize.checked_add(17usize.checked_mul(count).ok_or(SaveError::CorruptChunk)?).ok_or(SaveError::CorruptChunk)?{
            return Err(SaveError::CorruptChunk);
        }
        let mut map=HashMap::new();
        for (i,m) in mobs.iter().enumerate(){
            if let Some(v)=m.villager{
                if m.kind!=MobKind::Villager||!(0.0..=crate::village::RESTOCK_SECS).contains(&v.restock_timer)
                    ||map.insert(m.id,i).is_some(){return Err(SaveError::CorruptChunk);}
            }
        }
        let mut previous=None;
        for _ in 0..count{
            let id=r.u64()?;let d=DailyRestock{day:r.u64()?,count:r.u8()?};
            if previous.is_some_and(|p|p>=id)||!d.valid_at(clock.day){return Err(SaveError::CorruptChunk);}
            previous=Some(id);
            let i=*map.get(&id).ok_or(SaveError::CorruptChunk)?;
            mobs[i].villager.as_mut().ok_or(SaveError::CorruptChunk)?.daily_restock=Some(d);
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
        surface.restock_clock=Some(clock);
    }
    let painting_item=crate::item::ITEM_PAINTING;
    let painting_inventory=player_save_has_item(player.as_ref(),painting_item)
        ||tech_references_item(&tech,painting_item)
        ||others.iter().any(|d|tech_references_item(&d.tech,painting_item))
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,painting_item)))
        ||active_frame_slots.has_item(&world,painting_item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,
            anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,painting_item))
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|
            w.item_frames().iter().any(|f|saved_item_matches(f.content,painting_item)));
    let mut count=0;
    if let Some(payload)=painting_payload{
        if !payload.starts_with(PAINTING_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:4};
        count=r.u32()? as usize;
        if count>3*crate::painting::MAX_PAINTINGS{return Err(SaveError::CorruptChunk);}
        let mut maps:[Vec<crate::painting::Painting>;3]=Default::default();
        let mut previous=None;
        for _ in 0..count{
            let dim=r.u8()?;let x=r.i32()?;let y=r.i32()?;let z=r.i32()?;
            let facing=r.u8()?;let width=r.u8()?;let height=r.u8()?;let len=r.u8()? as usize;
            if len==0||len>crate::painting::MAX_PAINTING_ID{return Err(SaveError::CorruptChunk);}
            let variant=std::str::from_utf8(r.take(len)?).map_err(|_|SaveError::CorruptChunk)?.to_owned();
            let d=Dimension::from_id(dim).ok_or(SaveError::CorruptChunk)?;
            if d!=world.dimension&&!others.iter().any(|o|o.dimension==d){return Err(SaveError::CorruptChunk);}
            let key=(dim,x,y,z,facing);
            if previous.is_some_and(|last|last>=key){return Err(SaveError::CorruptChunk);}
            previous=Some(key);
            maps[dim as usize].push(crate::painting::Painting{at:IVec3::new(x,y,z),facing,variant,width,height});
        }
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
        for w in std::iter::once(&mut world).chain(others.iter_mut().map(|d|&mut d.world)){
            if !w.restore_paintings(std::mem::take(&mut maps[w.dimension.id() as usize])){return Err(SaveError::CorruptChunk);}
        }
    }
    if painting_payload.is_some()!=(painting_inventory||count>0){return Err(SaveError::CorruptChunk);}
    let honey=crate::item::ITEM_HONEY_BLOCK;
    let honey_world=|w:&World|world_references_honey_block(w)
        ||w.item_frames().iter().any(|f|saved_item_matches(f.content,honey))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==honey));
    let honey_refs=player_save_has_item(player.as_ref(),honey)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,honey)))
        ||active_frame_slots.has_item(&world,honey)||honey_world(&world)||tech_references_item(&tech,honey)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,honey)
            ||honey_world(&d.world)||tech_references_item(&d.tech,honey));
    if honey_version!=honey_refs{return Err(SaveError::CorruptChunk);}
    let chain=crate::item::ITEM_CHAIN;
    let chain_world=|w:&World|world_references_chain(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,chain))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==chain));
    let chain_refs=player_save_has_item(player.as_ref(),chain)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,chain)))
        ||active_frame_slots.has_item(&world,chain)||chain_world(&world)||tech_references_item(&tech,chain)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,chain)
            ||chain_world(&d.world)||tech_references_item(&d.tech,chain));
    if chain_version!=chain_refs{return Err(SaveError::CorruptChunk);}
    let oak=crate::item::ITEM_STRIPPED_OAK_LOG;
    let oak_world=|w:&World|world_references_axial_oak(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,oak))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==oak));
    let oak_refs=player_save_has_item(player.as_ref(),oak)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,oak)))
        ||active_frame_slots.has_item(&world,oak)||oak_world(&world)||tech_references_item(&tech,oak)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,oak)
            ||oak_world(&d.world)||tech_references_item(&d.tech,oak));
    if oak_version!=oak_refs{return Err(SaveError::CorruptChunk);}
    let hanging=crate::item::ITEM_OAK_HANGING_SIGN;
    let hanging_world=|w:&World|w.sign_texts().keys().any(|&p|crate::hanging_sign::HangingPose::from_raw(w.get_block(p).0).is_some())
        ||w.item_frames().iter().any(|f|saved_item_matches(f.content,hanging))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==hanging));
    let hanging_refs=player_save_has_item(player.as_ref(),hanging)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,hanging)))
        ||active_frame_slots.has_item(&world,hanging)||hanging_world(&world)||tech_references_item(&tech,hanging)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,hanging)
            ||hanging_world(&d.world)||tech_references_item(&d.tech,hanging));
    if hanging_version!=hanging_refs{return Err(SaveError::CorruptChunk);}

    if let Some(payload)=stand_payload.filter(|p|!p.is_empty()){
        if !payload.starts_with(ARMOR_STAND_ARCHIVE){return Err(SaveError::CorruptChunk);}
        let mut r=Reader{data:payload,at:0};read_armor_stands(&mut r,&mut world,&mut others)?;
        if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    }
    let stand_item=crate::item::ITEM_ARMOR_STAND;
    let contains_stand=|w:&World|!w.armor_stands().is_empty()||w.item_frames().iter().any(|f|saved_item_matches(f.content,stand_item))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==stand_item));
    let stand_refs=player_save_has_item(player.as_ref(),stand_item)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,stand_item)))
        ||active_frame_slots.has_item(&world,stand_item)||contains_stand(&world)||tech_references_item(&tech,stand_item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,stand_item)
            ||contains_stand(&d.world)||tech_references_item(&d.tech,stand_item));
    if stand_payload.is_some()!=stand_refs{return Err(SaveError::CorruptChunk);}
    let clay_ids=[crate::item::ITEM_FLOWER_POT,crate::item::ITEM_BRICK,crate::item::ITEM_CLAY_BALL,crate::item::ITEM_CLAY];
    let contains=|w:&World,item|w.item_frames().iter().any(|f|saved_item_matches(f.content,item))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==item));
    let clay_refs=clay_ids.into_iter().any(|item|player_save_has_item(player.as_ref(),item)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))
        ||active_frame_slots.has_item(&world,item)||contains(&world,item)||tech_references_item(&tech,item)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,item)
            ||contains(&d.world,item)||tech_references_item(&d.tech,item)))
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(world_references_clay_pots);
    if clay_version!=clay_refs{return Err(SaveError::CorruptChunk);}
    let barrel=crate::item::ITEM_BARREL;
    let barrel_world=|w:&World|world_references_barrel(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,barrel))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==barrel));
    let barrel_refs=player_save_has_item(player.as_ref(),barrel)||active_frame_slots.has_item(&world,barrel)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,barrel)))
        ||barrel_world(&world)||tech_references_item(&tech,barrel)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,barrel)
            ||barrel_world(&d.world)||tech_references_item(&d.tech,barrel));
    if barrel_version!=barrel_refs{return Err(SaveError::CorruptChunk);}
    let note=crate::item::ITEM_NOTE_BLOCK;
    let note_world=|w:&World|world_references_note_block(w)||w.item_frames().iter().any(|f|saved_item_matches(f.content,note))
        ||w.campfire_records().iter().any(|c|c.slots.iter().flatten().any(|s|s.input.item==note));
    let note_refs=player_save_has_item(player.as_ref(),note)||active_frame_slots.has_item(&world,note)
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,note)))
        ||note_world(&world)||tech_references_item(&tech,note)
        ||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,note)
            ||note_world(&d.world)||tech_references_item(&d.tech,note));
    if note_version!=note_refs{return Err(SaveError::CorruptChunk);}
    let dispenser_item=[crate::item::ITEM_DROPPER,crate::item::ITEM_DISPENSER].into_iter().any(|item|
        player_save_has_item(player.as_ref(),item)||tech_references_item(&tech,item)
        ||others.iter().any(|d|tech_references_item(&d.tech,item))
        ||player.as_ref().and_then(|p|p.survival.ender_storage()).is_some_and(|c|c.slots.iter().any(|&s|saved_item_matches(s,item)))
        ||active_frame_slots.has_item(&world,item)||others.iter().any(|d|VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)}.has_item(&d.world,item))
        ||std::iter::once(&world).chain(others.iter().map(|d|&d.world)).any(|w|w.item_frames().iter().any(|f|saved_item_matches(f.content,item))));
    if dispenser_payload.is_some()!=(dispenser_item||chunk_features&SAVE_FEATURE_DISPENSER!=0){return Err(SaveError::CorruptChunk);}
    let result=SaveGame {
        base_seed,
        dimension,
        world,
        player,
        furnaces,
        chests,
        button_timers,
        enchanting,
        anvils,
        tech,
        village_state,
        village_mobs,
        endgame,
        structures,
        brewing,
        wither,
        beacons,
        weather,
        ecossistema,
        versao: outermost_version,
        recipe_discovery,
        others,
    };
    validate_hive_bundle_game(&result,None)?;
    let any_bundle_data=result.player.as_ref().is_some_and(|p|p.survival.hive_bundles.has_archive())
        ||std::iter::once(&result.world).chain(result.others.iter().map(|d|&d.world)).any(|w|!w.bees.hive_names.is_empty());
    if hive_bundle_version!=any_bundle_data{return Err(SaveError::CorruptChunk);}
    Ok(result)
}

fn read_chunks_into(r: &mut Reader, world: &mut World, version: u32) -> Result<u16, SaveError> {
    let mut chunk_features = 0;
    let chunk_count = r.u32()?;
    // Volume esperado do RLE conforme a versão: v16 já guarda o
    // chunk alto (65536); v15 ou menos guardava o baixo (32768) e
    // migra na conversão abaixo.
    let expected_volume = if version >= 16 {
        Chunk::volume()
    } else {
        LEGACY_CHUNK_VOLUME
    };

    for _ in 0..chunk_count {
        let pos = ChunkPos::new(r.i32()?, r.i32()?);
        let run_count = r.u32()?;
        let mut blocks: Vec<BlockId> = Vec::with_capacity(expected_volume);
        for _ in 0..run_count {
            let count = r.u32()? as usize;
            let id = BlockId(r.u16()?);
            if (3641..=3671).contains(&id.0)&&!cfg!(feature="qa-vine-native"){return Err(SaveError::CorruptChunk);}
            if id.0==3690&&!cfg!(feature="qa-lily-pad"){return Err(SaveError::CorruptChunk);}
            if (3710..=3779).contains(&id.0){
                #[cfg(feature="qa-end-chorus-runtime")]
                let allowed=crate::end_chorus_java_qa::state_id::private_read()&&world.dimension==Dimension::Final;
                #[cfg(not(feature="qa-end-chorus-runtime"))]
                let allowed=false;
                if !allowed{return Err(SaveError::CorruptChunk);}
            }
            if (4194..=4197).contains(&id.0)&&!cfg!(feature="qa-stonecutter-native"){return Err(SaveError::CorruptChunk);}
            if (4200..=4202).contains(&id.0)&&!cfg!(feature="qa-hay-native"){return Err(SaveError::CorruptChunk);}
            if (4204..=4205).contains(&id.0)&&!mycelium_positive_read_allowed(){return Err(SaveError::CorruptChunk);}
            if id.0==4203{
                #[cfg(feature="qa-spawn-egg-spawner-profile")] let allowed=egg_spawner_profile::decoding_inner()&&world.dimension==Dimension::Overworld&&world.seed==spawn_egg_profile::SEED;
                #[cfg(not(feature="qa-spawn-egg-spawner-profile"))] let allowed=false;
                if !allowed{return Err(SaveError::CorruptChunk);}
            }
            if (4190..=4193).contains(&id.0){
                #[cfg(feature="qa-common-hopper-oriented-block")]
                let allowed=common_hopper_profile::decoding_inner();
                #[cfg(not(feature="qa-common-hopper-oriented-block"))]
                let allowed=false;
                if !allowed{return Err(SaveError::CorruptChunk);}
            }
            if (3800..=4055).contains(&id.0){
                #[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))]
                let allowed=crate::chiseled_bookshelf_app_carrier::private_read();
                #[cfg(not(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime")))]
                let allowed=false;
                if !allowed{return Err(SaveError::CorruptChunk);}
            }
            if (3700..=3703).contains(&id.0){
                #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
                let permitted=crate::stonecutter_station_qa::private_read();
                #[cfg(not(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime"))))]
                let permitted=false;
                if !permitted{return Err(SaveError::CorruptChunk);}
            }
            let id = if id == crate::block::STONE_PLATE_ON { crate::block::STONE_PLATE_OFF } else if id == crate::jardim_palido::PLATE_ON { crate::jardim_palido::PLATE_OFF } else { id };
            if count != 0 {chunk_features |= save_feature_bits(id.0);}
            if blocks.len() + count > expected_volume {
                return Err(SaveError::CorruptChunk);
            }
            blocks.extend(std::iter::repeat_n(id, count));
        }
        if blocks.len() != expected_volume {
            return Err(SaveError::CorruptChunk);
        }
        let chunk = if version >= 16 {
            Chunk::from_blocks(pos, blocks).ok_or(SaveError::CorruptChunk)?
        } else {
            // Migração: o conteúdo antigo pousa em y96..223. No
            // mundo principal o subsolo y0..95 vem de um chunk
            // gerado agora da seed desta dimensão (world.seed já é
            // a seed derivada da dimensão); infernal/final nascem
            // com ar embaixo. O chunk continua "editado", então o
            // subsolo gerado fica gravado no próximo save e não
            // regenera diferente depois.
            let generated = if world.dimension == Dimension::Overworld {
                Some(crate::generation::generate_chunk(world.seed, pos))
            } else {
                None
            };
            let migrated = migrate_legacy_chunk_blocks(
                &blocks,
                world.dimension,
                generated.as_ref().map(|chunk| chunk.blocks()),
            )
            .ok_or(SaveError::CorruptChunk)?;
            if migrated.len() == Chunk::volume() {
                Chunk::from_blocks(pos, migrated).ok_or(SaveError::CorruptChunk)?
            } else {
                // Transitório de integração: enquanto a frente
                // principal não sobe WORLD_HEIGHT para 256, o
                // Chunk ainda tem o volume antigo e não cabe o
                // migrado inteiro. Monta pelo que cabe (o subsolo
                // e a parte baixa do conteúdo deslocado) em vez de
                // recusar o save; com a altura nova este ramo some
                // sozinho, porque os volumes passam a coincidir.
                let mut chunk = Chunk::new(pos);
                for (index, block) in migrated.iter().enumerate() {
                    let y = (index / (16 * 16)) as i32;
                    let z = ((index / 16) % 16) as i32;
                    let x = (index % 16) as i32;
                    chunk.set(x, y, z, *block);
                }
                chunk.edited = true;
                chunk
            }
        };
        world.insert_chunk(chunk);
    }

    Ok(chunk_features)
}

#[allow(clippy::type_complexity)]
fn read_extras(
    r: &mut Reader,
    version: u32,
) -> Result<
    (
        HashMap<IVec3, FurnaceState>,
        HashMap<IVec3, ChestState>,
        HashMap<IVec3, f32>,
        HashMap<IVec3, EnchantingState>,
        HashMap<IVec3, AnvilState>,
        TechState,
        VillageState,
        Vec<Mob>,
        EndgameState,
        StructureState,
        HashMap<IVec3, BrewingStandState>,
        Option<crate::wither::WitherBoss>,
        HashMap<IVec3, crate::beacon::BeaconState>,
    ),
    SaveError,
> {
// Migração v16: toda posição Y lida aqui sobe +96 vindo de save
// antigo (r.ivec3(dy) / r.vec3_pos(dy)); velocidades e demais
// escalares leem crus. Auditoria das posições desta função:
// fornalhas, baús, botões, mesas, bigornas, máquinas, conduítes,
// drives, interfaces, CPUs, terminais, nós cinéticos, baús de vila
// entregues, aldeão/golem (pos, home_center, home, bed,
// workstation, village_center), dragão (pos), baús de estrutura
// entregues, suportes de poções, wither (pos) e faróis.
let dy = migration_dy(version);
// Fornalhas: só na v3; v1/v2 voltam sem nenhuma.
let mut furnaces = HashMap::new();
if version >= 3 {
    let count = r.u32()?;
    for _ in 0..count {
        let pos = r.ivec3(dy)?;
        let mut slots = [None, None, None];
        for slot in slots.iter_mut() {
            *slot = r.slot(version)?;
        }
        furnaces.insert(
            pos,
            FurnaceState {
                input: slots[0],
                fuel: slots[1],
                output: slots[2],
                burn_remaining: r.f32()?,
                burn_total: r.f32()?,
                cook_progress: r.f32()?,
                xp_pending: r.f32()?,
            },
        );
    }
}
// Baús e botões: só na v4; saves antigos voltam vazios.
let mut chests = HashMap::new();
let mut button_timers = HashMap::new();
if version >= 4 {
    let count = r.u32()?;
    for _ in 0..count {
        let pos = r.ivec3(dy)?;
        let mut chest = ChestState::new();
        for slot in chest.slots.iter_mut() {
            *slot = r.slot(version)?;
        }
        chests.insert(pos, chest);
    }
    let count = r.u32()?;
    for _ in 0..count {
        let pos = r.ivec3(dy)?;
        let left = r.f32()?;
        if left > 0.0 {
            button_timers.insert(pos, left);
        }
    }
}
// Mesas e bigornas: só na v5.
let mut enchanting = HashMap::new();
let mut anvils = HashMap::new();
if version >= 5 {
    let count = r.u32()?;
    for _ in 0..count {
        let pos = r.ivec3(dy)?;
        let item = r.slot(version)?;
        let lapis = r.slot(version)?;
        enchanting.insert(pos, EnchantingState { item, lapis });
    }
    let count = r.u32()?;
    for _ in 0..count {
        let pos = r.ivec3(dy)?;
        let left = r.slot(version)?;
        let right = r.slot(version)?;
        let rename_len = r.u8()? as usize;
        let rename = String::from_utf8_lossy(r.take(rename_len)?).into_owned();
        anvils.insert(pos, AnvilState { left, right, rename });
    }
}
// Tech unificada: só na v7; save antigo nasce vazia.
let mut tech = TechState::new();
if version >= 7 {
    let count = r.u32()?;
    for _ in 0..count {
        let pos = r.ivec3(dy)?;
        let kind = match r.u8()? {
            0 => MachineKind::Generator,
            1 => MachineKind::Battery,
            2 => MachineKind::Crusher,
            3 => MachineKind::ElectricFurnace,
            4 => MachineKind::Compressor,
            5 => MachineKind::StorageController,
            _ => return Err(SaveError::CorruptChunk),
        };
        let tier = VoltageTier::from_u8(r.u8()?);
        let input = r.slot(version)?;
        let fuel = r.slot(version)?;
        let output = r.slot(version)?;
        let mut machine = MachineState::new(kind, tier);
        machine.input = input;
        machine.fuel = fuel;
        machine.output = output;
        machine.energy = r.u64()?;
        machine.progress_ticks = r.u32()?;
        machine.burn_remaining_ticks = r.u32()?;
        machine.burn_total_ticks = r.u32()?;
        machine.fuse_burned = r.u8()? != 0;
        tech.machines.insert(pos, machine);
    }
    let count = r.u32()?;
    for _ in 0..count {
        let pos = r.ivec3(dy)?;
        let mut conduit = ConduitState::new();
        for face in conduit.faces.iter_mut() {
            *face = FaceConfig {
                mode: FaceMode::from_u8(r.u8()?),
                filter: match r.u16()? {
                    0 => None,
                    id => Some(ItemId(id)),
                },
            };
        }
        conduit.item_buffer = r.slot(version)?;
        let fluid_kind = r.u8()?;
        let fluid_amount = r.u32()?;
        conduit.fluid_buffer = match fluid_kind {
            1 => Some((FluidKind::Water, fluid_amount)),
            2 => Some((FluidKind::Lava, fluid_amount)),
            _ => None,
        };
        conduit.item_cooldown = r.u32()?;
        tech.conduits.insert(pos, conduit);
    }
}

    // Armazenamento digital: só na v8; save antigo nasce vazio.
    if version >= 8 {
        let count = r.u32()?;
        for _ in 0..count {
            let pos = r.ivec3(dy)?;
            let mut drive = DriveState::new();
            let cells = r.u8()?;
            for _ in 0..cells {
                let mut cell = StorageCell::new(r.u8()?);
                let entries = r.u32()?;
                for _ in 0..entries {
                    let item = ItemId(r.u16()?);
                    let amount = r.u32()?;
                    if !item.is_none() && amount > 0 {
                        cell.contents.insert(item, amount);
                    }
                }
                drive.cells.push(cell);
            }
            tech.digital.drives.insert(pos, drive);
        }
        let count = r.u32()?;
        for _ in 0..count {
            let pos = r.ivec3(dy)?;
            let mode = InterfaceMode::from_u8(r.u8()?);
            let filter = match r.u16()? {
                0 => None,
                id => Some(ItemId(id)),
            };
            let cooldown = r.u32()?;
            let buffer = r.slot(version)?;
            tech.digital.interfaces.insert(
                pos,
                InterfaceState { mode, filter, cooldown, buffer },
            );
        }
        let count = r.u32()?;
        for _ in 0..count {
            let pos = r.ivec3(dy)?;
            let mut cpu = CpuState::new();
            let patterns = r.u8()?;
            for _ in 0..patterns {
                cpu.patterns.push(r.pattern(version)?);
            }
            if r.u8()? != 0 {
                let output = ItemId(r.u16()?);
                let output_count = r.u8()?;
                let batches_left = r.u32()?;
                let progress_ticks = r.u32()?;
                let inputs = r.amounts()?;
                let reserved = r.amounts()?;
                let output_buffer = if r.u8()? != 0 {
                    Some((ItemId(r.u16()?), r.u32()?))
                } else {
                    None
                };
                let missing = r.amounts()?;
                // v9: etapas do plano recursivo. v8 ou menos: o
                // trabalho era de um nível só e vira etapa única,
                // com saída/ingredientes resgatados como no padrão.
                let (output, inputs, steps) = if version >= 9 {
                    let step_count = r.u8()?;
                    let mut steps = Vec::new();
                    for _ in 0..step_count {
                        let step_output = ItemId(r.u16()?);
                        let step_output_count = r.u8()?;
                        let step_batches = r.u32()?;
                        let step_progress = r.u32()?;
                        let step_inputs = r.amounts()?;
                        let step_reserved = r.amounts()?;
                        let step_buffer = if r.u8()? != 0 {
                            Some((ItemId(r.u16()?), r.u32()?))
                        } else {
                            None
                        };
                        steps.push(CraftStep {
                            output: step_output,
                            output_count: step_output_count,
                            inputs: step_inputs,
                            batches_left: step_batches,
                            progress_ticks: step_progress,
                            reserved: step_reserved,
                            output_buffer: step_buffer,
                        });
                    }
                    (output, inputs, steps)
                } else {
                    let migrated = migrate_legacy_pattern(
                        version,
                        Pattern { output, output_count, inputs: inputs.clone() },
                    );
                    let steps = if batches_left > 0 || output_buffer.is_some() {
                        vec![CraftStep {
                            output: migrated.output,
                            output_count,
                            inputs: migrated.inputs.clone(),
                            batches_left,
                            progress_ticks,
                            reserved: reserved.clone(),
                            output_buffer,
                        }]
                    } else {
                        Vec::new()
                    };
                    (migrated.output, migrated.inputs, steps)
                };
                let mut job = CraftJob {
                    output,
                    output_count,
                    inputs,
                    batches_left,
                    progress_ticks,
                    reserved,
                    output_buffer,
                    missing,
                    steps,
                };
                job.sync_mirror();
                cpu.job = Some(job);
            }
            tech.digital.cpus.insert(pos, cpu);
        }
        let count = r.u32()?;
        for _ in 0..count {
            let pos = r.ivec3(dy)?;
            tech.digital.terminals.insert(pos);
        }
    }
    // Cinética própria: só na v10; save antigo nasce vazia.
    if version >= 10 {
        let count = r.u32()?;
        for _ in 0..count {
            let pos = r.ivec3(dy)?;
            let mut node = KineticNodeState::default();
            node.crank_ticks = r.u32()?;
            node.input = r.slot(version)?;
            node.output = r.slot(version)?;
            node.progress_ticks = r.f32()?;
            node.progress_item = match r.u16()? {
                0 => None,
                id => Some(ItemId(id)),
            };
            let belt_count = r.u8()?;
            for _ in 0..belt_count {
                if let Some(stack) = r.slot(version)? {
                    let progress = r.f32()?;
                    node.belt_items.push(BeltItem {
                        stack,
                        progress: progress.clamp(0.0, 0.99),
                    });
                } else {
                    let _ = r.f32()?;
                }
            }
            node.hopper_buffer = r.slot(version)?;
            node.hopper_cooldown = r.u32()?;
            node.angle = r.f32()?;
            tech.kinetic.nodes.insert(pos, node);
        }
    }
    // Vila/aldeões: só na v11; save antigo nasce sem população (a vila
    // materializa quando o jogador chegar perto).
    let mut village_state = VillageState::default();
    let mut village_mobs: Vec<Mob> = Vec::new();
    if version >= 11 {
        let count = r.u32()?;
        for _ in 0..count {
            let rx = r.i32()?;
            let rz = r.i32()?;
            let index = r.u8()?;
            village_state.spawned.insert((rx, rz, index));
        }
        let count = r.u32()?;
        for _ in 0..count {
            village_state
                .claimed_chests
                .insert(r.ivec3(dy)?);
        }
        let count = r.u32()?;
        for _ in 0..count {
            let kind = if r.u8()? == 1 { MobKind::Golem } else { MobKind::Villager };
            let id = r.u64()?;
            let pos = r.vec3_pos(dy)?;
            let vel = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
            let yaw = r.f32()?;
            let health = r.f32()?;
            let home_center = if r.u8()? != 0 {
                Some(r.ivec3(dy)?)
            } else {
                None
            };
            let mut mob = Mob::new(kind, pos, id);
            mob.id = id;
            mob.vel = vel;
            mob.yaw = yaw;
            mob.health = health;
            mob.home_center = home_center;
            if kind == MobKind::Villager {
                let profession = match r.u8()? {
                    0 => None,
                    n => Profession::from_id(n - 1),
                };
                let level = r.u8()?.clamp(1, 5);
                let xp = r.u32()?;
                let mut positions = [IVec3::new(0, 0, 0); 4];
                for slot in positions.iter_mut() {
                    *slot = r.ivec3(dy)?;
                }
                let mut uses = [0u8; OFFERS_PER_PROFESSION];
                for slot in uses.iter_mut() {
                    *slot = r.u8()?;
                }
                let restock_timer = r.f32()?;
                mob.villager = Some(VillagerData {
                    profession,
                    level,
                    xp,
                    home: positions[0],
                    bed: positions[1],
                    workstation: positions[2],
                    village_center: positions[3],
                    uses,
                    restock_timer,
                    daily_restock: None,
                    target: None,
                    poi: None,
                    poi_timer: 0.0,
                    claim_timer:0.0,
                    poi_route:None,
                    poi_route_retry:0.,
                });
            }
            if mob.health > 0.0 {
                village_mobs.push(mob);
            }
        }
    }
    // Progressão final: só na v12; save antigo nasce com chefe vivo.
    let mut endgame = EndgameState::default();
    if version >= 12 {
        endgame.boss_defeated = r.u8()? != 0;
        endgame.exit_portal_built = r.u8()? != 0;
        endgame.crystal_mask = r.u16()?;
        if r.u8()? != 0 {
            let health = r.f32()?;
            let pos = r.vec3_pos(dy)?;
            let vel = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
            let yaw = r.f32()?;
            let phase_timer = r.f32()?;
            let angle = r.f32()?;
            let phase = DragonPhase::from_id(r.u8()?);
            if health > 0.0 && !endgame.boss_defeated {
                let mut boss = DragonBoss::new();
                boss.health = health;
                boss.pos = pos;
                boss.vel = vel;
                boss.yaw = yaw;
                boss.phase_timer = phase_timer;
                boss.angle = angle;
                boss.phase = phase;
                endgame.boss = Some(boss);
            }
        }
    }
    // Baús de estrutura entregues: só na v13.
    let mut structures = StructureState::default();
    if version >= 13 {
        let count = r.u32()?;
        for _ in 0..count {
            structures
                .delivered
                .insert(r.ivec3(dy)?);
        }
    }
    // Suportes de poções: só na v14; save antigo nasce sem nenhum
    // (o bloco colocado continua lá, o conteúdo é que não existia).
    let mut brewing = HashMap::new();
    if version >= 14 {
        let count = r.u32()?;
        for _ in 0..count {
            let pos = r.ivec3(dy)?;
            let ingredient = r.slot(version)?;
            let fuel = r.slot(version)?;
            let mut bottles = [None, None, None];
            for bottle in bottles.iter_mut() {
                *bottle = r.slot(version)?;
            }
            let fuel_charges = r.u8()?;
            let brew_remaining = r.f32()?;
            brewing.insert(
                pos,
                BrewingStandState {
                    ingredient,
                    fuel,
                    bottles,
                    fuel_charges,
                    brew_remaining: brew_remaining.clamp(0.0, crate::alchemy::BREW_SECS),
                    brewing_ingredient: if brew_remaining > 0.0 {
                        ingredient.map(|stack| stack.item)
                    } else {
                        None
                    },
                },
            );
        }
    }
    // Chefe wither e faróis: só na v15; save antigo nasce sem chefe
    // e com farol sem efeito escolhido.
    let mut wither = None;
    let mut beacons = HashMap::new();
    if version >= 15 {
        if r.u8()? == 1 {
            let health = r.f32()?;
            let pos = r.vec3_pos(dy)?;
            let vel = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
            let yaw = r.f32()?;
            let charge_timer = r.f32()?;
            if health > 0.0 {
                let mut boss = crate::wither::WitherBoss::new(pos);
                boss.health = health.min(crate::wither::WITHER_MAX_HEALTH);
                boss.vel = vel;
                boss.yaw = yaw;
                boss.charge_timer = charge_timer.clamp(0.0, crate::wither::WITHER_CHARGE_SECS);
                wither = Some(boss);
            }
        }
        let count = r.u32()?;
        for _ in 0..count {
            let pos = r.ivec3(dy)?;
            let effect_id = r.u8()?;
            let secondary_regen = r.u8()? == 1;
            beacons.insert(
                pos,
                crate::beacon::BeaconState {
                    effect: if effect_id == 255 {
                        None
                    } else {
                        EffectKind::from_id(effect_id)
                    },
                    secondary_regen,
                    #[cfg(feature="experimental-beacon-parity")]
                    explicit_secondary:None,
                },
            );
        }
    }
    Ok((
        furnaces,
        chests,
        button_timers,
        enchanting,
        anvils,
        tech,
        village_state,
        village_mobs,
        endgame,
        structures,
        brewing,
        wither,
        beacons,
    ))
}

/// Preserva a primeira cópia útil de cada formato anterior, sem sobrescrever.
pub fn version_backup_path(path: &Path, version: u32) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".v{version}.bak"));
    name.into()
}

// Decodifica so para validar; fora de checked_save_write para o frame
// dele nao somar um slot de SaveGame por envelope checado em debug.
#[inline(never)]
fn validate_save_bytes(bytes:&[u8])->Result<(),SaveError>{game_from_bytes(bytes)?;Ok(())}

fn checked_save_write(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    #[cfg(feature="qa-goat-ram-memory-profile")] if save_version_of(bytes)==Some(goat_ram_memory_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-ocelot-breed-profile")] if save_version_of(bytes)==Some(ocelot_breed_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-ocelot-profile")] if save_version_of(bytes)==Some(ocelot_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-goat-cooldown-profile")] if save_version_of(bytes)==Some(goat_cooldown_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-parrot-shoulder-profile")] if save_version_of(bytes)==Some(parrot_shoulder_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-armadillo-scute-archive")] if save_version_of(bytes)==Some(armadillo_scute_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-parrot-archive")] if save_version_of(bytes)==Some(parrot_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-contact-hostile-archive")] if save_version_of(bytes)==Some(contact_hostile_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-slime-origin-native")] if save_version_of(bytes)==Some(slime_origin_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-slime-occupation-native")] if save_version_of(bytes)==Some(occupation_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-hut-cat-native")] if save_version_of(bytes)==Some(hut_cat_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-native-world-clock")] if save_version_of(bytes)==Some(native_clock_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-horse-life-native")] if save_version_of(bytes)==Some(horse_life_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-equine-cargo-profile")] if save_version_of(bytes)==Some(equine_cargo_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-skeleton-egg-app")] if save_version_of(bytes)==Some(equine_egg_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-skeleton-trap-profile")] if save_version_of(bytes)==Some(skeleton_trap_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-skeleton-trap-gear-profile")] if save_version_of(bytes)==Some(skeleton_gear_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-skeleton-trap-arrow-profile")] if save_version_of(bytes)==Some(skeleton_arrow_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-skeleton-trap-items")] if save_version_of(bytes)==Some(skeleton_item_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-spawn-egg-profile")] if save_version_of(bytes)==Some(spawn_egg_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if save_version_of(bytes)==Some(egg_spawner_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-mycelium-native")] if save_version_of(bytes)==Some(mycelium_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-skeleton-trap-player-bow")] if save_version_of(bytes)==Some(player_gear_arrow_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if save_version_of(bytes)==Some(embedded_arrow_profile::VERSION){validate_save_bytes(bytes)?;}
    if save_version_of(bytes)==Some(brasa::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-creeper-archive-native")] if save_version_of(bytes)==Some(creeper_native_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-creeper-egg-direct")] if save_version_of(bytes)==Some(creeper_egg_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-creeper-ignite-archive")] if save_version_of(bytes)==Some(creeper_ignite_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-endermite-ordinary")] if save_version_of(bytes)==Some(endermite_ordinary_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-pearl-end-transit-native")] if save_version_of(bytes)==Some(pearl_transit_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-pearl-ordinary-archive")] if save_version_of(bytes)==Some(pearl_ordinary_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-aldeia")] if save_version_of(bytes)==Some(aldeia::VERSAO){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-masmorra")] if save_version_of(bytes)==Some(masmorra::VERSAO){validate_save_bytes(bytes)?;}
    #[cfg(feature="qa-tridente")] if save_version_of(bytes)==Some(tridente::VERSAO){validate_save_bytes(bytes)?;}
    if crate::block::qa_redstone_block_enabled()&&save_version_of(bytes)==Some(redstone_block_profile::VERSION){validate_save_bytes(bytes)?;}
    #[cfg(feature="experimental-hidden-effects")]
    if save_version_of(bytes)==Some(SAVE_VERSION_HIDDEN_EFFECTS){validate_save_bytes(bytes)?;}
    #[cfg(feature="experimental-beacon-parity")]
    if save_version_of(bytes)==Some(SAVE_VERSION_BEACON_SELECTION){validate_save_bytes(bytes)?;}
    // Valida o novo envelope antes de renomear; formato de mundo comum intacto.
    if matches!(save_version_of(bytes),Some(SAVE_VERSION_BEES|SAVE_VERSION_BEE_AGES|SAVE_VERSION_SHEEP_COLORS|SAVE_VERSION_VILLAGER_RESTOCK|SAVE_VERSION_PAINTINGS|SAVE_VERSION_SIGN_STYLE | SAVE_VERSION_HIVE_BUNDLES | SAVE_VERSION_HONEY_BLOCK | SAVE_VERSION_CHAINS | SAVE_VERSION_OAK_AXES | SAVE_VERSION_HANGING_SIGNS|SAVE_VERSION_ARMOR_STANDS|SAVE_VERSION_CLAY_POTS|SAVE_VERSION_MOOSHROOM|SAVE_VERSION_PIG_SADDLE|SAVE_VERSION_WOLVES|SAVE_VERSION_WOLF_COLLARS|SAVE_VERSION_WOLF_VARIANTS|SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_WOLF_ARMOR|SAVE_VERSION_BARREL|SAVE_VERSION_NOTE_BLOCK|SAVE_VERSION_DISPENSER|SAVE_VERSION_VILLAGER_INVENTORY|SAVE_VERSION_VILLAGER_BREED)){validate_save_bytes(bytes)?;}
    #[cfg(feature="experimental-jukebox")]
    if save_version_of(bytes)==Some(crate::jukebox_archive::VERSION){validate_save_bytes(bytes)?;}
    if matches!(save_version_of(bytes),Some(crate::projectile_archive::VERSION|arrow_pickup_profile::VERSION|SAVE_VERSION_FISH_BUCKET|SAVE_VERSION_FISH_SPECIES|crate::witch::VERSION|SAVE_VERSION_PUFFERFISH|SAVE_VERSION_TROPICAL_FISH|crate::slime::VERSION|crate::husk::VERSION|crate::cave_spider::VERSION|crate::tipped_arrow::VERSION|crate::lingering::VERSION|trim_profile::VERSION)){validate_save_bytes(bytes)?;}
    checked_save_write_in_scope(path, bytes, &[])
}

fn checked_save_write_in_scope(path: &Path, bytes: &[u8], experimental: &[u32]) -> Result<(), SaveError> {
    use std::fs::{File, OpenOptions};
    use std::io::{self, ErrorKind, Read, Seek, SeekFrom};

    let next = save_version_of(bytes).ok_or(SaveError::BadMagic)?;
    if !supported_disk_version(next) && !experimental.contains(&next) {
        return Err(SaveError::UnsupportedVersion(next));
    }
    match File::open(path) {
        Ok(mut old) => {
            let mut header = [0u8; 8];
            old.read_exact(&mut header)?;
            let previous = save_version_of(&header).ok_or(SaveError::BadMagic)?;
            if !supported_disk_version(previous) && !experimental.contains(&previous) {
                return Err(SaveError::UnsupportedVersion(previous));
            }
            if previous != next {
                let backup = version_backup_path(path, previous);
                match OpenOptions::new().create_new(true).write(true).open(&backup) {
                    Ok(mut copy) => {
                        let copy_result = (|| {
                            let expected = old.metadata()?.len();
                            old.seek(SeekFrom::Start(0))?;
                            if io::copy(&mut old, &mut copy)? != expected {
                                return Err(io::Error::new(ErrorKind::UnexpectedEof, "save anterior mudou ao copiar"));
                            }
                            copy.sync_all()
                        })();
                        if let Err(error) = copy_result {
                            drop(copy);
                            let _ = std::fs::remove_file(&backup);
                            return Err(error.into());
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                        // Não troque o original contando com uma cópia antiga
                        // que seja ilegível (ex.: interrupção durante backup).
                        let data = std::fs::read(&backup)?;
                        if save_version_of(&data) != Some(previous) {
                            return Err(SaveError::BadMagic);
                        }
                        if data.len() < 12 { return Err(SaveError::Truncated); }
                        let (body, crc) = data.split_at(data.len() - 4);
                        if crc32(body) != u32::from_le_bytes(crc.try_into().unwrap()) {
                            return Err(SaveError::ChecksumMismatch);
                        }
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    // Mantém o padrão temporário+rename. Só uma troca de formato faz
    // cópia e sync adicionais; saves repetidos não gravam novos backups.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// No teste opt-in, a bancada continua sendo o Overworld, mesmo
/// se o jogador gravar com outra dimensão ativa.
pub fn clock_trial_overworld(game: &SaveGame) -> Option<&World> {
    let surface = if game.world.dimension == Dimension::Overworld {
        &game.world
    } else {
        &game.others.iter().find(|dim| dim.dimension == Dimension::Overworld)?.world
    };
    crate::phantom_arena::clock_state(surface)?;
    Some(surface)
}

/// A versão experimental é aceita somente pelo leitor da bancada do
/// relógio. Sem envelope, pode abrir a bancada original e manter o
/// estado inicial até a primeira gravação explicitamente experimental.
pub fn load_clock_trial_timing(
    path: &Path, root: &Path,
) -> Result<(SaveGame, Option<(crate::phantom_attempt::JavaWorldClock, crate::phantom_attempt::JavaChunkOccupation)>), SaveError> {
    if !crate::phantom_arena::is_clock_save(path, root) {
        return Err(SaveError::CorruptChunk);
    }
    let bytes = std::fs::read(path)?;
    if save_version_of(&bytes) == Some(EXPERIMENTAL_TIMING_VERSION) {
        let (base, clock, occupied) = split_experimental_timing(&bytes)?;
        let game = game_from_bytes(&base)?;
        if clock_trial_overworld(&game).is_none() { return Err(SaveError::CorruptChunk); }
        Ok((game, Some((clock,occupied))))
    } else {
        let game = game_from_bytes(&bytes)?;
        if clock_trial_overworld(&game).is_none() { return Err(SaveError::CorruptChunk); }
        Ok((game, None))
    }
}

/// Migra uma bancada já assinada, com backup da primeira versão.
/// Nunca permite criar um save v47 pelo caminho comum ou substituir
/// um arquivo sem assinatura, fora do escopo ou corrompido.
pub fn save_clock_trial_timing(
    path: &Path, root: &Path, base: Vec<u8>,
    clock: crate::phantom_attempt::JavaWorldClock,
    occupied: &crate::phantom_attempt::JavaChunkOccupation,
) -> Result<(), SaveError> {
    if clock_trial_overworld(&game_from_bytes(&base)?).is_none() {
        return Err(SaveError::CorruptChunk);
    }
    load_clock_trial_timing(path, root)?;
    let bytes = wrap_experimental_timing(base, clock, occupied)?;
    checked_save_write_in_scope(path, &bytes, &[EXPERIMENTAL_TIMING_VERSION])
}

/// Escrita de avanço experimental confinada a uma sala assinada.
pub(crate) fn save_advancement_qa(root:&Path,path:&Path,base:Vec<u8>,
    progress:&crate::advancement::Progress)->Result<(),SaveError>{
    if !crate::advancement_qa::is_qa_save(root,path){return Err(SaveError::CorruptChunk);}
    let old=std::fs::read(path)?;
    crate::advancement::split_qa_save(&old)?;
    let bytes=crate::advancement::wrap_qa_save(base,progress)?;
    crate::advancement::split_qa_save(&bytes)?;
    checked_save_write_in_scope(path,&bytes,&[crate::advancement::QA_ADVANCEMENT_VERSION])
}


fn validate_basic_hives(world:&World,player:Option<&PlayerSave>,furnaces:&HashMap<IVec3,FurnaceState>)->Result<(),SaveError>{
    let chests=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
    let slots=VanillaSavedSlots{furnaces,chests:&chests,enchanting:&enchanting,anvils:&anvils,brewing:None};
    let mut claims=Vec::new();player_hive_claims(player,&mut claims);dimension_hive_claims(world,&slots,None,None,&mut claims);
    if !player.map_or(claims.is_empty(),|p|p.survival.hive_bundles.validate_claims(claims)){return Err(SaveError::CorruptChunk);}
    if !world.bees.hive_names.is_empty()&&!world.bees.valid(world){return Err(SaveError::CorruptChunk);}
    let buttons=HashMap::new();
    let extras=SaveExtras{furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    trim_profile::validate_live(player,world,&extras,&[],&ItemRegistry::new())?;
    Ok(())
}
pub fn save_world(world: &World, path: &Path) -> Result<(), SaveError> {
    validate_basic_hives(world,None,&HashMap::new())?;
    checked_save_write(path, &world_to_bytes(world))
}

pub fn load_world(path: &Path) -> Result<World, SaveError> {
    world_from_bytes(&std::fs::read(path)?)
}

pub fn save_game(
    world: &World,
    player: &PlayerSave,
    furnaces: &HashMap<IVec3, FurnaceState>,
    path: &Path,
) -> Result<(), SaveError> {
    validate_basic_hives(world,Some(player),furnaces)?;
    checked_save_write(path, &game_to_bytes(world, Some(player), furnaces))
}

pub fn save_game_extras(
    world: &World,
    player: &PlayerSave,
    extras: &SaveExtras,
    path: &Path,
) -> Result<(), SaveError> {
    validate_live_hives(Some(player),world,extras,&[])?;
    checked_save_write(path, &game_to_bytes_extras(world, Some(player), extras))
}

/// Grava o save com as três dimensões (arquivo temporário + rename).
pub fn save_game_dimensions(
    base_seed: u64,
    world: &World,
    player: &PlayerSave,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
    path: &Path,
) -> Result<(), SaveError> {
    save_game_dimensions_weather(
        base_seed,
        world,
        player,
        extras,
        others,
        &Weather::new(base_seed),
        path,
    )
}

/// Grava o save v16 com clima (o que a casca usa).
#[allow(clippy::too_many_arguments)]
pub fn save_game_dimensions_weather(
    base_seed: u64,
    world: &World,
    player: &PlayerSave,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
    weather: &Weather,
    path: &Path,
) -> Result<(), SaveError> {
    validate_live_hives(Some(player),world,extras,others)?;
    checked_save_write(path, &game_to_bytes_dimensions_weather(
        base_seed, world, Some(player), extras, others, weather,
    ))
}

/// Grava o save com clima e ecossistema (v17 se houver estado,
/// v16 idêntico ao da v9 se não houver). Arquivo temporário + rename.
#[allow(clippy::too_many_arguments)]
pub fn save_game_dimensions_weather_ecossistema(
    base_seed: u64,
    world: &World,
    player: &PlayerSave,
    extras: &SaveExtras,
    others: &[(&World, &SaveExtras)],
    weather: &Weather,
    ecossistema: Option<&str>,
    path: &Path,
) -> Result<(), SaveError> {
    validate_live_hives(Some(player),world,extras,others)?;
    checked_save_write(path, &game_to_bytes_dimensions_weather_ecossistema(
        base_seed, world, Some(player), extras, others, weather, ecossistema,
    ))
}

#[allow(clippy::too_many_arguments)]
pub fn save_game_with_discoveries(
    base_seed:u64, world:&World, player:&PlayerSave, extras:&SaveExtras,
    others:&[(&World,&SaveExtras)], weather:&Weather, ecossistema:Option<&str>, progress:&DiscoverySave,
    path:&Path,
) -> Result<(),SaveError> {
    let bytes=game_to_bytes_with_discoveries(base_seed,world,player,extras,others,weather,ecossistema,progress)?;
    checked_save_write(path,&bytes)
}

/// Copia o save atual para `<arquivo>.bak` se ainda não existir
/// backup (sem sobrescrever). Usado antes da primeira gravação v17
/// num mundo v16, como nas migrações anteriores. Devolve true se
/// criou o backup agora.
pub fn ensure_backup(path: &Path) -> Result<bool, SaveError> {
    if !path.exists() {
        return Ok(false);
    }
    let data = std::fs::read(path)?;
    let backup = backup_path(path);
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&backup)
    {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(&data)?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(SaveError::Io(e)),
    }
}

/// Carrega o save do arquivo. Se ele for da v15 ou menos (formato
/// de altura 128, migrado na leitura para a v16), o arquivo
/// original é copiado para `<arquivo>.bak` ao lado — sem
/// sobrescrever um `.bak` que já exista — depois de a migração
/// dar certo e antes de qualquer gravação futura poder substituir
/// o original pelo formato novo. Save já v16 não cria backup.
/// Se o backup não puder ser criado, o erro sobe em vez de deixar
/// o original desprotegido para a próxima gravação apagar.
pub fn load_game(path: &Path) -> Result<SaveGame, SaveError> {
    let data = std::fs::read(path)?;
    let version = save_version_of(&data);
    let game = game_from_bytes(&data)?;
    if version.is_some_and(|v| v < SAVE_VERSION) {
        let backup = backup_path(path);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&backup)
        {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(&data)?;
            }
            // Já existe backup de uma migração anterior: preserva.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(SaveError::Io(e)),
        }
    }
    Ok(game)
}

#[cfg(test)]
mod shulker_save_tests {
    use super::*;
    use crate::{
        block::{CHEST, PURPUR_BLOCK},
        chunk::{Chunk, ChunkPos},
        shulker::{Sentries, SentryRecord},
    };

    fn snapshot(active: Dimension, end: &EndgameState, with_chest: bool) -> Vec<u8> {
        let mut end_world = World::new_dimension(31, Dimension::Final);
        if with_chest {
            end_world.set_block_quiet(IVec3::new(2, 158, 2), CHEST);
            assert!(end_world.register_ship_treasure(IVec3::new(2, 159, 2)));
        }
        let overworld = World::new_dimension(31, Dimension::Overworld);
        let (furnaces, chests, timers, enchanting, anvils) =
            (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        let make_extras = |endgame| SaveExtras {
            furnaces: &furnaces, chests: &chests, button_timers: &timers,
            enchanting: &enchanting, anvils: &anvils, tech: None, village: None,
            endgame, structures: None, brewing: None, wither: None, beacons: None,
        };
        let extras = make_extras(None);
        let end_extras = make_extras(Some(end));
        if active == Dimension::Final {
            game_to_bytes_dimensions(31, &end_world, None, &end_extras, &[(&overworld, &extras)])
        } else {
            game_to_bytes_dimensions(31, &overworld, None, &extras, &[(&end_world, &end_extras)])
        }
    }

    fn row(health: f32) -> SentryRecord {
        SentryRecord {
            marker: IVec3::new(2, 162, 3), dy: -2, side: 0, health, cooldown: 7, sequence: 9,
        }
    }

    #[cfg(feature="visual-shulker-astra")]
    #[test]
    fn shulker_shk2_exact_legacy_and_extension_cold(){
        use crate::shulker::SentryExtension;
        let base=[row(11.5),SentryRecord{marker:IVec3::new(2,162,4),..row(0.)}];
        let legacy=Sentries::restore(base).unwrap();
        let legacy_bytes=snapshot(Dimension::Final,&EndgameState{shulkers:legacy,..Default::default()},false);
        assert!(legacy_bytes.windows(4).any(|p|p==b"SHK1")&&!legacy_bytes.windows(4).any(|p|p==b"SHK2"));
        let ext=[SentryExtension{marker:base[0].marker,offset:64,side:5,tint:15},
                 SentryExtension{marker:base[1].marker,offset:-2,side:0,tint:1}];
        let sentries=Sentries::restore_extended(base,&ext).unwrap();
        assert_eq!(sentries.records().collect::<Vec<_>>(),base);
        for dim in [Dimension::Final,Dimension::Overworld]{
            let bytes=snapshot(dim,&EndgameState{shulkers:sentries.clone(),..Default::default()},true);
            let cold=game_from_bytes(&bytes).unwrap();
            let recovered=if dim==Dimension::Final{&cold.endgame.shulkers}else{&cold.others.iter().find(|d|d.dimension==Dimension::Final).unwrap().endgame.shulkers};
            assert_eq!(recovered.records().collect::<Vec<_>>(),base);assert_eq!(recovered.extensions(),ext);
            assert_eq!(recovered.guards[0].tint,15);assert_eq!(recovered.guards[0].pos,IVec3::new(3,162,3));
            assert_eq!(recovered.guards[1].health,0.);
            assert_eq!(snapshot(dim,&EndgameState{shulkers:recovered.clone(),..Default::default()},true),bytes);
        }
        let positive=snapshot(Dimension::Final,&EndgameState{shulkers:sentries,..Default::default()},false);
        let at=positive.windows(4).rposition(|p|p==b"SHK2").unwrap();
        let body=&positive[..positive.len()-4];let extension_at=at+5+base.len()*24;
        let crc=|mut b:Vec<u8>|{b.extend_from_slice(&crc32(&b).to_le_bytes());b};
        let stripped=crc(body[..extension_at].to_vec());
        assert!(game_from_bytes(&stripped).is_err());
        let mut zero=body.to_vec();zero[extension_at]=0;assert!(game_from_bytes(&crc(zero)).is_err());
        for (off,val) in [(12,35),(13,6),(14,16),(15,1)]{
            let mut bad=body.to_vec();bad[extension_at+1+off]=val;assert!(game_from_bytes(&crc(bad)).is_err());
        }
        let mut wrong=body.to_vec();wrong[extension_at+1]^=1;assert!(game_from_bytes(&crc(wrong)).is_err());
        let mut duplicate=body.to_vec();let first=duplicate[extension_at+1..extension_at+17].to_vec();duplicate[extension_at+17..extension_at+33].copy_from_slice(&first);assert!(game_from_bytes(&crc(duplicate)).is_err());
        let mut foreign=body.to_vec();foreign[16]=Dimension::Overworld.id();assert!(game_from_bytes(&crc(foreign)).is_err());
        if let Some(p)=std::env::var_os("TECHCRAFT_SHULKER_EXT_WITNESS"){
            let root=std::path::PathBuf::from(p);
            std::fs::write(root.join("legacy-shk1.dvxl"),legacy_bytes).unwrap();
            std::fs::write(root.join("positive-shk2.dvxl"),positive).unwrap();
            std::fs::write(root.join("stripped-shk2.dvxl"),stripped).unwrap();
        }
        println!("SHULKER_SHK2_COLD_OK legacy=1 active_inactive=2 canonical_owner=2 dead=1 stripped=1 malformed=6 foreign_dimension=1 exact_reencode=2");
    }

    #[cfg(not(feature="visual-shulker-astra"))]
    #[test]
    fn shulker_shk2_previous_reader_exact(){
        let Some(p)=std::env::var_os("TECHCRAFT_SHULKER_EXT_WITNESS")else{return;};
        let root=std::path::PathBuf::from(p);
        let bytes=std::fs::read(root.join("legacy-shk1.dvxl")).unwrap();
        let g=game_from_bytes(&bytes).unwrap();
        assert_eq!(g.endgame.shulkers.records().collect::<Vec<_>>(),[row(11.5),SentryRecord{marker:IVec3::new(2,162,4),..row(0.)}]);
        assert_eq!(snapshot(Dimension::Final,&g.endgame,false),bytes);
        for name in ["positive-shk2.dvxl","stripped-shk2.dvxl"]{assert!(game_from_bytes(&std::fs::read(root.join(name)).unwrap()).is_err());}
        println!("SHULKER_SHK2_PREVIOUS_READER_OK legacy_exact=1 positive_refused=1 stripped_refused=1");
    }

    #[test]
    fn shulker_v32_preserva_ferido_e_derrotado_com_end_ativo_ou_inativo() {
        let dead = SentryRecord { marker: IVec3::new(2, 162, 4), ..row(0.) };
        let endgame = EndgameState {
            shulkers: Sentries::restore([row(11.5), dead]).unwrap(),
            ..EndgameState::default()
        };
        for dim in [Dimension::Final, Dimension::Overworld] {
            let bytes = snapshot(dim, &endgame, true);
            let game = game_from_bytes(&bytes).unwrap();
            assert_eq!(game.versao, SAVE_VERSION_SHULKER);
            let restored = if dim == Dimension::Final {
                assert_eq!(game.world.ship_treasures().len(), 1);
                &game.endgame.shulkers
            } else {
                assert!(game.endgame.shulkers.guards.is_empty());
                let end = game.others.iter().find(|d| d.dimension == Dimension::Final).unwrap();
                assert_eq!(end.world.ship_treasures().len(), 1);
                &end.endgame.shulkers
            };
            assert_eq!(restored.records().collect::<Vec<_>>(), [row(11.5), dead]);
            assert!(restored.bolts.is_empty());
            assert!(restored.guards.iter().all(|g| g.is_closed() && g.peek == 0.));
        }
    }

    #[test]
    fn shulker_marca_derrotada_nao_muda_de_lugar_nem_renasce() {
        let mut w = World::new_dimension(31, Dimension::Final);
        w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
        let marker = row(0.).marker;
        w.set_block_quiet(marker + IVec3::new(0, -1, 0), PURPUR_BLOCK);
        // O piso novo mudaria a escolha de y na reinstalação da peça.
        let mut empty = Sentries::default();
        assert!(empty.register(&w, marker));
        assert_eq!(empty.guards[0].pos, marker);
        let mut reopened = Sentries::restore([row(0.)]).unwrap();
        assert!(!reopened.register(&w, marker));
        assert_eq!(reopened.records().collect::<Vec<_>>(), [row(0.)]);
    }

    #[test]
    fn shulker_v31_abre_sem_mudanca_e_v16_nao_ganha_secao() {
        for (chest, expected) in [(true, SAVE_VERSION_SHIP_TREASURE), (false, SAVE_VERSION)] {
            let bytes = snapshot(Dimension::Final, &EndgameState::default(), chest);
            let game = game_from_bytes(&bytes).unwrap();
            assert_eq!(game.versao, expected);
            assert!(game.endgame.shulkers.guards.is_empty());
            assert!(!bytes.windows(4).any(|w| w == SHULKER_ARCHIVE));
        }
    }

    #[test]
    fn shulker_save_rejeita_seccao_ausente_duplicada_truncada_ou_invalida() {
        let end = EndgameState { shulkers: Sentries::restore([row(18.)]).unwrap(), ..EndgameState::default() };
        let bytes = snapshot(Dimension::Final, &end, false);
        let body = &bytes[..bytes.len() - 4];
        let at = body.windows(4).rposition(|w| w == SHULKER_ARCHIVE).unwrap();
        let verify_bad = |mut b: Vec<u8>| {
            b.extend_from_slice(&crc32(&b).to_le_bytes());
            assert!(matches!(game_from_bytes(&b), Err(SaveError::CorruptChunk | SaveError::Truncated)));
        };
        verify_bad(body[..at].to_vec());
        verify_bad(body[..at+21].to_vec());
        verify_bad([body, &body[at..at+29]].concat());
        for (offset, value) in [(4, 33), (4, 0), (17, 30), (18, 6), (23, 0), (23, 111)] {
            let mut bad = body.to_vec();
            bad[at + offset] = value;
            verify_bad(bad);
        }
        let mut nan = body.to_vec();
        nan[at+19..at+23].copy_from_slice(&f32::NAN.to_le_bytes());
        verify_bad(nan);
        let mut duplicate_row = [body, &body[at+5..at+29]].concat();
        duplicate_row[at+4] = 2;
        verify_bad(duplicate_row);
        let mut legacy = body.to_vec();
        legacy[4..8].copy_from_slice(&SAVE_VERSION_SHIP_TREASURE.to_le_bytes());
        verify_bad(legacy);
        let no_end = snapshot(Dimension::Final, &EndgameState::default(), false);
        let mut wrong_dimension = body.to_vec();
        assert_eq!(no_end[16], Dimension::Final.id());
        // Duplicar Overworld no cabeçalho elimina o End destinatário.
        wrong_dimension[16] = Dimension::Overworld.id();
        verify_bad(wrong_dimension);
    }
}

#[cfg(test)]
mod horse_armor_save_tests {
    use super::*;
    use crate::horse::{HorseArmor, HorseRecord};
    use crate::shulker::{Sentries, SentryRecord};

    #[test]
    fn armadura_de_cavalo_hor2_coexiste_com_shk1_e_recusa_estado_ruim() {
        let mut overworld = World::new_dimension(41, Dimension::Overworld);
        let end_world = World::new_dimension(41, Dimension::Final);
        let horse = HorseRecord {
            id: 1, pos: Vec3::new(5.5, 120., 8.5), yaw: 0.0, temper: 100,
            health: 14.875, tamed: true, saddled: false, armor: Some(HorseArmor::Gold),
        };
        assert!(overworld.set_horse_records(&[horse]));
        let record = SentryRecord {
            marker: IVec3::new(5, 160, 8), dy: 0, side: 0, health: 0., cooldown: 20, sequence: 0,
        };
        let end = EndgameState { shulkers: Sentries::restore([record]).unwrap(), ..EndgameState::default() };
        let (furnaces, chests, timers, enchanting, anvils) =
            (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        let extras = |endgame| SaveExtras {
            furnaces: &furnaces, chests: &chests, button_timers: &timers, enchanting: &enchanting,
            anvils: &anvils, tech: None, village: None, endgame, structures: None,
            brewing: None, wither: None, beacons: None,
        };
        let bytes = game_to_bytes_dimensions(41, &end_world, None, &extras(Some(&end)),
            &[(&overworld, &extras(None))]);
        let result = game_from_bytes(&bytes).unwrap();
        assert_eq!(result.versao, SAVE_VERSION_HORSE_ARMOR);
        assert_eq!(result.others[0].world.horse_records(), &[horse]);
        assert_eq!(result.endgame.shulkers.records().collect::<Vec<_>>(), [record]);

        let body = &bytes[..bytes.len() - 4];
        let at = body.windows(4).position(|p| p == HORSE_ARMOR_ARCHIVES).unwrap();
        let end_at = body.windows(4).position(|p| p == SHULKER_ARCHIVE).unwrap();
        let row = at + 4 + 1 + 1 + 4 + 2;
        let bad_crc_valid = |mut body: Vec<u8>| {
            body.extend_from_slice(&crc32(&body).to_le_bytes());
            assert!(matches!(game_from_bytes(&body), Err(SaveError::CorruptChunk | SaveError::Truncated)));
        };
        bad_crc_valid([&body[..at], &body[end_at..]].concat()); // v33 sem HOR2
        bad_crc_valid([body, &body[at..end_at]].concat()); // tag repetida
        for (offset, byte) in [(row + 21, 0), (row + 26, 5)] {
            let mut b = body.to_vec();
            b[offset] = byte; // indomado com armadura; ou código desconhecido
            bad_crc_valid(b);
        }
        for hp in [0., f32::NAN, 30.5] {
            let mut b = body.to_vec();
            b[row + 22..row + 26].copy_from_slice(&hp.to_le_bytes());
            bad_crc_valid(b);
        }
        let mut ambiguous = body.to_vec();
        ambiguous[row + 22..row + 26].copy_from_slice(&14.0f32.to_le_bytes());
        ambiguous[row + 26] = 0; // HOR2 não tem dado que exija HOR2
        bad_crc_valid(ambiguous);
    }
}

#[cfg(test)]
mod discovery_save_tests {
    use super::*;
    use std::collections::{BTreeMap,BTreeSet};
    use crate::horse::{HorseArmor,HorseRecord};
    use crate::shulker::{Sentries,SentryRecord};

    #[test]
    fn receitas_preservam_mundo_multidimensional_v33_e_backup_antes_de_migrar() {
        let path=std::env::temp_dir().join(format!("techcraft-recipes-v34-{}.dvxl",std::process::id()));
        let backup=version_backup_path(&path,SAVE_VERSION_HORSE_ARMOR);
        for p in [&path,&backup] { let _=std::fs::remove_file(p); }
        let mut overworld=World::new_dimension(92,Dimension::Overworld);
        let end=World::new_dimension(92,Dimension::Final);
        let horse=HorseRecord { id:1,pos:Vec3::new(5.5,120.,8.5),yaw:0.,temper:100,
            health:14.875,tamed:true,saddled:false,armor:Some(HorseArmor::Gold) };
        assert!(overworld.set_horse_records(&[horse]));
        let sentry=SentryRecord { marker:IVec3::new(5,160,8),dy:0,side:0,health:0.,cooldown:20,sequence:0 };
        let state=EndgameState { shulkers:Sentries::restore([sentry]).unwrap(),..EndgameState::default() };
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=|endgame| SaveExtras { furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
            tech:None,village:None,endgame,structures:None,brewing:None,wither:None,beacons:None };
        let ex=extras(Some(&state));
        let other=extras(None);
        let others=[(&overworld,&other)];
        let mut survival=SurvivalState::new();
        let items=crate::item::ItemRegistry::new();
        survival.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_DIAMOND,7));
        survival.inventory.slots[8]=Some(ItemStack::new(&items,crate::item::ITEM_PLANKS,5));
        let player=PlayerSave::new(Vec3::new(3.,120.,5.),0.,0.,Vec3::new(2.,123.,2.),survival);
        let weather=Weather::new(92);
        let progress=DiscoverySave { known:BTreeSet::from(["minecraft:stick".into()]),
            criteria:BTreeMap::from([("minecraft:recipes/misc/stick".into(),BTreeSet::from(["has_planks".into()]))]) };

        let old=game_to_bytes_dimensions_weather_ecossistema(92,&end,Some(&player),&ex,&others,&weather,None);
        let old_decoded=game_from_bytes(&old).unwrap();
        assert_eq!(old_decoded.versao,SAVE_VERSION_HORSE_ARMOR);
        assert_eq!(old_decoded.recipe_discovery,DiscoverySave::default());
        assert_eq!(old,game_to_bytes_with_discoveries(92,&end,&player,&ex,&others,&weather,None,
            &DiscoverySave::default()).unwrap());
        std::fs::write(&path,&old).unwrap();
        save_game_with_discoveries(92,&end,&player,&ex,&others,&weather,None,&progress,&path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(),old);
        let modern=std::fs::read(&path).unwrap();
        let loaded=game_from_bytes(&modern).unwrap();
        assert_eq!(loaded.versao,SAVE_VERSION_DISCOVERY);
        assert_eq!(loaded.player.as_ref(),Some(&player));
        assert_eq!(loaded.recipe_discovery,progress);
        assert_eq!(loaded.others[0].world.horse_records(),&[horse]);
        assert_eq!(loaded.endgame.shulkers.records().collect::<Vec<_>>(),[sentry]);
        assert_eq!(loaded.dimension,Dimension::Final);

        // Até com CRC correto, recusamos versão interna falsa e comprimento inválido.
        let body=&modern[..modern.len()-4];
        for (off,data) in [(body.len()-8,34u32),(body.len()-8,16),(body.len()-12,u32::MAX)] {
            let mut damaged=body.to_vec();
            damaged[off..off+4].copy_from_slice(&data.to_le_bytes());
            damaged.extend_from_slice(&crc32(&damaged).to_le_bytes());
            assert!(game_from_bytes(&damaged).is_err());
        }
        let mut bad=progress.clone();
        bad.known.insert("minecraft:bad path".into());
        assert!(save_game_with_discoveries(92,&end,&player,&ex,&others,&weather,None,&bad,&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),modern);
        for p in [&path,&backup] { std::fs::remove_file(p).unwrap(); }
    }
}

#[cfg(test)]
mod ender_storage_save_tests {
    use super::*;
    use crate::item::{ItemRegistry, ITEM_DIAMOND, ITEM_IRON_SWORD, ITEM_SHULKER_BOX};
    use std::collections::BTreeSet;

    #[test]
    fn ender_storage_preserves_identity_after_death_switching_dimensions_and_migration() {
        let overworld = World::new_dimension(81, Dimension::Overworld);
        let end = World::new_dimension(81, Dimension::Final);
        let items = ItemRegistry::new();
        let pos = Vec3::new(3.0, 120.0, 5.0);
        let mut player = PlayerSave::new(pos, 0., 0., pos, SurvivalState::new());
        let f = HashMap::new();
        let old = game_to_bytes(&overworld, Some(&player), &f);
        assert_eq!(save_version_of(&old), Some(SAVE_VERSION));
        let old_player = game_from_bytes(&old).unwrap().player.unwrap();
        assert!(old_player.survival.ender_storage().is_none());
        let diamonds = ItemStack::new(&items, ITEM_DIAMOND, 7);
        let mut sword = ItemStack::new(&items, ITEM_IRON_SWORD, 1);
        sword.name = ItemName::new("Guardião");
        sword.durability = Some(197);
        assert_eq!(player.survival.replace_ender_slot(0, Some(diamonds), &items), Ok(None));
        assert_eq!(player.survival.replace_ender_slot(26, Some(sword), &items), Ok(None));
        assert!(player.survival.replace_ender_slot(27, Some(diamonds), &items).is_err());
        assert!(player.survival.replace_ender_slot(0, Some(ItemStack::new(&items, ITEM_SHULKER_BOX, 1)), &items).is_err());
        player.survival.inventory.slots[0] = Some(diamonds);
        assert_eq!(player.survival.die_and_respawn(), vec![diamonds]);

        let (c,t,e,a) = (HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras = SaveExtras { furnaces:&f, chests:&c, button_timers:&t, enchanting:&e, anvils:&a,
            tech:None, village:None, endgame:None, structures:None, brewing:None, wither:None, beacons:None };
        let discoveries = DiscoverySave {
            known: BTreeSet::from(["minecraft:stick".into()]),
            ..DiscoverySave::default()
        };
        let new = game_to_bytes_with_discoveries(81,&end,&player,&extras,
            &[(&overworld,&extras)],&Weather::new(81),None,&discoveries).unwrap();
        assert_eq!(save_version_of(&new), Some(SAVE_VERSION_ENDER_STORAGE));
        let loaded = game_from_bytes(&new).unwrap();
        assert_eq!(loaded.recipe_discovery, discoveries);
        assert_eq!(loaded.dimension, Dimension::Final);
        assert_eq!(loaded.others[0].dimension, Dimension::Overworld);
        assert!(loaded.chests.is_empty() && loaded.others[0].chests.is_empty());
        let mut reopened = loaded.player.unwrap();
        assert_eq!(reopened, player);

        let dir = std::env::temp_dir().join(format!("tc-ender-dvxl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("world.dvxl");
        checked_save_write(&path, &old).unwrap();
        checked_save_write(&path, &new).unwrap();
        assert_eq!(std::fs::read(version_backup_path(&path, SAVE_VERSION)).unwrap(), old);
        assert_eq!(reopened.survival.replace_ender_slot(26, None, &items), Ok(Some(sword)));
        assert_eq!(reopened.survival.replace_ender_slot(0, None, &items), Ok(Some(diamonds)));
        let emptied = game_to_bytes(&overworld, Some(&reopened), &f);
        assert_eq!(emptied, old);
        checked_save_write(&path, &emptied).unwrap();
        assert_eq!(std::fs::read(version_backup_path(&path, SAVE_VERSION_ENDER_STORAGE)).unwrap(), new);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ender_storage_rejects_corrupt_lengths_and_noncanonical_slots_even_with_good_crc() {
        let world = World::new_dimension(81, Dimension::Overworld);
        let pos = Vec3::new(3., 120., 5.);
        let mut player = PlayerSave::new(pos, 0., 0., pos, SurvivalState::new());
        let items = ItemRegistry::new();
        player.survival.replace_ender_slot(0, Some(ItemStack::new(&items, ITEM_DIAMOND, 1)), &items).unwrap();
        let bytes = game_to_bytes(&world, Some(&player), &HashMap::new());
        let body = &bytes[..bytes.len()-4];
        let footer = body.len()-12;
        let start = footer - (SLOT_MIN_BYTES * crate::storage::CHEST_SLOTS);
        for (offset, bad) in [(footer, 0xff), (footer+4, 36), (start+2, 0), (start+2, 65), (footer+8, b'X')] {
            let mut damaged = body.to_vec();
            damaged[offset] = bad;
            damaged.extend_from_slice(&crc32(&damaged).to_le_bytes());
            assert!(matches!(game_from_bytes(&damaged), Err(SaveError::CorruptChunk | SaveError::Truncated)));
        }
    }
}

#[cfg(test)]
mod aquifer_perimeter_tests {
    use super::*;
    use crate::block::{AIR, STONE, WATER};
    use crate::item::ItemRegistry;

    fn chunk_with_seam() -> Chunk {
        let mut c=Chunk::new(ChunkPos::new(-1,1));
        for (x,y,z) in [(0,10,0),(15,29,5),(0,25,15),(0,116,8)] {
            c.set(x,y,z,WATER);
            c.mark_generated_aquifer(x,y,z);
        }
        c.set(0,116,8,AIR); // remoção invalida só a marca correspondente
        c.set(0,116,8,WATER); // água de balde não volta a ser natural
        c.set(8,110,8,STONE);
        c.edited=true;
        c
    }

    #[test]
    fn perimetro_ralo_convive_com_relogio_e_dimensao_inativa() {
        let mut overworld=World::new(11);
        let saved=chunk_with_seam();
        let cp=saved.pos;
        let mask=*saved.aquifer_perimeter().unwrap();
        overworld.insert_chunk(saved);
        // Chunks não editados não entram no save nem no mapa.
        let mut other=chunk_with_seam();
        other.edited=false;
        other.pos=ChunkPos::new(6,6);
        overworld.insert_chunk(other);

        let active=World::new_dimension(11,Dimension::Infernal);
        let empty=World::new_dimension(11,Dimension::Final);
        let mut p=PlayerSave::new(Vec3::ZERO,0.0,0.0,Vec3::ZERO,SurvivalState::new());
        p.survival.phantom_rest.advance(0.1);
        let extra=SaveExtras {
            furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
            enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,
            structures:None,brewing:None,wither:None,beacons:None,
        };
        let bytes=game_to_bytes_dimensions(11,&active,Some(&p),&extra,
            &[(&overworld,&extra),(&empty,&extra)]);
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_AQUIFER_PERIMETER));
        let back=game_from_bytes(&bytes).unwrap();
        assert_eq!(back.dimension,Dimension::Infernal);
        assert_eq!(back.player.unwrap().survival.phantom_rest.persisted(),
                   p.survival.phantom_rest.persisted());
        let loaded=&back.others.iter().find(|d|d.dimension==Dimension::Overworld).unwrap().world;
        assert_eq!(loaded.chunk(cp).unwrap().aquifer_perimeter(), Some(&mask));
        assert!(loaded.chunk(ChunkPos::new(6,6)).is_none());
        assert!(!loaded.chunk(cp).unwrap().generated_aquifer_border(0,116,8));
        assert_eq!(loaded.chunk(cp).unwrap().get(0,116,8),WATER);
    }

    #[test]
    fn envelope_experimental_reabre_relogio_sem_alterar_v42_v46_ou_dimensoes() {
        use crate::phantom_attempt::{JavaChunkOccupation, JavaWorldClock};
        let clock = JavaWorldClock::from_ticks(72_000, 105);
        let occupation = JavaChunkOccupation::from_records(clock, &[(ChunkPos::new(-7,5),80)]).unwrap();
        let active = World::new_dimension(11,Dimension::Infernal);
        let end = World::new_dimension(11,Dimension::Final);
        let mut surface = World::new(11);
        let mut p=PlayerSave::new(Vec3::ZERO,0.,0.,Vec3::ZERO,SurvivalState::new());
        p.survival.phantom_rest.advance(0.1);
        let extra=SaveExtras {
            furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
            enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,
            structures:None,brewing:None,wither:None,beacons:None,
        };
        for with_border in [false,true] {
            if with_border { surface.insert_chunk(chunk_with_seam()); }
            let old = game_to_bytes_dimensions(11,&active,Some(&p),&extra,&[(&surface,&extra),(&end,&extra)]);
            let expected = if with_border { SAVE_VERSION_AQUIFER_PERIMETER } else {SAVE_VERSION_PHANTOM_REST};
            assert_eq!(save_version_of(&old),Some(expected));
            let new = wrap_experimental_timing(old.clone(),clock,&occupation).unwrap();
            assert!(matches!(game_from_bytes(&new),Err(SaveError::UnsupportedVersion(EXPERIMENTAL_TIMING_VERSION))));
            let (baseline, time, state) = split_experimental_timing(&new).unwrap();
            assert_eq!((baseline,time,state),(old.clone(),clock,occupation.clone()));
            let saved = game_from_bytes(&old).unwrap();
            assert_eq!(saved.others.len(),2);
            assert_eq!(saved.dimension,Dimension::Infernal);
            assert_eq!(saved.player.unwrap().survival.phantom_rest,p.survival.phantom_rest);
            assert!(wrap_experimental_timing(new.clone(),clock,&occupation).is_err());
            let foot = new.len()-16;
            for (at, replacement) in [(foot,0xff),(foot+4,EXPERIMENTAL_TIMING_VERSION as u8),(foot+8,b'X')] {
                let mut invalid=new[..new.len()-4].to_vec();
                invalid[at]=replacement;
                invalid.extend_from_slice(&crc32(&invalid).to_le_bytes());
                assert!(split_experimental_timing(&invalid).is_err());
            }
        }
    }

    #[test]
    fn disco_da_bancada_preserva_backup_e_isola_gravacao_normal() {
        use crate::{block::BEDROCK, phantom_attempt::{JavaChunkOccupation,JavaWorldClock},
            phantom_arena::{CLOCK_SLUG,CLOCK_SEED,MARK,stamp_clock_signature}};
        let tmp = std::env::temp_dir().join(format!("tc-qa-tempo-no-disco-{}",std::process::id()));
        std::fs::create_dir(&tmp).unwrap();
        let root = tmp.canonicalize().unwrap();
        let dir = root.join("mundos").join(CLOCK_SLUG);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(crate::shell::WORLD_SAVE_FILE);
        let mut original = World::new(CLOCK_SEED);
        original.insert_chunk(Chunk::new(ChunkPos::from_world(MARK.x,MARK.z)));
        assert!(stamp_clock_signature(&mut original));
        assert_eq!(original.get_block(MARK),BEDROCK);
        let mut p = PlayerSave::new(Vec3::ZERO,0.,0.,Vec3::ZERO,SurvivalState::new());
        p.survival.phantom_rest.advance(1.);
        let bytes = game_to_bytes(&original, Some(&p), &HashMap::new());
        let backup = version_backup_path(&path, SAVE_VERSION_PHANTOM_REST);
        std::fs::write(&path,&bytes).unwrap();
        let clock = JavaWorldClock::from_ticks(24_000,20);
        let state = JavaChunkOccupation::from_records(clock,&[(ChunkPos::new(0,0),18)]).unwrap();
        assert!(load_clock_trial_timing(&path,&root).unwrap().1.is_none());
        save_clock_trial_timing(&path,&root,bytes.clone(),clock,&state).unwrap();
        let first = std::fs::read(&path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(),bytes);
        assert!(matches!(load_game(&path),Err(SaveError::UnsupportedVersion(EXPERIMENTAL_TIMING_VERSION))));
        assert!(save_game(&original,&p,&HashMap::new(),&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),first);
        let later=JavaWorldClock::from_ticks(24_019,39);
        save_clock_trial_timing(&path,&root,bytes.clone(),later,&state).unwrap();
        assert_eq!(load_clock_trial_timing(&path,&root).unwrap().1,Some((later,state.clone())));
        assert_eq!(std::fs::read(&backup).unwrap(),bytes);
        assert!(!version_backup_path(&path,EXPERIMENTAL_TIMING_VERSION).exists());
        let foreign = dir.join("outro.dvxl");
        std::fs::write(&foreign,&bytes).unwrap();
        assert!(save_clock_trial_timing(&foreign,&root,bytes.clone(),later,&state).is_err());
        assert_eq!(std::fs::read(&foreign).unwrap(),bytes);
        let mut corrupt=std::fs::read(&path).unwrap();
        corrupt[8]^=1;
        std::fs::write(&path,&corrupt).unwrap();
        assert!(save_clock_trial_timing(&path,&root,bytes,later,&state).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),corrupt);
        std::fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn perimetro_ralo_preserva_trofeu_e_bau_em_duas_reaberturas() {
        let mut world = World::new(11);
        let mut saved = chunk_with_seam();
        let cp = saved.pos;
        let trophy = crate::block::dragon_head_block(false, 1);
        saved.set(8, 111, 8, trophy);
        let mask = *saved.aquifer_perimeter().unwrap();
        world.insert_chunk(saved);
        let pos = Vec3::new(-7.5, 115., 24.5);
        let mut player = PlayerSave::new(pos, 0., 0., pos, SurvivalState::new());
        let items = ItemRegistry::new();
        let stack = ItemStack::new(&items, crate::item::ITEM_DRAGON_HEAD, 1);
        player.survival.replace_ender_slot(0, Some(stack), &items).unwrap();
        let furnaces = HashMap::new();
        let mut bytes = game_to_bytes(&world, Some(&player), &furnaces);
        for _ in 0..2 {
            assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_AQUIFER_PERIMETER));
            let footer = bytes.len() - 16;
            assert_eq!(&bytes[footer + 4..footer + 8], &SAVE_VERSION_DRAGON_TROPHY.to_le_bytes());
            let loaded = game_from_bytes(&bytes).unwrap();
            let chunk = loaded.world.chunk(cp).unwrap();
            assert_eq!(chunk.aquifer_perimeter(), Some(&mask));
            assert_eq!(chunk.get(8, 111, 8), trophy);
            assert_eq!(loaded.player.as_ref().unwrap().survival.ender_storage().unwrap().slots[0], Some(stack));
            bytes = game_to_bytes(&loaded.world, loaded.player.as_ref(), &furnaces);
        }
    }

    #[test]
    fn rejeita_footer_ou_marca_impossivel_sem_degradar_save_antigo() {
        assert_eq!(save_version_of(&world_to_bytes(&World::new(11))),Some(SAVE_VERSION));
        let mut overworld=World::new(11);
        overworld.insert_chunk(chunk_with_seam());
        let bytes=world_to_bytes(&overworld);
        let body=&bytes[..bytes.len()-4];
        let footer=body.len()-12;
        assert_eq!(&body[footer+8..],AQUIFER_FOOTER);
        let len=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap()) as usize;
        let start=footer-len;
        // Corrupção de posição do payload, versão recursiva, coluna
        // fora da borda e bit sobre ar sem mudar a validade do CRC.
        for (offset,value) in [(footer,0xff),(footer+4,SAVE_VERSION_AQUIFER_PERIMETER as u8),
            (start+13,60),(start+14,1),(footer+8,b'X')] {
            let mut bad=body.to_vec();
            bad[offset]=value;
            let crc=crc32(&bad);
            bad.extend_from_slice(&crc.to_le_bytes());
            assert!(matches!(game_from_bytes(&bad),Err(SaveError::CorruptChunk|SaveError::Truncated)), "offset={offset}");
        }
    }
}

#[cfg(test)]
mod exhaustion_save_tests {
    use super::*;
    #[test]
    fn exaustao_footer_invalido_nao_e_aceito_mesmo_com_crc_correto() {
        let mut survival=crate::survival::SurvivalState::new();
        survival.exhaustion=3.25;
        let pos=crate::math::Vec3::new(0.5,90.,0.5);
        let player=PlayerSave::new(pos,0.,0.,pos,survival);
        let bytes=game_to_bytes(&World::new(7),Some(&player),&HashMap::new());
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_FOOD_EXHAUSTION));
        let at=bytes.len()-16;
        for val in [f32::NAN,f32::INFINITY,-0.5,4.0,0.0] {
            let mut b=bytes.clone();
            b[at..at+4].copy_from_slice(&val.to_le_bytes());
            let end=b.len()-4;
            let crc=crc32(&b[..end]).to_le_bytes();
            b[end..].copy_from_slice(&crc);
            assert!(game_from_bytes(&b).is_err());
        }
        let mut b=bytes;
        b[at+4..at+8].copy_from_slice(&SAVE_VERSION_FOOD_EXHAUSTION.to_le_bytes());
        let end=b.len()-4;
        let crc=crc32(&b[..end]).to_le_bytes();
        b[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&b).is_err());
        println!("EXHAUSTION_BAD_FOOTER_OK cases=6");
    }
}

#[cfg(test)]
mod absorption_footer_test {
    use super::*;
    #[test]
    fn absorcao_corrompida_com_crc_valido_e_rejeitada() {
        let items=crate::item::ItemRegistry::new();
        let mut st=crate::survival::SurvivalState::new();
        st.inventory.slots[0]=Some(crate::item::ItemStack::new(&items,crate::item::ITEM_GOLDEN_APPLE,1));
        assert!(st.eat_selected(&items));
        // Exercita exclusivamente o footer v50: v52 é testado abaixo.
        st.effects.remove(crate::alchemy::EffectKind::Regeneration);
        let pos=crate::math::Vec3::new(0.5,90.,0.5);
        let p=PlayerSave::new(pos,0.,0.,pos,st);
        let bytes=game_to_bytes(&World::new(7),Some(&p),&HashMap::new());
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_ABSORPTION));
        let at=bytes.len()-16;
        for val in [f32::NAN,f32::INFINITY,-0.5,4.5] {
            let mut b=bytes.clone();
            b[at..at+4].copy_from_slice(&val.to_le_bytes());
            let end=b.len()-4;
            let crc=crc32(&b[..end]).to_le_bytes();
            b[end..].copy_from_slice(&crc);
            assert!(game_from_bytes(&b).is_err());
        }
        // Sem footer o efeito não pode ser aberto com escudo implícito.
        let mut b=bytes[..at].to_vec();
        b[4..8].copy_from_slice(&SAVE_VERSION.to_le_bytes());
        b.extend_from_slice(&crc32(&b).to_le_bytes());
        assert!(game_from_bytes(&b).is_err());
        println!("ABSORPTION_BAD_FOOTER_OK cases=5");
    }
}

#[cfg(test)]
mod exact_effect_phase_save_tests {
    use super::*;
    #[test]
    fn mascara_de_fases_invalida_com_crc_correto_falha() {
        let mut p=crate::survival::SurvivalState::new();
        p.effects.apply_java_periodic(EffectKind::Poison,1,1200);
        let pos=crate::math::Vec3::new(0.5,90.,0.5);
        let bytes=game_to_bytes(&World::new(7),Some(&PlayerSave::new(pos,0.,0.,pos,p)),&HashMap::new());
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_EFFECT_PHASE));
        let at=bytes.len()-16;
        for mask in [0,1u32 << EffectKind::Hunger.id(),1u32 << 31] {
            let mut b=bytes.clone();
            b[at..at+4].copy_from_slice(&mask.to_le_bytes());
            let n=b.len()-4;
            let crc=crc32(&b[..n]).to_le_bytes();
            b[n..].copy_from_slice(&crc);
            assert!(game_from_bytes(&b).is_err());
        }
        println!("EFFECT_PHASE_BAD_FOOTER_OK cases=3");
    }
}

#[cfg(test)]
mod observer_save_extra_tests {
    use super::*;
    use crate::{observer as o,item::{ITEM_OBSERVER,ItemRegistry,ItemStack},redstone::Redstone};
    #[test]
    fn observer_corrupted_timer_with_valid_crc_is_rejected(){
        let mut w=World::new(91);let p=IVec3::new(8,151,8);
        w.set_block_quiet(p,o::block(0,false));
        w.set_block_quiet(p+o::offset(0),crate::block::DIRT);
        let mut r=Redstone::new();r.tick(&mut w,0.1);
        let good=world_to_bytes(&w);
        let foot=good.len()-4-12;let size=u32::from_le_bytes(good[foot..foot+4].try_into().unwrap()) as usize;
        assert_eq!(size,27);let start=foot-size;
        for (offset,v) in [(start+8,0xff),(start+8+13,0),(start+8+15,0xff),(start+8+18,0xff)]{
            let mut bad=good.clone();bad[offset]=v;
            let crc=crc32(&bad[..bad.len()-4]);let n=bad.len();
            bad[n-4..].copy_from_slice(&crc.to_le_bytes());
            assert!(matches!(game_from_bytes(&bad),Err(SaveError::CorruptChunk)),"offset {offset}");
        }
        // Powered state without its off transition must be rejected,
        // even if checksums and footer lengths were recomputed.
        let mut bad=good[..start+8].to_vec();bad[start+4..start+8].copy_from_slice(&0u32.to_le_bytes());
        bad.extend_from_slice(&8u32.to_le_bytes());
        bad.extend_from_slice(&good[foot+4..foot+12]);
        let crc=crc32(&bad);bad.extend_from_slice(&crc.to_le_bytes());
        assert!(matches!(game_from_bytes(&bad),Err(SaveError::CorruptChunk)));
        println!("OBSERVER_CORRUPT_OK crc=5 powered_missing=1");
    }
    #[test]
    fn observer_items_in_tech_alone_require_v59(){
        let items=ItemRegistry::new();
        let p=IVec3::new(8,151,8);let w=World::new(99);
        for mode in 0..5{
            let mut tech=TechState::new();
            match mode {
                0=>tech.kinetic.nodes.entry(p).or_default().hopper_buffer=Some(ItemStack::new(&items,ITEM_OBSERVER,4)),
                1=>{let d=tech.digital.ensure_drive(p);d.insert_cell_item(crate::item::ITEM_STORAGE_CELL_1K);d.cells[0].insert(ITEM_OBSERVER,6);}
                2=>tech.digital.ensure_interface(p).filter=Some(ITEM_OBSERVER),
                3=>tech.ensure_conduit(p).item_buffer=Some(ItemStack::new(&items,ITEM_OBSERVER,2)),
                _=>{tech.digital.ensure_cpu(p).add_pattern(crate::digital::Pattern{output:ITEM_OBSERVER,output_count:1,inputs:vec![(crate::item::ITEM_STONE,1)]});}
            }
            let furnaces=HashMap::new();let chests=HashMap::new();let buttons=HashMap::new();
            let enchanting=HashMap::new();let anvils=HashMap::new();
            let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,
                tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let bytes=game_to_bytes_extras(&w,None,&extra);
            assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_OBSERVER),"mode {mode}");
            let restored=game_from_bytes(&bytes).unwrap();
            assert!(tech_references_item(&restored.tech,ITEM_OBSERVER));
            assert_eq!(restored.tech,tech);
        }
        println!("OBSERVER_TECH_SAVE_OK carriers=5 v59=5");
    }
}

#[cfg(test)]
#[test]
fn decoracao_mixed_envelopes_all_eighteen(){
    use crate::{block::{STONE,AIR,HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z,WATER,DIRT},
        math::Vec3,item::{ItemStack,ItemRegistry,ITEM_CHAIN,ITEM_FLOWER,ITEM_STONE},
        sign::{SignPose,StyleAction},dye_palette::DyeColor,mobs::{Mob,MobKind}};
    let mut w=World::new(68101);
    let items=ItemRegistry::new();let mut s=crate::survival::SurvivalState::new();
    s.mode=crate::survival::GameMode::Survival;s.add_exhaustion(1.25);
    s.effects.apply(EffectKind::Absorption,0,90.);assert!(s.restore_absorption(3.));
    s.effects.apply_java_periodic(EffectKind::Poison,1,1200);
    let at=IVec3::new(8,160,8);let pose=SignPose::Standing(3);
    w.set_block_quiet(pose.support(at),STONE);assert!(w.place_sign(at,pose));
    assert!(w.set_sign_text(at,pose.id(),0,["Açude".into(),String::new(),String::new(),String::new()]));
    assert!(w.apply_sign_style(at,0,StyleAction::Dye(DyeColor::Blue)));
    assert!(w.apply_sign_style(at,0,StyleAction::Glow(true)));assert!(w.apply_sign_style(at,0,StyleAction::Wax));
    for (i,id) in [HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z].into_iter().enumerate(){
        w.set_block_quiet(IVec3::new(3+i as i32*2,160,4),id);
    }
    let hive=IVec3::new(12,160,8);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));s.inventory.slots[3]=Some(crate::hive_bundle::extract(&mut w,hive,&mut s.hive_bundles,&items).unwrap());
    let hive=IVec3::new(12,160,4);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));let bee=w.bees.bees.last_mut().unwrap();
    bee.phase=crate::bee::Phase::Seek;bee.pos=Vec3::new(12.5,160.5,3.5);let id=bee.id;
    assert!(w.bees.feed_qa(id,ITEM_FLOWER));
    let f=crate::item_frame::ItemFrame::placed_variant(IVec3::new(11,160,11),IVec3::new(0,0,1),true).unwrap();
    w.set_block_quiet(f.support(),STONE);w.set_block_quiet(f.at,AIR);assert!(w.place_item_frame(f));
    assert!(w.insert_frame_item(f,ItemStack::new(&items,ITEM_CHAIN,1),&items));
    let p=crate::painting::Painting{at:IVec3::new(4,160,11),facing:1,variant:"test_fixture".into(),width:1,height:1};
    w.set_block_quiet(p.at+IVec3::new(0,0,-1),STONE);w.set_block_quiet(p.at,AIR);assert!(w.place_painting(p));
    let squid_pos=Vec3::new(6.5,150.5,6.5);w.set_block_quiet(squid_pos.block_pos(),WATER);
    let squid=Mob::new(MobKind::Squid,squid_pos,1001);assert!(w.set_squid_records(&crate::squid::snapshot(&[squid])));
    let sheep=crate::farm_save::FarmRecord{id:1212,kind:MobKind::Sheep,pos:Vec3::new(5.5,161.,9.5),yaw:0.,health:6.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::Blue,egg_seconds_left:None,extra:None};
    w.set_farm_records(&[sheep]).unwrap();
    let o=IVec3::new(2,160,10);w.set_block_quiet(o,crate::observer::block(0,false));w.set_block_quiet(o+crate::observer::offset(0),DIRT);
    crate::redstone::Redstone::new().tick(&mut w,0.05);
    w.restock_clock=crate::village_restock::DayStamp::new(7,0.31);
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_STONE,5));
    let pos=Vec3::new(8.5,161.,11.5);let p=PlayerSave::new(pos,0.,0.,pos,s);
    let bytes=game_to_bytes(&w,Some(&p),&Default::default());
    for magic in [b"FEX1",b"ABS1",b"IFM2",b"EPH1",b"SQI1",b"GFI1",b"SGN1",b"BEE2",b"BGR2",b"SCF3",b"OBS1",b"VRC2",b"PNF1",b"HVB2",b"SGS2",b"HNY1",b"CHN1",b"OAX1"]{
        assert!(bytes.windows(4).any(|x|x==magic),"{magic:?}");
    }
    let back=game_from_bytes(&bytes).unwrap();assert_eq!(back.versao,68);
    assert_eq!(w.sign_texts(),back.world.sign_texts());assert_eq!(w.bees,back.world.bees);
    assert_eq!(w.paintings(),back.world.paintings());assert_eq!(w.item_frames(),back.world.item_frames());
    assert_eq!(w.farm_records(),back.world.farm_records());assert_eq!(w.squid_records(),back.world.squid_records());
    assert_eq!(w.restock_clock,back.world.restock_clock);
    let st=back.player.unwrap();assert_eq!(st.survival.hive_bundles,p.survival.hive_bundles);
    assert_eq!(st.survival.absorption(),3.);
    assert_eq!(game_to_bytes(&back.world,Some(&st),&Default::default()),bytes);
    println!("DECO_MIXED_SAVE_OK envelopes=18 previous=13 new=5 exact_reencode=1 v68=1");
}

#[cfg(test)]
#[test]
fn decoracao_mixed_envelopes_all_twenty_one(){
    use crate::{block::{STONE,AIR,HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z,WATER,DIRT},
        math::Vec3,item::{ItemStack,ItemRegistry,ITEM_CHAIN,ITEM_FLOWER,ITEM_STONE},
        sign::{SignPose,StyleAction},dye_palette::DyeColor,mobs::{Mob,MobKind}};
    let mut w=World::new(68101);
    let items=ItemRegistry::new();let mut s=crate::survival::SurvivalState::new();
    s.mode=crate::survival::GameMode::Survival;s.add_exhaustion(1.25);
    s.effects.apply(EffectKind::Absorption,0,90.);assert!(s.restore_absorption(3.));
    s.effects.apply_java_periodic(EffectKind::Poison,1,1200);
    let at=IVec3::new(8,160,8);let pose=SignPose::Standing(3);
    w.set_block_quiet(pose.support(at),STONE);assert!(w.place_sign(at,pose));
    assert!(w.set_sign_text(at,pose.id(),0,["Açude".into(),String::new(),String::new(),String::new()]));
    assert!(w.apply_sign_style(at,0,StyleAction::Dye(DyeColor::Blue)));
    assert!(w.apply_sign_style(at,0,StyleAction::Glow(true)));assert!(w.apply_sign_style(at,0,StyleAction::Wax));
    for (i,id) in [HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z].into_iter().enumerate(){
        w.set_block_quiet(IVec3::new(3+i as i32*2,160,4),id);
    }
    let hive=IVec3::new(12,160,8);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));s.inventory.slots[3]=Some(crate::hive_bundle::extract(&mut w,hive,&mut s.hive_bundles,&items).unwrap());
    let hive=IVec3::new(12,160,4);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));let bee=w.bees.bees.last_mut().unwrap();
    bee.phase=crate::bee::Phase::Seek;bee.pos=Vec3::new(12.5,160.5,3.5);let id=bee.id;
    assert!(w.bees.feed_qa(id,ITEM_FLOWER));
    let f=crate::item_frame::ItemFrame::placed_variant(IVec3::new(11,160,11),IVec3::new(0,0,1),true).unwrap();
    w.set_block_quiet(f.support(),STONE);w.set_block_quiet(f.at,AIR);assert!(w.place_item_frame(f));
    assert!(w.insert_frame_item(f,ItemStack::new(&items,ITEM_CHAIN,1),&items));
    let p=crate::painting::Painting{at:IVec3::new(4,160,11),facing:1,variant:"test_fixture".into(),width:1,height:1};
    w.set_block_quiet(p.at+IVec3::new(0,0,-1),STONE);w.set_block_quiet(p.at,AIR);assert!(w.place_painting(p));
    let squid_pos=Vec3::new(6.5,150.5,6.5);w.set_block_quiet(squid_pos.block_pos(),WATER);
    let squid=Mob::new(MobKind::Squid,squid_pos,1001);assert!(w.set_squid_records(&crate::squid::snapshot(&[squid])));
    let sheep=crate::farm_save::FarmRecord{id:1212,kind:MobKind::Sheep,pos:Vec3::new(5.5,161.,9.5),yaw:0.,health:6.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::Blue,egg_seconds_left:None,extra:None};
    w.set_farm_records(&[sheep]).unwrap();
    let o=IVec3::new(2,160,10);w.set_block_quiet(o,crate::observer::block(0,false));w.set_block_quiet(o+crate::observer::offset(0),DIRT);
    crate::redstone::Redstone::new().tick(&mut w,0.05);
    w.restock_clock=crate::village_restock::DayStamp::new(7,0.31);
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_STONE,5));
    let pos=Vec3::new(8.5,161.,11.5);let p=PlayerSave::new(pos,0.,0.,pos,s);
    let mut p=p;
    p.survival.inventory.slots[4]=Some(ItemStack::new(&items,crate::item::ITEM_OAK_HANGING_SIGN,2));
    p.survival.inventory.slots[5]=Some(ItemStack::new(&items,crate::item::ITEM_ARMOR_STAND,1));
    p.survival.inventory.slots[6]=Some(ItemStack::new(&items,crate::item::ITEM_FLOWER_POT,1));
    let stand=crate::armor_stand::Stand::new(Vec3::new(14.5,161.,13.5),0.).unwrap();
    assert!(w.restore_armor_stands(vec![stand],&items));
    let pot_at=IVec3::new(6,160,12);w.set_block_quiet(pot_at,crate::flower_pot::Pot(2).id());
    let bytes=game_to_bytes(&w,Some(&p),&Default::default());
    for magic in [b"FEX1",b"ABS1",b"IFM2",b"EPH1",b"SQI1",b"GFI1",b"SGN1",b"BEE2",b"BGR2",b"SCF3",b"OBS1",b"VRC2",b"PNF1",b"HVB2",b"SGS2",b"HNY1",b"CHN1",b"OAX1",b"HSG1",b"AST2",b"POT1"]{
        assert!(bytes.windows(4).any(|x|x==magic),"{magic:?}");
    }
    let back=game_from_bytes(&bytes).unwrap();assert_eq!(back.versao,75);assert_eq!(w.armor_stands(),back.world.armor_stands());assert_eq!(back.world.get_block(pot_at),crate::flower_pot::Pot(2).id());
    assert_eq!(w.sign_texts(),back.world.sign_texts());assert_eq!(w.bees,back.world.bees);
    assert_eq!(w.paintings(),back.world.paintings());assert_eq!(w.item_frames(),back.world.item_frames());
    assert_eq!(w.farm_records(),back.world.farm_records());assert_eq!(w.squid_records(),back.world.squid_records());
    assert_eq!(w.restock_clock,back.world.restock_clock);
    let st=back.player.unwrap();assert_eq!(st.survival.hive_bundles,p.survival.hive_bundles);
    assert_eq!(st.survival.absorption(),3.);
    assert_eq!(game_to_bytes(&back.world,Some(&st),&Default::default()),bytes);
    println!("DECO_ALL_MIXED_SAVE_OK envelopes=21 previous=13 new=8 exact_reencode=1 v75=1");
}

#[cfg(test)]
#[inline(never)]
fn cumulative_probe_run(f:impl FnOnce()){f();}
#[cfg(test)]
#[test]
fn decoracao_animais_mixed_envelopes_all_twenty_four(){
    // This synthetic fixture keeps dozens of independent, fully decoded
    // worlds and byte comparisons in one debug test frame. Its stack is
    // test-local; ordinary decoder, App and serializer tests use default stacks.
    std::thread::Builder::new().name("forty-save-footers-fixture".into())
        .stack_size(8 * 1024 * 1024).spawn(cumulative_forty_save_footers_fixture)
        .expect("fixture thread").join().expect("fixture proof");
}

#[cfg(test)]
fn cumulative_forty_save_footers_fixture(){
    use crate::{block::{STONE,AIR,HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z,WATER,DIRT},
        math::Vec3,item::{ItemStack,ItemRegistry,ITEM_CHAIN,ITEM_FLOWER,ITEM_STONE},
        sign::{SignPose,StyleAction},dye_palette::DyeColor,mobs::{Mob,MobKind}};
    let mut w=World::new(68101);
    let items=ItemRegistry::new();let mut s=crate::survival::SurvivalState::new();
    s.mode=crate::survival::GameMode::Survival;s.add_exhaustion(1.25);
    s.effects.apply(EffectKind::Absorption,0,90.);assert!(s.restore_absorption(3.));
    s.effects.apply_java_periodic(EffectKind::Poison,1,1200);
    let at=IVec3::new(8,160,8);let pose=SignPose::Standing(3);
    w.set_block_quiet(pose.support(at),STONE);assert!(w.place_sign(at,pose));
    assert!(w.set_sign_text(at,pose.id(),0,["Açude".into(),String::new(),String::new(),String::new()]));
    assert!(w.apply_sign_style(at,0,StyleAction::Dye(DyeColor::Blue)));
    assert!(w.apply_sign_style(at,0,StyleAction::Glow(true)));assert!(w.apply_sign_style(at,0,StyleAction::Wax));
    for (i,id) in [HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z].into_iter().enumerate(){
        w.set_block_quiet(IVec3::new(3+i as i32*2,160,4),id);
    }
    let hive=IVec3::new(12,160,8);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));s.inventory.slots[3]=Some(crate::hive_bundle::extract(&mut w,hive,&mut s.hive_bundles,&items).unwrap());
    let hive=IVec3::new(12,160,4);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));let bee=w.bees.bees.last_mut().unwrap();
    bee.phase=crate::bee::Phase::Seek;bee.pos=Vec3::new(12.5,160.5,3.5);let id=bee.id;
    assert!(w.bees.feed_qa(id,ITEM_FLOWER));
    let f=crate::item_frame::ItemFrame::placed_variant(IVec3::new(11,160,11),IVec3::new(0,0,1),true).unwrap();
    w.set_block_quiet(f.support(),STONE);w.set_block_quiet(f.at,AIR);assert!(w.place_item_frame(f));
    assert!(w.insert_frame_item(f,ItemStack::new(&items,ITEM_CHAIN,1),&items));
    let p=crate::painting::Painting{at:IVec3::new(4,160,11),facing:1,variant:"test_fixture".into(),width:1,height:1};
    w.set_block_quiet(p.at+IVec3::new(0,0,-1),STONE);w.set_block_quiet(p.at,AIR);assert!(w.place_painting(p));
    let squid_pos=Vec3::new(6.5,150.5,6.5);w.set_block_quiet(squid_pos.block_pos(),WATER);
    let squid=Mob::new(MobKind::Squid,squid_pos,1001);assert!(w.set_squid_records(&crate::squid::snapshot(&[squid])));
    let sheep=crate::farm_save::FarmRecord{id:1212,kind:MobKind::Sheep,pos:Vec3::new(5.5,161.,9.5),yaw:0.,health:6.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::Blue,egg_seconds_left:None,extra:None};
    w.set_farm_records(&[sheep]).unwrap();
    let o=IVec3::new(2,160,10);w.set_block_quiet(o,crate::observer::block(0,false));w.set_block_quiet(o+crate::observer::offset(0),DIRT);
    crate::redstone::Redstone::new().tick(&mut w,0.05);
    w.restock_clock=crate::village_restock::DayStamp::new(7,0.31);
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_STONE,5));
    let pos=Vec3::new(8.5,161.,11.5);let p=PlayerSave::new(pos,0.,0.,pos,s);
    let mut p=p;
    p.survival.inventory.slots[4]=Some(ItemStack::new(&items,crate::item::ITEM_OAK_HANGING_SIGN,2));
    p.survival.inventory.slots[5]=Some(ItemStack::new(&items,crate::item::ITEM_ARMOR_STAND,1));
    p.survival.inventory.slots[6]=Some(ItemStack::new(&items,crate::item::ITEM_FLOWER_POT,1));
    let stand=crate::armor_stand::Stand::new(Vec3::new(14.5,161.,13.5),0.).unwrap();
    assert!(w.restore_armor_stands(vec![stand],&items));
    let pot_at=IVec3::new(6,160,12);w.set_block_quiet(pot_at,crate::flower_pot::Pot(2).id());
    let before=game_to_bytes(&w,Some(&p),&Default::default());assert_eq!(save_version_of(&before),Some(75));
    let cow=crate::farm_save::FarmRecord{id:3001,kind:MobKind::MooshroomRed,pos:Vec3::new(11.5,162.,11.5),yaw:0.,health:10.,
        juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::White,egg_seconds_left:None,extra:None};
    let brown=crate::farm_save::FarmRecord{id:3003,kind:MobKind::MooshroomBrown,..cow};
    let pig=crate::farm_save::FarmRecord{id:3005,kind:MobKind::Pig,..cow};
    w.set_farm_records(&[sheep,cow,brown,pig]).unwrap();
    let mcf=game_to_bytes(&w,Some(&p),&Default::default());assert_eq!(save_version_of(&mcf),Some(66));assert!(game_from_bytes(&mcf).is_ok());
    assert!(w.set_pig_saddle_ids(&[3005]));
    let pgs=game_to_bytes(&w,Some(&p),&Default::default());assert_eq!(save_version_of(&pgs),Some(73));
    let pet=crate::wolf::WolfRecord{id:3011,rng:9,pos:Vec3::new(8.5,163.,8.5),yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,collar:crate::dye_palette::DyeColor::Red,variant:crate::wolf_variant::WolfVariant::Pale,armor:None};
    let wild=crate::wolf::WolfRecord{id:3013,rng:11,health:7.,anger:12.,tamed:false,sitting:false,..pet};
    assert!(w.set_wolf_records(&[pet,wild]));
    let bytes=game_to_bytes(&w,Some(&p),&Default::default());
    let strip=|b:&[u8],inner:u32|{let f=b.len()-4-12;let n=u32::from_le_bytes(b[f..f+4].try_into().unwrap())as usize;
        let mut x=b[..f-n].to_vec();x[4..8].copy_from_slice(&inner.to_le_bytes());let crc=crc32(&x);x.extend_from_slice(&crc.to_le_bytes());x};
    assert_eq!(strip(&bytes,73),pgs);assert_eq!(strip(&pgs,66),mcf);
    let mut tail=bytes.len()-4;
    for(magic,inner,size)in [(b"WLF1",73,0),(b"PGS1",66,0),(b"MCF4",75,8),(b"POT1",74,8),(b"AST2",72,0),
        (b"HSG1",68,8),(b"OAX1",65,8),(b"CHN1",64,8),(b"HNY1",61,8),(b"SGS2",60,0),(b"HVB2",63,0),
        (b"PNF1",62,0),(b"VRC2",59,0),(b"OBS1",58,0),(b"SCF3",57,8),(b"BGR2",56,0),(b"BEE2",55,0),
        (b"SGN1",54,0),(b"GFI1",53,0),(b"SQI1",52,0),(b"EPH1",51,12),(b"IFM2",50,8),(b"ABS1",49,12)]{
         assert_eq!(&bytes[tail-4..tail],magic);assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
         tail-=if size==0{12+u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize}else{size};
    }
    assert_eq!(&bytes[tail-4..tail],b"FEX1");
    let mut wrong=bytes.clone();let n=wrong.len();wrong[n-12..n-8].copy_from_slice(&76u32.to_le_bytes());let crc=crc32(&wrong[..n-4]);wrong[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&wrong).is_err());
    for magic in [b"FEX1",b"ABS1",b"IFM2",b"EPH1",b"SQI1",b"GFI1",b"SGN1",b"BEE2",b"BGR2",b"SCF3",b"OBS1",b"VRC2",b"PNF1",b"HVB2",b"SGS2",b"HNY1",b"CHN1",b"OAX1",b"HSG1",b"AST2",b"POT1",b"MCF4",b"PGS1",b"WLF1"]{
        assert!(bytes.windows(4).any(|x|x==magic),"{magic:?}");
    }
    let back=game_from_bytes(&bytes).unwrap();assert_eq!(back.versao,76);assert_eq!(back.world.wolf_records().len(),2);assert_eq!(back.world.pig_saddle_ids(),&[3005]);assert_eq!(w.armor_stands(),back.world.armor_stands());assert_eq!(back.world.get_block(pot_at),crate::flower_pot::Pot(2).id());
    assert_eq!(w.sign_texts(),back.world.sign_texts());assert_eq!(w.bees,back.world.bees);
    assert_eq!(w.paintings(),back.world.paintings());assert_eq!(w.item_frames(),back.world.item_frames());
    assert_eq!(w.farm_records(),back.world.farm_records());assert_eq!(w.squid_records(),back.world.squid_records());
    assert_eq!(w.restock_clock,back.world.restock_clock);
    let st=back.player.unwrap();assert_eq!(st.survival.hive_bundles,p.survival.hive_bundles);
    assert_eq!(st.survival.absorption(),3.);
    assert_eq!(game_to_bytes(&back.world,Some(&st),&Default::default()),bytes);
    let mut legacy=back.world;assert!(legacy.set_wolf_records(&[]));assert!(legacy.set_pig_saddle_ids(&[]));legacy.set_farm_records(&[sheep]).unwrap();
    assert_eq!(game_to_bytes(&legacy,Some(&st),&Default::default()),before);
    let ids:Vec<_>=items.ids().collect();assert_eq!(ids.len(),ids.iter().collect::<std::collections::HashSet<_>>().len());
    assert_eq!(crate::texture::TILE_MOOSHROOM_RED_SHEET,crate::texture::TILE_BRICK_ITEM+1);
    assert_eq!(crate::mob_model::EntitySheet::WolfWild.layer(),crate::texture::TILE_WOLF_SHEET);
    assert_eq!(crate::texture::TILE_BARREL_TOP,crate::texture::TILE_DISPENSER_VERTICAL+1);
    assert_eq!(crate::texture::TILE_BARREL_OPEN,crate::texture::TILE_BARREL_TOP+3);
    assert_eq!(crate::texture::TILE_RABBIT_STEW,crate::texture::TILE_BARREL_OPEN+1);
    assert_eq!(crate::texture::TILE_WOLF_COLLAR_FIRST as u32,crate::texture::TILE_BARREL_TOP as u32+4+8);
    assert_eq!(crate::texture::TILE_ARMADILLO_SCUTE,crate::texture::TILE_WOLF_COLLAR_FIRST+if cfg!(feature="qa-wolf-entity-atlas"){0}else{16});
    assert_eq!(crate::texture::TILE_WOLF_ARMOR_ITEM,crate::texture::TILE_ARMADILLO_SCUTE+3);
    assert_eq!(crate::texture::TILE_SALMON_BUCKET,crate::texture::TILE_WOLF_ARMOR_ITEM+1);
    assert_eq!(crate::texture::TILE_SWEET_BERRY_FIRST,crate::texture::TILE_SALMON_SHEET+1);
    assert_eq!(crate::texture::TILE_WITCH_BODY,crate::texture::TILE_SWEET_BERRIES+1);
    assert_eq!(crate::texture::TILE_NOTE_BLOCK,crate::texture::TILE_WITCH_HAT+1);
    assert_eq!(crate::texture::TILE_NOTE_PARTICLE,crate::texture::TILE_NOTE_BLOCK+1);
    assert_eq!(crate::texture::TILE_CAVE_VINE_FIRST,crate::texture::TILE_NOTE_PARTICLE+1);
    assert_eq!(crate::texture::TILE_PUFFERFISH_BUCKET,crate::texture::TILE_GLOW_BERRIES+1);
    assert_eq!(crate::texture::TILE_PUFFERFISH_SHEET,crate::texture::TILE_PUFFERFISH_BUCKET+1);
    assert_eq!(crate::texture::TILE_TROPICAL_FISH_BUCKET,crate::texture::TILE_PUFFERFISH_SHEET+1);
    assert_eq!(crate::texture::TILE_SLIME_BALL,crate::texture::TILE_TROPICAL_FISH_BUCKET+15);
    assert_eq!(crate::texture::TILE_SLIME_SHEET,crate::texture::TILE_SLIME_BALL+1);
    assert_eq!(crate::texture::TILE_MAGMA_CUBE_SHEET,crate::texture::TILE_SLIME_SHEET+1);
    assert_eq!(crate::texture::TILE_HUSK_SHEET,crate::texture::TILE_MAGMA_CUBE_SHEET+1);
    assert_eq!(crate::texture::TILE_CAVE_SPIDER_SHEET,crate::texture::TILE_HUSK_SHEET+1);
    assert_eq!(crate::texture::TILE_TIPPED_ARROW_FIRST,crate::texture::TILE_CAVE_SPIDER_SHEET+1);
    assert_eq!(crate::texture::TILE_STRAY_BODY,crate::texture::TILE_TIPPED_ARROW_FIRST+12);
    assert_eq!(crate::texture::TILE_STRAY_CLOTHING,crate::texture::TILE_STRAY_BODY+1);
    assert_eq!(crate::texture::TILE_LINGERING_FIRST,crate::texture::TILE_STRAY_CLOTHING+1);
    assert_eq!(crate::texture::TILE_LINGERING_PARTICLE_FIRST,crate::texture::TILE_LINGERING_FIRST+12);
    assert_eq!(crate::texture::TILE_REDSTONE_BLOCK,crate::texture::TILE_LINGERING_PARTICLE_FIRST+8);
    assert_eq!(crate::texture::TILE_COBWEB,crate::texture::TILE_REDSTONE_BLOCK+1);
    // 92 camadas reservadas das Câmaras QA entre a teia e as cavernas.
    assert_eq!(crate::texture::TILE_SMOOTH_BASALT_SIDE,crate::texture::TILE_COBWEB+93);
    assert_eq!(crate::texture::TILE_SMITHING_TABLE_TOP,(1099+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_FERRARIA_LAST,(1143+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_CANDLE_COLORED_FIRST,(1144+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_VELA_CORDA_LAST,(1171+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_PALE_STRIPPED_SIDE,(1172+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_JARDIM_PALIDO_LAST,(1187+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_CHAINMAIL_HELMET,(1188+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_FORTALEZAS_LAST,(1192+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::atlas_layers(),crate::texture::TILE_BETULA_LAST as u32+1+8+6+3+13+12+3+2+2+u32::from(crate::texture::SPECIES_LOG_END_LAYERS)+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // + faixa Cidade Ancestral QA +6 raposa +3 urso +13 panda/bambu +12 fauna infernal +3 cerco
    assert_eq!(crate::texture::TILE_RESTANTES_LAST,(1023+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_PALE_OAK_LOG_SIDE,crate::texture::TILE_RESTANTES_LAST+1);
    assert_eq!(crate::texture::TILE_NEW_MOBS_LAST,(1043+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_SUSPICIOUS_SAND_FIRST,(1044+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_ARQUEOLOGIA_LAST,(1089+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_ALLAY_BODY,(1090+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::TILE_RESTANTES2_LAST,(1098+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    assert_eq!(crate::texture::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258)
    assert_eq!(crate::texture::TILE_PRISMARINE,crate::texture::TILE_BASTION_LAST+1);
    assert_eq!(crate::texture::atlas_layers(),crate::texture::TILE_LINGERING_PARTICLE_FIRST as u32+8+2+92+40+11+10+12+6+15+20+46+9+45+28+16+5+11+4+38+5+8+6+3+13+12+3+2+2+u32::from(crate::texture::SPECIES_LOG_END_LAYERS)+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +3 cerco +3 urso +6 raposa + menores + mansao + restantes + mobs novos + arqueologia + mobs restantes + ferraria + vela/corda + jardim palido + fortalezas
    // O envelope QA de avanços é identificado pelo tipo e pode
    // envolver uma versão nativa maior, sem quebrar nenhum rodapé.
    let a=crate::advancement::Advancement::from_local("story/qa_deco_animals",
        br#"{"criteria":{"done":{"trigger":"minecraft:tick"}}}"#,
        &crate::vanilla_data::TagBake::default(),|_|None).unwrap();
    let catalog=crate::advancement::Catalog::new(vec![a]).unwrap();
    let mut progress=crate::advancement::Progress::default();
    assert_eq!(progress.observe(&catalog,crate::advancement::Event::Tick).len(),1);
    let wrapped=crate::advancement::wrap_qa_save(bytes.clone(),&progress).unwrap();
    assert_eq!(save_version_of(&wrapped),Some(69));assert!(game_from_bytes(&wrapped).is_err());
    let (inner,restored)=crate::advancement::split_qa_save(&wrapped).unwrap();
    assert_eq!(save_version_of(&inner),Some(76));assert_eq!(inner,bytes);assert_eq!(restored,progress);
    assert_eq!(crate::advancement::wrap_qa_save(inner,&restored).unwrap(),wrapped);
    println!("GENERAL_ADVANCEMENT_25_FOOTERS_OK outer=69 native=76 prior=24 exact=1 ordinary_refusal=1");
    println!("DECO_ANIMAL_ALL_SAVE_OK envelopes=24 previous=13 deco=8 animal=3 exact_inner=2 exact_reencode=1 legacy_restored=1 corrupt=1 ids=1 v76=1");

    // Even without the jukebox feature, reserved version 70 must wrap
    // a native 76, and only the explicit external→native direction is valid.
    {
        use crate::dispenser::{self as machine,Kind,State};
        let at=IVec3::new(1,161,2);let old=w.get_block(at);
        w.set_block_quiet(at,machine::block(State{kind:Kind::Dropper,facing:1,triggered:true}));
        w.dispensers.schedule(at,Kind::Dropper);
        let only=game_to_bytes(&w,Some(&p),&Default::default());
        let f=only.len()-4-12;assert_eq!(save_version_of(&only),Some(70));assert_eq!(&only[f+8..f+12],b"DPT1");
        assert_eq!(u32::from_le_bytes(only[f+4..f+8].try_into().unwrap()),76);
        let got=game_from_bytes(&only).unwrap();assert_eq!(got.world.dispensers.records().next(),Some((at,200000,Kind::Dropper)));
        assert_eq!(got.world.wolf_records(),w.wolf_records());assert_eq!(got.versao,70);
        let mut reordered=only[..only.len()-4].to_vec();
        reordered.extend_from_slice(&[0;53]);reordered.extend_from_slice(&53u32.to_le_bytes());
        reordered.extend_from_slice(&70u32.to_le_bytes());reordered.extend_from_slice(b"WLF1");
        reordered[4..8].copy_from_slice(&76u32.to_le_bytes());let crc=crc32(&reordered);
        reordered.extend_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&reordered).is_err());
        w=got.world;w.set_block_quiet(at,old);
        assert_eq!(game_to_bytes(&w,Some(&p),&Default::default()),bytes);
        println!("NATIVE_MACHINE_ONLY_OK outer=70 native=76 pending=200000 reordered=1 bytes_restored=1");
    }

    #[cfg(feature="experimental-jukebox")]
    {
        use crate::{jukebox::{SongCatalog,JUKEBOX_BLOCK,disc_id},dispenser::{self as m,Kind,State}};
        let serialize_new=|w:&World,p:&PlayerSave|{
            let e=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
            let worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(w.seed,d)).collect();
            let others:Vec<_>=worlds.iter().map(|w|(w,&e)).collect();
            game_to_bytes_with_discoveries(w.seed,w,p,&e,&others,&Weather::new(w.seed),None,&Default::default())
        };
        let native=serialize_new(&w,&p).unwrap();assert_eq!(native,bytes);
        let jb=IVec3::new(1,170,1);let old_jb=w.get_block(jb);w.set_block_quiet(jb,JUKEBOX_BLOCK);
        let catalog=SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:synthetic","description":"fixture","length_in_seconds":4,"comparator_output":9}"#.to_vec())]);
        w.set_jukebox_catalog(&catalog);
        let mut disc=ItemStack::new(&items,disc_id("cat").unwrap(),1);disc.name=ItemName::new("Açude misto");
        assert!(w.jukebox_automation_insert(jb,&mut Some(disc)).is_some());
        for _ in 0..17{w.tick_jukeboxes(|_|true);}
        let baseline67=serialize_new(&w,&p).unwrap();assert_eq!(save_version_of(&baseline67),Some(67));
        assert_eq!(save_version_of(crate::jukebox_archive::split_game(&baseline67).unwrap().base.as_ref()),Some(76));
        let machine=IVec3::new(1,161,2);let prior_machine=w.get_block(machine);
        w.set_block_quiet(machine,m::block(State{kind:Kind::Dropper,facing:1,triggered:true}));
        w.dispensers.schedule(machine,Kind::Dropper);
        let hive=p.survival.inventory.slots[3].take().unwrap();assert!(hive.hive_payload.is_some());
        let inv=w.dispensers.inventories.get_mut(&machine).unwrap();inv.slots[0]=Some(hive);inv.slots[1]=Some(disc);
        let mut prior=None;
        for _ in 0..2{
            let bytes=serialize_new(&w,&p).unwrap();assert_eq!(save_version_of(&bytes),Some(70));
            let (inner67,payload)=split_machine_outer(&bytes).unwrap();assert_eq!(save_version_of(&inner67),Some(67));
            let split=crate::jukebox_archive::split_game(&inner67).unwrap();
            let body=split.base.as_ref();assert_eq!(save_version_of(body),Some(76));
            let mut tail=body.len()-4;
            for(magic,inner,size)in [(b"WLF1",73,0),(b"PGS1",66,0),(b"MCF4",75,8),(b"POT1",74,8),(b"AST2",72,0),
                (b"HSG1",68,8),(b"OAX1",65,8),(b"CHN1",64,8),(b"HNY1",61,8),(b"SGS2",60,0),(b"HVB2",63,0),
                (b"PNF1",62,0),(b"VRC2",59,0),(b"OBS1",58,0),(b"SCF3",57,8),(b"BGR2",56,0),(b"BEE2",55,0),
                (b"SGN1",54,0),(b"GFI1",53,0),(b"SQI1",52,0),(b"EPH1",51,12),(b"IFM2",50,8),(b"ABS1",49,12)]{
                assert_eq!(&body[tail-4..tail],magic);assert_eq!(u32::from_le_bytes(body[tail-8..tail-4].try_into().unwrap()),inner);
                tail-=if size==0{12+u32::from_le_bytes(body[tail-12..tail-8].try_into().unwrap())as usize}else{size};
            }
            assert_eq!(&body[tail-4..tail],b"FEX1");
            assert!(game_from_bytes(&inner67).is_err(),"machine/claim absent from native body");
            let no_jbx=wrap_machine_payload(body.to_vec(),payload).unwrap();assert!(game_from_bytes(&no_jbx).is_err());
            assert!(crate::jukebox_archive::wrap_game(bytes.clone(),&Default::default(),true,|_|true).is_err(),"reject reordered wrappers");
            let mut corrupt=bytes.clone();let n=corrupt.len();corrupt[n-12..n-8].copy_from_slice(&70u32.to_le_bytes());
            let crc=crc32(&corrupt[..n-4]);corrupt[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&corrupt).is_err());
            let avn=crate::advancement::wrap_qa_save(bytes.clone(),&progress).unwrap();
            assert_eq!(save_version_of(&avn),Some(69));assert!(game_from_bytes(&avn).is_err());
            let (recovered,got_progress)=crate::advancement::split_qa_save(&avn).unwrap();
            assert_eq!(recovered,bytes);assert_eq!(got_progress,progress);
            assert_eq!(crate::advancement::wrap_qa_save(recovered,&got_progress).unwrap(),avn);
            if let Some(ref earlier)=prior{assert_eq!(earlier,&bytes);}else{prior=Some(bytes);}
            let got=game_from_bytes(prior.as_ref().unwrap()).unwrap();assert_eq!(got.versao,70);
            assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);assert_eq!(got.world.jukebox_record(jb).unwrap().stack,disc);
            assert_eq!(got.world.dispensers.records().next(),Some((machine,200000,Kind::Dropper)));
            assert_eq!(got.world.dispensers.inventories[&machine].slots[0],Some(hive));
            assert_eq!(got.world.dispensers.inventories[&machine].slots[1],Some(disc));
            assert_eq!(got.world.wolf_records(),w.wolf_records());assert_eq!(got.world.pig_saddle_ids(),w.pig_saddle_ids());
            assert_eq!(got.world.armor_stands(),w.armor_stands());assert_eq!(got.world.paintings(),w.paintings());
            assert_eq!(got.world.sign_texts(),w.sign_texts());assert_eq!(got.world.bees,w.bees);
            assert_eq!(got.world.farm_records(),w.farm_records());
            let loaded=got.player.unwrap();assert_eq!(loaded.survival.hive_bundles,p.survival.hive_bundles);
            w=got.world;p=loaded;
        }
        // V80 is the outermost gameplay envelope. All 26 previous
        // wrappers remain exact, including both jukebox and machine.
        {
            use crate::villager_farm::{FarmState,PrivateInventory};
            use crate::village::{Profession,VillagerData};
            let mut farmer=Mob::new(MobKind::Villager,Vec3::new(8.5,161.,10.5),80901);
            let home=IVec3::new(8,160,9);farmer.villager=Some(VillagerData::new(Some(Profession::Farmer),home,home,home,home));
            let state=VillageState::default();
            let serialize_farm=|w:&World,p:&PlayerSave,mob:&Mob|{
                let plain=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                    enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
                let e=SaveExtras{village:Some(VillageSave{state:&state,mobs:std::slice::from_ref(mob)}),..plain};
                let worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(w.seed,d)).collect();
                let others:Vec<_>=worlds.iter().map(|w|(w,&plain)).collect();
                game_to_bytes_with_discoveries(w.seed,w,p,&e,&others,&Weather::new(w.seed),None,&Default::default())
            };
            let prior=serialize_farm(&w,&p,&farmer).unwrap();assert_eq!(save_version_of(&prior),Some(70));
            let mut stock=PrivateInventory::default();stock.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_SEEDS,5));
            let mut farm=FarmState::default();farm.inventories.insert(farmer.id,stock.clone());w.villager_farm=Some(farm);
            for _ in 0..2{
                let bytes=serialize_farm(&w,&p,&farmer).unwrap();assert_eq!(save_version_of(&bytes),Some(80));
                let (inner,payload)=split_villager_inventory(&bytes).unwrap();assert_eq!(inner,prior);assert!(payload.starts_with(b"VIN1"));
                let avn=crate::advancement::wrap_qa_save(bytes.clone(),&progress).unwrap();assert_eq!(save_version_of(&avn),Some(69));
                let (recovered,got_progress)=crate::advancement::split_qa_save(&avn).unwrap();assert_eq!(recovered,bytes);assert_eq!(got_progress,progress);
                assert!(game_from_bytes(&avn).is_err());
                // Old machine/jukebox cannot claim the new outer version as inner.
                let (_,machine_payload)=split_machine_outer(&prior).unwrap();assert!(wrap_machine_payload(bytes.clone(),machine_payload).is_err());
                assert!(crate::jukebox_archive::wrap_game(bytes.clone(),&Default::default(),true,|_|true).is_err());
                let mut bad=bytes.clone();let n=bad.len();bad[n-12..n-8].copy_from_slice(&80u32.to_le_bytes());let crc=crc32(&bad[..n-4]);bad[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
                let got=game_from_bytes(&bytes).unwrap();assert_eq!(got.versao,80);assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                assert_eq!(got.village_mobs[0].id,farmer.id);assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                assert_eq!(got.world.dispensers.inventories[&machine].slots[0],Some(hive));
                assert_eq!(serialize_farm(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0]).unwrap(),bytes);
                w=got.world;p=got.player.unwrap();farmer=got.village_mobs[0].clone();
            }
            let v80=serialize_farm(&w,&p,&farmer).unwrap();
            let mut breed=crate::villager_breed::BreedState::default();
            let life=crate::villager_breed::Life{age:6000,food:3};
            breed.records.insert(farmer.id,life);w.villager_breed=Some(breed);
            for _ in 0..2{
                let bytes=serialize_farm(&w,&p,&farmer).unwrap();assert_eq!(save_version_of(&bytes),Some(84));
                let (inner,payload)=split_villager_breed(&bytes).unwrap();assert_eq!(inner,v80);assert!(payload.starts_with(b"VBL1"));
                let avn=crate::advancement::wrap_qa_save(bytes.clone(),&progress).unwrap();assert_eq!(save_version_of(&avn),Some(69));
                let (recovered,got_progress)=crate::advancement::split_qa_save(&avn).unwrap();assert_eq!(recovered,bytes);assert_eq!(got_progress,progress);
                assert!(game_from_bytes(&avn).is_err());
                let mut bad=bytes.clone();let n=bad.len();bad[n-12..n-8].copy_from_slice(&70u32.to_le_bytes());let crc=crc32(&bad[..n-4]);bad[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
                let got=game_from_bytes(&bytes).unwrap();assert_eq!(got.versao,84);
                assert_eq!(got.world.villager_breed.as_ref().unwrap().life(farmer.id),life);
                assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                assert_eq!(got.world.dispensers.inventories[&machine].slots[0],Some(hive));
                assert_eq!(serialize_farm(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0]).unwrap(),bytes);
                w=got.world;p=got.player.unwrap();farmer=got.village_mobs[0].clone();
            }
            // V78 sits inside V80/V84 but outside all 26 native/machine
            // wrappers. The signed progress archive remains external.
            {
                use crate::endgame::{Projectile,ProjectileKind,ProjectileOrigin};
                let baseline84=serialize_farm(&w,&p,&farmer).unwrap();
                let mut end=EndgameState::default();
                let mut flight=Projectile::new(ProjectileKind::PlayerArrow,Vec3::new(8.5,171.,8.5),Vec3::new(12.,0.25,0.),4.).with_origin(ProjectileOrigin::Player);
                flight.age=0.25;flight.recoverable=true;end.projectiles.push(flight);
                let save_with=|w:&World,p:&PlayerSave,mob:&Mob,end:&EndgameState|{
                    let plain=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                        enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
                    let e=SaveExtras{village:Some(VillageSave{state:&state,mobs:std::slice::from_ref(mob)}),endgame:Some(end),..plain};
                    let worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(w.seed,d)).collect();
                    let others:Vec<_>=worlds.iter().map(|w|(w,&plain)).collect();
                    game_to_bytes_with_discoveries(w.seed,w,p,&e,&others,&Weather::new(w.seed),None,&Default::default()).unwrap()
                };
                let bytes=save_with(&w,&p,&farmer,&end);assert_eq!(save_version_of(&bytes),Some(84));
                let (inside80,_)=split_villager_breed(&bytes).unwrap();
                let (inside78,_)=split_villager_inventory(&inside80).unwrap();assert_eq!(save_version_of(&inside78),Some(78));
                let (inside70,flight_bytes)=crate::projectile_archive::split_game(&inside78).unwrap();assert_eq!(inside70,prior);
                // Reorder PJF1 over V80 is prohibited even with rebuilt CRC.
                let mut reversed=crate::projectile_archive::wrap_game(v80.clone(),[(Dimension::Overworld,&end)]);
                assert!(game_from_bytes(&reversed).is_err());
                reversed.clear();assert!(!flight_bytes.is_empty());
                let outer=crate::advancement::wrap_qa_save(bytes.clone(),&progress).unwrap();
                let (decoded,progress2)=crate::advancement::split_qa_save(&outer).unwrap();assert_eq!(decoded,bytes);assert_eq!(progress2,progress);
                assert!(game_from_bytes(&outer).is_err());
                let mut saved=bytes;
                for _ in 0..2{
                    let got=game_from_bytes(&saved).unwrap();assert_eq!(got.versao,84);
                    assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
                    assert_eq!(got.world.villager_breed.as_ref().unwrap().life(farmer.id),life);
                    assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                    assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                    assert_eq!(got.world.dispensers.inventories[&machine].slots[0],Some(hive));
                    let next=save_with(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame);
                    assert_eq!(next,saved);saved=next;
                }
                end.projectiles.clear();assert_eq!(save_with(&w,&p,&farmer,&end),baseline84);
                println!("GENERAL_PROJECTILE_30_FOOTERS_OK advancement=69 breed=84 farm=80 flight=78 machine=70 jukebox=67 native=76 exact=1 reopens=2 reversed=1 removal=1");
                // Add BAR1 to the complete chain, not merely a separate
                // machine fixture. Both placed storage and an item carrier
                // force the native marker before JBX1 and DPT1, while
                // the trajectory and village state stay external.
                let barrel_pos=IVec3::new(2,170,2);
                let old_barrel_cell=w.get_block(barrel_pos);
                let barrel_item=ItemStack::new(&items,crate::item::ITEM_BARREL,2);
                w.set_block_quiet(barrel_pos,crate::barrel::Facing(4).id());
                w.dispensers.inventories.get_mut(&machine).unwrap().slots[2]=Some(barrel_item);
                end.projectiles.push(flight);
                let all=save_with(&w,&p,&farmer,&end);
                let (v80,_) =split_villager_breed(&all).unwrap();
                let (v78,_) =split_villager_inventory(&v80).unwrap();
                let (v70,_) =crate::projectile_archive::split_game(&v78).unwrap();
                let (v67,_) =split_machine_outer(&v70).unwrap();
                let jbx=crate::jukebox_archive::split_game(&v67).unwrap();
                assert_eq!(save_version_of(&all),Some(84));
                assert_eq!(save_version_of(&v80),Some(80));
                assert_eq!(save_version_of(&v78),Some(78));
                assert_eq!(save_version_of(&v70),Some(70));
                assert_eq!(save_version_of(&v67),Some(67));
                let native=jbx.base.as_ref();assert_eq!(save_version_of(native),Some(77));
                let mut tail=native.len()-4;
                for(magic,inner,size)in [(b"BAR1",76,8),(b"WLF1",73,0),(b"PGS1",66,0),(b"MCF4",75,8),(b"POT1",74,8),(b"AST2",72,0),
                   (b"HSG1",68,8),(b"OAX1",65,8),(b"CHN1",64,8),(b"HNY1",61,8),(b"SGS2",60,0),(b"HVB2",63,0),
                   (b"PNF1",62,0),(b"VRC2",59,0),(b"OBS1",58,0),(b"SCF3",57,8),(b"BGR2",56,0),(b"BEE2",55,0),
                   (b"SGN1",54,0),(b"GFI1",53,0),(b"SQI1",52,0),(b"EPH1",51,12),(b"IFM2",50,8),(b"ABS1",49,12)]{
                    assert_eq!(&native[tail-4..tail],magic);
                    assert_eq!(u32::from_le_bytes(native[tail-8..tail-4].try_into().unwrap()),inner);
                    tail-=if size==0{12+u32::from_le_bytes(native[tail-12..tail-8].try_into().unwrap())as usize}else{size};
                }
                assert_eq!(&native[tail-4..tail],b"FEX1");
                // Malformed BAR1 inner V78 must never be accepted as native.
                let mut bad_native=native.to_vec();let n=bad_native.len();
                bad_native[n-12..n-8].copy_from_slice(&78u32.to_le_bytes());
                let crc=crc32(&bad_native[..n-4]);bad_native[n-4..].copy_from_slice(&crc.to_le_bytes());
                assert!(game_from_bytes(&bad_native).is_err());
                let signed=crate::advancement::wrap_qa_save(all.clone(),&progress).unwrap();
                assert_eq!(save_version_of(&signed),Some(69));assert!(game_from_bytes(&signed).is_err());
                let (mut reopened,again)=crate::advancement::split_qa_save(&signed).unwrap();assert_eq!(again,progress);
                assert_eq!(reopened,all);
                for _ in 0..2{
                    let got=game_from_bytes(&reopened).unwrap();assert_eq!(got.versao,84);
                    assert_eq!(got.world.get_block(barrel_pos),crate::barrel::Facing(4).id());
                    assert_eq!(got.world.dispensers.inventories[&machine].slots[2],Some(barrel_item));
                    assert_eq!(got.world.dispensers.inventories[&machine].slots[0],Some(hive));
                    assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                    assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
                    assert_eq!(got.world.villager_breed.as_ref().unwrap().life(farmer.id),life);
                    assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                    let next=save_with(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame);
                    assert_eq!(next,reopened);reopened=next;
                }
                assert_eq!(crate::advancement::wrap_qa_save(reopened,&again).unwrap(),signed);
                #[cfg(feature="experimental-hidden-effects")]
                {
                    // Exercise both wrappers over the actual 31-footer state,
                    // not a synthetic version header. AVN1 remains outside.
                    use crate::beacon::{BeaconState,BeaconSelection,BeaconSecondary};
                    let pos=IVec3::new(10,195,10);
                    let old_cell=w.get_block(pos);
                    w.set_block_quiet(pos,crate::block::BEACON);
                    let selected=BeaconState::selected(BeaconSelection{primary:EffectKind::Speed,secondary:BeaconSecondary::Upgrade});
                    let legacy=BeaconState{explicit_secondary:None,..selected};
                    let mut pp=p.clone();
                    pp.survival.apply_player_effect(EffectKind::Speed,0,180.);
                    pp.survival.apply_player_effect(EffectKind::Speed,1,17.);
                    assert!(pp.survival.hidden_effects.is_some());
                    let mut plain_player=pp.clone();plain_player.survival.hidden_effects=None;
                    let encode_mode=|w:&World,p:&PlayerSave,mob:&Mob,end:&EndgameState,beacon:BeaconState,packed:bool|{
                        let beacons=HashMap::from([(pos,beacon)]);
                        let plain=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                            enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
                        let e=SaveExtras{village:Some(VillageSave{state:&state,mobs:std::slice::from_ref(mob)}),endgame:Some(end),beacons:Some(&beacons),..plain};
                        let worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(w.seed,d)).collect();
                        let others:Vec<_>=worlds.iter().map(|w|(w,&plain)).collect();
                        game_to_bytes_with_discoveries_mode(w.seed,w,p,&e,&others,&Weather::new(w.seed),None,&Default::default(),packed).unwrap()
                    };
                    let encode=|w:&World,p:&PlayerSave,mob:&Mob,end:&EndgameState,beacon:BeaconState|encode_mode(w,p,mob,end,beacon,false);
                    let before=encode(&w,&plain_player,&farmer,&end,legacy);
                    let only_beacon=encode(&w,&plain_player,&farmer,&end,selected);
                    let cumulative=encode(&w,&pp,&farmer,&end,selected);
                    assert_eq!(save_version_of(&before),Some(84));
                    assert_eq!(save_version_of(&only_beacon),Some(83));
                    assert_eq!(save_version_of(&cumulative),Some(92));
                    let strip=|bytes:&[u8],magic:&[u8;4]|{
                        let foot=bytes.len()-16;
                        assert_eq!(&bytes[foot+8..foot+12],magic);
                        let len=u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
                        let mut inner=bytes[..foot-len].to_vec();inner[4..8].copy_from_slice(&bytes[foot+4..foot+8]);
                        let crc=crc32(&inner);inner.extend_from_slice(&crc.to_le_bytes());inner
                    };
                    assert_eq!(strip(&cumulative,HIDDEN_EFFECTS_FOOTER),only_beacon);
                    assert_eq!(strip(&only_beacon,BEACON_SELECTION_FOOTER),before);
                    let signed=crate::advancement::wrap_qa_save(cumulative.clone(),&progress).unwrap();
                    let (mut recovered,pr)=crate::advancement::split_qa_save(&signed).unwrap();assert_eq!(pr,progress);
                    for _ in 0..2{
                        let got=game_from_bytes(&recovered).unwrap();
                        assert_eq!(got.versao,92);
                        assert_eq!(got.beacons[&pos],selected);
                        assert_eq!(got.player.as_ref().unwrap().survival.hidden_effects,pp.survival.hidden_effects);
                        assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
                        assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[2],Some(barrel_item));
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,recovered);recovered=next;
                    }
                    assert_eq!(crate::advancement::wrap_qa_save(recovered,&pr).unwrap(),signed);
                    let mut bad=only_beacon.clone();let n=bad.len();bad[n-12..n-8].copy_from_slice(&92u32.to_le_bytes());
                    let crc=crc32(&bad[..n-4]);bad[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
                    let mut duplicate=cumulative.clone();let n=duplicate.len();duplicate[n-12..n-8].copy_from_slice(&92u32.to_le_bytes());
                    let crc=crc32(&duplicate[..n-4]);duplicate[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&duplicate).is_err());
                    // WLF2/3 replace the WLF1 slot, rather than adding
                    // another wrapper. Exercise both below all 33 envelopes.
                    let old_wolves=w.wolf_records().to_vec();
                    let mut wolves=old_wolves.clone();
                    let idx=wolves.iter().position(|r|r.tamed).unwrap();
                    wolves[idx].collar=crate::dye_palette::DyeColor::Blue;
                    for (version,tag,variant) in [(79,b"WLF2",crate::wolf_variant::WolfVariant::Pale),
                        (82,b"WLF3",crate::wolf_variant::WolfVariant::Snowy)]{
                        wolves[idx].variant=variant;assert!(w.set_wolf_records(&wolves));
                        let mixed=encode(&w,&pp,&farmer,&end,selected);
                        let inner83=strip(&mixed,HIDDEN_EFFECTS_FOOTER);
                        let inner84=strip(&inner83,BEACON_SELECTION_FOOTER);
                        let (inner80,_)=split_villager_breed(&inner84).unwrap();
                        let (inner78,_)=split_villager_inventory(&inner80).unwrap();
                        let (inner70,_)=crate::projectile_archive::split_game(&inner78).unwrap();
                        let (inner67,_)=split_machine_outer(&inner70).unwrap();
                        let jbx=crate::jukebox_archive::split_game(&inner67).unwrap();
                        let native=jbx.base.as_ref();let tail=native.len()-4;
                        assert_eq!(&native[tail-4..tail],b"BAR1");
                        assert_eq!(u32::from_le_bytes(native[tail-8..tail-4].try_into().unwrap()),version);
                        assert_eq!(&native[tail-12..tail-8],tag);
                        let mut recovered=crate::advancement::wrap_qa_save(mixed.clone(),&progress).unwrap();
                        for _ in 0..2{
                            let (plain,pr)=crate::advancement::split_qa_save(&recovered).unwrap();
                            let got=game_from_bytes(&plain).unwrap();
                            assert_eq!(got.world.wolf_records(),wolves.as_slice());
                            let again=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                            assert_eq!(again,mixed);let next=crate::advancement::wrap_qa_save(again,&pr).unwrap();
                            assert_eq!(next,recovered);recovered=next;
                        }
                    }
                    assert!(w.set_wolf_records(&old_wolves));
                    assert_eq!(encode(&w,&pp,&farmer,&end,selected),cumulative);
                    println!("GENERAL_WOLF_ALT_33_FOOTERS_OK collar=79 variants=82 legacy=76 above=92 advancement=69 reopens=4 downgrade_exact=1");
                    let mut variant_wolves=old_wolves.clone();
                    variant_wolves[idx].variant=crate::wolf_variant::WolfVariant::Snowy;
                    variant_wolves[idx].collar=crate::dye_palette::DyeColor::Blue;
                    assert!(w.set_wolf_records(&variant_wolves));
                    let no_tatu=encode(&w,&pp,&farmer,&end,selected);
                    let tatu=crate::armadillo::ArmadilloRecord{id:8871,rng:11,pos:Vec3::new(14.5,171.,8.5),yaw:0.,health:10.,roll_left:2.,juvenile_ticks:0,cooldown_ticks:0};
                    for (version,tag,tatu) in [(81,b"ARD1",tatu),(85,b"ARD2",crate::armadillo::ArmadilloRecord{cooldown_ticks:5999,..tatu})]{
                    assert!(w.set_armadillo_records(&[tatu]));
                    let mixed=encode(&w,&pp,&farmer,&end,selected);
                    let inner83=strip(&mixed,HIDDEN_EFFECTS_FOOTER);
                    let inner84=strip(&inner83,BEACON_SELECTION_FOOTER);
                    let (inner80,_)=split_villager_breed(&inner84).unwrap();
                    let (inner78,_)=split_villager_inventory(&inner80).unwrap();
                    let (inner70,_)=crate::projectile_archive::split_game(&inner78).unwrap();
                    let (inner67,_)=split_machine_outer(&inner70).unwrap();
                    let jbx=crate::jukebox_archive::split_game(&inner67).unwrap();let native=jbx.base.as_ref();
                    let tail=native.len()-4;
                    assert_eq!(&native[tail-4..tail],b"BAR1");
                    assert_eq!(u32::from_le_bytes(native[tail-8..tail-4].try_into().unwrap()),version);
                    assert_eq!(&native[tail-12..tail-8],tag);
                    assert_eq!(u32::from_le_bytes(native[tail-16..tail-12].try_into().unwrap()),82);
                    let mut recovered=crate::advancement::wrap_qa_save(mixed.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let (bytes,pr)=crate::advancement::split_qa_save(&recovered).unwrap();
                        let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.armadillo_records(),&[tatu]);
                        assert_eq!(got.world.wolf_records(),variant_wolves.as_slice());
                        let again=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(again,mixed);let next=crate::advancement::wrap_qa_save(again,&pr).unwrap();
                        assert_eq!(next,recovered);recovered=next;
                    }
                    assert!(w.set_armadillo_records(&[]));
                    assert_eq!(encode(&w,&pp,&farmer,&end,selected),no_tatu);
                    if version==81{println!("GENERAL_ARMADILLO_34_FOOTERS_OK armadillo=81 wolf=82 outer=92 advancement=69 reopens=2 removal_exact=1");}
                    }
                    assert!(w.set_wolf_records(&old_wolves));
                    assert_eq!(encode(&w,&pp,&farmer,&end,selected),cumulative);
                    println!("GENERAL_ARMADILLO_AGES_34_FOOTERS_OK armadillo=85 legacy=81 wolf=82 outer=92 advancement=69 reopens=4 removal_exact=1");
                    cumulative_probe_run(||{
                    // Same causal 34-wrapper state with a named worn
                    // armor piece. WFA1 carries only equipment metadata.
                    assert!(w.set_wolf_records(&variant_wolves));
                    let aged_tatu=crate::armadillo::ArmadilloRecord{cooldown_ticks:5999,..tatu};
                    assert!(w.set_armadillo_records(&[aged_tatu]));
                    let before_armor=encode(&w,&pp,&farmer,&end,selected);
                    let mut armor=ItemStack::new(&items,crate::item::ITEM_WOLF_ARMOR,1);
                    armor.durability=Some(39);armor.name=crate::item::ItemName::new("Guardião");
                    variant_wolves[idx].armor=Some(armor);
                    assert!(w.set_wolf_records(&variant_wolves));
                    let mixed=encode(&w,&pp,&farmer,&end,selected);
                    let inner83=strip(&mixed,HIDDEN_EFFECTS_FOOTER);
                    let inner84=strip(&inner83,BEACON_SELECTION_FOOTER);
                    let (inner80,_)=split_villager_breed(&inner84).unwrap();
                    let (inner78,_)=split_villager_inventory(&inner80).unwrap();
                    let (inner70,_)=crate::projectile_archive::split_game(&inner78).unwrap();
                    let (inner67,_)=split_machine_outer(&inner70).unwrap();
                    let jbx=crate::jukebox_archive::split_game(&inner67).unwrap();let native=jbx.base.as_ref();let tail=native.len()-4;
                    assert_eq!(&native[tail-4..tail],b"BAR1");
                    assert_eq!(u32::from_le_bytes(native[tail-8..tail-4].try_into().unwrap()),88);
                    assert_eq!(&native[tail-12..tail-8],b"WFA1");
                    assert_eq!(u32::from_le_bytes(native[tail-16..tail-12].try_into().unwrap()),85);
                    let mut recovered=crate::advancement::wrap_qa_save(mixed.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let (bytes,pr)=crate::advancement::split_qa_save(&recovered).unwrap();
                        let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.armadillo_records(),&[aged_tatu]);
                        assert_eq!(got.world.wolf_records(),variant_wolves.as_slice());
                        assert_eq!(got.world.wolf_records()[idx].armor,Some(armor));
                        let again=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(again,mixed);let next=crate::advancement::wrap_qa_save(again,&pr).unwrap();
                        assert_eq!(next,recovered);recovered=next;
                    }
                    cumulative_probe_run(||{
                    // Combine the two fish profiles inside the existing
                    // beacon/hidden wrappers over the 35-state animal world.
                    use crate::cod::{BucketFishHealth,CodRecord,FishSpecies};
                    use crate::item::{ITEM_COD_BUCKET,ITEM_SALMON_BUCKET};
                    let cp=Vec3::new(6.5,151.3,6.5);
                    let cod=CodRecord{species:FishSpecies::Cod,puff:crate::pufferfish::PuffState::Small,tropical:None,id:111,pos:cp,yaw:0.,health:2,name:ItemName::new("Nemo")};
                    let salmon=CodRecord{species:FishSpecies::Salmon,puff:crate::pufferfish::PuffState::Small,tropical:None,id:112,pos:cp+Vec3::new(1.,0.,0.),yaw:0.4,health:1,name:ItemName::new("Rio")};
                    assert!(w.cod_records().is_empty());assert!(pp.survival.inventory.slots[7].is_none());
                    assert!(w.dispensers.inventories[&machine].slots[3].is_none());
                    let mut cb=ItemStack::new(&items,ITEM_COD_BUCKET,1);cb.name=cod.name;cb.fish_bucket_health=BucketFishHealth::new(2);
                    let mut sb=ItemStack::new(&items,ITEM_SALMON_BUCKET,1);sb.name=salmon.name;sb.fish_bucket_health=BucketFishHealth::new(1);
                    let mut fish_player=pp.clone();fish_player.survival.inventory.slots[7]=Some(cb);
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[3]=Some(sb);
                    assert!(w.set_cod_records(&[cod,salmon]));
                    let combined=encode(&w,&fish_player,&farmer,&end,selected);
                    let outer83=strip(&combined,HIDDEN_EFFECTS_FOOTER);assert_eq!(save_version_of(&outer83),Some(83));
                    let outer96=strip(&outer83,BEACON_SELECTION_FOOTER);assert_eq!(save_version_of(&outer96),Some(96));
                    let outer94=strip(&outer96,b"FSPF");assert_eq!(save_version_of(&outer94),Some(94));
                    let bare84=strip(&outer94,b"FSF1");assert_eq!(save_version_of(&bare84),Some(84));
                    assert!(game_from_bytes(&bare84).is_err(),"fish markers must not be silently lost");
                    let mut recovered=crate::advancement::wrap_qa_save(combined.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let (bytes,pr)=crate::advancement::split_qa_save(&recovered).unwrap();
                        let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.cod_records(),&[cod,salmon]);
                        assert_eq!(got.player.as_ref().unwrap().survival.inventory.slots[7],Some(cb));
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[3],Some(sb));
                        assert_eq!(got.world.wolf_records(),variant_wolves.as_slice());
                        assert_eq!(got.world.armadillo_records(),&[aged_tatu]);
                        assert_eq!(got.player.as_ref().unwrap().survival.hidden_effects,fish_player.survival.hidden_effects);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,combined);
                        let signed=crate::advancement::wrap_qa_save(next,&pr).unwrap();
                        assert_eq!(signed,recovered);recovered=signed;
                    }
                    let mut extra=end.clone();
                    let mut arrow=Projectile::new(ProjectileKind::DispenserArrow,Vec3::new(9.5,171.,8.5),
                        Vec3::new(12.,0.25,0.),3.).with_origin(ProjectileOrigin::Dispenser{pos:machine});
                    arrow.recoverable=true;extra.projectiles.push(arrow);
                    let plain=encode(&w,&fish_player,&farmer,&extra,selected);
                    let named=ItemStack{name:crate::item::ItemName::new("Flecha 38"),..ItemStack::new(&items,crate::item::ITEM_ARROW,1)};
                    extra.projectiles[1].arrow_pickup=Some(named);
                    let all98=encode(&w,&fish_player,&farmer,&extra,selected);
                    let to_flight=|bytes:&[u8]|{
                        let v83=strip(bytes,HIDDEN_EFFECTS_FOOTER);let v96=strip(&v83,BEACON_SELECTION_FOOTER);
                        let v94=strip(&v96,b"FSPF");let v84=strip(&v94,b"FSF1");
                        let (v80,_)=split_villager_breed(&v84).unwrap();let (flight,_)=split_villager_inventory(&v80).unwrap();flight
                    };
                    let v98=to_flight(&all98);assert_eq!(save_version_of(&v98),Some(98));
                    let (inside78,_)=arrow_pickup_profile::split_game(&v98).unwrap();assert_eq!(inside78,to_flight(&plain));
                    let mut signed=crate::advancement::wrap_qa_save(all98.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let (bytes,pr)=crate::advancement::split_qa_save(&signed).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.endgame.projectiles,extra.projectiles);assert_eq!(got.world.cod_records(),&[cod,salmon]);
                        assert_eq!(got.world.wolf_records(),variant_wolves.as_slice());assert_eq!(got.world.armadillo_records(),&[aged_tatu]);
                        assert_eq!(got.player.as_ref().unwrap().survival.hidden_effects,fish_player.survival.hidden_effects);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all98);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed);signed=again;
                    }
                    let mut witch=Mob::new(MobKind::Witch,Vec3::new(10.5,171.,10.5),9501);
                    witch.health=15.;witch.witch.drink.begin(crate::witch::Drink::Healing);
                    let wr=crate::witch::snapshot(std::slice::from_ref(&witch));assert!(w.set_witch_records(&wr));
                    let shot=Projectile::splash(witch.pos+Vec3::new(0.,1.52,0.),Vec3::new(15.,3.,0.),crate::witch::splash_item(crate::alchemy::EffectKind::Poison))
                        .with_origin(ProjectileOrigin::Mob{kind:MobKind::Witch,id:witch.id});
                    extra.projectiles.push(shot);
                    let all95=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all95,HIDDEN_EFFECTS_FOOTER);let v96=strip(&v83,BEACON_SELECTION_FOOTER);
                    let v94=strip(&v96,b"FSPF");let v95=strip(&v94,b"FSF1");assert_eq!(save_version_of(&v95),Some(95));
                    let (v84,_)=crate::witch::split(&v95).unwrap();assert_eq!(save_version_of(&v84),Some(84));
                    let mut signed95=crate::advancement::wrap_qa_save(all95.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let (bytes,pr)=crate::advancement::split_qa_save(&signed95).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.witch_records(),wr);assert_eq!(got.endgame.projectiles,extra.projectiles);
                        assert_eq!(got.world.cod_records(),&[cod,salmon]);
                        assert_eq!(got.world.wolf_records(),variant_wolves.as_slice());assert_eq!(got.world.armadillo_records(),&[aged_tatu]);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all95);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed95);signed95=again;
                    }
                    cumulative_probe_run(||{
                    let note_pos=IVec3::new(2,171,2);let old_note=w.get_block(note_pos);
                    let note_id=crate::note_block::block(crate::note_block::State{note:17,powered:true});
                    let note_item=ItemStack::new(&items,crate::item::ITEM_NOTE_BLOCK,2);
                    assert!(w.dispensers.inventories[&machine].slots[8].is_none());
                    w.set_block_quiet(note_pos,note_id);w.dispensers.inventories.get_mut(&machine).unwrap().slots[8]=Some(note_item);
                    let all93=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all93,HIDDEN_EFFECTS_FOOTER);let v96=strip(&v83,BEACON_SELECTION_FOOTER);
                    let v94=strip(&v96,b"FSPF");let v95=strip(&v94,b"FSF1");let(v84,_)=crate::witch::split(&v95).unwrap();
                    let(v80,_)=split_villager_breed(&v84).unwrap();let(v98,_)=split_villager_inventory(&v80).unwrap();
                    let(v78,_)=arrow_pickup_profile::split_game(&v98).unwrap();let(v70,_)=crate::projectile_archive::split_game(&v78).unwrap();
                    let(v67,_)=split_machine_outer(&v70).unwrap();let split=crate::jukebox_archive::split_game(&v67).unwrap();
                    let native=split.base.as_ref();assert_eq!(save_version_of(native),Some(93));let n=native.len();
                    assert_eq!(&native[n-8..n-4],b"NTE1");assert_eq!(u32::from_le_bytes(native[n-12..n-8].try_into().unwrap()),77);
                    let mut signed93=crate::advancement::wrap_qa_save(all93.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let (bytes,pr)=crate::advancement::split_qa_save(&signed93).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.get_block(note_pos),note_id);assert_eq!(got.world.dispensers.inventories[&machine].slots[8],Some(note_item));
                        assert_eq!(got.world.witch_records(),wr);assert_eq!(got.endgame.projectiles,extra.projectiles);
                        assert_eq!(got.world.cod_records(),&[cod,salmon]);assert_eq!(got.world.wolf_records(),variant_wolves.as_slice());assert_eq!(got.world.armadillo_records(),&[aged_tatu]);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all93);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed93);signed93=again;
                    }
                    cumulative_probe_run(||{
                    let puffer=CodRecord{species:FishSpecies::Pufferfish,puff:crate::pufferfish::PuffState::Full,tropical:None,id:113,
                        pos:cp+Vec3::new(2.,0.,0.),yaw:0.3,health:2,name:ItemName::new("Bola")};
                    let mut pb=ItemStack::new(&items,crate::item::ITEM_PUFFERFISH_BUCKET,1);
                    pb.name=puffer.name;pb.fish_bucket_health=BucketFishHealth::new(2);
                    assert!(w.dispensers.inventories[&machine].slots[4].is_none());
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[4]=Some(pb);
                    assert!(w.set_cod_records(&[cod,salmon,puffer]));
                    let all99=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all99,HIDDEN_EFFECTS_FOOTER);let v99=strip(&v83,BEACON_SELECTION_FOOTER);
                    assert_eq!(save_version_of(&v99),Some(99));
                    let bare96=strip(&v99,b"PFRF");assert_eq!(save_version_of(&bare96),Some(96));
                    assert!(game_from_bytes(&bare96).is_err());
                    let mut signed99=crate::advancement::wrap_qa_save(all99.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let(bytes,pr)=crate::advancement::split_qa_save(&signed99).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.cod_records(),&[cod,salmon,puffer]);assert_eq!(got.world.dispensers.inventories[&machine].slots[4],Some(pb));
                        assert_eq!(got.world.get_block(note_pos),note_id);assert_eq!(got.world.witch_records(),wr);
                        assert_eq!(got.endgame.projectiles,extra.projectiles);assert_eq!(got.world.wolf_records(),variant_wolves.as_slice());
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all99);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed99);signed99=again;
                    }
                    cumulative_probe_run(||{
                    let pattern=crate::tropical_fish::TropicalVariant::from_index(2718).unwrap();
                    let trop=CodRecord{species:FishSpecies::Tropical,puff:crate::pufferfish::PuffState::Small,tropical:Some(pattern),
                        id:114,pos:cp+Vec3::new(3.,0.,0.),yaw:0.6,health:1,name:ItemName::new("Coral")};
                    let mut tb=ItemStack::new(&items,crate::item::ITEM_TROPICAL_FISH_BUCKET,1);
                    tb.name=trop.name;tb.fish_bucket_health=BucketFishHealth::tropical(1,pattern);
                    assert!(w.dispensers.inventories[&machine].slots[5].is_none());
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[5]=Some(tb);
                    assert!(w.set_cod_records(&[cod,salmon,puffer,trop]));
                    let all102=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all102,HIDDEN_EFFECTS_FOOTER);let v102=strip(&v83,BEACON_SELECTION_FOOTER);
                    assert_eq!(save_version_of(&v102),Some(102));
                    let bare99=strip(&v102,b"TRFF");assert_eq!(save_version_of(&bare99),Some(99));
                    assert!(game_from_bytes(&bare99).is_err());
                    let mut signed102=crate::advancement::wrap_qa_save(all102.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let(bytes,pr)=crate::advancement::split_qa_save(&signed102).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);assert_eq!(got.world.dispensers.inventories[&machine].slots[5],Some(tb));
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[4],Some(pb));assert_eq!(got.world.get_block(note_pos),note_id);
                        assert_eq!(got.world.witch_records(),wr);assert_eq!(got.endgame.projectiles,extra.projectiles);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all102);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed102);signed102=again;
                    }
                    cumulative_probe_run(||{
                    let slime=Mob::new_slime(MobKind::Slime,Vec3::new(12.5,171.,10.5),10001,4).unwrap();
                    let sr=crate::slime::snapshot(&[slime]);assert!(w.set_slime_records(&sr));
                    let all100=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all100,HIDDEN_EFFECTS_FOOTER);let v102=strip(&v83,BEACON_SELECTION_FOOTER);
                    let v99=strip(&v102,b"TRFF");let v96=strip(&v99,b"PFRF");let v94=strip(&v96,b"FSPF");
                    let v100=strip(&v94,b"FSF1");assert_eq!(save_version_of(&v100),Some(100));
                    let (v95,payload)=crate::slime::split(&v100).unwrap();assert_eq!(save_version_of(&v95),Some(95));assert!(!payload.is_empty());
                    let mut signed100=crate::advancement::wrap_qa_save(all100.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let(bytes,pr)=crate::advancement::split_qa_save(&signed100).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.slime_records(),sr);assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[5],Some(tb));assert_eq!(got.world.witch_records(),wr);
                        assert_eq!(got.endgame.projectiles,extra.projectiles);assert_eq!(got.world.get_block(note_pos),note_id);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all100);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed100);signed100=again;
                    }
                    cumulative_probe_run(||{
                    let mut husk=Mob::new(MobKind::Husk,Vec3::new(14.5,171.,10.5),10301);
                    husk.health=12.;husk.husk.wet=600;husk.husk.converting=Some(123);husk.husk.clock=0.025;
                    let hr=crate::husk::snapshot(&[husk]);assert!(w.set_husk_records(&hr));
                    let all103=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all103,HIDDEN_EFFECTS_FOOTER);let v102=strip(&v83,BEACON_SELECTION_FOOTER);
                    let v99=strip(&v102,b"TRFF");let v96=strip(&v99,b"PFRF");let v94=strip(&v96,b"FSPF");
                    let v103=strip(&v94,b"FSF1");assert_eq!(save_version_of(&v103),Some(103));
                    let(v100,payload)=crate::husk::split(&v103).unwrap();assert_eq!(save_version_of(&v100),Some(100));assert!(!payload.is_empty());
                    let mut signed103=crate::advancement::wrap_qa_save(all103.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let(bytes,pr)=crate::advancement::split_qa_save(&signed103).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.husk_records(),hr);assert_eq!(got.world.slime_records(),sr);assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);
                        assert_eq!(got.world.witch_records(),wr);assert_eq!(got.endgame.projectiles,extra.projectiles);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all103);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed103);signed103=again;
                    }
                    cumulative_probe_run(||{
                    let mut cave=Mob::new(MobKind::CaveSpider,Vec3::new(15.5,171.,10.5),10401);
                    cave.health=8.;cave.effects.apply_java_duration(EffectKind::Speed,0,9.);
                    let cr=crate::cave_spider::snapshot(&[cave]);assert!(w.set_cave_spider_records(&cr));
                    let all104=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all104,HIDDEN_EFFECTS_FOOTER);let v102=strip(&v83,BEACON_SELECTION_FOOTER);
                    let v99=strip(&v102,b"TRFF");let v96=strip(&v99,b"PFRF");let v94=strip(&v96,b"FSPF");
                    let v104=strip(&v94,b"FSF1");assert_eq!(save_version_of(&v104),Some(104));
                    let(v103,payload)=crate::cave_spider::split(&v104).unwrap();assert_eq!(save_version_of(&v103),Some(103));assert!(!payload.is_empty());
                    let mut signed104=crate::advancement::wrap_qa_save(all104.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let(bytes,pr)=crate::advancement::split_qa_save(&signed104).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.cave_spider_records(),cr);assert_eq!(got.world.husk_records(),hr);assert_eq!(got.world.slime_records(),sr);
                        assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);assert_eq!(got.world.witch_records(),wr);assert_eq!(got.endgame.projectiles,extra.projectiles);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all104);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed104);signed104=again;
                    }
                    cumulative_probe_run(||{
                    let mut stray=Mob::new(MobKind::Stray,Vec3::new(14.5,171.,12.5),10601);stray.shoot_cooldown=0.7;
                    let tr=crate::tipped_arrow::snapshot_strays(&[stray]);assert!(w.set_stray_records(&tr));
                    let slow=crate::tipped_arrow::item_for_key("slowness").unwrap();
                    let mut tipped=Projectile::new(ProjectileKind::DispenserArrow,Vec3::new(9.5,171.,11.5),Vec3::new(12.,0.25,0.),3.)
                        .with_origin(ProjectileOrigin::Dispenser{pos:machine});
                    tipped.recoverable=true;tipped.arrow_effect=crate::tipped_arrow::effect(slow);
                    let stack=ItemStack{name:ItemName::new("Flecha 46"),..ItemStack::new(&items,slow,1)};tipped.arrow_pickup=Some(stack);
                    let mut custom=Projectile::new(ProjectileKind::SkeletonArrow,Vec3::new(10.5,172.,11.5),Vec3::new(10.,1.,0.),3.)
                        .with_origin(ProjectileOrigin::Mob{kind:MobKind::Stray,id:stray.id});
                    custom.arrow_effect=Some(crate::tipped_arrow::stray_effect());extra.projectiles.extend([tipped,custom]);
                    let all106=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all106,HIDDEN_EFFECTS_FOOTER);let v102=strip(&v83,BEACON_SELECTION_FOOTER);
                    let v99=strip(&v102,b"TRFF");let v96=strip(&v99,b"PFRF");let v94=strip(&v96,b"FSPF");
                    let v106=strip(&v94,b"FSF1");assert_eq!(save_version_of(&v106),Some(106));
                    let(v104,payload)=crate::tipped_arrow::split(&v106).unwrap();assert_eq!(save_version_of(&v104),Some(104));assert!(!payload.is_empty());
                    let mut signed106=crate::advancement::wrap_qa_save(all106.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let(bytes,pr)=crate::advancement::split_qa_save(&signed106).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.world.stray_records(),tr);assert_eq!(got.world.cave_spider_records(),cr);
                        assert_eq!(got.world.husk_records(),hr);assert_eq!(got.world.slime_records(),sr);
                        assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);assert_eq!(got.world.witch_records(),wr);
                        assert_eq!(got.endgame.projectiles,extra.projectiles);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all106);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed106);signed106=again;
                    }
                    cumulative_probe_run(||{
                    // V105 is a separately signed root; AVN1 is not stacked
                    // simultaneously. The exact 45 native layers are preserved.
                    let mut boxes=crate::shulker_box::ShulkerBoxes::default();let box_id=boxes.create_packed().unwrap();
                    let mut packed=ItemStack::new(&items,crate::item::ITEM_SHULKER_BOX,1);
                    packed.shulker_box=Some(box_id);packed.name=crate::item::ItemName::new("Carga 45");
                    let contents=std::array::from_fn(|i|Some(ItemStack::new(&items,crate::item::ITEM_DIAMOND,(i+1)as u8)));
                    boxes.records.get_mut(&box_id).unwrap().chest.slots=contents;
                    assert!(w.dispensers.inventories[&machine].slots[6].is_none());
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[6]=Some(packed);
                    let projected=encode_mode(&w,&fish_player,&farmer,&extra,selected,true);assert_eq!(projected,all106);
                    let rows=shulker_box_profile::collect_machine_carriers([&w],&items).unwrap();
                    let signed105=shulker_box_profile::seal_with_machines(&projected,&boxes,&[],&[],&rows,&items).unwrap();
                    assert_eq!(save_version_of(&signed105),Some(105));assert!(game_from_bytes(&signed105).is_err());
                    for _ in 0..2{
                        let(got,store)=shulker_box_profile::open(&signed105,&items).unwrap();
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[6],Some(packed));assert_eq!(store.contents(box_id).unwrap().slots,contents);
                        assert_eq!(got.endgame.projectiles,extra.projectiles);assert_eq!(got.world.stray_records(),tr);assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);
                        assert_eq!(got.world.cave_spider_records(),cr);assert_eq!(got.world.witch_records(),wr);
                        let projected=encode_mode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos],true);
                        assert_eq!(projected,all106);let rows=shulker_box_profile::collect_machine_carriers([&got.world],&items).unwrap();
                        assert_eq!(shulker_box_profile::seal_with_machines(&projected,&store,&[],&[],&rows,&items).unwrap(),signed105);
                    }
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[6]=None;
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all106);
                    println!("GENERAL_SHULKER_V105_NATIVE45_OK carrier=105 native=45 advancement_separate=69 box_slots=27 tipped=106 fish=102 cave=104 exact=1 reopens=2 ordinary_refused=1 restored=1");
                    });
                    cumulative_probe_run(||{
                    let lingering=crate::lingering::from_splash(crate::alchemy::potion_item(crate::alchemy::PotionSpec{
                        kind:crate::alchemy::PotionKind::Effect(EffectKind::Slowness),variant:crate::alchemy::PotionVariant::Base,splash:true})).unwrap();
                    assert!(extra.lingering.emit(Vec3::new(11.5,171.,13.5),lingering));
                    for _ in 0..25{extra.lingering.tick(0.05,|_|{});}
                    let radius=extra.lingering.clouds[0].radius;
                    let cloudonly=encode(&w,&fish_player,&farmer,&extra,selected);
                    let flight=Projectile::splash(Vec3::new(10.5,173.,12.5),Vec3::new(3.,2.,0.),lingering).with_origin(ProjectileOrigin::Player);
                    extra.projectiles.push(flight);
                    let all108=encode(&w,&fish_player,&farmer,&extra,selected);
                    let v83=strip(&all108,HIDDEN_EFFECTS_FOOTER);let v102=strip(&v83,BEACON_SELECTION_FOOTER);
                    let v99=strip(&v102,b"TRFF");let v96=strip(&v99,b"PFRF");let v94=strip(&v96,b"FSPF");let v108=strip(&v94,b"FSF1");
                    assert_eq!(save_version_of(&v108),Some(108));
                    let(v106,payload)=crate::lingering::split(&v108).unwrap();assert_eq!(save_version_of(&v106),Some(106));assert!(!payload.is_empty());
                    assert!(game_from_bytes(&v106).is_err(),"stripped V108 flight marker must fail closed");
                    let mut signed108=crate::advancement::wrap_qa_save(all108.clone(),&progress).unwrap();
                    for _ in 0..2{
                        let(bytes,pr)=crate::advancement::split_qa_save(&signed108).unwrap();let got=game_from_bytes(&bytes).unwrap();
                        assert_eq!(got.endgame.lingering.clouds.len(),1);let cloud=&got.endgame.lingering.clouds[0];
                        assert_eq!((cloud.item,cloud.age,cloud.radius),(lingering,25,radius));
                        assert_eq!(got.endgame.projectiles,extra.projectiles);assert_eq!(got.world.stray_records(),tr);
                        assert_eq!(got.world.cave_spider_records(),cr);assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);
                        let next=encode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos]);
                        assert_eq!(next,all108);let again=crate::advancement::wrap_qa_save(next,&pr).unwrap();assert_eq!(again,signed108);signed108=again;
                    }
                    cumulative_probe_run(||{
                    let mut boxes=crate::shulker_box::ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
                    let mut packed=ItemStack::new(&items,crate::item::ITEM_SHULKER_BOX,1);
                    packed.shulker_box=Some(id);packed.name=crate::item::ItemName::new("Carga 46");
                    let contents=std::array::from_fn(|i|Some(ItemStack::new(&items,crate::item::ITEM_DIAMOND,(i+1)as u8)));
                    boxes.records.get_mut(&id).unwrap().chest.slots=contents;
                    assert!(w.dispensers.inventories[&machine].slots[6].is_none());w.dispensers.inventories.get_mut(&machine).unwrap().slots[6]=Some(packed);
                    let projected=encode_mode(&w,&fish_player,&farmer,&extra,selected,true);assert_eq!(projected,all108);
                    let rows=shulker_box_profile::collect_machine_carriers([&w],&items).unwrap();
                    let signed=shulker_box_profile::seal_with_machines(&projected,&boxes,&[],&[],&rows,&items).unwrap();
                    assert_eq!(save_version_of(&signed),Some(105));assert!(game_from_bytes(&signed).is_err());
                    for _ in 0..2{
                        let(got,store)=shulker_box_profile::open(&signed,&items).unwrap();
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[6],Some(packed));assert_eq!(store.contents(id).unwrap().slots,contents);
                        assert_eq!(got.endgame.projectiles,extra.projectiles);assert_eq!(got.endgame.lingering.clouds[0].radius,radius);
                        assert_eq!(got.world.cod_records(),&[cod,salmon,puffer,trop]);assert_eq!(got.world.stray_records(),tr);
                        let projected=encode_mode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos],true);
                        assert_eq!(projected,all108);let rows=shulker_box_profile::collect_machine_carriers([&got.world],&items).unwrap();
                        assert_eq!(shulker_box_profile::seal_with_machines(&projected,&store,&[],&[],&rows,&items).unwrap(),signed);
                    }
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[6]=None;
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all108);
                    println!("GENERAL_SHULKER_V105_NATIVE46_OK carrier=105 native=46 advancement_separate=69 box_slots=27 cloud=108 flight=1 exact=1 reopens=2 ordinary_refused=1 restored=1");
                    });
                    assert_eq!(extra.projectiles.pop(),Some(flight));assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),cloudonly);
                    extra.lingering=crate::lingering::Clouds::default();assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all106);
                    println!("GENERAL_LINGERING_TIPPED_47_FOOTERS_OK hidden=92 tropical=102 lingering=108 tipped=106 cloud=1 flight=1 stripped=1 exact=1 reopens=2 removal=1");
                    });
                    extra.projectiles.pop();extra.projectiles.pop();assert!(w.set_stray_records(&[]));
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all104);
                    println!("GENERAL_TIPPED_CAVE_HUSK_SLIME_46_FOOTERS_OK hidden=92 tropical=102 puffer=99 tipped=106 cave=104 husk=103 slime=100 named_pickup=1 exact=1 reopens=2 removal=1");
                    });
                    assert!(w.set_cave_spider_records(&[]));assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all103);
                    println!("GENERAL_CAVE_HUSK_SLIME_TROPICAL_45_FOOTERS_OK hidden=92 tropical=102 puffer=99 cave=104 husk=103 slime=100 witch=95 exact=1 reopens=2 removal=1");
                    });
                    assert!(w.set_husk_records(&[]));assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all100);
                    println!("GENERAL_HUSK_SLIME_TROPICAL_44_FOOTERS_OK hidden=92 tropical=102 puffer=99 husk=103 slime=100 witch=95 exact=1 reopens=2 removal=1");
                    });
                    assert!(w.set_slime_records(&[]));assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all102);
                    println!("GENERAL_SLIME_TROPICAL_43_FOOTERS_OK hidden=92 tropical=102 puffer=99 slime=100 witch=95 note=93 exact=1 reopens=2 removal=1");
                    });
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[5]=None;assert!(w.set_cod_records(&[cod,salmon,puffer]));
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all99);
                    println!("GENERAL_TROPICAL_PUFFER_42_FOOTERS_OK hidden=92 tropical=102 puffer=99 species=96 bucket=94 witch=95 pickup=98 note=93 exact=1 reopens=2 removal=1 stripped=1");
                    });
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[4]=None;assert!(w.set_cod_records(&[cod,salmon]));
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all93);
                    println!("GENERAL_PUFFER_NOTE_WITCH_41_FOOTERS_OK hidden=92 puffer=99 species=96 bucket=94 witch=95 pickup=98 note=93 exact=1 reopens=2 removal=1 stripped=1");
                    });
                    cumulative_probe_run(||{
                    // Compose V105 with the exact native 39-outer chain.
                    // AVN1 (69) is separately scoped by its own signed QA
                    // profile above; do not pretend the two session roots
                    // can be opened together by the normal App.
                    let mut box_store=crate::shulker_box::ShulkerBoxes::default();
                    let box_id=box_store.create_packed().unwrap();
                    let mut packed=ItemStack::new(&items,crate::item::ITEM_SHULKER_BOX,1);
                    packed.shulker_box=Some(box_id);packed.name=crate::item::ItemName::new("Carga 39");
                    let contents=std::array::from_fn(|i|Some(ItemStack::new(&items,crate::item::ITEM_DIAMOND,(i+1)as u8)));
                    box_store.records.get_mut(&box_id).unwrap().chest.slots=contents;
                    assert!(w.dispensers.inventories[&machine].slots[6].is_none());
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[6]=Some(packed);
                    let rows=shulker_box_profile::collect_machine_carriers([&w],&items).unwrap();
                    let projected=encode_mode(&w,&fish_player,&farmer,&extra,selected,true);
                    assert_eq!(projected,all93);
                    let signed105=shulker_box_profile::seal_with_machines(&projected,&box_store,&[],&[],&rows,&items).unwrap();
                    assert_eq!(save_version_of(&signed105),Some(105));assert!(game_from_bytes(&signed105).is_err());
                    for _ in 0..2{
                        let (got,boxes)=shulker_box_profile::open(&signed105,&items).unwrap();
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[6],Some(packed));
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[3],Some(sb));
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[8],Some(note_item));
                        assert_eq!(boxes.contents(box_id).unwrap().slots,contents);
                        let projected=encode_mode(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,got.beacons[&pos],true);
                        assert_eq!(projected,all93);
                        let rows=shulker_box_profile::collect_machine_carriers([&got.world],&items).unwrap();
                        assert_eq!(shulker_box_profile::seal_with_machines(&projected,&boxes,&[],&[],&rows,&items).unwrap(),signed105);
                    }
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[6]=None;
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all93);
                    println!("GENERAL_SHULKER_V105_NATIVE39_OK carrier=105 native=39 advancement_separate=69 box_slots=27 fish=1 note=1 exact=1 reopens=2 ordinary_refused=1 restored=1");
                    });
                    w.set_block_quiet(note_pos,old_note);w.dispensers.inventories.get_mut(&machine).unwrap().slots[8]=None;
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all95);
                    println!("GENERAL_NOTE_WITCH_MACHINE_ANIMAL_FISH_40_FOOTERS_OK hidden=92 species=96 bucket=94 witch=95 pickup=98 note=93 armor=88 advancement=69 exact=1 reopens=2 removal=1");
                    });
                    extra.projectiles.pop();assert!(w.set_witch_records(&[]));
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),all98);
                    println!("GENERAL_WITCH_MACHINE_ANIMAL_FISH_39_FOOTERS_OK hidden=92 species=96 bucket=94 witch=95 pickup=98 flight=78 armor=88 advancement=69 exact=1 reopens=2 removal=1");
                    extra.projectiles[1].arrow_pickup=None;
                    assert_eq!(encode(&w,&fish_player,&farmer,&extra,selected),plain);
                    println!("GENERAL_MACHINE_ANIMAL_FISH_38_FOOTERS_OK hidden=92 species=96 bucket=94 pickup=98 flight=78 armor=88 advancement=69 exact=1 reopens=2 removal=1");
                    assert!(w.set_cod_records(&[]));
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[3]=None;
                    assert_eq!(encode(&w,&pp,&farmer,&end,selected),mixed);
                    println!("GENERAL_ANIMAL_FISH_37_FOOTERS_OK hidden=92 beacon=83 species=96 bucket=94 armor=88 age=85 advancement=69 exact=1 reopens=2 removal=1 stripped=1");
                    });
                    variant_wolves[idx].armor=None;
                    assert!(w.set_wolf_records(&variant_wolves));
                    assert_eq!(encode(&w,&pp,&farmer,&end,selected),before_armor);
                    assert!(w.set_armadillo_records(&[]));
                    assert!(w.set_wolf_records(&old_wolves));
                    assert_eq!(encode(&w,&pp,&farmer,&end,selected),cumulative);
                    println!("GENERAL_WOLF_ARMOR_35_FOOTERS_OK armor=88 ages=85 variants=82 outer=92 advancement=69 reopens=2 named_wear=39 removal_exact=1");
                    });


                    w.set_block_quiet(pos,old_cell);
                    assert_eq!(save_with(&w,&p,&farmer,&end),all);
                    println!("GENERAL_BEACON_HIDDEN_33_FOOTERS_OK advancement=69 hidden=92 beacon=83 inner=84 exact=1 reopens=2 reorder=1 duplicate=1 removal=1");
                }
                // Extend the *same* 31-footer fixture, including BAR1,
                // the live projectile and both village archives. Two
                // item carriers and two live records force FSH1/FSP1.
                {
                    use crate::cod::{BucketFishHealth,CodRecord,FishSpecies};
                    use crate::item::{ITEM_COD_BUCKET,ITEM_SALMON_BUCKET};
                    let cp=Vec3::new(6.5,151.3,6.5);
                    let cod=CodRecord{species:FishSpecies::Cod,puff:crate::pufferfish::PuffState::Small,tropical:None,id:111,pos:cp,yaw:0.,health:2,name:ItemName::new("Nemo")};
                    let salmon=CodRecord{species:FishSpecies::Salmon,puff:crate::pufferfish::PuffState::Small,tropical:None,id:112,pos:cp+Vec3::new(1.,0.,0.),yaw:0.4,health:1,name:ItemName::new("Rio")};
                    assert!(w.cod_records().is_empty());assert!(p.survival.inventory.slots[7].is_none());
                    assert!(w.dispensers.inventories[&machine].slots[3].is_none());
                    let mut cb=ItemStack::new(&items,ITEM_COD_BUCKET,1);
                    cb.name=cod.name;cb.fish_bucket_health=BucketFishHealth::new(2);
                    let mut sb=ItemStack::new(&items,ITEM_SALMON_BUCKET,1);
                    sb.name=salmon.name;sb.fish_bucket_health=BucketFishHealth::new(1);
                    let split_footer=|bytes:&[u8],magic:&[u8;4],inner:u32|{
                        let f=bytes.len()-16;assert_eq!(&bytes[f+8..f+12],magic);
                        assert_eq!(u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap()),inner);
                        let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
                        let mut base=bytes[..f-n].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
                        let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());base
                    };
                    let mut barrel_content=crate::storage::ChestState::new();barrel_content.slots[5]=Some(cb);
                    let barrel_slots=HashMap::from([(barrel_pos,barrel_content)]);
                    let save_with_storage=|w:&World,p:&PlayerSave,mob:&Mob,end:&EndgameState,chests:&HashMap<IVec3,crate::storage::ChestState>|{
                        let plain=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                            enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
                        let e=SaveExtras{village:Some(VillageSave{state:&state,mobs:std::slice::from_ref(mob)}),endgame:Some(end),chests,..plain};
                        let worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(w.seed,d)).collect();
                        let others:Vec<_>=worlds.iter().map(|w|(w,&plain)).collect();
                        game_to_bytes_with_discoveries(w.seed,w,p,&e,&others,&Weather::new(w.seed),None,&Default::default()).unwrap()
                    };
                    assert!(w.set_cod_records(&[cod]));p.survival.inventory.slots[7]=Some(cb);
                    let v94=save_with_storage(&w,&p,&farmer,&end,&barrel_slots);assert_eq!(save_version_of(&v94),Some(94));
                    let bare84=split_footer(&v94,b"FSF1",84);
                    assert!(game_from_bytes(&bare84).is_err(),"bare cod payload");
                    assert!(w.set_cod_records(&[cod,salmon]));
                    w.dispensers.inventories.get_mut(&machine).unwrap().slots[3]=Some(sb);
                    let v96=save_with_storage(&w,&p,&farmer,&end,&barrel_slots);assert_eq!(save_version_of(&v96),Some(96));
                    let inside94=split_footer(&v96,b"FSPF",94);
                    assert!(game_from_bytes(&inside94).is_err(),"bare salmon claim");
                    let inside84=split_footer(&inside94,b"FSF1",84);
                    let (inside80,_)=split_villager_breed(&inside84).unwrap();
                    let (inside78,_)=split_villager_inventory(&inside80).unwrap();
                    let (inside70,_)=crate::projectile_archive::split_game(&inside78).unwrap();
                    let (inside67,_)=split_machine_outer(&inside70).unwrap();
                    let jbx=crate::jukebox_archive::split_game(&inside67).unwrap();
                    let native=jbx.base.as_ref();assert_eq!(save_version_of(native),Some(77));
                    let mut tail=native.len()-4;
                    for(magic,inner,size)in [(b"BAR1",76,8),(b"WLF1",73,0),(b"PGS1",66,0),(b"MCF4",75,8),(b"POT1",74,8),(b"AST2",72,0),
                       (b"HSG1",68,8),(b"OAX1",65,8),(b"CHN1",64,8),(b"HNY1",61,8),(b"SGS2",60,0),(b"HVB2",63,0),
                       (b"PNF1",62,0),(b"VRC2",59,0),(b"OBS1",58,0),(b"SCF3",57,8),(b"BGR2",56,0),(b"BEE2",55,0),
                       (b"SGN1",54,0),(b"GFI1",53,0),(b"SQI1",52,0),(b"EPH1",51,12),(b"IFM2",50,8),(b"ABS1",49,12)]{
                        assert_eq!(&native[tail-4..tail],magic);
                        assert_eq!(u32::from_le_bytes(native[tail-8..tail-4].try_into().unwrap()),inner);
                        tail-=if size==0{12+u32::from_le_bytes(native[tail-12..tail-8].try_into().unwrap())as usize}else{size};
                    }
                    assert_eq!(&native[tail-4..tail],b"FEX1");
                    // A valid CRC is insufficient to authorize reordered
                    // or stripped species/name layers.
                    let mut bad=v96.clone();let n=bad.len();bad[n-12..n-8].copy_from_slice(&96u32.to_le_bytes());
                    let crc=crc32(&bad[..n-4]);bad[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
                    let avn=crate::advancement::wrap_qa_save(v96.clone(),&progress).unwrap();
                    assert_eq!(save_version_of(&avn),Some(69));assert!(game_from_bytes(&avn).is_err());
                    let (mut reopening,got_progress)=crate::advancement::split_qa_save(&avn).unwrap();
                    assert_eq!(got_progress,progress);assert_eq!(reopening,v96);
                    for _ in 0..2{
                        let got=game_from_bytes(&reopening).unwrap();assert_eq!(got.versao,96);
                        assert_eq!(got.world.cod_records(),&[cod,salmon]);
                        assert_eq!(got.player.as_ref().unwrap().survival.inventory.slots[7],Some(cb));
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[3],Some(sb));
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[2],Some(barrel_item));
                        assert_eq!(got.world.dispensers.inventories[&machine].slots[0],Some(hive));
                        assert_eq!(got.world.get_block(barrel_pos),crate::barrel::Facing(4).id());
                        assert_eq!(got.chests[&barrel_pos].slots[5],Some(cb));
                        assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                        assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
                        assert_eq!(got.world.villager_breed.as_ref().unwrap().life(farmer.id),life);
                        assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                        let next=save_with_storage(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame,&got.chests);
                        assert_eq!(next,reopening);reopening=next;
                    }
                    assert_eq!(crate::advancement::wrap_qa_save(reopening,&got_progress).unwrap(),avn);
                    // Remove only the V96 state: exact V94 bytes,
                    // then remove V94: reproduce untouched Geral19.
                    assert!(w.set_cod_records(&[cod]));w.dispensers.inventories.get_mut(&machine).unwrap().slots[3]=None;
                    assert_eq!(save_with_storage(&w,&p,&farmer,&end,&barrel_slots),v94);
                    assert!(w.set_cod_records(&[]));p.survival.inventory.slots[7]=None;
                    assert_eq!(save_with(&w,&p,&farmer,&end),all);
                    println!("GENERAL_FISH_33_FOOTERS_OK advancement=69 species=96 bucket=94 breed=84 farm=80 flight=78 machine=70 jukebox=67 barrel=77 native=76 reopens=2 corrupt=1 stripped=2 removal=2 barrel_fish=1 exact=1");
                }
                // Independent extension of the same 31-layer fixture:
                // V98 is inserted exclusively above V78. Existing plain
                // physical vectors and native/machine bytes are unchanged.
                {
                    let mut extra=end.clone();
                    let mut arrow=Projectile::new(ProjectileKind::DispenserArrow,Vec3::new(9.5,171.,8.5),
                        Vec3::new(12.,0.25,0.),3.).with_origin(ProjectileOrigin::Dispenser{pos:machine});
                    arrow.recoverable=true;extra.projectiles.push(arrow);
                    let plain=save_with(&w,&p,&farmer,&extra);
                    let named=ItemStack{name:crate::item::ItemName::new("Flecha 32"),..ItemStack::new(&items,crate::item::ITEM_ARROW,1)};
                    extra.projectiles[1].arrow_pickup=Some(named);
                    let all98=save_with(&w,&p,&farmer,&extra);
                    let (v80_98,_)=split_villager_breed(&all98).unwrap();
                    let (v98,_)=split_villager_inventory(&v80_98).unwrap();assert_eq!(save_version_of(&v98),Some(98));
                    let (inside78,_)=arrow_pickup_profile::split_game(&v98).unwrap();
                    let (plain80,_)=split_villager_breed(&plain).unwrap();
                    let (plain78,_)=split_villager_inventory(&plain80).unwrap();
                    assert_eq!(inside78,plain78);
                    let signed98=crate::advancement::wrap_qa_save(all98.clone(),&progress).unwrap();
                    assert!(game_from_bytes(&signed98).is_err());let (mut restored,read_progress)=crate::advancement::split_qa_save(&signed98).unwrap();
                    assert_eq!(read_progress,progress);
                    for _ in 0..2{
                        let back=game_from_bytes(&restored).unwrap();assert_eq!(back.endgame.projectiles,extra.projectiles);
                        let next=save_with(&back.world,back.player.as_ref().unwrap(),&back.village_mobs[0],&back.endgame);
                        assert_eq!(next,restored);restored=next;
                    }
                    extra.projectiles[1].arrow_pickup=None;
                    assert_eq!(save_with(&w,&p,&farmer,&extra),plain);
                    assert_eq!(crate::advancement::wrap_qa_save(restored,&read_progress).unwrap(),signed98);
                    println!("GENERAL_ARROW_PICKUP_32_FOOTERS_OK advancement=69 breed=84 farm=80 pickup=98 flight=78 machine=70 jukebox=67 barrel=77 native=76 exact=1 reopens=2 downgrade=1");
                }
                // V95 is outside V84/V80/V78/V70/V67/BAR1, inside signed AVN1.
                // Adding a living witch alone must leave all previous bytes intact.
                let mut witch=Mob::new(MobKind::Witch,Vec3::new(10.5,171.,10.5),9501);
                witch.health=15.;witch.witch.drink.begin(crate::witch::Drink::Healing);
                let witch_records=crate::witch::snapshot(&[witch]);
                assert!(w.set_witch_records(&witch_records));
                let v95=save_with(&w,&p,&farmer,&end);
                assert_eq!(save_version_of(&v95),Some(95));
                let (inside95,payload95)=crate::witch::split(&v95).unwrap();
                assert_eq!(inside95,all);assert!(!payload95.is_empty());
                let signed95=crate::advancement::wrap_qa_save(v95.clone(),&progress).unwrap();
                assert_eq!(save_version_of(&signed95),Some(69));
                assert!(game_from_bytes(&signed95).is_err());
                let (mut again95,progress95)=crate::advancement::split_qa_save(&signed95).unwrap();
                assert_eq!(progress95,progress);
                for _ in 0..2{
                    let got=game_from_bytes(&again95).unwrap();
                    assert_eq!(got.versao,95);
                    assert_eq!(got.world.witch_records(),witch_records);
                    assert_eq!(got.world.get_block(barrel_pos),crate::barrel::Facing(4).id());
                    assert_eq!(got.world.dispensers.inventories[&machine].slots[2],Some(barrel_item));
                    assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                    assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
                    assert_eq!(got.world.villager_breed.as_ref().unwrap().life(farmer.id),life);
                    assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                    let next=save_with(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame);
                    assert_eq!(next,again95);again95=next;
                }
                assert_eq!(crate::advancement::wrap_qa_save(again95,&progress95).unwrap(),signed95);
                // Check an actual witch-owned splash using the same V78 path.
                let shot=Projectile::splash(witch.pos+Vec3::new(0.,1.52,0.),Vec3::new(15.,3.,0.),crate::witch::splash_item(crate::alchemy::EffectKind::Poison))
                    .with_origin(ProjectileOrigin::Mob{kind:MobKind::Witch,id:witch.id});
                end.projectiles.push(shot);
                let mixed=save_with(&w,&p,&farmer,&end);
                let got=game_from_bytes(&mixed).unwrap();
                assert_eq!(got.endgame.projectiles.as_slice(),&[flight,shot]);
                assert_eq!(got.world.witch_records(),witch_records);
                let mixed2=save_with(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame);
                assert_eq!(mixed2,mixed);
                end.projectiles.pop();
                let slime=Mob::new_slime(MobKind::Slime,Vec3::new(12.5,171.,10.5),10001,4).unwrap();
                let slime_records=crate::slime::snapshot(&[slime]);
                assert!(w.set_slime_records(&slime_records));
                let v100=save_with(&w,&p,&farmer,&end);
                assert_eq!(save_version_of(&v100),Some(100));
                let (inside100,payload100)=crate::slime::split(&v100).unwrap();
                assert_eq!(inside100,v95);assert!(!payload100.is_empty());
                let signed100=crate::advancement::wrap_qa_save(v100.clone(),&progress).unwrap();
                assert_eq!(save_version_of(&signed100),Some(69));
                assert!(game_from_bytes(&signed100).is_err());
                let (mut again100,progress100)=crate::advancement::split_qa_save(&signed100).unwrap();
                assert_eq!(progress100,progress);
                for _ in 0..2{
                    let got=game_from_bytes(&again100).unwrap();assert_eq!(got.versao,100);
                    assert_eq!(got.world.slime_records(),slime_records);
                    assert_eq!(got.world.witch_records(),witch_records);
                    assert_eq!(got.world.get_block(barrel_pos),crate::barrel::Facing(4).id());
                    assert_eq!(got.world.dispensers.inventories[&machine].slots[2],Some(barrel_item));
                    assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                    assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
                    assert_eq!(got.world.villager_breed.as_ref().unwrap().life(farmer.id),life);
                    assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                    let next=save_with(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame);
                    assert_eq!(next,again100);again100=next;
                }
                assert_eq!(crate::advancement::wrap_qa_save(again100,&progress100).unwrap(),signed100);
                assert!(w.set_slime_records(&[]));
                assert_eq!(save_with(&w,&p,&farmer,&end),v95);
                println!("GENERAL_SLIME_33_FOOTERS_OK advancement=69 slime=100 witch=95 breed=84 farm=80 flight=78 machine=70 jukebox=67 barrel=77 native=76 exact=1 reopens=2 removal=1");
                assert!(w.set_witch_records(&[]));
                assert_eq!(save_with(&w,&p,&farmer,&end),all);
                println!("GENERAL_WITCH_32_FOOTERS_OK advancement=69 witch=95 breed=84 farm=80 flight=78 machine=70 jukebox=67 barrel=77 native=76 exact=1 reopens=2 witch_shot=1 removal=1");

                cumulative_probe_run(||{
                // Note and power are native BlockIds, with a conditional
                // NTE1 marker outside BAR1. Both archive and machine
                // carriers are validated within the exact 31-chain.
                let note_pos=IVec3::new(2,171,2);let old_note=w.get_block(note_pos);
                let note_id=crate::note_block::block(crate::note_block::State{note:17,powered:true});
                let note_item=ItemStack::new(&items,crate::item::ITEM_NOTE_BLOCK,2);
                w.set_block_quiet(note_pos,note_id);
                // Cacau Geral19 ocupa os IDs imediatamente anteriores:
                // ambos precisam sobreviver no mesmo envelope nativo.
                let cocoa_pos=IVec3::new(3,171,2);let cocoa_log=cocoa_pos+IVec3::new(0,0,-1);
                let old_cocoa=w.get_block(cocoa_pos);let old_cocoa_log=w.get_block(cocoa_log);
                let cocoa_id=crate::cocoa::State{age:2,facing:0}.id();
                w.set_block_quiet(cocoa_log,crate::block::JUNGLE_LOG);
                w.set_block_quiet(cocoa_pos,cocoa_id);
                w.dispensers.inventories.get_mut(&machine).unwrap().slots[3]=Some(note_item);
                let both=save_with(&w,&p,&farmer,&end);
                let (v80,_)=split_villager_breed(&both).unwrap();
                let (v78,_)=split_villager_inventory(&v80).unwrap();
                let (v70,_)=crate::projectile_archive::split_game(&v78).unwrap();
                let (v67,_)=split_machine_outer(&v70).unwrap();
                let split=crate::jukebox_archive::split_game(&v67).unwrap();
                let nte=split.base.as_ref();assert_eq!(save_version_of(nte),Some(93));
                let n=nte.len();assert_eq!(&nte[n-8..n-4],b"NTE1");assert_eq!(u32::from_le_bytes(nte[n-12..n-8].try_into().unwrap()),77);
                assert_eq!(&nte[n-16..n-12],b"BAR1");
                let mut bad=nte.to_vec();bad[n-12..n-8].copy_from_slice(&78u32.to_le_bytes());
                let crc=crc32(&bad[..n-4]);bad[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
                let signed_note=crate::advancement::wrap_qa_save(both.clone(),&progress).unwrap();
                let (mut reopened,again)=crate::advancement::split_qa_save(&signed_note).unwrap();
                assert_eq!(again,progress);assert_eq!(reopened,both);
                for _ in 0..2{
                    let got=game_from_bytes(&reopened).unwrap();assert_eq!(got.versao,84);
                    assert_eq!(got.world.get_block(note_pos),note_id);
                    assert_eq!(got.world.get_block(barrel_pos),crate::barrel::Facing(4).id());
                    assert_eq!(got.world.dispensers.inventories[&machine].slots[3],Some(note_item));
                    assert_eq!(got.world.get_block(cocoa_pos),cocoa_id);
                    assert_eq!(got.world.get_block(cocoa_log),crate::block::JUNGLE_LOG);
                    assert_eq!(got.world.dispensers.inventories[&machine].slots[2],Some(barrel_item));
                    assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
                    assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
                    assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&farmer.id],stock);
                    assert_eq!(got.world.villager_breed.as_ref().unwrap().life(farmer.id),life);
                    let next=save_with(&got.world,got.player.as_ref().unwrap(),&got.village_mobs[0],&got.endgame);
                    assert_eq!(next,reopened);reopened=next;
                }
                assert_eq!(crate::advancement::wrap_qa_save(reopened,&again).unwrap(),signed_note);
                w.set_block_quiet(note_pos,old_note);
                assert_eq!(game_from_bytes(&save_with(&w,&p,&farmer,&end)).unwrap().world.dispensers.inventories[&machine].slots[3],Some(note_item));
                w.dispensers.inventories.get_mut(&machine).unwrap().slots[3]=None;
                w.set_block_quiet(cocoa_pos,old_cocoa);w.set_block_quiet(cocoa_log,old_cocoa_log);
                assert_eq!(save_with(&w,&p,&farmer,&end),all);
                println!("GENERAL_NOTE_32_FOOTERS_OK advancement=69 breed=84 farm=80 flight=78 machine=70 jukebox=67 note=93 barrel=77 native=76 exact=1 reopens=2 corrupt=1 carrier=1 removal=1 cocoa=1");
                });
                w.set_block_quiet(barrel_pos,old_barrel_cell);
                let carried=save_with(&w,&p,&farmer,&end);
                let loaded=game_from_bytes(&carried).unwrap();
                assert_eq!(loaded.world.dispensers.inventories[&machine].slots[2],Some(barrel_item));
                w.dispensers.inventories.get_mut(&machine).unwrap().slots[2]=None;
                let native_restored=save_with(&w,&p,&farmer,&end);
                assert_eq!(native_restored,saved,"remoção do BAR1 deve reproduzir exatamente os 30 rodapés anteriores");
                end.projectiles.clear();assert_eq!(save_with(&w,&p,&farmer,&end),baseline84);
                println!("GENERAL_BARREL_31_FOOTERS_OK advancement=69 breed=84 farm=80 flight=78 machine=70 jukebox=67 barrel=77 native=76 exact=1 reopens=2 corrupt=1 carrier=1 removal=1");
            }
            w.villager_breed=None;assert_eq!(serialize_farm(&w,&p,&farmer).unwrap(),v80);
            // A V80 archive cannot claim food accepted only in V84.
            w.villager_farm.as_mut().unwrap().inventories.get_mut(&farmer.id).unwrap().slots[1]=Some(ItemStack::new(&items,crate::item::ITEM_BREAD,3));
            let illegal=serialize_farm(&w,&p,&farmer).unwrap();assert!(game_from_bytes(&illegal).is_err());
            w.villager_farm.as_mut().unwrap().inventories.get_mut(&farmer.id).unwrap().slots[1]=None;
            assert_eq!(serialize_farm(&w,&p,&farmer).unwrap(),v80);
            println!("GENERAL_VILLAGER_BREED_29_FOOTERS_OK advancement=69 breed=84 farm=80 machine=70 jukebox=67 native=76 exact=1 reopens=2 reordered=1 bare_food_refused=1 removal=1");
            w.villager_farm=None;assert_eq!(serialize_farm(&w,&p,&farmer).unwrap(),prior);
            println!("GENERAL_VILLAGER_FARM_28_FOOTERS_OK advancement=69 farm=80 machine=70 jukebox=67 native=76 prior=26 exact=1 reopens=2 reordered=2 corrupt=1 removal=1");
        }
        // v78 external to the exact native26 stream; removing the
        // projectile returns all lower envelope bytes unchanged.
        {
            use crate::endgame::{Projectile,ProjectileKind,ProjectileOrigin};
            let mut end=EndgameState::default();
            let mut flight=Projectile::new(ProjectileKind::PlayerArrow,Vec3::new(8.5,171.,8.5),Vec3::new(12.,0.25,0.),4.).with_origin(ProjectileOrigin::Player);
            flight.age=0.25;flight.recoverable=true;end.projectiles.push(flight);
            let serialize_flight=|end:&EndgameState|{
                let e=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                    enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
                let worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(w.seed,d)).collect();
                let others:Vec<_>=worlds.iter().map(|w|(w,&e)).collect();
                let active=SaveExtras{endgame:Some(end),village:None,..e};
                game_to_bytes_with_discoveries(w.seed,&w,&p,&active,&others,&Weather::new(w.seed),None,&Default::default()).unwrap()
            };
            let bytes78=serialize_flight(&end);assert_eq!(save_version_of(&bytes78),Some(78));
            let (inner,payload)=crate::projectile_archive::split_game(&bytes78).unwrap();
            assert_eq!(inner,prior.as_ref().unwrap().as_slice());
            assert!(!payload.is_empty());
            let got=game_from_bytes(&bytes78).unwrap();assert_eq!(got.versao,78);
            assert_eq!(got.endgame.projectiles.as_slice(),&[flight]);
            assert_eq!(got.world.jukebox_record(jb).unwrap().ticks,17);
            assert_eq!(got.world.dispensers.inventories[&machine].slots[0],Some(hive));
            assert_eq!(serialize_flight(&got.endgame),bytes78);
            end.projectiles.clear();assert_eq!(serialize_flight(&end),inner);
            println!("PROJECTILE_TWENTY_SEVEN_FOOTERS_OK outer=78 machines=70 jukebox=67 native=76 prior=26 exact=1 origin=1 removal=1");
        }
        // Acrescenta BAR1 dentro de jukebox/máquina, preservando os 26
        // formatos nativos anteriores e AVN1. O item na própria máquina
        // também precisa exigir BAR1, mesmo sem barril colocado.
        let all_before=prior.as_ref().unwrap().clone();
        let ba=IVec3::new(2,170,2);let prior_ba=w.get_block(ba);
        w.set_block_quiet(ba,crate::barrel::Facing(4).id());
        let barrel_stack=ItemStack::new(&items,crate::item::ITEM_BARREL,2);
        w.dispensers.inventories.get_mut(&machine).unwrap().slots[2]=Some(barrel_stack);
        let all=serialize_new(&w,&p).unwrap();assert_eq!(save_version_of(&all),Some(70));
        let (inner67,_)=split_machine_outer(&all).unwrap();assert_eq!(save_version_of(&inner67),Some(67));
        let split=crate::jukebox_archive::split_game(&inner67).unwrap();let body=split.base.as_ref();
        assert_eq!(save_version_of(body),Some(77));let mut tail=body.len()-4;
        for(magic,inner,size)in [(b"BAR1",76,8),(b"WLF1",73,0),(b"PGS1",66,0),(b"MCF4",75,8),(b"POT1",74,8),(b"AST2",72,0),
            (b"HSG1",68,8),(b"OAX1",65,8),(b"CHN1",64,8),(b"HNY1",61,8),(b"SGS2",60,0),(b"HVB2",63,0),
            (b"PNF1",62,0),(b"VRC2",59,0),(b"OBS1",58,0),(b"SCF3",57,8),(b"BGR2",56,0),(b"BEE2",55,0),
            (b"SGN1",54,0),(b"GFI1",53,0),(b"SQI1",52,0),(b"EPH1",51,12),(b"IFM2",50,8),(b"ABS1",49,12)]{
            assert_eq!(&body[tail-4..tail],magic);
            assert_eq!(u32::from_le_bytes(body[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=if size==0{12+u32::from_le_bytes(body[tail-12..tail-8].try_into().unwrap())as usize}else{size};
        }
        assert_eq!(&body[tail-4..tail],b"FEX1");
        let avn=crate::advancement::wrap_qa_save(all.clone(),&progress).unwrap();assert_eq!(save_version_of(&avn),Some(69));
        assert!(game_from_bytes(&avn).is_err());let (recovered,again)=crate::advancement::split_qa_save(&avn).unwrap();
        assert_eq!(recovered,all);assert_eq!(again,progress);
        assert_eq!(crate::advancement::wrap_qa_save(recovered,&again).unwrap(),avn);
        let got=game_from_bytes(&all).unwrap();let pp=got.player.unwrap();
        assert_eq!(got.world.get_block(ba),crate::barrel::Facing(4).id());
        assert_eq!(got.world.dispensers.inventories[&machine].slots[2],Some(barrel_stack));
        assert_eq!(serialize_new(&got.world,&pp).unwrap(),all);
        w=got.world;p=pp;
        w.set_block_quiet(ba,prior_ba);
        let carrier=serialize_new(&w,&p).unwrap();
        let (inner67,_)=split_machine_outer(&carrier).unwrap();
        assert_eq!(save_version_of(crate::jukebox_archive::split_game(&inner67).unwrap().base.as_ref()),Some(77));
        assert_eq!(game_from_bytes(&carrier).unwrap().world.dispensers.inventories[&machine].slots[2],Some(barrel_stack));
        w.dispensers.inventories.get_mut(&machine).unwrap().slots[2]=None;
        assert_eq!(serialize_new(&w,&p).unwrap(),all_before);
        println!("GENERAL_BARREL_28_FOOTERS_OK outer=69 machine=70 jukebox=67 barrel=77 native=76 prior=27 exact=1 carrier=1 old_restored=1");

        p.survival.inventory.slots[3]=Some(hive);
        assert!(serialize_new(&w,&p).is_err(),"duplicate hive claim must fail");
        let inv=w.dispensers.inventories.get_mut(&machine).unwrap();inv.slots=[None;9];
        w.set_block_quiet(machine,prior_machine);
        assert_eq!(serialize_new(&w,&p).unwrap(),baseline67);
        assert_eq!(w.jukebox_eject(jb).unwrap().stack,disc);w.set_block_quiet(jb,old_jb);
        assert_eq!(serialize_new(&w,&p).unwrap(),native);
        println!("NATIVE_TWENTY_SIX_FOOTERS_OK outer=70 jukebox=67 native=76 prior=24 reopens=2 exact=1 corrupt=4 hive_claim=1 duplicate=1 removal=2");
        println!("GENERAL_ADVANCEMENT_27_FOOTERS_OK outer=69 machine=70 jukebox=67 native=76 prior=26 reopens=2 exact=1 ordinary_refusal=1");
    }
}

#[cfg(test)]
mod dispenser_save_tests{
    use super::*;
    use crate::{dispenser::{self as d,Kind,State},item::{ITEM_DIAMOND,ITEM_OBSERVER},redstone::Redstone};
    #[test]
    fn general_machine_carriers_keep_painting_observer_wrappers(){
        let mut w=World::new(57);let at=IVec3::new(8,150,8);
        w.set_block_quiet(at,d::block(State{kind:Kind::Dropper,facing:1,triggered:false}));
        let items=ItemRegistry::new();let inv=w.dispensers.inventories.get_mut(&at).unwrap();
        inv.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_PAINTING,1));
        inv.slots[1]=Some(ItemStack::new(&items,ITEM_OBSERVER,1));
        let bytes=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&bytes),Some(70));
        let mut foot=bytes.len()-4;
        for (magic,inner) in [(b"DPT1",63),(b"PNF1",59)]{
            assert_eq!(&bytes[foot-4..foot],magic);
            assert_eq!(u32::from_le_bytes(bytes[foot-8..foot-4].try_into().unwrap()),inner);
            foot-=12+u32::from_le_bytes(bytes[foot-12..foot-8].try_into().unwrap())as usize;
        }
        assert_eq!(&bytes[foot-4..foot],b"OBS1");
        let back=game_from_bytes(&bytes).unwrap();
        assert!(back.world.paintings().is_empty());
        assert_eq!(back.world.dispensers.inventories[&at].slots[0].unwrap().item,crate::item::ITEM_PAINTING);
        assert_eq!(back.world.dispensers.inventories[&at].slots[1].unwrap().item,ITEM_OBSERVER);
        println!("GENERAL_MACHINE_PAINTING_CARRIER_OK dispenser=70 painting=63 observer=59 items=2");
    }
    #[cfg(feature="experimental-jukebox")]
    #[test]
    fn machine_disc_only_requires_jukebox_envelope(){
        let mut w=World::new(57);let at=IVec3::new(8,150,8);
        w.set_block_quiet(at,d::block(State{kind:Kind::Dropper,facing:1,triggered:false}));
        let items=ItemRegistry::new();let inv=w.dispensers.inventories.get_mut(&at).unwrap();
        let disc=crate::jukebox::disc_id("cat").unwrap();
        let stacks=[ItemStack::new(&items,disc,1),ItemStack::new(&items,crate::item::ITEM_PAINTING,1),ItemStack::new(&items,ITEM_OBSERVER,1)];
        for (i,x) in stacks.into_iter().enumerate(){inv.slots[i]=Some(x);}
        let player=PlayerSave::new(Vec3::new(8.,150.,8.),0.,0.,Vec3::new(8.,150.,8.),SurvivalState::new());
        let ex=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
            enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
        let weather=Weather::new(w.seed);
        let plain=game_to_bytes_dimensions_weather_ecossistema(w.seed,&w,Some(&player),&ex,&[],&weather,None);
        assert!(game_from_bytes(&plain).is_err());
        let bytes=game_to_bytes_with_discoveries(w.seed,&w,&player,&ex,&[],&weather,None,&Default::default()).unwrap();
        let (inner,payload)=split_machine_outer(&bytes).unwrap();assert_eq!(save_version_of(&inner),Some(67));
        let split=crate::jukebox_archive::split_game(&inner).unwrap();assert!(split.archive.is_none());
        assert_eq!(save_version_of(split.base.as_ref()),Some(63));
        assert_eq!(wrap_machine_payload(split.base.as_ref().to_vec(),payload).unwrap(),plain);
        let mut got=game_from_bytes(&bytes).unwrap();assert_eq!(got.versao,70);
        assert_eq!(got.world.dispensers.inventories[&at].slots[..3],[Some(stacks[0]),Some(stacks[1]),Some(stacks[2])]);
        got.world.dispensers.inventories.get_mut(&at).unwrap().slots[0]=None;
        let clean=game_to_bytes_with_discoveries(w.seed,&got.world,&player,&ex,&[],&weather,None,&Default::default()).unwrap();
        assert_eq!(save_version_of(&split_machine_outer(&clean).unwrap().0),Some(63));
        assert!(game_from_bytes(&clean).is_ok());
        println!("GENERAL_MACHINE_DISC_CARRIER_OK disc=1 painting=1 observer=1 envelope=67 missing_rejected=1 removal=1");
    }
    #[test]
    fn dispenser_v70_wraps_v59_and_rejects_corrupt_records(){
        let mut world=World::new(57);let p=IVec3::new(8,150,8);world.set_block_quiet(p,crate::block::AIR);
        world.set_block_quiet(p+IVec3::new(0,-1,0),crate::block::STONE);
        let baseline=game_to_bytes(&world,None,&HashMap::new());
        let id=d::block(State{kind:Kind::Dropper,facing:1,triggered:false});
        world.set_block_quiet(p,id);
        let items=ItemRegistry::new();
        world.dispensers.inventories.get_mut(&p).unwrap().slots[8]=Some(ItemStack::new(&items,ITEM_OBSERVER,4));
        world.dispensers.schedule(p,Kind::Dropper);world.dispensers.advance(0.05);
        let bytes=game_to_bytes(&world,None,&HashMap::new());assert_eq!(save_version_of(&bytes),Some(70));
        let mut game=game_from_bytes(&bytes).unwrap();
        assert_eq!(game.world.dispensers.inventories[&p].slots[8].unwrap().count,4);
        assert_eq!(game.world.dispensers.records().next(),Some((p,150000,Kind::Dropper)));
        let mut r=Redstone::new();for _ in 0..2{r.tick(&mut game.world,0.05);assert!(r.take_dispense_events().is_empty());}
        r.tick(&mut game.world,0.05);assert_eq!(r.take_dispense_events(),vec![(p,Kind::Dropper)]);
        let foot=bytes.len()-4-12;let len=u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
        assert_eq!(u32::from_le_bytes(bytes[foot+4..foot+8].try_into().unwrap()),59);
        let start=foot-len;
        let mut bad=bytes.clone();bad[start+8+15..start+8+19].copy_from_slice(&200001u32.to_le_bytes());
        let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
        let mut bad=bytes.clone();bad[foot+4..foot+8].copy_from_slice(&70u32.to_le_bytes());
        let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
        game.world.dispensers.inventories.get_mut(&p).unwrap().slots=[None;9];
        game.world.set_block_quiet(p,crate::block::AIR);
        assert_eq!(game_to_bytes(&game.world,None,&HashMap::new()),baseline);
        let _=ITEM_DIAMOND;println!("DROPPER_SAVE_OK version=70 inner=59 pending=150000 corrupt=2 legacy=1");
    }
}

#[cfg(test)]
#[test]
fn barrel_save_marker_required(){
 let mut w=World::new(77);w.set_block_quiet(IVec3::new(8,160,8),crate::barrel::Facing(3).id());
 let bytes=world_to_bytes(&w);assert_eq!(save_version_of(&bytes),Some(77));let reopened=game_from_bytes(&bytes).unwrap();assert_eq!(world_to_bytes(&reopened.world),bytes);
 let n=bytes.len();let mut stripped=bytes[..n-12].to_vec();let inner:&[u8]=&bytes[n-12..n-8];stripped[4..8].copy_from_slice(inner);let crc=crc32(&stripped);stripped.extend_from_slice(&crc.to_le_bytes());
 assert!(game_from_bytes(&stripped).is_err());
 println!("BARREL_SAVE_OK version=77 exact_reencode=1 downgrade_refused=1");
}

#[cfg(all(test,feature="experimental-beacon-parity"))]
#[test]
fn beacon_selection_v83_mixed_preserves_inner_and_refuses_invalid(){
    use crate::{beacon::{BeaconSelection,BeaconSecondary,BeaconState},block::BEACON};
    let mut world=World::new(83);let mut nether=World::new_dimension(83,Dimension::Infernal);
    let a=IVec3::new(8,190,8);let b=IVec3::new(9,190,8);
    world.set_block_quiet(a,BEACON);nether.set_block_quiet(b,BEACON);
    let one=BeaconSelection{primary:EffectKind::Leaping,secondary:BeaconSecondary::None};
    let two=BeaconSelection{primary:EffectKind::Haste,secondary:BeaconSecondary::Regeneration};
    let legacy_one=BeaconState{effect:Some(one.primary),secondary_regen:false,explicit_secondary:None};
    let legacy_two=BeaconState{effect:Some(two.primary),secondary_regen:true,explicit_secondary:None};
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let an=HashMap::new();
    let encode=|first:BeaconState,second:BeaconState|{
        let active=HashMap::from([(a,first)]);let inactive=HashMap::from([(b,second)]);
        let extras=|beacons|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&an,
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:Some(beacons)};
        game_to_bytes_dimensions(83,&world,None,&extras(&active),&[(&nether,&extras(&inactive))])
    };
    let legacy=encode(legacy_one,legacy_two);let new=encode(BeaconState::selected(one),BeaconState::selected(two));
    assert_ne!(save_version_of(&legacy),Some(83));assert_eq!(save_version_of(&new),Some(83));
    let old=game_from_bytes(&legacy).unwrap();assert_eq!(old.beacons.get(&a),Some(&legacy_one));
    let loaded=game_from_bytes(&new).unwrap();
    assert_eq!(loaded.beacons.get(&a).unwrap().selection(),Some(one));
    assert_eq!(loaded.others[0].beacons.get(&b).unwrap().selection(),Some(two));
    assert_eq!(new,encode(loaded.beacons[&a],loaded.others[0].beacons[&b]));
    let footer=new.len()-16;let size=u32::from_le_bytes(new[footer..footer+4].try_into().unwrap())as usize;
    let start=footer-size;
    let mut inner=new[..start].to_vec();inner[4..8].copy_from_slice(&new[footer+4..footer+8]);let checksum=crc32(&inner);inner.extend_from_slice(&checksum.to_le_bytes());
    assert_eq!(legacy,inner);
    for (offset,replacement) in [(start+8,7),(start+8+13,255),(start+8+14,9),(footer+4,83)]{
        let mut bad=new.clone();bad[offset]=replacement;let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
    }
    // Duplicate anchor even with recomputed checksum is refused.
    let mut duplicate=new.clone();let first=new[start+8..start+23].to_vec();duplicate[start+23..start+38].copy_from_slice(&first);
    let n=duplicate.len()-4;let crc=crc32(&duplicate[..n]);duplicate[n..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&duplicate).is_err());
    println!("BEACON_SELECTION_V83_OK dimensions=2 legacy_exact=1 reencode_exact=1 malformed=5");
}

#[cfg(all(test,feature="experimental-hidden-effects"))]
#[test]
fn hidden_effects_v92_mixed_v83_and_malformed(){
    use crate::{beacon::{BeaconSelection,BeaconSecondary,BeaconState},block::BEACON};
    let mut world=World::new(83);let mut nether=World::new_dimension(83,Dimension::Infernal);
    let a=IVec3::new(8,190,8);let b=IVec3::new(9,190,8);
    world.set_block_quiet(a,BEACON);nether.set_block_quiet(b,BEACON);
    let first=BeaconState::selected(BeaconSelection{primary:EffectKind::Speed,secondary:BeaconSecondary::Upgrade});
    let second=BeaconState::selected(BeaconSelection{primary:EffectKind::Haste,secondary:BeaconSecondary::None});
    let active=HashMap::from([(a,first)]);let inactive=HashMap::from([(b,second)]);
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let an=HashMap::new();
    let extras=|beacons|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&an,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:Some(beacons)};
    let mut state=SurvivalState::new();
    state.apply_player_effect(EffectKind::Speed,0,180.);state.apply_player_effect(EffectKind::Speed,1,17.);
    state.apply_player_effect(EffectKind::Regeneration,0,45.);state.apply_player_effect(EffectKind::Regeneration,1,22.);
    state.tick(0.025);
    assert!(state.hidden_effects.as_ref().unwrap().valid_for(&state.effects));
    let p=PlayerSave::new(Vec3::new(8.5,190.,8.5),0.,0.,Vec3::new(8.5,190.,8.5),state);
    let encode=|p:&PlayerSave|game_to_bytes_dimensions(83,&world,Some(p),&extras(&active),&[(&nether,&extras(&inactive))]);
    let new=encode(&p);assert_eq!(save_version_of(&new),Some(92));
    let loaded=game_from_bytes(&new).unwrap();
    assert_eq!(loaded.versao,92);assert_eq!(loaded.beacons.get(&a),Some(&first));assert_eq!(loaded.others[0].beacons.get(&b),Some(&second));
    let loaded_p=loaded.player.unwrap();
    assert_eq!(loaded_p.survival.hidden_effects,p.survival.hidden_effects);
    assert_eq!(loaded_p.survival.effects,p.survival.effects);
    assert_eq!(new,encode(&loaded_p));
    let mut legacy=p.clone();legacy.survival.hidden_effects=None;
    let legacy=encode(&legacy);assert_eq!(save_version_of(&legacy),Some(83));
    let footer=new.len()-16;let size=u32::from_le_bytes(new[footer..footer+4].try_into().unwrap())as usize;
    let start=footer-size;let mut inner=new[..start].to_vec();inner[4..8].copy_from_slice(&new[footer+4..footer+8]);
    let checksum=crc32(&inner);inner.extend_from_slice(&checksum.to_le_bytes());assert_eq!(inner,legacy);
    // Valid original CRC cannot hide malformed kind, layer count, phase,
    // active amp, dominated ordering, duplicate kind or recursive v92.
    let first_track=start+8;let second_track=first_track+21;
    for (offset,bytes) in [(first_track,vec![255]),(first_track+1,f64::NAN.to_bits().to_le_bytes().to_vec()),
        (first_track+9,vec![1,0]),(first_track+11,vec![77]),(first_track+17,vec![1,0,0,0]),
        (second_track,vec![new[first_track]]),(footer+4,92u32.to_le_bytes().to_vec())]{
        let mut bad=new.clone();bad[offset..offset+bytes.len()].copy_from_slice(&bytes);
        let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&bad).is_err(),"offset {offset}");
    }
    let mut reopened=loaded_p.survival;reopened.clear_effects();assert!(reopened.hidden_effects.is_none());
    let cleared=PlayerSave::new(p.pos,p.yaw,p.pitch,p.spawn,reopened);
    assert_eq!(save_version_of(&encode(&cleared)),Some(83));
    println!("HIDDEN_EFFECTS_V92_OK layers=4 phase=1 dimensions=2 inner83=1 reencode=1 malformed=7 cleared=83");
}

#[cfg(all(test, not(feature = "qa-cidade-ancestral")))]
mod cidade_cts1_recusado_tests {
    use super::*;
    #[test]
    fn cts1_sem_a_feature_e_recusado() {
        // Save comum com a versao trocada para CTS1 e CRC refeito:
        // sem qa-cidade-ancestral a versao nao e suportada e a
        // leitura recusa em vez de carregar parcial.
        let mut bytes = world_to_bytes(&World::new(7));
        bytes[4..8].copy_from_slice(b"CTS1");
        let n = bytes.len() - 4;
        let crc = crc32(&bytes[..n]);
        bytes[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(!supported_disk_version(u32::from_le_bytes(*b"CTS1")));
        assert!(game_from_bytes(&bytes).is_err());
    }
}

#[cfg(test)]
mod cidade_escopo_comum_tests {
    use super::*;
    #[test]
    fn cidade_escopo_comum_bytes_e_geracao() {
        // Mesmo ponto da planta ancestral (seed7, distrito0,0), reproduzível
        // também quando a feature não compila.
        let h=crate::structures::hash_region(7,(0,0),0xa19e_28c4);
        let p=IVec3::new(107+16*(h%27) as i32,23+((h>>16)%12) as i32,113+16*((h>>8)%27) as i32);
        let cp=ChunkPos::from_world(p.x,p.z);
        let mut w=World::new(7);
        let c=crate::generation::generate_chunk(7,cp);
        #[cfg(not(feature="qa-cidade-ancestral"))]
        assert!(!c.blocks().iter().any(|b|(3100..=3104).contains(&b.0)));
        #[cfg(feature="qa-cidade-ancestral")]
        assert!(c.blocks().iter().any(|b|(3100..=3104).contains(&b.0)));
        let terrain:Vec<u8>=c.blocks().iter().flat_map(|b|b.0.to_le_bytes()).collect();
        w.insert_chunk(c);
        w.set_block(p,crate::block::DIRT);
        let bytes=world_to_bytes(&w);
        #[cfg(not(feature="qa-cidade-ancestral"))]
        assert_ne!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"CTS1")));
        #[cfg(feature="qa-cidade-ancestral")]
        {
            assert!(world_from_bytes(&bytes).unwrap().cidade_qa_em(p));
            assert_eq!(world_from_bytes(&bytes).unwrap().get_block(p),crate::block::DIRT);
        }
        assert_eq!(world_to_bytes(&world_from_bytes(&bytes).unwrap()),bytes);
        if let Some(path)=std::env::var_os("TECHCRAFT_QA_CIDADE_COMMON_OUT"){
            let mut data=terrain.clone();data.extend_from_slice(&bytes);std::fs::write(path,data).unwrap();
        }
        println!("SCULK_COMMON_OK terrain_crc={:08x} save_crc={:08x} bytes={} version={:?}",crc32(&terrain),crc32(&bytes[..bytes.len()-4]),bytes.len(),save_version_of(&bytes));
    }
}

#[cfg(test)]
#[test]
fn pot1_claims_only_serialized_clay_chunks_mesh_seed7() {
    use crate::{block::{AIR,CLAY,GLASS,GOLD_BLOCK,STONE},chunk::{ChunkPos,WORLD_HEIGHT},generation,
        math::{IVec3,Vec3}, survival::GameMode};
    let seed=7;
    // Same terrain/edits as the existing mesh A/B scene; no render needed.
    let y=(4..=12).flat_map(|x|(4..=14).map(move|z|generation::terrain_height(seed,x,z))).max().unwrap()+3;
    assert!((2..WORLD_HEIGHT-3).contains(&y));
    let mut w=World::new(seed);w.generate_area(ChunkPos::new(0,0),2);
    for x in 4..=12 {for z in 4..=14 {
        w.set_block_quiet(IVec3::new(x,y-1,z),STONE);
        for yy in y..=y+3 {w.set_block_quiet(IVec3::new(x,yy,z),AIR);}
    }}
    w.set_block_quiet(IVec3::new(8,y-1,8),GOLD_BLOCK);w.set_block_quiet(IVec3::new(8,y,8),AIR);
    w.relight_chunk(ChunkPos::new(0,0));
    let is_clay=|b:BlockId|b==CLAY||crate::flower_pot::Pot::from_id(b).is_some();
    assert_eq!(w.chunks().filter(|c|c.edited).count(),1);
    assert!(w.chunks().filter(|c|!c.edited).any(|c|c.blocks().iter().copied().any(is_clay)));
    assert!(!w.chunks().filter(|c|c.edited).any(|c|c.blocks().iter().copied().any(is_clay)));
    let mut s=SurvivalState::new();s.mode=GameMode::Creative;let r=ItemRegistry::new();
    s.inventory.slots[0]=Some(ItemStack::new(&r,r.item_for_block(GLASS).unwrap(),64));
    let pos=Vec3::new(8.5,y as f32,12.5);
    let p=PlayerSave::new(pos,0.,-0.27,pos,s);
    let b=game_to_bytes(&w,Some(&p),&Default::default());
    assert_ne!(save_version_of(&b),Some(SAVE_VERSION_CLAY_POTS));
    let back=game_from_bytes(&b).unwrap();
    assert_eq!(game_to_bytes(&back.world,back.player.as_ref(),&Default::default()),b);
    // Persisting an actual clay block still claims POT1, and reopens.
    let mut placed=World::new(seed);
    let at=IVec3::new(1,120,1);
    placed.set_block_quiet(at,CLAY);
    let b=world_to_bytes(&placed);
    assert_eq!(save_version_of(&b),Some(SAVE_VERSION_CLAY_POTS));
    let restored=world_from_bytes(&b).unwrap();
    assert_eq!(restored.get_block(at),CLAY);
    assert_eq!(world_to_bytes(&restored),b);
    println!("POT1_COLD_CLAY_SCOPE_OK seed=7 generated_chunks=25 edited=1 real_claim=75 reopened=2");
}

#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
fn private_station_claim_count(game:&SaveGame)->usize{
    use crate::stonecutter_station_qa as qa;
    qa::block_count(&game.world)+game.player.as_ref().map_or(0,|p|p.survival.inventory.slots.iter().flatten().filter(|s|s.item==qa::ITEM).map(|s|usize::from(s.count)).sum::<usize>())
        +game.world.drop_records().iter().filter(|d|d.stack.item==qa::ITEM).map(|d|usize::from(d.stack.count)).sum::<usize>()
}
#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
fn decode_private_stonecutter(inner:&[u8])->Result<SaveGame,SaveError>{
    use crate::stonecutter_station_qa as qa;
    let game=qa::with_private_read(||game_from_bytes(inner))?;
    if game.base_seed!=qa::SEED||!qa::valid_world(&game.world)||game.others.iter().any(|d|qa::block_count(&d.world)>0||!qa::no_extra_carriers(&d.world))
        ||tech_references_item(&game.tech,qa::ITEM)||game.others.iter().any(|d|tech_references_item(&d.tech,qa::ITEM)){return Err(SaveError::CorruptChunk);}
    if qa::runtime_active()&&!game.player.as_ref().is_some_and(|p|p.survival.mode==crate::survival::GameMode::Survival&&qa::room_player(p.pos)&&qa::room_player(p.spawn)){return Err(SaveError::CorruptChunk);}
    let no_item=|s:Option<ItemStack>|!s.is_some_and(|s|s.item==qa::ITEM);
    let plain_claim=|s:ItemStack|s.item!=qa::ITEM||qa::plain(s);
    if !game.player.as_ref().is_some_and(|p|{
        let p=&p.survival;
        no_item(p.offhand())&&p.armor.iter().copied().all(no_item)
        &&p.ender_storage().is_none_or(|c|c.slots.iter().copied().all(no_item))
        &&p.inventory.slots.iter().flatten().copied().all(plain_claim)
    })||!game.world.drop_records().iter().all(|d|plain_claim(d.stack)){return Err(SaveError::CorruptChunk);}
    let mut claims=Vec::new();
    let slots=VanillaSavedSlots{furnaces:&game.furnaces,chests:&game.chests,enchanting:&game.enchanting,anvils:&game.anvils,brewing:Some(&game.brewing)};
    // The only allowed world carrier is the active Overworld's ground
    // list, separately validated above. Empty substitute excludes drops
    // from this otherwise exhaustive vanilla/tech slot scan.
    dimension_component_claims(&game.world,&slots,Some(&game.tech),Some(&[]),&mut claims,|s|s.item==qa::ITEM,true);
    for d in &game.others{let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};dimension_component_claims(&d.world,&slots,Some(&d.tech),None,&mut claims,|s|s.item==qa::ITEM,true);}
    if !claims.is_empty(){return Err(SaveError::CorruptChunk);}
    Ok(game)
}
#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
fn split_private_stonecutter(bytes:&[u8])->Result<&[u8],SaveError>{
    let n=bytes.len().checked_sub(4).filter(|&n|n>=8).ok_or(SaveError::Truncated)?;
    let (body,check)=bytes.split_at(n);
    if body.get(..4)!=Some(b"STC1")||crc32(body)!=u32::from_le_bytes(check.try_into().unwrap()){return Err(SaveError::CorruptChunk);}
    let size=u32::from_le_bytes(body[4..8].try_into().unwrap())as usize;
    if body.len()!=size.checked_add(8).ok_or(SaveError::CorruptChunk)?{return Err(SaveError::CorruptChunk);}
    Ok(&body[8..])
}
#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
pub(crate) fn load_private_stonecutter(path:&Path)->Result<SaveGame,SaveError>{
    use crate::stonecutter_station_qa as qa;
    if !qa::matches(path){return Err(SaveError::CorruptChunk);}
    let bytes=std::fs::read(path)?;
    if bytes.starts_with(b"STC1"){
        let game=decode_private_stonecutter(split_private_stonecutter(&bytes)?)?;
        if private_station_claim_count(&game)==0{return Err(SaveError::CorruptChunk);}
        Ok(game)
    }else{let game=game_from_bytes(&bytes)?;if !qa::valid_world(&game.world)||qa::runtime_active()&&!game.player.as_ref().is_some_and(|p|p.survival.mode==crate::survival::GameMode::Survival&&qa::room_player(p.pos)&&qa::room_player(p.spawn)){return Err(SaveError::CorruptChunk);}Ok(game)}
}
#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
pub(crate) fn write_private_stonecutter(path:&Path,inner:&[u8])->Result<(),SaveError>{
    use crate::stonecutter_station_qa as qa;
    if !qa::matches(path){return Err(SaveError::CorruptChunk);}
    let game=decode_private_stonecutter(inner).map_err(|e|{eprintln!("STC new snapshot rejected {e:?}");e})?;
    let count=private_station_claim_count(&game);
    let bytes=if count==0{inner.to_vec()}else{
        let mut out=b"STC1".to_vec();let size:u32=inner.len().try_into().map_err(|_|SaveError::CorruptChunk)?;
        out.extend_from_slice(&size.to_le_bytes());out.extend_from_slice(inner);
        out.extend_from_slice(&crc32(&out).to_le_bytes());out
    };
    if path.exists(){let old=std::fs::read(path)?;let _=load_private_stonecutter(path).map_err(|e|{eprintln!("STC previous snapshot rejected {e:?}");e})?;
        if old.starts_with(b"STC1")!=bytes.starts_with(b"STC1"){
            let backup=path.with_extension("before-stc");
            match std::fs::OpenOptions::new().create_new(true).write(true).open(&backup){
                Ok(mut f)=>{use std::io::Write;f.write_all(&old)?;f.sync_all()?;},
                Err(e)if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.into()),
            }
        }
    }
    let tmp=path.with_extension("stc-tmp");std::fs::write(&tmp,&bytes)?;std::fs::rename(&tmp,path)?;Ok(())
}

#[cfg(test)]
#[test]
fn generated_temple_pending_dispenser_rows_preserve_scope_and_late_loot() {
    let seed=693;
    let cp=ChunkPos::new(1,1);
    let points=[IVec3::new(19,132,17),IVec3::new(27,132,17),IVec3::new(19,133,16),IVec3::new(27,133,16)];
    let mut w=World::new(seed);
    let cold=game_to_bytes(&w,None,&HashMap::new());
    w.ensure_chunk(cp);
    let mut certified=w.chunk(cp).unwrap().natural_dispensers().collect::<Vec<_>>();
    certified.sort_by_key(|p|(p.x,p.y,p.z));
    let mut expected=points.to_vec();expected.sort_by_key(|p|(p.x,p.y,p.z));
    assert_eq!(certified,expected);
    assert_eq!(game_to_bytes(&w,None,&HashMap::new()),cold);
    assert!(w.dispensers.inventories.is_empty());
    // Unrelated edit in the same column/section-independent chunk.
    w.set_block_quiet(IVec3::new(31,240,31),crate::block::STONE);
    let pending=game_to_bytes(&w,None,&HashMap::new());
    assert_eq!(save_version_of(&pending),Some(SAVE_VERSION_DISPENSER));
    let mut loaded=game_from_bytes(&pending).unwrap();
    assert_eq!(loaded.world.dispensers.inventories.len(),4);
    for p in points {
        assert!(loaded.world.dispensers.inventories[&p].slots.iter().all(Option::is_none));
        assert_eq!(loaded.world.get_block(p),w.get_block(p));
    }
    assert_eq!(game_to_bytes(&loaded.world,None,&HashMap::new()),pending);
    let items=ItemRegistry::new();
    let mut mobs=Vec::new();
    let near=Vec3::new(23.5,133.,17.5);
    let done=crate::estruturas_menores::activate_minor(seed,&mut loaded.world,&mut loaded.chests,&mut mobs,&mut loaded.structures,&items,near,|_|{});
    assert_eq!(done.dispensers,4);
    for p in points {
        assert_eq!(loaded.world.dispensers.inventories[&p].slots[0],Some(ItemStack::new(&items,crate::item::ITEM_ARROW,16)));
        assert!(loaded.structures.delivered.contains(&p));
    }
    let empty=HashMap::new();
    let player=PlayerSave::new(near,0.,0.,near,crate::survival::SurvivalState::new());
    let bytes=game_to_bytes_extras(&loaded.world,Some(&player),&SaveExtras{
        furnaces:&empty,chests:&loaded.chests,button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),
        tech:None,village:None,endgame:None,structures:Some(&loaded.structures),brewing:None,wither:None,beacons:None});
    let mut again=game_from_bytes(&bytes).unwrap();
    assert_eq!(again.structures.delivered,loaded.structures.delivered);
    let second=crate::estruturas_menores::activate_minor(seed,&mut again.world,&mut again.chests,&mut mobs,&mut again.structures,&items,near,|_|{});
    assert_eq!(second,crate::estruturas_menores::Activation::default());
    for p in points {assert_eq!(again.world.dispensers.inventories[&p].slots[0].unwrap().count,16);}
    // Raw block replacement cannot inherit a pending machine grant.
    let p=points[0];let id=w.get_block(p);
    w.set_block_quiet(p,crate::block::AIR);w.set_block_quiet(p,id);
    assert!(!w.chunk(cp).unwrap().natural_dispensers().any(|v|v==p));
    w.dispensers.inventories.remove(&p);
    assert!(matches!(game_from_bytes(&game_to_bytes(&w,None,&HashMap::new())),Err(SaveError::CorruptChunk)));
    // Activating a formerly cold chunk also archives its real content.
    let mut fresh=World::new(seed);fresh.ensure_chunk(cp);
    let mut state=crate::structures::StructureState::default();
    let done=crate::estruturas_menores::activate_minor(seed,&mut fresh,&mut HashMap::new(),&mut Vec::new(),&mut state,&items,near,|_|{});
    assert_eq!(done.dispensers,4);assert!(fresh.chunk(cp).unwrap().edited);
    assert!(game_from_bytes(&game_to_bytes(&fresh,None,&HashMap::new())).is_ok());
    println!("TEMPLE_PENDING_DPR1_OK cold_exact=1 pending=4 empty=4 reopened=2 loot=64 repeat=0 unproven_refused=1 cold_activation=1");
}

#[cfg(feature="qa-feather-runtime-room")]
pub(crate) mod feather_runtime_room;

#[cfg(test)]
#[test]
fn feather_runtime_empty_native_exact(){
    let items=ItemRegistry::new();let mut survival=SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_IRON_BOOTS,1));
    let p=Vec3::new(8.,81.,8.);let player=PlayerSave::new(p,0.,0.,p,survival);
    let bytes=game_to_bytes(&World::new(42),Some(&player),&HashMap::new());
    assert!(game_from_bytes(&bytes).is_ok());
    println!("FEATHER_RUNTIME_NATIVE_EMPTY {} {} {}",bytes.len(),crate::updater::sha256_hex(&bytes),std::mem::size_of::<ItemStack>());
}
#[cfg(test)]
#[test]
fn feather_runtime_legacy_reader_refuses(){
    let Some(path)=std::env::var_os("TECHCRAFT_TEST_FEATHER_ICM1")else{return;};
    let bytes=std::fs::read(path).unwrap();assert_eq!(bytes.get(..4),Some(b"ICM1".as_slice()));
    assert!(game_from_bytes(&bytes).is_err());
    println!("FEATHER_LEGACY_READER_REFUSED magic=ICM1 bytes={}",bytes.len());
}

#[cfg(test)]
mod recovery_compass_g37_codec_test {
    use super::*;
    use crate::item::{ITEM_AMETHYST_SHARD,ITEM_SPYGLASS,ITEM_SMOOTH_BASALT,ITEM_TREASURE_MAP,ITEM_COMPASS};
    fn fixture()->(World,PlayerSave){
        let mut state=SurvivalState::new();
        let items=ItemRegistry::new();
        for (i,id) in [ITEM_AMETHYST_SHARD,ITEM_SPYGLASS,ITEM_SMOOTH_BASALT,ITEM_TREASURE_MAP,ITEM_COMPASS].into_iter().enumerate(){
            state.inventory.slots[i]=Some(ItemStack::new(&items,id,1));
            assert!(items.get(id).is_some());
        }
        assert_eq!((ITEM_AMETHYST_SHARD.0,ITEM_SPYGLASS.0,ITEM_SMOOTH_BASALT.0,ITEM_TREASURE_MAP.0),(971,972,973,1809));
        let pos=Vec3::new(8.5,150.,8.5);
        (World::new(7),PlayerSave::new(pos,0.,0.,pos,state))
    }

    #[test]
    fn g37_recovery_compass_legacy_bytes(){
        let (world,p)=fixture();
        let bytes=game_to_bytes(&world,Some(&p),&HashMap::new());
        let read=game_from_bytes(&bytes).unwrap();
        assert_eq!(read.player.as_ref().unwrap().survival.inventory.slots,p.survival.inventory.slots);
        assert!(!bytes.windows(4).any(|b|b==b"RCP1"));
        #[cfg(not(feature="qa-recovery-compass-death"))]
        if let Some(path)=std::env::var_os("TECHCRAFT_RECOVERY_QA_OUT"){
            let candidate=std::fs::read(path).unwrap();
            assert!(game_from_bytes(&candidate).is_err());
            println!("RECOVERY_ORDINARY_QA_REFUSED=1");
        }
        println!("RECOVERY_LEGACY_SHA={} bytes={}",crate::updater::sha256_hex(&bytes),bytes.len());
    }

    #[cfg(feature="qa-recovery-compass-death")]
    #[test]
    fn g37_recovery_compass_codec_refuses_corruption(){
        let (world,mut p)=fixture();
        p.survival.last_death=crate::compass::LastDeath::new(Dimension::Infernal,IVec3::new(-31,-7,19));
        let bytes=game_to_bytes(&world,Some(&p),&HashMap::new());
        let read=game_from_bytes(&bytes).unwrap();
        assert_eq!(read.player.as_ref().unwrap().survival.last_death,p.survival.last_death);
        assert_eq!(read.player.unwrap().survival.inventory.slots,p.survival.inventory.slots);
        let native=cfg!(feature="qa-recovery-death-native");
        let marker=bytes.windows(4).position(|b|b==if native{b"RCD1"}else{b"RCP1"}).unwrap();
        assert_eq!(bytes[marker-1],if native{3}else{2});
        for case in 0..4{
            let mut bad=bytes.clone();
            match case{
                0=>bad[marker-1]=4,
                1=>bad[marker]=b'X',
                2=>bad[marker+4]=255,
                _=>bad[marker+5..marker+9].copy_from_slice(&i32::MAX.to_le_bytes()),
            }
            let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
            assert!(game_from_bytes(&bad).is_err(),"invalid recovery record case {case}");
        }
        println!("RECOVERY_CODEC_QA_OK roundtrip=1 crc_valid_corrupt=4 legacy_items=5");
    }
}

#[cfg(feature="qa-recovery-compass-runtime")]
pub(crate) fn recovery_no_opaque_claims(world:&World,tech:&TechState)->bool{
    private_station_no_extra_claims(world)&&[4100,4101].into_iter().all(|id|!tech_references_item(tech,ItemId(id)))
}

#[cfg(all(test,not(feature="qa-end-normal-world")))]
#[test]
fn end_normal_feature_off_archive_refused(){
    if let Some(path)=std::env::var_os("TECHCRAFT_EJN1_WITNESS"){
        let bytes=std::fs::read(path).unwrap();assert_eq!(&bytes[..4],b"EJN1");assert!(game_from_bytes(&bytes).is_err());
        println!("END_NORMAL_FEATURE_OFF_REFUSED=1");
    }
}

#[cfg(all(test,not(feature="qa-composter-common-native")))]
#[test]
fn composter_common_old_reader_refuses(){
    let mut b=world_to_bytes(&World::new(73));
    b[4..8].copy_from_slice(b"CMP1");
    let n=b.len();let crc=crc32(&b[..n-4]);b[n-4..].copy_from_slice(&crc.to_le_bytes());
    assert!(game_from_bytes(&b).is_err());
    if let Some(path)=std::env::var_os("TECHCRAFT_COMMON_COMPOSTER_OUT"){
        let real=std::fs::read(path).unwrap();
        assert_eq!(save_version_of(&real),Some(u32::from_le_bytes(*b"CMP1")));
        assert!(game_from_bytes(&real).is_err());
        println!("COMPOSTER_COMMON_OLD_READER_REFUSED real_archive=1 fallback_untouched=1");
    }
}

#[cfg(all(test,not(feature="qa-common-hopper-native")))]
#[test]
fn common_hopper_old_reader_refuses(){
    let Some(path)=std::env::var_os("TECHCRAFT_COMMON_HOPPER_OUT")else{
        println!("COMMON_HOPPER_OLD_READER_NO_WITNESS");return;
    };
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"HPC1")));
    assert!(game_from_bytes(&bytes).is_err());println!("COMMON_HOPPER_OLD_READER_REFUSES_HPC1 actual_native_witness=1");
}

#[test]
fn common_hopper_side_raw_dvxl_rejected_without_native_envelope(){
    let mut w=World::new(73);let p=IVec3::new(5,150,8);
    for raw in 4190..=4193{
        w.set_block_quiet(p,BlockId(raw));
        assert!(world_from_bytes(&world_to_bytes(&w)).is_err());
    }
    println!("COMMON_HOPPER_RAW_SIDE_REFUSED all=4");
}


#[cfg(all(test,not(feature="qa-lily-pad")))]
#[test]
fn lily_pad_old_reader_refuses_actual_native_witness(){
    let mut w=World::new(73);let p=IVec3::new(5,150,8);w.set_block_quiet(p,BlockId(3690));
    assert!(world_from_bytes(&world_to_bytes(&w)).is_err());
    if let Some(path)=std::env::var_os("TECHCRAFT_LILY_PAD_WITNESS"){
        let bytes=std::fs::read(path).unwrap();assert!(game_from_bytes(&bytes).is_err());
        println!("LILY_PAD_OLD_READER_OK raw=1 actual_save=1");
    }
}


#[cfg(all(test,not(feature="qa-hut-cat-native")))]
#[test]
fn hut_cat_old_reader_refuses_actual_native_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_HUT_CAT_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"HCT1")));
    assert!(game_from_bytes(&bytes).is_err());println!("HCT1_OLD_READER_REFUSES_NATIVE_WITNESS");
}

#[cfg(all(test,not(feature="qa-vine-native")))]
#[test]
fn vine_native_old_reader_refuses_actual_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_VINE_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();assert!(game_from_bytes(&bytes).is_err());
    println!("VINE_NATIVE_OLD_READER_OK actual_witness=1");
}

#[cfg(all(test,not(feature="qa-native-world-clock")))]
#[test]
fn native_world_clock_old_reader_refuses_actual_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_CLOCK_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"NWC1")));
    assert!(game_from_bytes(&bytes).is_err());println!("NWC1_OLD_READER_REFUSES_NATIVE_WITNESS");
}

#[cfg(all(test,not(feature="qa-stonecutter-native")))]
#[test]
fn native_stonecutter_old_reader_refuses_actual_witness(){
    if let Some(path)=std::env::var_os("TECHCRAFT_STONECUTTER_NATIVE_WITNESS"){
        let raw=std::fs::read(path).unwrap();
        assert!(game_from_bytes(&raw).is_err());
        println!("STONECUTTER_NATIVE_OLD_READER_REFUSED");
    }
}

#[cfg(all(test,not(feature="qa-recovery-death-native")))]
#[test]
fn recovery_native_death_old_reader_actual_witness(){
    let (Some(before),Some(after))=(std::env::var_os("TECHCRAFT_NATIVE_DEATH_BEFORE"),std::env::var_os("TECHCRAFT_NATIVE_DEATH_AFTER"))else{return;};
    let before=std::fs::read(before).unwrap();let after=std::fs::read(after).unwrap();
    assert!(!before.windows(4).any(|b|b==b"RCD1"));assert!(game_from_bytes(&before).is_ok());
    assert_eq!(after.windows(4).filter(|b|*b==b"RCD1").count(),1);assert!(game_from_bytes(&after).is_err());
    println!("RECOVERY_NATIVE_DEATH_OLD_READER_OK no_death_read=1 death_record_refused=1");
}

#[cfg(all(test,not(feature="qa-recovery-native-items")))]
#[test]
fn recovery_native_items_old_reader_refuses_actual_drop(){
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_RECOVERY_ITEM_WITNESS"){
        let raw=std::fs::read(path).unwrap();
        assert!(game_from_bytes(&raw).is_err());println!("RECOVERY_NATIVE_ITEM_OLD_READER_REFUSED");
    }
}

#[cfg(all(test,not(feature="qa-hay-native")))]
#[test]
fn hay_native_old_reader_refuses_actual_block_and_item(){
    for key in ["TECHCRAFT_HAY_BLOCK_WITNESS","TECHCRAFT_HAY_ITEM_WITNESS"]{
        if let Some(path)=std::env::var_os(key){
            let raw=std::fs::read(path).unwrap();
            assert!(game_from_bytes(&raw).is_err(),"{key}");
            println!("HAY_NATIVE_OLD_READER_REFUSED {key}");
        }
    }
}

#[cfg(all(test,not(feature="qa-horse-life-native")))]
#[test]
fn horse_life_old_reader_refuses_witness(){
    let Some(p)=std::env::var_os("TECHCRAFT_HORSE_LIFE_WITNESS")else{return;};
    let bytes=std::fs::read(p).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"HLF1")));
    assert!(game_from_bytes(&bytes).is_err());println!("HORSE_LIFE_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-slime-occupation-native")))]
#[test]
fn occupation_old_reader_refuses_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_OCCUPATION_WITNESS")else{return;};
    let raw=std::fs::read(path).unwrap();assert_eq!(save_version_of(&raw),Some(u32::from_le_bytes(*b"OCC1")));
    assert!(game_from_bytes(&raw).is_err());println!("OCC1_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-slime-origin-native")))]
#[test]
fn slime_origin_old_reader_refuses_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_SLIME_ORIGIN_WITNESS")else{return;};
    let raw=std::fs::read(path).unwrap();assert_eq!(save_version_of(&raw),Some(u32::from_le_bytes(*b"SOP1")));
    assert!(game_from_bytes(&raw).is_err());println!("SLIME_ORIGIN_OLD_READER_REFUSED");
}

#[cfg(all(test,feature="qa-horse-life-native",not(feature="qa-slime-origin-native")))]
#[test]
fn horse_slime_cohort_old_g56_refuses_nested_slime_archive(){
    let Some(path)=std::env::var_os("TECHCRAFT_G57_MIXED_WITNESS")else{return;};
    let raw=std::fs::read(path).unwrap();assert_eq!(save_version_of(&raw),Some(u32::from_le_bytes(*b"HLF1")));
    assert!(game_from_bytes(&raw).is_err());println!("HORSE_SLIME_COHORT_G56_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-endermite-ordinary")))]
#[test]
fn endermite_ordinary_old_reader_refuses_actual_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_ENDERMITE_NATIVE_WITNESS")else{return;};
    let b=std::fs::read(path).unwrap();
    assert_eq!(save_version_of(&b),Some(u32::from_le_bytes(*b"EMD1")));
    assert!(game_from_bytes(&b).is_err());println!("ENDERMITE_ORDINARY_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-pearl-ordinary-archive")))]
#[test]
fn pearl_ordinary_archive_old_reader_refuses_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_PEARL_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"PON1")));
    assert!(game_from_bytes(&bytes).is_err());println!("PEARL_ORDINARY_ARCHIVE_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-pearl-end-transit-native")))]
#[test]
fn pearl_transit_old_reader_refuses_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_PEARL_TRANSIT_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"PXT1")));
    assert!(game_from_bytes(&bytes).is_err());println!("PEARL_TRANSIT_OLD_READER_REFUSED");
}

#[cfg(all(test,feature="qa-slime-origin-native",feature="qa-horse-life-native",not(feature="qa-pearl-end-transit-native")))]
#[test]
fn horse_slime_pearl_cohort_old_reader_refuses_outer_transit(){
    let Some(path)=std::env::var_os("TECHCRAFT_G57_PEARL_MIXED_WITNESS")else{return;};
    let raw=std::fs::read(path).unwrap();assert_eq!(save_version_of(&raw),Some(u32::from_le_bytes(*b"PXT1")));
    assert!(game_from_bytes(&raw).is_err());println!("HORSE_SLIME_PEARL_COHORT_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-creeper-archive-native")))]
#[test]
fn creeper_native_archive_old_reader_refuses_exact_witness(){
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_CREEPER_WITNESS"){
        let bytes=std::fs::read(path).unwrap();
        assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"NCR1")));
        assert!(game_from_bytes(&bytes).is_err());
        println!("CREEPER_NATIVE_ARCHIVE_OLD_REFUSED");
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_CREEPER_COHORT_WITNESS"){
        let bytes=std::fs::read(path).unwrap();
        assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"PXT1")));
        assert!(game_from_bytes(&bytes).is_err());
        println!("CREEPER_COHORT_OLD_REFUSED");
    }
}

#[cfg(all(test,not(feature="qa-creeper-ignite-archive"),feature="qa-creeper-archive-native"))]
#[test]
fn creeper_ignition_profile_old_native_reader_refuses(){
    if let Some(path)=std::env::var_os("TECHCRAFT_CREEPER_IGNITION_WITNESS"){
        let bytes=std::fs::read(path).unwrap();
        assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"NCI1")));
        assert!(game_from_bytes(&bytes).is_err());
        println!("CREEPER_IGNITION_OLD_REFUSED");
    }
}

#[cfg(all(test,not(feature="qa-contact-hostile-archive")))]
#[test]
fn contact_hostile_profile_old_reader_refuses(){
    let Some(path)=std::env::var_os("TECHCRAFT_CONTACT_BODY_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();
    assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"NHC1")));
    assert!(game_from_bytes(&bytes).is_err());
    println!("CONTACT_HOSTILE_PROFILE_OLD_REFUSED");
}

#[cfg(all(test,not(feature="qa-armadillo-scute-archive")))]
#[test]
fn armadillo_scute_old_reader_refuses_exact_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_SCUTE_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();
    assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"ASC1")));
    assert!(game_from_bytes(&bytes).is_err());
    println!("ARMADILLO_SCUTE_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-parrot-archive")))]
#[test]
fn parrot_archive_old_reader_refuses_exact_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_PARROT_ARCHIVE_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();
    assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"PRA1")));
    assert!(game_from_bytes(&bytes).is_err());
    println!("PARROT_ARCHIVE_OLD_READER_REFUSED");
}

#[cfg(all(test,feature="qa-general67-stage"))]
#[test]
fn general67_private_goat_and_parrot_scopes_cannot_share_snapshot(){
    let mut w=World::new(73);w.native_clock=Some(crate::native_world_clock::Clock::from_parts(6000,99,0,false).unwrap());
    let mut g=Mob::new(MobKind::Goat,Vec3::new(5.,220.,5.),21);g.farm_kept=true;
    let scream=g.goat_screaming();w.set_farm_records(&crate::farm_save::snapshot(&[g],0)).unwrap();
    w.goat_cooldowns=vec![crate::mobs_restantes::goat_cooldown_archive::Record{id:21,last:99,remaining:40,screaming:scream}];
    let native=game_to_bytes(&w,None,&HashMap::new());assert!(!native.is_empty());
    let bird=Mob::new_selected_parrot(Vec3::new(6.,220.,5.),23,|_|Some(2)).unwrap();
    assert!(w.set_parrot_records(&crate::parrot_archive::snapshot(&[bird])));
    assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    println!("GENERAL67_SCOPES_OK goat_positive=1 mixed_parrot_refused=1 no_cross_ownership=1");
}

#[cfg(all(test,feature="qa-general68-stage"))]
#[test]
fn general68_general_ram_and_parrot_scopes_cannot_mix(){
    let mut w=World::new(75);w.native_clock=Some(crate::native_world_clock::Clock::from_parts(6000,599,0,false).unwrap());
    let mut g=Mob::new(MobKind::Goat,Vec3::new(5.,220.,5.),21);g.restore_goat(2,true);g.farm_kept=true;
    w.set_farm_records(&crate::farm_save::snapshot(&[g],0)).unwrap();
    w.goat_ram_memories=vec![crate::mobs_restantes::goat_ram_memory_archive::Record{id:21,last:599,remaining:1}];
    assert!(!game_to_bytes(&w,None,&HashMap::new()).is_empty());
    let bird=Mob::new_selected_parrot(Vec3::new(6.,220.,5.),23,|_|Some(2)).unwrap();
    assert!(w.set_parrot_records(&crate::parrot_archive::snapshot(&[bird])));
    assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    println!("GENERAL68_SCOPES_OK memory_positive=1 mixed_bird_refused=1");
}

#[cfg(all(test,not(feature="qa-ocelot-profile")))]
#[test]
fn ocelot_profile_old_reader_refuses_actual_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_OCELOT_PROFILE_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();
    assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"OCA1")));
    assert!(game_from_bytes(&bytes).is_err());
    println!("OCELOT_PROFILE_OLD_READER_REFUSED");
}

#[cfg(feature="qa-ocelot-profile")]
pub(crate) fn ocelot_profile_header(path:&std::path::Path)->bool{
    let mut b=[0;8];std::fs::File::open(path).and_then(|mut f|std::io::Read::read_exact(&mut f,&mut b)).is_ok()&&save_version_of(&b)==Some(ocelot_profile::VERSION)
}

#[cfg(all(test,feature="qa-general69-stage"))]
#[test]
fn general69_ocelot_cannot_borrow_goat_or_parrot_scope(){
    let mut w=World::new(75);w.native_clock=Some(crate::native_world_clock::Clock::from_parts(6000,599,0,false).unwrap());
    let mut g=Mob::new(MobKind::Goat,Vec3::new(5.,220.,5.),21);g.restore_goat(2,true);g.farm_kept=true;
    w.set_farm_records(&crate::farm_save::snapshot(&[g],0)).unwrap();
    w.goat_ram_memories=vec![crate::mobs_restantes::goat_ram_memory_archive::Record{id:21,last:599,remaining:1}];
    let goat=game_to_bytes(&w,None,&HashMap::new());assert!(!goat.is_empty());assert_eq!(save_version_of(&goat),Some(goat_ram_memory_profile::VERSION));
    let cat=Mob::new_selected_ocelot(Vec3::new(7.,220.,5.),25).unwrap();let cats=crate::ocelot_record::snapshot(&[cat]);
    assert!(w.set_ocelot_records(&cats));assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    w.goat_ram_memories.clear();let body=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&body),Some(ocelot_profile::VERSION));
    let bird=Mob::new_selected_parrot(Vec3::new(6.,220.,5.),23,|_|Some(2)).unwrap();
    assert!(w.set_parrot_records(&crate::parrot_archive::snapshot(&[bird])));assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    println!("GENERAL69_SCOPES_OK isolated_oca=1 mixed_grm_refused=1 mixed_parrot_refused=1 no_cross_ownership=1");
}

#[cfg(all(test,not(feature="qa-ocelot-breed-profile")))]
#[test]
fn ocelot_breed_profile_old_reader_refuses_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_OCB_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"OCB1")));
    assert!(game_from_bytes(&bytes).is_err());println!("OCB_OLD_READER_REFUSED");
}

#[cfg(feature="qa-ocelot-breed-profile")]
pub(crate) fn ocelot_breed_profile_header(path:&std::path::Path)->bool{
    let mut b=[0;8];std::fs::File::open(path).and_then(|mut f|std::io::Read::read_exact(&mut f,&mut b)).is_ok()&&save_version_of(&b)==Some(ocelot_breed_profile::VERSION)
}

#[cfg(all(test,feature="qa-general70-stage"))]
#[test]
fn general70_lifecycle_cannot_borrow_goat_or_parrot_scope(){
    let mut w=World::new(75);w.native_clock=Some(crate::native_world_clock::Clock::from_parts(6000,599,0,false).unwrap());
    let mut cat=Mob::new_selected_ocelot(Vec3::new(7.,220.,5.),25).unwrap();
    cat.ocelot_reproduction=crate::ocelot_breed::Lifecycle{age:-19440,forced_age:4560,love:0,cause:None,force_timer:0};
    assert!(w.set_ocelot_records(&crate::ocelot_record::snapshot(std::slice::from_ref(&cat))));
    // Capture the actual body's lifecycle before constructing any foreign owner.
    assert!(w.set_ocelot_lifecycles(&crate::ocelot_lifecycle::snapshot(std::slice::from_ref(&cat))));
    let body=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&body),Some(ocelot_breed_profile::VERSION));
    let mut g=Mob::new(MobKind::Goat,Vec3::new(5.,220.,5.),21);g.restore_goat(2,true);g.farm_kept=true;
    w.set_farm_records(&crate::farm_save::snapshot(&[g],0)).unwrap();
    w.goat_ram_memories=vec![crate::mobs_restantes::goat_ram_memory_archive::Record{id:21,last:599,remaining:1}];
    assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    w.goat_ram_memories.clear();
    let bird=Mob::new_selected_parrot(Vec3::new(6.,220.,5.),23,|_|Some(2)).unwrap();
    assert!(w.set_parrot_records(&crate::parrot_archive::snapshot(&[bird])));
    assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    println!("GENERAL70_OCB_SCOPES_OK positive_ocb=1 mixed_grm_refused=1 mixed_parrot_refused=1");
}

#[cfg(all(test,not(feature="qa-equine-cargo-profile")))]
#[test]
fn equine_cargo_old_reader_refuses_actual_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_EQC_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"EQC1")));
    assert!(game_from_bytes(&bytes).is_err());println!("EQC_OLD_READER_REFUSED");
}

#[cfg(all(test,not(feature="qa-skeleton-trap-profile")))]
#[test]
fn skeleton_trap_old_reader_refuses_actual_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_STQ_WITNESS")else{return};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"STQ1")));
    assert!(game_from_bytes(&bytes).is_err());
    println!("SKELETON_TRAP_FEATURE_OFF_OK");
}

#[cfg(feature="qa-equine-cargo-profile")]
pub(crate) fn equine_cargo_header(path:&std::path::Path)->bool{
    let mut b=[0;8];std::fs::File::open(path).and_then(|mut f|std::io::Read::read_exact(&mut f,&mut b)).is_ok()&&save_version_of(&b)==Some(equine_cargo_profile::VERSION)
}

#[cfg(all(test,feature="qa-general71-stage"))]
#[test]
fn general71_equine_cargo_and_ocelot_profiles_cannot_mix(){
    use crate::{equine_cargo::{Species,Record as Equine},horse::HorseRecord,horse_breeding::{Archive,Record,Life,Phenotype,Attributes}};
    let mut w=World::new(77);let reg=crate::item::ItemRegistry::new();
    let h=HorseRecord{id:953101,pos:Vec3::new(6.,220.,5.),yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    assert!(w.set_horse_records(&[h]));let life=Record{id:h.id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.5,movement_speed:0.175}};
    assert!(w.set_horse_life_archive(Some(Archive{records:vec![life],phase:0.})));
    assert!(w.set_equine_archive(&[Equine{id:h.id,species:Species::Donkey,cargo:None}],&reg));
    let eq=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&eq),Some(equine_cargo_profile::VERSION));
    let mut cat=Mob::new_selected_ocelot(Vec3::new(9.,220.,5.),931101).unwrap();
    assert!(w.set_ocelot_records(&crate::ocelot_record::snapshot(std::slice::from_ref(&cat))));
    assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    cat.ocelot_reproduction=crate::ocelot_breed::Lifecycle{age:-19440,forced_age:4560,love:0,cause:None,force_timer:0};
    assert!(w.set_ocelot_lifecycles(&crate::ocelot_lifecycle::snapshot(&[cat])));assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    assert!(w.set_ocelot_lifecycles(&[]));assert!(w.set_ocelot_records(&[]));assert_eq!(game_to_bytes(&w,None,&HashMap::new()),eq);
    println!("GENERAL71_EQC_SCOPE_OK positive_eqc=1 oca_refused=1 ocb_refused=1 exact_restored=1");
}

#[cfg(all(test,not(feature="qa-skeleton-trap-gear-profile")))]
#[test]
fn skeleton_trap_gear_profile_old_reader_refuses_actual_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_STG_WITNESS")else{return};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"STG1")));
    assert!(game_from_bytes(&bytes).is_err());
    println!("SKELETON_TRAP_GEAR_FEATURE_OFF_OK");
}

#[cfg(all(test,not(feature="qa-skeleton-trap-arrow-profile")))]
#[test]
fn skeleton_trap_arrow_profile_old_reader_refuses_actual_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_STA_WITNESS")else{return};
    let bytes=std::fs::read(path).unwrap();assert_eq!(save_version_of(&bytes),Some(u32::from_le_bytes(*b"STA1")));assert!(game_from_bytes(&bytes).is_err());println!("SKELETON_TRAP_ARROW_FEATURE_OFF_OK");
}

#[cfg(feature="qa-skeleton-trap-profile")]
pub(crate) fn skeleton_trap_header(path:&std::path::Path)->bool{
    let mut b=[0;8];if std::fs::File::open(path).and_then(|mut f|std::io::Read::read_exact(&mut f,&mut b)).is_err(){return false;}
    let v=save_version_of(&b);
    #[cfg(feature="qa-skeleton-trap-arrow-profile")] if v==Some(skeleton_arrow_profile::VERSION){return true;}
    #[cfg(feature="qa-skeleton-trap-items")] if v==Some(skeleton_item_profile::VERSION){return true;}
    #[cfg(feature="qa-skeleton-trap-player-bow")] if v==Some(player_gear_arrow_profile::VERSION){return true;}
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if v==Some(embedded_arrow_profile::VERSION){return true;}
    #[cfg(feature="qa-skeleton-trap-gear-profile")] if v==Some(skeleton_gear_profile::VERSION){return true;}
    v==Some(skeleton_trap_profile::VERSION)
}

#[cfg(all(test,feature="qa-skeleton-trap-items",not(feature="qa-skeleton-trap-player-bow")))]
#[test]
fn skeleton_trap_player_gear_arrow_old_reader_refuses_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_SPB_WITNESS")else{return;};
    let b=std::fs::read(path).unwrap();assert_eq!(save_version_of(&b),Some(u32::from_le_bytes(*b"SPB1")));
    assert!(game_from_bytes(&b).is_err());println!("SKELETON_TRAP_PLAYER_GEAR_FEATURE_OFF_OK");
}

#[cfg(all(test,not(feature="qa-spawn-egg-profile")))]
#[test]fn spawn_egg_profile_old_reader_refuses_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_SEG1_WITNESS")else{return};let raw=std::fs::read(path).unwrap();assert!(game_from_bytes(&raw).is_err());println!("SPAWN_EGG_PROFILE_OLD_REFUSED");
}

#[cfg(feature="qa-spawn-egg-profile")]
pub(crate) fn spawn_egg_header(path:&std::path::Path)->bool{
    let mut b=[0;8];if std::fs::File::open(path).and_then(|mut f|std::io::Read::read_exact(&mut f,&mut b)).is_err(){return false}
    let v=save_version_of(&b);
    #[cfg(feature="qa-creeper-egg-direct")] if v==Some(creeper_egg_profile::VERSION){return true}
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if v==Some(egg_spawner_profile::VERSION){return true}
    #[cfg(feature="qa-mycelium-native")] if v==Some(mycelium_profile::VERSION){return true}
    v==Some(spawn_egg_profile::VERSION)
}

#[cfg(all(test,feature="qa-skeleton-trap-player-bow",not(feature="qa-skeleton-trap-embedded-arrow")))]
#[test]
fn skeleton_trap_embedded_arrow_old_reader_refuses_positive(){
    let Some(path)=std::env::var_os("TECHCRAFT_PGE_WITNESS")else{return;};
    let b=std::fs::read(path).unwrap();assert_eq!(save_version_of(&b),Some(u32::from_le_bytes(*b"PGE1")));
    assert!(game_from_bytes(&b).is_err());println!("SKELETON_TRAP_EMBEDDED_ARROW_FEATURE_OFF_OK");
}

#[cfg(all(test,not(feature="qa-spawn-egg-spawner-profile")))]
#[test]fn spawn_egg_spawner_profile_old_reader_refuses_marker(){let Some(path)=std::env::var_os("TECHCRAFT_SPS2_WITNESS")else{return};let raw=std::fs::read(path).unwrap();assert!(game_from_bytes(&raw).is_err());let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;let mut inner=raw[..f-n].to_vec();inner[4..8].copy_from_slice(&raw[f+4..f+8]);inner.extend(crc32(&inner).to_le_bytes());assert!(game_from_bytes(&inner).is_err());println!("SPAWN_EGG_SPAWNER_PROFILE_OLD_REFUSED");}

fn mycelium_positive_read_allowed()->bool{
    #[cfg(feature="qa-mycelium-native")] {return mycelium_profile::decoding_inner();}
    #[cfg(not(feature="qa-mycelium-native"))] {false}
}
fn mycelium_item_read_allowed(id:u16)->bool{id!=4201||mycelium_positive_read_allowed()}
#[cfg(feature="qa-spawn-egg-spawner-profile")]
fn egg_station_outer(data:&[u8])->bool{
    if save_version_of(data)==Some(egg_spawner_profile::VERSION){return true}
    #[cfg(feature="qa-mycelium-native")] {return mycelium_profile::owns_inner(data,egg_spawner_profile::VERSION);}
    #[cfg(not(feature="qa-mycelium-native"))] {false}
}
#[cfg(all(test,not(feature="qa-mycelium-native")))]
#[test]
fn mycelium_old_reader_refuses_exact_positive_archive(){
    let Some(path)=std::env::var_os("TECHCRAFT_MYCELIUM_WITNESS")else{return};let raw=std::fs::read(path).unwrap();
    assert_eq!(save_version_of(&raw),Some(u32::from_le_bytes(*b"MYC1")));assert!(game_from_bytes(&raw).is_err());
    let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;
    let mut inner=raw[..f-n].to_vec();inner[4..8].copy_from_slice(&raw[f+4..f+8]);inner.extend(crc32(&inner).to_le_bytes());
    assert!(game_from_bytes(&inner).is_err());println!("MYCELIUM_FEATURE_OFF_OK outer_refused=1 raw_positive_refused=1");
}

#[cfg(all(test,not(feature="qa-creeper-egg-direct")))]
#[test]fn creeper_egg_old_reader_refuses_positive_and_stripped(){
    let Some(path)=std::env::var_os("TECHCRAFT_CGE1_WITNESS")else{return;};
    let raw=std::fs::read(path).unwrap();assert_eq!(save_version_of(&raw),Some(u32::from_le_bytes(*b"CGE1")));
    assert!(game_from_bytes(&raw).is_err());
    let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;
    let mut inner=raw[..f-n].to_vec();inner[4..8].copy_from_slice(&raw[f+4..f+8]);inner.extend(crc32(&inner).to_le_bytes());
    assert!(game_from_bytes(&inner).is_err());
    println!("CREEPER_EGG_OLD_READER_OK outer_refused=1 stripped_marker_refused=1");
}


#[cfg(feature="qa-general79-composite")]
fn selected_egg_chain_owns(data:&[u8],target:u32)->bool{
    // Dispatch and all nested codecs have validated the actual bytes
    // before this selector is used. Walk only the exact ordered selected
    // wrappers. No unrelated outer family gains authority.
    let Some(mut v)=save_version_of(data) else{return false};
    let mut end=match data.len().checked_sub(4){Some(v)=>v,None=>return false};
    for _ in 0..6{
        let foot=match v{
            mycelium_profile::VERSION=>b"MYCF",
            creeper_egg_profile::VERSION=>b"CGEF",
            egg_spawner_profile::VERSION=>b"SPSF",
            spawn_egg_profile::VERSION=>b"SEGF",
            ocelot_profile::VERSION=>b"OCAF",
            parrot_profile::VERSION=>b"PRAF",
            _=>return false,
        };
        let Some(f)=end.checked_sub(12).filter(|i|*i>=8)else{return false};
        if &data[f+8..end]!=foot{return false}
        let n=u32::from_le_bytes(data[f..f+4].try_into().unwrap())as usize;
        let next=u32::from_le_bytes(data[f+4..f+8].try_into().unwrap());
        let allowed=match v{
            mycelium_profile::VERSION=>matches!(next,creeper_egg_profile::VERSION|egg_spawner_profile::VERSION|spawn_egg_profile::VERSION|ocelot_profile::VERSION|parrot_profile::VERSION),
            creeper_egg_profile::VERSION=>matches!(next,egg_spawner_profile::VERSION|spawn_egg_profile::VERSION|ocelot_profile::VERSION|parrot_profile::VERSION|creeper_native_profile::VERSION),
            egg_spawner_profile::VERSION=>matches!(next,spawn_egg_profile::VERSION|ocelot_profile::VERSION|parrot_profile::VERSION|creeper_native_profile::VERSION),
            spawn_egg_profile::VERSION=>matches!(next,ocelot_profile::VERSION|parrot_profile::VERSION|creeper_native_profile::VERSION),
            ocelot_profile::VERSION=>matches!(next,parrot_profile::VERSION|creeper_native_profile::VERSION),
            parrot_profile::VERSION=>next==creeper_native_profile::VERSION,
            _=>false
        };
        if !allowed{return false}
        let Some(start)=f.checked_sub(n).filter(|i|*i>=8)else{return false};
        if next==target{return true}
        v=next;end=start;
    }false
}
#[cfg(feature="qa-spawn-egg-spawner-profile")]
fn composite_cage_outer(data:&[u8])->bool{
    #[cfg(feature="qa-general79-composite")] {return selected_egg_chain_owns(data,egg_spawner_profile::VERSION);}
    #[cfg(all(not(feature="qa-general79-composite"),feature="qa-creeper-egg-direct"))] {return creeper_egg_profile::owns_inner(data,egg_spawner_profile::VERSION);}
    #[cfg(not(feature="qa-creeper-egg-direct"))] {let _=data;false}
}
#[cfg(feature="qa-creeper-egg-direct")]
fn composite_creeper_outer(data:&[u8])->bool{
    #[cfg(feature="qa-general79-composite")] {return save_version_of(data)==Some(mycelium_profile::VERSION)&&mycelium_profile::owns_inner(data,creeper_egg_profile::VERSION);}
    #[cfg(not(feature="qa-general79-composite"))] {let _=data;false}
}
#[cfg(feature="qa-ocelot-egg-native")]
fn composite_ocelot_outer(data:&[u8])->bool{
    #[cfg(feature="qa-general79-composite")] {return selected_egg_chain_owns(data,ocelot_profile::VERSION);}
    #[cfg(not(feature="qa-general79-composite"))] {let _=data;false}
}
#[cfg(feature="qa-parrot-egg-native")]
fn composite_parrot_outer(data:&[u8])->bool{
    #[cfg(feature="qa-general79-composite")] {return selected_egg_chain_owns(data,parrot_profile::VERSION);}
    #[cfg(not(feature="qa-general79-composite"))] {let _=data;false}
}

#[cfg(all(test,not(feature="qa-skeleton-egg-app")))]
#[test]
fn equine_egg_feature_off_refuses_actual_and_stripped(){
    let Some(root)=std::env::var_os("TECHCRAFT_EGE_WITNESS")else{return};
    let root=std::path::PathBuf::from(root);
    let actual=std::fs::read(root.join("actual-equine-egg.ege1")).unwrap();
    let stripped=std::fs::read(root.join("stripped-equine-egg.eqe1")).unwrap();
    assert_eq!(save_version_of(&actual),Some(u32::from_le_bytes(*b"EGE1")));
    assert_eq!(save_version_of(&stripped),Some(u32::from_le_bytes(*b"EQE1")));
    assert!(!supported_disk_version(u32::from_le_bytes(*b"EGE1"))&&!supported_disk_version(u32::from_le_bytes(*b"EQE1")));
    assert!(game_from_bytes(&actual).is_err()&&game_from_bytes(&stripped).is_err());
    println!("EQUINE_EGG_FEATURE_OFF_OK actual_EGE1=1 stripped_EQE1=1 unknown_versions=2");
}

#[cfg(all(test,feature="qa-common-hopper-oriented-block",feature="visual-creeper-astra"))]
#[test]
fn approved_g51_brasa_hopper_composter_combined_archive(){
    use crate::{block::{oriented_hopper,COMPOSTER},common_hopper::HopperFacing,
        composter::PlayerUse,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE,ITEM_SEEDS},
        tech::TechState};
    let items=ItemRegistry::new();
    let mut w=World::new(73);
    let p=IVec3::new(-33,169,18);
    let c=p+IVec3::new(1,0,0);
    w.set_block_quiet(p,oriented_hopper(HopperFacing::East));
    w.set_block_quiet(c,COMPOSTER);
    let mut feed=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,1));
    assert!(matches!(w.common_composter_use(c,&mut feed,&items,false,||panic!("first valid item")),PlayerUse::Success{raised:Some(true),..}));
    assert!(feed.is_none());
    let mut tech=TechState::new();tech.ensure_kinetic(p);
    let node=tech.kinetic.nodes.get_mut(&p).unwrap();
    assert!(node.claim_common_hopper(&items));
    let slots=[None,None,None,None,Some(ItemStack::new(&items,ITEM_SEEDS,9))];
    assert!(node.replace_common_hopper_slots(slots,&items));
    node.hopper_cooldown=6;
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();
    let ench=HashMap::new();let anv=HashMap::new();
    let village=crate::village::VillageState::default();
    let mut mob=Mob::new(MobKind::Creeper,Vec3::new(-32.,170.,18.),99);
    mob.creeper_charged=true;mob.health=7.;mob.vel.x=1.;
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&ench,
        anvils:&anv,tech:Some(&tech),village:Some(VillageSave{state:&village,mobs:std::slice::from_ref(&mob)}),
        endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=game_to_bytes_extras(&w,None,&extras);
    assert_eq!(save_version_of(&bytes),Some(brasa::VERSION));
    let end=bytes.len()-4;let ftr=end-12;assert_eq!(&bytes[ftr+8..end],b"HPC1");
    let n=u64::from_le_bytes(bytes[ftr..ftr+8].try_into().unwrap()) as usize;
    let hpc=&bytes[..n];assert_eq!(&hpc[hpc.len()-8..hpc.len()-4],b"HPCF");
    assert_eq!(&hpc[hpc.len()-12..hpc.len()-8],b"CMP1");
    let game=game_from_bytes(&bytes).unwrap();
    assert_eq!(game.versao,brasa::VERSION);
    assert_eq!(game.world.get_block(p),oriented_hopper(HopperFacing::East));
    assert_eq!(game.tech.kinetic.nodes[&p].common_hopper_slots(),Some(slots));
    assert_eq!(game.tech.kinetic.nodes[&p].hopper_cooldown,6);
    assert_eq!(game.world.common_composter_state(c).unwrap().level(),1);
    assert_eq!(game.village_mobs.iter().filter(|m|m.id==mob.id&&m.creeper_charged&&m.health==7.&&m.vel.x==1.).count(),1);
    let again=SaveExtras{tech:Some(&game.tech),village:Some(VillageSave{state:&village,mobs:&game.village_mobs}),..extras};
    assert_eq!(game_to_bytes_extras(&game.world,None,&again),bytes);
    if let Some(path)=std::env::var_os("TECHCRAFT_G51_BRASA_MIXED_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("G51_BRASA_HPC1_CMP1_MIXED_OK versions=3 oriented=1 five_slots=1 charged=1 exact_reencode=1");
}

#[cfg(all(test,not(feature="qa-common-hopper-native"),feature="visual-creeper-astra"))]
#[test]
fn approved_g51_brasa_native_inner_old_reader_refuses(){
    if let Some(path)=std::env::var_os("TECHCRAFT_G51_BRASA_MIXED_WITNESS"){
        let bytes=std::fs::read(path).unwrap();
        assert_eq!(save_version_of(&bytes),Some(brasa::VERSION));
        assert!(game_from_bytes(&bytes).is_err());
        println!("G51_BRASA_MIXED_OLD_READER_REFUSED");
    }
}

#[cfg(all(test,feature="qa-hut-cat-native",feature="qa-native-world-clock",feature="qa-common-hopper-oriented-block",feature="visual-creeper-astra"))]
#[test]
fn approved_g55_brasa_clock_cat_hopper_composter_combined_archive(){
    use crate::{block::{oriented_hopper,COMPOSTER},common_hopper::HopperFacing,
        composter::PlayerUse,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE,ITEM_SEEDS},
        tech::TechState};
    let items=ItemRegistry::new();
    let mut w=World::new(73);
    let p=IVec3::new(-33,169,18);
    let c=p+IVec3::new(1,0,0);
    w.set_block_quiet(p,oriented_hopper(HopperFacing::East));
    w.set_block_quiet(c,COMPOSTER);
    let mut feed=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,1));
    assert!(matches!(w.common_composter_use(c,&mut feed,&items,false,||panic!("first valid item")),PlayerUse::Success{raised:Some(true),..}));
    assert!(feed.is_none());
    let mut tech=TechState::new();tech.ensure_kinetic(p);
    let node=tech.kinetic.nodes.get_mut(&p).unwrap();
    assert!(node.claim_common_hopper(&items));
    let slots=[None,None,None,None,Some(ItemStack::new(&items,ITEM_SEEDS,9))];
    assert!(node.replace_common_hopper_slots(slots,&items));
    node.hopper_cooldown=6;
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();
    let ench=HashMap::new();let anv=HashMap::new();
    let village=crate::village::VillageState::default();
    let mut mob=Mob::new(MobKind::Creeper,Vec3::new(-32.,170.,18.),99);
    mob.creeper_charged=true;mob.health=7.;mob.vel.x=1.;
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&ench,
        anvils:&anv,tech:Some(&tech),village:Some(VillageSave{state:&village,mobs:std::slice::from_ref(&mob)}),
        endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let cats=crate::hut_cat_native::snapshot(&[Mob::new(MobKind::Cat,Vec3::new(-30.,170.,18.),73)]);
    assert!(w.set_hut_cat_records(&cats));
    let clock=crate::native_world_clock::Clock::from_parts(73_000,192,500_000_000,true).unwrap();
    w.native_clock=Some(clock);
    let bytes=game_to_bytes_extras(&w,None,&extras);
    assert_eq!(save_version_of(&bytes),Some(brasa::VERSION));
    let end=bytes.len()-4;let ftr=end-12;assert_eq!(&bytes[ftr+8..end],b"NWC1");
    let n=u64::from_le_bytes(bytes[ftr..ftr+8].try_into().unwrap()) as usize;
    let nwc=&bytes[..n];assert_eq!(&nwc[nwc.len()-8..nwc.len()-4],b"NWCF");
    assert_eq!(&nwc[nwc.len()-12..nwc.len()-8],b"HCT1");
    let game=game_from_bytes(&bytes).unwrap();
    assert_eq!(game.versao,brasa::VERSION);
    assert_eq!(game.world.native_clock,Some(clock));
    assert_eq!(game.world.hut_cat_records(),cats.as_slice());
    assert_eq!(game.world.get_block(p),oriented_hopper(HopperFacing::East));
    assert_eq!(game.tech.kinetic.nodes[&p].common_hopper_slots(),Some(slots));
    assert_eq!(game.tech.kinetic.nodes[&p].hopper_cooldown,6);
    assert_eq!(game.world.common_composter_state(c).unwrap().level(),1);
    assert_eq!(game.village_mobs.iter().filter(|m|m.id==mob.id&&m.creeper_charged&&m.health==7.&&m.vel.x==1.).count(),1);
    let again=SaveExtras{tech:Some(&game.tech),village:Some(VillageSave{state:&village,mobs:&game.village_mobs}),..extras};
    assert_eq!(game_to_bytes_extras(&game.world,None,&again),bytes);
    if let Some(path)=std::env::var_os("TECHCRAFT_G55_BRASA_MIXED_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("G55_BRASA_NWC1_HCT1_HPC1_CMP1_MIXED_OK versions=5 clock=1 cat=1 oriented=1 five_slots=1 charged=1 exact_reencode=1");
}

#[cfg(all(test,feature="qa-horse-life-native",feature="qa-hut-cat-native",feature="qa-native-world-clock",feature="qa-common-hopper-oriented-block",feature="visual-creeper-astra"))]
#[test]
fn approved_g56_horse_brasa_clock_cat_hopper_composter_combined_archive(){
    use crate::{block::{oriented_hopper,COMPOSTER},common_hopper::HopperFacing,
        composter::PlayerUse,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE,ITEM_SEEDS},
        tech::TechState};
    let items=ItemRegistry::new();
    let mut w=World::new(73);
    let p=IVec3::new(-33,169,18);
    let c=p+IVec3::new(1,0,0);
    w.set_block_quiet(p,oriented_hopper(HopperFacing::East));
    w.set_block_quiet(c,COMPOSTER);
    let mut feed=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,1));
    assert!(matches!(w.common_composter_use(c,&mut feed,&items,false,||panic!("first valid item")),PlayerUse::Success{raised:Some(true),..}));
    assert!(feed.is_none());
    let mut tech=TechState::new();tech.ensure_kinetic(p);
    let node=tech.kinetic.nodes.get_mut(&p).unwrap();
    assert!(node.claim_common_hopper(&items));
    let slots=[None,None,None,None,Some(ItemStack::new(&items,ITEM_SEEDS,9))];
    assert!(node.replace_common_hopper_slots(slots,&items));
    node.hopper_cooldown=6;
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();
    let ench=HashMap::new();let anv=HashMap::new();
    let village=crate::village::VillageState::default();
    let mut mob=Mob::new(MobKind::Creeper,Vec3::new(-32.,170.,18.),99);
    mob.creeper_charged=true;mob.health=7.;mob.vel.x=1.;
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&ench,
        anvils:&anv,tech:Some(&tech),village:Some(VillageSave{state:&village,mobs:std::slice::from_ref(&mob)}),
        endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let cats=crate::hut_cat_native::snapshot(&[Mob::new(MobKind::Cat,Vec3::new(-30.,170.,18.),73)]);
    assert!(w.set_hut_cat_records(&cats));
    let clock=crate::native_world_clock::Clock::from_parts(73_000,192,500_000_000,true).unwrap();
    w.native_clock=Some(clock);
    use crate::{horse::HorseRecord,horse_breeding::{Archive,Record,Life,Phenotype,Attributes}};
    let horse=HorseRecord{id:1,pos:Vec3::new(-30.,170.,18.),yaw:0.,temper:3,tamed:false,saddled:false,health:20.,armor:None};
    assert!(w.set_horse_records(&[horse]));
    let row=Record{id:1,life:Life::baby(),phenotype:Phenotype{color:4,markings:3},attributes:Attributes{health:24.,jump_strength:0.71,movement_speed:0.21}};
    let archive=Archive{records:vec![row],phase:0.021};assert!(w.set_horse_life_archive(Some(archive.clone())));
    let bytes=game_to_bytes_extras(&w,None,&extras);
    assert_eq!(save_version_of(&bytes),Some(horse_life_profile::VERSION));
    let end=bytes.len()-4;let ftr=end-12;assert_eq!(&bytes[ftr+8..end],b"HLFF");
    assert_eq!(&bytes[ftr+4..ftr+8],b"BRS1");
    let game=game_from_bytes(&bytes).unwrap();
    assert_eq!(game.versao,horse_life_profile::VERSION);
    assert_eq!(game.world.horse_life_archive(),Some(&archive));
    assert_eq!(game.world.native_clock,Some(clock));
    assert_eq!(game.world.hut_cat_records(),cats.as_slice());
    assert_eq!(game.world.get_block(p),oriented_hopper(HopperFacing::East));
    assert_eq!(game.tech.kinetic.nodes[&p].common_hopper_slots(),Some(slots));
    assert_eq!(game.tech.kinetic.nodes[&p].hopper_cooldown,6);
    assert_eq!(game.world.common_composter_state(c).unwrap().level(),1);
    assert_eq!(game.village_mobs.iter().filter(|m|m.id==mob.id&&m.creeper_charged&&m.health==7.&&m.vel.x==1.).count(),1);
    let again=SaveExtras{tech:Some(&game.tech),village:Some(VillageSave{state:&village,mobs:&game.village_mobs}),..extras};
    assert_eq!(game_to_bytes_extras(&game.world,None,&again),bytes);
    if let Some(path)=std::env::var_os("TECHCRAFT_G56_SIX_ENVELOPE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("G56_HLF1_BRASA_NWC1_HCT1_HPC1_CMP1_MIXED_OK versions=6 horse=1 clock=1 cat=1 oriented=1 five_slots=1 charged=1 exact_reencode=1");
}

#[cfg(test)]
#[test]
fn ordinary_plain_bow_unscoped_reader_refuses_actual_witnesses(){
    let Some(dir)=std::env::var_os("TECHCRAFT_OBP_WITNESS") else{return};
    for file in ["zero.obp","zero.inner","marked.obp","marked.inner","marked.rowonly","alz.obp","alz.inner","msr.obp","msr.inner","both.obp","both.inner","both-zero.obp","both-zero.inner"] {
        let bytes=std::fs::read(std::path::Path::new(&dir).join(file)).unwrap();
        assert!(game_from_bytes(&bytes).is_err(),"{file} admitted without private scope");
    }
    for name in ["legacy.dvxl","legacy-alz.dvxl","legacy-msr.dvxl","legacy-alz-msr.dvxl"] {
    let bytes=std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.base_seed,82820602);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(&g.endgame),structures:None,brewing:None,wither:None,beacons:None};
    assert_eq!(game_to_bytes_dimensions(g.base_seed,&g.world,g.player.as_ref(),&ex,&[]),bytes,"{name}");
    }
    println!("ORDINARY_PLAIN_BOW_UNSCOPED_REFUSES_OK thirteen_real_witnesses=13 row_only=1 legacy_exact=4");
}
