//! Occlusion culling por seção (lógica pura, sem GPU).
//!
//! Cada chunk é dividido em 16 seções de 16×16×16 (altura 256). Para cada seção
//! calculamos a **conectividade**: quais pares de faces estão ligados
//! por ar (ou bloco não-opaco) dentro da seção — o algoritmo clássico
//! de cave culling. A partir da seção da câmera, uma BFS atravessa só
//! por onde a conectividade permite; seção subterrânea selada nunca é
//! alcançada e não desenha, mesmo dentro do frustum.
//!
//! Conservador por construção, para nunca sumir com o que deveria
//! aparecer:
//! - a seção da câmera sempre desenha e expande para todos os lados;
//! - seção sem dados de conectividade (mesh ainda não pronta) é
//!   tratada como totalmente conectada;
//! - a BFS ignora o frustum (um túnel pode sair da tela e voltar);
//!   quem corta por frustum é o desenho, seção a seção;
//! - bloco translúcido (vidro, água, folhas) conta como passagem,
//!   porque dá para enxergar através dele.
//!
//! Dá para desligar no preset; com ele desligado, volta ao frustum
//! culling por seção sozinho.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::block::{BlockId, BlockRegistry};
use crate::chunk::{
    class_table, classify, Chunk, ChunkPos, SectionSummary, CHUNK_SIZE,
};
use crate::math::Vec3;

/// Altura de uma seção e quantidade por chunk (256 / 16 = 16),
/// definidas em `chunk.rs` (dono dos resumos por seção).
pub use crate::chunk::{SECTION_HEIGHT, SECTIONS_PER_CHUNK};

