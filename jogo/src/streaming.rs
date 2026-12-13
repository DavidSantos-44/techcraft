//! Streaming de chunks ao redor do jogador.
//!
//! O mundo ativo é um quadrado de `(2*raio+1)²` chunks centrado no chunk do
//! jogador. Conforme ele anda, chunks novos entram por uma fila ordenada do
//! mais perto para o mais longe. Chunks que saem do raio + margem são
//! descarregados; a margem (histerese) evita carregar/descarregar sem parar
//! quando o jogador fica andando na borda entre dois chunks.
//!
//! Dois modos de uso, mesma fila:
//! - **Síncrono** (`update`): gera até `load_budget` chunks na hora.
//!   Usado em testes e no núcleo sem janela.
//! - **Assíncrono** (`plan` + `complete_load`): `plan` devolve os pedidos
//!   de geração para as threads de trabalho (`jobs.rs`) sem bloquear; o
//!   jogo entrega cada chunk pronto com `complete_load`. Chunk editado que
//!   já está guardado no mundo ativa na hora, sem gerar de novo. Pedido
//!   que ficou para trás (jogador voou para longe) é cancelado no plano
//!   seguinte e o resultado, se chegar, é descartado por quem chama.
//!
//! Chunk **editado** pelo jogador nunca é apagado ao descarregar: ele sai do
//! conjunto ativo (some da tela e da física), mas fica guardado no `World`
//! para voltar intacto e ir para o save. Chunk só gerado é apagado mesmo —
//! a seed o recria idêntico quando o jogador voltar.

use std::collections::{HashSet, VecDeque};
use std::time::Instant;

/// Orçamento de tempo da thread principal para streaming num frame.
///
/// Causa medida da queda de FPS voando (vídeo do David, v14): os tetos
/// eram só por contagem — até 4 inserções (relight de 5 chunks × 2 fases
/// cada) + até 12 snapshots de mesh no mesmo frame, sem limite de tempo.
/// Na VM: inserção ×4 = 13,6 ms, snapshot ×12 = 15,5 ms; no PC dele o
/// STR saltou a 6,90 ms exatamente no frame da queda. Agora cada etapa
/// consulta o relógio: a primeira unidade sempre anda (progresso
/// garantido, sem fome), as seguintes só se couberem no limite da etapa.
pub struct FrameBudget {
    start: Instant,
    units: usize,
}

impl FrameBudget {
    pub fn new() -> Self {
        Self { start: Instant::now(), units: 0 }
    }

    /// `true` se mais uma unidade pode rodar sem passar de `limit_ms`
    /// desde o início do frame. A primeira unidade do frame sempre pode.
    pub fn allow(&self, limit_ms: f32) -> bool {
        self.units == 0 || self.elapsed_ms() < limit_ms
    }

    pub fn spend(&mut self) {
        self.units += 1;
    }

    pub fn elapsed_ms(&self) -> f32 {
        self.start.elapsed().as_secs_f32() * 1000.0
    }

    pub fn units(&self) -> usize {
        self.units
    }
}

impl Default for FrameBudget {
    fn default() -> Self {
        Self::new()
    }
}

use crate::chunk::ChunkPos;
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamConfig {
    /// Raio em chunks (quadrado de 2*raio+1 de lado).
    pub radius: i32,
    /// Folga além do raio antes de descarregar (histerese).
    pub unload_margin: i32,
    /// Máximo de chunks gerados por chamada de `update` (modo síncrono).
    pub load_budget: usize,
}

