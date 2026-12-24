//! Banco experimental de dependências puras para regiões de nascentes.
//! Não lê World nem save e não publica plano; o chamador retém Arcs
//! enquanto prova a identidade. Sem cache global, sem uso por frame.
#![allow(dead_code)]
use crate::{chunk::{Chunk,ChunkPos}, generation::generate_chunk};
use std::{collections::{HashMap,VecDeque},sync::Arc};

/// Identidade imutável de geração-base. O experimento tem apenas uma
/// versão conhecida; não aceita outro perfil implicitamente nem muda seed.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct PureTerrainProfile {seed:u64}
impl PureTerrainProfile {
    pub const RECIPE:&'static str="techcraft-base-eb7ec377-overworld";
    pub fn new(seed:u64)->Self {Self{seed}}
    pub fn seed(self)->u64 {self.seed}
}

#[derive(Clone,Copy,Debug,Default)]
pub struct CacheStats {pub generated:usize,pub hits:usize,pub evicted:usize,pub peak_entries:usize}

/// Cache limitado por número de volumes (cada chunk tem dimensões
/// fixas). Arcs já nas mãos de um job continuam válidos após despejo;
/// o limite é armazenamento do cache, não memória total de todos jobs.
pub struct RegionalTerrainCache {
    profile:PureTerrainProfile,
    cap:usize,
    chunks:HashMap<ChunkPos,Arc<Chunk>>,
    order:VecDeque<ChunkPos>,
    stats:CacheStats,
}
impl RegionalTerrainCache {
    pub fn new(profile:PureTerrainProfile,capacity:usize)->Self {
        let cap=capacity.clamp(1,169);
        Self{profile,cap,chunks:HashMap::new(),order:VecDeque::new(),stats:CacheStats::default()}
    }
    pub fn profile(&self)->PureTerrainProfile {self.profile}
    pub fn chunk(&mut self,pos:ChunkPos)->Arc<Chunk> {
        if let Some(chunk)=self.chunks.get(&pos) {
            self.stats.hits+=1;
            let chunk=Arc::clone(chunk);
            let index=self.order.iter().position(|&p|p==pos).expect("cache e LRU coincidem");
            self.order.remove(index);self.order.push_back(pos);
            return chunk;
        }
        self.stats.generated+=1;
        let chunk=Arc::new(generate_chunk(self.profile.seed,pos));
        if self.chunks.len()==self.cap {
            let evicted=self.order.pop_front().expect("cache cheio");
            self.chunks.remove(&evicted);self.stats.evicted+=1;
        }
        self.chunks.insert(pos,Arc::clone(&chunk));self.order.push_back(pos);
        self.stats.peak_entries=self.stats.peak_entries.max(self.chunks.len());
        chunk
    }
    pub fn square(&mut self,center:ChunkPos,radius:i32)->Vec<Arc<Chunk>> {
        assert!((0..=6).contains(&radius));
        (-radius..=radius).flat_map(|z|(-radius..=radius).map(move |x|center.offset(x,z))).map(|p|self.chunk(p)).collect()
    }
    pub fn stats(&self)->CacheStats {self.stats}
}

