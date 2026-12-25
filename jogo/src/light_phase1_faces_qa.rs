//! Real FluidSystem two-phase job A/B. No changes to unit count, sort,
//! visibility publication, normal constructors or closure solver.
use super::*;
use crate::{block::{AIR,GLOWSTONE,STONE,WATER},chunk::{Chunk,ChunkPos,CHUNK_SIZE,WORLD_HEIGHT},dimension::Dimension,math::IVec3};
use std::time::Instant;

const CHANNEL_BYTES:usize=(CHUNK_SIZE*CHUNK_SIZE*WORLD_HEIGHT)as usize;
const FACE_CELLS:usize=(CHUNK_SIZE*WORLD_HEIGHT)as usize;
const DIRS:[(i32,i32);4]=[(1,0),(-1,0),(0,1),(0,-1)];
type Draft=(Vec<u8>,Vec<u8>);

fn draft_capacity(d:&Draft)->usize{d.0.capacity()+d.1.capacity()}
fn phase1_capacity(f:&FluidSystem)->usize{
    f.light_active.as_ref().map_or(0,|j|{
        let full=j.phase1.values().map(draft_capacity).sum::<usize>();
        let faces=j.phase1_faces.as_ref().map_or(0,|p|{
            draft_capacity(&p.scratch)+p.retained.values().map(|v|v.iter().map(|v|v.capacity()*std::mem::size_of::<(u8,u8)>()).sum::<usize>()).sum::<usize>()
        });
        full+faces
    })
}
fn active_capacity(f:&FluidSystem)->usize{
    phase1_capacity(f)+f.light_active.as_ref().map_or(0,|j|draft_capacity(&j.phase2_draft))
}
fn positions(w:&World)->Vec<ChunkPos>{let mut out=w.chunk_positions();out.sort_unstable_by_key(|p|(p.x,p.z));out}
fn same_world(a:&World,b:&World)->usize{
    let ps=positions(a);assert_eq!(ps,positions(b));
    assert_eq!(a.external_light_epoch(),b.external_light_epoch());
    for p in &ps{
        let (x,y)=(a.chunk(*p).unwrap(),b.chunk(*p).unwrap());
        assert!(x.blocks()==y.blocks(),"block mismatch {p:?}");
        assert!(x.sky_light()==y.sky_light(),"sky mismatch {p:?}");
        assert!(x.block_light()==y.block_light(),"block light mismatch {p:?}");
        assert_eq!((x.dirty,x.edited),(y.dirty,y.edited));
        assert_eq!(x.section_summaries(),y.section_summaries());
        assert_eq!(a.external_light_revision(*p),b.external_light_revision(*p));
    }
    ps.len()*CHANNEL_BYTES*2
}
fn same_job(a:&FluidSystem,b:&FluidSystem,check_faces:bool)->usize{
    assert_eq!(a.light_pending,b.light_pending);assert_eq!(a.light_queued,b.light_queued);
    assert_eq!(a.last_mesh_epoch,b.last_mesh_epoch);assert_eq!(a.light_backlog(),b.light_backlog());
    assert_eq!(a.queue,b.queue);assert_eq!(a.queued,b.queued);
    assert_eq!(a.tick_count,b.tick_count);assert_eq!(a.accumulator.to_bits(),b.accumulator.to_bits());
    assert_eq!(a.explicit_edge_edits,b.explicit_edge_edits);assert_eq!(a.awaiting_edge_edits,b.awaiting_edge_edits);
    let(mut cells,mut faces)=(0,0);
    match (&a.light_active,&b.light_active){
        (None,None)=>{},
        (Some(x),Some(y))=>{
            assert_eq!((&x.positions,&x.group,x.phase,x.next,x.can_skip_mesh),(&y.positions,&y.group,y.phase,y.next,y.can_skip_mesh));
            let mut xr=x.revisions.clone();let mut yr=y.revisions.clone();xr.sort_unstable_by_key(|(p,_)|(p.x,p.z));yr.sort_unstable_by_key(|(p,_)|(p.x,p.z));assert_eq!(xr,yr);
            assert_eq!(x.phase2_draft,y.phase2_draft);
            assert!(x.phase1_faces.is_none());
            if let Some(z)=y.phase1_faces.as_ref(){
            assert!(y.phase1.is_empty()&&y.positions.len()>1);assert_eq!(x.phase1.len(),z.retained.len());
            if check_faces {
                for (&p,draft) in &x.phase1{
                    let stored=z.retained.get(&p).unwrap();
                    for(side,(dx,dz))in DIRS.into_iter().enumerate(){
                        let needed=x.group.contains(&p.offset(-dx,-dz));
                        assert_eq!(stored[side].len(),if needed{FACE_CELLS}else{0});
                        if !needed{continue}
                        faces+=1;
                        for y in 0..WORLD_HEIGHT{for t in 0..CHUNK_SIZE{
                            let(lx,lz)=match side{0=>(0,t),1=>(CHUNK_SIZE-1,t),2=>(t,0),_=>(t,CHUNK_SIZE-1)};
                            let i=Chunk::cell_index(lx,y,lz);
                            assert_eq!(stored[side][(y*CHUNK_SIZE+t)as usize],(draft.0[i],draft.1[i]));
                            cells+=1;
                        }}
                    }
                }
                if !z.retained.is_empty(){
                    let last=if x.phase==1{x.positions[x.next-1]}else{*x.positions.last().unwrap()};
                    if let Some(full)=x.phase1.get(&last){assert_eq!(full,&z.scratch);}
                }
            }
            }else{
                assert_eq!(y.positions.len(),1,"single-resident structural fallback");
                assert_eq!(x.phase1,y.phase1,"single resident complete draft unchanged");
            }
        },
        _=>panic!("scheduler phase mismatch")
    }
    let _=faces;
    cells
}
fn digest(w:&World)->u64{
    let mut h=14695981039346656037u64;
    let mut add=|bytes:&[u8]|{for &b in bytes{h=(h^u64::from(b)).wrapping_mul(1099511628211);}};
    for p in positions(w){
        add(&p.x.to_le_bytes());add(&p.z.to_le_bytes());
        let c=w.chunk(p).unwrap();add(c.sky_light());add(c.block_light());
    }
    add(&crate::save::world_to_bytes(w));h
}
struct Fixture{seed:u64,dim:Dimension,center:ChunkPos,chunks:Vec<Chunk>,edits:Vec<IVec3>}
impl Fixture{
    fn natural(seed:u64,dim:Dimension,center:ChunkPos,radius:i32)->Self{
        let mut chunks=Vec::new();let mut edits=Vec::new();
        let seed_dim=World::new_dimension(seed,dim).seed;
        for dz in -radius..=radius{for dx in -radius..=radius{
            let p=center.offset(dx,dz);let mut c=crate::generation::generate_chunk_for(dim,seed_dim,p);
            // Actual authored change for every queued resident in this stress
            // fixture; no no-op queue padding. Isolated air pocket.
            let y=230;
            c.set(8,y,8,AIR);c.set(9,y,8,AIR);
            let(x,z)=p.origin();edits.push(IVec3::new(x+8,y,z+8));chunks.push(c);
        }}
        Self{seed,dim,center,chunks,edits}
    }
    fn world(&self)->World{let mut w=World::new_dimension(self.seed,self.dim);w.insert_chunks_batch(self.chunks.clone());w}
    fn edit(&self,w:&mut World,f:&mut FluidSystem,on:bool){
        let id=if on{GLOWSTONE}else{AIR};
        for &p in &self.edits{assert_ne!(w.get_block(p),id);w.set_block_quiet(p,id);}
        f.notify_external_voxel_light(w,&self.edits);
        assert_eq!(f.light_pending.len(),self.chunks.len());
    }
}

