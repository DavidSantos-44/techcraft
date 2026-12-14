//! Mundo: conjunto de chunks + acesso por coordenada de mundo.

use std::collections::HashMap;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::dimension::Dimension;
use crate::generation;
use crate::light;
use crate::math::IVec3;

/// Mudança no mundo que invalida âncoras derivadas (copas de
/// partículas ambientes): edição de bloco ou descarregamento de
/// chunk. O render drena a cada frame e invalida só as entradas
/// afetadas, sem segunda varredura — sem isso, âncora de folha
/// quebrada/tapada/descarregada seguia elegível até o próximo
/// tick de coleta a 4 Hz (~250 ms; revisão do dot na v14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MudancaMundo {
    Edicao(IVec3),
    ChunkDescarregado(ChunkPos),
}

/// Teto do registro entre drenagens: estourou, quem drena recebe
/// o sinal e descarta as âncoras inteiras (coleta refeita no
/// próximo tick) em vez de crescer sem limite em lote de fluidos.
const MAX_MUDANCAS: usize = 16384;

pub struct World {
    /// Seed de geração **desta** dimensão (derivada da seed base).
    pub seed: u64,
    /// Qual dimensão este mundo é (principal ou infernal).
    pub dimension: Dimension,
    pub registry: BlockRegistry,
    chunks: HashMap<ChunkPos, Chunk>,
    mudancas: Vec<MudancaMundo>,
    mudancas_estouraram: bool,
}

impl World {
    /// Mundo principal com a seed base.
    pub fn new(seed: u64) -> Self {
        Self::new_dimension(seed, Dimension::Overworld)
    }