/// Faces na ordem: -X, +X, -Y, +Y, -Z, +Z. Oposta = índice ^ 1.
pub const FACE_OFFSETS: [(i32, i32, i32); 6] =
    [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SectionPos {
    pub chunk: ChunkPos,
    pub section: usize,
}

impl SectionPos {
    pub fn new(chunk: ChunkPos, section: usize) -> Self {
        Self { chunk, section }
    }

    /// Seção que contém o ponto de mundo dado.
    pub fn from_world(p: Vec3) -> Self {
        let section = ((p.y.floor() as i32) / SECTION_HEIGHT)
            .clamp(0, SECTIONS_PER_CHUNK as i32 - 1) as usize;
        Self {
            chunk: ChunkPos::from_world(p.x.floor() as i32, p.z.floor() as i32),
            section,
        }
    }

    /// Caixa da seção em coordenadas de mundo (min, max).
    pub fn bounds(self) -> (Vec3, Vec3) {
        let (ox, oz) = self.chunk.origin();
        let y0 = self.section as i32 * SECTION_HEIGHT;
        (
            Vec3::new(ox as f32, y0 as f32, oz as f32),
            Vec3::new(
                ox as f32 + CHUNK_SIZE as f32,
                y0 as f32 + SECTION_HEIGHT as f32,
                oz as f32 + CHUNK_SIZE as f32,
            ),
        )
    }

    /// Vizinho na direção da face dada; `None` fora do mundo (y).
    pub fn neighbor(self, face: usize) -> Option<Self> {
        let (dx, dy, dz) = FACE_OFFSETS[face];
        let section = self.section as i32 + dy;
        if !(0..SECTIONS_PER_CHUNK as i32).contains(&section) {
            return None;
        }
        Some(Self {
            chunk: self.chunk.offset(dx, dz),
            section: section as usize,
        })
    }
}

/// Conectividade de uma seção: bit `a*6+b` ligado = dá para ir da face
/// `a` até a face `b` por dentro da seção sem atravessar bloco opaco.
pub type Connectivity = u64;

pub const FULLY_CONNECTED: Connectivity = (1u64 << 36) - 1;

pub fn faces_connected(conn: Connectivity, a: usize, b: usize) -> bool {
    conn & (1u64 << (a * 6 + b)) != 0
}

/// Calcula a conectividade das 16 seções de um chunk. Seção toda
/// opaca (0) ou sem nenhum opaco (total) sai direto do resumo do
/// chunk, sem flood fill — com a altura dobrada, a maioria das
/// seções novas é um dos dois extremos (céu vazio / subsolo selado).
/// Roda na thread de meshing, junto com a mesh (mesmo snapshot).
pub fn chunk_connectivity(chunk: &Chunk, registry: &BlockRegistry) -> [Connectivity; SECTIONS_PER_CHUNK] {
    connectivity_with_summaries(
        &|x, y, z| chunk.get(x, y, z),
        registry,
        chunk.section_summaries(),
    )
}

/// Conectividade a partir de um acessor de bloco em coordenada local —
/// é assim que a thread de meshing calcula do snapshot, sem o chunk.
pub fn connectivity_from<F: Fn(i32, i32, i32) -> BlockId>(
    get: &F,
    registry: &BlockRegistry,
) -> [Connectivity; SECTIONS_PER_CHUNK] {
    let mut out = [0u64; SECTIONS_PER_CHUNK];
    for (section, conn) in out.iter_mut().enumerate() {
        *conn = section_connectivity(get, registry, section);
    }
    out
}

/// Como `connectivity_from`, mas com os resumos por seção do chunk
/// (o snapshot de meshing carrega uma cópia): seção extrema nem
/// varre as células. Resultado idêntico ao de `connectivity_from`.
pub fn connectivity_with_summaries<F: Fn(i32, i32, i32) -> BlockId>(
    get: &F,
    registry: &BlockRegistry,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
) -> [Connectivity; SECTIONS_PER_CHUNK] {
    let mut out = [0u64; SECTIONS_PER_CHUNK];
    for (section, conn) in out.iter_mut().enumerate() {
        let summary = &summaries[section];
        *conn = if summary.all_opaque() {
            0
        } else if summary.all_non_opaque() {
            FULLY_CONNECTED
        } else {
            section_connectivity(get, registry, section)
        };
    }
    out
}

fn section_connectivity<F: Fn(i32, i32, i32) -> BlockId>(
    get: &F,
    registry: &BlockRegistry,
    section: usize,
) -> Connectivity {
    let _ = registry; // opacidade vem da tabela estática (ver chunk.rs)
    let table = class_table();
    let y0 = section as i32 * SECTION_HEIGHT;
    // Passabilidade da seção num bitset (4096 bits = 64 u64 na
    // pilha): uma varredura só, sem alocação, e o flood fill depois
    // só mexe em bits — sem consultar registry de novo por vizinho.
    // Seção extrema (tudo/nada passável) sai sem flood.
    let mut passable = [0u64; 64];
    let mut passable_count = 0usize;
    for y in 0..SECTION_HEIGHT {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                if !classify(table, get(x, y0 + y, z)).opaque {
                    let i = ((y * CHUNK_SIZE + z) * CHUNK_SIZE + x) as usize;
                    passable[i / 64] |= 1u64 << (i % 64);
                    passable_count += 1;
                }
            }
        }
    }
    if passable_count == 0 {
        return 0;
    }
    if passable_count == passable.len() * 64 {
        return FULLY_CONNECTED;
    }
    let idx = |x: i32, y: i32, z: i32| ((y * CHUNK_SIZE + z) * CHUNK_SIZE + x) as usize;
    let is_passable = |i: usize| passable[i / 64] >> (i % 64) & 1 != 0;
    let mut visited = [0u64; 64];
    let mut conn: Connectivity = 0;
    let mut stack: Vec<(i32, i32, i32)> = Vec::new();
    for y in 0..SECTION_HEIGHT {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let start = idx(x, y, z);
                if visited[start / 64] >> (start % 64) & 1 != 0 || !is_passable(start) {
                    continue;
                }
                // Flood fill deste componente, anotando as faces tocadas.
                let mut faces = 0u8;
                stack.clear();
                stack.push((x, y, z));
                visited[start / 64] |= 1u64 << (start % 64);
                while let Some((cx, cy, cz)) = stack.pop() {
                    if cx == 0 {
                        faces |= 1 << 0;
                    }
                    if cx == CHUNK_SIZE - 1 {
                        faces |= 1 << 1;
                    }
                    if cy == 0 {
                        faces |= 1 << 2;
                    }
                    if cy == SECTION_HEIGHT - 1 {
                        faces |= 1 << 3;
                    }
                    if cz == 0 {
                        faces |= 1 << 4;
                    }
                    if cz == CHUNK_SIZE - 1 {
                        faces |= 1 << 5;
                    }
                    for (dx, dy, dz) in FACE_OFFSETS {
                        let (nx, ny, nz) = (cx + dx, cy + dy, cz + dz);
                        if (0..CHUNK_SIZE).contains(&nx)
                            && (0..SECTION_HEIGHT).contains(&ny)
                            && (0..CHUNK_SIZE).contains(&nz)
                        {
                            let ni = idx(nx, ny, nz);
                            if visited[ni / 64] >> (ni % 64) & 1 == 0 && is_passable(ni) {
                                visited[ni / 64] |= 1u64 << (ni % 64);
                                stack.push((nx, ny, nz));
                            }
                        }
                    }
                }
                for a in 0..6 {
                    if faces & (1 << a) != 0 {
                        for b in 0..6 {
                            if faces & (1 << b) != 0 {
                                conn |= 1u64 << (a * 6 + b);
                            }
                        }
                    }
                }
            }
        }
    }
    conn
}