impl Default for StreamConfig {
    fn default() -> Self {
        // Raio 6 = 13x13 chunks (208x208 blocos), folga de 1 chunk,
        // 2 gerações por frame no modo síncrono.
        Self { radius: 6, unload_margin: 1, load_budget: 2 }
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct StreamReport {
    /// Chunks que entraram no conjunto ativo nesta chamada (precisam mesh).
    pub loaded: Vec<ChunkPos>,
    /// Chunks que saíram do conjunto ativo (mesh pode ser liberada).
    pub unloaded: Vec<ChunkPos>,
    /// Quantos ainda faltam carregar dentro do raio.
    pub pending: usize,
}

/// Plano assíncrono de um frame: o que pedir para as threads, o que já
/// ativou na hora e o que descarregar/cancelar.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct StreamPlan {
    /// Pedidos de geração para as threads de trabalho.
    pub load_requests: Vec<ChunkPos>,
    /// Ativados na hora porque já estavam guardados no mundo (editados).
    pub loaded: Vec<ChunkPos>,
    /// Saíram do conjunto ativo (mesh pode ser liberada).
    pub unloaded: Vec<ChunkPos>,
    /// Pedidos em voo cancelados por terem ficado longe demais;
    /// se o resultado chegar, deve ser descartado.
    pub cancelled: Vec<ChunkPos>,
    /// Quantos ainda faltam dentro do raio (fila + em voo).
    pub pending: usize,
}

pub struct ChunkStreamer {
    config: StreamConfig,
    center: Option<ChunkPos>,
    /// Ponto à frente do jogador (posição + velocidade): a fila prioriza
    /// o que ele vai ver, não só o que está embaixo dele.
    focus: Option<ChunkPos>,
    active: HashSet<ChunkPos>,
    loading: HashSet<ChunkPos>,
    pending: VecDeque<ChunkPos>,
}

impl ChunkStreamer {
    pub fn new(config: StreamConfig) -> Self {
        Self {
            config,
            center: None,
            focus: None,
            active: HashSet::new(),
            loading: HashSet::new(),
            pending: VecDeque::new(),
        }
    }

    pub fn config(&self) -> StreamConfig {
        self.config
    }

    pub fn set_radius(&mut self, radius: i32) {
        self.config.radius = radius.max(1);
        self.center = None; // força reconstruir a fila na próxima chamada
    }

    pub fn is_active(&self, pos: ChunkPos) -> bool {
        self.active.contains(&pos)
    }

