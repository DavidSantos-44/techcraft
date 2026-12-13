//! Uma geometria compartilhada; perfil e snapshot são vistas filtradas.
use crate::graph::{assemble, FilteredChunk, Geometry, GeometryChunk, Snapshot};
use crate::world::{chunk_of, ChunkKey, Edit, Profile, World};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct BuildStats {
    pub geometry_chunks: usize,
    pub edge_chunks: usize,
    pub publications: usize,
    pub waiting: usize,
}
#[derive(Debug)]
struct View {
    profile: Profile,
    filtered: BTreeMap<ChunkKey, Arc<FilteredChunk>>,
    snapshot: Arc<Snapshot>,
}
#[derive(Debug)]
pub struct Navigator {
    geometry: Geometry,
    dirty_geometry: BTreeSet<ChunkKey>,
    dirty_edges: BTreeSet<ChunkKey>,
    revision: u64,
    views: Vec<View>,
    pub last: BuildStats,
}
impl Navigator {
    pub fn new(world: &World, profiles: &[Profile]) -> Self {
        assert!(!profiles.is_empty() && profiles.iter().all(|p| p.valid()));
        let geometry: Geometry = world
            .chunks()
            .map(|k| (k, Arc::new(GeometryChunk::build(world, k, 1))))
            .collect();
        let views = profiles
            .iter()
            .map(|&profile| {
                let filtered = geometry
                    .keys()
                    .filter_map(|&k| Some((k, FilteredChunk::build(world, &geometry, k, profile)?)))
                    .collect();
                let snapshot = Arc::new(assemble(&filtered, world.revision(), profile));
                View {
                    profile,
                    filtered,
                    snapshot,
                }
            })
            .collect();
        Self {
            geometry,
            dirty_geometry: BTreeSet::new(),
            dirty_edges: BTreeSet::new(),
            revision: world.revision(),
            views,
            last: BuildStats::default(),
        }
    }
    pub fn snapshot(&self, profile: usize) -> Arc<Snapshot> {
        Arc::clone(&self.views[profile].snapshot)
    }
    pub fn dirty(&self) -> usize {
        self.dirty_geometry.len() + self.dirty_edges.len()
    }
    pub fn note_edit(&mut self, event: Edit) {
        assert_eq!(
            event.revision,
            self.revision + 1,
            "sequência inválida de edições"
        );
        let c = chunk_of(event.x, event.z);
        self.dirty_geometry.insert(c);
        // Um vínculo de um passo com corpo até 1,6 bloco consulta halo de até 2 colunas.
        for dx in -2..=2 {
            for dz in -2..=2 {
                self.dirty_edges
                    .insert(chunk_of(event.x + dx, event.z + dz));
            }
        }
        self.revision = self.revision.max(event.revision);
    }
    /// Cada unidade de orçamento é um chunk de geometria ou um chunk de arestas
    /// filtrado por todas as vistas. Snapshot anterior permanece inteiro até o lote acabar.
    pub fn flush(&mut self, w: &World, max_chunks: usize) -> BuildStats {
        let mut s = BuildStats::default();
        assert_eq!(
            w.revision(),
            self.revision,
            "evento de edição não encaminhado ao navegador"
        );
        let mut left = max_chunks;
        while left > 0 {
            if let Some(c) = self.dirty_geometry.pop_first() {
                if w.has_chunk(c) {
                    let g = self.geometry.get(&c).map_or(1, |v| v.generation + 1);
                    self.geometry
                        .insert(c, Arc::new(GeometryChunk::build(w, c, g)));
                    s.geometry_chunks += 1;
                }
                left -= 1;
                continue;
            }
            let Some(c) = self.dirty_edges.pop_first() else {
                break;
            };
            if self.geometry.contains_key(&c) {
                for v in &mut self.views {
                    if let Some(new) = FilteredChunk::build(w, &self.geometry, c, v.profile) {
                        v.filtered.insert(c, new);
                    }
                }
                s.edge_chunks += 1;
            }
            left -= 1;
        }
        if self.dirty() == 0
            && self
                .views
                .iter()
                .any(|v| v.snapshot.revision != self.revision)
        {
            for v in &mut self.views {
                v.snapshot = Arc::new(assemble(&v.filtered, self.revision, v.profile));
                s.publications += 1;
            }
        }
        s.waiting = self.dirty();
        self.last = s;
        s
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.geometry.values().map(|g| g.bytes()).sum::<usize>()
            + self
                .views
                .iter()
                .map(|v| {
                    v.snapshot.graph_bytes() + v.filtered.values().map(|c| c.bytes()).sum::<usize>()
                })
                .sum::<usize>()
    }
}
