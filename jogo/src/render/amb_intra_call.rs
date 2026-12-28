//! Diagnostic-only exact intra-call duplicate removal, no retained cache.
use super::*;
use crate::ambience::{Terreno,Exposicao};
use std::{cell::RefCell,hint::black_box};
const TRACE_CAP:[usize;6]=[16,32,32,8,8,32];
const NAMES:[&str;6]=["cold","warm","move","light_place","light_remove","warm_after"];
type Key=(u64,i32,i32);
#[derive(Clone,Copy)]
struct Sample{key:Key,terrain:Terreno}
struct Batch{phase:usize,rows:Vec<Sample>}
#[derive(Default)]
struct Trace{phase:usize,seen:[usize;6],active_batches:[usize;6],open:Option<Batch>,batches:Vec<Batch>,seed:u64,last_variant:Option<bool>}
thread_local!{static TRACE:RefCell<Trace> = RefCell::new(Trace::default());}
pub(super) fn set_phase(p:usize){TRACE.with(|t|{let mut t=t.borrow_mut();t.phase=p;t.last_variant=None;});}
pub(super) fn variant()->Option<bool>{TRACE.with(|t|t.borrow().last_variant)}
pub(super) fn begin_batch(seed:u64)->bool{
    if !crate::live_stream_telemetry::active(){return false;}
    TRACE.with(|t|{let mut t=t.borrow_mut();let p=t.phase;assert!(t.open.is_none()&&p<6);
        let candidate=matches!(t.active_batches[p]%8,0|3|5|6);t.active_batches[p]+=1;t.last_variant=Some(candidate);
        if t.seen[p]<TRACE_CAP[p]{t.seed=seed;t.open=Some(Batch{phase:p,rows:Vec::with_capacity(145)});}
        candidate
    })
}
pub(super) fn record(x:i32,z:i32,terrain:Terreno){TRACE.with(|t|{let mut t=t.borrow_mut();let seed=t.seed;
    if let Some(b)=t.open.as_mut(){assert!(b.rows.len()<145);b.rows.push(Sample{key:(seed,x,z),terrain});}
});}
pub(super) fn finish_batch(){TRACE.with(|t|{let mut t=t.borrow_mut();if let Some(b)=t.open.take(){assert_eq!(b.rows.len(),145);t.seen[b.phase]+=1;t.batches.push(b);}});}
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


pub(super) fn deduplicated(seed:u64, x:i32, z:i32, exposicao:Exposicao)->Terreno {
        use crate::ambience::BiomaClima;
        use crate::biome::Biome;
        let h = crate::generation::terrain_height(seed, x, z);
        // Materialize only first occurrences, in original order.
        let xp64=crate::generation::terrain_height(seed,x+64,z);
        let xm64=crate::generation::terrain_height(seed,x-64,z);
        let hx=xp64-xm64;
        let zp64=crate::generation::terrain_height(seed,x,z+64);
        let zm64=crate::generation::terrain_height(seed,x,z-64);
        let hz=zp64-zm64;
        let xp96=crate::generation::terrain_height(seed,x+96,z);
        let xm96=crate::generation::terrain_height(seed,x-96,z);
        let zp96=crate::generation::terrain_height(seed,x,z+96);
        let zm96=crate::generation::terrain_height(seed,x,z-96);
        let redor=(xp96+xm96+zp96+zm96) as f32/4.0;
        let biome=if let Some(water)=crate::generation::water_body_at(seed,x,z){water}
            else{crate::biome::biome_from(crate::biome::climate_at_height(seed,x,z,h),h)};
        let crista=|dx:i32,dz:i32,v64:i32,v96:i32|{
            (32..=128).step_by(32).map(|d| {
                let value=match d {64=>v64,96=>v96,_=>crate::generation::terrain_height(seed,x+dx*d,z+dz*d)};
                value-h
            }).max().unwrap_or(0).max(0) as f32
        };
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
            cristas: [crista(-1, 0,xm64,xm96), crista(1, 0,xp64,xp96), crista(0, -1,zm64,zm96), crista(0, 1,zp64,zp96)],
            dossel: match biome { Biome::Forest | Biome::DarkForest | Biome::PaleGarden => 0.7, Biome::Jungle => 0.95, Biome::SnowyTaiga => 0.6, _ => 0.1 },
            agua: match biome { Biome::Ocean | Biome::DeepOcean => 1.0, Biome::River | Biome::Lake => 0.85, Biome::Beach => 0.5, _ => 0.05 },
            vale: ((redor - h as f32) / 28.0).clamp(0.0, 1.0),
            exposicao,
        }
    }