#[derive(Default)]
struct Witness{bytes:usize,face_cells:usize,units:usize,notify:usize,peak_old:usize,peak_new:usize,active_old:usize,active_new:usize,hash:u64}
impl Witness{
    fn peak(&mut self,a:&FluidSystem,b:&FluidSystem){
        self.peak_old=self.peak_old.max(phase1_capacity(a));self.peak_new=self.peak_new.max(phase1_capacity(b));
        self.active_old=self.active_old.max(active_capacity(a));self.active_new=self.active_new.max(active_capacity(b));
    }
}
fn drain_pair(a:&mut World,b:&mut World,fa:&mut FluidSystem,fb:&mut FluidSystem,center:ChunkPos,budget:usize,mesh:bool,exact_each:bool,out:&mut Witness)->Vec<ChunkPos>{
    let mut all=Vec::new();let mut calls=0;
    while fa.light_backlog()!=0||fb.light_backlog()!=0{
        let backlog_before=fa.light_backlog();
        let x=if mesh{fa.process_light_units_for_mesh(a,Some(center),budget)}else{fa.process_light_units(a,Some(center),budget)};
        let y=if mesh{fb.process_light_units_for_mesh(b,Some(center),budget)}else{fb.process_light_units(b,Some(center),budget)};
        assert_eq!(x,y);out.notify+=x.len();all.extend(x);
        out.face_cells+=same_job(fa,fb,exact_each);out.peak(fa,fb);
        let consumed=backlog_before-fa.light_backlog();assert!((1..=budget).contains(&consumed));out.units+=consumed;
        if exact_each {out.bytes+=same_world(a,b);}
        calls+=1;assert!(calls<4000);
    }
    assert_eq!(fa.light_backlog(),0);assert_eq!(fb.light_backlog(),0);
    out.bytes+=same_world(a,b);assert!(crate::save::world_to_bytes(a)==crate::save::world_to_bytes(b));
    out.hash=out.hash.rotate_left(5)^digest(a);all
}

