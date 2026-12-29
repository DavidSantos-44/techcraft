//! Threads de trabalho para geração de chunks.
//!
//! Gerar um chunk (terreno + cavernas + minérios + luz) é o trabalho mais
//! pesado do streaming; na thread principal ele vira engasgo ao voar.
//! Aqui um pool pequeno de threads gera chunks em paralelo e devolve o
//! resultado por canal — a thread principal só insere no mundo e sobe a
//! mesh para a GPU, com orçamento por frame.
//!
//! Segurança do desenho: a geração é função pura de (seed, posição), não
//! toca no mundo nem na GPU, então não há sincronização além dos canais.
//! O meshing segue o mesmo desenho atrás de um snapshot do chunk com
//! borda (`meshing::ChunkSnapshot`): a thread principal copia, a de
//! trabalho gera mesh por seção + conectividade, e o upload para a GPU
//! entra com orçamento por frame.
//!
//! O pool tem teto de trabalhos em voo controlado por quem chama
//! (`in_flight`), para a fila não crescer sem limite voando rápido.

use std::sync::{mpsc::{channel, Receiver, Sender}, Arc};
use std::thread::JoinHandle;

use crate::chunk::{Chunk, ChunkPos};
use crate::dimension::Dimension;
use crate::end_city_scene::EndCityWorkerPlan;

pub struct GenerationPool {
    requests: Option<Sender<(Dimension, u64, ChunkPos)>>,
    /// Resultado etiquetado com dimensão+seed do pedido: chunk gerado
    /// para a dimensão anterior nunca entra na atual após uma viagem.
    results: Receiver<(Dimension, u64, Chunk)>,
    in_flight: usize,
    workers: Vec<JoinHandle<()>>,
}

impl GenerationPool {
    #[cfg(any(feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-app"))]
    pub(crate) fn dormant_map_readonly()->Self{let(tx,results)=channel();drop(tx);Self{requests:None,results,in_flight:0,workers:Vec::new()}}
    #[cfg(any(feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-app"))]
    pub(crate) fn is_dormant_map_readonly(&self)->bool{self.requests.is_none()&&self.in_flight==0&&self.workers.is_empty()}

    /// Pool com `workers` threads (limitado a 1–8). Para o Ryzen 5 5600H
    /// do David (6 núcleos/12 threads), 4 deixa folga para o jogo e o SO.
    pub fn new(workers: usize) -> Self {
        Self::with_profile(workers, None)
    }

    /// Só para uma sessão descartável de QA. O plano é fixo durante a
    /// vida do pool, para não misturar respostas de dois perfis na fila.
    pub fn with_end_city_preview(workers: usize, plan: Arc<EndCityWorkerPlan>) -> Self {
        Self::with_profile(workers, Some(plan))
    }

    fn with_profile(workers: usize, city_plan: Option<Arc<EndCityWorkerPlan>>) -> Self {
        let workers = workers.clamp(1, 8);
        let (req_tx, req_rx) = channel::<(Dimension, u64, ChunkPos)>();
        let (res_tx, res_rx) = channel::<(Dimension, u64, Chunk)>();
        // Receiver compartilhado entre workers via Mutex: cada pedido é
        // pego por um worker só. A contenção é mínima (pedidos são raros
        // comparados ao custo de gerar um chunk).
        let req_rx = std::sync::Arc::new(std::sync::Mutex::new(req_rx));
        let mut handles = Vec::new();
        for i in 0..workers {
            let req_rx = req_rx.clone();
            let res_tx = res_tx.clone();
            let city_plan = city_plan.clone();
            handles.push(
                std::thread::Builder::new()
                    .name(format!("geracao-chunks-{i}"))
                    .spawn(move || loop {
                        let job = {
                            let rx = req_rx.lock().expect("mutex da fila de geração");
                            rx.recv()
                        };
                        match job {
                            Ok((dimension, seed, pos)) => {
                                let chunk = EndCityWorkerPlan::generate_for(city_plan.as_deref(), dimension, seed, pos);
                                if res_tx.send((dimension, seed, chunk)).is_err() {
                                    break; // jogo fechando
                                }
                            }
                            Err(_) => break, // canal fechado: encerrar
                        }
                    })
                    .expect("criar thread de geração"),
            );
        }
        Self { requests: Some(req_tx), results: res_rx, in_flight: 0, workers: handles }
    }

