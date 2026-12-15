//! Migração de save v15 (altura 128) para v16 (altura 256):
//! chunk editado antigo deslocado +96 em Y com subsolo novo gerado
//! embaixo no mundo principal (ar no infernal/final), bedrock das
//! duas camadas inferiores antigas virando ardósia profunda só no
//! mundo principal, toda posição Y persistida subindo +96, backup
//! `.bak` ao carregar arquivo antigo e roundtrip v16 estável.
//!
//! O save v15 é montado byte a byte aqui (layout da v15), porque a
//! API de escrita atual já grava v16 — é a única forma de provar a
//! leitura do formato antigo de verdade.

use std::path::PathBuf;

use jogo_voxel::block::{BlockId, AIR, BEDROCK, DEEPSLATE, DIRT, GLASS, GLOWSTONE, OBSIDIAN, STONE};
use jogo_voxel::chunk::{ChunkPos, WORLD_HEIGHT};
use jogo_voxel::dimension::Dimension;
use jogo_voxel::generation::generate_chunk;
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::MobKind;
use jogo_voxel::save::{
    backup_path, game_from_bytes, game_to_bytes_dimensions_weather, load_game,
    migrate_legacy_chunk_blocks, save_version_of, SaveExtras, SaveGame, VillageSave,
    LEGACY_CHUNK_VOLUME, MIGRATED_CHUNK_VOLUME, MIGRATION_Y_SHIFT, SAVE_VERSION,
};
use jogo_voxel::village::OFFERS_PER_PROFESSION;
use jogo_voxel::world::World;

const SEED: u64 = 20261212;
const DY: i32 = MIGRATION_Y_SHIFT;

// ---------- montagem manual do save v15 ----------

