//! Structural potential profile only. Real greedy read trace is replayed
//! against original snapshot and a section-local typed ID/flags halo;
//! no actual meshing selection or runtime behavior changes.
use super::*;
use std::{hint::black_box,time::Instant};
const EDGE:usize=18;const CELLS:usize=EDGE*EDGE*EDGE;
const ELIGIBLE:u8=1<<5;const OPAQUE:u8=1<<4;
#[derive(Clone,Copy)]
enum Kind{Own,Neighbor,Ao}
#[derive(Clone,Copy)]
pub(super) struct ReadTrace{c:[i32;3],kind:Kind}
impl ReadTrace{
    pub(super) fn own(c:[i32;3])->Self{Self{c,kind:Kind::Own}}
    pub(super) fn neighbor(c:[i32;3])->Self{Self{c,kind:Kind::Neighbor}}
    pub(super) fn ao(c:[i32;3])->Self{Self{c,kind:Kind::Ao}}
}
fn eligible(id:BlockId,models:Option<&crate::vanilla_model::ModelBake>)->bool{
    !id.is_air()&&!models.is_some_and(|m|m.has_model(id))&&is_full_cube(id)
}
fn original(r:ReadTrace,s:&ChunkSnapshot,models:Option<&crate::vanilla_model::ModelBake>,table:&[crate::chunk::BlockClass])->u32{
    let id=s.get(r.c);
    match r.kind{
        Kind::Own=>u32::from(id.0)|(u32::from(eligible(id,models))<<16),
        Kind::Neighbor=>u32::from(id.0)|(u32::from(classify(table,id).opaque)<<16),
        Kind::Ao=>u32::from(classify(table,id).opaque),
    }
}
struct Halo{y_min:i32,ids:Vec<BlockId>,flags:Vec<u8>}
impl Halo{
    fn build(s:&ChunkSnapshot,y_min:i32,models:Option<&crate::vanilla_model::ModelBake>,table:&[crate::chunk::BlockClass])->Self{
        let mut ids=Vec::with_capacity(CELLS);let mut flags=Vec::with_capacity(CELLS);
        for y in y_min-1..=y_min+16{for z in -1..=16{for x in -1..=16{
            let id=s.get([x,y,z]);let class=classify(table,id);
            debug_assert!(class.emission<=15);
            ids.push(id);flags.push(class.emission|if class.opaque{OPAQUE}else{0}|if eligible(id,models){ELIGIBLE}else{0});
        }}}
        assert_eq!(ids.len(),CELLS);assert_eq!(flags.len(),CELLS);
        Self{y_min,ids,flags}
    }
    #[inline]
    fn index(&self,[x,y,z]:[i32;3])->usize{
        debug_assert!((-1..=16).contains(&x)&&(-1..=16).contains(&z)&&(self.y_min-1..=self.y_min+16).contains(&y));
        ((y-self.y_min+1)as usize*EDGE+(z+1)as usize)*EDGE+(x+1)as usize
    }
    fn read(&self,r:ReadTrace)->u32{
        let i=self.index(r.c);let f=self.flags[i];
        match r.kind{
            Kind::Own=>u32::from(self.ids[i].0)|(u32::from(f&ELIGIBLE!=0)<<16),
            Kind::Neighbor=>u32::from(self.ids[i].0)|(u32::from(f&OPAQUE!=0)<<16),
            Kind::Ao=>u32::from(f&OPAQUE!=0),
        }
    }
    fn capacity_bytes(&self)->usize{self.ids.capacity()*std::mem::size_of::<BlockId>()+self.flags.capacity()}
}
#[derive(Default)]
pub(crate) struct HaloProfile{
    pub own:usize,pub neighbor:usize,pub ao:usize,pub active_sections:usize,pub build_reads:usize,pub peak_bytes:usize,
    pub old_ns:[u128;10],pub halo_ns:[u128;10],pub build_ns:[u128;10],
}
impl HaloProfile{
    pub fn add(&mut self,o:&Self){
        self.own+=o.own;self.neighbor+=o.neighbor;self.ao+=o.ao;self.active_sections+=o.active_sections;
        self.build_reads+=o.build_reads;self.peak_bytes=self.peak_bytes.max(o.peak_bytes);
        for i in 0..10{self.old_ns[i]+=o.old_ns[i];self.halo_ns[i]+=o.halo_ns[i];self.build_ns[i]+=o.build_ns[i];}
    }
}
fn old_pass(trace:&[ReadTrace],s:&ChunkSnapshot,models:Option<&crate::vanilla_model::ModelBake>,table:&[crate::chunk::BlockClass])->(u128,u64){
    let t=Instant::now();let mut sum=0u64;
    for &r in trace{sum=sum.wrapping_add(u64::from(original(black_box(r),s,models,table)));}
    (t.elapsed().as_nanos(),black_box(sum))
}
fn halo_pass(trace:&[ReadTrace],s:&ChunkSnapshot,y_min:i32,models:Option<&crate::vanilla_model::ModelBake>,table:&[crate::chunk::BlockClass])->(u128,u128,u64){
    let t=Instant::now();let halo=Halo::build(s,y_min,models,table);let build=t.elapsed().as_nanos();let mut sum=0u64;
    for &r in trace{sum=sum.wrapping_add(u64::from(halo.read(black_box(r))));}
    drop(halo);(t.elapsed().as_nanos(),build,black_box(sum))
}
pub(crate) fn qa_halo_profile_snapshot(s:&ChunkSnapshot,registry:&BlockRegistry,pairs:usize)->(Vec<Mesh>,HaloProfile){
    assert!((1..=10).contains(&pairs));
    let mut tint=TintCache::new(s.tint_seed,s.pos);tint.qa_halo_trace_enabled=true;
    let models=global_models();let table=class_table();let mut stats=HaloProfile::default();let mut meshes=Vec::new();
    for section in 0..SECTIONS_PER_CHUNK{
        let y0=section as i32*SECTION_HEIGHT;
        let mesh=mesh_impl(s.pos,registry,&|c|s.get(c),&|c|s.light(c),y0,y0+SECTION_HEIGHT,&tint,models,
            Some(&s.summaries),s.river_columns.as_deref(),&s.lit_furnaces,s.open_barrel,&s.candle_colors,&s.cobre_estados);
        meshes.push(mesh);
        let trace=std::mem::take(&mut *tint.qa_halo_trace.borrow_mut());
        if trace.is_empty(){continue;}
        stats.active_sections+=1;stats.build_reads+=CELLS;
        let halo=Halo::build(s,y0,models,table);stats.peak_bytes=stats.peak_bytes.max(halo.capacity_bytes());
        for &r in &trace{
            assert_eq!(original(r,s,models,table),halo.read(r));
            match r.kind{Kind::Own=>stats.own+=1,Kind::Neighbor=>stats.neighbor+=1,Kind::Ao=>stats.ao+=1}
        }
        drop(halo);
        for i in 0..pairs{
            let((a,x),(b,build,y))=if i%2==0{let a=old_pass(&trace,s,models,table);let b=halo_pass(&trace,s,y0,models,table);(a,b)}
                else{let b=halo_pass(&trace,s,y0,models,table);let a=old_pass(&trace,s,models,table);(a,b)};
            assert_eq!(x,y);stats.old_ns[i]+=a;stats.halo_ns[i]+=b;stats.build_ns[i]+=build;
        }
    }
    (meshes,stats)
}