/// Seções visíveis a partir da câmera pela BFS de conectividade.
/// `connectivity` só precisa ter as seções já meshadas; seção ativa sem
/// dado entra como totalmente conectada (conservador). Chunk fora do
/// conjunto ativo não é atravessado nem desenhado.
pub fn visible_sections(
    camera: Vec3,
    connectivity: &HashMap<SectionPos, Connectivity>,
    active: &HashSet<ChunkPos>,
) -> HashSet<SectionPos> {
    let start = SectionPos::from_world(camera);
    let mut visible: HashSet<SectionPos> = HashSet::new();
    if !active.contains(&start.chunk) {
        // Câmera fora do mundo ativo (voando rápido): não arrisca sumir
        // com nada — tudo que está ativo desenha.
        for chunk in active {
            for section in 0..SECTIONS_PER_CHUNK {
                visible.insert(SectionPos::new(*chunk, section));
            }
        }
        return visible;
    }
    // BFS sobre grade densa indexada por aritmética, sem HashMap no
    // caminho quente: a versão com HashMap<SectionPos,_> + HashSet de
    // ativos por vizinho custava ~11-14 ms/frame nesta VM no raio 8
    // (medido no bench) — sozinha ela segurava o frame. A grade cobre
    // o retângulo dos chunks ativos; conectividade e ativo viram
    // arrays uma vez, e a fila carrega índices inteiros.
    let (mut min_x, mut min_z) = (i32::MAX, i32::MAX);
    let (mut max_x, mut max_z) = (i32::MIN, i32::MIN);
    for chunk in active {
        min_x = min_x.min(chunk.x);
        max_x = max_x.max(chunk.x);
        min_z = min_z.min(chunk.z);
        max_z = max_z.max(chunk.z);
    }
    let width = (max_x - min_x + 1).max(1) as usize;
    let depth = (max_z - min_z + 1).max(1) as usize;
    let section_count = width * depth * SECTIONS_PER_CHUNK;
    let index_of = |pos: SectionPos| -> Option<usize> {
        let cx = pos.chunk.x - min_x;
        let cz = pos.chunk.z - min_z;
        if cx < 0 || cz < 0 || cx as usize >= width || cz as usize >= depth {
            return None;
        }
        Some(((cz as usize * width + cx as usize) * SECTIONS_PER_CHUNK) + pos.section)
    };
    let mut conn_grid = vec![FULLY_CONNECTED; section_count];
    for (pos, conn) in connectivity {
        if let Some(idx) = index_of(*pos) {
            conn_grid[idx] = *conn;
        }
    }
    let mut active_grid = vec![false; width * depth];
    for chunk in active {
        let cx = (chunk.x - min_x) as usize;
        let cz = (chunk.z - min_z) as usize;
        active_grid[cz * width + cx] = true;
    }
    // visited_from[seção] = máscara das faces de entrada já processadas
    // (bit 6 = entrada livre, seção da câmera). Reentrar por outra face
    // pode abrir saídas novas, então processa de novo.
    let mut visited_from = vec![0u8; section_count];
    let mut queue: VecDeque<(SectionPos, Option<usize>)> = VecDeque::new();
    queue.push_back((start, None));
    while let Some((pos, entry)) = queue.pop_front() {
        let Some(idx) = index_of(pos) else { continue };
        let entry_bit = match entry {
            None => 1u8 << 6,
            Some(face) => 1u8 << face,
        };
        if visited_from[idx] & entry_bit != 0 {
            continue;
        }
        visited_from[idx] |= entry_bit;
        visible.insert(pos);
        let conn = conn_grid[idx];
        for exit in 0..6 {
            let allowed = match entry {
                // Seção da câmera: sai por onde algum componente de ar
                // toca a face (se a câmera consegue chegar à saída, o
                // componente dela toca essa face — nunca esconde o
                // visível). Seção toda opaca/sem dado: libera tudo.
                None => {
                    conn == 0 || (0..6).any(|face| faces_connected(conn, face, exit))
                }
                Some(face) => faces_connected(conn, face, exit),
            };
            if !allowed {
                continue;
            }
            if let Some(next) = pos.neighbor(exit) {
                let cx = next.chunk.x - min_x;
                let cz = next.chunk.z - min_z;
                if cx >= 0
                    && cz >= 0
                    && (cx as usize) < width
                    && (cz as usize) < depth
                    && active_grid[cz as usize * width + cx as usize]
                {
                    queue.push_back((next, Some(exit ^ 1)));
                }
            }
        }
    }
    visible
}

