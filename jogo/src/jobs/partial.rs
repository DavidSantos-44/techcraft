//! Caminho QA no worker real, com resposta separada da fila usada pelo App.
use super::{MeshPool, MeshRequest};
use crate::{
    block::BlockRegistry,
    mesh_publication_probe::{Ticket, Work},
    meshing::{ChunkSnapshot, Mesh, OwnedSectionBase},
    occlusion::{connectivity_with_summaries, Connectivity, SECTIONS_PER_CHUNK},
    vanilla_model::ModelBake,
};
use std::sync::{
    mpsc::{channel, Receiver, Sender},
    Arc,
};

pub(super) struct AppPartialJob {
    ticket: Ticket,
    snapshot: Arc<ChunkSnapshot>,
    registry: Arc<BlockRegistry>,
    models: Option<Arc<ModelBake>>,
    base: Option<PartialBase>,
}

pub(super) struct PartialJob {
    job: AppPartialJob,
    response: Sender<PartialResult>,
}

/// Não é possível trocar o ticket de uma base por engano.
#[derive(Clone)]
pub struct PartialBase {
    id: Ticket,
    data: Arc<OwnedSectionBase>,
}

pub struct PartialResult {
    pub ticket: Ticket,
    pub work: Work,
    pub sections: Vec<Option<Mesh>>,
    pub connectivity: [Connectivity; SECTIONS_PER_CHUNK],
    pub quad_count: usize,
    pub next: PartialBase,
    pub worker_elapsed: std::time::Duration,
}

impl MeshPool {
    /// Experimental. Compartilha workers, mas não polui a fila de resultados
    /// completos do App. O chamador limita quantos pedidos QA mantém pendentes.
    pub fn submit_partial(
        &mut self,
        ticket: Ticket,
        snapshot: Arc<ChunkSnapshot>,
        registry: Arc<BlockRegistry>,
        models: Option<Arc<ModelBake>>,
        base: Option<PartialBase>,
    ) -> Option<Receiver<PartialResult>> {
        if ticket.chunk != snapshot.pos {
            return None;
        }
        let (response, result) = channel();
        self.requests
            .as_ref()?
            .send(MeshRequest::Partial(PartialJob {
                job: AppPartialJob { ticket, snapshot, registry, models, base },
                response,
            }))
            .ok()?;
        Some(result)
    }

    /// Mesmo pool, fila e teto em voo do caminho antigo; resposta pela
    /// fila de MeshJobResult normal. Nenhum thread extra para o App.
    pub fn submit_partial_app(
        &mut self, ticket: Ticket, snapshot: ChunkSnapshot,
        registry: Arc<BlockRegistry>, models: Option<Arc<ModelBake>>, base: Option<PartialBase>,
    ) -> bool {
        if snapshot.pos != ticket.chunk { return false; }
        let Some(tx) = &self.requests else { return false };
        if tx.send(MeshRequest::AppPartial(AppPartialJob {
            ticket, snapshot: Arc::new(snapshot), registry, models, base,
        })).is_err() { return false; }
        self.in_flight += 1;
        true
    }
}

impl PartialJob {
    pub(super) fn process(self) {
        let _ = self.response.send(self.job.process());
    }
}

