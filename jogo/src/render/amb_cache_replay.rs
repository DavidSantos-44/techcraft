//! Diagnostic-only replay of exact immutable terrain facts, no live cache.
use super::*;
use crate::ambience::{Terreno,Exposicao,BiomaClima};
use std::{cell::RefCell,collections::{HashMap,VecDeque},hint::black_box};
const CAPACITY:usize=512;
const TRACE_CAP:[usize;6]=[16,32,32,8,8,32];
const NAMES:[&str;6]=["cold","warm","move","light_place","light_remove","warm_after"];
type Key=(u64,i32,i32);
#[derive(Clone,Copy)]
struct Sample{key:Key,terrain:Terreno}
struct Batch{phase:usize,rows:Vec<Sample>}
#[derive(Default)]
struct Trace{phase:usize,seen:[usize;6],open:Option<Batch>,batches:Vec<Batch>,seed:u64}
thread_local!{static TRACE:RefCell<Trace> = RefCell::new(Trace::default());}
pub(super) fn set_phase(p:usize){TRACE.with(|t|t.borrow_mut().phase=p);}
pub(super) fn begin_batch(seed:u64){
    if !crate::live_stream_telemetry::active(){return;}
    TRACE.with(|t|{let mut t=t.borrow_mut();let p=t.phase;assert!(t.open.is_none());
        if p<6&&t.seen[p]<TRACE_CAP[p]{t.seed=seed;t.open=Some(Batch{phase:p,rows:Vec::with_capacity(145)});}
    });
}
pub(super) fn record(x:i32,z:i32,terrain:Terreno){TRACE.with(|t|{let mut t=t.borrow_mut();let seed=t.seed;
    if let Some(b)=t.open.as_mut(){assert!(b.rows.len()<145);b.rows.push(Sample{key:(seed,x,z),terrain});}
});}
pub(super) fn finish_batch(){TRACE.with(|t|{let mut t=t.borrow_mut();if let Some(b)=t.open.take(){assert_eq!(b.rows.len(),145);t.seen[b.phase]+=1;t.batches.push(b);}});}
#[derive(Clone,Copy)]
struct StaticTerrain{
    altitude:f32,bioma:BiomaClima,inclinacao:[f32;2],cristas:[f32;4],dossel:f32,agua:f32,vale:f32,
}
impl StaticTerrain{
    fn from(t:Terreno)->Self{Self{altitude:t.altitude,bioma:t.bioma,inclinacao:t.inclinacao,cristas:t.cristas,dossel:t.dossel,agua:t.agua,vale:t.vale}}
    fn attach(self,exposicao:Exposicao)->Terreno{Terreno{altitude:self.altitude,bioma:self.bioma,inclinacao:self.inclinacao,cristas:self.cristas,dossel:self.dossel,agua:self.agua,vale:self.vale,exposicao}}
}
fn bits(t:Terreno)->[u32;14]{[t.altitude.to_bits(),t.bioma as u32,t.inclinacao[0].to_bits(),t.inclinacao[1].to_bits(),
    t.cristas[0].to_bits(),t.cristas[1].to_bits(),t.cristas[2].to_bits(),t.cristas[3].to_bits(),
    t.dossel.to_bits(),t.agua.to_bits(),t.vale.to_bits(),t.exposicao.ceu.to_bits(),t.exposicao.chuva.to_bits(),t.exposicao.vento.to_bits()]}
fn reference(seed:u64, x:i32, z:i32, exposicao:Exposicao)->Terreno {
        use crate::ambience::BiomaClima;
        use crate::biome::Biome;
        let h = crate::generation::terrain_height(seed, x, z);
        let hx = crate::generation::terrain_height(seed, x + 64, z) - crate::generation::terrain_height(seed, x - 64, z);
        let hz = crate::generation::terrain_height(seed, x, z + 64) - crate::generation::terrain_height(seed, x, z - 64);
        let crista = |dx: i32, dz: i32| {
            (32..=128).step_by(32)
                .map(|d| crate::generation::terrain_height(seed, x + dx * d, z + dz * d) - h)
                .max().unwrap_or(0).max(0) as f32
        };
        let redor = (crate::generation::terrain_height(seed, x + 96, z)
            + crate::generation::terrain_height(seed, x - 96, z)
            + crate::generation::terrain_height(seed, x, z + 96)
            + crate::generation::terrain_height(seed, x, z - 96)) as f32 / 4.0;
        let biome = crate::biome::biome_at(seed, x, z);
        let bioma = match biome {
            Biome::Plains => BiomaClima::Plains,
            #[cfg(feature="qa-swamp-native")]
            Biome::Swamp=>BiomaClima::Forest,
            Biome::Forest | Biome::DarkForest | Biome::PaleGarden => BiomaClima::Forest,
            Biome::Desert => BiomaClima::Desert,
            Biome::SnowyTaiga => BiomaClima::SnowyTaiga,
            Biome::Jungle => BiomaClima::Jungle,
            Biome::Savanna => BiomaClima::Savanna,
            Biome::Ocean => BiomaClima::Ocean,
            Biome::DeepOcean => BiomaClima::DeepOcean,
            Biome::Beach => BiomaClima::Beach,
            Biome::River => BiomaClima::River,
            Biome::Lake => BiomaClima::Lake,
            Biome::Mountains => BiomaClima::Mountains,
        };
        crate::ambience::Terreno {
            altitude: h as f32,
            bioma,
            inclinacao: [hx as f32 / 128.0, hz as f32 / 128.0],
            cristas: [crista(-1, 0), crista(1, 0), crista(0, -1), crista(0, 1)],
            dossel: match biome { Biome::Forest | Biome::DarkForest | Biome::PaleGarden => 0.7, Biome::Jungle => 0.95, Biome::SnowyTaiga => 0.6, _ => 0.1 },
            agua: match biome { Biome::Ocean | Biome::DeepOcean => 1.0, Biome::River | Biome::Lake => 0.85, Biome::Beach => 0.5, _ => 0.05 },
            vale: ((redor - h as f32) / 28.0).clamp(0.0, 1.0),
            exposicao,
        }
    }


