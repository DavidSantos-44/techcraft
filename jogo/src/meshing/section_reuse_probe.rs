//! Prova de reuso de seções, sem buffers da GPU.
use super::*;
use std::{cell::Cell, ops::Range, sync::Arc};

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
    snapshot: &ChunkSnapshot, registry: &BlockRegistry, tint: &TintCache,
    models: Option<&ModelBake>, section: usize,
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
        models,
        Some(&snapshot.summaries),
        snapshot.river_columns.as_deref(),
        &snapshot.lit_furnaces, snapshot.open_barrel,
        &snapshot.candle_colors, &snapshot.cobre_estados, #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] snapshot.composter_levels.as_deref(),
    );
    (Reads { blocks: blocks.get(), light: light.get() }, mesh)
}

fn unchanged(
    old: &ChunkSnapshot, next: &ChunkSnapshot, i: usize, record: Reads,
) -> bool {
    let b = record.blocks.padded_indices();
    let l = record.light.padded_indices();
    old.summaries[i] == next.summaries[i]
        && old.blocks[b.clone()] == next.blocks[b]
        && old.sky_light[l.clone()] == next.sky_light[l.clone()]
        && old.block_light[l.clone()] == next.block_light[l]
}

fn same_columns(old: &ChunkSnapshot, next: &ChunkSnapshot) -> bool {
    old.pos == next.pos
        && old.tint_seed == next.tint_seed
        && old.river_columns == next.river_columns
        && old.lit_furnaces == next.lit_furnaces
        && old.open_barrel == next.open_barrel
        && old.candle_colors == next.candle_colors
        && old.cobre_estados == next.cobre_estados
        && { #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh"))] {old.composter_levels==next.composter_levels} #[cfg(not(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime",feature="qa-composter-common-mesh")))] {true} }
}

/// Base sem malhas nem referências a dados do App. O worker empresta os
/// mesmos objetos imutáveis via Arc; até a identidade do registro é cercada.
pub struct OwnedSectionBase {
    snapshot: Arc<ChunkSnapshot>,
    registry: Arc<BlockRegistry>,
    models: Option<Arc<ModelBake>>,
    epoch: u64,
    reads: [Reads; SECTIONS_PER_CHUNK],
    quads: [usize; SECTIONS_PER_CHUNK],
}

impl OwnedSectionBase {
    pub fn build(
        snapshot: Arc<ChunkSnapshot>, registry: Arc<BlockRegistry>,
        models: Option<Arc<ModelBake>>, epoch: u64, base: Option<&Self>,
    ) -> (Self, Vec<Option<Mesh>>) {
        Self::build_impl(snapshot,registry,models,epoch,base,#[cfg(any(test,feature="qa-mesh-ordered-bitset"))] false)
    }
    #[cfg(any(test,feature="qa-mesh-ordered-bitset"))]
    pub(crate) fn build_qa_bitset(snapshot:Arc<ChunkSnapshot>,registry:Arc<BlockRegistry>,models:Option<Arc<ModelBake>>,epoch:u64,base:Option<&Self>)->(Self,Vec<Option<Mesh>>){
        Self::build_impl(snapshot,registry,models,epoch,base,true)
    }
    fn build_impl(
        snapshot: Arc<ChunkSnapshot>, registry: Arc<BlockRegistry>,
        models: Option<Arc<ModelBake>>, epoch: u64, base: Option<&Self>, #[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset:bool,
    ) -> (Self, Vec<Option<Mesh>>) {
        let base = base.filter(|old| {
            old.epoch == epoch && Arc::ptr_eq(&old.registry, &registry)
                && match (&old.models, &models) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                }
                && same_columns(&old.snapshot, &snapshot)
        });
        let tint = TintCache::new(snapshot.tint_seed, snapshot.pos);
        #[cfg(any(test,feature="qa-mesh-ordered-bitset"))] let tint={let mut tint=tint;tint.qa_bitset_faces=qa_bitset;tint};
        let mut changes = Vec::with_capacity(SECTIONS_PER_CHUNK);
        let mut quads = [0; SECTIONS_PER_CHUNK];
        let reads = std::array::from_fn(|i| {
            if let Some(old) = base.filter(|old| unchanged(&old.snapshot, &snapshot, i, old.reads[i])) {
                quads[i] = old.quads[i];
                changes.push(None);
                old.reads[i]
            } else {
                let (reads, mesh) = trace(&snapshot, &registry, &tint, models.as_deref(), i);
                quads[i] = mesh.quad_count();
                changes.push(Some(mesh));
                reads
            }
        });
        (Self { snapshot, registry, models, epoch, reads, quads }, changes)
    }

    #[cfg(test)]
    pub(crate) fn qa_read_ranges(&self)->[(i32,i32,i32,i32);SECTIONS_PER_CHUNK]{
        self.reads.map(|r|(r.blocks.lo,r.blocks.hi,r.light.lo,r.light.hi))
    }
    pub fn total_quads(&self) -> usize {
        self.quads.iter().sum()
    }
}

/// Bancada de equivalência: cada chamada anterior é determinística.
/// Com o resumo da seção e metadados iguais, e todas as células
/// observadas iguais, o mesher repetiria o mesmo fluxo de consultas.
/// Compara faixas exatas, com halo X/Z inteiro; não usa hash ou raio Y fixo.
/// Registro e modelos são emprestados sem mutação. Uma troca de coleção
/// de modelos invalida a prova inteira. Não participa do worker real.
pub struct SectionReuseProbe<'a> {
    previous: &'a ChunkSnapshot,
    registry: &'a BlockRegistry,
    models: Option<&'a ModelBake>,
    epoch: u64,
    reads: [Reads; SECTIONS_PER_CHUNK],
}