    /// Pool dimensionado pela máquina: metade dos núcleos lógicos,
    /// entre 1 e 4 — gerar chunk não pode roubar a thread do jogo.
    pub fn for_this_machine() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        Self::new((cores / 3).clamp(1, 4))
    }

    pub fn worker_count(&self) -> usize {
        self.workers.len()
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    /// Pede a geração de um chunk. Quem chama controla o teto olhando
    /// `in_flight()` antes (orçamento de trabalhos simultâneos).
    pub fn submit(&mut self, seed: u64, pos: ChunkPos) {
        self.submit_dimension(Dimension::Overworld, seed, pos);
    }

    /// Pede a geração de um chunk da dimensão dada (seed já derivada).
    pub fn submit_dimension(&mut self, dimension: Dimension, seed: u64, pos: ChunkPos) {
        if let Some(tx) = &self.requests {
            if tx.send((dimension, seed, pos)).is_ok() {
                self.in_flight += 1;
            }
        }
    }

    /// Pega um chunk pronto etiquetado (dimensão, seed derivada, chunk),
    /// sem bloquear. `None` = nenhum terminou ainda. Quem chama descarta
    /// etiqueta diferente da dimensão/seed atual.
    pub fn try_recv(&mut self) -> Option<(Dimension, u64, Chunk)> {
        match self.results.try_recv() {
            Ok(chunk) => {
                self.in_flight = self.in_flight.saturating_sub(1);
                Some(chunk)
            }
            Err(_) => None,
        }
    }
}

