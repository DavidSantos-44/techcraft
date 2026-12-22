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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    fn equal_chunk(a:&Chunk,b:&Chunk) {
        assert_eq!((a.pos,a.edited,a.dirty,a.reopened_flow_mask,a.reopened_flow_cursor),(b.pos,b.edited,b.dirty,b.reopened_flow_mask,b.reopened_flow_cursor));
        assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
        assert_eq!(a.river_columns(),b.river_columns());assert_eq!(a.aquifer_perimeter(),b.aquifer_perimeter());
    }
    #[test]
    fn cache_regional_identidade_evicao_sem_reaplicar() {
        let mut cache=RegionalTerrainCache::new(PureTerrainProfile::new(0),2);
        let at=ChunkPos::new(-3,-7);let a=cache.chunk(at);let b=cache.chunk(at);assert!(Arc::ptr_eq(&a,&b));
        cache.chunk(at.offset(1,0));cache.chunk(at.offset(2,0));
        let recreated=cache.chunk(at);assert!(!Arc::ptr_eq(&a,&recreated));equal_chunk(&a,&recreated);
        assert_eq!(cache.stats().generated,4);assert_eq!(cache.stats().hits,1);assert_eq!(cache.stats().evicted,2);
        assert_eq!(cache.stats().peak_entries,2);
        // Novo perfil/seed = outro cache; nenhum handle cruza instância.
        let mut second=RegionalTerrainCache::new(PureTerrainProfile::new(1),2);
        let other=second.chunk(at);assert!(!Arc::ptr_eq(&a,&other));equal_chunk(&other,&generate_chunk(1,at));
        assert_ne!(cache.profile(),second.profile());
        println!("SPRING_TERRAIN_CACHE_IDENTITY_OK cap=2 hits=1 evicted=2 recreated=1 profile_isolation=1");
    }
    #[test]
    #[ignore="benchmark de geração pura: dois halos regionais adjacentes 13×13"]
    fn cache_regional_halos_adjacentes_ab() {
        // Centros fixos dos tiles euclidianos 5×5, não um recorte de
        // jogador. Inclui fronteira negativa e positiva entre regiões.
        let cases=[(0u64,ChunkPos::new(12,2)),((-7i64) as u64,ChunkPos::new(-8,-3)),(10972397103727567392,ChunkPos::new(22,-13))];
        let mut old_ms=Vec::new();let mut new_ms=Vec::new();
        for (i,(seed,center)) in cases.into_iter().enumerate() {
            let centers=[center,center.offset(5,0)];
            let plain=|| {let start=Instant::now();let mut v=Vec::new();for c in centers {for z in -6..=6 {for x in -6..=6 {v.push(generate_chunk(seed,c.offset(x,z)));}}}(v,start.elapsed().as_secs_f64()*1000.)};
            let cached=|| {let start=Instant::now();let mut cache=RegionalTerrainCache::new(PureTerrainProfile::new(seed),169);let mut v=Vec::new();for c in centers {v.extend(cache.square(c,6));}(v,cache.stats(),start.elapsed().as_secs_f64()*1000.)};
            let ((reference,old),(trial,stats,new))=if i%2==0 {(plain(),cached())}else{let c=cached();(plain(),c)};
            assert_eq!(reference.len(),338);assert_eq!(trial.len(),338);
            for (a,b) in reference.iter().zip(&trial) {equal_chunk(a,b);}
            assert_eq!(stats.generated+stats.hits,338);assert!(stats.peak_entries<=169);
            old_ms.push(old);new_ms.push(new);
            println!("SPRING_TERRAIN_CACHE_CASE seed_signed={} requested=338 generated={} hits={} evicted={} peak={} reference_ms={old:.3} cache_ms={new:.3}",seed as i64,stats.generated,stats.hits,stats.evicted,stats.peak_entries);
        }
        old_ms.sort_by(f64::total_cmp);new_ms.sort_by(f64::total_cmp);
        println!("SPRING_TERRAIN_CACHE_BENCH cases=3 requests_each=338 reference_p50_ms={:.3} cache_p50_ms={:.3} gain_percent={:.2}",old_ms[1],new_ms[1],100.*(1.-new_ms[1]/old_ms[1]));
        println!("SPRING_TERRAIN_CACHE_OK cases=3 chunks_compared=1014 cap=169");
    }
}