#[test]
fn phase1_faces_native_exact(){
    #[cfg(feature="qa-light-boundary-closure")] assert!(!boundary_closure_enabled(),"candidate is legacy normal two-phase only");
    let mut total=Witness::default();
    // Natural generated Overworld and Infernal; include negative coords,
    // single resident, full radius6 and different deterministic budgets.
    for (seed,dim,center,radius,budget) in [
        (7,Dimension::Overworld,ChunkPos::new(2,0),6,4),
        (10972397103727567392,Dimension::Overworld,ChunkPos::new(21,-16),1,1),
        (23,Dimension::Infernal,ChunkPos::new(-2,-3),1,8),
        (61,Dimension::Overworld,ChunkPos::new(0,0),0,1),
    ]{
        let fixture=Fixture::natural(seed,dim,center,radius);
        let(mut a,mut b)=(fixture.world(),fixture.world());
        let(mut fa,mut fb)=(FluidSystem::new(),FluidSystem::new_qa_phase1_faces());
        assert!(!fa.qa_phase1_faces&&fb.qa_phase1_faces);
        let mut out=Witness::default();
        for on in [true,false]{
            fixture.edit(&mut a,&mut fa,on);fixture.edit(&mut b,&mut fb,on);
            let done=drain_pair(&mut a,&mut b,&mut fa,&mut fb,center,budget,true,true,&mut out);
            assert_eq!(done.len(),fixture.chunks.len());
        }
        // Repeat unchanged group without bumping epoch. This exercises the
        // selective phase2_compare path and its draft exchange/refusal.
        for &p in &fixture.edits{fa.queue_light(&a,p);fb.queue_light(&b,p);}
        let skipped=drain_pair(&mut a,&mut b,&mut fa,&mut fb,center,budget,true,true,&mut out);
        assert!(skipped.is_empty(),"unchanged selective mesh notification");
        // Non-selective legacy API still publishes whole group in same order.
        for &p in &fixture.edits{fa.queue_light(&a,p);fb.queue_light(&b,p);}
        assert_eq!(drain_pair(&mut a,&mut b,&mut fa,&mut fb,center,budget,false,true,&mut out).len(),fixture.chunks.len());
        assert!(out.peak_new<=out.peak_old);
        if radius==6{
            assert!(out.peak_new*100<=out.peak_old*35,"large retained phase1 memory threshold");
            assert!(out.active_new*100<=out.active_old*35,"large active retained memory threshold");
        }
        println!("PHASE1_FACES_EXACT_CASE dim={dim:?} chunks={} budget={budget} bytes={} face_cells={} units={} notify={} phase1_old={} phase1_new={} active_old={} active_new={} hash={:016x}",fixture.chunks.len(),out.bytes,out.face_cells,out.units,out.notify,out.peak_old,out.peak_new,out.active_old,out.active_new,out.hash);
        total.bytes+=out.bytes;total.face_cells+=out.face_cells;total.units+=out.units;total.notify+=out.notify;total.hash=total.hash.rotate_left(5)^out.hash;
    }
    println!("PHASE1_FACES_NATIVE_EXACT_OK cases=4 light_bytes={} face_cells={} units={} notifications={} hash={:016x} order=1 intermediate=1 save=1 selective_skip=1 legacy_notify=1 feature_default_off=1 single_fallback=1",total.bytes,total.face_cells,total.units,total.notify,total.hash);
}

