//! Exact native kernel witnesses. No GPU, user worlds, ordering changes or
//! scheduling changes; full light channels and border callback order are checked.
use super::*;
use crate::{block::{AIR,STONE,GRASS,WATER,LEAVES,TORCH,GLOWSTONE},chunk::ChunkPos,dimension::Dimension};
use std::{cell::RefCell,hint::black_box,time::Instant};
const CELLS:usize=65536;
type TupleStack=Vec<(i32,i32,i32)>;
type Channels=(Vec<u8>,Vec<u8>);

#[test]
fn light_packed_indices_and_order_exact(){
    let(mut old,mut new)=(TupleStack::new(),PackedLightStack::default());
    let mut neighbors=0usize;
    for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
        let i=Chunk::cell_index(x,y,z);assert_eq!(i,(y as usize)*256+(z as usize)*16+x as usize);
        for (dir,(dx,dy,dz)) in DIRS.into_iter().enumerate(){
            let (nx,ny,nz)=(x+dx,y+dy,z+dz);
            let oracle=Chunk::in_bounds(nx,ny,nz).then(||Chunk::cell_index(nx,ny,nz));
            assert_eq!(packed_neighbor(i,dir),oracle,"cell={i} direction={dir}");neighbors+=usize::from(oracle.is_some());
        }
        old.push_cell((x,y,z));new.push_cell((x,y,z));
    }}}
    assert_eq!(old.len(),CELLS);assert_eq!(new.0.len(),CELLS);
    while let Some((x,y,z))=old.pop(){assert_eq!(new.0.pop().map(usize::from),Some(Chunk::cell_index(x,y,z)));}
    assert!(new.0.is_empty());
    println!("LIGHT_PACKED_ORDER_OK cells={CELLS} neighbors={neighbors} tuple_bytes={} packed_bytes={} lifo=1 direction=1",std::mem::size_of::<(i32,i32,i32)>(),std::mem::size_of::<u16>());
}