    /// Mundo de uma dimensão, com a seed derivada da seed base.
    pub fn new_dimension(base_seed: u64, dimension: Dimension) -> Self {
        Self {
            seed: dimension.seed_for(base_seed),
            dimension,
            registry: BlockRegistry::new(),
            chunks: HashMap::new(),
            mudancas: Vec::new(),
            mudancas_estouraram: false,
        }
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// O chunk desta posição está residente? `get_block` devolve AIR
    /// para chunk ausente — quem não pode confundir ausência com ar
    /// (fluido na fronteira, malha da borda) pergunta aqui antes.
    pub fn is_resident(&self, p: IVec3) -> bool {
        (0..WORLD_HEIGHT).contains(&p.y)
            && self.chunks.contains_key(&ChunkPos::from_world(p.x, p.z))
    }

    pub fn chunks(&self) -> impl Iterator<Item = &Chunk> {
        self.chunks.values()
    }

    pub fn insert_chunk(&mut self, chunk: Chunk) {
        let pos = chunk.pos;
        self.chunks.insert(pos, chunk);
        // A luz atravessa a borda: o chunk novo e os vizinhos recalculam.
        self.relight_area(pos);
    }

    /// Insere vários chunks de uma vez com um único relight da união das
    /// áreas. Inserir um a um relightava os mesmos vizinhos repetidos
    /// (4 chunks vizinhos = 20 relights de chunk; em lote, ~8).
    pub fn insert_chunks_batch(&mut self, chunks: Vec<Chunk>) {
        let mut positions: Vec<ChunkPos> = Vec::new();
        for chunk in chunks {
            let pos = chunk.pos;
            self.chunks.insert(pos, chunk);
            for p in [
                pos,
                pos.offset(1, 0),
                pos.offset(-1, 0),
                pos.offset(0, 1),
                pos.offset(0, -1),
            ] {
                if !positions.contains(&p) {
                    positions.push(p);
                }
            }
        }
        self.relight_positions(&positions);
    }

    /// Recalcula a luz de um chunk (se existir), semeando das bordas dos
    /// vizinhos já carregados. Vizinho ausente não semeia nada.
    pub fn relight_chunk(&mut self, pos: ChunkPos) {
        let Some(mut chunk) = self.chunks.remove(&pos) else { return };
        let registry = &self.registry;
        let chunks = &self.chunks;
        light::compute_chunk_light_ambient(&mut chunk, registry, |p| {
            if !(0..WORLD_HEIGHT).contains(&p.y) {
                return (AIR, 0, 0);
            }
            let cp = ChunkPos::from_world(p.x, p.z);
            match chunks.get(&cp) {
                Some(c) => {
                    let (lx, lz) = (p.x.rem_euclid(CHUNK_SIZE), p.z.rem_euclid(CHUNK_SIZE));
                    let (sky, block) = c.light(lx, p.y, lz);
                    (c.get(lx, p.y, lz), sky, block)
                }
                None => (AIR, self.dimension.ambient_sky_light().unwrap_or(0), 0),
            }
        }, self.dimension.ambient_sky_light());
        self.chunks.insert(pos, chunk);
    }

    /// Recalcula a luz de um conjunto de chunks em duas fases.
    ///
    /// Fase 1: cada chunk recalcula semeando **só** de fora do conjunto.
    /// É o que apaga luz fantasma: se a tocha da borda foi removida, o
    /// vizinho não pode semear da luz antiga que ele mesmo tinha recebido
    /// dela (senão os dois chunks ficam se realimentando para sempre).
    /// Fase 2: recalcula de novo já semeando dos vizinhos atualizados,
    /// para a luz legítima atravessar a borda dentro do conjunto.
    pub fn relight_positions(&mut self, positions: &[ChunkPos]) {
        let mut set: Vec<ChunkPos> = Vec::new();
        for &pos in positions {
            if self.chunks.contains_key(&pos) && !set.contains(&pos) {
                set.push(pos);
            }
        }
        // Fase 1: tira todos do mapa para a borda só enxergar o exterior.
        let mut taken: Vec<Chunk> = set
            .iter()
            .filter_map(|pos| self.chunks.remove(pos))
            .collect();
        for chunk in &mut taken {
            let registry = &self.registry;
            let chunks = &self.chunks;
            light::compute_chunk_light_ambient(chunk, registry, |p| {
                if !(0..WORLD_HEIGHT).contains(&p.y) {
                    return (AIR, 0, 0);
                }
                let cp = ChunkPos::from_world(p.x, p.z);
                match chunks.get(&cp) {
                    Some(c) => {
                        let (lx, lz) =
                            (p.x.rem_euclid(CHUNK_SIZE), p.z.rem_euclid(CHUNK_SIZE));
                        let (sky, block) = c.light(lx, p.y, lz);
                        (c.get(lx, p.y, lz), sky, block)
                    }
                    None => (AIR, self.dimension.ambient_sky_light().unwrap_or(0), 0),
                }
            }, self.dimension.ambient_sky_light());
        }
        for chunk in taken {
            self.chunks.insert(chunk.pos, chunk);
        }
        // Fase 2: agora a borda enxerga os vizinhos já recalculados.
        for pos in set {
            self.relight_chunk(pos);
        }
    }

    /// Recalcula a luz de um chunk e dos 4 vizinhos laterais.
    pub fn relight_area(&mut self, center: ChunkPos) {
        self.relight_positions(&[
            center,
            center.offset(1, 0),
            center.offset(-1, 0),
            center.offset(0, 1),
            center.offset(0, -1),
        ]);
    }

    /// Luz (céu, bloco) numa coordenada de mundo. Chunk não carregado
    /// responde céu aberto (15, 0): a borda do mundo ativo fica atrás da
    /// névoa, e preto seria muito mais visível que claro.
    pub fn get_light(&self, p: IVec3) -> (u8, u8) {
        if p.y >= WORLD_HEIGHT {
            return (self.dimension.ambient_sky_light().unwrap_or(15), 0);
        }
        if p.y < 0 {
            return (0, 0);
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        match self.chunks.get(&cp) {
            Some(c) => c.light(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE)),
            None => (self.dimension.ambient_sky_light().unwrap_or(15), 0),
        }
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
        let removido = self.chunks.remove(&pos);
        if removido.is_some() {
            self.registrar(MudancaMundo::ChunkDescarregado(pos));
        }
        removido
    }

    fn registrar(&mut self, mudanca: MudancaMundo) {
        if self.mudancas.len() >= MAX_MUDANCAS {
            self.mudancas_estouraram = true;
            return;
        }
        self.mudancas.push(mudanca);
    }

    /// Drena as mudanças desde a última drenagem. O `bool` avisa
    /// estouro do registro: nesse caso as âncoras derivadas devem
    /// ser descartadas inteiras, não invalidadas por entrada.
    pub fn drenar_mudancas(&mut self) -> (Vec<MudancaMundo>, bool) {
        let estourou = self.mudancas_estouraram;
        self.mudancas_estouraram = false;
        (std::mem::take(&mut self.mudancas), estourou)
    }

    pub fn contains_chunk(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    pub fn chunk_positions(&self) -> Vec<ChunkPos> {
        self.chunks.keys().copied().collect()
    }

    /// Garante que o chunk existe, gerando o terreno se for novo.
    pub fn ensure_chunk(&mut self, pos: ChunkPos) -> &mut Chunk {
        if !self.chunks.contains_key(&pos) {
            let chunk = generation::generate_chunk_for(self.dimension, self.seed, pos);
            self.insert_chunk(chunk);
        }
        self.chunks.get_mut(&pos).expect("chunk recém-inserido")
    }

    /// Gera uma área quadrada de chunks ao redor de um centro (em chunks).
    pub fn generate_area(&mut self, center: ChunkPos, radius: i32) {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                self.ensure_chunk(ChunkPos::new(center.x + dx, center.z + dz));
            }
        }
    }

