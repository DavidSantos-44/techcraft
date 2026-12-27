//! Signed-lab native per-voxel random-tick integration. The independent
//! section stream is deliberately not a claim of the global Java RNG
//! sequence; ordinary worlds and existing crop RNG remain untouched.
use super::*;
use crate::{mycelium_native as m,slime_spawn::{NaturalDraws,SchedulerRandom},native_world_clock::Clock};
fn sampled_pos(cp:ChunkPos,section:usize,index:u32)->IVec3{
    let(x,z)=cp.origin();IVec3::new(x+(index%16)as i32,(section*16)as i32+(index/256)as i32,z+((index/16)%16)as i32)
}
fn active_sections(w:&World,s:&ChunkStreamer)->Vec<(ChunkPos,usize)>{
    let mut rows=Vec::new();
    for cp in s.active_positions(){
        if let Some(c)=w.chunk(cp){for(n,summary)in c.section_summaries().iter().enumerate(){
            #[cfg(feature="qa-mycelium-section-count")] let contains=summary.mycelium!=0;
            #[cfg(not(feature="qa-mycelium-section-count"))] let contains=summary.any_id(|id|m::snowy(id).is_some());
            if contains{rows.push((cp,n));}
        }}
    }
    rows.sort_unstable_by_key(|(p,n)|(p.x,p.z,*n));rows
}
impl App{
    pub(super) fn complete_mycelium_ticks(&mut self,before:u64,advanced:Clock){
        if !self.spawn_egg_active()||self.world.dimension!=Dimension::Overworld||before>=advanced.simulated_ticks(){return}
        let mut changed=Vec::new();
        for tick in before+1..=advanced.simulated_ticks(){
            let day=if advanced.daylight(){advanced.day_ticks().saturating_sub(advanced.simulated_ticks()-tick)}else{advanced.day_ticks()};
            let rain=if matches!(self.weather.kind,WeatherKind::Rain|WeatherKind::Thunder){self.weather.intensity}else{0.};
            let thunder=if self.weather.kind==WeatherKind::Thunder{rain}else{0.};
            let Some(sky)=crate::phantom_attempt::java_overworld_sky_darken(day,rain,thunder)else{continue;};
            for(cp,section) in active_sections(&self.world,&self.streamer){
                let seed=self.world.seed^(section as u64).wrapping_mul(0x9e3779b97f4a7c15)^0x6d79635f73656374;
                let mut r=SchedulerRandom::for_chunk(seed,tick,cp);
                // Selected three independent uniform section visits per
                // completed tick, including visits to other block IDs.
                for _ in 0..3{
                    let Some(index)=r.bounded(4096)else{break};
                    let pos=sampled_pos(cp,section,index);
                    m::random_tick(&mut self.world,pos,sky,|n|r.bounded(n),|at|changed.push(at));
                }
            }
        }
        changed.sort_unstable_by_key(|p|(p.x,p.y,p.z));changed.dedup();
        self.queue_affected_many(&changed);
        for p in changed{self.redstone.notify(p);}
    }
}
#[cfg(test)]
#[test]
fn mycelium_app_section_visits_are_actual_unique_coordinates(){
    let cp=ChunkPos::new(-3,7);
    let mut coords=std::collections::HashSet::new();
    for n in 0..4096{let p=sampled_pos(cp,13,n);assert_eq!(ChunkPos::from_world(p.x,p.z),cp);assert!((208..224).contains(&p.y));assert!(coords.insert((p.x,p.y,p.z)));}
    assert_eq!(coords.len(),4096);
    println!("MYCELIUM_APP_SECTION_MAP_OK exact_4096_coords=1 negative_chunk=1");
}

#[cfg(all(test,feature="qa-mycelium-section-count"))]
#[test]
fn mycelium_section_count_actual_radius6_reduces_empty_visits(){
    use crate::chunk::{Chunk,SECTIONS_PER_CHUNK};
    let mut w=World::new(73);let center=ChunkPos::new(0,0);
    let mut legacy=0usize;let mut chunks=Vec::with_capacity(169);
    for z in -6..=6{for x in -6..=6{
        let cp=ChunkPos::new(x,z);let mut c=Chunk::new(cp);
        for sy in 0..SECTIONS_PER_CHUNK{c.set(1,(sy*16+1)as i32,1,crate::block::EGG_CONFIGURED_SPAWNER);}
        if cp==center{c.set(2,219,2,m::DRY);c.set(2,235,2,m::SNOWY);}
        legacy+=c.section_summaries().iter().filter(|s|s.any_id(|id|m::snowy(id).is_some())).count();
        chunks.push(c);
    }}
    w.insert_chunks_batch(chunks);
    let mut streamer=ChunkStreamer::new(StreamConfig::default());streamer.prime(&mut w,center,6);
    assert_eq!(streamer.active_count(),169);let exact=active_sections(&w,&streamer);
    assert_eq!(exact,vec![(center,13),(center,14)]);
    assert_eq!(legacy,169*SECTIONS_PER_CHUNK);
    let old_visits=legacy*3;let new_visits=exact.len()*3;assert!(new_visits<old_visits/100);
    println!("MYCELIUM_SECTION_WORK_OK actual_chunks=169 legacy_candidate_sections={legacy} exact_sections={} old_visits={old_visits} new_visits={new_visits} no_acer_claim=1",exact.len());
}
