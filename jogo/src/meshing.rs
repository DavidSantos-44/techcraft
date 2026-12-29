//! Meshing greedy: transforma chunk em triângulos descartando faces ocultas
//! e fundindo faces vizinhas iguais em retângulos maiores.
//!
//! É a otimização que mais importa num jogo voxel: um campo de grama plano
//! vira poucos quads em vez de milhares. Sem isto, nem Sodium salva.
//!
//! Iluminação placeholder do visual Bedrock/Dungeons, toda embutida no
//! vértice (custo zero por frame): sombreamento por direção da face +
//! **ambient occlusion por vértice** — canto encostado em bloco opaco fica
//! mais escuro, o que dá profundidade sem sombra de verdade. O padrão de AO
//! faz parte da chave do greedy: faces só fundem se o AO dos 4 cantos for
//! igual, então a fusão não borra a oclusão.
//!
//! Faces translúcidas (alpha < 1: água, vidro) vão para uma lista separada
//! da mesh, para a renderização desenhar opacos primeiro (com escrita de
//! profundidade) e translúcidos depois (com blend, sem escrever profundidade).
//!
//! Cada vértice carrega também o UV da textura procedural (em unidades de
//! bloco, repetindo por bloco graças ao texture array), o tile e os níveis
//! de luz (céu, bloco) da célula em frente à face. A luz entra na chave do
//! greedy: faces só fundem com a mesma luz, então a fusão não borra a
//! fronteira entre claro e escuro. Quem combina luz do céu com a hora do
//! dia é o shader — assim a tocha continua acesa de noite sem remesh.

use crate::block::{
    bed_facing, cable_tier, conduit_tier, conductor_boxes, connector_boxes, connector_connects,
    facing_offset, is_bed, is_bed_head, is_full_cube, piston_info, rail_shape_at, shape_boxes,
    wire_power, BlockId, BlockRegistry, COBBLESTONE_WALL, END_CRYSTAL, NEIGHBOR_DIRS,
    OAK_FENCE, RailShape, WITHER_SKULL, is_rail, powered_rail_state,
};
use crate::chunk::{
    class_table, classify, Chunk, ChunkPos, SectionSummary, CHUNK_SIZE, SECTION_HEIGHT,
    SECTION_VOLUME, SECTIONS_PER_CHUNK, WORLD_HEIGHT,
};
use crate::block::{fluid_height, fluid_info, is_cross_plant, is_leaves, is_water, GRASS};

/// Mesmo fluido (fonte, correndo ou caindo): a parte da face entre
/// eles que os dois compartilham é interna e nunca desenha — IDs
/// diferentes faziam fonte×fluxo desenhar a face escura dentro da
/// água. Água usa cantos compartilhados, sem faixa interna.
/// Para lava permanece só a faixa exposta do desnível.
fn same_fluid(a: BlockId, b: BlockId) -> bool {
    match (fluid_info(a), fluid_info(b)) {
        (Some((ka, _, _)), Some((kb, _, _))) => ka == kb,
        _ => false,
    }
}

/// Topo visual do fluido dentro da célula, como a malha o desenha:
/// correndo/caindo têm a caixa de forma em `fluid_height`; a fonte
/// é cubo cheio no greedy, topo em 1,0.
fn fluid_visual_top(id: BlockId) -> Option<f32> {
    let (_, level, _) = fluid_info(id)?;
    if level == 0 {
        Some(1.0)
    } else {
        fluid_height(id)
    }
}

/// Fecha só a faixa exposta do desnível entre dois voxels do mesmo
/// fluido vizinhos na horizontal: face lateral parcial de
/// `bottom` (topo do vizinho mais baixo) a `top` (topo próprio),
/// na célula de mundo `cell`, sem desenhar a parte submersa/
/// compartilhada. Níveis iguais não chamam isto (topos iguais).
#[allow(clippy::too_many_arguments)]
fn push_fluid_step_face(
    mesh: &mut Mesh,
    registry: &BlockRegistry,
    id: BlockId,
    cell: [i32; 3],
    axis: usize,
    sign: i32,
    bottom: f32,
    top: f32,
    light: [f32; 2],
    tint: [u8; 3],
) {
    // Mesmos cantos/winding das laterais de `push_shape_box`.
    let corners: [[f32; 3]; 4] = match (axis, sign) {
        (0, 1) => [[1.0, bottom, 1.0], [1.0, bottom, 0.0], [1.0, top, 0.0], [1.0, top, 1.0]],
        (0, _) => [[0.0, bottom, 0.0], [0.0, bottom, 1.0], [0.0, top, 1.0], [0.0, top, 0.0]],
        (2, 1) => [[0.0, bottom, 1.0], [1.0, bottom, 1.0], [1.0, top, 1.0], [0.0, top, 1.0]],
        _ => [[1.0, bottom, 0.0], [0.0, bottom, 0.0], [0.0, top, 0.0], [1.0, top, 0.0]],
    };
    let def = registry.get(id);
    let s = shade(axis, sign);
    let (vertices, indices) = if def.alpha < 1.0 {
        (&mut mesh.transparent_vertices, &mut mesh.transparent_indices)
    } else {
        (&mut mesh.vertices, &mut mesh.indices)
    };
    let base = vertices.len() as u32;
    for corner in corners {
        let uv = if axis == 0 {
            [corner[2], 1.0 - corner[1]]
        } else {
            [corner[0], 1.0 - corner[1]]
        };
        vertices.push(Vertex {
            position: [
                cell[0] as f32 + corner[0],
                cell[1] as f32 + corner[1],
                cell[2] as f32 + corner[2],
            ],
            normal: {
                let mut n = [0.0f32; 3];
                n[axis] = sign as f32;
                n
            },
            color: [
                s * tint[0] as f32 / 32.0,
                s * tint[1] as f32 / 32.0,
                s * tint[2] as f32 / 32.0,
                def.alpha,
            ],
            uv,
            tile: def.face_tile(0) as u32,
            light,
        });
    }
    indices.extend([0, 1, 2, 0, 2, 3].iter().map(|i| base + i));
}
use crate::math::IVec3;
use crate::vanilla_model::{BakedQuad, ModelBake};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// RGB = sombreamento direcional + AO (cinza, multiplica a textura);
    /// A = alpha do bloco.
    pub color: [f32; 4],
    /// UV em unidades de bloco (repete a cada bloco no texture array).
    pub uv: [f32; 2],
    /// Tile da textura procedural (camada do texture array).
    pub tile: u32,
    /// Luz da face já na curva de brilho: [céu, bloco], 0–1.
    pub light: [f32; 2],
}

#[derive(Default, Debug, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub transparent_vertices: Vec<Vertex>,
    pub transparent_indices: Vec<u32>,
}

impl Mesh {
    pub fn quad_count(&self) -> usize {
        (self.indices.len() + self.transparent_indices.len()) / 6
    }
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty() && self.transparent_indices.is_empty()
    }
    pub fn append(&mut self, other: Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
        let tbase = self.transparent_vertices.len() as u32;
        self.transparent_vertices.extend(other.transparent_vertices);
        self.transparent_indices
            .extend(other.transparent_indices.iter().map(|i| i + tbase));
    }
}

/// Chunks cuja mesh pode mudar quando o bloco nesta posição é editado:
/// o chunk do bloco e, se ele está na borda, o(s) vizinho(s) do outro lado
/// (a face da borda depende do bloco vizinho, e o AO também).
/// No meio do chunk é 1; na borda, 2; no canto, 4.
pub fn affected_chunks(block: IVec3) -> Vec<ChunkPos> {
    let cp = ChunkPos::from_world(block.x, block.z);
    let (lx, lz) = (block.x.rem_euclid(CHUNK_SIZE), block.z.rem_euclid(CHUNK_SIZE));
    let mut xs = vec![0];
    if lx == 0 {
        xs.push(-1);
    } else if lx == CHUNK_SIZE - 1 {
        xs.push(1);
    }
    let mut zs = vec![0];
    if lz == 0 {
        zs.push(-1);
    } else if lz == CHUNK_SIZE - 1 {
        zs.push(1);
    }
    let mut out = Vec::with_capacity(xs.len() * zs.len());
    for dz in &zs {
        for dx in &xs {
            out.push(cp.offset(*dx, *dz));
        }
    }
    out
}

const DIMS: [i32; 3] = [CHUNK_SIZE, WORLD_HEIGHT, CHUNK_SIZE];

fn shade(axis: usize, sign: i32) -> f32 {
    // Iluminação direcional falsa, estilo clássico: topo claro, fundo escuro.
    match (axis, sign) {
        (1, 1) => 1.0,
        (1, _) => 0.55,
        (0, _) => 0.80,
        _ => 0.68,
    }
}

fn furnace_face_material(tile: u16, lit: bool) -> u16 {
    match (tile, lit) {
        (crate::texture::TILE_FURNACE, true) => crate::texture::TILE_FURNACE_LIT,
        (crate::texture::TILE_SMOKER_FRONT, true) => crate::texture::TILE_SMOKER_LIT,
        _ => tile,
    }
}

/// Brilho por nível de AO (0 = canto fechado, 3 = livre).
const AO_BRIGHTNESS: [f32; 4] = [0.42, 0.62, 0.82, 1.0];

/// Chave da máscara greedy: bloco + AO dos 4 cantos (ordem (u,v):
/// (0,0), (1,0), (1,1), (0,1)) + luz da célula em frente à face.
#[derive(Clone, Copy, PartialEq, Eq)]
struct FaceKey {
    id: BlockId,
    ao: [u8; 4],
    sky: u8,
    block: u8,
    /// Tint de bioma quantizado (32 = neutro). Entra na chave para o
    /// greedy não fundir faces de tons diferentes na fronteira.
    tint: [u8; 3],
    current: u8,
    furnace_lit: bool,
    // Variante de textura por posição NÃO entra na chave: quem escolhe
    // é o fragment shader pela célula do bloco (ver shaders.rs
    // variant_layer). No meshing ela explodia os quads (plataforma 4x4
    // de grama: 40 quads em vez de 6) e comia a folga de FPS.
}

/// Grade grossa de clima (âncoras a cada 4 blocos em coordenadas de
/// mundo múltiplas de 4) interpolada por coluna: chunks vizinhos
/// amostram as mesmas âncoras, então o tom é contínuo na borda — sem
/// costura de cor. Custo: 36 amostras de clima por chunk.
struct TintGrid {
    anchors: [[crate::biome::Climate; 6]; 6],
    ox: i32,
    oz: i32,
}

impl TintGrid {
    fn new(seed: u64, pos: ChunkPos) -> Self {
        let (ox, oz) = pos.origin();
        let mut anchors = [[crate::biome::Climate {
            temperature: 0.5,
            humidity: 0.5,
            continentalness: 0.5,
            erosion: 0.5,
            weirdness: 0.5,
        }; 6]; 6];
        for (iz, row) in anchors.iter_mut().enumerate() {
            for (ix, cell) in row.iter_mut().enumerate() {
                *cell = crate::biome::climate_at(
                    seed,
                    ox - 4 + ix as i32 * 4,
                    oz - 4 + iz as i32 * 4,
                );
            }
        }
        Self { anchors, ox, oz }
    }

    fn climate(&self, wx: i32, wz: i32) -> crate::biome::Climate {
        let fx = (wx - (self.ox - 4)) as f32 / 4.0;
        let fz = (wz - (self.oz - 4)) as f32 / 4.0;
        let (ix, iz) = ((fx.floor() as usize).min(4), (fz.floor() as usize).min(4));
        let (tx, tz) = (fx - ix as f32, fz - iz as f32);
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let mix = |pick: fn(&crate::biome::Climate) -> f32| {
            let a = lerp(pick(&self.anchors[iz][ix]), pick(&self.anchors[iz][ix + 1]), tx);
            let b = lerp(
                pick(&self.anchors[iz + 1][ix]),
                pick(&self.anchors[iz + 1][ix + 1]),
                tx,
            );
            lerp(a, b, tz)
        };
        crate::biome::Climate {
            temperature: mix(|c| c.temperature),
            humidity: mix(|c| c.humidity),
            continentalness: mix(|c| c.continentalness),
            erosion: mix(|c| c.erosion),
            weirdness: mix(|c| c.weirdness),
        }
    }

    /// Tint quantizado da face: grama (topo cheio, lateral parcial
    /// para não tingir a terra), folhas e plantas pela vegetação;
    /// água pelo tint de água. Resto neutro.
    fn tint(&self, id: BlockId, axis: usize, sign: i32, wx: i32, y: i32, wz: i32) -> [u8; 3] {
        let raw = if id == GRASS {
            let veg = crate::biome::vegetation_tint(self.climate(wx, wz));
            if axis == 1 && sign > 0 {
                veg
            } else if axis == 1 {
                [1.0; 3]
            } else {
                // Lateral: mistura 35% do tint (a faixa de grama tinge,
                // a terra embaixo quase não).
                [
                    1.0 + (veg[0] - 1.0) * 0.35,
                    1.0 + (veg[1] - 1.0) * 0.35,
                    1.0 + (veg[2] - 1.0) * 0.35,
                ]
            }
        } else if is_leaves(id) || is_cross_plant(id) || is_native_vine(id) {
            crate::biome::vegetation_tint(self.climate(wx, wz))
        } else if is_water(id) {
            crate::biome::water_tint(self.climate(wx, wz), y)
        } else {
            return [32, 32, 32];
        };
        [
            (raw[0] * 32.0).round().clamp(0.0, 255.0) as u8,
            (raw[1] * 32.0).round().clamp(0.0, 255.0) as u8,
            (raw[2] * 32.0).round().clamp(0.0, 255.0) as u8,
        ]
    }
}

/// Tint de bioma construído no máximo uma vez por chunk e
/// compartilhado entre as seções: antes cada seção montava o seu
/// (16 × 36 amostras de clima por chunk). Preguiçoso de propósito:
/// chunk de seções todas puláveis (vazio/selado) não paga nada.
struct TintCache {
    seed: Option<u64>,
    pos: ChunkPos,
    grid: std::cell::OnceCell<TintGrid>,
    ramps: std::cell::RefCell<[[u16; CHUNK_SIZE as usize]; CHUNK_SIZE as usize]>,
    #[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset_faces:bool,
    #[cfg(test)] qa_bitset_count:bool,
    #[cfg(test)] qa_bitset_dense:std::cell::Cell<usize>,
    #[cfg(test)] qa_bitset_build:std::cell::Cell<usize>,
    #[cfg(test)] qa_bitset_scans:std::cell::Cell<usize>,
    #[cfg(test)] qa_bitset_candidates:std::cell::Cell<usize>,
}