impl Drop for GenerationPool {
    fn drop(&mut self) {
        // Fecha o canal de pedidos: os workers acordam, veem o canal
        // fechado e terminam; depois esperamos todos para não deixar
        // thread órfã segurando o processo.
        self.requests.take();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

// ---- meshing em threads ----

use crate::block::BlockRegistry;
use crate::meshing::{mesh_snapshot_sections, ChunkSnapshot, Mesh};
use crate::occlusion::{connectivity_with_summaries, Connectivity, SECTIONS_PER_CHUNK};

/// Resultado de um trabalho de meshing: mesh por seção + conectividade
/// para o occlusion culling, tudo calculado do mesmo snapshot.
pub struct MeshJobResult {
    pub pos: ChunkPos,
    /// Época do streaming (sobe a cada troca de dimensão/load): mesh da
    /// época anterior é descartada mesmo se posição/sequência coincidirem.
    pub epoch: u64,
    /// Sequência do pedido; resultado com sequência velha (o chunk foi
    /// editado de novo enquanto a thread trabalhava) é descartado por
    /// quem chama — é o cancelamento de pedido obsoleto.
    pub seq: u64,
    pub sections: Vec<Mesh>,
    pub connectivity: [Connectivity; SECTIONS_PER_CHUNK],
    pub quad_count: usize,
    #[cfg(feature = "qa-mesh-sections")]
    pub partial: Option<PartialResult>,
    #[cfg(feature = "qa-mesh-sections")]
    pub worker_elapsed: std::time::Duration,
}

struct MeshJob {
    epoch: u64,
    seq: u64,
    snapshot: ChunkSnapshot,
    registry: BlockRegistry,
}

enum MeshRequest {
    Full(MeshJob),
    #[cfg(feature = "qa-mesh-sections")]
    Partial(partial::PartialJob),
    #[cfg(feature = "qa-mesh-sections")]
    AppPartial(partial::AppPartialJob),
}

#[cfg(feature = "qa-mesh-sections")]
mod partial;
#[cfg(feature = "qa-mesh-sections")]
pub use partial::{PartialBase, PartialResult};

/// Pool de threads de meshing, irmão do de geração. O trabalho é função
/// pura do snapshot (blocos + luz com borda), então não toca no mundo
/// nem na GPU: a thread principal copia o snapshot, pede, e depois só
/// sobe os buffers prontos com orçamento de upload por frame.
pub struct MeshPool {
    requests: Option<Sender<MeshRequest>>,
    results: Receiver<MeshJobResult>,
    in_flight: usize,
    workers: Vec<JoinHandle<()>>,
}

impl MeshPool {
    #[cfg(any(feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-app"))]
    pub(crate) fn dormant_map_readonly()->Self{let(tx,results)=channel();drop(tx);Self{requests:None,results,in_flight:0,workers:Vec::new()}}
    #[cfg(any(feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft",feature="qa-cartography-table-native-app"))]
    pub(crate) fn is_dormant_map_readonly(&self)->bool{self.requests.is_none()&&self.in_flight==0&&self.workers.is_empty()}

    pub fn new(workers:usize)->Self{
        Self::new_impl(workers, #[cfg(test)] false, #[cfg(all(not(test),feature="qa-mesh-ordered-bitset"))] crate::launch_root::authenticated_mesh_bitset_scope())
    }
    #[cfg(test)]
    pub(crate) fn new_qa_bitset(workers:usize)->Self{Self::new_impl(workers,true)}
    fn new_impl(workers: usize, #[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset:bool) -> Self {
        let workers = workers.clamp(1, 8);
        let (req_tx, req_rx) = channel::<MeshRequest>();
        let (res_tx, res_rx) = channel::<MeshJobResult>();
        let req_rx = std::sync::Arc::new(std::sync::Mutex::new(req_rx));
        let mut handles = Vec::new();
        for i in 0..workers {
            let req_rx = req_rx.clone();
            let res_tx = res_tx.clone();
            handles.push(
                std::thread::Builder::new()
                    .name(format!("meshing-chunks-{i}"))
                    .spawn(move || loop {
                        let job = {
                            let rx = req_rx.lock().expect("mutex da fila de meshing");
                            rx.recv()
                        };
                        match job {
                            Ok(MeshRequest::Full(job)) => {
                                #[cfg(feature = "qa-mesh-sections")]
                                let began=std::time::Instant::now();
                                #[cfg(all(test,not(feature="qa-mesh-ordered-bitset")))]
                                let sections=if qa_bitset{crate::meshing::qa_mesh_snapshot_sections_bitset(&job.snapshot,&job.registry,true,false).0}
                                    else{mesh_snapshot_sections(&job.snapshot,&job.registry)};
                                #[cfg(feature="qa-mesh-ordered-bitset")]
                                let sections=if qa_bitset{crate::meshing::mesh_snapshot_sections_bitset_runtime(&job.snapshot,&job.registry)}
                                    else{mesh_snapshot_sections(&job.snapshot,&job.registry)};
                                #[cfg(not(any(test,feature="qa-mesh-ordered-bitset")))]
                                let sections =
                                    mesh_snapshot_sections(&job.snapshot, &job.registry);
                                let connectivity = connectivity_with_summaries(
                                    &|x, y, z| job.snapshot.block_local(x, y, z),
                                    &job.registry,
                                    job.snapshot.section_summaries(),
                                );
                                let quad_count =
                                    sections.iter().map(|m| m.quad_count()).sum();
                                let result = MeshJobResult {
                                    pos: job.snapshot.pos,
                                    epoch: job.epoch,
                                    seq: job.seq,
                                    sections,
                                    connectivity,
                                    quad_count,
                                    #[cfg(feature = "qa-mesh-sections")]
                                    partial: None,
                                    #[cfg(feature = "qa-mesh-sections")]
                                    worker_elapsed: began.elapsed(),
                                };
                                if res_tx.send(result).is_err() {
                                    break;
                                }
                            }
                            #[cfg(feature = "qa-mesh-sections")]
                            Ok(MeshRequest::Partial(job)) => job.process(#[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset),
                            #[cfg(feature = "qa-mesh-sections")]
                            Ok(MeshRequest::AppPartial(job)) => {
                                let partial = job.process(#[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset);
                                let result = MeshJobResult {
                                    pos: partial.ticket.chunk,
                                    epoch: partial.ticket.epoch,
                                    seq: partial.ticket.seq,
                                    sections: Vec::new(),
                                    connectivity: partial.connectivity,
                                    quad_count: partial.quad_count,
                                    worker_elapsed: partial.worker_elapsed,
                                    partial: Some(partial),
                                };
                                if res_tx.send(result).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    })
                    .expect("criar thread de meshing"),
            );
        }
        Self { requests: Some(req_tx), results: res_rx, in_flight: 0, workers: handles }
    }

    pub fn worker_count(&self) -> usize {
        self.workers.len()
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    pub fn submit(
        &mut self,
        epoch: u64,
        seq: u64,
        snapshot: ChunkSnapshot,
        registry: BlockRegistry,
    ) {
        if let Some(tx) = &self.requests {
            if tx.send(MeshRequest::Full(MeshJob { epoch, seq, snapshot, registry })).is_ok() {
                self.in_flight += 1;
            }
        }
    }

    /// Pega um resultado pronto, sem bloquear.
    pub fn try_recv(&mut self) -> Option<MeshJobResult> {
        match self.results.try_recv() {
            Ok(result) => {
                self.in_flight = self.in_flight.saturating_sub(1);
                Some(result)
            }
            Err(_) => None,
        }
    }
}

impl Drop for MeshPool {
    fn drop(&mut self) {
        self.requests.take();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}