#[test]
fn phase1_faces_stale_and_fluid_exact(){
    let center=ChunkPos::new(-1,0);
    let setup=||{
        let mut w=World::new(7);let mut chunks=Vec::new();
        for dz in -1..=1{for dx in -1..=1{
            let mut c=Chunk::new(center.offset(dx,dz));
            for z in 0..16{for x in 0..16{c.set(x,100,z,STONE);}}
            chunks.push(c);
        }}
        w.insert_chunks_batch(chunks);w
    };
    let source=IVec3::new(-1,101,8);let neighbor=source+IVec3::new(1,0,0);
    for reload in [false,true]{
        let(mut a,mut b)=(setup(),setup());
        let(mut fa,mut fb)=(FluidSystem::new(),FluidSystem::new_qa_phase1_faces());
        let mut out=Witness::default();
        for (world,fluid) in [(&mut a,&mut fa),(&mut b,&mut fb)]{
            world.set_block(source,GLOWSTONE);assert_eq!(world.get_light(neighbor).1,14);
            fluid.notify_external_voxel_light(world,&[source]);
            fluid.process_light_units_for_mesh(world,Some(center),1);
        }
        same_job(&fa,&fb,true);
        for (world,fluid) in [(&mut a,&mut fa),(&mut b,&mut fb)]{
            if reload{
                let cp=ChunkPos::from_world(source.x,source.z);
                let mut chunk=world.remove_chunk(cp).unwrap();chunk.set(15,101,8,AIR);world.insert_chunk(chunk);
            }else{world.set_block(source,AIR);}
            fluid.notify_external_voxel_light(world,&[source]);assert_eq!(world.get_light(neighbor).1,0);
        }
        while fa.light_backlog()!=0||fb.light_backlog()!=0{
            assert_eq!(fa.process_light_units_for_mesh(&mut a,Some(center),1),fb.process_light_units_for_mesh(&mut b,Some(center),1));
            same_job(&fa,&fb,true);same_world(&a,&b);
            assert_eq!(a.get_light(neighbor).1,0);assert_eq!(b.get_light(neighbor).1,0);
        }
        assert_eq!(fa.light_backlog(),0);assert_eq!(fb.light_backlog(),0);
        // Real fluid queue and light-invalidating edits, not just direct
        // phase functions. The exact fluid tick output is preserved.
        for (world,fluid) in [(&mut a,&mut fa),(&mut b,&mut fb)]{
            world.set_block(source,WATER);fluid.notify(source);
        }
        let mut changed=0;
        for _ in 0..32{
            let x=fa.tick(&mut a,0.05);let y=fb.tick(&mut b,0.05);
            assert_eq!(x,y);changed+=x.len();assert_eq!(fa.take_broken_plants(),fb.take_broken_plants());
            drain_pair(&mut a,&mut b,&mut fa,&mut fb,center,4,true,true,&mut out);
        }
        assert!(changed>0&&out.notify>0);
        println!("PHASE1_FACES_STALE_CASE reload={} changed={changed} notifications={} no_resurrection=1 hash={:016x}",u8::from(reload),out.notify,out.hash);
    }
    println!("PHASE1_FACES_STALE_OK edit=1 reentry=1 no_resurrection=1 actual_fluid_tick=1 backlog=0");
}