/// Cache do resultado de `visible_sections` entre frames.
///
/// A BFS só depende de: seção da câmera, conectividade das seções
/// meshadas, conjunto ativo e raio. Recalcular todo frame reconstruía
/// um `HashMap` de conectividade (289 chunks × 16 seções no Ultra),
/// clonava o conjunto ativo e rodava a BFS inteira mesmo com o
/// jogador parado — custo de CPU puro por frame, sem mudar um pixel.
/// Quem chama passa uma `version` que sobe quando qualquer chunk sobe
/// ou sai da GPU (conectividade/conjunto mudaram) e o tamanho do
/// conjunto ativo; se a chave bate, o conjunto anterior é reusado.
#[derive(Default)]
pub struct VisibleCache {
    key: Option<(SectionPos, u64, usize, i32)>,
    // Rc para o chamador segurar o conjunto durante o frame inteiro
    // sem emprestar o cache (o resto do frame usa &mut no App).
    visible: std::rc::Rc<HashSet<SectionPos>>,
    /// Acertos/erros do cache (diagnóstico/bench).
    pub hits: u64,
    pub misses: u64,
}

impl VisibleCache {
    /// Devolve as seções visíveis, recalculando só quando a chave
    /// muda. `compute` só roda no erro de cache (é lá que o chamador
    /// monta o mapa de conectividade e clona o conjunto ativo).
    pub fn get_or_compute(
        &mut self,
        camera: Vec3,
        version: u64,
        active_count: usize,
        radius: i32,
        compute: impl FnOnce() -> HashSet<SectionPos>,
    ) -> std::rc::Rc<HashSet<SectionPos>> {
        let key = (SectionPos::from_world(camera), version, active_count, radius);
        if self.key == Some(key) {
            self.hits += 1;
        } else {
            self.misses += 1;
            self.visible = std::rc::Rc::new(compute());
            self.key = Some(key);
        }
        self.visible.clone()
    }

    /// Esquece o resultado (troca de dimensão/mundo/preset).
    pub fn invalidate(&mut self) {
        self.key = None;
    }
}
