//! Bancada monothread, sem modelos externos ou buffers da GPU.
use super::*;
use std::{cell::Cell, ops::Range};

#[derive(Clone, Copy)]
struct Rows {
    lo: i32,
    hi: i32,
}

impl Rows {
    const EMPTY: Self = Self { lo: WORLD_HEIGHT, hi: 0 };

    #[inline(always)]
    fn observe(rows: &Cell<Self>, [x, y, z]: [i32; 3]) {
        // Fora do volume, get/light devolvem constantes.
        if (0..WORLD_HEIGHT).contains(&y)
            && (-1..=CHUNK_SIZE).contains(&x)
            && (-1..=CHUNK_SIZE).contains(&z)
        {
            let a = rows.get();
            rows.set(Self { lo: a.lo.min(y), hi: a.hi.max(y + 1) });
        }
    }

    fn padded_indices(self) -> Range<usize> {
        if self.lo >= self.hi {
            return 0..0;
        }
        let stride = (PAD * PAD) as usize;
        self.lo as usize * stride..self.hi as usize * stride
    }
}

#[derive(Clone, Copy)]
struct Reads {
    blocks: Rows,
    light: Rows,
}

fn trace(
    snapshot: &ChunkSnapshot, registry: &BlockRegistry, tint: &TintCache, section: usize,
) -> (Reads, Mesh) {
    let blocks = Cell::new(Rows::EMPTY);
    let light = Cell::new(Rows::EMPTY);
    let y0 = section as i32 * SECTION_HEIGHT;
    let mesh = mesh_impl(
        snapshot.pos,
        registry,
        &|c| { Rows::observe(&blocks, c); snapshot.get(c) },
        &|c| { Rows::observe(&light, c); snapshot.light(c) },
        y0,
        y0 + SECTION_HEIGHT,
        tint,
        None,
        Some(&snapshot.summaries),
        snapshot.river_columns.as_deref(),
        &snapshot.lit_furnaces,
    );
    (Reads { blocks: blocks.get(), light: light.get() }, mesh)
}

/// Bancada de equivalência: cada chamada anterior é determinística.
/// Com o resumo da seção e metadados iguais, e todas as células
/// observadas iguais, o mesher repetiria o mesmo fluxo de consultas.
/// Compara faixas exatas, com halo X/Z inteiro; não usa hash ou raio Y fixo.
/// O único modelo é o fallback interno (None), e o registro é emprestado
/// sem mutação por toda a prova. Não participa do worker real.
pub struct SectionReuseProbe<'a> {
    previous: &'a ChunkSnapshot,
    registry: &'a BlockRegistry,
    epoch: u64,
    reads: [Reads; SECTIONS_PER_CHUNK],
}

impl<'a> SectionReuseProbe<'a> {
    pub fn begin(
        snapshot: &'a ChunkSnapshot, registry: &'a BlockRegistry, epoch: u64,
    ) -> (Self, Vec<Mesh>) {
        let tint = TintCache::new(snapshot.tint_seed, snapshot.pos);
        let mut meshes = Vec::with_capacity(SECTIONS_PER_CHUNK);
        let reads = std::array::from_fn(|section| {
            let (reads, mesh) = trace(snapshot, registry, &tint, section);
            meshes.push(mesh);
            reads
        });
        (Self { previous: snapshot, registry, epoch, reads }, meshes)
    }

    /// Some: substituir a malha inteira da seção, mesmo se ficou vazia.
    /// None: manter a saída da chamada aceita anterior da mesma posição.
    pub fn diff(&mut self, next: &'a ChunkSnapshot, epoch: u64) -> Vec<Option<Mesh>> {
        let old = self.previous;
        let comparable = self.epoch == epoch
            && old.pos == next.pos
            && old.tint_seed == next.tint_seed
            && old.river_columns == next.river_columns
            && old.lit_furnaces == next.lit_furnaces;
        let tint = TintCache::new(next.tint_seed, next.pos);
        let mut changes = Vec::with_capacity(SECTIONS_PER_CHUNK);
        for (i, record) in self.reads.iter_mut().enumerate() {
            let b = record.blocks.padded_indices();
            let l = record.light.padded_indices();
            if comparable
                && old.summaries[i] == next.summaries[i]
                && old.blocks[b.clone()] == next.blocks[b]
                && old.sky_light[l.clone()] == next.sky_light[l.clone()]
                && old.block_light[l.clone()] == next.block_light[l]
            {
                changes.push(None);
            } else {
                let (reads, mesh) = trace(next, self.registry, &tint, i);
                *record = reads;
                changes.push(Some(mesh));
            }
        }
        self.previous = next;
        self.epoch = epoch;
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block::STONE, world::World};

    #[test]
    fn invalida_quando_borda_diagonal_luz_e_epoca_mudam() {
        let mut world = World::new(17);
        let cp = ChunkPos::new(0, 0);
        world.set_block_quiet(IVec3::new(15, 15, 15), STONE);
        let a = ChunkSnapshot::capture_world(world.chunk(cp).unwrap(), &world, None);
        let diagonal = IVec3::new(16, 16, 16);
        world.set_block_quiet(diagonal, STONE);
        let b = ChunkSnapshot::capture_world(world.chunk(cp).unwrap(), &world, None);
        let (mut probe, first) = SectionReuseProbe::begin(&a, &world.registry, 1);
        let reference = mesh_snapshot_sections_with_models(&b, &world.registry, None);
        assert_ne!(first[0], reference[0], "AO do canto superior depende da diagonal");
        assert_eq!(probe.diff(&b, 1)[0].as_ref(), Some(&reference[0]));
        let mut light = ChunkSnapshot::capture_world(world.chunk(cp).unwrap(), &world, None);
        let i = ChunkSnapshot::index(15, 16, 15);
        light.block_light[i] = 15;
        let lit_reference = mesh_snapshot_sections_with_models(&light, &world.registry, None);
        assert_ne!(lit_reference[0], reference[0]);
        assert_eq!(probe.diff(&light, 1)[0].as_ref(), Some(&lit_reference[0]));
        assert!(probe.diff(&light, 1).iter().all(Option::is_none));
        assert!(probe.diff(&light, 2).iter().all(Option::is_some));
        println!("MESH_SECTION_GUARDS_OK diagonal=1 blocklight=1 epoch=1");
    }
}
