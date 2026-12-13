use crate::physics::{body_clear, edge_motion, supported, Motion};
use crate::world::{chunk_of, Block, ChunkKey, Profile, Vec3, World};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

static NEXT_SNAPSHOT: AtomicU64 = AtomicU64::new(1);
pub type Canonical = Vec<(SurfaceKey, Vec<(SurfaceKey, Motion, u32)>)>;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
pub struct SurfaceKey {
    pub x: i32,
    pub y2: u16,
    pub z: i32,
}
impl SurfaceKey {
    pub fn feet(self) -> Vec3 {
        Vec3::new(
            self.x as f32 + 0.5,
            self.y2 as f32 * 0.5,
            self.z as f32 + 0.5,
        )
    }
    pub fn chunk(self) -> ChunkKey {
        chunk_of(self.x, self.z)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SurfaceId {
    pub key: SurfaceKey,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub to: usize,
    pub cost: f32,
    pub motion: Motion,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: SurfaceId,
    pub pos: Vec3,
    pub chunk: ChunkKey,
    pub region: u32,
    pub edges: Vec<Edge>,
    pub swim: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Portal {
    pub from: usize,
    pub to: usize,
    pub cost: f32,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: u64,
    pub revision: u64,
    pub nodes: Vec<Node>,
    pub portals: Vec<Portal>,
    pub profile: Profile,
    by_key: BTreeMap<SurfaceKey, usize>,
}
impl Snapshot {
    pub fn exact(&self, k: SurfaceKey) -> Option<usize> {
        self.by_key.get(&k).copied()
    }
    pub fn resolve(&self, id: SurfaceId) -> Option<usize> {
        self.exact(id.key).filter(|&i| self.nodes[i].id == id)
    }
    pub fn at(&self, x: i32, y2: u16, z: i32) -> Option<usize> {
        self.exact(SurfaceKey { x, y2, z })
    }
    pub fn nearest(&self, p: Vec3, radius: f32) -> Option<usize> {
        let r2 = radius * radius;
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                let d = n.pos - p;
                let ds = d.x * d.x + d.y * d.y + d.z * d.z;
                (ds <= r2).then_some((i, ds))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|a| a.0)
    }
    pub fn graph_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.nodes.capacity() * std::mem::size_of::<Node>()
            + self.portals.capacity() * std::mem::size_of::<Portal>()
            + self
                .nodes
                .iter()
                .map(|n| n.edges.capacity() * std::mem::size_of::<Edge>())
                .sum::<usize>()
            + self.by_key.len() * (std::mem::size_of::<SurfaceKey>() + std::mem::size_of::<usize>())
    }
    pub fn chunk_bytes(&self, chunk: ChunkKey) -> usize {
        self.nodes
            .iter()
            .filter(|n| n.chunk == chunk)
            .map(|n| {
                std::mem::size_of::<Node>()
                    + std::mem::size_of::<SurfaceKey>()
                    + std::mem::size_of::<usize>()
                    + n.edges.capacity() * std::mem::size_of::<Edge>()
            })
            .sum::<usize>()
            + self
                .portals
                .iter()
                .filter(|p| self.nodes[p.from].chunk == chunk)
                .count()
                * std::mem::size_of::<Portal>()
    }
    pub fn canonical(&self) -> Canonical {
        self.nodes
            .iter()
            .map(|n| {
                (
                    n.id.key,
                    n.edges
                        .iter()
                        .map(|e| (self.nodes[e.to].id.key, e.motion, e.cost.to_bits()))
                        .collect(),
                )
            })
            .collect()
    }
    // A identidade de execução não entra no trace ou arquivos de resultados.
    fn alloc_id() -> u64 {
        NEXT_SNAPSHOT.fetch_add(1, Ordering::Relaxed)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Candidate {
    key: SurfaceKey,
    water_surface: bool,
    depth: u8,
}

#[derive(Clone, Debug)]
pub(crate) struct GeometryChunk {
    pub generation: u64,
    columns: [Vec<Candidate>; 256],
}
impl GeometryChunk {
    fn col(x: i32, z: i32) -> usize {
        (z.rem_euclid(16) * 16 + x.rem_euclid(16)) as usize
    }
    fn get(&self, x: i32, z: i32) -> &[Candidate] {
        &self.columns[Self::col(x, z)]
    }
    pub fn build(w: &World, chunk: ChunkKey, generation: u64) -> Self {
        let mut this = Self {
            generation,
            columns: std::array::from_fn(|_| Vec::new()),
        };
        for lx in 0..16 {
            for lz in 0..16 {
                let (x, z) = (chunk.0 * 16 + lx, chunk.1 * 16 + lz);
                let col = &mut this.columns[Self::col(x, z)];
                let blocks = w.column_blocks(x, z);
                for (y, &block) in blocks.iter().enumerate() {
                    let above = blocks.get(y + 1).copied().unwrap_or(Block::Air);
                    let (y2, surf) = match block {
                        Block::Solid | Block::Stair
                            if matches!(
                                above,
                                Block::Air | Block::Water | Block::Stair | Block::Slab
                            ) =>
                        {
                            ((y + 1) * 2, false)
                        }
                        Block::Slab => (y * 2 + 1, false),
                        Block::Water if above != Block::Water => ((y + 1) * 2, true),
                        _ => continue,
                    };
                    let key = SurfaceKey {
                        x,
                        y2: y2 as u16,
                        z,
                    };
                    col.push(Candidate {
                        key,
                        water_surface: surf,
                        depth: w.water_depth(key.feet()),
                    });
                }
            }
        }
        this
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self
                .columns
                .iter()
                .map(|c| c.capacity() * std::mem::size_of::<Candidate>())
                .sum::<usize>()
    }
}

pub(crate) type Geometry = BTreeMap<ChunkKey, Arc<GeometryChunk>>;
fn at(geometry: &Geometry, x: i32, z: i32) -> &[Candidate] {
    geometry.get(&chunk_of(x, z)).map_or(&[], |g| g.get(x, z))
}
fn usable(c: Candidate, p: Profile) -> bool {
    if c.water_surface {
        p.swim && c.depth > p.wade
    } else {
        c.depth <= p.wade
    }
}
#[derive(Debug)]
struct RawNode {
    candidate: Candidate,
    edges: Vec<(SurfaceKey, f32, Motion)>,
}
#[derive(Debug)]
pub(crate) struct FilteredChunk {
    generation: u64,
    nodes: Vec<RawNode>,
}

impl FilteredChunk {
    pub fn build(world: &World, geo: &Geometry, key: ChunkKey, p: Profile) -> Option<Arc<Self>> {
        let c = geo.get(&key)?;
        let mut nodes = Vec::new();
        // Eixos, depois diagonais; ordenação canônica independe da ordem de chegada das edições.
        const DXZ: [(i32, i32); 8] = [
            (1, 0),
            (0, 1),
            (-1, 0),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ];
        for &from in c.columns.iter().flatten() {
            let a = from.key.feet();
            if !usable(from, p)
                || !body_clear(world, a, p)
                || (!from.water_surface && !supported(world, a, p))
            {
                continue;
            }
            let mut edges = Vec::new();
            for (dx, dz) in DXZ {
                let (x, z) = (from.key.x + dx, from.key.z + dz);
                for &to in at(geo, x, z) {
                    if !usable(to, p) {
                        continue;
                    }
                    let vert = 0.5 * (i32::from(to.key.y2) - i32::from(from.key.y2)) as f32;
                    if vert > p.jump.max(p.step) + 0.001 || -vert > p.drop + 0.001 {
                        continue;
                    }
                    let b = to.key.feet();
                    if let Some(motion) = edge_motion(world, a, b, p) {
                        let time = (b - a).horizontal_length() / p.speed;
                        let cost = match motion {
                            Motion::Walk => time,
                            Motion::Step => time + 0.08 * vert.abs(),
                            Motion::Drop => time + 0.12 * vert.abs(),
                            Motion::Jump => time + 0.28 + 0.10 * vert.abs(),
                            Motion::Wade => time * p.water_cost,
                            Motion::Swim => time * p.water_cost + 0.06 * vert.abs(),
                        };
                        edges.push((to.key, cost, motion));
                    }
                }
            }
            edges.sort_by_key(|e| e.0);
            nodes.push(RawNode {
                candidate: from,
                edges,
            });
        }
        nodes.sort_by_key(|n| n.candidate.key);
        Some(Arc::new(Self {
            generation: c.generation,
            nodes,
        }))
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.nodes.capacity() * std::mem::size_of::<RawNode>()
            + self
                .nodes
                .iter()
                .map(|n| n.edges.capacity() * std::mem::size_of::<(SurfaceKey, f32, Motion)>())
                .sum::<usize>()
    }
}

pub(crate) fn assemble(
    chunks: &BTreeMap<ChunkKey, Arc<FilteredChunk>>,
    revision: u64,
    profile: Profile,
) -> Snapshot {
    let count = chunks.values().map(|c| c.nodes.len()).sum();
    let mut raw = Vec::with_capacity(count);
    let mut sparse = BTreeMap::new();
    for (&chunk, data) in chunks {
        for node in &data.nodes {
            sparse.insert(node.candidate.key, raw.len());
            raw.push((chunk, data.generation, node));
        }
    }
    // Água funda só entra no snapshot se existe saída dirigida para uma margem executável.
    // Não basta que exista chão no entorno: o edge_motion precisa ter certificado a subida.
    let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); raw.len()];
    let mut accessible: Vec<bool> = raw
        .iter()
        .map(|entry| !entry.2.candidate.water_surface)
        .collect();
    let mut bank = VecDeque::new();
    for (i, (_c, _g, n)) in raw
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.2.candidate.water_surface)
    {
        for (key, _, _) in &n.edges {
            if let Some(&t) = sparse.get(key) {
                if accessible[t] {
                    accessible[i] = true;
                    bank.push_back(i);
                    // A mesma célula só entra na fila uma vez.
                    break;
                }
                reverse[t].push(i);
            }
        }
    }
    while let Some(u) = bank.pop_front() {
        for &v in &reverse[u] {
            if !accessible[v] {
                accessible[v] = true;
                bank.push_back(v);
            }
        }
    }
    let mut by_key = BTreeMap::new();
    let mut nodes = Vec::with_capacity(raw.len());
    for ((chunk, g, n), ok) in raw.iter().zip(&accessible) {
        if !ok {
            continue;
        }
        let key = n.candidate.key;
        by_key.insert(key, nodes.len());
        nodes.push(Node {
            id: SurfaceId {
                key,
                generation: *g,
            },
            pos: key.feet(),
            chunk: *chunk,
            region: 0,
            edges: Vec::new(),
            swim: n.candidate.water_surface,
        });
    }
    for (n, (_, _, r)) in nodes.iter_mut().zip(
        raw.into_iter()
            .zip(accessible)
            .filter_map(|(x, ok)| ok.then_some(x)),
    ) {
        n.edges = r
            .edges
            .iter()
            .filter_map(|&(key, cost, motion)| {
                by_key.get(&key).map(|&to| Edge { to, cost, motion })
            })
            .collect();
    }
    crate::regions::assign(&mut nodes);
    let portals = crate::portals::crossings(&nodes);
    Snapshot {
        id: Snapshot::alloc_id(),
        revision,
        nodes,
        portals,
        profile,
        by_key,
    }
}