impl<'a> SectionReuseProbe<'a> {
    pub fn begin(
        snapshot: &'a ChunkSnapshot, registry: &'a BlockRegistry, epoch: u64,
    ) -> (Self, Vec<Mesh>) {
        Self::begin_with_models(snapshot, registry, epoch, None)
    }

    pub fn begin_with_models(
        snapshot: &'a ChunkSnapshot, registry: &'a BlockRegistry, epoch: u64,
        models: Option<&'a ModelBake>,
    ) -> (Self, Vec<Mesh>) {
        let tint = TintCache::new(snapshot.tint_seed, snapshot.pos);
        let mut meshes = Vec::with_capacity(SECTIONS_PER_CHUNK);
        let reads = std::array::from_fn(|section| {
            let (reads, mesh) = trace(snapshot, registry, &tint, models, section);
            meshes.push(mesh);
            reads
        });
        (Self { previous: snapshot, registry, models, epoch, reads }, meshes)
    }

    /// Some: substituir a malha inteira da seção, mesmo se ficou vazia.
    /// None: manter a saída da chamada aceita anterior da mesma posição.
    pub fn diff(&mut self, next: &'a ChunkSnapshot, epoch: u64) -> Vec<Option<Mesh>> {
        self.diff_with_models(next, epoch, self.models)
    }

