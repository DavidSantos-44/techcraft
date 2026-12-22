//! Protocolo para publicar malhas parciais. Sem acesso direto à GPU;
//! a thread dona do App decide, envia e só então aceita a base.
use crate::chunk::ChunkPos;
use std::collections::{BTreeMap, VecDeque};

const BASE_CAP: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub chunk: ChunkPos,
    pub epoch: u64,
    pub residency: u64,
    pub seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Full,
    Delta { base: Ticket },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Published,
    Discarded,
    NeedFull,
    UploadFailed,
}

struct Active {
    latest: Ticket,
    accepted: Option<Ticket>,
}

pub struct MeshPublicationProbe<B> {
    epoch: u64,
    serial: u64,
    active: BTreeMap<ChunkPos, Active>,
    bases: VecDeque<(Ticket, B)>,
}

impl<B> Default for MeshPublicationProbe<B> {
    fn default() -> Self {
        Self {
            epoch: 0,
            serial: 0,
            active: BTreeMap::new(),
            bases: VecDeque::new(),
        }
    }
}

impl<B> MeshPublicationProbe<B> {
    fn serial(&mut self) -> u64 {
        self.serial = self.serial.checked_add(1).expect("contador de malhas esgotado");
        self.serial
    }

    /// Entrada ou reinserção: iguais X/Z não identificam a mesma residência.
    pub fn enter(&mut self, chunk: ChunkPos) -> Ticket {
        self.leave(chunk);
        let seq = self.serial();
        let latest = Ticket { chunk, epoch: self.epoch, residency: seq, seq };
        self.active.insert(chunk, Active { latest, accepted: None });
        latest
    }

    pub fn dirty(&mut self, chunk: ChunkPos) -> Option<Ticket> {
        let previous = self.active.get(&chunk)?.latest;
        let next = Ticket { seq: self.serial(), ..previous };
        self.active.get_mut(&chunk).unwrap().latest = next;
        Some(next)
    }

    /// App: reutiliza o número de trabalho e época que já pertencem à
    /// fila real. A primeira sequência da residência é sua identidade.
    pub fn track_request(&mut self, chunk: ChunkPos, epoch: u64, seq: u64) -> Ticket {
        if self.epoch != epoch { self.reset_epoch(epoch); }
        self.serial = self.serial.max(seq);
        let residency = self.active.get(&chunk).map_or(seq, |a| a.latest.residency);
        let latest = Ticket { chunk, epoch, residency, seq };
        if let Some(state) = self.active.get_mut(&chunk) {
            debug_assert!(state.latest.seq <= seq);
            state.latest = latest;
        } else {
            self.active.insert(chunk, Active { latest, accepted: None });
        }
        latest
    }

    pub fn latest(&self, chunk: ChunkPos) -> Option<Ticket> {
        self.active.get(&chunk).map(|state| state.latest)
    }

    pub fn reset_epoch(&mut self, epoch: u64) {
        self.epoch = epoch;
        self.active.clear();
        self.bases.clear();
    }

    pub fn invalidate_base(&mut self, chunk: ChunkPos) {
        if let Some(state) = self.active.get_mut(&chunk) { state.accepted = None; }
        self.bases.retain(|(ticket, _)| ticket.chunk != chunk);
    }

    pub fn leave(&mut self, chunk: ChunkPos) {
        self.active.remove(&chunk);
        self.bases.retain(|(ticket, _)| ticket.chunk != chunk);
    }

    pub fn change_dimension(&mut self) {
        self.epoch = self.epoch.checked_add(1).expect("época de malhas esgotada");
        self.active.clear();
        self.bases.clear();
    }

    /// Um novo dispositivo/recriação dos buffers pode manter a mesma dimensão.
    pub fn lose_buffers(&mut self) {
        for state in self.active.values_mut() {
            state.accepted = None;
        }
        self.bases.clear();
    }

    pub fn cached_bases(&self) -> usize {
        self.bases.len()
    }

    fn present(&self, base: Ticket) -> bool {
        self.bases.iter().any(|(ticket, _)| *ticket == base)
    }

    /// O worker só recebe a base publicada, nunca o resultado recém-chegado.
    /// `gpu` é a identidade do conjunto completo que o renderer de fato possui.
    pub fn base_for(&self, target: Ticket, gpu: Option<Ticket>) -> Option<(Ticket, &B)> {
        let active = self.active.get(&target.chunk)?;
        let base = active.accepted?;
        if active.latest != target || gpu != Some(base) || base.seq >= target.seq {
            return None;
        }
        self.bases.iter().find(|(ticket, _)| *ticket == base).map(|(_, b)| (base, b))
    }