    pub fn is_loading(&self, pos: ChunkPos) -> bool {
        self.loading.contains(&pos)
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Conjunto ativo (para o occlusion culling não atravessar chunk
    /// que não está carregado).
    pub fn active_positions(&self) -> HashSet<ChunkPos> {
        self.active.clone()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len() + self.loading.len()
    }

    /// Carrega de uma vez uma área pequena ao redor do centro (spawn /
    /// carregar save), para o jogador não nascer caindo no vazio enquanto
    /// o resto do raio entra pelo streaming normal.
    pub fn prime(&mut self, world: &mut World, center: ChunkPos, prime_radius: i32) -> Vec<ChunkPos> {
        let mut loaded = Vec::new();
        for dz in -prime_radius..=prime_radius {
            for dx in -prime_radius..=prime_radius {
                let pos = center.offset(dx, dz);
                if self.active.insert(pos) {
                    self.loading.remove(&pos);
                    world.ensure_chunk(pos);
                    loaded.push(pos);
                }
            }
        }
        self.center = None;
        loaded
    }

    fn rebuild_pending(&mut self, center: ChunkPos) {
        let r = self.config.radius;
        let mut wanted: Vec<ChunkPos> = Vec::new();
        for dz in -r..=r {
            for dx in -r..=r {
                let pos = center.offset(dx, dz);
                if !self.active.contains(&pos) && !self.loading.contains(&pos) {
                    wanted.push(pos);
                }
            }
        }
        // Mais perto primeiro, com viés para a frente: distância ao centro
        // mais metade da distância ao foco (para onde o jogador voa).
        // Desempate por posição para a fila ser determinística.
        let focus = self.focus.unwrap_or(center);
        wanted.sort_by_key(|p| (2 * p.dist2(center) + p.dist2(focus), p.x, p.z));
        self.pending = wanted.into();
    }

    /// Parte comum aos dois modos: descarrega o que ficou longe, cancela
    /// pedidos em voo longe demais e reconstrói a fila se o centro mudou.
    fn housekeeping(
        &mut self,
        world: &mut World,
        center: ChunkPos,
    ) -> (Vec<ChunkPos>, Vec<ChunkPos>) {
        let limit = self.config.radius + self.config.unload_margin;
        let leaving: Vec<ChunkPos> = self
            .active
            .iter()
            .copied()
            .filter(|p| p.chebyshev(center) > limit)
            .collect();
        let mut unloaded = Vec::new();
        for pos in leaving {
            self.active.remove(&pos);
            unloaded.push(pos);
            let edited = world.chunk(pos).map(|c| c.edited).unwrap_or(false);
            if !edited {
                world.remove_chunk(pos);
            }
            // Editado: fica guardado no World, fora do ativo.
        }
        let cancelled: Vec<ChunkPos> = self
            .loading
            .iter()
            .copied()
            .filter(|p| p.chebyshev(center) > limit)
            .collect();
        for pos in &cancelled {
            self.loading.remove(pos);
        }
        if self.center != Some(center) {
            self.center = Some(center);
            self.rebuild_pending(center);
        }
        (unloaded, cancelled)
    }

    /// Modo assíncrono: planeja um frame sem gerar nada na hora.
    /// `max_requests` é o teto de pedidos novos neste frame (quem chama
    /// combina com o teto de trabalhos em voo do pool de threads).
    /// Define o foco à frente do jogador; se ele mudou de chunk, a fila
    /// pendente é reordenada na hora (barato: dezenas de itens).
    pub fn set_focus(&mut self, focus: ChunkPos) {
        if self.focus != Some(focus) {
            self.focus = Some(focus);
            if let Some(center) = self.center {
                let mut pending: Vec<ChunkPos> = self.pending.drain(..).collect();
                pending.sort_by_key(|p| (2 * p.dist2(center) + p.dist2(focus), p.x, p.z));
                self.pending = pending.into();
            }
        }
    }

    pub fn plan(&mut self, world: &mut World, center: ChunkPos, max_requests: usize) -> StreamPlan {
        let (unloaded, cancelled) = self.housekeeping(world, center);
        let mut plan = StreamPlan { unloaded, cancelled, ..Default::default() };
        let mut budget = max_requests;
        while budget > 0 {
            let Some(pos) = self.pending.pop_front() else { break };
            if self.active.contains(&pos)
                || self.loading.contains(&pos)
                || pos.chebyshev(center) > self.config.radius
            {
                continue; // já ativo/em voo ou ficou para trás
            }
            if world.contains_chunk(pos) {
                // Editado guardado: ativa na hora, sem gerar de novo.
                self.active.insert(pos);
                plan.loaded.push(pos);
            } else {
                self.loading.insert(pos);
                plan.load_requests.push(pos);
            }
            budget -= 1;
        }
        plan.pending = self.pending.len() + self.loading.len();
        plan
    }

    /// Entrega um chunk gerado pelas threads. Retorna `true` se ele entrou
    /// no conjunto ativo; `false` se o pedido tinha sido cancelado (o
    /// chamador descarta o chunk em vez de inserir no mundo).
    pub fn complete_load(&mut self, pos: ChunkPos) -> bool {
        if self.loading.remove(&pos) {
            self.active.insert(pos);
            true
        } else {
            false
        }
    }

    /// Modo síncrono: descarrega o que ficou longe e gera até
    /// `load_budget` chunks novos, do mais perto para o mais longe.
    pub fn update(&mut self, world: &mut World, center: ChunkPos) -> StreamReport {
        let (unloaded, _cancelled) = self.housekeeping(world, center);
        let mut report = StreamReport { unloaded, ..Default::default() };
        let mut budget = self.config.load_budget;
        while budget > 0 {
            let Some(pos) = self.pending.pop_front() else { break };
            if self.active.contains(&pos)
                || self.loading.contains(&pos)
                || pos.chebyshev(center) > self.config.radius
            {
                continue; // já ativo ou ficou para trás; não gasta orçamento
            }
            world.ensure_chunk(pos);
            self.active.insert(pos);
            report.loaded.push(pos);
            budget -= 1;
        }
        report.pending = self.pending.len() + self.loading.len();
        report
    }
}
