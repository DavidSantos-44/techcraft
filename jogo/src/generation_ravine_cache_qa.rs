//! QA only: paired native generation and exact witnesses for column-local ridge reuse.
//! The prior surface profiler used three seeds / 27 chunks and a block digest.
//! Preserve that corpus; add deterministic high/low neighboring chunks and full
//! chunk metadata + ordered mesh witnesses. Timing excludes witnesses.
use super::*;
use crate::meshing::{ChunkSnapshot, Mesh, Vertex, mesh_snapshot_sections_with_models};
use std::{collections::BTreeSet, hint::black_box, time::Instant};

const OLD: [(u64,i32,i32);3] = [(61,0,0),(7,-1,-1),(10972397103727567392,21,-16)];

fn gen<const CACHE:bool>(seed:u64,pos:ChunkPos)->Chunk {
    generate_chunk_river::<true,true,true,false,CACHE>(seed,pos,&mut Vec::new())
}
fn clear() {
    crate::geography::clear_river_cache();
    RIVER_GRADE_CACHE.get_or_init(Default::default).lock().unwrap().clear();
}
fn cohorts()->(Vec<(u64,ChunkPos)>,Vec<(u64,ChunkPos)>) {
    let mut high=Vec::new();let mut low=Vec::new();
    for (seed,cx,cz) in OLD {
        // Select with the existing deterministic BASE height, never candidate
        // geometry/time. Neighbor adds seam coverage; bounded 49 probes/seed.
        let mut candidates=Vec::new();
        for dz in -3..=3 {for dx in -3..=3 {
            let p=ChunkPos::new(cx+dx*12,cz+dz*12);
            let (x,z)=p.origin();
            candidates.push((crate::geography::base_height(seed,x+8,z+8),p));
        }}
        candidates.sort_by(|a,b|a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let hp=candidates.last().unwrap().1;let lp=candidates.first().unwrap().1;
        high.extend([(seed,hp),(seed,hp.offset(1,0))]);
        low.extend([(seed,lp),(seed,lp.offset(1,0))]);
    }
    assert_eq!(high.len(),6);assert_eq!(low.len(),6);
    let eligible=|rows:&[(u64,ChunkPos)]|rows.iter().map(|&(seed,p)|{
        let (ox,oz)=p.origin();
        (0..16).flat_map(|z|(0..16).map(move|x|(x,z)))
            .filter(|&(x,z)|terrain_height(seed,ox+x,oz+z)>=SEA_LEVEL+4).count()
    }).sum::<usize>();
    let (hi,lo)=(eligible(&high),eligible(&low));
    println!("RAVINE_COHORT_OK high_chunks=6 low_chunks=6 high_eligible={hi} low_eligible={lo}");
    assert!(hi>=6*128,"fixture must contain highland columns, got {hi}");
    assert!(lo<=6*64,"fixture lowlands too elevated, got {lo}");
    (high,low)
}

#[test]
fn ravine_column_predicate_exact() {
    // Coverage includes ineligible surfaces, sea transition, elevated terrain,
    // both coordinate signs, and every vertical cell including endpoints.
    let mut old_calls=0usize;let mut new_calls=0usize;let mut hits=0usize;let mut cells=0usize;
    for (seed,cx,cz) in OLD {for dz in -16..=16 {for dx in -16..=16 {
        let (x,z)=(cx*16+dx,cz*16+dz);
        for h in [SEA_LEVEL-4,SEA_LEVEL+3,SEA_LEVEL+4,SEA_LEVEL+30,220] {
            let mut cache=None;
            for y in 0..WORLD_HEIGHT {
                let eligible=y<=h-2&&y>=h-34&&h>=SEA_LEVEL+4;
                old_calls+=usize::from(eligible);
                let uncomputed=cache.is_none();
                let a=is_ravine(seed,x,y,z,h);
                let b=is_ravine_column_cached(seed,x,y,z,h,&mut cache);
                assert_eq!(a,b,"seed={seed} ({x},{y},{z}) h={h}");
                new_calls+=usize::from(uncomputed&&cache.is_some());hits+=usize::from(a);cells+=1;
            }
        }
    }}}
    assert!(hits>0);
    // Each eligible column computes exactly once instead of 33 times.
    assert_eq!(old_calls,new_calls*33);
    println!("RAVINE_PREDICATE_OK cells={cells} hits={hits} ridge_old={old_calls} ridge_new={new_calls} reduction=33x cache_bytes={}",std::mem::size_of::<Option<f32>>());
}

struct Digest(u64);
impl Digest {
    fn new()->Self{Self(0xcbf29ce484222325)}
    fn bytes(&mut self,v:&[u8]){for b in v{self.0=(self.0^u64::from(*b)).wrapping_mul(0x100000001b3);}}
    fn n(&mut self,n:u64){self.bytes(&n.to_le_bytes());}
}
fn chunk_witness(c:&Chunk,reg:&BlockRegistry,d:&mut Digest) {
    d.n(c.pos.x as u64);d.n(c.pos.z as u64);
    for id in c.blocks(){d.bytes(&id.0.to_le_bytes());}
    d.bytes(c.sky_light());d.bytes(c.block_light());
    for s in c.section_summaries(){
        for n in [s.non_air,s.opaque,s.emissive,s.full_cube,s.opaque_full_cube]{d.bytes(&n.to_le_bytes());}
        for n in s.id_mask{d.n(n);}
        d.n(u64::from(s.has_unknown_id));
    }
    d.n(u64::from(c.river_columns().is_some()));
    if let Some(cols)=c.river_columns(){for n in cols{d.bytes(&n.to_le_bytes());}}
    d.n(u64::from(c.aquifer_perimeter().is_some()));
    if let Some(cols)=c.aquifer_perimeter(){for n in cols{d.bytes(&n.to_le_bytes());}}
    for z in 0..16{for x in 0..16{d.n(c.surface_height(x,z,reg) as u64);}}
    let dispensers=c.natural_dispensers().collect::<Vec<_>>();
    d.n(dispensers.len() as u64);for p in dispensers{d.n(p.x as u64);d.n(p.y as u64);d.n(p.z as u64);}
    d.n(u64::from(c.dirty));d.n(u64::from(c.edited));d.n(u64::from(c.reopened_flow_mask));d.n(u64::from(c.reopened_flow_cursor));
    #[cfg(feature="qa-cidade-ancestral")]
    {d.n(c.ecos.len() as u64);for &n in &c.ecos{d.n(u64::from(n));}
     d.n(c.gritadores_naturais.len() as u64);for &n in &c.gritadores_naturais{d.n(u64::from(n));}
     d.n(u64::from(c.cidade_qa));}
}
fn exact_chunks(a:&Chunk,b:&Chunk,reg:&BlockRegistry,da:&mut Digest,db:&mut Digest) {
    assert_eq!(a.pos,b.pos);assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
    assert_eq!(a.section_summaries(),b.section_summaries());assert_eq!(a.river_columns(),b.river_columns());assert_eq!(a.aquifer_perimeter(),b.aquifer_perimeter());
    for z in 0..16 {for x in 0..16{assert_eq!(a.surface_height(x,z,reg),b.surface_height(x,z,reg));}}
    assert_eq!(a.natural_dispensers().collect::<Vec<_>>(),b.natural_dispensers().collect::<Vec<_>>());
    assert_eq!((a.dirty,a.edited,a.reopened_flow_mask,a.reopened_flow_cursor),(b.dirty,b.edited,b.reopened_flow_mask,b.reopened_flow_cursor));
    #[cfg(feature="qa-cidade-ancestral")]
    {assert_eq!(a.ecos,b.ecos);assert_eq!(a.gritadores_naturais,b.gritadores_naturais);assert_eq!(a.cidade_qa,b.cidade_qa);}
    chunk_witness(a,reg,da);chunk_witness(b,reg,db);
}
fn words(v:&Vertex)->[u32;15]{
    [v.position[0].to_bits(),v.position[1].to_bits(),v.position[2].to_bits(),
     v.normal[0].to_bits(),v.normal[1].to_bits(),v.normal[2].to_bits(),
     v.color[0].to_bits(),v.color[1].to_bits(),v.color[2].to_bits(),v.color[3].to_bits(),
     v.uv[0].to_bits(),v.uv[1].to_bits(),v.tile,v.light[0].to_bits(),v.light[1].to_bits()]
}
fn mesh_witness(a:&[Mesh],b:&[Mesh],da:&mut Digest,db:&mut Digest)->usize{
    assert_eq!(a.len(),b.len());let mut quads=0;
    for (a,b) in a.iter().zip(b){
        for (av,bv,ai,bi) in [(&a.vertices,&b.vertices,&a.indices,&b.indices),(&a.transparent_vertices,&b.transparent_vertices,&a.transparent_indices,&b.transparent_indices)] {
            assert_eq!(av.len(),bv.len());assert_eq!(ai,bi);
            da.n(av.len() as u64);db.n(bv.len() as u64);da.n(ai.len() as u64);db.n(bi.len() as u64);
            for (av,bv) in av.iter().zip(bv){let a=words(av);let b=words(bv);assert_eq!(a,b);
                for n in a{da.bytes(&n.to_le_bytes());}for n in b{db.bytes(&n.to_le_bytes());}}
            for &n in ai{da.bytes(&n.to_le_bytes());}for &n in bi{db.bytes(&n.to_le_bytes());}
            quads+=ai.len()/6;
        }
    }quads
}
fn timed<const CACHE:bool>(s:u64,p:ChunkPos)->(Chunk,u128){
    let begin=Instant::now();let c=black_box(gen::<CACHE>(s,p));(c,begin.elapsed().as_nanos())
}
fn pct(v:&mut [u128],q:usize)->f64{v.sort_unstable();v[(v.len()*q).div_ceil(100)-1]as f64/1e6}

#[test]
#[ignore="paired full generation and exact chunk/mesh benchmark; run isolated, optimized"]
fn ravine_column_native_trace() {
    let (high,low)=cohorts();
    let mut cases=BTreeSet::new();
    for (s,x,z) in OLD{for dz in -1..=1{for dx in -1..=1{cases.insert((s,ChunkPos::new(x+dx,z+dz)));}}}
    cases.extend(high.iter().copied());cases.extend(low.iter().copied());
    let reg=BlockRegistry::new();let (mut a,mut b,mut ma,mut mb)=(Digest::new(),Digest::new(),Digest::new(),Digest::new());
    let mut quads=0usize;
    for &(s,p) in &cases{
        let old=gen::<false>(s,p);let new=gen::<true>(s,p);
        exact_chunks(&old,&new,&reg,&mut a,&mut b);
        let snap=|c:&Chunk|ChunkSnapshot::capture_tinted(c,|_|crate::block::AIR,|_|(15,0),Some(s));
        quads+=mesh_witness(&mesh_snapshot_sections_with_models(&snap(&old),&reg,None),&mesh_snapshot_sections_with_models(&snap(&new),&reg,None),&mut ma,&mut mb);
    }
    assert_eq!(a.0,b.0);assert_eq!(ma.0,mb.0);assert!(quads>0);
    // Cold reruns independently reset both geo and edge caches; compare
    // identical results with each other and the warmed route (not timed).
    for &(s,p) in &[high[0],low[0]]{
        let warm=gen::<false>(s,p);clear();let old=gen::<false>(s,p);clear();let new=gen::<true>(s,p);
        let(mut q,mut r)=(Digest::new(),Digest::new());exact_chunks(&old,&new,&reg,&mut q,&mut r);assert_eq!(q.0,r.0);
        let(mut q,mut r)=(Digest::new(),Digest::new());exact_chunks(&warm,&new,&reg,&mut q,&mut r);assert_eq!(q.0,r.0);
    }
    // The opt-in natural-bees generator is also a caller; preserve provenance.
    let(s,p)=high[0];let(mut na,mut nb)=(Vec::new(),Vec::new());
    let old=generate_chunk_river::<true,true,true,true,false>(s,p,&mut na);
    let new=generate_chunk_river::<true,true,true,true,true>(s,p,&mut nb);
    let(mut q,mut r)=(Digest::new(),Digest::new());exact_chunks(&old,&new,&reg,&mut q,&mut r);assert_eq!(na,nb);assert_eq!(q.0,r.0);
    let selected=generate_chunk(s,p);
    let direct=gen::<{cfg!(feature="qa-ravine-column-cache")}>(s,p);
    let(mut q,mut r)=(Digest::new(),Digest::new());exact_chunks(&selected,&direct,&reg,&mut q,&mut r);assert_eq!(q.0,r.0);
    println!("RAVINE_NATIVE_EXACT_OK chunks={} blocks={} light={} quads={quads} chunk_hash={:016x} mesh_hash={:016x} metadata=1 order=1 cold=2 natural_bees=1 feature={}",cases.len(),cases.len()*65536,cases.len()*131072,a.0,ma.0,u8::from(cfg!(feature="qa-ravine-column-cache")));
    // Warm both implementations before timing; alternate order to reduce
    // systematic first/second effects. The current runtime generator itself
    // is timed, not a synthetic ridge loop, and witnesses are outside timer.
    let mut veto=false;
    for (label,cases) in [("high",high),("low",low)]{
        for &(s,p) in &cases{black_box(gen::<false>(s,p));black_box(gen::<true>(s,p));}
        let(mut old,mut new)=(Vec::new(),Vec::new());
        for rep in 0..8 {for (i,&(s,p)) in cases.iter().enumerate(){
            let((a,ta),(b,tb))=if (rep+i)%2==0{(timed::<false>(s,p),timed::<true>(s,p))}
                else{let b=timed::<true>(s,p);let a=timed::<false>(s,p);(a,b)};
            assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
            assert_eq!(a.section_summaries(),b.section_summaries());assert_eq!(a.river_columns(),b.river_columns());assert_eq!(a.aquifer_perimeter(),b.aquifer_perimeter());
            old.push(ta);new.push(tb);
        }}
        let (a50,a95,b50,b95)=(pct(&mut old,50),pct(&mut old,95),pct(&mut new,50),pct(&mut new,95));
        let gain=100.0*(a50-b50)/a50;let pass=if label=="high"{gain>=5.0}else{gain>=-5.0};veto|=!pass;
        println!("RAVINE_NATIVE_AB cohort={label} pairs={} old_p50_ms={a50:.5} old_p95_ms={a95:.5} new_p50_ms={b50:.5} new_p95_ms={b95:.5} gain_percent={gain:.2} pass={} exact=1",old.len(),u8::from(pass));
    }
    println!("RAVINE_NATIVE_GATE_OK veto={}",u8::from(veto));assert!(!veto,"predeclared generation gain/regression veto");
}

#[test]
fn ravine_column_public_route_exact() {
    let (seed,x,z)=OLD[2];let p=ChunkPos::new(x,z);
    let baseline=gen::<false>(seed,p);let public=generate_chunk(seed,p);
    let(mut a,mut b)=(Digest::new(),Digest::new());let reg=BlockRegistry::new();
    exact_chunks(&baseline,&public,&reg,&mut a,&mut b);assert_eq!(a.0,b.0);
    println!("RAVINE_PUBLIC_ROUTE_OK feature={} hash={:016x} exact=1",u8::from(cfg!(feature="qa-ravine-column-cache")),a.0);
}
