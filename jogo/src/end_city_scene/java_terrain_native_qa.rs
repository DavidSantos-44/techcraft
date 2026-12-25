//! Native worker bridge for the bit-exact Java End terrain candidate.
//! Preserve the already-tested central arena while using unshifted
//! Java world Y in every outer chunk. The void separates the profiles.
//! Only the outer base terrain is replaced in this isolated profile.
//! No old EAP1 save can contain this new terrain identity.
use crate::{block::{AIR,VOID_STONE,BlockRegistry},chunk::{Chunk,ChunkPos,CHUNK_SIZE},
    dimension::Dimension,end_blended_java_qa::EndTerrainDensity,light};
pub(super) const Y_OFFSET:i32=0;
pub(super) struct JavaTerrain{base:u64,noise:EndTerrainDensity,#[cfg(feature="qa-end-small-islands")]zoom:u64}
impl JavaTerrain{
    pub(super) fn new(base:u64)->Self{Self{base,noise:EndTerrainDensity::new(base),#[cfg(feature="qa-end-small-islands")]zoom:crate::end_decoration_random_qa::zoom_seed(base)}}
    pub(super) fn base_seed(&self)->u64{self.base}
    pub(super) fn density(&self)->&EndTerrainDensity{&self.noise}
    pub(super) fn derived_seed(&self)->u64{Dimension::Final.seed_for(self.base)}
    #[cfg(feature="qa-end-small-islands")]
    pub(super) fn small_centers(&self,center:ChunkPos)->Option<Vec<crate::math::IVec3>>{
        let mut points=crate::end_small_islands_java_qa::nearby_centers(self.base,self.zoom,center,24,
            |q|Some(self.noise.biome(q.x.checked_mul(4)?,q.z.checked_mul(4)?)))?;
        // Only offer islands that stand above the native base terrain,
        // not a decoration hidden inside an already large landmass.
        points.retain(|p|self.noise.top(p.x,p.z)<p.y);
        Some(points)
    }
    pub(super) fn generate(&self,at:ChunkPos)->Option<Chunk>{
        let max=crate::dimension::WORLD_LIMIT/CHUNK_SIZE;
        if !(-max..=max).contains(&at.x)||!(-max..=max).contains(&at.z){return None;}
        let (ox,oz)=at.origin();
        // Central arena, arrival platform and crystal positions remain
        // exact to the approved legacy geometry. No old outer rewards.
        if ox<=64&&ox>= -80&&oz<=64&&oz>= -80{
            return Some(crate::generation::generate_final_chunk_without_legacy_rewards(self.derived_seed(),at));
        }
        let mask=self.noise.chunk_mask(at)?;
        let mut chunk=Chunk::new(at);
        for y in 0..128{for z in 0..16{for x in 0..16{
            if mask.solid(x,y,z){chunk.set(x as i32,Y_OFFSET+y as i32,z as i32,VOID_STONE);}
        }}}
        // Raw-generation End island feature precedes city structure
        // writes. Only the signed corrected profile enables it.
        #[cfg(feature="qa-end-small-islands")]
        for p in crate::end_small_islands_java_qa::for_chunk(self.base,self.zoom,at,|q|Some(self.noise.biome(q.x.checked_mul(4)?,q.z.checked_mul(4)?)))?{
            chunk.set(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16),VOID_STONE);
        }
        // Chorus remains separately evidence-gated; never invent plants.

        light::compute_chunk_light_ambient(&mut chunk,&BlockRegistry::new(),|_|(AIR,9,0),Some(9));
        chunk.dirty=true;chunk.edited=false;
        Some(chunk)
    }
}
#[test]
fn end_java_terrain_native_workers_and_legacy_arena(){
    use crate::{end_city_scene::EndCityWorkerPlan,math::IVec3,block::{STONE,CHEST,END_CRYSTAL},world::World,jobs::GenerationPool};
    use std::{sync::Arc,time::{Instant,Duration}};
    let base=42;let mut world=World::new_dimension(base,Dimension::Final);let seed=world.seed;
    let new=Arc::new(EndCityWorkerPlan::java_terrain_qa(base));assert!(new.matches_seed(seed));assert!(world.bind_end_city_plan(Arc::clone(&new)));
    assert!(new.to_persisted_bytes().is_err());assert!(new.to_archipelago_bytes().is_err());
    let sampler=EndTerrainDensity::new(base);
    let central=[ChunkPos::new(0,0),ChunkPos::new(3,0),ChunkPos::new(-2,2)];
    for p in central{let a=crate::generation::generate_final_chunk_without_legacy_rewards(seed,p);let b=new.new_chunk(p);
        assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());}
    // Removed eight old fixed-ring islands, now true Java gap.
    #[cfg(not(feature="qa-end-small-islands"))]
    for (x,z,_,_) in crate::endgame::outer_islands(seed){
        let chunk=new.new_chunk(ChunkPos::from_world(x,z));assert!(chunk.blocks().iter().all(|&v|v==AIR));
    }
    let mut positions=Vec::new();let(mut solid,mut empty)=(0,0);
    for (x,z) in [(65,64),(-66,65),(1000,-1000),(-2001,-2001),(78,13),(-119,45),(111,222),(-90,-90),(99,-50)]{
        let at=ChunkPos::new(x,z);let chunk=new.new_chunk(at);let mask=sampler.chunk_mask(at).unwrap();let mut count=0;
        #[cfg(feature="qa-end-small-islands")]
        let stamps=crate::end_small_islands_java_qa::for_chunk(base,crate::end_decoration_random_qa::zoom_seed(base),at,
            |q|Some(sampler.biome(q.x*4,q.z*4))).unwrap().into_iter().collect::<std::collections::HashSet<_>>();
        let (ox,oz)=at.origin();
        for y in 0..crate::chunk::WORLD_HEIGHT{for z in 0..16{for x in 0..16{
            let base_solid=(Y_OFFSET..Y_OFFSET+128).contains(&y)&&mask.solid(x as usize,(y-Y_OFFSET)as usize,z as usize);
            #[cfg(feature="qa-end-small-islands")]
            let base_solid=base_solid||stamps.contains(&IVec3::new(ox+x,y,oz+z));
            let expected=if base_solid{count+=1;VOID_STONE}else{AIR};
            assert_eq!(chunk.get(x,y,z),expected);
        }}}
        assert!(!chunk.blocks().contains(&CHEST));assert!(!chunk.blocks().contains(&END_CRYSTAL));
        if count>0{solid+=1}else{empty+=1;}positions.push(at);
    }
    assert!(solid>0&&empty>0);
    let mut pool=GenerationPool::with_end_city_preview(3,Arc::clone(&new));
    for p in positions.iter().rev(){pool.submit_dimension(Dimension::Final,seed,*p);}
    let limit=Instant::now()+Duration::from_secs(15);
    let edit_at=positions[0];let (x,z)=edit_at.origin();let edit=IVec3::new(x,Y_OFFSET+125,z);
    world.ensure_chunk(edit_at);world.set_block(edit,STONE);
    let mut count=0;
    for _ in &positions{
        let (dim,s,c)=loop{if let Some(row)=pool.try_recv(){break row;}assert!(Instant::now()<limit);std::thread::yield_now();};
        assert_eq!((dim,s),(Dimension::Final,seed));assert_eq!(c.blocks(),new.new_chunk(c.pos).blocks());
        if c.pos==edit_at{assert!(!world.insert_generated_chunk(c));assert_eq!(world.get_block(edit),STONE);}
        else{assert!(world.insert_generated_chunk(c));count+=1;}
    }
    let wrong=EndCityWorkerPlan::generate_for(Some(new.as_ref()),Dimension::Final,seed^1,positions[0]);
    assert_eq!(wrong.blocks(),crate::generation::generate_final_chunk(seed^1,positions[0]).blocks());
    println!("END_JAVA_TERRAIN_NATIVE_OK central_exact=3 fixed_ring_disabled=1 outer_chunks={} solid={solid} empty={empty} y_offset={Y_OFFSET} workers=3 accepted={count} late_edit_preserved=1 old_codec_refused=2 other_seed_legacy=1 no_fake_rewards=1",positions.len());
}