#[derive(Default)]
struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn pos(&mut self, p: IVec3) {
        self.i32(p.x);
        self.i32(p.y);
        self.i32(p.z);
    }
    fn vec3(&mut self, p: Vec3) {
        self.f32(p.x);
        self.f32(p.y);
        self.f32(p.z);
    }
    /// Slot vazio no formato v5+.
    fn slot(&mut self) {
        self.u16(0);
        self.u8(0);
        self.u16(0xFFFF);
        self.u32(0);
        self.u8(0);
    }
    fn slots(&mut self, n: usize) {
        for _ in 0..n {
            self.slot();
        }
    }
    fn chunk(&mut self, pos: ChunkPos, blocks: &[BlockId]) {
        assert_eq!(blocks.len(), LEGACY_CHUNK_VOLUME);
        self.i32(pos.x);
        self.i32(pos.z);
        let mut runs: Vec<(u32, u16)> = Vec::new();
        for b in blocks {
            match runs.last_mut() {
                Some((count, id)) if *id == b.0 => *count += 1,
                _ => runs.push((1, b.0)),
            }
        }
        self.u32(runs.len() as u32);
        for (count, id) in runs {
            self.u32(count);
            self.u16(id);
        }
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

fn old_blocks() -> Vec<BlockId> {
    vec![AIR; LEGACY_CHUNK_VOLUME]
}
fn set_old(blocks: &mut [BlockId], x: i32, y: i32, z: i32, id: BlockId) {
    blocks[(x + z * 16 + y * 256) as usize] = id;
}

/// Posições antigas (pré-migração) de cada sistema, Y distinto por
/// sistema para uma troca de seção não passar despercebida.
mod antigo {
    use jogo_voxel::math::{IVec3, Vec3};
    pub const JOGADOR: Vec3 = Vec3::new(8.5, 66.0, 8.5);
    pub const SPAWN: Vec3 = Vec3::new(9.5, 67.0, 9.5);
    pub const FORNALHA: IVec3 = IVec3::new(1, 40, 1);
    pub const BAU: IVec3 = IVec3::new(2, 41, 2);
    pub const BOTAO: IVec3 = IVec3::new(3, 42, 3);
    pub const MESA: IVec3 = IVec3::new(4, 43, 4);
    pub const BIGORNA: IVec3 = IVec3::new(5, 44, 5);
    pub const MAQUINA: IVec3 = IVec3::new(6, 45, 6);
    pub const CONDUTE: IVec3 = IVec3::new(7, 46, 7);
    pub const DRIVE: IVec3 = IVec3::new(8, 47, 8);
    pub const INTERFACE: IVec3 = IVec3::new(9, 48, 9);
    pub const CPU: IVec3 = IVec3::new(10, 49, 10);
    pub const TERMINAL: IVec3 = IVec3::new(11, 50, 11);
    pub const CINETICA: IVec3 = IVec3::new(12, 51, 12);
    pub const BAU_VILA: IVec3 = IVec3::new(13, 52, 13);
    pub const ALDEAO: Vec3 = Vec3::new(14.5, 53.0, 14.5);
    pub const CASA: IVec3 = IVec3::new(14, 54, 14);
    pub const CAMA: IVec3 = IVec3::new(15, 55, 15);
    pub const ESTACAO: IVec3 = IVec3::new(16, 56, 16);
    pub const CENTRO_VILA: IVec3 = IVec3::new(17, 57, 17);
    pub const HOME_CENTER: IVec3 = IVec3::new(18, 58, 18);
    pub const GOLEM: Vec3 = Vec3::new(19.5, 59.0, 19.5);
    pub const GOLEM_HOME: IVec3 = IVec3::new(20, 60, 20);
    pub const DRAGAO: Vec3 = Vec3::new(21.5, 61.0, 21.5);
    pub const BAU_ESTRUTURA: IVec3 = IVec3::new(22, 62, 22);
    pub const SUPORTE: IVec3 = IVec3::new(23, 63, 23);
    pub const WITHER: Vec3 = Vec3::new(24.5, 64.0, 24.5);
    pub const FAROL: IVec3 = IVec3::new(25, 65, 25);
    pub const BAU_INFERNAL: IVec3 = IVec3::new(2, 30, 2);
}

fn subiu(p: IVec3) -> IVec3 {
    IVec3::new(p.x, p.y + DY, p.z)
}
fn subiu_f(p: Vec3) -> Vec3 {
    Vec3::new(p.x, p.y + DY as f32, p.z)
}

/// Extras v15 completos (dimensão ativa): um item de cada sistema.
fn extras_completos(w: &mut W) {
    use antigo::*;
    // Fornalhas (v3)
    w.u32(1);
    w.pos(FORNALHA);
    w.slots(3);
    for _ in 0..4 {
        w.f32(0.0);
    }
    // Baús + botões (v4)
    w.u32(1);
    w.pos(BAU);
    w.slots(27);
    w.u32(1);
    w.pos(BOTAO);
    w.f32(0.5);
    // Mesas + bigornas (v5)
    w.u32(1);
    w.pos(MESA);
    w.slots(2);
    w.u32(1);
    w.pos(BIGORNA);
    w.slots(2);
    w.u8(0); // nome vazio
    // Tech: máquinas + conduítes (v7)
    w.u32(1);
    w.pos(MAQUINA);
    w.u8(0); // gerador
    w.u8(0); // tier
    w.slots(3);
    w.u64(0);
    w.u32(0);
    w.u32(0);
    w.u32(0);
    w.u8(0);
    w.u32(1);
    w.pos(CONDUTE);
    for _ in 0..6 {
        w.u8(0);
        w.u16(0);
    }
    w.slot();
    w.u8(0);
    w.u32(0);
    w.u32(0);
    // Digital: drives, interfaces, CPUs, terminais (v8)
    w.u32(1);
    w.pos(DRIVE);
    w.u8(0); // células
    w.u32(1);
    w.pos(INTERFACE);
    w.u8(0);
    w.u16(0);
    w.u32(0);
    w.slot();
    w.u32(1);
    w.pos(CPU);
    w.u8(0); // padrões
    w.u8(0); // sem trabalho
    w.u32(1);
    w.pos(TERMINAL);
    // Cinética (v10)
    w.u32(1);
    w.pos(CINETICA);
    w.u32(0);
    w.slots(2);
    w.f32(0.0);
    w.u16(0);
    w.u8(0); // itens da correia
    w.slot();
    w.u32(0);
    w.f32(0.0);
    // Vila (v11): nasceu 1, baú entregue, aldeão + golem vivos
    w.u32(1);
    w.i32(0);
    w.i32(0);
    w.u8(0);
    w.u32(1);
    w.pos(BAU_VILA);
    w.u32(2);
    // aldeão
    w.u8(0);
    w.u64(111);
    w.vec3(ALDEAO);
    w.vec3(Vec3::new(1.0, 2.0, 3.0)); // velocidade: NÃO desloca
    w.f32(0.0);
    w.f32(20.0);
    w.u8(1);
    w.pos(HOME_CENTER);
    w.u8(0); // sem profissão
    w.u8(1); // nível
    w.u32(0); // xp
    w.pos(CASA);
    w.pos(CAMA);
    w.pos(ESTACAO);
    w.pos(CENTRO_VILA);
    for _ in 0..OFFERS_PER_PROFESSION {
        w.u8(0);
    }
    w.f32(0.0);
    // golem
    w.u8(1);
    w.u64(222);
    w.vec3(GOLEM);
    w.vec3(Vec3::ZERO);
    w.f32(0.0);
    w.f32(100.0);
    w.u8(1);
    w.pos(GOLEM_HOME);
    // Progressão final (v12): dragão vivo
    w.u8(0);
    w.u8(0);
    w.u16(0x03FF);
    w.u8(1);
    w.f32(200.0);
    w.vec3(DRAGAO);
    w.vec3(Vec3::new(0.0, 0.0, 8.0)); // velocidade: NÃO desloca
    w.f32(0.0);
    w.f32(0.0);
    w.f32(0.0);
    w.u8(0); // fase
    // Baús de estrutura entregues (v13)
    w.u32(1);
    w.pos(BAU_ESTRUTURA);
    // Suportes de poções (v14)
    w.u32(1);
    w.pos(SUPORTE);
    w.slots(5);
    w.u8(0);
    w.f32(0.0);
    // Wither + faróis (v15)
    w.u8(1);
    w.f32(300.0);
    w.vec3(WITHER);
    w.vec3(Vec3::ZERO);
    w.f32(0.0);
    w.f32(0.0);
    w.u32(1);
    w.pos(FAROL);
    w.u8(255);
    w.u8(0);
}

/// Extras v15 vazios (dimensão final inativa).
fn extras_vazios(w: &mut W) {
    for _ in 0..15 {
        w.u32(0); // fornalhas..cinética + vila (3 contagens)
    }
    // progressão final: não derrotado, sem saída, cristais, sem chefe
    w.u8(0);
    w.u8(0);
    w.u16(0x03FF);
    w.u8(0);
    w.u32(0); // estruturas
    w.u32(0); // suportes
    w.u8(0); // wither
    w.u32(0); // faróis
}

/// Extras v15 só com um baú (dimensão infernal inativa).
fn extras_so_bau(w: &mut W) {
    w.u32(0); // fornalhas
    w.u32(1);
    w.pos(antigo::BAU_INFERNAL);
    w.slots(27);
    for _ in 0..13 {
        w.u32(0); // botões..cinética + vila (3 contagens)
    }
    w.u8(0);
    w.u8(0);
    w.u16(0x03FF);
    w.u8(0);
    w.u32(0);
    w.u32(0);
    w.u8(0);
    w.u32(0);
}

fn save_v15() -> Vec<u8> {
    let mut w = W::default();
    w.0.extend_from_slice(b"DVXL");
    w.u32(15);
    w.u64(SEED);
    w.u8(0); // dimensão ativa: principal
    // Chunk editado antigo do mundo principal em (0,0)
    let mut blocks = old_blocks();
    for x in 0..16 {
        for z in 0..16 {
            set_old(&mut blocks, x, 0, z, BEDROCK);
        }
    }
    set_old(&mut blocks, 2, 0, 0, STONE); // piso antigo que não é bedrock
    set_old(&mut blocks, 1, 1, 0, BEDROCK);
    set_old(&mut blocks, 3, 1, 0, DIRT);
    set_old(&mut blocks, 3, 10, 4, OBSIDIAN); // marcador
    set_old(&mut blocks, 5, 50, 5, BEDROCK); // bedrock fora do piso
    set_old(&mut blocks, 6, 127, 6, GLASS); // topo antigo
    w.u32(1);
    w.chunk(ChunkPos::new(0, 0), &blocks);
    // Jogador (v2 + XP v3 + armadura v5 + efeitos v14)
    w.u8(1);
    w.u8(0); // survival
    w.f32(20.0);
    w.f32(20.0);
    w.f32(5.0);
    w.vec3(antigo::JOGADOR);
    w.f32(0.0);
    w.f32(0.0);
    w.vec3(antigo::SPAWN);
    w.u8(0);
    w.slots(36);
    w.u32(0);
    w.u32(0);
    w.u32(0);
    w.slots(4);
    w.u64(0);
    w.f32(0.0);
    w.f32(0.0);
    w.u64(0);
    w.u8(0); // efeitos
    extras_completos(&mut w);
    // Dimensões inativas (v12): infernal com chunk+baú, final vazia
    w.u8(2);
    w.u8(1); // infernal
    let mut infernal = old_blocks();
    for x in 0..16 {
        for z in 0..16 {
            set_old(&mut infernal, x, 0, z, BEDROCK);
            set_old(&mut infernal, x, 127, z, BEDROCK);
        }
    }
    set_old(&mut infernal, 2, 10, 2, GLOWSTONE);
    w.u32(1);
    w.chunk(ChunkPos::new(1, -1), &infernal);
    extras_so_bau(&mut w);
    w.u8(2); // final
    w.u32(0);
    extras_vazios(&mut w);
    // Clima (v13): limpo
    w.u8(0);
    w.f32(100.0);
    w.u64(42);
    let crc = crc32(&w.0);
    w.u32(crc);
    w.0
}

// ---------- conversão pura de chunk ----------

#[test]
fn conversao_pura_de_chunk_antigo() {
    let mut old = old_blocks();
    for x in 0..16 {
        for z in 0..16 {
            set_old(&mut old, x, 0, z, BEDROCK);
        }
    }
    set_old(&mut old, 2, 0, 0, STONE);
    set_old(&mut old, 1, 1, 0, BEDROCK);
    set_old(&mut old, 3, 1, 0, DIRT);
    set_old(&mut old, 3, 10, 4, OBSIDIAN);
    set_old(&mut old, 5, 50, 5, BEDROCK);
    set_old(&mut old, 6, 127, 6, GLASS);

    // Chunk "gerado" sintético: só y<96 pode ser copiado dele.
    let mut generated = vec![AIR; MIGRATED_CHUNK_VOLUME];
    let set_new = |blocks: &mut [BlockId], x: i32, y: i32, z: i32, id: BlockId| {
        blocks[(x + z * 16 + y * 256) as usize] = id;
    };
    set_new(&mut generated, 0, 0, 0, BEDROCK);
    set_new(&mut generated, 0, 50, 0, STONE);
    set_new(&mut generated, 0, 95, 0, DEEPSLATE);
    set_new(&mut generated, 0, 96, 0, jogo_voxel::block::GRASS);
    set_new(&mut generated, 0, 200, 0, GLASS);
    let get = |blocks: &[BlockId], x: i32, y: i32, z: i32| {
        blocks[(x + z * 16 + y * 256) as usize]
    };

    let migrated = migrate_legacy_chunk_blocks(&old, Dimension::Overworld, Some(&generated))
        .expect("converte");
    assert_eq!(migrated.len(), MIGRATED_CHUNK_VOLUME);
    // Subsolo novo veio do gerado
    assert_eq!(get(&migrated, 0, 0, 0), BEDROCK);
    assert_eq!(get(&migrated, 0, 50, 0), STONE);
    assert_eq!(get(&migrated, 0, 95, 0), DEEPSLATE);
    // Conteúdo antigo deslocado; bedrock do piso virou ardósia e a
    // grama gerada em y96 NÃO sobrescreveu o chunk editado
    assert_eq!(get(&migrated, 0, 96, 0), DEEPSLATE);
    assert_eq!(get(&migrated, 2, 96, 0), STONE, "piso antigo não-bedrock fica");
    assert_eq!(get(&migrated, 1, 97, 0), DEEPSLATE);
    assert_eq!(get(&migrated, 3, 97, 0), DIRT);
    assert_eq!(get(&migrated, 3, 106, 4), OBSIDIAN, "marcador +96");
    assert_eq!(get(&migrated, 5, 146, 5), BEDROCK, "bedrock fora do piso não converte");
    assert_eq!(get(&migrated, 6, 223, 6), GLASS, "topo antigo em y223");
    assert!(
        migrated[224 * 256..].iter().all(|b| *b == AIR),
        "acima do mundo antigo é ar"
    );

    // Infernal/final: ar embaixo, bedrock do piso/teto preservada
    for dim in [Dimension::Infernal, Dimension::Final] {
        let migrated = migrate_legacy_chunk_blocks(&old, dim, None).expect("converte");
        assert!(migrated[..96 * 256].iter().all(|b| *b == AIR), "{dim:?}: subsolo é ar");
        assert_eq!(get(&migrated, 0, 96, 0), BEDROCK, "{dim:?}: piso não converte");
        assert_eq!(get(&migrated, 1, 97, 0), BEDROCK);
        assert_eq!(get(&migrated, 3, 106, 4), OBSIDIAN);
    }

    // Volume errado não converte
    assert!(migrate_legacy_chunk_blocks(&old[..100], Dimension::Overworld, None).is_none());
    assert!(
        migrate_legacy_chunk_blocks(&old, Dimension::Overworld, Some(&generated[..100]))
            .is_none(),
        "gerado sem camadas para o subsolo"
    );
}

// ---------- migração completa v15 -> v16 ----------

#[test]
fn save_v15_migra_chunk_jogador_e_extras() {
    assert_eq!(SAVE_VERSION, 16);
    assert_eq!(DY, 96);
    let bytes = save_v15();
    assert_eq!(save_version_of(&bytes), Some(15));
    let loaded = game_from_bytes(&bytes).expect("save v15 migra");
    assert_eq!(loaded.base_seed, SEED);
    assert_eq!(loaded.dimension, Dimension::Overworld);

    // Jogador e spawn +96
    let player = loaded.player.as_ref().expect("jogador");
    assert_eq!(player.pos, subiu_f(antigo::JOGADOR));
    assert_eq!(player.spawn, subiu_f(antigo::SPAWN));

    // Chunk editado: subsolo = gerado novo da mesma seed/posição,
    // conteúdo antigo deslocado, bedrock do piso convertida.
    let chunk = loaded.world.chunk(ChunkPos::new(0, 0)).expect("chunk migrado");
    assert!(chunk.edited, "chunk migrado continua editado (subsolo persiste)");
    let generated = generate_chunk(SEED, ChunkPos::new(0, 0));
    assert_eq!(
        &chunk.blocks()[..96 * 256],
        &generated.blocks()[..96 * 256],
        "y0..95 é o subsolo gerado novo"
    );
    assert_eq!(chunk.get(0, 96, 0), DEEPSLATE, "bedrock antiga y0 convertida");
    assert_eq!(chunk.get(2, 96, 0), STONE);
    assert_eq!(chunk.get(1, 97, 0), DEEPSLATE, "bedrock antiga y1 convertida");
    assert_eq!(chunk.get(3, 97, 0), DIRT);
    assert_eq!(chunk.get(3, 106, 4), OBSIDIAN, "marcador deslocado +96");
    if WORLD_HEIGHT >= 256 {
        assert_eq!(chunk.blocks().len(), MIGRATED_CHUNK_VOLUME);
        assert_eq!(chunk.get(5, 146, 5), BEDROCK, "bedrock fora do piso fica");
        assert_eq!(chunk.get(6, 223, 6), GLASS, "topo antigo em y223");
        assert_eq!(chunk.get(6, 224, 6), AIR, "ar acima do mundo antigo");
        assert_eq!(chunk.get(0, 255, 0), AIR);
    }

    // Toda posição de extra +96 (e nenhuma na altura antiga)
    use antigo::*;
    for (nome, map_has, antigo_pos) in [
        ("fornalha", loaded.furnaces.contains_key(&subiu(FORNALHA)), FORNALHA),
        ("baú", loaded.chests.contains_key(&subiu(BAU)), BAU),
        ("botão", loaded.button_timers.contains_key(&subiu(BOTAO)), BOTAO),
        ("mesa", loaded.enchanting.contains_key(&subiu(MESA)), MESA),
        ("bigorna", loaded.anvils.contains_key(&subiu(BIGORNA)), BIGORNA),
        ("máquina", loaded.tech.machines.contains_key(&subiu(MAQUINA)), MAQUINA),
        ("conduíte", loaded.tech.conduits.contains_key(&subiu(CONDUTE)), CONDUTE),
        ("drive", loaded.tech.digital.drives.contains_key(&subiu(DRIVE)), DRIVE),
        ("interface", loaded.tech.digital.interfaces.contains_key(&subiu(INTERFACE)), INTERFACE),
        ("cpu", loaded.tech.digital.cpus.contains_key(&subiu(CPU)), CPU),
        ("terminal", loaded.tech.digital.terminals.contains(&subiu(TERMINAL)), TERMINAL),
        ("cinética", loaded.tech.kinetic.nodes.contains_key(&subiu(CINETICA)), CINETICA),
        ("baú de vila", loaded.village_state.claimed_chests.contains(&subiu(BAU_VILA)), BAU_VILA),
        ("baú de estrutura", loaded.structures.delivered.contains(&subiu(BAU_ESTRUTURA)), BAU_ESTRUTURA),
        ("suporte", loaded.brewing.contains_key(&subiu(SUPORTE)), SUPORTE),
        ("farol", loaded.beacons.contains_key(&subiu(FAROL)), FAROL),
    ] {
        assert!(map_has, "{nome} tinha que estar em {:?}", subiu(antigo_pos));
    }
    assert!(!loaded.furnaces.contains_key(&FORNALHA), "nada fica na altura antiga");
    // Chave legada (0,0,0) migra na leitura para a casa da mesma
    // profissão no layout novo de vila (índice 16 nesta seed/região);
    // o aldeão sintético da fixture não aponta para o centro real da
    // vila, então as referências dele só sobem +96, sem realojar.
    assert!(loaded.village_state.spawned.contains(&(0, 0, 16)), "chave de vila migrada");
    assert!(!loaded.village_state.spawned.contains(&(0, 0, 0)), "chave legada não sobra");

    // Aldeão e golem: pos/home/bed/workstation/village_center/
    // home_center +96, velocidade intacta
    let villager = loaded
        .village_mobs
        .iter()
        .find(|m| m.kind == MobKind::Villager)
        .expect("aldeão persiste");
    assert_eq!(villager.pos, subiu_f(ALDEAO));
    assert_eq!(villager.vel, Vec3::new(1.0, 2.0, 3.0), "velocidade não desloca");
    assert_eq!(villager.home_center, Some(subiu(HOME_CENTER)));
    let data = villager.villager.expect("dados do aldeão");
    assert_eq!(data.home, subiu(CASA));
    assert_eq!(data.bed, subiu(CAMA));
    assert_eq!(data.workstation, subiu(ESTACAO));
    assert_eq!(data.village_center, subiu(CENTRO_VILA));
    let golem = loaded
        .village_mobs
        .iter()
        .find(|m| m.kind == MobKind::Golem)
        .expect("golem persiste");
    assert_eq!(golem.pos, subiu_f(GOLEM));
    assert_eq!(golem.home_center, Some(subiu(GOLEM_HOME)));

    // Dragão e wither +96, velocidade intacta
    let boss = loaded.endgame.boss.as_ref().expect("dragão persiste");
    assert_eq!(boss.pos, subiu_f(DRAGAO));
    assert_eq!(boss.vel, Vec3::new(0.0, 0.0, 8.0));
    let wither = loaded.wither.as_ref().expect("wither persiste");
    assert_eq!(wither.pos, subiu_f(WITHER));

    // Infernal inativo: ar embaixo, piso/teto de bedrock deslocados
    // sem converter, baú +96
    let infernal = loaded
        .others
        .iter()
        .find(|o| o.dimension == Dimension::Infernal)
        .expect("infernal inativo");
    assert!(infernal.chests.contains_key(&subiu(BAU_INFERNAL)));
    let ichunk = infernal.world.chunk(ChunkPos::new(1, -1)).expect("chunk infernal");
    assert!(
        ichunk.blocks()[..96 * 256].iter().all(|b| *b == AIR),
        "infernal nasce com ar embaixo"
    );
    assert_eq!(ichunk.get(0, 96, 0), BEDROCK, "piso infernal não converte");
    assert_eq!(ichunk.get(2, 106, 2), GLOWSTONE);
    if WORLD_HEIGHT >= 256 {
        assert_eq!(ichunk.get(0, 223, 0), BEDROCK, "teto infernal deslocado");
        assert_eq!(ichunk.get(0, 224, 0), AIR);
    }
    assert!(loaded.others.iter().any(|o| o.dimension == Dimension::Final));
}

// ---------- roundtrip v16 + backup ----------

fn extras_de(game: &SaveGame) -> SaveExtras<'_> {
    SaveExtras {
        furnaces: &game.furnaces,
        chests: &game.chests,
        button_timers: &game.button_timers,
        enchanting: &game.enchanting,
        anvils: &game.anvils,
        tech: Some(&game.tech),
        village: Some(VillageSave { state: &game.village_state, mobs: &game.village_mobs }),
        endgame: Some(&game.endgame),
        structures: Some(&game.structures),
        brewing: Some(&game.brewing),
        wither: game.wither.as_ref(),
        beacons: Some(&game.beacons),
    }
}