    /// Os dois modelos (velho e novo) estão vivos e imutáveis por
    /// empréstimo: identidade do objeto não pode ser reciclada neste escopo.
    pub fn diff_with_models(
        &mut self, next: &'a ChunkSnapshot, epoch: u64, models: Option<&'a ModelBake>,
    ) -> Vec<Option<Mesh>> {
        let old = self.previous;
        let same_models = match (self.models, models) {
            (None, None) => true,
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            _ => false,
        };
        let comparable = same_models && self.epoch == epoch && same_columns(old, next);
        let tint = TintCache::new(next.tint_seed, next.pos);
        let mut changes = Vec::with_capacity(SECTIONS_PER_CHUNK);
        for (i, record) in self.reads.iter_mut().enumerate() {
            if comparable && unchanged(old, next, i, *record) {
                changes.push(None);
            } else {
                let (reads, mesh) = trace(next, self.registry, &tint, models, i);
                *record = reads;
                changes.push(Some(mesh));
            }
        }
        self.previous = next;
        self.models = models;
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
    #[test]
    fn metadados_de_vela_e_cobre_invalidam_reuso_sem_mudar_id(){
        let mut world=World::new(17);
        let cp=ChunkPos::new(0,0);
        let candle=IVec3::new(4,20,4);
        let copper=IVec3::new(8,20,4);
        world.set_block_quiet(candle,crate::vela_corda::candle_block(1,false));
        world.set_block_quiet(copper,crate::cobre::alcapao(false,false,0));
        let a=ChunkSnapshot::capture_world(world.chunk(cp).unwrap(),&world,None);
        world.set_candle_color(candle,Some(crate::dye_palette::DyeColor::Red));
        let b=ChunkSnapshot::capture_world(world.chunk(cp).unwrap(),&world,None);
        crate::cobre::oxidar_um(&mut world,copper).unwrap();
        let c=ChunkSnapshot::capture_world(world.chunk(cp).unwrap(),&world,None);
        assert_eq!(a.blocks,b.blocks);assert_eq!(b.blocks,c.blocks);
        assert_ne!(a.candle_colors,b.candle_colors);
        assert_ne!(b.cobre_estados,c.cobre_estados);
        let(mut probe,first)=SectionReuseProbe::begin(&a,&world.registry,1);
        let candle_ref=mesh_snapshot_sections_with_models(&b,&world.registry,None);
        let copper_ref=mesh_snapshot_sections_with_models(&c,&world.registry,None);
        assert_ne!(first[1],candle_ref[1]);
        assert_ne!(candle_ref[1],copper_ref[1]);
        assert_eq!(probe.diff(&b,1)[1].as_ref(),Some(&candle_ref[1]));
        assert_eq!(probe.diff(&c,1)[1].as_ref(),Some(&copper_ref[1]));
        assert!(probe.diff(&c,1).iter().all(Option::is_none));
        println!("MUSE_REUSE_METADATA_OK candle=1 copper=1 blocks_identical=1 exact=2");
    }
    #[test]
    fn objeto_de_modelo_trocado_nao_herda_a_malha_anterior() {
        use crate::{
            block::WOOD_SLAB_BOTTOM, vanilla_data::parse_json, vanilla_model::bake_models,
        };
        use std::collections::HashMap;
        let mut world = World::new(17);
        let cp = ChunkPos::new(0, 0);
        world.set_block_quiet(IVec3::new(8, 20, 8), WOOD_SLAB_BOTTOM);
        let view = ChunkSnapshot::capture_world(world.chunk(cp).unwrap(), &world, None);
        let state = parse_json(br#"{"variants":{"type=bottom":{"model":"block/qa_panel"}}}"#).unwrap();
        let states = HashMap::from([("oak_slab".to_string(), state)]);
        let make = |y| {
            let text = format!(r#"{{"elements":[{{"from":[0,0,0],"to":[16,{y},16],"faces":{{"up":{{"texture":"block/oak_planks"}}}}}}]}}"#);
            let json = parse_json(text.as_bytes()).unwrap();
            bake_models(&states, &HashMap::from([("block/qa_panel".to_string(), json)]), world.registry.len())
        };
        let (a, b) = (make(5), make(12));
        assert!(a.has_model(WOOD_SLAB_BOTTOM) && b.has_model(WOOD_SLAB_BOTTOM));
        let (mut probe, first) = SectionReuseProbe::begin_with_models(&view, &world.registry, 1, Some(&a));
        assert!(probe.diff(&view, 1).iter().all(Option::is_none));
        let replace_all = |v: Vec<Option<Mesh>>| v.into_iter().map(Option::unwrap).collect::<Vec<_>>();
        let next = replace_all(probe.diff_with_models(&view, 1, Some(&b)));
        assert_ne!(first, next);
        assert_eq!(next, mesh_snapshot_sections_with_models(&view, &world.registry, Some(&b)));
        assert!(probe.diff(&view, 1).iter().all(Option::is_none));
        let fallback = replace_all(probe.diff_with_models(&view, 1, None));
        assert_eq!(fallback, mesh_snapshot_sections_with_models(&view, &world.registry, None));
        assert_ne!(fallback, next);
        assert_eq!(replace_all(probe.diff_with_models(&view, 1, Some(&a))), first);
        println!("MESH_SECTION_MODEL_SWITCH_OK distinct=2 fallback=1 epoch_unchanged=1");
    }

}