impl AppPartialJob {
    pub(super) fn process(self) -> PartialResult {
        let began = std::time::Instant::now();
        let Self { ticket, snapshot, registry, models, base } = self;
        let base = base.filter(|b| {
            b.id.chunk == ticket.chunk
                && b.id.epoch == ticket.epoch
                && b.id.residency == ticket.residency
                && b.id.seq < ticket.seq
        });
        let connectivity = connectivity_with_summaries(
            &|x, y, z| snapshot.block_local(x, y, z),
            &registry,
            snapshot.section_summaries(),
        );
        let (next, sections) = OwnedSectionBase::build(
            snapshot,
            registry,
            models,
            ticket.epoch,
            base.as_ref().map(|b| b.data.as_ref()),
        );
        let work = if sections.iter().all(Option::is_some) {
            Work::Full
        } else {
            Work::Delta {
                base: base.expect("seção reutilizada sem base").id,
            }
        };
        PartialResult {
            ticket,
            work,
            sections,
            connectivity,
            quad_count: next.total_quads(),
            next: PartialBase { id: ticket, data: Arc::new(next) },
            worker_elapsed: began.elapsed(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{AIR, STONE},
        chunk::ChunkPos,
        math::IVec3,
        mesh_publication_probe::{MeshPublicationProbe, Outcome},
        world::World,
    };
    use std::time::Duration;

    #[test]
    fn mesh_worker_partial_preserva_ordem_conectividade_e_totais() {
        let mut pool = MeshPool::new(2);
        let mut gate = MeshPublicationProbe::<PartialBase>::default();
        let mut world = World::new(68);
        let p = ChunkPos::new(0, 0);
        let capture = |w: &World| ChunkSnapshot::capture_world(w.chunk(p).unwrap(), w, None);
        let registry = Arc::new(world.registry.clone());
        let upper = IVec3::new(8, 16, 8);
        let lower = IVec3::new(8, 15, 8);
        let distant = IVec3::new(8, 80, 8);
        for point in [upper, lower, distant] {
            world.set_block_quiet(point, STONE);
        }
        let first = gate.enter(p);
        let receive =
            |rx: Receiver<PartialResult>| rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let result = receive(
            pool.submit_partial(
                first,
                Arc::new(capture(&world)),
                registry.clone(),
                None,
                None,
            )
            .unwrap(),
        );
        assert_eq!(result.work, Work::Full);
        let mut visible = result
            .sections
            .into_iter()
            .map(Option::unwrap)
            .collect::<Vec<_>>();
        let mut gpu = Some(first);
        assert_eq!(
            gate.publish(first, result.work, None, result.next, || true),
            Outcome::Published
        );

        world.set_block_quiet(upper, AIR);
        let previous = gate.dirty(p).unwrap();
        let (_, data) = gate.base_for(previous, gpu).unwrap();
        let old_rx = pool
            .submit_partial(
                previous,
                Arc::new(capture(&world)),
                registry.clone(),
                None,
                Some(data.clone()),
            )
            .unwrap();
        world.set_block_quiet(lower, AIR);
        let last = gate.dirty(p).unwrap();
        let (_, data) = gate.base_for(last, gpu).unwrap();
        let rx = pool
            .submit_partial(
                last,
                Arc::new(capture(&world)),
                registry.clone(),
                None,
                Some(data.clone()),
            )
            .unwrap();
        pool.submit(last.epoch, last.seq, capture(&world), (*registry).clone());

        let result = receive(rx);
        assert_eq!(result.ticket, last);
        assert_eq!(result.work, Work::Delta { base: first });
        assert_eq!(result.sections.iter().flatten().count(), 2);
        assert_eq!(
            gate.publish(last, result.work, gpu, result.next, || {
                for (slot, replacement) in visible.iter_mut().zip(result.sections) {
                    if let Some(mesh) = replacement {
                        *slot = mesh;
                    }
                }
                gpu = Some(last);
                true
            }),
            Outcome::Published
        );
        let late = receive(old_rx);
        assert_eq!(
            gate.publish(late.ticket, late.work, gpu, late.next, || panic!(
                "late upload"
            )),
            Outcome::Discarded
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let full = loop {
            if let Some(full) = pool.try_recv() {
                break full;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "worker completo indisponível"
            );
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(visible[0].vertices.is_empty() && visible[1].vertices.is_empty());
        assert!(!visible[5].vertices.is_empty());
        assert_eq!(visible, full.sections);
        assert_eq!(result.connectivity, full.connectivity);
        assert_eq!(result.quad_count, full.quad_count);
        assert_eq!(pool.in_flight(), 0);
        let current = gate.dirty(p).unwrap();
        let (_, data) = gate.base_for(current, gpu).unwrap();
        let fallback = receive(
            pool.submit_partial(
                current,
                Arc::new(capture(&world)),
                Arc::new((*registry).clone()),
                None,
                Some(data.clone()),
            )
            .unwrap(),
        );
        assert_eq!(
            fallback.work,
            Work::Full,
            "um registro novo invalida o reuso"
        );
        assert_eq!(
            fallback
                .sections
                .into_iter()
                .map(Option::unwrap)
                .collect::<Vec<_>>(),
            visible
        );
        println!(
            "MESH_PARTIAL_WORKER_OK workers=2 replaced=2 stale=1 full_oracle=1 registry_fallback=1"
        );
    }
}
