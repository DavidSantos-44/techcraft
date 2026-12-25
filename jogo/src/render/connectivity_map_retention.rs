//! Opt-in versioned connectivity map. Cache holds only known published
//! chunk connectivity; no change to dense BFS, active membership or draw order.
use super::*;
#[derive(Default)]
pub(super) struct RetainedConnectivityMap{
    version:Option<u64>,map:HashMap<SectionPos,Connectivity>,
    #[cfg(test)] pub(super) hits:usize,
    #[cfg(test)] pub(super) builds:usize,
    #[cfg(test)] pub(super) growths:usize,
}
impl RetainedConnectivityMap{
    pub(super) fn get(&mut self,chunks:&HashMap<ChunkPos,ChunkBuffers>,version:u64)->&HashMap<SectionPos,Connectivity>{
        if self.version!=Some(version){
            #[cfg(test)] let before=self.map.capacity();
            self.map.clear();self.map.reserve(chunks.len()*SECTIONS_PER_CHUNK);
            fill_connectivity_map(chunks,&mut self.map);self.version=Some(version);
            #[cfg(test)]{self.builds+=1;if self.map.capacity()>before{self.growths+=1;}}
        }else{#[cfg(test)]{self.hits+=1;}}
        &self.map
    }
    // Successful publication/removal only. Preserve allocated capacity.
    pub(super) fn invalidate_version(&mut self){self.version=None;}
    // Device/world loss must never keep previous allocation or identity.
    pub(super) fn invalidate_device(&mut self){self.version=None;self.map=HashMap::new();}
    #[cfg(test)] pub(super) fn capacity(&self)->usize{self.map.capacity()}
    #[cfg(test)] pub(super) fn qa_map(&self)->&HashMap<SectionPos,Connectivity>{&self.map}
}
pub(super) fn visible_for_frame(cache:&mut VisibleCache,eye:Vec3,version:u64,active_count:usize,radius:i32,
    chunks:&HashMap<ChunkPos,ChunkBuffers>,retained:&std::cell::RefCell<RetainedConnectivityMap>,
    active:impl FnOnce()->HashSet<ChunkPos>)->std::rc::Rc<HashSet<SectionPos>>{
    cache.get_or_compute(eye,version,active_count,radius,||{
        let mut retained=retained.borrow_mut();let map=retained.get(chunks,version);
        visible_sections(eye,map,&active())
    })
}

#[cfg(all(test,feature="experimental-mesh-sections-app",feature="qa-visible-index-queue"))]
mod app_tests{
    use super::*;
    use crate::{mesh_publication_probe::{Ticket,Work,Outcome},meshing::Vertex,streaming::STREAM_EST_FLOOR_MS};
    use std::time::{Instant,Duration};
    #[derive(Debug,PartialEq,Eq)]
    struct Payload{bytes:Vec<u8>,indices:Vec<u32>}
    fn payload(v:&[Vertex],i:&[u32])->Option<Payload>{
        if i.is_empty(){return None}
        let gpu:Vec<GpuVertex>=v.iter().map(GpuVertex::from).collect();
        Some(Payload{bytes:bytemuck::cast_slice(&gpu).to_vec(),indices:i.to_vec()})
    }
    struct Section{quads:usize,opaque:Option<Payload>,transparent:Option<Payload>}
    fn section(m:&Mesh)->Section{Section{quads:m.quad_count(),opaque:payload(&m.vertices,&m.indices),transparent:payload(&m.transparent_vertices,&m.transparent_indices)}}
    #[derive(Default)]
    struct Published{
        chunks:HashMap<ChunkPos,ChunkBuffers>,rows:HashMap<ChunkPos,Vec<Section>>,
        version:u64,cache:std::cell::RefCell<RetainedConnectivityMap>,full:usize,delta:usize,removed:usize,
    }
    impl Published{
        fn ticket(&self,p:ChunkPos)->Option<Ticket>{self.chunks.get(&p).and_then(|c|c.ticket)}
        fn changed(&mut self){self.version=self.version.wrapping_add(1);self.cache.get_mut().invalidate_version();}
        fn apply(&mut self,t:Ticket,work:Work,edits:&[Option<Mesh>],conn:[Connectivity;SECTIONS_PER_CHUNK])->bool{
            assert_eq!(edits.len(),SECTIONS_PER_CHUNK);
            match work{
                Work::Full=>{assert!(edits.iter().all(Option::is_some));self.full+=1;
                    self.rows.insert(t.chunk,edits.iter().map(|e|section(e.as_ref().unwrap())).collect());
                }
                Work::Delta{base}=>{assert_eq!(self.ticket(t.chunk),Some(base));self.delta+=1;
                    let rows=self.rows.get_mut(&t.chunk).unwrap();assert_eq!(rows.len(),SECTIONS_PER_CHUNK);
                    for (old,new) in rows.iter_mut().zip(edits){if let Some(m)=new{*old=section(m);}}
                }
            }
            // Headless mirror of successful actual App publisher: exact
            // mesh payloads retained separately, GPU handles absent.
            let sections=self.rows[&t.chunk].iter().map(|r|SectionBuffers{opaque:None,transparent:None,quads:r.quads}).collect();
            self.chunks.insert(t.chunk,ChunkBuffers{ticket:Some(t),sections,connectivity:conn});
            self.changed();true
        }
        fn retire_inactive(&mut self,app:&App){
            let dead:Vec<_>=self.chunks.keys().copied().filter(|p|!app.streamer.is_active(*p)).collect();
            for p in dead{assert!(self.chunks.remove(&p).is_some());assert!(self.rows.remove(&p).is_some());self.removed+=1;self.changed();}
        }
        fn device_reset(&mut self){self.chunks.clear();self.rows.clear();self.version=0;self.cache.get_mut().invalidate_device();}
        fn draw(&self,eye:Vec3,vis:&HashSet<SectionPos>,f:&Frustum)->WorldDrawLists<'_,Payload>{
            let iter=self.chunks.iter().flat_map(|(&p,_)|self.rows[&p].iter().enumerate().map(move|(i,s)|(p,i,s.quads,s.opaque.as_ref(),s.transparent.as_ref())));
            let(mut a,mut b)=collect_world_draw_lists(iter,eye,|sp,b|vis.contains(&sp)&&f.intersects_aabb(b));
            sort_world_opaque(&mut a);sort_world_transparent(&mut b);(a,b)
        }
    }
    fn submit(app:&mut App,publi:&Published)->usize{
        app.submit_snapshots_impl(&mut FrameBudget::new([false,false,true],STREAM_EST_FLOOR_MS),|_,p|publi.ticket(p))
    }
    fn drain_worker(app:&mut App){
        let until=Instant::now()+Duration::from_secs(25);
        while app.meshing.in_flight()>0{app.collect_mesh_results();assert!(Instant::now()<until);std::thread::sleep(Duration::from_micros(100));}
    }
    fn upload(app:&mut App,publi:&mut Published)->usize{
        app.upload_ready_impl(&mut FrameBudget::new([false,true,false],STREAM_EST_FLOOR_MS),|app,r|{
            let old=publi.ticket(r.ticket.chunk);
            app.mesh_partial.as_mut().unwrap().publish(r,old,|t,w,e,c|publi.apply(t,w,e,c))
        })
    }
    fn settle(app:&mut App,publi:&mut Published){
        let until=Instant::now()+Duration::from_secs(50);
        while !app.mesh_queue.is_empty()||app.meshing.in_flight()>0||!app.mesh_ready.is_empty(){
            if !app.mesh_queue.is_empty(){submit(app,publi);}
            drain_worker(app);
            if !app.mesh_ready.is_empty(){assert!(upload(app,publi)>0);}
            assert!(Instant::now()<until);
        }
    }
    fn frame(app:&mut App,publi:&Published,eye:Vec3)->usize{
        let stream=&app.streamer;let active_count=stream.active_count();
        let candidate=visible_for_frame(&mut app.visible_cache,eye,publi.version,active_count,app.config.radius,&publi.chunks,&publi.cache,||stream.active_positions());
        let oracle=visible_sections(eye,&connectivity_map_from_chunks(&publi.chunks),&stream.active_positions());
        assert_eq!(*candidate,oracle);
        let f=Frustum::from_view_proj(mat_mul(perspective(1.22,16./9.,0.1,260.),view_matrix(eye,Vec3::new(0.4,-0.2,0.8).normalized())));
        let (a,b)=(publi.draw(eye,&oracle,&f),publi.draw(eye,&candidate,&f));
        assert_eq!(a.0.len(),b.0.len());assert_eq!(a.1.len(),b.1.len());
        let mut bytes=0;
        for ((da,ca,pa),(db,cb,pb)) in a.0.into_iter().zip(b.0){assert_eq!(da.to_bits(),db.to_bits());assert_eq!(ca,cb);assert!(std::ptr::eq(pa,pb));assert_eq!(pa,pb);bytes+=pa.bytes.len()+4*pa.indices.len();}
        for ((da,pa),(db,pb)) in a.1.into_iter().zip(b.1){assert_eq!(da.to_bits(),db.to_bits());assert!(std::ptr::eq(pa,pb));assert_eq!(pa,pb);bytes+=pa.bytes.len()+4*pa.indices.len();}
        bytes
    }
    #[test]
    fn connectivity_retention_actual_app_stream_edit_device(){
        assert!(crate::occlusion::visible_index_enabled(),"same existing M-B dense BFS flag");
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(7);app.base_seed=7;app.screen=ShellScreen::Playing;
        app.config.radius=1;app.config.load_budget=2;app.config.insert_budget=2;
        app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:0,load_budget:2});
        let center=ChunkPos::new(14,6);let (x,z)=center.origin();app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);
        app.mesh_queue.clear();app.mesh_queued.clear();app.mesh_ready.clear();app.mesh_version.clear();
        let initial=app.streamer.prime(&mut app.world,center,1);assert_eq!(initial.len(),9);
        app.enable_partial_meshing();for p in initial{app.queue_mesh(p);}
        let mut publi=Published::default();settle(&mut app,&mut publi);assert_eq!(publi.chunks.len(),9);assert_eq!(publi.full,9);
        let mut bytes=0;let mut frames=0;
        for dy in [0.,16.,32.,0.]{let eye=app.player.pos+Vec3::new(0.,dy,0.);bytes+=frame(&mut app,&publi,eye);frames+=1;}
        assert!(publi.cache.borrow().hits>0);
        let before=publi.cache.borrow().builds;let eye=app.player.pos;frame(&mut app,&publi,eye);assert_eq!(publi.cache.borrow().builds,before);
        // Actual stale job and accepted replacement from App queue.
        let p=center;let at=IVec3::new(x+8,230,z+8);app.queue_mesh(p);assert!(submit(&mut app,&publi)>0);
        let version=publi.version;app.world.set_block(at,crate::block::GLOWSTONE);app.queue_mesh(p);drain_worker(&mut app);
        assert!(app.mesh_ready.is_empty());assert_eq!(publi.version,version);settle(&mut app,&mut publi);assert!(publi.version>version);
        bytes+=frame(&mut app,&publi,eye);frames+=1;
        // Actual camera movement drives generation/retirement, not a
        // fabricated version counter. Mirror only successful publisher.
        let target=center.offset(2,0);let(tx,tz)=target.origin();app.player.pos=Vec3::new(tx as f32+8.5,230.,tz as f32+8.5);
        let mut arrived=0usize;let deadline=Instant::now()+Duration::from_secs(60);
        loop{
            app.plan_streaming();publi.retire_inactive(&app);
            let n=app.insert_ready(&mut FrameBudget::new([true,false,false],STREAM_EST_FLOOR_MS));arrived+=n;
            settle(&mut app,&mut publi);
            let eye=app.player.pos;bytes+=frame(&mut app,&publi,eye);frames+=1;
            if app.streamer.pending_count()==0&&app.generation.in_flight()==0&&app.streamer.active_count()==9&&publi.chunks.len()==9{break;}
            assert!(Instant::now()<deadline);std::thread::sleep(Duration::from_millis(1));
        }
        assert!(arrived>0&&publi.removed>0&&publi.delta>0);
        // Device recreation reuses numeric version, but old map and
        // VisibleCache identity are explicitly invalidated.
        app.mesh_device_replaced();publi.device_reset();app.visible_cache.invalidate();
        assert_eq!(publi.cache.borrow().capacity(),0);let eye=app.player.pos;frame(&mut app,&publi,eye);
        settle(&mut app,&mut publi);assert_eq!(publi.chunks.len(),9);bytes+=frame(&mut app,&publi,eye);frames+=1;
        assert!(bytes>0);assert_eq!(app.meshing.in_flight(),0);assert!(app.mesh_ready.is_empty());
        println!("CONNECTIVITY_MAP_ACTUAL_APP_OK frames={frames} full={} delta={} arrivals={arrived} retired={} stale=1 device=1 bytes={bytes} exact=1 order=1 published=9 headless_gpu=1 visible_cache=1",publi.full,publi.delta,publi.removed);
    }
}