    /// Use imediatamente antes de enviar; a base pode ter mudado enquanto
    /// o trabalho esperava orçamento. Só `true` publica a nova versão inteira.
    /// Se o envio falhar, a base é invalidada mesmo se ainda houver buffers.
    pub fn publish(
        &mut self, target: Ticket, work: Work, gpu: Option<Ticket>, snapshot: B,
        upload: impl FnOnce() -> bool,
    ) -> Outcome {
        let Some(active) = self.active.get(&target.chunk) else {
            return Outcome::Discarded;
        };
        if active.latest != target || (active.accepted == Some(target) && gpu == Some(target)) {
            return Outcome::Discarded;
        }
        if let Work::Delta { base } = work {
            if active.accepted != Some(base) || gpu != Some(base) || !self.present(base) {
                return Outcome::NeedFull;
            }
        }
        self.bases.retain(|(ticket, _)| ticket.chunk != target.chunk);
        let active = self.active.get_mut(&target.chunk).unwrap();
        if !upload() {
            active.accepted = None;
            return Outcome::UploadFailed;
        }
        active.accepted = Some(target);
        self.bases.push_back((target, snapshot));
        if self.bases.len() > BASE_CAP {
            self.bases.pop_front();
        }
        Outcome::Published
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_publicacao_resultado_atrasado_nao_troca_base_confirmada() {
        let mut gate = MeshPublicationProbe::default();
        let chunk = ChunkPos::new(-1, 2);
        let mut gpu = None;
        let a = gate.enter(chunk);
        assert!(gate.base_for(a, gpu).is_none());
        assert_eq!(gate.publish(a, Work::Full, gpu, [1, 1], || {
            gpu = Some(a);
            true
        }), Outcome::Published);
        let b = gate.dirty(chunk).unwrap();
        let c = gate.dirty(chunk).unwrap();
        assert_eq!(gate.base_for(c, gpu), Some((a, &[1, 1])));
        assert_eq!(gate.publish(b, Work::Delta { base: a }, gpu, [2, 1], || {
            panic!("resultado antigo alcançou o envio")
        }), Outcome::Discarded);
        let mut buffers = [1, 1];
        assert_eq!(gate.publish(c, Work::Delta { base: a }, gpu, [3, 1], || {
            buffers[0] = 3;
            gpu = Some(c);
            true
        }), Outcome::Published);
        assert_eq!(buffers, [3, 1]);
        assert_eq!(gate.publish(a, Work::Full, gpu, [1, 1], || panic!("GPU retrocedeu")),
            Outcome::Discarded);
        let d = gate.dirty(chunk).unwrap();
        assert_eq!(gate.base_for(d, gpu), Some((c, &[3, 1])));
        assert_eq!(gate.publish(d, Work::Delta { base: a }, gpu, [3, 4], || {
            panic!("patch com base de outra versão")
        }), Outcome::NeedFull);
        let visible = gpu;
        assert_eq!(gate.publish(d, Work::Delta { base: c }, visible, [3, 4], || false),
            Outcome::UploadFailed);
        assert!(gate.base_for(d, visible).is_none());
        assert_eq!(gate.publish(d, Work::Delta { base: c }, visible, [3, 4], || {
            panic!("base após falha parcial")
        }), Outcome::NeedFull);
        assert_eq!(gate.publish(d, Work::Full, visible, [3, 4], || {
            gpu = Some(d);
            true
        }), Outcome::Published);
        assert_eq!(gate.publish(d, Work::Full, gpu, [3, 4], || panic!("resultado duplicado")),
            Outcome::Discarded);
        println!("MESH_PUBLISH_ORDER_OK late=1 wrong_base=1 failed_upload=1 duplicate=1");
    }

    #[test]
    fn mesh_publicacao_reinsercao_dimensao_e_perda_de_gpu() {
        let chunk = ChunkPos::new(2, -3);
        let mut gate = MeshPublicationProbe::default();
        let first = gate.enter(chunk);
        assert_eq!(gate.publish(first, Work::Full, None, 1, || true), Outcome::Published);
        let before_leave = gate.dirty(chunk).unwrap();
        gate.leave(chunk);
        assert!(gate.dirty(chunk).is_none());
        let reloaded = gate.enter(chunk);
        assert_ne!(reloaded.residency, first.residency);
        assert_eq!(gate.publish(before_leave, Work::Delta { base: first }, Some(first), 2, || true),
            Outcome::Discarded);
        assert_eq!(gate.publish(reloaded, Work::Full, None, 3, || true), Outcome::Published);
        let before_loss = gate.dirty(chunk).unwrap();
        gate.lose_buffers();
        assert_eq!(gate.publish(before_loss, Work::Delta { base: reloaded }, None, 4, || true),
            Outcome::NeedFull);
        assert_eq!(gate.publish(before_loss, Work::Full, None, 4, || true), Outcome::Published);
        let before_dimension = gate.dirty(chunk).unwrap();
        gate.change_dimension();
        let after_dimension = gate.enter(chunk);
        assert_ne!(before_dimension.epoch, after_dimension.epoch);
        assert_eq!(gate.publish(before_dimension, Work::Full, None, 5, || true),
            Outcome::Discarded);
        assert_eq!(gate.cached_bases(), 0);
        println!("MESH_PUBLISH_WORLD_OK unload=1 device=1 dimension=1");
    }

    #[test]
    fn mesh_publicacao_aplica_delta_real_vazio_sem_ressuscitar_bloco() {
        use crate::{
            block::{AIR, STONE},
            math::IVec3,
            meshing::{mesh_snapshot_sections_with_models, ChunkSnapshot, SectionReuseProbe},
            world::World,
        };
        let mut world = World::new(83);
        let chunk = ChunkPos::new(0, 0);
        let lower = IVec3::new(8, 15, 8);
        let upper = IVec3::new(8, 16, 8);
        let capture = |world: &World| ChunkSnapshot::capture_world(
            world.chunk(chunk).unwrap(), world, None,
        );
        world.set_block_quiet(lower, STONE);
        world.set_block_quiet(upper, STONE);
        let filled = capture(&world);
        world.set_block_quiet(lower, AIR);
        let half = capture(&world);
        world.set_block_quiet(upper, AIR);
        let empty = capture(&world);
        let mut gate = MeshPublicationProbe::default();
        let first = gate.enter(chunk);
        let (mut early, full) = SectionReuseProbe::begin(&filled, &world.registry, first.epoch);
        let (mut late, _) = SectionReuseProbe::begin(&filled, &world.registry, first.epoch);
        let mut presented = Vec::new();
        assert_eq!(gate.publish(first, Work::Full, None, &filled, || {
            presented = full;
            true
        }), Outcome::Published);
        assert!(!presented[0].is_empty() && !presented[1].is_empty());

        let old = gate.dirty(chunk).unwrap();
        let olds = early.diff(&half, old.epoch);
        let current = gate.dirty(chunk).unwrap();
        let patch = late.diff(&empty, current.epoch);
        assert!(patch[0].as_ref().is_some_and(|mesh| mesh.is_empty()));
        assert!(patch[1].as_ref().is_some_and(|mesh| mesh.is_empty()));
        assert!(patch[2..].iter().all(Option::is_none));
        assert_eq!(gate.publish(current, Work::Delta { base: first }, Some(first), &empty, || {
            for (section, replacement) in presented.iter_mut().zip(patch) {
                if let Some(mesh) = replacement { *section = mesh; }
            }
            true
        }), Outcome::Published);
        assert_eq!(presented, mesh_snapshot_sections_with_models(&empty, &world.registry, None));
        assert_eq!(gate.publish(old, Work::Delta { base: first }, Some(current), &half, || {
            for (section, replacement) in presented.iter_mut().zip(olds) {
                if let Some(mesh) = replacement { *section = mesh; }
            }
            true
        }), Outcome::Discarded);
        assert!(presented.iter().all(|mesh| mesh.is_empty()));
        let next = gate.dirty(chunk).unwrap();
        let (base, snapshot) = gate.base_for(next, Some(current)).unwrap();
        assert_eq!(base, current);
        assert!(std::ptr::eq(*snapshot, &empty));
        println!("MESH_PUBLISH_EMPTY_OK replaced=2 stale=1 full_equivalent=1");
    }

    #[test]
    fn mesh_publicacao_limite_de_memoria_e_retorno_completo() {
        let mut gate = MeshPublicationProbe::default();
        let chunk = ChunkPos::new(0, 0);
        let first = gate.enter(chunk);
        assert_eq!(gate.publish(first, Work::Full, None, 0, || true), Outcome::Published);
        let pending = gate.dirty(chunk).unwrap();
        assert_eq!(gate.base_for(pending, Some(first)), Some((first, &0)));
        for i in 1..=32 {
            let ticket = gate.enter(ChunkPos::new(i, 0));
            assert_eq!(gate.publish(ticket, Work::Full, None, i, || true), Outcome::Published);
            assert!(gate.cached_bases() <= 16);
        }
        assert_eq!(gate.cached_bases(), 16);
        assert!(gate.base_for(pending, Some(first)).is_none());
        assert_eq!(gate.publish(pending, Work::Delta { base: first }, Some(first), 99, || true),
            Outcome::NeedFull);
        assert_eq!(gate.publish(pending, Work::Full, Some(first), 99, || true), Outcome::Published);
        assert_eq!(gate.cached_bases(), 16);
        let next = gate.dirty(chunk).unwrap();
        assert_eq!(gate.base_for(next, Some(pending)), Some((pending, &99)));
        println!("MESH_PUBLISH_CAP_OK cap=16 evicted=17 fallback=1");
    }
}