#[derive(Default)]
struct Timing{total:Vec<f64>,units:Vec<f64>,peak_phase1:usize,peak_active:usize}
fn measured(f:&Fixture,w:&mut World,fluid:&mut FluidSystem,on:bool,t:&mut Timing){
    f.edit(w,fluid,on);
    let mut total=0.;
    while fluid.light_backlog()!=0{
        let t0=Instant::now();
        let not=fluid.process_light_units_for_mesh(w,Some(f.center),1);
        let ms=t0.elapsed().as_secs_f64()*1000.;
        total+=ms;t.units.push(ms);
        t.peak_phase1=t.peak_phase1.max(phase1_capacity(fluid));t.peak_active=t.peak_active.max(active_capacity(fluid));
        if fluid.light_backlog()==0{assert_eq!(not.len(),f.chunks.len());}
    }
    t.total.push(total);
}
fn pct(v:&[f64],p:usize)->f64{let mut v=v.to_vec();v.sort_unstable_by(f64::total_cmp);v[(v.len()*p).div_ceil(100)-1]}

#[test]
#[ignore="paired CPU/retained allocation-capacity gate; no GPU"]
fn phase1_faces_native_timing(){
    #[cfg(feature="qa-light-boundary-closure")] assert!(!boundary_closure_enabled());
    let mut veto=false;
    for (label,radius,pairs) in [("large",6,12usize),("small",1,24),("single",0,32)]{
        let fixture=Fixture::natural(7,Dimension::Overworld,ChunkPos::new(2,0),radius);
        let(mut a,mut b)=(fixture.world(),fixture.world());
        let(mut fa,mut fb)=(FluidSystem::new(),FluidSystem::new_qa_phase1_faces());
        let(mut old,mut new)=(Timing::default(),Timing::default());
        // Untimed warmup equal on each path.
        let(mut warm_a,mut warm_b)=(Timing::default(),Timing::default());
        for on in [true,false]{measured(&fixture,&mut a,&mut fa,on,&mut warm_a);measured(&fixture,&mut b,&mut fb,on,&mut warm_b);}
        for i in 0..pairs{
            let on=i%2==0;
            if i%4<2{measured(&fixture,&mut a,&mut fa,on,&mut old);measured(&fixture,&mut b,&mut fb,on,&mut new);}
            else{measured(&fixture,&mut b,&mut fb,on,&mut new);measured(&fixture,&mut a,&mut fa,on,&mut old);}
            same_world(&a,&b);
            assert!(crate::save::world_to_bytes(&a)==crate::save::world_to_bytes(&b));
        }
        let(op50,np50,op95,np95)=(pct(&old.total,50),pct(&new.total,50),pct(&old.units,95),pct(&new.units,95));
        let memory_ok=if radius==6{new.peak_phase1*100<=old.peak_phase1*35&&new.peak_active*100<=old.peak_active*35}else{new.peak_phase1<=old.peak_phase1&&new.peak_active<=old.peak_active};
        let timing_ok=np50<=op50*1.05&&np95<=op95*1.05;
        veto|=!memory_ok||!timing_ok;
        println!("PHASE1_FACES_NATIVE_AB cohort={label} chunks={} pairs={pairs} units={} old_p50_total_ms={op50:.5} new_p50_total_ms={np50:.5} old_p95_unit_ms={op95:.5} new_p95_unit_ms={np95:.5} total_gain={:.2}% unit_gain={:.2}% retained_phase1_old={} retained_phase1_new={} active_old={} active_new={} retained_gain={:.2}% memory_pass={} timing_pass={} exact=1",fixture.chunks.len(),old.units.len(),100.*(1.-np50/op50),100.*(1.-np95/op95),old.peak_phase1,new.peak_phase1,old.peak_active,new.peak_active,100.*(1.-new.peak_phase1 as f64/old.peak_phase1 as f64),u8::from(memory_ok),u8::from(timing_ok));
    }
    println!("PHASE1_FACES_NATIVE_GATE_OK veto={}",u8::from(veto));
    assert!(!veto,"predeclared retained memory or CPU regression veto");
}