fn pct(v:&mut[f64])->(f64,f64){v.sort_by(|a,b|a.total_cmp(b));(v[v.len()/2],v[v.len()*95/100])}
fn replay_batch(rows:&[Sample],candidate:bool)->f64{
    let mut out=Vec::with_capacity(rows.len());
    let start=Instant::now();
    for s in rows{let(seed,x,z)=black_box(s.key);let exp=black_box(s.terrain.exposicao);
        let t=if candidate{deduplicated(seed,x,z,exp)}else{reference(seed,x,z,exp)};
        out.push(black_box(t));
    }
    let elapsed=start.elapsed().as_secs_f64()*1e6;
    for(t,s)in out.into_iter().zip(rows){assert_eq!(bits(t),bits(s.terrain));}
    elapsed
}
fn synthetic_batch(seed:u64,offset:i32)->Vec<Sample>{
    (0..145).map(|i|{
        let x=-2048+offset+(i%17)*13;let z=-1024+offset*3+(i/17)*11;
        let exposicao=Exposicao{ceu:(i%5) as f32/4.,chuva:(i%7) as f32/6.,vento:(i%3) as f32/2.};
        Sample{key:(seed,x,z),terrain:reference(seed,x,z,exposicao)}
    }).collect()
}
pub(super) fn run_replay(app:&App){
    let tr=TRACE.with(|t|std::mem::take(&mut *t.borrow_mut()));
    assert!(tr.open.is_none()&&tr.batches.len()<=TRACE_CAP.iter().sum());
    assert!(tr.seen[1]>=10&&tr.seen[2]>=10&&tr.seen[5]>=10);
    let mut checked=0;
    for batch in &tr.batches{for sample in &batch.rows{
        let(s,x,z)=sample.key;let exp=sample.terrain.exposicao;assert_eq!(s,app.base_seed);
        assert_eq!(bits(app.amb_terreno(x,z,exp)),bits(sample.terrain));
        assert_eq!(bits(reference(s,x,z,exp)),bits(sample.terrain));
        assert_eq!(bits(deduplicated(s,x,z,exp)),bits(sample.terrain));checked+=1;
    }}
    crate::diag::info(&format!("AMB_INTRA_TRACE batches={:?} checked_live_rows={checked} terrain_calls_old=26 terrain_calls_new=17 exact_reference_and_candidate_bits=1 retained_new_bytes=0",tr.seen));
    let mut times:[[Vec<f64>;2];6]=std::array::from_fn(|_|std::array::from_fn(|_|Vec::new()));
    let mut first:[[Vec<f64>;2];6]=std::array::from_fn(|_|std::array::from_fn(|_|Vec::new()));
    for rep in 0..12{
        for candidate in [rep%2==0,rep%2!=0]{
            let mut initial=[true;6];
            for batch in &tr.batches{
                let t=replay_batch(&batch.rows,candidate);times[batch.phase][usize::from(candidate)].push(t);
                if initial[batch.phase]{first[batch.phase][usize::from(candidate)].push(t);initial[batch.phase]=false;}
            }
        }
    }
    let mut material=true;let mut guard=true;
    for p in 0..6{
        let(a50,a95)=pct(&mut times[p][0]);let(b50,b95)=pct(&mut times[p][1]);
        let(c50,c95)=pct(&mut first[p][0]);let(d50,d95)=pct(&mut first[p][1]);
        let gate=b50<=a50*0.85&&b95<=a95*0.85&&a50-b50>=250.&&a95-b95>=250.;
        let first_guard=d50<=c50*1.05&&d95<=c95*1.05;
        if matches!(p,1|2|5){material&=gate;}guard&=first_guard;
        crate::diag::info(&format!("AMB_INTRA_REPLAY phase={} old50_us={a50:.3} old95_us={a95:.3} new50_us={b50:.3} new95_us={b95:.3} first_old50={c50:.3} first_old95={c95:.3} first_new50={d50:.3} first_new95={d95:.3} material={gate} cold_guard={first_guard}",NAMES[p]));
    }
    let synthetic:Vec<_>=(0..12).map(|i|synthetic_batch([0,73,74,0x123456789][i as usize%4],i*211)).collect();
    let mut churn=[Vec::new(),Vec::new()];
    for rep in 0..12{for candidate in [rep%2==0,rep%2!=0]{for batch in &synthetic{churn[usize::from(candidate)].push(replay_batch(batch,candidate));}}}
    let(a50,a95)=pct(&mut churn[0]);let(b50,b95)=pct(&mut churn[1]);let churn_guard=b50<=a50*1.05&&b95<=a95*1.05;guard&=churn_guard;
    crate::diag::info(&format!("AMB_INTRA_COLD_ALLMISS old50={a50:.3} old95={a95:.3} new50={b50:.3} new95={b95:.3} 1740_distinct=1 negative_and_seed_variants=1 guard={churn_guard}"));
    crate::diag::info(&format!("AMB_INTRA_COMPLETE material={material} cold_guard={guard} exact_all_bits=1 retained_new_bytes=0 no_cache=1 default_off=1 no_fps_claim=1"));
}