fn regravar(game: &SaveGame) -> Vec<u8> {
    let others_extras: Vec<SaveExtras> = game
        .others
        .iter()
        .map(|o| SaveExtras {
            furnaces: &o.furnaces,
            chests: &o.chests,
            button_timers: &o.button_timers,
            enchanting: &o.enchanting,
            anvils: &o.anvils,
            tech: Some(&o.tech),
            village: Some(VillageSave { state: &o.village_state, mobs: &o.village_mobs }),
            endgame: Some(&o.endgame),
            structures: Some(&o.structures),
            brewing: Some(&o.brewing),
            wither: o.wither.as_ref(),
            beacons: Some(&o.beacons),
        })
        .collect();
    let others: Vec<(&World, &SaveExtras)> = game
        .others
        .iter()
        .zip(others_extras.iter())
        .map(|(o, e)| (&o.world, e))
        .collect();
    game_to_bytes_dimensions_weather(
        game.base_seed,
        &game.world,
        game.player.as_ref(),
        &extras_de(game),
        &others,
        &game.weather,
    )
}

#[test]
fn roundtrip_v16_estavel_sem_deslocar_de_novo() {
    let loaded = game_from_bytes(&save_v15()).expect("migra");
    let v16 = regravar(&loaded);
    assert_eq!(save_version_of(&v16), Some(16), "regravação já é v16");

    let reloaded = game_from_bytes(&v16).expect("v16 carrega");
    // Nada desloca segunda vez
    assert_eq!(reloaded.player.as_ref().unwrap().pos, subiu_f(antigo::JOGADOR));
    assert!(reloaded.furnaces.contains_key(&subiu(antigo::FORNALHA)));
    let chunk = reloaded.world.chunk(ChunkPos::new(0, 0)).expect("chunk v16");
    assert_eq!(chunk.get(3, 106, 4), OBSIDIAN);
    assert_eq!(chunk.get(0, 96, 0), DEEPSLATE);
    let generated = generate_chunk(SEED, ChunkPos::new(0, 0));
    assert_eq!(&chunk.blocks()[..96 * 256], &generated.blocks()[..96 * 256]);

    // Byte a byte estável: gravar o recarregado dá o mesmo arquivo
    let v16_2 = regravar(&reloaded);
    assert_eq!(v16, v16_2, "roundtrip v16 tem que ser estável");
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "techcraft-migracao-v16-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn load_game_antigo_cria_backup_e_v16_nao() {
    let dir = temp_dir("backup");
    let path = dir.join("mundo.dvxl");
    let v15 = save_v15();
    std::fs::write(&path, &v15).unwrap();

    let loaded = load_game(&path).expect("carrega e migra");
    assert_eq!(loaded.player.unwrap().pos, subiu_f(antigo::JOGADOR));
    let backup = backup_path(&path);
    assert_eq!(backup.file_name().unwrap(), "mundo.dvxl.bak");
    assert_eq!(std::fs::read(&backup).unwrap(), v15, "backup é o original intacto");
    assert_eq!(std::fs::read(&path).unwrap(), v15, "load não regrava o original");

    // Backup existente nunca é sobrescrito
    std::fs::write(&backup, b"backup-antigo").unwrap();
    load_game(&path).expect("carrega de novo");
    assert_eq!(std::fs::read(&backup).unwrap(), b"backup-antigo");

    // Save já v16 não cria backup
    let v16_path = dir.join("novo.dvxl");
    let v16 = regravar(&game_from_bytes(&v15).expect("migra"));
    std::fs::write(&v16_path, &v16).unwrap();
    load_game(&v16_path).expect("v16 carrega");
    assert!(!backup_path(&v16_path).exists(), "v16 não cria .bak");

    // Arquivo antigo corrompido: erro e nenhum backup (não bloqueia
    // o backup de um arquivo bom depois)
    let corrupt_path = dir.join("corrompido.dvxl");
    let mut corrupt = v15.clone();
    let last = corrupt.len() - 5;
    corrupt[last] ^= 0xFF;
    std::fs::write(&corrupt_path, &corrupt).unwrap();
    assert!(load_game(&corrupt_path).is_err());
    assert!(!backup_path(&corrupt_path).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