impl TintCache {
    fn new(seed: Option<u64>, pos: ChunkPos) -> Self {
        Self { seed, pos, grid: std::cell::OnceCell::new(), ramps: Default::default(),
            #[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset_faces:false,#[cfg(test)] qa_bitset_count:false,
            #[cfg(test)] qa_bitset_dense:std::cell::Cell::new(0),#[cfg(test)] qa_bitset_build:std::cell::Cell::new(0),#[cfg(test)] qa_bitset_scans:std::cell::Cell::new(0),#[cfg(test)] qa_bitset_candidates:std::cell::Cell::new(0) }
    }
    /// Cache visual do último Y por coluna. O zero é sentinela.
    fn ramp<F: Fn([i32; 3]) -> BlockId>(&self, get: &F, c: [i32; 3]) -> bool {
        let [x, y, z] = c;
        if is_water(get([x, y + 1, z])) {
            return false;
        }
        let key = ((y + 1) as u16) << 1;
        let mut ramps = self.ramps.borrow_mut();
        let slot = &mut ramps[z as usize][x as usize];
        if *slot & !1 != key {
            *slot = key | u16::from(water_sloping_top(get, c));
        }
        *slot & 1 != 0
    }

    fn get(&self) -> Option<&TintGrid> {
        self.seed
            .map(|seed| self.grid.get_or_init(|| TintGrid::new(seed, self.pos)))
    }
}

/// Curva de brilho por nível de luz (0–15 → 0–1), mesma de `light.rs`.
fn light_curve(level: u8) -> f32 {
    let t = level as f32 / crate::light::MAX_LIGHT as f32;
    0.06 + 0.94 * t.powf(1.6)
}

/// Gera a mesh de um chunk. `neighbor` responde blocos fora do chunk
/// (coordenada de mundo), para a face da borda saber se está oculta e
/// para o AO enxergar o bloco do outro lado da borda; `neighbor_light`
/// faz o mesmo para a luz (céu, bloco) fora do chunk.
pub fn mesh_chunk<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8)>(
    chunk: &Chunk,
    registry: &BlockRegistry,
    neighbor: F,
    neighbor_light: G,
) -> Mesh {
    let (ox, oz) = chunk.pos.origin();
    let get = |c: [i32; 3]| -> BlockId {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.get(c[0], c[1], c[2])
        } else {
            neighbor(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    let light = |c: [i32; 3]| -> (u8, u8) {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.light(c[0], c[1], c[2])
        } else {
            neighbor_light(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    mesh_impl(chunk.pos, registry, &get, &light, 0, WORLD_HEIGHT, &TintCache::new(None, chunk.pos), global_models(), Some(chunk.section_summaries()), chunk.river_columns(), &[], None, &[], &[], #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] None)
}

/// Como `mesh_chunk`, com tint de bioma da seed (dimensão principal).
pub fn mesh_chunk_tinted<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8)>(
    chunk: &Chunk,
    registry: &BlockRegistry,
    neighbor: F,
    neighbor_light: G,
    seed: u64,
) -> Mesh {
    let (ox, oz) = chunk.pos.origin();
    let get = |c: [i32; 3]| -> BlockId {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.get(c[0], c[1], c[2])
        } else {
            neighbor(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    let light = |c: [i32; 3]| -> (u8, u8) {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.light(c[0], c[1], c[2])
        } else {
            neighbor_light(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    mesh_impl(chunk.pos, registry, &get, &light, 0, WORLD_HEIGHT, &TintCache::new(Some(seed), chunk.pos), global_models(), Some(chunk.section_summaries()), chunk.river_columns(), &[], None, &[], &[], #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] None)
}

/// Mesh dividida nas 16 seções de 16 de altura do chunk, para o
/// occlusion culling e para buffers de GPU por seção. A soma dos quads
/// pode ser um pouco maior que a mesh inteira (face que cruzaria a
/// fronteira da seção não funde através dela) — é o preço de poder
/// não desenhar a seção subterrânea selada.
pub fn mesh_chunk_sections<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8)>(
    chunk: &Chunk,
    registry: &BlockRegistry,
    neighbor: F,
    neighbor_light: G,
) -> Vec<Mesh> {
    let (ox, oz) = chunk.pos.origin();
    let get = |c: [i32; 3]| -> BlockId {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.get(c[0], c[1], c[2])
        } else {
            neighbor(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    let light = |c: [i32; 3]| -> (u8, u8) {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.light(c[0], c[1], c[2])
        } else {
            neighbor_light(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    let tint = TintCache::new(None, chunk.pos);
    (0..SECTIONS_PER_CHUNK)
        .map(|section| {
            let y0 = section as i32 * SECTION_HEIGHT;
            mesh_impl(chunk.pos, registry, &get, &light, y0, y0 + SECTION_HEIGHT, &tint, global_models(), Some(chunk.section_summaries()), chunk.river_columns(), &[], None, &[], &[], #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] None)
        })
        .collect()
}

/// Máscara de residência 3×3 ao redor de `pos` para a captura do
/// snapshot: bit `(dz+1)*3 + (dx+1)` por chunk vizinho, centro
/// sempre ligado (o chunk capturado existe). São só 8 consultas —
/// uma por vizinho — em vez de uma por célula de borda (17.408 por
/// snapshot, medido na revisão do PR #20: P50 da captura
/// 0,64 → 1,08 ms com a consulta por célula; com a máscara volta a
/// ~0,74 ms e a malha sai idêntica).
pub fn resident_mask<F: Fn(ChunkPos) -> bool>(pos: ChunkPos, resident: F) -> u16 {
    let mut mask = 1u16 << 4;
    for dz in -1..=1 {
        for dx in -1..=1 {
            if (dx, dz) != (0, 0) && resident(pos.offset(dx, dz)) {
                mask |= 1 << ((dz + 1) * 3 + (dx + 1));
            }
        }
    }
    mask
}

/// A posição de mundo `p` está num chunk residente segundo a
/// máscara de `resident_mask` ao redor de `pos`? Mesmo resultado de
/// `World::is_resident` para a borda do snapshot (y fora do mundo
/// ou além dos 3×3 conta como ausente), lendo só o bit do quadrante
/// X/Z — sem consultar o mapa de chunks por célula.
pub fn mask_is_resident(mask: u16, pos: ChunkPos, p: IVec3) -> bool {
    if !(0..WORLD_HEIGHT).contains(&p.y) {
        return false;
    }
    let (ox, oz) = pos.origin();
    let dx = (p.x - ox).div_euclid(CHUNK_SIZE);
    let dz = (p.z - oz).div_euclid(CHUNK_SIZE);
    if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dz) {
        return false;
    }
    mask & (1 << ((dz + 1) * 3 + (dx + 1))) != 0
}

/// Snapshot de um chunk com borda de 1 bloco ao redor (18×256×18 de
/// blocos e luz, ~324 KB): tudo que o meshing precisa ler, copiado na
/// thread principal para a thread de trabalho gerar a mesh sem tocar
/// no mundo. O interior copia por linha (`copy_from_slice`, memcpy);
/// só a borda de 1 bloco consulta os vizinhos célula a célula. Os
/// resumos por seção vão junto para a thread pular seção vazia/opaca
/// sem varrer o snapshot. O resultado é idêntico ao meshing síncrono
/// do mesmo estado — há teste disso. Edição durante o trabalho
/// invalida o pedido por número de sequência (ver `jobs::MeshPool`
/// e a fila no render).
#[derive(PartialEq)]
pub struct ChunkSnapshot {
    pub pos: ChunkPos,
    /// Seed para o tint de bioma (None = sem tint, outras dimensões).
    tint_seed: Option<u64>,
    blocks: Vec<BlockId>,
    sky_light: Vec<u8>,
    block_light: Vec<u8>,
    summaries: [SectionSummary; SECTIONS_PER_CHUNK],
    river_columns: Option<Box<crate::chunk::RiverColumns>>,
    lit_furnaces: Vec<[i32; 3]>,
    open_barrel: Option<[i32;3]>,
    /// Cor tingida das velas do chunk (local, ordenado p/ busca).
    candle_colors: Vec<([i32; 3], u8)>,
    /// Estado do cobre do chunk (cera/oxidação da porta/alçapão;
    /// local, ordenado p/ busca), no padrão das velas.
    cobre_estados: Vec<([i32; 3], u8)>,
    #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))]
    composter_levels:Option<Vec<([i32;3],u8)>>,
}

const PAD: i32 = CHUNK_SIZE + 2;

impl ChunkSnapshot {
    fn index(x: i32, y: i32, z: i32) -> usize {
        // x/z locais -1..=16 viram 0..18 com o deslocamento da borda.
        (((y * PAD) + (z + 1)) * PAD + (x + 1)) as usize
    }

    /// Copia o chunk e a borda dos vizinhos. `neighbor`/`neighbor_light`
    /// respondem por coordenada de mundo, como em `mesh_chunk`.
    pub fn capture<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8)>(
        chunk: &Chunk,
        neighbor: F,
        neighbor_light: G,
    ) -> Self {
        Self::capture_tinted(chunk, neighbor, neighbor_light, None)
    }

    /// Como `capture`, com seed de tint de bioma (dimensão principal):
    /// a thread de meshing tinge igual ao meshing síncrono tingido.
    pub fn capture_tinted<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8)>(
        chunk: &Chunk,
        neighbor: F,
        neighbor_light: G,
        tint_seed: Option<u64>,
    ) -> Self {
        Self::capture_inner(chunk, neighbor, neighbor_light, tint_seed, |_| true)
    }

    /// Como `capture`, mas `resident` diz se o chunk da posição está
    /// carregado. Borda de vizinho ausente NÃO é ar para o fluido:
    /// espelha a célula interior adjacente só quando ela é fluido,
    /// então nenhuma face lateral de água/lava nasce contra o vazio
    /// (parede de malha na fronteira de carregamento). Bloco não
    /// fluido (pedra opaca inclusive) enxerga ar, como no snapshot
    /// normal: a face da borda é legítima e fica. Quando o vizinho
    /// carrega, o chunk é remeshado e a face real aparece.
    pub fn capture_resident<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8), R: Fn(IVec3) -> bool>(
        chunk: &Chunk,
        neighbor: F,
        neighbor_light: G,
        resident: R,
    ) -> Self {
        Self::capture_inner(chunk, neighbor, neighbor_light, None, resident)
    }

    pub fn capture_tinted_resident<
        F: Fn(IVec3) -> BlockId,
        G: Fn(IVec3) -> (u8, u8),
        R: Fn(IVec3) -> bool,
    >(
        chunk: &Chunk,
        neighbor: F,
        neighbor_light: G,
        tint_seed: Option<u64>,
        resident: R,
    ) -> Self {
        Self::capture_inner(chunk, neighbor, neighbor_light, tint_seed, resident)
    }

    fn capture_inner<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8), R: Fn(IVec3) -> bool>(
        chunk: &Chunk,
        neighbor: F,
        neighbor_light: G,
        tint_seed: Option<u64>,
        resident: R,
    ) -> Self {
        let (ox, oz) = chunk.pos.origin();
        Self::capture_sampled(chunk, tint_seed, |x, y, z| {
            let p = IVec3::new(ox + x, y, oz + z);
            if !resident(p) { return None; }
            let id = neighbor(p);
            let (sky, block) = neighbor_light(p);
            Some((id, sky, block))
        }, |x, y, z| neighbor_light(IVec3::new(ox + x, y, oz + z)))
    }

    /// Caminho do renderer: resolve oito vizinhos uma vez, depois lê
    /// bloco e ambos os canais no mesmo índice durante a cópia do halo.
    pub fn capture_world(chunk: &Chunk, world: &crate::world::World, tint_seed: Option<u64>) -> Self {
        let neighbors: [Option<&Chunk>; 9] = std::array::from_fn(|i| {
            if i == 4 { return None; }
            world.chunk(chunk.pos.offset(i as i32 % 3 - 1, i as i32 / 3 - 1))
        });
        let empty_sky = world.dimension.ambient_sky_light().unwrap_or(15);
        let mut snapshot = Self::capture_sampled(chunk, tint_seed, |x, y, z| {
            let ix = if x < 0 { 0 } else if x >= CHUNK_SIZE { 2 } else { 1 };
            let iz = if z < 0 { 0 } else if z >= CHUNK_SIZE { 2 } else { 1 };
            let neighbor = neighbors[ix + 3 * iz]?;
            let i = Chunk::cell_index(x.rem_euclid(CHUNK_SIZE), y, z.rem_euclid(CHUNK_SIZE));
            Some((neighbor.blocks()[i], neighbor.sky_light()[i], neighbor.block_light()[i]))
        }, |_, _, _| (empty_sky, 0));
        snapshot.copy_lit_furnaces_from(world);
        snapshot
    }

    pub(crate) fn copy_lit_furnaces_from(&mut self, world: &crate::world::World) {
        self.open_barrel=world.open_barrel_cell(self.pos);
        self.lit_furnaces.clear();
        self.lit_furnaces.extend_from_slice(world.lit_furnace_cells(self.pos));
        self.cobre_estados = crate::cobre::estados_do_chunk(world, self.pos);
        #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))]
        {
            #[cfg(feature="qa-composter-common-mesh")]
            {self.composter_levels=Some(world.common_composters.mesh_cells(self.pos));}
            #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime"))]
            if let Some(r)=world.qa_composter.as_ref(){self.composter_levels=Some(r.mesh_cells(world,self.pos));}
        }
        self.candle_colors.clear();
        if !world.candle_colors().is_empty() {
            let (ox, oz) = self.pos.origin();
            for (at, color) in world.candle_colors() {
                let local = [at.x - ox, at.y, at.z - oz];
                if (0..CHUNK_SIZE).contains(&local[0]) && (0..CHUNK_SIZE).contains(&local[2]) {
                    self.candle_colors.push((local, *color));
                }
            }
            self.candle_colors.sort_unstable();
        }
    }

    fn capture_sampled<
        S: Fn(i32, i32, i32) -> Option<(BlockId, u8, u8)>,
        M: Fn(i32, i32, i32) -> (u8, u8),
    >(
        chunk: &Chunk,
        tint_seed: Option<u64>,
        sample: S,
        missing_light: M,
    ) -> Self {
        let volume = (PAD * WORLD_HEIGHT * PAD) as usize;
        let mut snap = Self {
            pos: chunk.pos,
            tint_seed,
            blocks: vec![crate::block::AIR; volume],
            sky_light: vec![0; volume],
            block_light: vec![0; volume],
            summaries: *chunk.section_summaries(),
            river_columns: chunk.river_columns().map(|c|Box::new(*c)),
            lit_furnaces: Vec::new(),
            open_barrel: None,
            candle_colors: Vec::new(),
            cobre_estados: Vec::new(),
            #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))]
            composter_levels:None,
        };
        // Interior: cada linha (y, z) do chunk é contígua nos dois
        // layouts, então copia com memcpy em vez de célula a célula.
        let (src_blocks, src_sky, src_block) =
            (chunk.blocks(), chunk.sky_light(), chunk.block_light());
        for y in 0..WORLD_HEIGHT {
            for z in 0..CHUNK_SIZE {
                let src = Chunk::cell_index(0, y, z);
                let dst = Self::index(0, y, z);
                let row = CHUNK_SIZE as usize;
                snap.blocks[dst..dst + row].copy_from_slice(&src_blocks[src..src + row]);
                snap.sky_light[dst..dst + row].copy_from_slice(&src_sky[src..src + row]);
                snap.block_light[dst..dst + row]
                    .copy_from_slice(&src_block[src..src + row]);
            }
        }
        // Borda de 1 bloco: laterais x=-1/16 em toda linha z, e as
        // linhas z=-1/16 inteiras (cantos incluídos uma vez só).
        let border_cell = |snap: &mut Self, x: i32, y: i32, z: i32| {
            let i = Self::index(x, y, z);
            if let Some((id, sky, block)) = sample(x, y, z) {
                snap.blocks[i] = id;
                snap.sky_light[i] = sky;
                snap.block_light[i] = block;
            } else {
                // Vizinho ausente: espelha a célula interior adjacente
                // (bloco e luz) SÓ se ela é fluido — suprime a face
                // lateral do fluido contra o vazio (parede de malha),
                // sem apagar face legítima de bloco opaco/não fluido,
                // que enxerga ar igual ao snapshot normal.
                let j = Self::index(
                    x.clamp(0, CHUNK_SIZE - 1),
                    y,
                    z.clamp(0, CHUNK_SIZE - 1),
                );
                if fluid_info(snap.blocks[j]).is_some() {
                    snap.blocks[i] = snap.blocks[j];
                    snap.sky_light[i] = snap.sky_light[j];
                    snap.block_light[i] = snap.block_light[j];
                } else {
                    snap.blocks[i] = crate::block::AIR;
                    let (sky, block) = missing_light(x, y, z);
                    snap.sky_light[i] = sky;
                    snap.block_light[i] = block;
                }
            }
        };
        for y in 0..WORLD_HEIGHT {
            for z in 0..CHUNK_SIZE {
                border_cell(&mut snap, -1, y, z);
                border_cell(&mut snap, CHUNK_SIZE, y, z);
            }
            for x in -1..=CHUNK_SIZE {
                border_cell(&mut snap, x, y, -1);
                border_cell(&mut snap, x, y, CHUNK_SIZE);
            }
        }
        snap
    }

    /// Resumos por seção do chunk no momento da captura (para o
    /// skip de seção vazia/opaca e para a conectividade).
    pub fn section_summaries(&self) -> &[SectionSummary; SECTIONS_PER_CHUNK] {
        &self.summaries
    }

    /// Bloco em coordenada local (aceita a borda -1..=16 em x/z).
    pub fn block_local(&self, x: i32, y: i32, z: i32) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&y) || !(-1..=CHUNK_SIZE).contains(&x) || !(-1..=CHUNK_SIZE).contains(&z) {
            return crate::block::AIR;
        }
        self.blocks[Self::index(x, y, z)]
    }

    fn get(&self, c: [i32; 3]) -> BlockId {
        self.block_local(c[0], c[1], c[2])
    }

    fn light(&self, c: [i32; 3]) -> (u8, u8) {
        if c[1] >= WORLD_HEIGHT {
            return (15, 0);
        }
        if c[1] < 0 || !(-1..=CHUNK_SIZE).contains(&c[0]) || !(-1..=CHUNK_SIZE).contains(&c[2]) {
            return (0, 0);
        }
        let i = Self::index(c[0], c[1], c[2]);
        (self.sky_light[i], self.block_light[i])
    }
}

/// Mesh inteira a partir do snapshot (idêntica à síncrona).
pub fn mesh_snapshot(snapshot: &ChunkSnapshot, registry: &BlockRegistry) -> Mesh {
    mesh_impl(
        snapshot.pos,
        registry,
        &|c| snapshot.get(c),
        &|c| snapshot.light(c),
        0,
        WORLD_HEIGHT,
        &TintCache::new(snapshot.tint_seed, snapshot.pos),
        global_models(),
        Some(&snapshot.summaries), snapshot.river_columns.as_deref(), &snapshot.lit_furnaces, snapshot.open_barrel, &snapshot.candle_colors, &snapshot.cobre_estados, #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] snapshot.composter_levels.as_deref(),
    )
}

/// Mesh por seção a partir do snapshot (o que a thread de trabalho faz).
pub fn mesh_snapshot_sections(snapshot: &ChunkSnapshot, registry: &BlockRegistry) -> Vec<Mesh> {
    let tint = TintCache::new(snapshot.tint_seed, snapshot.pos);
    (0..SECTIONS_PER_CHUNK)
        .map(|section| {
            let y0 = section as i32 * SECTION_HEIGHT;
            mesh_impl(
                snapshot.pos,
                registry,
                &|c| snapshot.get(c),
                &|c| snapshot.light(c),
                y0,
                y0 + SECTION_HEIGHT,
                &tint,
                global_models(),
                Some(&snapshot.summaries), snapshot.river_columns.as_deref(), &snapshot.lit_furnaces, snapshot.open_barrel, &snapshot.candle_colors, &snapshot.cobre_estados, #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] snapshot.composter_levels.as_deref(),
            )
        })
        .collect()
}

#[cfg(any(test,feature="qa-mesh-ordered-bitset"))]
struct QaDenseFaceMasks{
    // axis / relative slice +1 (-1..16) / j row / bit i
    opaque:[[[u16;16];18];3],
    occupied:[[[u16;16];18];3],
}
#[cfg(any(test,feature="qa-mesh-ordered-bitset"))]
impl QaDenseFaceMasks{
    fn build<F:Fn([i32;3])->BlockId>(get:&F,y_min:i32)->(Self,usize){
        let mut out=Self{opaque:[[[0;16];18];3],occupied:[[[0;16];18];3]};
        let table=class_table();let mut reads=0;
        // Interior + exactly six face slabs. Diagonal edge/corner
        // halo remains read by original AO but isn't a direct neighbor.
        for yy in -1i32..=16{for z in -1i32..=16{for x in -1i32..=16{
            let rel=[x,yy,z];
            let outside=usize::from(!(0..16).contains(&x))+usize::from(!(0..16).contains(&yy))+usize::from(!(0..16).contains(&z));
            if outside>1{continue;}
            let id=get([x,y_min+yy,z]);reads+=1;let opaque=classify(table,id).opaque;let occupied=!id.is_air();
            for axis in 0..3{
                let u=(axis+1)%3;let v=(axis+2)%3;
                if !(0..16).contains(&rel[u])||!(0..16).contains(&rel[v]){continue;}
                let slice=(rel[axis]+1)as usize;let row=rel[v]as usize;let bit=1u16<<(rel[u]as usize);
                if opaque{out.opaque[axis][slice][row]|=bit;}
                if occupied{out.occupied[axis][slice][row]|=bit;}
            }
        }}}
        assert_eq!(reads,4096+6*256);(out,reads)
    }
    #[inline]
    fn candidates(&self,axis:usize,relative_slice:i32,sign:i32,j:usize)->u16{
        let current=(relative_slice+1)as usize;let neighbor=(relative_slice+sign+1)as usize;
        self.occupied[axis][current][j]&!self.opaque[axis][neighbor][j]
    }
}
#[cfg(test)]
pub(crate) fn qa_validate_dense_face_masks(snapshot:&ChunkSnapshot,y_min:i32)->usize{
    let get=|c|snapshot.get(c);let (masks,_)=QaDenseFaceMasks::build(&get,y_min);let table=class_table();let mut checked=0;
    for axis in 0..3{let u=(axis+1)%3;let v=(axis+2)%3;
        for sign in [-1,1]{for slice in 0..16{for j in 0..16{for i in 0..16{
            let mut c=[0;3];c[axis]=slice;c[u]=i;c[v]=j;c[1]+=y_min;let mut n=c;n[axis]+=sign;
            let expected=!get(c).is_air()&&!classify(table,get(n)).opaque;
            let actual=(masks.candidates(axis,slice,sign,j as usize)&(1u16<<i))!=0;
            assert_eq!(actual,expected,"face mask mismatch {:?} axis {axis} sign {sign}",c);checked+=1;
        }}}}
    }checked
}
#[cfg(test)]
pub(crate) fn qa_mesh_snapshot_sections_bitset(snapshot:&ChunkSnapshot,registry:&BlockRegistry,bitset:bool,count:bool)->(Vec<Mesh>,(usize,usize,usize,usize)){
    let mut tint=TintCache::new(snapshot.tint_seed,snapshot.pos);tint.qa_bitset_faces=bitset;tint.qa_bitset_count=count;
    let meshes=(0..SECTIONS_PER_CHUNK).map(|section|{
        let y0=section as i32*SECTION_HEIGHT;
        mesh_impl(snapshot.pos,registry,&|c|snapshot.get(c),&|c|snapshot.light(c),y0,y0+SECTION_HEIGHT,&tint,
            global_models(),Some(&snapshot.summaries),snapshot.river_columns.as_deref(),&snapshot.lit_furnaces,snapshot.open_barrel,&snapshot.candle_colors,&snapshot.cobre_estados, #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] snapshot.composter_levels.as_deref())
    }).collect();
    (meshes,(tint.qa_bitset_dense.get(),tint.qa_bitset_build.get(),tint.qa_bitset_scans.get(),tint.qa_bitset_candidates.get()))
}
#[cfg(feature="qa-mesh-ordered-bitset")]
pub(crate) fn mesh_snapshot_sections_bitset_runtime(snapshot:&ChunkSnapshot,registry:&BlockRegistry)->Vec<Mesh>{
    let mut tint=TintCache::new(snapshot.tint_seed,snapshot.pos);tint.qa_bitset_faces=true;
    (0..SECTIONS_PER_CHUNK).map(|section|{
        let y0=section as i32*SECTION_HEIGHT;
        mesh_impl(snapshot.pos,registry,&|c|snapshot.get(c),&|c|snapshot.light(c),y0,y0+SECTION_HEIGHT,&tint,
            global_models(),Some(&snapshot.summaries),snapshot.river_columns.as_deref(),&snapshot.lit_furnaces,snapshot.open_barrel,&snapshot.candle_colors,&snapshot.cobre_estados, #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] snapshot.composter_levels.as_deref())
    }).collect()
}
/// Modelos bakeados globais (arquivo do David ao lado do exe), se
/// houver e converteram algo. Consulta barata (OnceLock já resolvido
/// na abertura); sem arquivo, `None` e o meshing é o de sempre.
pub(crate) fn global_models() -> Option<&'static ModelBake> {
    crate::vanilla_data::global()
        .map(|data| &data.models)
        .filter(|models| !models.is_empty())
}

/// A malha real de um bloco isolado no inventário; não cria chunk, nem
/// consulta o mundo global. Usa estado e UV do mesmo ID que `places`.
pub(crate) fn mesh_inventory_block(id: BlockId, registry: &BlockRegistry) -> Mesh {
    const POS: [i32; 3] = [0, 1, 0];
    let pos = ChunkPos::new(0, 0);
    let get = |p| if p == POS { id } else { BlockId::AIR };
    let mut mesh = mesh_impl(pos, registry, &get, &|_| (15,0), 1, 2,
        &TintCache::new(None, pos), None, None, None, &[], None, &[], &[], #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] None);
    for v in mesh.vertices.iter_mut().chain(mesh.transparent_vertices.iter_mut()) {
        v.position[1] -= POS[1] as f32;
    }
    mesh
}

/// Como `mesh_chunk`, com modelos explícitos (prévia/bench/teste
/// com e sem pacote, sem depender da descoberta global).
pub fn mesh_chunk_with_models<F: Fn(IVec3) -> BlockId, G: Fn(IVec3) -> (u8, u8)>(
    chunk: &Chunk,
    registry: &BlockRegistry,
    neighbor: F,
    neighbor_light: G,
    models: Option<&ModelBake>,
) -> Mesh {
    let (ox, oz) = chunk.pos.origin();
    let get = |c: [i32; 3]| -> BlockId {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.get(c[0], c[1], c[2])
        } else {
            neighbor(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    let light = |c: [i32; 3]| -> (u8, u8) {
        if Chunk::in_bounds(c[0], c[1], c[2]) {
            chunk.light(c[0], c[1], c[2])
        } else {
            neighbor_light(IVec3::new(ox + c[0], c[1], oz + c[2]))
        }
    };
    mesh_impl(chunk.pos, registry, &get, &light, 0, WORLD_HEIGHT, &TintCache::new(None, chunk.pos), models, Some(chunk.section_summaries()), chunk.river_columns(), &[], None, &[], &[], #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] None)
}

/// Como `mesh_snapshot_sections`, com modelos explícitos (bench
/// antes/depois na mesma cena, sem depender da descoberta global).
pub fn mesh_snapshot_sections_with_models(
    snapshot: &ChunkSnapshot,
    registry: &BlockRegistry,
    models: Option<&ModelBake>,
) -> Vec<Mesh> {
    let tint = TintCache::new(snapshot.tint_seed, snapshot.pos);
    (0..SECTIONS_PER_CHUNK)
        .map(|section| {
            let y0 = section as i32 * SECTION_HEIGHT;
            mesh_impl(
                snapshot.pos,
                registry,
                &|c| snapshot.get(c),
                &|c| snapshot.light(c),
                y0,
                y0 + SECTION_HEIGHT,
                &tint,
                models,
                Some(&snapshot.summaries), snapshot.river_columns.as_deref(), &snapshot.lit_furnaces, snapshot.open_barrel, &snapshot.candle_colors, &snapshot.cobre_estados, #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] snapshot.composter_levels.as_deref(),
            )
        })
        .collect()
}

/// Seção cercada de opaco por todos os lados? Só as cascas de 1
/// bloco ao redor importam (1.536 consultas contra ~28 mil da
/// varredura completa da seção). Usa o mesmo `get` do meshing,
/// então borda de chunk/mundo se comporta igual ao caminho normal:
/// face visível nunca é escondida pelo skip.
fn shell_all_opaque<F: Fn([i32; 3]) -> BlockId>(get: &F, y_min: i32, y_max: i32) -> bool {
    let table = class_table();
    let opaque = |c: [i32; 3]| classify(table, get(c)).opaque;
    for y in y_min..y_max {
        for t in 0..CHUNK_SIZE {
            if !opaque([-1, y, t])
                || !opaque([CHUNK_SIZE, y, t])
                || !opaque([t, y, -1])
                || !opaque([t, y, CHUNK_SIZE])
            {
                return false;
            }
        }
    }
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            if !opaque([x, y_min - 1, z]) || !opaque([x, y_max, z]) {
                return false;
            }
        }
    }
    true
}

/// A seção pode ser pulada inteira? Vazia sempre (sem bloco, sem
/// face — a borda não gera face nesta seção). Toda de cubo opaco
/// cheio, sem bloco com modelo bakeado e cercada de opaco: toda
/// face estaria oculta e não há forma especial para desenhar.
/// (Bloco opaco que não é cubo cheio — laje, terra arada — tem
/// face interna desenhada mesmo cercado, por isso o resumo conta
/// `opaque_full_cube` separado de `opaque`.)
fn section_skippable<F: Fn([i32; 3]) -> BlockId>(
    summary: &SectionSummary,
    models: Option<&ModelBake>,
    get: &F,
    y_min: i32,
    y_max: i32,
) -> bool {
    if summary.is_empty() {
        return true;
    }
    summary.opaque_full_cube as usize == SECTION_VOLUME
        && !models
            .map(|m| summary.any_id(|id| m.has_model(id)))
            .unwrap_or(false)
        && shell_all_opaque(get, y_min, y_max)
}

#[allow(clippy::too_many_arguments)]
fn mesh_impl<F: Fn([i32; 3]) -> BlockId, G: Fn([i32; 3]) -> (u8, u8)>(
    pos: ChunkPos,
    registry: &BlockRegistry,
    get: &F,
    light_at: &G,
    y_min: i32,
    y_max: i32,
    tint: &TintCache,
    models: Option<&ModelBake>,
    summaries: Option<&[SectionSummary; SECTIONS_PER_CHUNK]>,
    river_columns: Option<&crate::chunk::RiverColumns>,
    lit_furnaces: &[[i32; 3]],
    open_barrel: Option<[i32;3]>,
    candle_colors: &[([i32; 3], u8)],
    cobre_estados: &[([i32; 3], u8)],
    #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] composter_levels:Option<&[([i32;3],u8)]>,
) -> Mesh {
    // Skip de seção inteira (o caminho quente é por seção): céu
    // vazio e subsolo selado retornam antes até do tint de bioma.
    let single_section = y_max - y_min == SECTION_HEIGHT
        && y_min % SECTION_HEIGHT == 0
        && (0..WORLD_HEIGHT).contains(&y_min);
    if single_section {
        if let Some(summary) = summaries.map(|all| &all[(y_min / SECTION_HEIGHT) as usize]) {
            if section_skippable(summary, models, get, y_min, y_max) {
                return Mesh::default();
            }
        }
    }
    #[cfg(any(test,feature="qa-mesh-ordered-bitset"))]
    let qa_masks=if tint.qa_bitset_faces&&single_section&&summaries.is_some_and(|s|s[(y_min/SECTION_HEIGHT)as usize].non_air>2048){
        let (m,_reads)=QaDenseFaceMasks::build(get,y_min);
        #[cfg(test)]
        if tint.qa_bitset_count{tint.qa_bitset_dense.set(tint.qa_bitset_dense.get()+1);tint.qa_bitset_build.set(tint.qa_bitset_build.get()+_reads);}
        Some(m)
    }else{None};
    let (ox, oz) = pos.origin();
    let tint_grid = tint.get();
    let table = class_table();
    let occludes = |c: [i32; 3]| classify(table, get(c)).opaque;
    // Tint da cor tingida da vela na celula (neutro e [32;3]).
    let candle_tint = |c: [i32; 3]| -> Option<[u8; 3]> {
        if candle_colors.is_empty() { return None; }
        let i = candle_colors.binary_search_by(|(at, _)| at.cmp(&c)).ok()?;
        let color = crate::dye_palette::DyeColor::ALL.get(candle_colors[i].1 as usize)?;
        Some(color.rgb().map(|v| (v * 32.0).round() as u8))
    };

    let mut mesh = Mesh::default();
    // Máscara greedy reusada entre fatias/eixos: o greedy consome
    // (limpa) toda célula marcada, então ela volta vazia a cada
    // fatia. Antes era um Vec novo por fatia. Índice compacto
    // (relativo ao início dos intervalos): por seção são só 256
    // entradas, não 4.096 com buracos.
    let mut mask: Vec<Option<FaceKey>> =
        vec![None; (CHUNK_SIZE * (y_max - y_min).max(CHUNK_SIZE)) as usize];

    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let (du, dv) = (DIMS[u] as usize, DIMS[v] as usize);

        for sign in [-1i32, 1] {
            let slice_range = if axis == 1 { y_min..y_max } else { 0..DIMS[axis] };
            for slice in slice_range {
                // Fatia horizontal em seção vazia não tem face.
                if axis == 1 {
                    if let Some(all) = summaries {
                        if all[(slice / SECTION_HEIGHT) as usize].is_empty() {
                            continue;
                        }
                    }
                }
                // Máscara de faces visíveis nesta fatia (reusada).
                let i_range = if u == 1 { y_min as usize..y_max as usize } else { 0..du };
                let j_range = if v == 1 { y_min as usize..y_max as usize } else { 0..dv };
                let i_len = i_range.end - i_range.start;
                let mask_idx = |i: usize, j: usize| (j - j_range.start) * i_len + (i - i_range.start);
                // Single source for exact old fill body and ordered QA
                // bitset candidate. No change to greedy merge or push order.
                macro_rules! fill_cell { ($i:ident,$j:ident) => {{
                        let i=$i;let j=$j;
                        let mut c = [0i32; 3];
                        c[axis] = slice;
                        c[u] = i as i32;
                        c[v] = j as i32;
                        let id = get(c);
                        if id.is_air()
                            || models.map(|m| m.has_model(id)).unwrap_or(false)
                            || !is_full_cube(id)
                        {
                            // Forma especial (porta, laje, escada, fio...)
                            // é desenhada depois do greedy: quads do
                            // modelo real, se bakeou, senão caixa a caixa.
                            // Estação de cubo cheio com modelo (bancada,
                            // fornalha...) também sai do greedy — são
                            // raras; o cubo comum não muda de caminho.
                            continue;
                        }
                        let mut n = c;
                        n[axis] += sign;
                        let nid = get(n);
                        let ndef = classify(table, nid);
                        // Mesmo fluido: a parte compartilhada da face é
                        // interna, mas a faixa exposta do desnível
                        // (fonte de topo 1,0 contra fluxo mais baixo)
                        // fecha com face parcial — sem ela sobra fresta
                        // entre os topos. Topos iguais: nada desenha,
                        // inclusive na borda espelhada de vizinho ausente
                        // (mesmo ID, mesmo topo: sem parede de malha).
                        if same_fluid(id, nid) {
                            if axis != 1 && !is_water(id) {
                                if let (Some(own_top), Some(neighbor_top)) =
                                    (fluid_visual_top(id), fluid_visual_top(nid))
                                {
                                    if own_top > neighbor_top {
                                        let (sky, mut block) = light_at(n);
                                        block = block.max(classify(table, id).emission);
                                        let tint = match tint_grid {
                                            Some(grid) => grid.tint(
                                                id,
                                                axis,
                                                sign,
                                                ox + c[0],
                                                c[1],
                                                oz + c[2],
                                            ),
                                            None => [32, 32, 32],
                                        };
                                        push_fluid_step_face(
                                            &mut mesh,
                                            registry,
                                            id,
                                            [ox + c[0], c[1], oz + c[2]],
                                            axis,
                                            sign,
                                            neighbor_top,
                                            own_top,
                                            [light_curve(sky), light_curve(block)],
                                            tint,
                                        );
                                    }
                                }
                            }
                            continue;
                        }
                        // Oculta se o vizinho é opaco, ou se é o mesmo bloco
                        // translúcido (vidro com vidro, folhas com folhas).
                        if ndef.opaque || (nid == id && !classify(table, id).opaque) {
                            continue;
                        }
                        // Fonte plana mantém o greedy; só um degrau
                        // molhado conectado leva a fonte ao passe de formas.
                        if id == crate::block::WATER && tint.ramp(get, c) {
                            continue;
                        }
                        // AO por canto: olha os 3 blocos ao redor de cada
                        // canto no plano da face (lado u, lado v, diagonal).
                        let mut ao = [3u8; 4];
                        for (corner, &(cu, cv)) in
                            [(0, 0), (1, 0), (1, 1), (0, 1)].iter().enumerate()
                        {
                            let du_sign = if cu == 0 { -1 } else { 1 };
                            let dv_sign = if cv == 0 { -1 } else { 1 };
                            let mut side_u = n;
                            side_u[u] += du_sign;
                            let mut side_v = n;
                            side_v[v] += dv_sign;
                            let mut diag = n;
                            diag[u] += du_sign;
                            diag[v] += dv_sign;
                            let (su, sv, dg) =
                                (occludes(side_u), occludes(side_v), occludes(diag));
                            ao[corner] = if su && sv {
                                0
                            } else {
                                3 - (su as u8 + sv as u8 + dg as u8)
                            };
                        }
                        // Luz da célula em frente à face (é ela que a
                        // face "enxerga"). Emissivo brilha pela própria
                        // emissão mesmo se o vizinho ainda não propagou.
                        let (sky, mut block) = light_at(n);
                        block = block.max(classify(table, id).emission);
                        let tint = match tint_grid {
                            Some(grid) => grid.tint(id, axis, sign, ox + c[0], c[1], oz + c[2]),
                            None => [32, 32, 32],
                        };
                        let current = if axis == 1 && sign > 0 && id == crate::block::WATER {
                            crate::chunk::river_code(river_columns,c)
                        } else { 0 };
                        let furnace_lit = !lit_furnaces.is_empty() && crate::block::furnace_front_tile(id, axis, sign).is_some()
                            && lit_furnaces.binary_search(&c).is_ok();
                        mask[mask_idx(i, j)] = Some(FaceKey { id, ao, sky, block, tint, current, furnace_lit });
                }}; }
                for j in j_range.clone() {
                    #[cfg(any(test,feature="qa-mesh-ordered-bitset"))]
                    if let Some(masks)=qa_masks.as_ref(){
                        let relative_slice=if axis==1{slice-y_min}else{slice};
                        let mut bits=masks.candidates(axis,relative_slice,sign,j-j_range.start);
                        #[cfg(test)]
                        if tint.qa_bitset_count{
                            tint.qa_bitset_scans.set(tint.qa_bitset_scans.get()+i_len);
                            tint.qa_bitset_candidates.set(tint.qa_bitset_candidates.get()+bits.count_ones()as usize);
                        }
                        // Ascending i, original j/slice/sign/axis order.
                        // Clear before fill so a legacy continue is safe.
                        while bits!=0{
                            let i=i_range.start+bits.trailing_zeros()as usize;bits&=bits-1;
                            fill_cell!(i,j);
                        }
                        continue;
                    }
                    for i in i_range.clone(){fill_cell!(i,j);}
                }

                // Greedy: estica retângulos de mesma chave na máscara.
                for j in j_range.clone() {
                    let mut i = i_range.start;
                    while i < i_range.end {
                        let Some(key) = mask[mask_idx(i, j)] else {
                            i += 1;
                            continue;
                        };
                        let mut w = 1;
                        while i + w < i_range.end && mask[mask_idx(i + w, j)] == Some(key) {
                            w += 1;
                        }
                        let mut h = 1;
                        'grow: while j + h < j_range.end {
                            for k in 0..w {
                                if mask[mask_idx(i + k, j + h)] != Some(key) {
                                    break 'grow;
                                }
                            }
                            h += 1;
                        }
                        for jj in j..j + h {
                            for ii in i..i + w {
                                mask[mask_idx(ii, jj)] = None;
                            }
                        }
                        push_quad(
                            &mut mesh, registry, key, axis, sign, slice,
                            i as i32, j as i32, w as i32, h as i32, ox, oz,
                        );
                        i += w;
                    }
                }
            }
        }
    }

    // Formas especiais: modelo real bakeado, se o bloco converteu
    // (quads prontos, só transladar/tingir); senão cada caixa da
    // forma própria vira 6 faces (sem AO, com a luz da própria
    // célula). São poucos blocos por chunk; o custo é trivial perto
    // do greedy e a forma fica certa (porta fina, degrau, fio).
    for band_start in (y_min..y_max).step_by(SECTION_HEIGHT as usize) {
        // Banda sem forma especial: vazia, ou só cubo cheio sem
        // modelo bakeado (o greedy já desenhou tudo dela).
        if band_start % SECTION_HEIGHT == 0 {
            if let Some(summary) =
                summaries.map(|all| &all[(band_start / SECTION_HEIGHT) as usize])
            {
                let no_special = summary.is_empty()
                    || (summary.full_cube as usize == SECTION_VOLUME
                        && !models
                            .map(|m| summary.any_id(|id| m.has_model(id)))
                            .unwrap_or(false));
                if no_special {
                    continue;
                }
            }
        }
        for y in band_start..(band_start + SECTION_HEIGHT).min(y_max) {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let id = get([x, y, z]);
                if id.is_air() {
                    continue;
                }
                if let Some(facing)=crate::block::ladder_facing(id) {
                    let (sky,block)=light_at([x,y,z]);
                    push_ladder(&mut mesh,[ox+x,y,oz+z],facing,[light_curve(sky),light_curve(block)]);
                    continue;
                }
                #[cfg(feature="qa-vine-native")]
                if let Some(vine)=crate::vine_native::Vine::from_block(id){
                    if models.and_then(|m|m.quads(id)).is_none(){
                        let (sky,block)=light_at([x,y,z]);
                        let tint=tint_grid.map(|g|g.tint(id,1,1,ox+x,y,oz+z)).unwrap_or([32;3]);
                        push_native_vine(&mut mesh,[ox+x,y,oz+z],vine,[light_curve(sky),light_curve(block)],tint);
                        continue;
                    }
                }
                let track_shape = is_rail(id).then(|| rail_shape_at(&get, [x, y, z]));
                if let Some(shape @ RailShape::Ascending(_)) = track_shape {
                    // Rampa usa a textura do atlas, nunca a geometria plana importada.
                    let (sky, block) = light_at([x, y, z]);
                    let light = [light_curve(sky), light_curve(block.max(registry.get(id).emission))];
                    push_rail(&mut mesh, [ox + x, y, oz + z], shape, id, light);
                    continue;
                }
                // A mature ordinary composter must never silently fall back
                // to the old fixed level-4 model. Use native state even if
                // no local Java data was found at startup.
                #[cfg(feature="qa-composter-common-mesh")]
                if id==crate::block::COMPOSTER {
                    if let Some(rows)=composter_levels {
                        let level=rows.binary_search_by_key(&[x,y,z],|r|r.0).ok().map_or(0,|i|rows[i].1);
                        let q=models.and_then(|m|m.composter_level(level)).unwrap_or_else(||crate::composter_common::fallback_quads(level));
                        push_model_quads(&mut mesh,registry,id,[ox+x,y,oz+z],[x,y,z],q,[32;3],get,light_at,false);
                        continue;
                    }
                }
                if let Some(quads) = models.and_then(|m| {
                    #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))]
                    if id==crate::block::COMPOSTER {
                        if let Some(rows)=composter_levels {
                            let level=rows.binary_search_by_key(&[x,y,z],|r|r.0).ok().map_or(0,|i|rows[i].1);
                            if let Some(q)=m.composter_level(level){return Some(q);}
                        }
                    }
                    if open_barrel==Some([x,y,z]) {m.barrel_open(id).or_else(||m.quads(id))}else{m.quads(id)}
                }) {
                    let shape_tint = if crate::vela_corda::is_candle(id) {
                        candle_tint([x, y, z]).unwrap_or([32, 32, 32])
                    } else {
                        match tint_grid {
                            Some(grid) => grid.tint(id, 1, 1, ox + x, y, oz + z),
                            None => [32, 32, 32],
                        }
                    };
                    // Trilho: a forma (reta/curva) vem dos vizinhos;
                    // o modelo base é o norte-sul.
                    let rail_quads;
                    let quads = if let Some(shape) = track_shape {
                        rail_quads = models
                            .and_then(|m| m.rail_shapes.as_ref())
                            .and_then(|shapes| shapes.for_shape(shape));
                        rail_quads.unwrap_or(quads)
                    } else {
                        quads
                    };
                    push_model_quads(
                        &mut mesh, registry, id, [ox + x, y, oz + z], [x, y, z], quads,
                        shape_tint, get, light_at,
                        matches!(id, crate::block::FURNACE | crate::block::SMOKER)
                            && lit_furnaces.binary_search(&[x, y, z]).is_ok(),
                    );
                    // Cerca/muro: braços do multipart por vizinho
                    // conectado (o modelo base é só o poste).
                    if id == OAK_FENCE || id == COBBLESTONE_WALL {
                        if let Some(arms) = models.and_then(|m| m.connector_arms.as_ref()) {
                            let set = if id == OAK_FENCE { &arms.fence } else { &arms.wall };
                            for facing in 0..4u8 {
                                let (dx, dz) = facing_offset(facing);
                                let neighbor = get([x + dx, y, z + dz]);
                                let opaque_full = registry.get(neighbor).opaque
                                    && is_full_cube(neighbor);
                                if connector_connects(neighbor, opaque_full, facing) {
                                    push_model_quads(
                                        &mut mesh,
                                        registry,
                                        id,
                                        [ox + x, y, oz + z],
                                        [x, y, z],
                                        &set[facing as usize],
                                        shape_tint,
                                        get,
                                        light_at,
                                        false,
                                    );
                                }
                            }
                        }
                    }
                    // Fio de redstone: braços até os vizinhos
                    // conectados (multipart do vanilla por vizinho).
                    if wire_power(id).is_some() {
                        if let Some(arms) = models.and_then(|m| m.wire_arms.as_ref()) {
                            for (index, (dx, dz)) in
                                [(0, -1), (0, 1), (1, 0), (-1, 0)].into_iter().enumerate()
                            {
                                let neighbor = get([x + dx, y, z + dz]);
                                if wire_connects(neighbor) {
                                    push_model_quads(
                                        &mut mesh,
                                        registry,
                                        id,
                                        [ox + x, y, oz + z],
                                        [x, y, z],
                                        &arms.arms[index],
                                        shape_tint,
                                        get,
                                        light_at,
                                        false,
                                    );
                                }
                            }
                        }
                    }
                    continue;
                }
                let water_ramp = id == crate::block::WATER && tint.ramp(get, [x, y, z]);
                if is_full_cube(id) && !water_ramp {
                    continue;
                }
                // Objetos-entidade (v7): cama/baú/crânio/cristal são
                // modelo de caixa com folha de entidade, como no
                // vanilla — não caixa de bloco com tile plano
                // (lateral da cama de terra, baú liso: fotos do
                // David, 2026-12-12). Colisão/raycast seguem
                // `shape_boxes`.
                if let Some(pose)=crate::sign::SignPose::from_id(id){
                    let (sky,block)=light_at([x,y,z]);
                    let parts=match pose{crate::sign::SignPose::Hanging(h)=>crate::mob_model::hanging_sign_parts(h),_=>crate::mob_model::sign_parts_species(matches!(pose,crate::sign::SignPose::Wall(_)),crate::sign::SignPose::is_pale(id))};
                    push_entity_parts(&mut mesh,[ox+x,y,oz+z],&parts,pose.yaw(),[light_curve(sky),light_curve(block)]);
                    continue;
                }
                if is_bed(id) || crate::block::is_chest(id) || crate::block::is_ender_chest(id)
                    || crate::block::dragon_head_pose(id).is_some() || id == WITHER_SKULL || id == END_CRYSTAL {
                    let def = registry.get(id);
                    let (sky, block) = light_at([x, y, z]);
                    let light = [
                        light_curve(sky),
                        light_curve(block.max(def.emission)),
                    ];
                    let (parts, yaw) = if is_bed(id) {
                        // Frente do modelo (-Z) = cabeceira; facing é
                        // a direção pé->cabeça. +PI porque o colchão
                        // deitado (pitch 90°) põe o travesseiro atrás.
                        let yaw = match bed_facing(id) {
                            0 => 0.0,
                            1 => std::f32::consts::PI,
                            2 => -std::f32::consts::FRAC_PI_2,
                            _ => std::f32::consts::FRAC_PI_2,
                        } + std::f32::consts::PI;
                        (crate::mob_model::bed_parts(is_bed_head(id)), yaw)
                    } else if let Some(face) = crate::storage::ender_chest_facing(id) {
                        (crate::mob_model::ender_chest_parts(), face.model_yaw())
                    } else if let Some(pose) = crate::storage::chest_pose(id) {
                        (crate::mob_model::chest_parts_for_pose(pose.half), pose.facing.model_yaw())
                    } else if let Some((wall,face))=crate::block::dragon_head_pose(id) {
                        let yaw=[0.0,std::f32::consts::PI,-std::f32::consts::FRAC_PI_2,std::f32::consts::FRAC_PI_2][face as usize];
                        (crate::mob_model::dragon_trophy_parts(wall),yaw)
                    } else if id == WITHER_SKULL {
                        (crate::mob_model::skull_parts(), 0.0)
                    } else {
                        (crate::mob_model::crystal_parts(), 0.0)
                    };
                    push_entity_parts(&mut mesh, [ox + x, y, oz + z], &parts, yaw, light);
                    continue;
                }
                let def = registry.get(id);
                let (sky, block) = light_at([x, y, z]);
                let light = [
                    light_curve(sky),
                    light_curve(block.max(def.emission)),
                ];
                // Cabo/conduíte ganham braços visuais até os vizinhos
                // conectados (só desenho; colisão segue o núcleo).
                let boxes = if water_ramp {
                    vec![([0.0; 3], [1.0; 3])]
                } else if cable_tier(id).is_some() || conduit_tier(id).is_some() {
                    let mut neighbors = [crate::block::AIR; 6];
                    for (i, dir) in NEIGHBOR_DIRS.iter().enumerate() {
                        neighbors[i] = get([x + dir[0], y + dir[1], z + dir[2]]);
                    }
                    conductor_boxes(id, neighbors)
                } else if id == OAK_FENCE || id == COBBLESTONE_WALL
                    || id == crate::jardim_palido::FENCE
                    || id == crate::jardim_palido::RESIN_BRICK_WALL
                {
                    // Poste + braços até os vizinhos conectados.
                    let mut neighbors = [crate::block::AIR; 4];
                    let mut opaque_full = [false; 4];
                    for facing in 0..4u8 {
                        let (dx, dz) = facing_offset(facing);
                        let neighbor = get([x + dx, y, z + dz]);
                        neighbors[facing as usize] = neighbor;
                        opaque_full[facing as usize] =
                            registry.get(neighbor).opaque && is_full_cube(neighbor);
                    }
                    connector_boxes(id, neighbors, opaque_full)
                } else {
                    shape_boxes(id)
                };
                let shape_tint = match tint_grid {
                    Some(grid) => grid.tint(id, 1, 1, ox + x, y, oz + z),
                    None => [32, 32, 32],
                };
                #[cfg(feature="qa-stonecutter-native")]
                if let Some((min,max))=crate::stonecutter_native::blade(id){
                    let cell=[ox+x,y,oz+z];
                    for (lo,hi) in boxes {push_shape_box(&mut mesh,registry,id,cell,lo,hi,light,shape_tint,get);}
                    push_shape_box_with_tile(&mut mesh,registry,id,cell,min,max,light,shape_tint,get,Some(crate::stonecutter_native::TILES[3].0),None,0);
                    continue;
                }
                if let Some(level) = crate::block::cauldron_level(id) {
                    let cell = [ox + x, y, oz + z];
                    // Toda a caixa continua de ferro. Só o plano
                    // interno muda de nível; não é um bloco de fluido.
                    for (min, max) in boxes {
                        push_shape_box(
                            &mut mesh, registry, crate::block::CAULDRON, cell,
                            min, max, light, shape_tint, get,
                        );
                    }
                    if level > 0 {
                        let tint = tint_grid.map_or([32; 3], |grid| {
                            grid.tint(crate::block::WATER, 1, 1, cell[0], cell[1], cell[2])
                        });
                        push_cauldron_water(&mut mesh, registry, cell, level, light, tint);
                    }
                    continue;
                }
                if let Some(state)=crate::block::comparator_state(id) {
                    let cell=[ox+x,y,oz+z];
                    for (min,max) in boxes {
                        push_shape_box(&mut mesh,registry,id,cell,min,max,light,[32;3],get);
                    }
                    let (dx,dz)=facing_offset(state.facing);
                    for (along,cross,on) in [(0.29,0.,state.subtract),(-0.29,-0.22,state.output>0),(-0.29,0.22,state.output>0)] {
                        let px=0.5+dx as f32*along+dz as f32*cross;
                        let pz=0.5+dz as f32*along-dx as f32*cross;
                        let (torch,tint)=if on {(crate::block::REDSTONE_TORCH_ON,[32;3])}
                            else {(crate::block::REDSTONE_TORCH_OFF,[17,13,13])};
                        push_shape_box(&mut mesh,registry,torch,cell,[px-0.055,0.125,pz-0.055],
                            [px+0.055,0.36,pz+0.055],light,tint,get);
                    }
                    continue;
                }
                if let Some(repeater) = crate::block::repeater_state(id) {
                    let cell = [ox + x, y, oz + z];
                    for (min,max) in boxes {
                        push_shape_box(&mut mesh,registry,id,cell,min,max,light,[32;3],get);
                    }
                    let (dx,dz) = facing_offset(repeater.facing);
                    // A tocha fixa aponta para a saída, a móvel indica o atraso.
                    let locked = crate::redstone::repeater_locked_at(
                        |p| get([p.x, p.y, p.z]), crate::math::IVec3::new(x, y, z),
                    );
                    for (offset, moveable) in [(0.30, false),
                        (-f32::from(repeater.delay - 1) * 0.14, true)] {
                        let px = 0.5 + dx as f32 * offset;
                        let pz = 0.5 + dz as f32 * offset;
                        if locked && moveable {
                            let (hw, hd) = if dx == 0 { (0.40, 0.08) } else { (0.08, 0.40) };
                            push_shape_box(&mut mesh,registry,crate::block::BEDROCK,cell,
                                [px-hw,0.125,pz-hd],[px+hw,0.26,pz+hd],light,[32;3],get);
                            continue;
                        }
                        let (torch,tint) = if repeater.powered {
                            (crate::block::REDSTONE_TORCH_ON,[32;3])
                        } else {
                            (crate::block::REDSTONE_TORCH_OFF,[17,13,13])
                        };
                        push_shape_box(&mut mesh,registry,torch,cell,[px-0.055,0.125,pz-0.055],
                            [px+0.055,0.38,pz+0.055],light,tint,get);
                    }
                    continue;
                }
                if crate::campfire::is_campfire(id) {
                    let cell = [ox + x, y, oz + z];
                    for (min,max) in [
                        ([0.,0.,0.10],[1.,0.21,0.34]),
                        ([0.,0.,0.66],[1.,0.21,0.90]),
                        ([0.13,0.21,0.],[0.36,0.4375,1.]),
                        ([0.64,0.21,0.],[0.87,0.4375,1.]),
                    ] {
                        push_shape_box(&mut mesh,registry,crate::block::CAMPFIRE_UNLIT,
                            cell,min,max,light,[32;3],get);
                    }
                    if id==crate::block::CAMPFIRE_LIT {
                        push_cross_plant(&mut mesh,registry,id,cell,[0.11,0.,0.11],
                            [0.89,0.91,0.89],light,[32;3]);
                    }
                    continue;
                }
                if let Some(pot)=crate::flower_pot::Pot::from_id(id){
                    let cell=[ox+x,y,oz+z];
                    for (min,max) in [
                        ([5./16.,0.,5./16.],[11./16.,1./16.,11./16.]),
                        ([5./16.,1./16.,5./16.],[6./16.,6./16.,11./16.]),
                        ([10./16.,1./16.,5./16.],[11./16.,6./16.,11./16.]),
                        ([6./16.,1./16.,5./16.],[10./16.,6./16.,6./16.]),
                        ([6./16.,1./16.,10./16.],[10./16.,6./16.,11./16.]),
                    ]{push_shape_box(&mut mesh,registry,id,cell,min,max,light,[32;3],get);}
                    if let Some(tile)=pot.tile(){
                        push_shape_box(&mut mesh,registry,crate::block::DIRT,cell,[6./16.,1./16.,6./16.],[10./16.,5./16.,10./16.],light,[32;3],get);
                        if pot.plant()==Some(crate::item::ITEM_CACTUS){
                            push_shape_box(&mut mesh,registry,crate::block::CACTUS,cell,[6./16.,5./16.,6./16.],[10./16.,13./16.,10./16.],light,[32;3],get);
                        } else {push_pot_cross(&mut mesh,cell,tile,light);}
                    }
                    continue;
                }
                if crate::vela_corda::is_candle(id) || crate::vela_corda::is_cake_candle(id) {
                    // Palitos na cor tingida (ou neutra) + pavio
                    // escuro; no bolo, a caixa do bolo nao tinge.
                    let cell = [ox + x, y, oz + z];
                    let tint = candle_tint([x, y, z]).unwrap_or([32, 32, 32]);
                    for (index, (min, max)) in boxes.iter().enumerate() {
                        if crate::vela_corda::is_cake_candle(id) && index == 0 {
                            push_shape_box(&mut mesh, registry, crate::block::CAKE,
                                cell, *min, *max, light, [32; 3], get);
                            continue;
                        }
                        push_shape_box(&mut mesh, registry, id, cell, *min, *max,
                            light, tint, get);
                        let cx = (min[0] + max[0]) / 2.0;
                        let cz = (min[2] + max[2]) / 2.0;
                        push_shape_box(&mut mesh, registry, id, cell,
                            [cx - 0.03, max[1], cz - 0.03],
                            [cx + 0.03, max[1] + 0.09, cz + 0.03],
                            light, [6, 5, 5], get);
                    }
                    continue;
                }
                if is_cross_plant(id) {
                    // Planta/cultura: dois planos diagonais cruzados
                    // (silhueta de qualquer ângulo), nunca a caixa de
                    // colisão — caixa com sprite nas 6 faces virava
                    // "painel oco quadriculado" nas fotos do David.
                    let (min, max) = boxes[0];
                    push_cross_plant(
                        &mut mesh, registry, id, [ox + x, y, oz + z], min, max, light,
                        shape_tint,
                    );
                    continue;
                }
                if let Some(shape) = track_shape {
                    push_rail(&mut mesh, [ox + x, y, oz + z], shape, id, light);
                    continue;
                }
                let seam_boxes = (crate::block::stairs_info(id).is_some() || crate::block::slab_info(id).is_some())
                    .then_some(boxes.as_slice());
                for &(mut min, mut max) in &boxes {
                    // O tile recortado da lanterna não chega sozinho ao
                    // poste. Modele o apoio opaco apenas no fallback:
                    // modelos locais já saíram pelo caminho de quads.
                    if matches!(id, crate::block::LANTERN | crate::block::LANTERN_HANGING
                        | crate::bastiao::SOUL_LANTERN | crate::bastiao::SOUL_LANTERN_HANGING) {
                        let (a,b) = if matches!(id, crate::block::LANTERN | crate::bastiao::SOUL_LANTERN) {
                            min[1] = 3.0 / 16.0;
                            ([0.375,0.,0.375], [0.625,min[1],0.625])
                        } else {
                            max[1] = 13.0 / 16.0;
                            ([0.4375,max[1],0.4375],[0.5625,1.,0.5625])
                        };
                        push_shape_box_with_tile(&mut mesh,registry,id,[ox+x,y,oz+z],a,b,
                            light,shape_tint,get,Some(crate::texture::TILE_IRON_BLOCK),None,0);
                    }
                    // Porta/alçapão de cobre: tile do estágio que
                    // mora no mapa por posição (cobre.rs).
                    let cobre_tile = if crate::cobre::is_porta(id) || crate::cobre::is_alcapao(id) {
                        let byte = cobre_estados.binary_search_by(|(at, _)| at.cmp(&[x, y, z]))
                            .map(|i| cobre_estados[i].1).unwrap_or(0);
                        crate::cobre::tile_da_celula(id, byte)
                    } else { None };
                    push_shape_box_with_tile(
                        &mut mesh, registry, id, [ox + x, y, oz + z], min, max, light,
                        shape_tint, get, cobre_tile, seam_boxes, if is_water(id) { crate::chunk::river_code(river_columns,[x,y,z]) } else { 0 },
                    );
                }
                // Fallback visual da moldura preenchida: base 13/16
                // já emitida acima, olho central elevado e separado.
                // Modelos Java locais saem antes por push_model_quads.
                if id==crate::block::FINAL_FRAME_EYE{
                    push_shape_box_with_tile(&mut mesh,registry,id,[ox+x,y,oz+z],
                        [4./16.,13./16.,4./16.],[12./16.,1.,12./16.],
                        light,shape_tint,get,Some(crate::texture::TILE_FINAL_FRAME_EYE),None,0);
                }
            }
        }
        }
    }
    mesh
}

/// O vizinho conta como conexão do fio de redstone para o braço
/// visual? Fio, tocha/alavanca/botão/lâmpada/pistão — componentes
/// que o fio alimenta ou de quem recebe sinal.
fn wire_connects(id: BlockId) -> bool {
    wire_power(id).is_some() || crate::block::is_stone_plate(id) || crate::block::comparator_state(id).is_some()
        || matches!(
            id,
            crate::block::REDSTONE_TORCH_ON
                | crate::block::REDSTONE_TORCH_OFF
                | crate::block::LEVER_OFF
                | crate::block::LEVER_ON
                | crate::block::BUTTON_OFF
                | crate::block::BUTTON_ON
                | crate::block::REDSTONE_LAMP_OFF
                | crate::block::REDSTONE_LAMP_ON
        )
        || piston_info(id).is_some()
}

/// Emite os quads bakeados do modelo real de um bloco: translação
/// para a célula, cullface contra vizinho cubo opaco cheio, luz da
/// própria célula (bloco opaco usa a célula vizinha na direção da
/// face, como o greedy — a célula dele tem luz 0), tint de bioma só
/// onde o modelo pede (`tintindex`), potência no fio. Sem AO, igual
/// às caixas de forma própria; sombreamento direcional já bakeado.
#[allow(clippy::too_many_arguments)]
fn push_model_quads<F: Fn([i32; 3]) -> BlockId, G: Fn([i32; 3]) -> (u8, u8)>(
    mesh: &mut Mesh,
    registry: &BlockRegistry,
    id: BlockId,
    cell: [i32; 3],
    local: [i32; 3],
    quads: &[BakedQuad],
    biome_tint: [u8; 3],
    get_local: &F,
    light_at: &G,
    furnace_lit: bool,
) {
    let def = registry.get(id);
    let (own_sky, own_block) = light_at(local);
    for quad in quads {
        if let Some((axis, sign)) = quad.cull {
            let mut neighbor = local;
            neighbor[axis] += sign;
            let nid = get_local(neighbor);
            // Só descarta contra cubo opaco cheio: contra forma
            // parcial a face pode estar parcialmente visível, e
            // desenhar a mais nunca abre buraco.
            if registry.get(nid).opaque && is_full_cube(nid) {
                continue;
            }
        }
        let (sky, block) = if def.opaque {
            // Direção dominante da normal: célula que a face enxerga.
            let axis = (0..3)
                .max_by(|&a, &b| {
                    quad.normal[a]
                        .abs()
                        .partial_cmp(&quad.normal[b].abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap_or(1);
            let mut neighbor = local;
            neighbor[axis] += if quad.normal[axis] >= 0.0 { 1 } else { -1 };
            light_at(neighbor)
        } else {
            (own_sky, own_block)
        };
        let light = [
            light_curve(sky),
            light_curve(block.max(def.emission)),
        ];
        let shade = quad.shade;
        let tint = match wire_power(id) {
            Some(power) if quad.tinted => {
                let f = 0.30 + 0.70 * power as f32 / 15.0;
                [shade * f, shade * f * 0.32, shade * f * 0.28]
            }
            _ if quad.tinted => [
                shade * biome_tint[0] as f32 / 32.0,
                shade * biome_tint[1] as f32 / 32.0,
                shade * biome_tint[2] as f32 / 32.0,
            ],
            _ => [shade, shade, shade],
        };
        // Farol: só a casca de vidro é translúcida; base/núcleo vão
        // no passe opaco (ordenação transparente sem artefato).
        let alpha = if id == crate::block::BEACON && quad.tile != crate::texture::TILE_GLASS {
            1.0
        } else if quad.tile == crate::texture::TILE_WATER
            && crate::block::cauldron_level(id).is_some_and(|level| level > 0)
        {
            // No modelo escolhido da instalação, só a lâmina d'água
            // entra no passe translúcido; o ferro escreve profundidade.
            registry.get(crate::block::WATER).alpha
        } else {
            def.alpha
        };
        let (vertices, indices) = if alpha < 1.0 {
            (&mut mesh.transparent_vertices, &mut mesh.transparent_indices)
        } else {
            (&mut mesh.vertices, &mut mesh.indices)
        };
        let base = vertices.len() as u32;
        for (corner, uv) in quad.corners.iter().zip(quad.uv.iter()) {
            vertices.push(Vertex {
                position: [
                    cell[0] as f32 + corner[0],
                    cell[1] as f32 + corner[1],
                    cell[2] as f32 + corner[2],
                ],
                normal: quad.normal,
                color: [tint[0], tint[1], tint[2], alpha],
                uv: *uv,
                tile: furnace_face_material(quad.tile, furnace_lit) as u32,
                light,
            });
        }
        indices.extend([0, 1, 2, 0, 2, 3].iter().map(|i| base + i));
    }
}

/// Emite as caixas de um objeto-entidade (cama/baú/crânio/cristal)
/// na célula: gira `yaw` em torno do centro, sombreamento por face
/// do modelo, luz da própria célula, alfa 1 (o descarte de alfa da
/// textura no shader recorta vidro do cristal e afins).
fn push_entity_parts(
    mesh: &mut Mesh,
    cell: [i32; 3],
    parts: &[crate::mob_model::MobPart],
    yaw: f32,
    light: [f32; 2],
) {
    let (sy, cy) = yaw.sin_cos();
    let rot = |p: crate::math::Vec3| -> [f32; 3] {
        [
            cell[0] as f32 + 0.5 + p.x * cy + p.z * sy,
            cell[1] as f32 + p.y,
            cell[2] as f32 + 0.5 - p.x * sy + p.z * cy,
        ]
    };
    for part in parts {
        for face in crate::mob_model::part_faces(part) {
            let n = face.normal;
            let normal = [n.x * cy + n.z * sy, n.y, -n.x * sy + n.z * cy];
            let base = mesh.vertices.len() as u32;
            for (corner, uv) in face.corners.iter().zip(face.uvs.iter()) {
                mesh.vertices.push(Vertex {
                    position: rot(*corner),
                    normal,
                    color: [face.shade, face.shade, face.shade, 1.0],
                    uv: *uv,
                    tile: face.tile as u32,
                    light,
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3].iter().map(|i| base + i));
        }
    }
}

/// Água Java 1.21.1: amount/9 em superfície livre; água do
/// mesmo tipo acima preenche a célula. O estado falling chega com
/// amount=8, enquanto um fluxo horizontal usa 8-level.
const JAVA_WATER_SURFACE: f32 = 8.0 / 9.0;

fn java_water_height<F: Fn([i32; 3]) -> BlockId>(get: &F, p: [i32;3]) -> f32 {
    let id = get(p);
    if let Some((crate::block::FluidKind::Water, level, falling)) = fluid_info(id) {
        let [x,y,z] = p;
        if is_water(get([x, y + 1, z])) { return 1.0; }
        if falling { JAVA_WATER_SURFACE } else { (8 - level) as f32 / 9.0 }
    } else if is_full_cube(id) && !id.is_air() {
        -1.0 // volume sólido não pesa na altura
    } else {
        0.0 // ar pesa, mas não cria uma rampa um bloco para baixo
    }
}

/// Interior plano de fonte continua no greedy. Só a borda ou uma
/// mistura de níveis precisa dos quatro cantos no passe de formas.
fn water_sloping_top<F: Fn([i32; 3]) -> BlockId>(get: &F, [x, y, z]: [i32; 3]) -> bool {
    if is_water(get([x, y + 1, z])) { return false; }
    for dz in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dz == 0 { continue; }
            if get([x + dx, y, z + dz]) != crate::block::WATER
                || is_water(get([x + dx, y + 1, z + dz]))
            { return true; }
        }
    }
    false
}

fn water_corner<F: Fn([i32; 3]) -> BlockId>(
    get: &F, [x,y,z]: [i32; 3], dx: i32, dz: i32,
) -> f32 {
    let center = java_water_height(get, [x,y,z]);
    if center >= 1.0 { return 1.0; }
    let sx = 2 * dx - 1;
    let sz = 2 * dz - 1;
    let x_edge = java_water_height(get, [x+sx,y,z]);
    let z_edge = java_water_height(get, [x,y,z+sz]);
    if x_edge >= 1.0 || z_edge >= 1.0 { return 1.0; }
    let diagonal = if x_edge > 0.0 || z_edge > 0.0 {
        java_water_height(get, [x+sx,y,z+sz])
    } else { -1.0 };
    if diagonal >= 1.0 { return 1.0; }
    let (mut amount, mut weight) = (0.0, 0.0);
    for h in [diagonal, center, z_edge, x_edge] {
        if h < 0.0 { continue; }
        let w = if h >= 0.8 { 10.0 } else { 1.0 };
        amount += h * w;
        weight += w;
    }
    amount / weight
}

#[cfg(test)]
mod dot_altura_java {
    use super::*;
    use crate::block::{fluid_block, FluidKind, AIR, STONE, WATER};

    #[test]
    fn uv_usa_descida_com_agua_e_nao_avanca_para_ar_vazio() {
        let reg = BlockRegistry::new();
        let thin = fluid_block(FluidKind::Water, 4, false);
        let ground = |[x,y,z]: [i32;3]| match (x,y,z) {
            (0,12,0) => WATER, (1,11,0) => thin, _ => AIR
        };
        assert_eq!(water_uv_direction(&ground,&reg,[0,12,0],WATER),[12.0,0.0]);
        let uv = water_uv_rotation([12.0,0.0]).unwrap();
        assert_eq!(rotated_water_uv([0.0,0.0],uv),[0.75,0.25]);
        assert_eq!(rotated_water_uv([1.0,1.0],uv),[0.25,0.75]);
        let lonely = |p| if p==[0,12,0] {WATER} else {AIR};
        assert_eq!(water_uv_rotation(water_uv_direction(&lonely,&reg,[0,12,0],WATER)),None);
    }

    #[test]
    fn soma_visualmente_gradientes_fortes_e_fracos_com_sinal() {
        let reg = BlockRegistry::new();
        let thin = fluid_block(FluidKind::Water, 4, false);
        let middle = fluid_block(FluidKind::Water, 2, false);
        let terrain = |[x,y,z]: [i32;3]| match (x,y,z) {
            (0,12,0) => middle, (1,12,0) => thin, (-1,12,0) => WATER, _ => AIR
        };
        assert_eq!(water_uv_direction(&terrain,&reg,[0,12,0],middle),[4.0,0.0]);
    }

    #[test]
    fn cascata_nao_troca_a_altura_do_canto_por_zero_e_um_artificiais() {
        let falling = fluid_block(FluidKind::Water, 1, true);
        let boundary = |[x,y,z]: [i32;3]| match (x,y,z) {
            (0,12,0) => WATER, (1,11,0) => falling, (_,10..=11,_) => STONE, _ => AIR
        };
        let upstream = water_corner(&boundary, [0,12,0], 1, 0);
        let foot = water_corner(&boundary, [1,11,0], 0, 0);
        assert!((upstream - (80.0/9.0)/12.0).abs() < 1e-6, "{upstream}");
        // Nesta face a parede é sólida (não entra como uma amostra de ar).
        assert!((foot - JAVA_WATER_SURFACE).abs() < 1e-6, "{foot}");
    }

    #[test]
    fn canto_com_coluna_acima_e_mesmo_nivel_compartilhado() {
        let thin = fluid_block(FluidKind::Water, 4, false);
        for stacked in [false,true] {
            let terrain = |[x,y,z]: [i32;3]| match (x,y,z) {
                (0,12,0) => WATER, (1,12,0) => thin, (1,13,0) if stacked => WATER,
                _ => AIR,
            };
            let left = water_corner(&terrain,[0,12,0],1,1);
            let right = water_corner(&terrain,[1,12,0],0,1);
            assert!((left - right).abs() < 1e-6);
            let expected = if stacked {1.0} else { (80.0/9.0 + 4.0/9.0)/13.0 };
            assert!((left - expected).abs() < 1e-6, "{left} esperava {expected}");
        }
    }
}

/// Vetor horizontal visual de água no Java. Ar ao lado só contribui
/// se ali existir água um bloco abaixo. A quantidade não depende da
/// altura suavizada da malha, e diferenças negativas também contam.
fn water_uv_direction<F: Fn([i32; 3]) -> BlockId>(
    get: &F, registry: &BlockRegistry, [x,y,z]: [i32;3], id: BlockId,
) -> [f32; 2] {
    let amount = |id| match fluid_info(id) {
        Some((crate::block::FluidKind::Water,l,falling)) => if falling {8} else {8-l},
        _ => 0,
    };
    let center = amount(id) as i32;
    let [mut dx,mut dz] = [0,0];
    for (sx,sz) in [(0,-1),(1,0),(0,1),(-1,0)] {
        let next = [x+sx,y,z+sz];
        let n = get(next);
        let other = amount(n) as i32;
        let difference = if other != 0 {
            center-other
        } else if !registry.get(n).solid && !crate::block::is_fluid(n) {
            let below = amount(get([next[0],y-1,next[2]])) as i32;
            if below == 0 {0} else {center-below+8}
        } else {0};
        dx += sx*difference;
        dz += sz*difference;
    }
    [dx as f32, dz as f32]
}

/// Rotação do recorte central 1/2×1/2 do sprite water_flow.
/// O sprite original é 32x32; cada face usa 16x16 antes de rotacionar.
fn water_uv_rotation([dx,dz]: [f32; 2]) -> Option<[f32; 2]> {
    let len = dx.hypot(dz);
    (len > 0.0).then(|| [-dx/len*0.25, dz/len*0.25]) // sin/cos de atan2(dz,dx) - π/2
}

fn rotated_water_uv([x,z]: [f32;2], [s,c]: [f32;2]) -> [f32;2] {
    let (u,v) = (2.0*x-1.0, 2.0*z-1.0);
    [0.5 + c*u + s*v, 0.5 - s*u + c*v]
}

/// A neblina segue a água no voxel dos olhos, não a superfície interpolada
/// da malha. Java 1.21.1 compara estritamente a altura dos olhos com y+altura.
pub fn camera_underwater<F: Fn([i32; 3]) -> BlockId>(get: F, eye: crate::math::Vec3) -> bool {
    let [x, y, z] = [eye.x.floor() as i32, eye.y.floor() as i32, eye.z.floor() as i32];
    let Some((crate::block::FluidKind::Water, level, falling)) = fluid_info(get([x, y, z])) else {
        return false;
    };
    let height = if is_water(get([x, y + 1, z])) {
        1.0
    } else if falling {
        JAVA_WATER_SURFACE
    } else {
        (8 - level) as f32 / 9.0
    };
    eye.y < y as f32 + height
}

/// Preserva a superfície visível e a histerese usadas pelos sons de mergulho.
pub(crate) fn water_surface_covers<F: Fn([i32; 3]) -> BlockId>(get: F, eye: crate::math::Vec3) -> bool {
    let x = eye.x.floor();
    let y = eye.y.floor();
    let z = eye.z.floor();
    let [bx, by, bz] = [x as i32, y as i32, z as i32];
    let cell = [bx, by, bz];
    if !is_water(get(cell)) {
        return false;
    }
    if is_water(get([bx, by + 1, bz])) {
        return true;
    }
    let h00 = water_corner(&get, cell, 0, 0);
    let h01 = water_corner(&get, cell, 0, 1);
    let h10 = water_corner(&get, cell, 1, 0);
    let h11 = water_corner(&get, cell, 1, 1);
    let u = eye.x - x;
    let v = eye.z - z;
    // A diagonal entre 00 e 11 é a mesma de [0,1,2, 0,2,3].
    let height = if v >= u {
        h00 + (h01-h00)*v + (h11-h01)*u
    } else {
        h00 + (h10-h00)*u + (h11-h10)*v
    };
    eye.y - y < height
}

/// Desenha uma caixa de forma especial (coordenadas locais 0..1 dentro
/// da célula `cell` em mundo). Face encostada em vizinho opaco some;
/// fio de redstone tinge o vermelho pela potência.
#[allow(clippy::too_many_arguments)]
fn push_shape_box<F: Fn([i32; 3]) -> BlockId>(
    mesh: &mut Mesh,
    registry: &BlockRegistry,
    id: BlockId,
    cell: [i32; 3],
    min: [f32; 3],
    max: [f32; 3],
    light: [f32; 2],
    biome_tint: [u8; 3],
    get_local: &F,
) {
    push_shape_box_with_tile(mesh,registry,id,cell,min,max,light,biome_tint,get_local,None,None,0);
}

fn push_shape_box_with_tile<F: Fn([i32; 3]) -> BlockId>(
    mesh: &mut Mesh, registry: &BlockRegistry, id: BlockId, cell: [i32;3],
    min: [f32;3], max: [f32;3], light: [f32;2], biome_tint: [u8;3],
    get_local: &F, tile_override: Option<u16>,
    seam_boxes: Option<&[([f32;3],[f32;3])]>,
    current:u8,
) {
    let def = registry.get(id);
    // (normal, cantos locais em ordem, eixo, sinal). A ordem dos
    // cantos é anti-horária vista de FORA da caixa (front-face CCW do
    // pipeline opaco, que descarta as costas): o produto vetorial
    // (c1-c0)×(c2-c0) aponta na direção da normal. As 4 laterais
    // estavam invertidas — a face da frente era descartada e via-se o
    // interior da caixa (cacto oco nas fotos de 2026-12-12). Há teste
    // de regressão conferindo o winding de todas as faces.
    let faces: [([f32; 3], [[f32; 3]; 4], usize, i32); 6] = [
        ([0.0, 1.0, 0.0], [[min[0], max[1], min[2]], [min[0], max[1], max[2]], [max[0], max[1], max[2]], [max[0], max[1], min[2]]], 1, 1),
        ([0.0, -1.0, 0.0], [[min[0], min[1], max[2]], [min[0], min[1], min[2]], [max[0], min[1], min[2]], [max[0], min[1], max[2]]], 1, -1),
        ([0.0, 0.0, -1.0], [[max[0], min[1], min[2]], [min[0], min[1], min[2]], [min[0], max[1], min[2]], [max[0], max[1], min[2]]], 2, -1),
        ([0.0, 0.0, 1.0], [[min[0], min[1], max[2]], [max[0], min[1], max[2]], [max[0], max[1], max[2]], [min[0], max[1], max[2]]], 2, 1),
        ([-1.0, 0.0, 0.0], [[min[0], min[1], min[2]], [min[0], min[1], max[2]], [min[0], max[1], max[2]], [min[0], max[1], min[2]]], 0, -1),
        ([1.0, 0.0, 0.0], [[max[0], min[1], max[2]], [max[0], min[1], min[2]], [max[0], max[1], min[2]], [max[0], max[1], max[2]]], 0, 1),
    ];
    // Posição local no chunk para consultar vizinho opaco.
    let (ox, oz) = (cell[0].div_euclid(CHUNK_SIZE) * CHUNK_SIZE, cell[2].div_euclid(CHUNK_SIZE) * CHUNK_SIZE);
    let local = [cell[0] - ox, cell[1], cell[2] - oz];
    // Água corrente ou fonte em degrau compartilha a altura
    // do canto com os outros três voxels, inclusive pelo halo do chunk.
    let water = is_water(id);
    let heights = water.then(|| {
        let mut h = [0.0; 4];
        for dz in 0..=1 {
            for dx in 0..=1 {
                h[dx + 2 * dz] = water_corner(get_local, local, dx as i32, dz as i32);
            }
        }
        h
    });
    // Não mede vetor para faces laterais/fundo, onde a rotação é fixa.
    let top_rotation = if water && !is_water(get_local([local[0],local[1]+1,local[2]])) {
        water_uv_rotation(water_uv_direction(get_local,registry,local,id))
    } else { None };
    for (mut normal, mut corners, axis, sign) in faces {
        // O fundo do olho está encostado no topo da base, não é uma
        // face visível. Evita quads coplanares na junção das duas peças.
        if id==crate::block::FINAL_FRAME_EYE && tile_override==Some(crate::texture::TILE_FINAL_FRAME_EYE)
            && axis==1 && sign<0 {continue;}
        if let Some(h) = heights {
            let mut n = local;
            n[axis] += sign;
            // Uma interface água↔água não tem face renderizável.
            // Quatro cantos compartilhados garantem a mesma borda.
            if is_water(get_local(n)) {
                continue;
            }
            for c in &mut corners {
                if c[1] == max[1] {
                    c[1] = h[c[0] as usize + 2 * c[2] as usize];
                }
            }
            if axis != 1 && corners.iter().all(|c| c[1] == min[1]) {
                continue; // aresta de descida casou com a superfície baixa
            }
            if axis == 1 && sign == 1 {
                let dx = (h[1] + h[3] - h[0] - h[2]) * 0.5;
                let dz = (h[2] + h[3] - h[0] - h[1]) * 0.5;
                let inv = (1.0 + dx * dx + dz * dz).sqrt().recip();
                normal = [-dx * inv, inv, -dz * inv];
            }
        }
        // Face na borda da célula contra vizinho opaco: oculta. Contra
        // o MESMO bloco também: a forma vizinha é idêntica e cobre a
        // face inteira (cacto empilhado sem "prateleira" interna entre
        // segmentos, laje sobre laje, fio encostado em fio) — igual à
        // regra do greedy para vidro com vidro.
        let at_boundary = if sign > 0 { max[axis] >= 1.0 } else { min[axis] <= 0.0 };
        if at_boundary {
            let mut n = local;
            n[axis] += sign;
            let nid = get_local(n);
            // Mesmo fluido na horizontal: só a faixa exposta do
            // desnível desenha (topo próprio acima do topo do
            // vizinho); a parte compartilhada continua interna e
            // níveis iguais não ganham face. Na vertical e contra
            // topo igual/mais alto, nada — como antes.
            if same_fluid(id, nid) {
                if axis != 1 && !is_water(id) {
                    if let (Some(own_top), Some(neighbor_top)) =
                        (fluid_visual_top(id), fluid_visual_top(nid))
                    {
                        if own_top > neighbor_top {
                            push_fluid_step_face(
                                mesh,
                                registry,
                                id,
                                cell,
                                axis,
                                sign,
                                neighbor_top,
                                own_top,
                                light,
                                biome_tint,
                            );
                        }
                    }
                }
                continue;
            }
            // Mesmo ID tem as mesmas caixas. Reaproveite as que já
            // lemos nesta célula: nenhuma alocação extra por face.
            let same_shape_covers = nid == id && seam_boxes.map_or(true, |boxes| {
                boxes.iter().any(|(a,b)| {
                    (if sign > 0 { a[axis] == 0.0 } else { b[axis] == 1.0 })
                        && (0..3).filter(|&i| i != axis).all(|i| a[i] <= min[i] && b[i] >= max[i])
                })
            });
            if same_shape_covers || registry.get(nid).opaque {
                continue;
            }
        }
        let mut tile = tile_override.or_else(||crate::block::pillar_axis_tile(id,axis)).unwrap_or_else(|| def.face_tile(if axis == 1 { sign } else { 0 })) as u32;
        if axis == 0 && sign < 0 && crate::block::cake_bites(id).is_some_and(|n| n > 0) {
            tile = crate::texture::TILE_CAKE_INNER as u32;
        }
        // Frente do pistão/cabeça usa o tile próprio.
        if let Some(t)=crate::dispenser::face_tile(id,axis,sign).or_else(||crate::observer::face_tile(id,axis,sign)){tile=u32::from(t);}
        if let Some((_, facing)) = piston_info(id) {
            let (dx, dz) = crate::block::facing_offset(facing);
            if (axis == 0 && sign == dx && dx != 0) || (axis == 2 && sign == dz && dz != 0) {
                tile = crate::texture::TILE_PISTON_FRONT as u32;
            }
        }
        if water {
            if axis == 1 && sign > 0 { tile |= u32::from(current) << 16; }
            else if current != 0 && axis != 1 && id == crate::block::WATER_FALLING { tile |= 9 << 16; }
            if axis != 1 || (sign > 0 && top_rotation.is_some()) {
                tile |= crate::texture::WATER_FLOW_FACE_FLAG;
            }
        }
        let s = shade(axis, sign);
        let tint = match wire_power(id) {
            Some(power) => {
                let f = 0.30 + 0.70 * power as f32 / 15.0;
                [s * f, s * f * 0.32, s * f * 0.28]
            }
            None => [
                s * biome_tint[0] as f32 / 32.0,
                s * biome_tint[1] as f32 / 32.0,
                s * biome_tint[2] as f32 / 32.0,
            ],
        };
        let transparent = def.alpha < 1.0;
        let (vertices, indices) = if transparent {
            (&mut mesh.transparent_vertices, &mut mesh.transparent_indices)
        } else {
            (&mut mesh.vertices, &mut mesh.indices)
        };
        let base = vertices.len() as u32;
        for (corner_index, corner) in corners.into_iter().enumerate() {
            let uv = if water && axis != 1 {
                // O sprite visto de fora usa U=0 no segundo canto
                // do nosso quad (Java 1.21.1, os quatro lados).
                [if matches!(corner_index, 1|2) {0.0} else {0.5}, (1.0-corner[1])*0.5]
            } else if water && sign > 0 && top_rotation.is_some() {
                rotated_water_uv([corner[0],corner[2]], top_rotation.unwrap())
            } else {
                match axis {
                    1 => [corner[0], corner[2]],
                    0 => [corner[2], 1.0 - corner[1]],
                    _ => [corner[0], 1.0 - corner[1]],
                }
            };
            let uv=crate::block::pillar_grain_uv(id,axis,corner).unwrap_or(uv);
            vertices.push(Vertex {
                position: [
                    cell[0] as f32 + corner[0],
                    cell[1] as f32 + corner[1],
                    cell[2] as f32 + corner[2],
                ],
                normal,
                color: [tint[0], tint[1], tint[2], def.alpha],
                uv,
                tile,
                light,
            });
        }
        indices.extend([0, 1, 2, 0, 2, 3].iter().map(|i| base + i));
    }
}

/// Plano translúcido limitado à abertura da caixa, sem faces
/// laterais e sem colisão. Uma única face por caldeirão no fallback.
fn push_cauldron_water(
    mesh: &mut Mesh,
    registry: &BlockRegistry,
    cell: [i32; 3],
    level: u8,
    light: [f32; 2],
    tint: [u8; 3],
) {
    let def = registry.get(crate::block::WATER);
    let height = [0.0, 6.0 / 16.0, 9.0 / 16.0, 12.0 / 16.0][usize::from(level)];
    let base = mesh.transparent_vertices.len() as u32;
    let color = [tint[0] as f32 / 32.0, tint[1] as f32 / 32.0, tint[2] as f32 / 32.0, def.alpha];
    for [x, z] in [[0.125, 0.125], [0.125, 0.875], [0.875, 0.875], [0.875, 0.125]] {
        mesh.transparent_vertices.push(Vertex {
            position: [cell[0] as f32 + x, cell[1] as f32 + height, cell[2] as f32 + z],
            normal: [0.0, 1.0, 0.0],
            color,
            uv: [x, z],
            tile: def.face_tile(1) as u32,
            light,
        });
    }
    mesh.transparent_indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// Planta cruzada: dois planos diagonais em X dentro da caixa da
/// forma, cada um desenhado dos dois lados (o passe opaco descarta
/// costas, então o verso é um segundo quad com winding invertido).
/// Normal para cima nos dois planos: a planta recebe a luz do topo,
/// sem um lado preto, e o segundo plano leva um tom levemente mais
/// escuro para a silhueta ter volume em vez de parecer um adesivo.
/// UV cheio do sprite (0..1): base do desenho na base da célula.
/// Alpha do bloco é 1 (cutout): quem recorta é o `discard` do shader
/// pelo alpha da textura, com escrita de profundidade — nada de
/// blend sem depth, que sobrepunha os planos quadriculando a planta.
#[allow(clippy::too_many_arguments)]
fn push_pot_cross(mesh:&mut Mesh,cell:[i32;3],tile:u16,light:[f32;2]){
    for (x0,x1) in [(0.26,0.74),(0.74,0.26)]{
        let corners=[[x0,0.3125,0.26],[x1,0.3125,0.74],[x1,0.91,0.74],[x0,0.91,0.26]];
        let uv=[[0.,1.],[1.,1.],[1.,0.],[0.,0.]];
        for reversed in [false,true]{
            let base=mesh.vertices.len()as u32;
            for (c,uv) in corners.into_iter().zip(uv){
                mesh.vertices.push(Vertex{position:[cell[0]as f32+c[0],cell[1]as f32+c[1],cell[2]as f32+c[2]],normal:[0.,1.,0.],color:[1.;4],uv,tile:tile as u32,light});
            }
            if reversed{mesh.indices.extend_from_slice(&[base,base+2,base+1,base,base+3,base+2]);}
            else{mesh.indices.extend_from_slice(&[base,base+1,base+2,base,base+2,base+3]);}
        }
    }
}
fn push_cross_plant(
    mesh: &mut Mesh,
    registry: &BlockRegistry,
    id: BlockId,
    cell: [i32; 3],
    min: [f32; 3],
    max: [f32; 3],
    light: [f32; 2],
    biome_tint: [u8; 3],
) {
    let def = registry.get(id);
    let tile = def.face_tile(0) as u32;
    // Altura da forma, com teto de 0,97: o vento do vertex shader pesa
    // por fract(y) e um topo exatamente em y inteiro (cana de 1,0)
    // ficaria ancorado como se fosse a base.
    let top = max[1].min(0.97);
    let (x0, x1, z0, z1) = (min[0], max[0], min[2], max[2]);
    // (cantos do plano, tom) — diagonais opostas da caixa.
    let planes: [([[f32; 3]; 4], f32); 2] = [
        (
            [
                [x0, 0.0, z0],
                [x1, 0.0, z1],
                [x1, top, z1],
                [x0, top, z0],
            ],
            1.0,
        ),
        (
            [
                [x1, 0.0, z0],
                [x0, 0.0, z1],
                [x0, top, z1],
                [x1, top, z0],
            ],
            0.86,
        ),
    ];
    let uvs: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    for (corners, tone) in planes {
        // Frente e verso: mesmo quad, índices invertidos no verso.
        for reversed in [false, true] {
            let base = mesh.vertices.len() as u32;
            for (corner, uv) in corners.iter().zip(uvs.iter()) {
                mesh.vertices.push(Vertex {
                    position: [
                        cell[0] as f32 + corner[0],
                        cell[1] as f32 + corner[1],
                        cell[2] as f32 + corner[2],
                    ],
                    normal: [0.0, 1.0, 0.0],
                    color: [
                        tone * biome_tint[0] as f32 / 32.0,
                        tone * biome_tint[1] as f32 / 32.0,
                        tone * biome_tint[2] as f32 / 32.0,
                        1.0,
                    ],
                    uv: *uv,
                    tile,
                    light,
                });
            }
            if reversed {
                mesh.indices.extend([0, 2, 1, 0, 3, 2].iter().map(|i| base + i));
            } else {
                mesh.indices.extend([0, 1, 2, 0, 2, 3].iter().map(|i| base + i));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_quad(
    mesh: &mut Mesh,
    registry: &BlockRegistry,
    key: FaceKey,
    axis: usize,
    sign: i32,
    slice: i32,
    i: i32,
    j: i32,
    w: i32,
    h: i32,
    ox: i32,
    oz: i32,
) {
    let u = (axis + 1) % 3;
    let v = (axis + 2) % 3;
    let plane = slice + if sign > 0 { 1 } else { 0 };
    let top_offset = if axis == 1 && sign > 0 && key.id == crate::block::WATER {
        JAVA_WATER_SURFACE - 1.0
    } else { 0.0 };

    let point = |uu: i32, vv: i32| -> [f32; 3] {
        let mut c = [0i32; 3];
        c[axis] = plane;
        c[u] = uu;
        c[v] = vv;
        [
            (c[0] + ox) as f32,
            c[1] as f32 + top_offset,
            (c[2] + oz) as f32,
        ]
    };

    let mut normal = [0f32; 3];
    normal[axis] = sign as f32;

    let def = registry.get(key.id);
    let material = crate::barrel::face_tile(key.id,axis,sign).or_else(||crate::dispenser::face_tile(key.id,axis,sign)).or_else(||crate::observer::face_tile(key.id,axis,sign)).or_else(||crate::block::pillar_axis_tile(key.id,axis)).or_else(||crate::pumpkin::front_tile(key.id,axis,sign)).or_else(|| crate::block::beehive_front_tile(key.id,axis,sign)).or_else(|| crate::block::furnace_front_tile(key.id, axis, sign)).or_else(|| crate::end_city::pillar_tile(key.id, axis)).unwrap_or_else(|| def.face_tile(if axis == 1 { sign } else { 0 }));
    let mut tile = furnace_face_material(material, key.furnace_lit) as u32
        | u32::from(key.current) << 16;
    if axis != 1 && key.id == crate::block::WATER {
        tile |= crate::texture::WATER_FLOW_FACE_FLAG | crate::texture::WATER_FLOW_REPEAT_FLAG;
    }
    let s = shade(axis, sign);
    let light = [light_curve(key.sky), light_curve(key.block)];

    // (u,v) cíclico em relação ao eixo: A,B,C,D já sai com normal +eixo.
    let corners = [
        point(i, j),
        point(i + w, j),
        point(i + w, j + h),
        point(i, j + h),
    ];
    let transparent = def.alpha < 1.0;
    let (vertices, indices) = if transparent {
        (&mut mesh.transparent_vertices, &mut mesh.transparent_indices)
    } else {
        (&mut mesh.vertices, &mut mesh.indices)
    };
    // UV em unidades de bloco, orientado para a textura ficar em pé nas
    // laterais (topo da textura = topo do bloco) e repetir por bloco.
    let (fi, fj, fw, fh) = (i as f32, j as f32, w as f32, h as f32);
    let uvs: [[f32; 2]; 4] = match axis {
        // Topo/fundo: u=x, v=z.
        1 => [[fi, fj], [fi + fw, fj], [fi + fw, fj + fh], [fi, fj + fh]],
        // Leste/oeste: u=y, v=z -> textura horizontal é z, vertical é y.
        0 => [[fj, -fi], [fj, -(fi + fw)], [fj + fh, -(fi + fw)], [fj + fh, -fi]],
        // Norte/sul: u=x, v=y.
        _ => [[fi, -fj], [fi + fw, -fj], [fi + fw, -(fj + fh)], [fi, -(fj + fh)]],
    };
    let base = vertices.len() as u32;
    for (corner, position) in corners.into_iter().enumerate() {
        let b = s * AO_BRIGHTNESS[key.ao[corner] as usize];
        vertices.push(Vertex {
            position,
            normal,
            color: [
                b * key.tint[0] as f32 / 32.0,
                b * key.tint[1] as f32 / 32.0,
                b * key.tint[2] as f32 / 32.0,
                def.alpha,
            ],
            uv:crate::block::pillar_grain_uv(key.id,axis,position).unwrap_or(uvs[corner]),
            tile,
            light,
        });
    }
    // Vira a diagonal do quad quando o AO pede: sem isso a interpolação
    // cria um vinco visível no canto mais escuro.
    let flip = (key.ao[0] as i32 + key.ao[2] as i32) < (key.ao[1] as i32 + key.ao[3] as i32);
    let tris: [u32; 6] = match (sign > 0, flip) {
        (true, false) => [0, 1, 2, 0, 2, 3],
        (true, true) => [1, 2, 3, 1, 3, 0],
        (false, false) => [0, 3, 2, 0, 2, 1],
        (false, true) => [3, 2, 1, 3, 1, 0],
    };
    indices.extend(tris.iter().map(|t| base + t));
}

/// Trilho procedural: quad nas alturas da topologia (frente e verso), tile
/// reto ou de curva com o UV girado para casar com os vizinhos.
/// O tile reto corre norte-sul; o de curva dobra do norte para o
/// leste (canto nordeste) e gira daí.
fn is_native_vine(id:BlockId)->bool{
    #[cfg(feature="qa-vine-native")]
    {crate::vine_native::Vine::from_block(id).is_some()}
    #[cfg(not(feature="qa-vine-native"))]
    {let _=id;false}
}
#[cfg(feature="qa-vine-native")]
fn push_native_vine(mesh:&mut Mesh,cell:[i32;3],v:crate::vine_native::Vine,light:[f32;2],tint:[u8;3]){
    use crate::vine_native::Side;
    let inset=1./32.;let origin=[cell[0]as f32,cell[1]as f32,cell[2]as f32];
    let color=[tint[0]as f32/32.,tint[1]as f32/32.,tint[2]as f32/32.,1.];
    for s in Side::ALL{if !v.has(s){continue;}
        let(off,corners)=match s{
            Side::North=>([0.,0.,1.],[[0.,0.,inset],[0.,1.,inset],[1.,1.,inset],[1.,0.,inset]]),
            Side::South=>([0.,0.,-1.],[[1.,0.,1.-inset],[1.,1.,1.-inset],[0.,1.,1.-inset],[0.,0.,1.-inset]]),
            Side::East=>([-1.,0.,0.],[[1.-inset,0.,0.],[1.-inset,1.,0.],[1.-inset,1.,1.],[1.-inset,0.,1.]]),
            Side::West=>([1.,0.,0.],[[inset,0.,1.],[inset,1.,1.],[inset,1.,0.],[inset,0.,0.]]),
            Side::Up=>([0.,-1.,0.],[[0.,1.-inset,0.],[0.,1.-inset,1.],[1.,1.-inset,1.],[1.,1.-inset,0.]]),
        };
        let base=mesh.vertices.len()as u32;
        for(p,uv)in corners.into_iter().zip([[0.,1.],[0.,0.],[1.,0.],[1.,1.]]){
            mesh.vertices.push(Vertex{position:[origin[0]+p[0],origin[1]+p[1],origin[2]+p[2]],normal:off,color,uv,tile:crate::texture::TILE_VINE as u32,light});
        }
        mesh.indices.extend([0,1,2,0,2,3,0,2,1,0,3,2].into_iter().map(|n|base+n));
    }
}

fn push_ladder(mesh:&mut Mesh,cell:[i32;3],facing:u8,light:[f32;2]) {
    let (a,b)=crate::block::ladder_bounds(facing);
    let (dx,dz)=facing_offset(facing);
    // Lâmina na face externa da caixa de seleção. Ambos os lados
    // usam recorte alfa, sem cubo opaco e sem a face de apoio.
    let corners=if dx!=0 {
        let x=if dx>0{b[0]}else{a[0]};
        [[x,0.,0.],[x,1.,0.],[x,1.,1.],[x,0.,1.]]
    }else{
        let z=if dz>0{b[2]}else{a[2]};
        [[0.,0.,z],[0.,1.,z],[1.,1.,z],[1.,0.,z]]
    };
    let uv=[[0.,1.],[0.,0.],[1.,0.],[1.,1.]];
    let base=mesh.vertices.len() as u32;
    let origin=[cell[0] as f32,cell[1] as f32,cell[2] as f32];
    for (p,uv) in corners.into_iter().zip(uv) {
        mesh.vertices.push(Vertex{
            position:[origin[0]+p[0],origin[1]+p[1],origin[2]+p[2]],
            normal:[dx as f32,0.,dz as f32],color:[1.;4],uv,
            tile:crate::texture::TILE_LADDER as u32,light,
        });
    }
    mesh.indices.extend([0,1,2,0,2,3,0,2,1,0,3,2].into_iter().map(|idx|base+idx));
}

fn push_rail(mesh: &mut Mesh, cell: [i32; 3], shape: RailShape, id: BlockId, light: [f32; 2]) {
    let (tile, turns) = match shape {
        RailShape::NorthSouth => (crate::texture::TILE_RAIL, 0),
        RailShape::EastWest | RailShape::Ascending(2 | 3) => (crate::texture::TILE_RAIL, 1),
        RailShape::Ascending(_) => (crate::texture::TILE_RAIL, 0),
        // Curva NE é o desenho base; SE/SW/NW giram 90° por vez
        // no sentido horário visto de cima.
        RailShape::Curve(corner) => (crate::texture::TILE_RAIL_CORNER, corner as i32),
    };
    let tile = match powered_rail_state(id) {
        Some(false) => crate::texture::TILE_POWERED_RAIL_OFF,
        Some(true) => crate::texture::TILE_POWERED_RAIL_ON,
        None => match crate::block::detector_rail_state(id) {
            Some(false) => crate::texture::TILE_DETECTOR_RAIL_OFF,
            Some(true) => crate::texture::TILE_DETECTOR_RAIL_ON,
            None => match crate::block::activator_rail_state(id) {
                Some(false) => crate::texture::TILE_ACTIVATOR_RAIL_OFF,
                Some(true) => crate::texture::TILE_ACTIVATOR_RAIL_ON,
                None => tile,
            },
        },
    };
    // Cantos do quad vistos de cima, UV base casando com o tile
    // (u = x, v = z; v cresce para o sul como no desenho).
    let corners: [[f32; 3]; 4] = [
        [0.0, crate::block::RAIL_BASE_HEIGHT, 0.0],
        [0.0, crate::block::RAIL_BASE_HEIGHT, 1.0],
        [1.0, crate::block::RAIL_BASE_HEIGHT, 1.0],
        [1.0, crate::block::RAIL_BASE_HEIGHT, 0.0],
    ];
    let mut uvs: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    for _ in 0..turns.rem_euclid(4) {
        for uv in uvs.iter_mut() {
            *uv = [uv[1], 1.0 - uv[0]];
        }
    }
    let normal = if let RailShape::Ascending(high) = shape {
        let (dx, dz) = facing_offset(high);
        let f = std::f32::consts::FRAC_1_SQRT_2;
        [-(dx as f32) * f, f, -(dz as f32) * f]
    } else { [0.0, 1.0, 0.0] };
    for reversed in [false, true] {
        let base = mesh.vertices.len() as u32;
        for (corner, uv) in corners.iter().zip(uvs.iter()) {
            mesh.vertices.push(Vertex {
                position: [
                    cell[0] as f32 + corner[0],
                    cell[1] as f32 + corner[1] + shape.rise_at(corner[0], corner[2]),
                    cell[2] as f32 + corner[2],
                ],
                normal,
                color: [1.0, 1.0, 1.0, 1.0],
                uv: *uv,
                tile: tile as u32,
                light,
            });
        }
        if reversed {
            mesh.indices.extend([0, 2, 1, 0, 3, 2].iter().map(|i| base + i));
        } else {
            mesh.indices.extend([0, 1, 2, 0, 2, 3].iter().map(|i| base + i));
        }
    }
}

#[cfg(test)]
mod furnace_faces_tests {
    use super::*;

    #[test]
    fn snapshot_separa_frentes_acesas_e_apagadas_sem_alterar_inventario() {
        use crate::block::{FURNACE, SMOKER};
        use crate::texture::{TILE_FURNACE, TILE_FURNACE_LIT, TILE_SMOKER_FRONT, TILE_SMOKER_LIT};
        for (id, off, on) in [(FURNACE, TILE_FURNACE, TILE_FURNACE_LIT),
                             (SMOKER, TILE_SMOKER_FRONT, TILE_SMOKER_LIT)] {
            let mut world = crate::world::World::new(0);
            let cp = ChunkPos::new(-1, 0);
            let lit = IVec3::new(-15, 49, 3);
            world.set_block_quiet(lit, id);
            world.set_block_quiet(IVec3::new(-14, 49, 3), id);
            world.set_furnace_lit(lit, true);
            let chunk = world.chunk(cp).unwrap();
            let snap = ChunkSnapshot::capture_world(chunk, &world, None);
            let legacy = ChunkSnapshot::capture(chunk, |p| world.get_block(p), |p| world.get_light(p));
            let mixed = mesh_snapshot_sections_with_models(&snap, &world.registry, None);
            let cold = mesh_snapshot_sections_with_models(&legacy, &world.registry, None);
            let section = (lit.y / SECTION_HEIGHT) as usize;
            let tiles = |mesh: &Mesh, tile| mesh.vertices.iter().filter(|v| v.tile == u32::from(tile)).count();
            assert_eq!(tiles(&cold[section], off), 4, "frentes frias fundidas");
            assert_eq!(tiles(&mixed[section], off), 4);
            assert_eq!(tiles(&mixed[section], on), 4);
            assert!(mixed[section].vertices.iter().filter(|v| v.tile == u32::from(on))
                .all(|v| v.position[0] <= -14.0 && v.normal == [0.0,0.0,-1.0]));
            assert_eq!(tiles(&mesh_inventory_block(id, &world.registry), on), 0);
            assert_eq!(furnace_face_material(off, true), on);
        }
    }
}

#[cfg(feature = "qa-mesh-sections")]
mod section_reuse_probe;
#[cfg(feature = "qa-mesh-sections")]
pub use section_reuse_probe::{OwnedSectionBase, SectionReuseProbe};

#[cfg(test)]
#[test]
fn barrel_open_snapshot_changes_only_local_top_and_restores(){
    use std::collections::HashMap;
    use crate::{barrel::Facing,texture::{TILE_BARREL_TOP,TILE_BARREL_OPEN},vanilla_data::{parse_json,Json},vanilla_model::bake_models,world::World};
    let json=|s:&str|parse_json(s.as_bytes()).unwrap();
    // Fixture geométrica própria, não contém modelo nem textura Mojang.
    let mut models:HashMap<String,Json>=HashMap::new();
    models.insert("block/top_closed".into(),json(r#"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"block/barrel_top","cullface":"up"}}}]}"#));
    models.insert("block/top_open".into(),json(r#"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"block/barrel_top_open","cullface":"up"}}}]}"#));
    let states=HashMap::from([("barrel".into(),json(r#"{"variants":{"facing=up,open=false":{"model":"block/top_closed"},"facing=up,open=true":{"model":"block/top_open"}}}"#))]);
    let mut w=World::new(0);let cp=ChunkPos::new(-1,0);
    let a=IVec3::new(-16,160,0);let b=IVec3::new(-15,160,0);
    for p in [a,b]{w.set_block_quiet(p,Facing(4).id());}
    let bake=bake_models(&states,&models,w.registry.len());
    let capture=|w:&World|ChunkSnapshot::capture_world(w.chunk(cp).unwrap(),w,None);
    let snapshot_closed=capture(&w);
    let pre=mesh_snapshot_sections_with_models(&snapshot_closed,&w.registry,Some(&bake));
    assert!(w.set_open_barrel(Some(a)));
    let snapshot_open=capture(&w);
    assert_eq!(snapshot_open.open_barrel,Some([0,160,0]));
    let now=mesh_snapshot_sections_with_models(&snapshot_open,&w.registry,Some(&bake));
    let count=|mesh:&Mesh,tile:u16|mesh.vertices.iter().filter(|v|v.tile==tile as u32).count();
    let k=(a.y/SECTION_HEIGHT) as usize;
    assert_eq!(count(&pre[k],TILE_BARREL_TOP),8);
    assert_eq!(count(&now[k],TILE_BARREL_TOP),4);
    assert_eq!(count(&now[k],TILE_BARREL_OPEN),4);
    assert!(now[k].vertices.iter().filter(|v|v.tile==TILE_BARREL_OPEN as u32).all(|v|v.position[0]>=-16.&&v.position[0]<=-15.));
    assert_eq!(pre[k].vertices.len(),now[k].vertices.len());
    for i in 0..SECTIONS_PER_CHUNK{if i!=k{assert_eq!(pre[i],now[i]);}}
    assert!(w.set_open_barrel(None));
    let restored=mesh_snapshot_sections_with_models(&capture(&w),&w.registry,Some(&bake));
    assert_eq!(count(&restored[k],TILE_BARREL_TOP),8);assert_eq!(count(&restored[k],TILE_BARREL_OPEN),0);assert_eq!(pre,restored);
    // Snapshot in flight retains former OPEN; publication queue versions
    // invalidate it, and missing models retain the closed greedy path.
    let old=mesh_snapshot_sections_with_models(&snapshot_open,&w.registry,Some(&bake));
    assert_eq!(count(&old[k],TILE_BARREL_OPEN),4);
    let fallback=mesh_snapshot_sections_with_models(&snapshot_open,&w.registry,None);
    assert_eq!(count(&fallback[k],TILE_BARREL_OPEN),0);
    println!("BARREL_OPEN_MESH_OK closed=8 mixed_closed=4 open=4 restored=8 isolated=1 fallback=1 stale_snapshot=1");
}

#[cfg(all(test,feature="qa-composter-mesh"))]
#[test]
fn composter_actual_mesh_snapshot_variants_without_new_ids(){
    use crate::{block::{COMPOSTER,STONE},composter::{PlayerUse},composter_rack::{Rack,SEED},composter_local_catalog as catalog,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE}};
    let mut world=crate::world::World::new(SEED);
    let positions:Vec<_>=(0..9).map(|i|IVec3::new(2+(i%5)*3,150,3+(i/5)*4)).collect();
    for &p in &positions{world.set_block_quiet(p,COMPOSTER);}
    let control=IVec3::new(2,170,12);world.set_block_quiet(control,STONE);
    let mut rack=Rack::default();let reg=ItemRegistry::new();let mut slot=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,64));
    for _ in 0..7{assert!(matches!(rack.use_item(&world,positions[8],&mut slot,&reg,false,false,||0.),PlayerUse::Success{debit:true,..}));}
    for _ in 0..20{rack.tick(&world);}
    for i in 1..8{for _ in 0..i{assert!(matches!(rack.use_item(&world,positions[i],&mut slot,&reg,false,false,||0.),PlayerUse::Success{debit:true,..}));}}
    let cp=ChunkPos::new(0,0);
    let ordinary=ChunkSnapshot::capture_world(world.chunk(cp).unwrap(),&world,None);
    world.qa_composter=Some(rack);
    let snap=ChunkSnapshot::capture_world(world.chunk(cp).unwrap(),&world,None);
    assert_eq!(snap.blocks,ordinary.blocks);assert_eq!(snap.sky_light,ordinary.sky_light);assert_eq!(snap.block_light,ordinary.block_light);
    assert!(ordinary.composter_levels.is_none());assert_eq!(snap.composter_levels.as_ref().unwrap().len(),8);
    let files=catalog::tests::fixture();
    let local=catalog::bake_from_local(1900,2048,|k|files.get(k).cloned()).unwrap();
    let mut model=ModelBake::default();assert!(model.install_composter_catalog(&local));assert!(!model.install_composter_catalog(&local));
    let meshes=mesh_snapshot_sections_with_models(&snap,&world.registry,Some(&model));
    let legacy=mesh_snapshot_sections_with_models(&ordinary,&world.registry,Some(&model));
    let sec=(150/SECTION_HEIGHT)as usize;let ctrl=(170/SECTION_HEIGHT)as usize;
    assert_eq!(meshes[ctrl],legacy[ctrl]);
    let tagged:Vec<_>=meshes[sec].vertices.iter().chain(meshes[sec].transparent_vertices.iter()).filter(|v|v.tile>=1900&&v.tile<=1902).collect();
    assert_eq!(tagged.len(),(5*9+8)*4);
    for (level,p) in positions.iter().enumerate(){
        let in_cell=|v:&&Vertex|v.position[0]>=p.x as f32-0.001&&v.position[0]<=p.x as f32+1.001&&v.position[2]>=p.z as f32-0.001&&v.position[2]<=p.z as f32+1.001;
        let local_vertices:Vec<_>=tagged.iter().copied().filter(in_cell).collect();
        assert_eq!(local_vertices.len(),if level==0{20}else{24});
        let base=local.quads(level as u8).unwrap();
        let fills:Vec<_>=local_vertices.iter().filter(|v|v.tile==1901||v.tile==1902).collect();
        assert_eq!(fills.len(),if level==0{0}else{4});
        if level!=0{
            let q=base.last().unwrap();
            let mut actual:Vec<_>=fills.iter().map(|v|[v.position[0]-p.x as f32,v.position[1]-p.y as f32,v.position[2]-p.z as f32].map(f32::to_bits)).collect();
            let mut expected:Vec<_>=q.corners.iter().map(|v|v.map(f32::to_bits)).collect();actual.sort();expected.sort();assert_eq!(actual,expected);
            assert!(fills.iter().all(|v|v.tile==u32::from(q.tile)));
        }
    }
    // Maturation from level 7 to 8 changes only the ready surface, while
    // world block/light arrays and the ordinary control remain identical.
    let mut r=world.qa_composter.take().unwrap();for _ in 0..20{r.tick(&world);}world.qa_composter=Some(r);
    let later=ChunkSnapshot::capture_world(world.chunk(cp).unwrap(),&world,None);
    assert_eq!(later.blocks,snap.blocks);assert_ne!(later.composter_levels,snap.composter_levels);
    let after=mesh_snapshot_sections_with_models(&later,&world.registry,Some(&model));
    assert_ne!(after[sec],meshes[sec]);assert_eq!(after[ctrl],meshes[ctrl]);
    let before_ready=tagged.iter().filter(|v|v.tile==1902).count();let after_ready=after[sec].vertices.iter().chain(after[sec].transparent_vertices.iter()).filter(|v|v.tile==1902).count();
    assert_eq!((before_ready,after_ready),(4,8));
    // Real owned-section cache must refuse stale geometry even though
    // block IDs, light and section summaries are identical.
    let registry=std::sync::Arc::new(BlockRegistry::new());
    let model=std::sync::Arc::new(model);
    let first=std::sync::Arc::new(snap);let next=std::sync::Arc::new(later);
    let (base,first_mesh)=section_reuse_probe::OwnedSectionBase::build(first.clone(),registry.clone(),Some(model.clone()),1,None);
    assert!(first_mesh.iter().zip(&meshes).all(|(got,expected)|got.as_ref()==Some(expected)));
    let (_,same)=section_reuse_probe::OwnedSectionBase::build(first,registry.clone(),Some(model.clone()),1,Some(&base));
    assert!(same.iter().all(Option::is_none));
    let (_,changed)=section_reuse_probe::OwnedSectionBase::build(next,registry,Some(model),1,Some(&base));
    assert!(changed.iter().zip(&after).all(|(got,expected)|got.as_ref()==Some(expected)));
    println!("COMPOSTER_ACTUAL_MESH_OK levels=9 rendered_faces=53 position_exact=8 ready_tile_changes=1 native_blocks_exact=1 light_exact=1 control_exact=1 cached_same_reuse=1 stale_cache_rebuilt=1 new_ids=0 synthetic_only=1");
}

#[cfg(all(test,feature="qa-composter-common-mesh"))]
#[test]
fn composter_common_native_mesh_empty_to_ready_with_and_without_local_catalog(){
    use crate::{block::COMPOSTER,composter::PlayerUse,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE},texture::*};
    let mut world=crate::world::World::new(73);
    let cp=ChunkPos::new(-2,3);let(ox,oz)=cp.origin();let p=IVec3::new(ox+8,166,oz+8);
    world.set_block_quiet(p,COMPOSTER);let reg=ItemRegistry::new();
    let mut stack=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,64));
    let capture=|w:&crate::world::World|ChunkSnapshot::capture_world(w.chunk(cp).unwrap(),w,None);
    let empty=capture(&world);assert_eq!(empty.composter_levels,Some(vec![]));
    let section=(p.y/SECTION_HEIGHT)as usize;
    let count=|m:&Mesh,tile:u16|m.vertices.iter().chain(m.transparent_vertices.iter()).filter(|v|v.tile==u32::from(tile)
        &&v.position[0]>=p.x as f32-0.001&&v.position[0]<=p.x as f32+1.001&&v.position[1]>=p.y as f32-0.001&&v.position[1]<=p.y as f32+1.001
        &&v.position[2]>=p.z as f32-0.001&&v.position[2]<=p.z as f32+1.001).count();
    let local_files=crate::composter_local_catalog::tests::fixture();
    let catalog=crate::composter_local_catalog::bake_from_local(1900,2048,|k|local_files.get(k).cloned()).unwrap();
    let mut model=ModelBake::default();assert!(model.install_composter_catalog(&catalog));
    let atlas_fallback=mesh_snapshot_sections_with_models(&empty,&world.registry,None);
    assert_eq!(count(&atlas_fallback[section],TILE_COMPOSTER_COMPOST),0);
    let mut first=None;
    for level in 1..=8{
        if level<8{assert!(matches!(world.common_composter_use(p,&mut stack,&reg,false,||0.),PlayerUse::Success{..}));}
        else{for _ in 0..20{world.common_composter_tick(|_|true);}}
        let snap=capture(&world);assert_eq!(snap.composter_levels,Some(vec![([8,166,8],level)]));assert_eq!(snap.blocks,empty.blocks);
        let fallback=mesh_snapshot_sections_with_models(&snap,&world.registry,None);
        let imported=mesh_snapshot_sections_with_models(&snap,&world.registry,Some(&model));
        let surface=if level==8{TILE_COMPOSTER_READY}else{TILE_COMPOSTER_COMPOST};
        assert_eq!(count(&fallback[section],surface),4);
        let ys:Vec<_>=fallback[section].vertices.iter().chain(fallback[section].transparent_vertices.iter())
            .filter(|v|v.tile==u32::from(surface)&&v.position[0]>=p.x as f32&&v.position[0]<=p.x as f32+1.
               &&v.position[2]>=p.z as f32&&v.position[2]<=p.z as f32+1.).map(|v|v.position[1]).collect();
        assert_eq!(ys,vec![p.y as f32+crate::composter_shape::fill_top(level).unwrap();4]);
        assert_eq!(count(&imported[section],if level==8{1902}else{1901}),4);
        if level==7{first=fallback.into_iter().nth(section);}else if level==8{assert_ne!(first.as_ref().unwrap(),&fallback[section]);}
    }
    for level in 0..=8{for q in crate::composter_common::fallback_quads(level){
        let [a,b,c,_]=q.corners;
        let u=std::array::from_fn::<f32,3,_>(|i|b[i]-a[i]);let v=std::array::from_fn::<f32,3,_>(|i|c[i]-a[i]);
        let cross=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
        assert!(cross.into_iter().zip(q.normal).map(|(a,b)|a*b).sum::<f32>()>0.,"bad winding level {level}");
    }}
    println!("COMPOSTER_COMMON_NATIVE_MESH_OK levels=9 fallback=1 local_catalog=1 ready_distinct=1 state_snapshot=1 world_id_unchanged=1 winding=126");
}

#[cfg(all(test,feature="qa-vine-native"))]
#[test]
fn vine_native_fallback_multiface_geometry(){
    let mut mesh=Mesh::default();
    push_native_vine(&mut mesh,[4,9,-2],crate::vine_native::Vine::from_mask(31).unwrap(),[1.,0.],[32;3]);
    assert_eq!(mesh.vertices.len(),20);assert_eq!(mesh.indices.len(),60);
    assert!(mesh.vertices.iter().all(|v|v.tile==crate::texture::TILE_VINE as u32));
    println!("VINE_NATIVE_MESH_OK faces=5 vertices=20 double_sided_indices=60");
}


// Diagnostic only: explain the inherited integration failures without
// changing PartialEq, either capture path, mesh selection, or old tests.
#[cfg(all(test,feature="qa-composter-common-mesh"))]
#[test]
fn inherited_snapshot_composter_authority_diagnostic() {
    use crate::{
        block::{COMPOSTER,GLOWSTONE,GRASS,STONE,WATER},
        composter::PlayerUse,
        dimension::Dimension,
        generation::generate_chunk,
        item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE},
        streaming::{ChunkStreamer,StreamConfig},
        texture::{TILE_COMPOSTER_COMPOST,TILE_COMPOSTER_READY},
        world::World,
    };
    // Compare all snapshot fields except the specifically identified
    // authority field, which each caller checks separately and exactly.
    fn base_fields(a:&ChunkSnapshot,b:&ChunkSnapshot,label:&str) {
        macro_rules! field {
            ($f:ident) => {
                assert!(a.$f==b.$f,"SNAPSHOT_FIELD_DIVERGENCE {label} field={}",stringify!($f));
            }
        }
        field!(pos);field!(tint_seed);field!(blocks);field!(sky_light);
        field!(block_light);field!(summaries);field!(river_columns);
        field!(lit_furnaces);field!(open_barrel);field!(candle_colors);
        field!(cobre_estados);
    }
    fn reference(w:&World,cp:ChunkPos,tint:Option<u64>,resident:bool)->ChunkSnapshot {
        let c=w.chunk(cp).unwrap();
        if resident {
            let mask=resident_mask(cp,|p|w.contains_chunk(p));
            ChunkSnapshot::capture_tinted_resident(c,|p|w.get_block(p),|p|w.get_light(p),tint,
                |p|mask_is_resident(mask,cp,p))
        } else {
            ChunkSnapshot::capture_tinted(c,|p|w.get_block(p),|p|w.get_light(p),tint)
        }
    }
    fn plain(w:&World,cp:ChunkPos,tint:Option<u64>,resident:bool,label:&str)->Vec<Mesh> {
        let mut legacy=reference(w,cp,tint,resident);
        let native=ChunkSnapshot::capture_world(w.chunk(cp).unwrap(),w,tint);
        base_fields(&legacy,&native,label);
        assert!(legacy.composter_levels.is_none(),"legacy scope {label}");
        assert_eq!(native.composter_levels,Some(vec![]),"native authority {label}");
        assert!(legacy!=native,"native authority must remain distinguishable {label}");
        assert!(!native.blocks.contains(&COMPOSTER),"plain fixture contains composter {label}");
        let a=mesh_snapshot_sections(&legacy,&w.registry);
        let b=mesh_snapshot_sections(&native,&w.registry);
        assert!(a==b,"SNAPSHOT_MESH_DIVERGENCE plain {label}");
        // Existing authority-aware metadata refresh, not normalization
        // or a change to the ordinary legacy API.
        legacy.copy_lit_furnaces_from(w);
        assert!(legacy==native,"SNAPSHOT_REFRESH_DIVERGENCE {label}");
        assert!(mesh_snapshot_sections(&legacy,&w.registry)==b,"refresh mesh {label}");
        println!("SNAPSHOT_AUTHORITY_PLAIN_OK {label} all_non_authority_fields=1 none_vs_some_empty=1 mesh_exact=1 resolved_snapshot_exact=1");
        b
    }

    // Exact dot_agua_cpu fixture, all dimensions/ocean and resident-mask
    // states including two neighbours removed and reinserted.
    let cp=ChunkPos::new(-12,-7);
    let mut halo_count=0;
    for dim in [Dimension::Overworld,Dimension::Infernal,Dimension::Final] {
        for ocean in [false,true] {
            let mut w=World::new_dimension(17,dim);
            let chunks:Vec<_>=(-1..=1).flat_map(|x|(-1..=1).map(move|z|cp.offset(x,z))).map(|p|{
                let mut c=Chunk::new(p);
                for z in 0..16 {for x in 0..16 {
                    c.set(x,95,z,if ocean{STONE}else{GRASS});
                    if ocean {for y in 96..=117 {c.set(x,y,z,WATER);}}
                }}
                c.set(0,0,0,STONE);c.set(15,WORLD_HEIGHT-1,15,GLOWSTONE);c
            }).collect();
            w.insert_chunks_batch(chunks);
            let tint=(dim==Dimension::Overworld).then_some(17);
            plain(&w,cp,tint,true,&format!("halo {dim:?} ocean={ocean} resident=full"));halo_count+=1;
            let edge=w.remove_chunk(cp.offset(1,0)).unwrap();
            let corner=w.remove_chunk(cp.offset(-1,1)).unwrap();
            plain(&w,cp,tint,true,&format!("halo {dim:?} ocean={ocean} resident=partial"));halo_count+=1;
            w.insert_chunks_batch(vec![edge,corner]);
            plain(&w,cp,tint,true,&format!("halo {dim:?} ocean={ocean} resident=restored"));halo_count+=1;
        }
    }
    assert_eq!(halo_count,18);

    // Exact cold-river dot_rio_proveniencia fixture and its original
    // flow-bit rendering checks, now reached without editing the test.
    let seed=10972397103727567392;
    let cp=ChunkPos::from_world(-3592,-753);
    let mut w=World::new(seed);
    w.insert_chunks_batch((0..9).map(|i|generate_chunk(seed,cp.offset(i%3-1,i/3-1))).collect());
    let meshes=plain(&w,cp,Some(seed),false,"cold-river");
    let mut moving=0;
    for mesh in &meshes {
        for face in mesh.transparent_vertices.chunks_exact(4) {
            let code=(face[0].tile>>16)&15;
            if code==0 {continue;}
            assert_eq!(face[0].tile&65535,11);
            assert!(face.iter().all(|v|((v.tile>>16)&15)==code));
            if code<=8 {moving+=1;}
        }
        assert!(mesh.vertices.iter().all(|v|(v.tile>>16)==0));
    }
    assert!(moving>0);
    println!("SNAPSHOT_AUTHORITY_COLD_RIVER_OK moving_quads={moving}");

    // Reproduce exact first failing dot_voo_streaming checkpoint in
    // Normal worker-arrival order. The original full replay is retained.
    const FLIGHT:[(i32,i32);8]=[(0,0),(1,0),(2,0),(3,1),(4,2),(5,2),(5,3),(4,4)];
    let seed=61;
    let mut w=World::new(seed);
    let mut stream=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:1,load_budget:8});
    let start=ChunkPos::new(-2,3);
    assert_eq!(stream.prime(&mut w,start,6).len(),169);
    let(mut reached,mut samples)=(false,0usize);
    'flight:for(waypoint,&(dx,dz))in FLIGHT.iter().enumerate(){
        let center=start.offset(dx,dz);
        let ahead=if let Some(&(nx,nz))=FLIGHT.get(waypoint+1){
            center.offset(2*(nx-dx),2*(nz-dz))
        }else{center};
        let frames=if waypoint+1==FLIGHT.len(){48}else{7};
        for step in 0..frames{
            stream.set_focus(ahead);
            let plan=stream.plan(&mut w,center,2);
            assert!(plan.cancelled.is_empty()&&plan.loaded.is_empty());
            if plan.load_requests.is_empty(){continue;}
            let cp=*plan.load_requests.iter().min_by_key(|p|(p.x,p.z)).unwrap();
            let ready:Vec<_>=plan.load_requests.iter().map(|&p|generate_chunk(seed,p)).collect();
            for c in ready {let p=c.pos;assert!(stream.complete_load(p));assert!(w.insert_generated_chunk(c));}
            plain(&w,cp,Some(seed),true,&format!("flight seed={seed} waypoint={waypoint} step={step} cp={cp:?}"));
            samples+=1;
            if cp==ChunkPos::new(5,2){reached=true;break 'flight;}
        }
    }
    assert!(reached&&samples>0,"original streaming checkpoint was not reached");
    println!("SNAPSHOT_AUTHORITY_FLIGHT_OK seed={seed} checkpoint=5,2 samples={samples}");

    // Real common-composter authority control. A bare COMPOSTER block
    // with no positive rows still needs the native level-zero model.
    let mut w=World::new(73);
    let cp=ChunkPos::new(-2,3);let(ox,oz)=cp.origin();
    let p=IVec3::new(ox+8,166,oz+8);
    w.set_block_quiet(p,COMPOSTER);
    let reg=ItemRegistry::new();
    let mut stack=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,64));
    let files=crate::composter_local_catalog::tests::fixture();
    let local=crate::composter_local_catalog::bake_from_local(1900,2048,|k|files.get(k).cloned()).unwrap();
    let mut model=ModelBake::default();assert!(model.install_composter_catalog(&local));
    let section=(p.y/SECTION_HEIGHT)as usize;
    let count=|m:&Mesh,tile:u16|m.vertices.iter().chain(m.transparent_vertices.iter())
        .filter(|v|v.tile==u32::from(tile)&&v.position[0]>=p.x as f32-0.001
            &&v.position[0]<=p.x as f32+1.001&&v.position[1]>=p.y as f32-0.001
            &&v.position[1]<=p.y as f32+1.001&&v.position[2]>=p.z as f32-0.001
            &&v.position[2]<=p.z as f32+1.001).count();
    let initial=ChunkSnapshot::capture_world(w.chunk(cp).unwrap(),&w,None);
    let mut distinct_legacy=0;
    for level in 0..=8u8 {
        if (1..=7).contains(&level){
            assert!(matches!(w.common_composter_use(p,&mut stack,&reg,false,||0.),PlayerUse::Success{debit:true,..}));
        }else if level==8 {for _ in 0..20{w.common_composter_tick(|_|true);}}
        let mut legacy=reference(&w,cp,None,true);
        let native=ChunkSnapshot::capture_world(w.chunk(cp).unwrap(),&w,None);
        base_fields(&legacy,&native,"active-composter");
        assert!(native.blocks==initial.blocks&&legacy.composter_levels.is_none());
        assert_eq!(native.composter_levels,Some(if level==0{vec![]}else{vec![([8,166,8],level)]}));
        assert!(legacy!=native);
        for models in [None,Some(&model)] {
            let old=mesh_snapshot_sections_with_models(&legacy,&w.registry,models);
            let actual=mesh_snapshot_sections_with_models(&native,&w.registry,models);
            if old!=actual {distinct_legacy+=1;}
            let tile=if models.is_some(){if level==8{1902}else{1901}}
                else if level==8{TILE_COMPOSTER_READY}else{TILE_COMPOSTER_COMPOST};
            assert_eq!(count(&actual[section],tile),if level==0{0}else{4});
            if level>0{
                let ys:Vec<_>=actual[section].vertices.iter().chain(actual[section].transparent_vertices.iter())
                    .filter(|v|v.tile==u32::from(tile)&&v.position[0]>=p.x as f32&&v.position[0]<=p.x as f32+1.
                    &&v.position[2]>=p.z as f32&&v.position[2]<=p.z as f32+1.).map(|v|v.position[1]).collect();
                if models.is_none(){assert_eq!(ys,vec![p.y as f32+crate::composter_shape::fill_top(level).unwrap();4]);}
            }
            if level==8 {
                assert_ne!(actual[section],old[section],"legacy missing authority must not resemble ready native state");
                assert_eq!(count(&old[section],tile),0);
            }
        }
        legacy.copy_lit_furnaces_from(&w);
        assert!(legacy==native,"active authority refresh level={level}");
        for models in [None,Some(&model)]{
            assert!(mesh_snapshot_sections_with_models(&legacy,&w.registry,models)==
                    mesh_snapshot_sections_with_models(&native,&w.registry,models));
        }
        let debited=64u32-u32::from(stack.unwrap().count);
        assert_eq!(debited,u32::from(level.min(7)));
    }
    assert!(distinct_legacy>=2);
    println!("SNAPSHOT_AUTHORITY_COMPOSTER_OK levels=9 native_debit=7 fallback=1 local_fixture=1 distinct_legacy_meshes={distinct_legacy} refresh_exact=1");
    println!("SNAPSHOT_AUTHORITY_DIAGNOSTIC_OK halo={halo_count} cold_river={moving} flight_checkpoint=1 native_levels=9 no_product_change=1");
}