#[test]
#[ignore="diagnostic only; classify CPU phase and pure face copy, no promotion gate"]
fn phase1_faces_phase_profile(){
    let fixture=Fixture::natural(7,Dimension::Overworld,ChunkPos::new(2,0),6);
    let(mut a,mut b)=(fixture.world(),fixture.world());
    let(mut fa,mut fb)=(FluidSystem::new(),FluidSystem::new_qa_phase1_faces());
    let(mut phase_a,mut phase_b)=([Vec::<f64>::new(),Vec::new()],[Vec::<f64>::new(),Vec::new()]);
    let phase=|w:&mut World,f:&mut FluidSystem,on:bool,rows:&mut[Vec<f64>;2]|{
        fixture.edit(w,f,on);
        while f.light_backlog()!=0{
            let index=f.light_active.as_ref().map_or(0,|j|usize::from(j.phase==2));
            let t=Instant::now();f.process_light_units_for_mesh(w,Some(fixture.center),1);
            rows[index].push(t.elapsed().as_secs_f64()*1000.);
        }
    };
    for on in [true,false]{let(mut da,mut db)=([Vec::new(),Vec::new()],[Vec::new(),Vec::new()]);phase(&mut a,&mut fa,on,&mut da);phase(&mut b,&mut fb,on,&mut db);}
    for i in 0..16{
        if i%4<2{phase(&mut a,&mut fa,i%2==0,&mut phase_a);phase(&mut b,&mut fb,i%2==0,&mut phase_b);}
        else{phase(&mut b,&mut fb,i%2==0,&mut phase_b);phase(&mut a,&mut fa,i%2==0,&mut phase_a);}
        same_world(&a,&b);
    }
    for i in 0..2{
        println!("PHASE1_FACES_CPU_PHASE_DIAG phase={} units={} old_p50_ms={:.5} new_p50_ms={:.5} old_p95_ms={:.5} new_p95_ms={:.5} old_total_ms={:.5} new_total_ms={:.5}",i+1,phase_a[i].len(),pct(&phase_a[i],50),pct(&phase_b[i],50),pct(&phase_a[i],95),pct(&phase_b[i],95),phase_a[i].iter().sum::<f64>(),phase_b[i].iter().sum::<f64>());
    }
    // Isolate only face extraction from already-computed draft channels.
    // Both actual phase1 calls use the same World border path and exact
    // light kernel; the copy measurement itself is not a runtime change.
    let group=positions(&a).into_iter().collect::<HashSet<_>>();
    let mut select=positions(&a);select.sort_unstable_by_key(|p|(p.dist2(fixture.center),p.x,p.z));select.truncate(29);
    let mut scratch=(Vec::new(),Vec::new());
    let(mut old,mut new,mut copy)=(Vec::new(),Vec::new(),Vec::new());
    for i in 0..12{for (index,&pos) in select.iter().enumerate(){
        let (full,retained)=if (i+index)%2==0{
            let t=Instant::now();let full=a.relight_chunk_phase1(pos,&group).unwrap();old.push(t.elapsed().as_secs_f64()*1000.);
            let t=Instant::now();let retained=a.relight_chunk_phase1_faces(pos,&group,&mut scratch).unwrap();new.push(t.elapsed().as_secs_f64()*1000.);
            (full,retained)
        }else{
            let t=Instant::now();let retained=a.relight_chunk_phase1_faces(pos,&group,&mut scratch).unwrap();new.push(t.elapsed().as_secs_f64()*1000.);
            let t=Instant::now();let full=a.relight_chunk_phase1(pos,&group).unwrap();old.push(t.elapsed().as_secs_f64()*1000.);
            (full,retained)
        };
        assert_eq!(scratch,full);
        let t=Instant::now();let copied=World::qa_copy_phase1_faces(pos,&scratch,&group);copy.push(t.elapsed().as_secs_f64()*1000.);
        assert_eq!(copied,retained);
    }}
    println!("PHASE1_FACES_COPY_DIAG chunks=29 pairs=12 old_full_p50={:.5} new_full_p50={:.5} old_full_p95={:.5} new_full_p95={:.5} face_copy_p50={:.5} face_copy_p95={:.5} exact=1 diagnostic_only=1",pct(&old,50),pct(&new,50),pct(&old,95),pct(&new,95),pct(&copy,50),pct(&copy,95));
}