#[derive(Clone,Copy)]
enum Boundary{Zero,Varied}
fn sample(p:IVec3,kind:Boundary)->(BlockId,u8,u8){
    match kind{
        Boundary::Zero=>(AIR,0,0),
        Boundary::Varied=>(AIR,p.y.rem_euclid(16) as u8,(p.x+p.z).rem_euclid(16) as u8),
    }
}
struct Fixture{chunk:Chunk,ambient:Option<u8>,boundary:Boundary}
fn fixtures()->(Vec<Fixture>,Vec<Fixture>,Vec<Fixture>){
    let mut heavy=Vec::new();
    for (seed,x,z) in [(61u64,0,0),(7,-1,-1),(10972397103727567392,21,-16)]{
        for dx in [0,1]{
            let c=crate::generation::generate_chunk(seed,ChunkPos::new(x+dx,z));
            heavy.push(Fixture{chunk:c,ambient:None,boundary:Boundary::Varied});
        }
    }
    let infernal=crate::generation::generate_chunk_for(Dimension::Infernal,23,ChunkPos::new(-2,-3));
    heavy.push(Fixture{chunk:infernal,ambient:Dimension::Infernal.ambient_sky_light(),boundary:Boundary::Varied});
    // Existing cell-by-cell oracle terrain: solid subsoil, torch corridor,
    // lake, canopy, top/bottom and side/corner sources.
    let mut cave=Chunk::new(ChunkPos::new(1,1));
    for y in 0..100{for z in 0..16{for x in 0..16{cave.set(x,y,z,STONE);}}}
    for x in 0..16{cave.set(x,40,8,AIR);cave.set(x,41,8,AIR);}
    cave.set(3,40,8,TORCH);cave.set(0,40,8,TORCH);
    for z in 0..16{for x in 0..16{cave.set(x,100,z,GRASS);}}
    for z in 4..10{for x in 4..10{cave.set(x,101,z,WATER);cave.set(x,110,z,LEAVES);}}
    for y in 100..200{cave.set(15,y,15,STONE);}
    cave.set(15,200,15,TORCH);cave.set(0,0,0,GLOWSTONE);cave.set(15,255,15,GLOWSTONE);
    heavy.push(Fixture{chunk:cave.clone(),ambient:None,boundary:Boundary::Varied});
    heavy.push(Fixture{chunk:cave,ambient:Some(7),boundary:Boundary::Varied});
    // Dense but deterministic propagation stress, including a ceiling opening
    // and mixed attenuation without exotic IDs or modified block classes.
    let mut mixed=Chunk::new(ChunkPos::new(-5,4));
    for z in 0..16{for x in 0..16{
        if (x+z)%7!=0{mixed.set(x,150,z,STONE);}
        mixed.set(x,30,z,STONE);
        for y in (32..150).step_by(9){
            let id=match (x*5+z*3+y)%29{0=>GLOWSTONE,1=>TORCH,2..=4=>WATER,5..=9=>LEAVES,_=>AIR};
            if id!=AIR{mixed.set(x,y,z,id);}
        }
    }}
    heavy.push(Fixture{chunk:mixed,ambient:None,boundary:Boundary::Varied});
    let low=vec![
        Fixture{chunk:Chunk::new(ChunkPos::new(8,-9)),ambient:None,boundary:Boundary::Zero},
        Fixture{chunk:Chunk::new(ChunkPos::new(-8,9)),ambient:Some(7),boundary:Boundary::Zero},
        Fixture{chunk:Chunk::from_blocks(ChunkPos::new(0,-4),vec![STONE;CELLS]).unwrap(),ambient:None,boundary:Boundary::Zero},
    ];
    // Additional conservative-selector controls, not a replacement of
    // the original three low-work fixtures: flat floor (one mixed
    // section), emissive fully sealed in solid, and empty chunk with
    // bright border (may propagate heavily but baseline fallback is safe).
    let mut flat=Chunk::new(ChunkPos::new(4,5));
    for z in 0..16{for x in 0..16{flat.set(x,40,z,STONE);}}
    let mut sealed=Chunk::from_blocks(ChunkPos::new(-4,5),vec![STONE;CELLS]).unwrap();
    sealed.set(8,100,8,GLOWSTONE);
    let simple=vec![
        Fixture{chunk:flat,ambient:None,boundary:Boundary::Zero},
        Fixture{chunk:sealed,ambient:None,boundary:Boundary::Zero},
        Fixture{chunk:Chunk::new(ChunkPos::new(4,-5)),ambient:None,boundary:Boundary::Varied},
    ];
    (heavy,low,simple)
}
fn channels(v:u8)->Channels{(vec![v;CELLS],vec![v;CELLS])}
fn kernel<Q:LightStack,F:Fn(IVec3)->(BlockId,u8,u8)>(f:&Fixture,t:&mut Channels,border:F,reset:bool){
    compute_light_into_with::<F,Q>(LightTarget{blocks:f.chunk.blocks(),sky:&mut t.0,block:&mut t.1},
        f.chunk.section_summaries(),f.chunk.pos.origin(),border,f.ambient,reset);
}
fn kernel_hybrid<F:Fn(IVec3)->(BlockId,u8,u8)>(f:&Fixture,t:&mut Channels,border:F,reset:bool){
    compute_light_into_hybrid(LightTarget{blocks:f.chunk.blocks(),sky:&mut t.0,block:&mut t.1},
        f.chunk.section_summaries(),f.chunk.pos.origin(),border,f.ambient,reset);
}
#[test]
fn light_hybrid_selector_exact(){
    let(heavy,low,simple)=fixtures();
    let packed=|v:&[Fixture]|v.iter().filter(|f|packed_stack_eligible(f.chunk.section_summaries())).count();
    let(h,l,s)=(packed(&heavy),packed(&low),packed(&simple));
    assert!(h>=6,"representative heavy cohort lost packed route");
    assert_eq!((l,s),(0,0));
    println!("LIGHT_HYBRID_SELECTOR_OK heavy_packed={h} heavy_total={} low_tuple={} simple_tuple={}",heavy.len(),low.len(),simple.len());
}
struct Digest(u64);
impl Digest{
    fn new()->Self{Self(0xcbf29ce484222325)}
    fn bytes(&mut self,v:&[u8]){for b in v{self.0=(self.0^u64::from(*b)).wrapping_mul(0x100000001b3);}}
    fn point(&mut self,p:IVec3){for n in [p.x,p.y,p.z]{self.bytes(&n.to_le_bytes());}}
}
#[test]
fn light_packed_native_exact(){
    let(heavy,low,simple)=fixtures();let reg=BlockRegistry::new();
    let(mut a,mut b,mut oa,mut ob)=(Digest::new(),Digest::new(),Digest::new(),Digest::new());let mut callbacks=0usize;let mut fixtures=0usize;
    for f in heavy.iter().chain(&low).chain(&simple){
        let(mut old,mut new)=(channels(0xee),channels(0xdd));
        let c1=RefCell::new(Vec::new());let c2=RefCell::new(Vec::new());
        kernel::<TupleStack,_>(f,&mut old,|p|{c1.borrow_mut().push(p);sample(p,f.boundary)},true);
        kernel::<PackedLightStack,_>(f,&mut new,|p|{c2.borrow_mut().push(p);sample(p,f.boundary)},true);
        assert_eq!(old,new);let(v1,v2)=(c1.into_inner(),c2.into_inner());assert_eq!(v1,v2);callbacks+=v1.len();
        for p in v1{oa.point(p);}for p in v2{ob.point(p);}
        a.bytes(&old.0);a.bytes(&old.1);b.bytes(&new.0);b.bytes(&new.1);
        // Fresh draft and reset of a reused/prefilled draft must agree.
        let mut fresh=channels(0);kernel::<PackedLightStack,_>(f,&mut fresh,|p|sample(p,f.boundary),false);assert_eq!(fresh,old);
        let mut hybrid=channels(0xbb);kernel_hybrid(f,&mut hybrid,|p|sample(p,f.boundary),true);assert_eq!(hybrid,old);
        let draft=draft_chunk_light(&f.chunk,|p|sample(p,f.boundary),f.ambient);assert_eq!(draft,old);
        let mut reused=channels(0xcc);recompute_draft(&f.chunk,&mut reused,|p|sample(p,f.boundary),f.ambient);assert_eq!(reused,old);
        let mut public=f.chunk.clone();compute_chunk_light_ambient(&mut public,&reg,|p|sample(p,f.boundary),f.ambient);
        assert_eq!(public.sky_light(),old.0.as_slice());assert_eq!(public.block_light(),old.1.as_slice());
        assert_eq!(public.blocks(),f.chunk.blocks());assert_eq!(public.section_summaries(),f.chunk.section_summaries());
        fixtures+=1;
    }
    assert_eq!(a.0,b.0);assert_eq!(oa.0,ob.0);assert!(callbacks>0);
    #[cfg(feature="qa-light-boundary-closure")] let side=u8::from(direct_sky_enabled());
    #[cfg(not(feature="qa-light-boundary-closure"))] let side=0u8;
    println!("LIGHT_HYBRID_NATIVE_EXACT_OK fixtures={fixtures} bytes={} callbacks={callbacks} light_hash={:016x} order_hash={:016x} public=1 draft=1 reset=1 order=1 direct_sky={side} feature={}",fixtures*CELLS*2,a.0,oa.0,u8::from(cfg!(feature="qa-light-hybrid-stack")));
}
fn batch<Q:LightStack>(cases:&[Fixture],targets:&mut[Channels],repeat:usize)->u128{
    let start=Instant::now();
    for _ in 0..repeat{for(f,t)in cases.iter().zip(&mut *targets){
        kernel::<Q,_>(f,t,|p|sample(p,f.boundary),true);black_box(&*t);
    }}
    start.elapsed().as_nanos()
}
fn batch_hybrid(cases:&[Fixture],targets:&mut[Channels],repeat:usize)->u128{
    let start=Instant::now();
    for _ in 0..repeat{for(f,t)in cases.iter().zip(&mut *targets){
        kernel_hybrid(f,t,|p|sample(p,f.boundary),true);black_box(&*t);
    }}
    start.elapsed().as_nanos()
}
fn pct(v:&mut[u128],p:usize)->f64{v.sort_unstable();v[(v.len()*p).div_ceil(100)-1]as f64/1e6}
#[test]
#[ignore="CPU kernel bench; independent exactness test first, optimized and isolated"]
fn light_hybrid_native_timing(){
    let(heavy,low,simple)=fixtures();let mut veto=false;
    for (label,cases,repeat) in [("heavy",heavy,1),("low",low,8),("simple",simple,1)]{
        let mut a=(0..cases.len()).map(|_|channels(0)).collect::<Vec<_>>();
        let mut b=(0..cases.len()).map(|_|channels(0)).collect::<Vec<_>>();
        batch::<TupleStack>(&cases,&mut a,repeat);batch_hybrid(&cases,&mut b,repeat);assert_eq!(a,b);
        let(mut old,mut new)=(Vec::new(),Vec::new());
        for i in 0..32{
            let(ta,tb)=if i%2==0{(batch::<TupleStack>(&cases,&mut a,repeat),batch_hybrid(&cases,&mut b,repeat))}
                else{let tb=batch_hybrid(&cases,&mut b,repeat);(batch::<TupleStack>(&cases,&mut a,repeat),tb)};
            assert_eq!(a,b);old.push(ta);new.push(tb);
        }
        let(a50,a95,b50,b95)=(pct(&mut old,50),pct(&mut old,95),pct(&mut new,50),pct(&mut new,95));let gain=100.0*(a50-b50)/a50;
        let pass=if label=="heavy"{gain>=8.0}else{gain>=-5.0};veto|=!pass;
        println!("LIGHT_HYBRID_NATIVE_AB cohort={label} fixtures={} pairs=32 per_batch={repeat} old_p50_ms={a50:.5} old_p95_ms={a95:.5} new_p50_ms={b50:.5} new_p95_ms={b95:.5} gain_percent={gain:.2} pass={} exact=1",cases.len(),u8::from(pass));
    }
    println!("LIGHT_HYBRID_NATIVE_GATE_OK veto={}",u8::from(veto));assert!(!veto,"predeclared hybrid relight gain/regression veto");
}