#[derive(Default)]
struct Cache{seed:Option<u64>,entries:HashMap<Key,StaticTerrain>,fifo:VecDeque<Key>,hits:usize,misses:usize,evicted:usize,max_len:usize,clears:usize}
impl Cache{
    fn clear(&mut self){self.entries.clear();self.fifo.clear();self.seed=None;self.clears+=1;}
    fn get(&mut self,key:Key,exp:Exposicao)->Terreno{
        if self.seed!=Some(key.0){if self.seed.is_some(){self.clear();}self.seed=Some(key.0);}
        if let Some(t)=self.entries.get(&key){self.hits+=1;return t.attach(exp);}
        self.misses+=1;
        let t=reference(key.0,key.1,key.2,exp);
        if self.entries.len()==CAPACITY{let dead=self.fifo.pop_front().unwrap();assert!(self.entries.remove(&dead).is_some());self.evicted+=1;}
        assert!(self.entries.insert(key,StaticTerrain::from(t)).is_none());self.fifo.push_back(key);
        self.max_len=self.max_len.max(self.entries.len());assert!(self.entries.len()<=CAPACITY);
        t
    }
}
fn pct(v:&mut[f64])->(f64,f64){v.sort_by(|a,b|a.total_cmp(b));(v[v.len()/2],v[v.len()*95/100])}
fn replay_batch(rows:&[Sample],cache:Option<&mut Cache>)->(f64,usize,usize){
    let mut out=Vec::with_capacity(rows.len());
    let start=Instant::now();
    let (h,m)=if let Some(c)=cache{
        let h=c.hits;let m=c.misses;
        for s in rows{out.push(black_box(c.get(black_box(s.key),black_box(s.terrain.exposicao))));}
        (c.hits-h,c.misses-m)
    }else{
        for s in rows{let (seed,x,z)=black_box(s.key);out.push(black_box(reference(seed,x,z,black_box(s.terrain.exposicao))));}
        (0,rows.len())
    };
    let elapsed=start.elapsed().as_secs_f64()*1e6;
    for (t,s) in out.into_iter().zip(rows){assert_eq!(bits(t),bits(s.terrain));}
    (elapsed,h,m)
}
fn synthetic_batch(seed:u64,offset:i32)->Vec<Sample>{
    (0..145).map(|i|{
        let x=-2048+offset+(i%17)*13;
        let z=-1024+offset*3+(i/17)*11;
        let exposure=Exposicao{ceu:(i%5)as f32/4.,chuva:(i%7)as f32/6.,vento:(i%3)as f32/2.};
        let key=(seed,x,z);Sample{key,terrain:reference(seed,x,z,exposure)}
    }).collect()
}
pub(super) fn run_replay(app:&App){
    let tr=TRACE.with(|t|std::mem::take(&mut *t.borrow_mut()));
    assert!(tr.open.is_none()&&tr.batches.len()<=TRACE_CAP.iter().sum());
    assert!(tr.seen[1]>=10&&tr.seen[2]>=10&&tr.seen[5]>=10);
    let mut checked=0;for batch in &tr.batches{for sample in &batch.rows{
        assert_eq!(sample.key.0,app.base_seed);
        assert_eq!(bits(app.amb_terreno(sample.key.1,sample.key.2,sample.terrain.exposicao)),bits(sample.terrain));
        assert_eq!(bits(reference(sample.key.0,sample.key.1,sample.key.2,sample.terrain.exposicao)),bits(sample.terrain));
        checked+=1;
    }}
    crate::diag::info(&format!("AMB_CACHE_TRACE batches={:?} checked_live_rows={checked} exact_reference_bits=1 capacity={CAPACITY} no_live_cache=1",tr.seen));
    let mut times:[[Vec<f64>;2];6]=std::array::from_fn(|_|std::array::from_fn(|_|Vec::new()));
    let mut cold:[[Vec<f64>;2];6]=std::array::from_fn(|_|std::array::from_fn(|_|Vec::new()));
    let mut counts=[[0usize;2];6];let mut max_len=0;let mut max_capacity=0;let mut max_fifo=0;
    for rep in 0..12{
        for candidate in [rep%2==0,rep%2!=0]{
            let mut cache=Cache::default();let mut first=[true;6];
            for b in &tr.batches{
                let (t,h,m)=replay_batch(&b.rows,if candidate{Some(&mut cache)}else{None});
                times[b.phase][usize::from(candidate)].push(t);
                if first[b.phase]{cold[b.phase][usize::from(candidate)].push(t);first[b.phase]=false;}
                if candidate{counts[b.phase][0]+=h;counts[b.phase][1]+=m;}
            }
            max_len=max_len.max(cache.max_len);max_capacity=max_capacity.max(cache.entries.capacity());max_fifo=max_fifo.max(cache.fifo.capacity());
        }
    }
    let mut material=true;let mut miss_guard=true;
    for p in 0..6{
        let(a50,a95)=pct(&mut times[p][0]);let(b50,b95)=pct(&mut times[p][1]);
        let (c50,c95)=pct(&mut cold[p][0]);let(d50,d95)=pct(&mut cold[p][1]);
        let h=counts[p][0];let m=counts[p][1];
        let gate=b50<=a50*0.5&&b95<=a95*0.5&&a50-b50>=1000.;
        let guard=d50<=c50*1.05&&d95<=c95*1.05;
        if matches!(p,1|2|5){material&=gate;}miss_guard&=guard;
        crate::diag::info(&format!("AMB_CACHE_REPLAY phase={} baseline50_us={a50:.3} baseline95_us={a95:.3} cache50_us={b50:.3} cache95_us={b95:.3} first_old50={c50:.3} first_old95={c95:.3} first_new50={d50:.3} first_new95={d95:.3} hits={h} misses={m} material={gate} miss_guard={guard}",NAMES[p]));
    }
    // Distinct negative-coordinate keys, forced eviction and seed invalidation.
    // Every result includes caller's unchanged dynamic exposure bits.
    let mut churn=Vec::new();for i in 0..12{churn.push(synthetic_batch(if i<6{73}else{74},i*211));}
    let mut ch=[Vec::new(),Vec::new()];let mut evicted=0;let mut clears=0;
    for rep in 0..12{for candidate in [rep%2==0,rep%2!=0]{
        let mut c=Cache::default();
        for batch in &churn{let(t,h,m)=replay_batch(batch,if candidate{Some(&mut c)}else{None});assert_eq!((h,m),(0,145));ch[usize::from(candidate)].push(t);}
        if candidate{evicted+=c.evicted;clears+=c.clears;assert!(c.evicted>0&&c.clears>0);}
    }}
    let (a50,a95)=pct(&mut ch[0]);let(b50,b95)=pct(&mut ch[1]);let churn_guard=b50<=a50*1.05&&b95<=a95*1.05;
    miss_guard&=churn_guard;
    let mut c=Cache::default();
    let exp=[Exposicao{ceu:0.,chuva:1.,vento:0.5},Exposicao{ceu:1.,chuva:-0.,vento:0.9}];
    let key=(73,-17,31);
    let first=c.get(key,exp[0]);let second=c.get(key,exp[1]);
    assert_eq!(bits(first),bits(reference(73,-17,31,exp[0])));assert_eq!(bits(second),bits(reference(73,-17,31,exp[1])));assert_eq!(c.hits,1);
    c.clear();assert!(c.entries.is_empty()&&c.fifo.is_empty());assert_eq!(bits(c.get(key,exp[1])),bits(second));assert_eq!(c.misses,2);
    assert_eq!(bits(c.get((74,-17,31),exp[0])),bits(reference(74,-17,31,exp[0])));
    assert_eq!(c.entries.len(),1);assert_eq!(c.misses,3);
    crate::diag::info(&format!("AMB_CACHE_CHURN old50={a50:.3} old95={a95:.3} new50={b50:.3} new95={b95:.3} evictions={evicted} seed_clears={clears} dynamic_exposure_bits=1 manual_clear=1 miss_guard={churn_guard}"));
    crate::diag::info(&format!("AMB_CACHE_COMPLETE material={material} miss_guard={miss_guard} max_entries={max_len} map_capacity={max_capacity} fifo_capacity={max_fifo} static_size={} dynamic_not_cached=1 no_live_cache=1 no_fps_claim=1",std::mem::size_of::<StaticTerrain>()));
}