    pub fn get_block(&self, p: IVec3) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        match self.chunks.get(&cp) {
            Some(c) => c.get(
                p.x.rem_euclid(CHUNK_SIZE),
                p.y,
                p.z.rem_euclid(CHUNK_SIZE),
            ),
            None => AIR,
        }
    }

    /// Coloca bloco; cria o chunk (vazio, sem geração) se ainda não existir,
    /// para edição nunca falhar silenciosamente. Retorna o bloco anterior.
    pub fn set_block(&mut self, p: IVec3, id: BlockId) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        let old = self.get_block(p);
        if old == id {
            return old;
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        let chunk = self.chunks.entry(cp).or_insert_with(|| Chunk::new(cp));
        chunk.set(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE), id);
        chunk.edited = true;
        self.registrar(MudancaMundo::Edicao(p));
        // Luz localizada: chunks afetados + vizinhos deles (a luz anda no
        // máximo 15 blocos, então nunca passa disso), em duas fases para
        // não deixar luz fantasma ao apagar uma fonte na borda.
        let mut positions = Vec::new();
        for pos in crate::meshing::affected_chunks(p) {
            positions.push(pos);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                positions.push(pos.offset(dx, dz));
            }
        }
        self.relight_positions(&positions);
        old
    }

    /// Coloca bloco sem recalcular luz (lote de fluidos): quem chama
    /// religa uma vez no fim com `relight_positions`. Sem isso, cada
    /// célula de água espalhando religava vários chunks inteiros.
    pub fn set_block_quiet(&mut self, p: IVec3, id: BlockId) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        let old = self.get_block(p);
        if old == id {
            return old;
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        let chunk = self.chunks.entry(cp).or_insert_with(|| Chunk::new(cp));
        chunk.set(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE), id);
        chunk.edited = true;
        self.registrar(MudancaMundo::Edicao(p));
        old
    }

    pub fn is_solid(&self, p: IVec3) -> bool {
        self.registry.get(self.get_block(p)).solid
    }

    /// Caixas de colisão do bloco nesta posição, em coordenadas de mundo
    /// (vazio se não colide). Porta fina, laje, escada, cama e baú colidem
    /// pela forma deles, não pelo cubo inteiro.
    pub fn collision_boxes(&self, p: IVec3) -> Vec<crate::math::Aabb> {
        let mut boxes = self.own_collision_boxes(p);
        // Cerca/muro/portão fechado colidem até 1,5: a metade de
        // cima da caixa mora na célula acima da deles. Sem incluir
        // a extensão do bloco de baixo, quem pula (pés acima da
        // célula da cerca) atravessava — a física só olha as
        // células que o corpo ocupa.
        let below = IVec3::new(p.x, p.y - 1, p.z);
        for shape in self.own_collision_boxes(below) {
            if shape.max.y > p.y as f32 {
                boxes.push(shape);
            }
        }
        boxes
    }

    fn own_collision_boxes(&self, p: IVec3) -> Vec<crate::math::Aabb> {
        let id = self.get_block(p);
        if !self.registry.get(id).solid {
            return Vec::new();
        }
        // Cerca/muro/portão fechado colidem até 1,5 (ver
        // `collision_shape_boxes`); os vizinhos decidem os braços.
        let mut neighbors = [crate::block::AIR; 4];
        let mut opaque_full = [false; 4];
        for facing in 0..4u8 {
            let (dx, dz) = crate::block::facing_offset(facing);
            let neighbor = IVec3::new(p.x + dx, p.y, p.z + dz);
            let nid = self.get_block(neighbor);
            neighbors[facing as usize] = nid;
            opaque_full[facing as usize] =
                self.registry.get(nid).opaque && crate::block::is_full_cube(nid);
        }
        crate::block::collision_shape_boxes(id, neighbors, opaque_full)
            .into_iter()
            .map(|(min, max)| crate::math::Aabb {
                min: crate::math::Vec3::new(p.x as f32 + min[0], p.y as f32 + min[1], p.z as f32 + min[2]),
                max: crate::math::Vec3::new(p.x as f32 + max[0], p.y as f32 + max[1], p.z as f32 + max[2]),
            })
            .collect()
    }

    /// Topo sólido mais alto dentro da célula (para drops pousarem em
    /// laje/escada na altura certa). None se não colide.
    pub fn collision_top(&self, p: IVec3) -> Option<f32> {
        self.collision_boxes(p).iter().map(|b| b.max.y).fold(None, |acc: Option<f32>, y| {
            Some(acc.map_or(y, |a| a.max(y)))
        })
    }

    /// Altura do bloco sólido mais alto na coluna (x, z), ou -1 se não houver.
    pub fn surface_height(&self, x: i32, z: i32) -> i32 {
        for y in (0..WORLD_HEIGHT).rev() {
            if self.is_solid(IVec3::new(x, y, z)) {
                return y;
            }
        }
        -1
    }
}
