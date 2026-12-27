//! Caminho opt-in do App. O pool, orçamento, snapshot e protocolo de
//! publicação são os mesmos da bancada; só o proprietário dos buffers
//! pode confirmar uma base. Nenhum resultado em voo ganha esse papel.
use super::*;
use crate::jobs::{PartialBase, PartialResult};
use crate::mesh_publication_probe::{MeshPublicationProbe, Outcome, Ticket, Work};

pub(super) struct State {
    pub gate: MeshPublicationProbe<PartialBase>,
    registry: Arc<crate::block::BlockRegistry>,
    // OnceLock global é imutável depois da inicialização. Uma cópia
    // compartilhada nesta sessão evita copiar os modelos por pedido.
    models: Option<Arc<crate::vanilla_model::ModelBake>>,
}

impl State {
    pub fn new(registry: &crate::block::BlockRegistry) -> Self {
        Self { gate: Default::default(), registry: Arc::new(registry.clone()),
            models: crate::meshing::global_models().map(|m| Arc::new(m.clone())) }
    }

    pub fn submit(&mut self, pool: &mut MeshPool, pos: ChunkPos, snapshot: ChunkSnapshot,
        registry: &crate::block::BlockRegistry, gpu: Option<Ticket>) -> bool {
        // Comparação exata da tabela pequena: se no futuro o registro
        // se tornar mutável, uma nova identidade obriga Full.
        if !self.registry.same_definitions(registry) {
            self.registry = Arc::new(registry.clone());
            self.gate.lose_buffers();
        }
        let Some(ticket) = self.gate.latest(pos) else { return false; };
        let base = self.gate.base_for(ticket,gpu).map(|(_,data)| data.clone());
        pool.submit_partial_app(ticket,snapshot,self.registry.clone(),self.models.clone(),base)
    }

    pub fn publish(&mut self, result: PartialResult, gpu: Option<Ticket>,
        upload: impl FnOnce(Ticket,Work,&[Option<Mesh>],[Connectivity;SECTIONS_PER_CHUNK])->bool) -> Outcome {
        let PartialResult{ticket,work,sections,connectivity,next,..}=result;
        let outcome = self.gate.publish(ticket,work,gpu,next,
            || upload(ticket,work,&sections,connectivity));
        if matches!(outcome, Outcome::NeedFull | Outcome::UploadFailed) {
            // Não escolher um segundo delta no retry, mesmo se surgir
            // outro conjunto válido. A próxima tentativa é Full.
            self.gate.invalidate_base(ticket.chunk);
        }
        outcome
    }
}

fn valid_layout(work: Work, gpu: Option<Ticket>, count: Option<usize>, edits: &[Option<Mesh>]) -> bool {
    edits.len() == SECTIONS_PER_CHUNK && match work {
        Work::Full => edits.iter().all(Option::is_some),
        Work::Delta{base} => gpu==Some(base) && count==Some(SECTIONS_PER_CHUNK),
    }
}

// O mesmo caminho de estágio para GPU real e oráculo de bytes; o
// vetor antigo nunca é mutado antes de fechar os escopos de erro.
fn stage<T>(edits: &[Option<Mesh>], mut build: impl FnMut(&Mesh)->T) -> Vec<Option<T>> {
    edits.iter().map(|edit| edit.as_ref().map(&mut build)).collect()
}

fn apply_staged<T>(sections: &mut Vec<T>, staged: Vec<Option<T>>, work: Work) {
    if work == Work::Full {
        *sections = staged.into_iter().map(|section| section.expect("Full validado")).collect();
    } else {
        for (old,next) in sections.iter_mut().zip(staged) {
            if let Some(next)=next { *old=next; }
        }
    }
}

fn valid_edits(work:Work,gpu:Option<Ticket>,count:Option<usize>,edits:&[Option<Mesh>])->bool {
    valid_layout(work,gpu,count,edits) && edits.iter().flatten().all(|mesh|
        valid_pair(&mesh.vertices,&mesh.indices)
            && valid_pair(&mesh.transparent_vertices,&mesh.transparent_indices))
}

fn valid_pair(vertices: &[crate::meshing::Vertex],indices: &[u32]) -> bool {
    indices.len() <= u32::MAX as usize && indices.len()%3==0
        && indices.iter().all(|&index| (index as usize)<vertices.len())
}

pub(super) fn apply_gpu(
    device: &wgpu::Device, chunks: &mut HashMap<ChunkPos,ChunkBuffers>,
    ticket: Ticket, work: Work, edits: &[Option<Mesh>], connectivity: [Connectivity;SECTIONS_PER_CHUNK],
    readback: bool, inject_invalid: bool,
) -> bool {
    let old=chunks.get(&ticket.chunk);
    if !valid_edits(work,old.and_then(|chunk|chunk.ticket),old.map(|c|c.sections.len()),edits)
    { return false; }

    device.push_error_scope(wgpu::ErrorFilter::Validation);
    device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let staged=stage(edits,|mesh|SectionBuffers {
        opaque: Gfx::upload_pair_device(device,&mesh.vertices,&mesh.indices,readback),
        transparent: Gfx::upload_pair_device(device,&mesh.transparent_vertices,&mesh.transparent_indices,readback),
        quads: mesh.quad_count(),
    });
    // Controle de erro apenas nos ensaios offscreen.
    if inject_invalid {
        let _=device.create_buffer(&wgpu::BufferDescriptor {
            label:Some("QA invalid mesh staging"),size:4,
            usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::INDEX,mapped_at_creation:false,
        });
    }
    let oom=pollster::block_on(device.pop_error_scope());
    let validation=pollster::block_on(device.pop_error_scope());
    if oom.is_some() || validation.is_some() { return false; }

    let chunk=chunks.entry(ticket.chunk).or_insert_with(||ChunkBuffers{
        sections:Vec::new(),connectivity,ticket:None,
    });
    apply_staged(&mut chunk.sections,staged,work);
    chunk.connectivity=connectivity;
    chunk.ticket=Some(ticket);
    true
}

impl Gfx {
    pub(super) fn publish_partial(&mut self,ticket:Ticket,work:Work,edits:&[Option<Mesh>],
        connectivity:[Connectivity;SECTIONS_PER_CHUNK]) -> bool {
        // Recriação da janela/dispositivo nunca reaproveita o ticket.
        if self.mesh_device_lost.load(std::sync::atomic::Ordering::Acquire) { return false; }
        if !apply_gpu(&self.device,&mut self.chunks,ticket,work,edits,connectivity,false,false) {
            return false;
        }
        if self.mesh_device_lost.load(std::sync::atomic::Ordering::Acquire) {
            self.remove_chunk(ticket.chunk);
            return false;
        }
        self.chunk_version=self.chunk_version.wrapping_add(1);
        #[cfg(feature="qa-mob-face-copy-probe")]
        self.mob_face_capture.shadow_bundle.clear();
        #[cfg(feature="qa-connectivity-map-retention")]
        self.connectivity_map_cache.get_mut().invalidate_version();
        self.shadow_cache.invalidate();
        true
    }
}

impl App {
    pub(super) fn enable_partial_meshing(&mut self) {
        if self.mesh_partial.is_some() {return;}
        let mut state=State::new(&self.world.registry);
        state.gate.reset_epoch(self.stream_epoch);
        for (&pos,&seq) in &self.mesh_version {
            state.gate.track_request(pos,self.stream_epoch,seq);
        }
        self.mesh_partial=Some(state);
    }

    pub(super) fn mesh_device_replaced(&mut self) {
        let Some(state)=&mut self.mesh_partial else{return};
        state.gate.lose_buffers();
        // Todos os pedidos anteriores, inclusive em voo/ready, ficam
        // obsoletos e são reconstruídos no novo dispositivo.
        let mut positions=self.mesh_version.keys().copied().collect::<Vec<_>>();
        positions.sort_by_key(|p|(p.x,p.z));
        for pos in positions {self.queue_mesh(pos);}
    }

    pub(super) fn upload_partial_result(&mut self,result:PartialResult)->Outcome {
        let Some(state)=&mut self.mesh_partial else{return Outcome::Discarded;};
        let Some(gfx)=&mut self.gfx else{return Outcome::Discarded;};
        let gpu=gfx.chunks.get(&result.ticket.chunk).and_then(|c|c.ticket);
        state.publish(result,gpu,|ticket,work,edits,connectivity|gfx.publish_partial(ticket,work,edits,connectivity))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block::{AIR,STONE,WATER,GLASS,GLOWSTONE},chunk::Chunk,
        meshing::mesh_snapshot_sections,occlusion::connectivity_with_summaries,
        streaming::STREAM_EST_FLOOR_MS};
    use std::time::Duration;

    const POS:ChunkPos=ChunkPos{x:0,z:0};
    const EDIT:IVec3=IVec3::new(8,80,8);

    fn fixture(partial:bool,terrain:bool)->App {
        let mut app=App::build(AudioEngine::silent_for_test);
        app.config.load_budget=0;
        app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:0});
        app.world=World::new(7);
        app.base_seed=7;
        app.mesh_queue.clear();app.mesh_queued.clear();app.mesh_version.clear();app.mesh_ready.clear();
        app.player.pos=Vec3::new(8.,80.,8.);
        if !terrain {
            let mut c=Chunk::new(POS);
            for (x,y,z,id) in [(8,80,8,STONE),(10,80,8,WATER),(9,15,9,STONE),
                (9,16,9,GLASS),(5,160,5,GLOWSTONE)] { c.set(x,y,z,id); }
            app.world.insert_chunk(c);
        }
        assert_eq!(app.streamer.prime(&mut app.world,POS,0),vec![POS]);
        if partial {app.enable_partial_meshing();}
        app.queue_mesh(POS);
        app
    }

    fn snapshot(app:&App)->ChunkSnapshot {
        let tint=(app.world.dimension==Dimension::Overworld).then_some(app.base_seed);
        ChunkSnapshot::capture_world(app.world.chunk(POS).unwrap(),&app.world,tint)
    }

    #[derive(Debug,PartialEq,Eq,Clone)]
    struct Bytes { buffers:[Vec<u8>;4], quads:usize }
    impl Bytes {
        fn from_mesh(m:&Mesh)->Self {
            let pair=|v:&[crate::meshing::Vertex],i:&[u32]|->(Vec<u8>,Vec<u8>) {
                if i.is_empty() { return (Vec::new(),Vec::new()); }
                let packed:Vec<GpuVertex>=v.iter().map(GpuVertex::from).collect();
                (bytemuck::cast_slice(&packed).to_vec(), bytemuck::cast_slice(i).to_vec())
            };
            let (a,b)=pair(&m.vertices,&m.indices);
            let (c,d)=pair(&m.transparent_vertices,&m.transparent_indices);
            Self{buffers:[a,b,c,d],quads:m.quad_count()}
        }
        fn bytes(&self)->usize {self.buffers.iter().map(Vec::len).sum()}
    }

    fn oracle(app:&App)->(Vec<Bytes>,[Connectivity;SECTIONS_PER_CHUNK]) {
        let snap=snapshot(app);
        let conn=connectivity_with_summaries(&|x,y,z|snap.block_local(x,y,z),
            &app.world.registry,snap.section_summaries());
        (mesh_snapshot_sections(&snap,&app.world.registry).iter().map(Bytes::from_mesh).collect(),conn)
    }

    #[derive(Default)]
    struct CpuChunk {ticket:Option<Ticket>, sections:Vec<Bytes>, connectivity:[Connectivity;SECTIONS_PER_CHUNK]}
    #[derive(Default)]
    struct CpuGpu {chunks:HashMap<ChunkPos,CpuChunk>, last_bytes:usize, last_work:Option<Work>}
    impl CpuGpu {
        fn ticket(&self,pos:ChunkPos)->Option<Ticket> {self.chunks.get(&pos).and_then(|c|c.ticket)}
        fn apply(&mut self,ticket:Ticket,work:Work,edits:&[Option<Mesh>],
            conn:[Connectivity;SECTIONS_PER_CHUNK],fail:bool)->bool {
            let old=self.chunks.get(&ticket.chunk);
            if !valid_edits(work,self.ticket(ticket.chunk),old.map(|c|c.sections.len()),edits) {return false;}
            let staged=stage(edits,Bytes::from_mesh);
            if fail {return false;}
            self.last_bytes=staged.iter().flatten().map(Bytes::bytes).sum();
            self.last_work=Some(work);
            let chunk=self.chunks.entry(ticket.chunk).or_default();
            apply_staged(&mut chunk.sections,staged,work);
            chunk.ticket=Some(ticket);chunk.connectivity=conn;true
        }
        fn check(&self,app:&App) {
            let (bytes,conn)=oracle(app);
            let c=&self.chunks[&POS];
            assert_eq!(c.sections,bytes);assert_eq!(c.connectivity,conn);
        }
    }

    fn submit(app:&mut App,ticket:Option<Ticket>)->Duration {
        let t=Instant::now();
        let n=app.submit_snapshots_impl(&mut FrameBudget::new([false,false,true],STREAM_EST_FLOOR_MS),
            |_,pos|if pos==POS{ticket}else{None});
        assert!(n>0); t.elapsed()
    }
    fn drain(app:&mut App) {
        let deadline=Instant::now()+Duration::from_secs(30);
        while app.meshing.in_flight()>0 {
            assert!(Instant::now()<deadline,"meshing bloqueado");
            app.collect_mesh_results();
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn next(app:&mut App,ticket:Option<Ticket>)->(Duration,Duration) {
        let submit_ms=submit(app,ticket);drain(app);
        let ready=app.mesh_ready.iter().find(|r|r.pos==POS).expect("chunk alvo");
        (submit_ms,ready.worker_elapsed)
    }
    fn upload(app:&mut App,gpu:&mut CpuGpu,fail:bool)->usize {
        app.upload_ready_impl(&mut FrameBudget::new([false,true,false],STREAM_EST_FLOOR_MS),|app,r|{
            let old=gpu.ticket(r.ticket.chunk);
            app.mesh_partial.as_mut().unwrap().publish(r,old,|ticket,work,edits,conn|
                gpu.apply(ticket,work,edits,conn,fail))
        })
    }
    fn only_target(app:&mut App) {
        // Isola o primeiro chunk solicitado após prime de uma dimensão
        // (outros chunks não fazem parte deste ensaio, continuam no jogo).
        app.mesh_queue.retain(|p|*p==POS);
        app.mesh_queued.retain(|p|*p==POS);
        app.mesh_ready.retain(|r|r.pos==POS);
    }

    #[test]
    fn mesh_app_partial_edit_failure_retry_recreation_residence_dimension() {
        let mut app=fixture(true,false);let mut gpu=CpuGpu::default();
        next(&mut app,None);assert_eq!(upload(&mut app,&mut gpu,false),1);
        gpu.check(&app);let initial=gpu.ticket(POS).unwrap();
        assert_eq!(gpu.last_work,Some(Work::Full));
        // Tira opaco/água da mesma seção; mantém o bloco distante.
        app.world.set_block_quiet(EDIT,AIR);
        app.world.set_block_quiet(IVec3::new(10,80,8),AIR);
        app.queue_affected(EDIT);
        next(&mut app,Some(initial));
        let r=app.mesh_ready.front().unwrap().partial.as_ref().unwrap();
        assert_eq!(r.work,Work::Delta{base:initial});
        assert!(r.sections.iter().any(Option::is_none));
        assert_eq!(upload(&mut app,&mut gpu,false),1);gpu.check(&app);
        let old=gpu.ticket(POS).unwrap();
        // Uma edição seguida de outra no mesmo lugar rejeita o resultado atrasado.
        app.world.set_block_quiet(EDIT,STONE);app.queue_affected(EDIT);submit(&mut app,Some(old));
        app.world.set_block_quiet(EDIT,GLASS);app.queue_affected(EDIT);drain(&mut app);
        assert!(app.mesh_ready.is_empty());
        next(&mut app,Some(old));
        let before=gpu.chunks[&POS].sections.clone();
        assert_eq!(upload(&mut app,&mut gpu,true),0);
        assert_eq!(gpu.ticket(POS),Some(old));assert_eq!(gpu.chunks[&POS].sections,before);
        next(&mut app,Some(old));
        assert_eq!(app.mesh_ready.front().unwrap().partial.as_ref().unwrap().work,Work::Full);
        assert_eq!(upload(&mut app,&mut gpu,false),1);gpu.check(&app);
        // Recriação rejeita também um delta que já esperava upload.
        app.world.set_block_quiet(EDIT,STONE);app.queue_affected(EDIT);
        next(&mut app,gpu.ticket(POS));
        app.mesh_device_replaced();gpu.chunks.clear();
        assert_eq!(upload(&mut app,&mut gpu,false),0);
        next(&mut app,None);assert_eq!(upload(&mut app,&mut gpu,false),1);
        assert_eq!(gpu.last_work,Some(Work::Full));gpu.check(&app);
        // Descarregar e voltar à mesma coordenada deve mudar residência.
        let old=gpu.ticket(POS).unwrap();
        app.world.set_block_quiet(EDIT,GLASS);app.queue_affected(EDIT);submit(&mut app,Some(old));
        app.player.pos.x+=1024.;app.plan_streaming();
        assert!(!app.streamer.is_active(POS));
        assert!(app.mesh_partial.as_ref().unwrap().gate.latest(POS).is_none());
        app.player.pos=Vec3::new(8.,80.,8.);
        let mut replacement=Chunk::new(POS);replacement.set(8,80,8,STONE);
        app.world.insert_chunk(replacement);
        assert_eq!(app.streamer.prime(&mut app.world,POS,0),vec![POS]);
        app.queue_mesh(POS);drain(&mut app);
        assert!(app.mesh_ready.is_empty());
        // Mantém propositalmente a cópia antiga na bancada; o gate não a aceita.
        next(&mut app,Some(old));
        assert_eq!(upload(&mut app,&mut gpu,false),1);gpu.check(&app);
        assert_ne!(gpu.ticket(POS).unwrap().residency,old.residency);
        assert_eq!(gpu.last_work,Some(Work::Full));
        // Troca real de dimensão + reset de streaming, tal como o portal.
        let old=gpu.ticket(POS).unwrap();
        app.swap_to_dimension(Dimension::Infernal);
        app.reset_streaming_around_player();only_target(&mut app);
        assert_ne!(app.stream_epoch,old.epoch);next(&mut app,Some(old));
        assert_eq!(upload(&mut app,&mut gpu,false),1);gpu.check(&app);
        assert_eq!(gpu.last_work,Some(Work::Full));
        app.swap_to_dimension(Dimension::Overworld);
        app.reset_streaming_around_player();only_target(&mut app);
        next(&mut app,gpu.ticket(POS));assert_eq!(upload(&mut app,&mut gpu,false),1);
        gpu.check(&app);assert_eq!(gpu.last_work,Some(Work::Full));
        assert!(app.mesh_partial.as_ref().unwrap().gate.cached_bases()<=16);
        println!("MESH_APP_PARTIAL_OK late=1 failed=1 full_retry=1 recreate=1 residence=1 dimensions=2 exact=1");
    }

    #[test]
    fn mesh_app_partial_rejects_wrong_gpu_base_even_after_ready() {
        let mut app=fixture(true,false);let mut gpu=CpuGpu::default();
        next(&mut app,None);assert_eq!(upload(&mut app,&mut gpu,false),1);
        app.world.set_block_quiet(EDIT,GLASS);app.queue_affected(EDIT);
        next(&mut app,gpu.ticket(POS));
        assert!(matches!(app.mesh_ready.front().unwrap().partial.as_ref().unwrap().work,Work::Delta{..}));
        gpu.chunks.clear(); // dispositivo/evicção depois de enviar
        assert_eq!(upload(&mut app,&mut gpu,false),0);
        next(&mut app,None);
        assert_eq!(app.mesh_ready.front().unwrap().partial.as_ref().unwrap().work,Work::Full);
        assert_eq!(upload(&mut app,&mut gpu,false),1);gpu.check(&app);
        println!("MESH_APP_WRONG_GPU_OK need_full=1 retry=1");
    }

    #[test]
    fn mesh_app_partial_backlog_and_eviction_bound() {
        let mut app=fixture(true,false);
        let mut gpu=CpuGpu::default();
        // Publique o alvo primeiro, depois outros 20 residentes: a GPU
        // mantém o alvo, mas a base CPU deve ser expulsa do cache de 16.
        next(&mut app,None);assert_eq!(upload(&mut app,&mut gpu,false),1);
        let original=gpu.ticket(POS).unwrap();
        for x in 1..=20 {
            let pos=POS.offset(x,0);
            let mut c=Chunk::new(pos);c.set(8,80,8,STONE);
            app.world.insert_chunk(c);
            assert_eq!(app.streamer.prime(&mut app.world,pos,0),vec![pos]);
            app.queue_mesh(pos);
        }
        let cap=app.config.settings().mesh_in_flight;
        while app.mesh_ready.len()<cap {
            let n=app.submit_snapshots_impl(&mut FrameBudget::new([false,false,true],STREAM_EST_FLOOR_MS),|_,p|gpu.ticket(p));
            assert!(n>0);drain(&mut app);
            assert!(app.mesh_ready.len()+app.meshing.in_flight()<=cap);
        }
        assert_eq!(app.mesh_ready.len(),cap);
        assert_eq!(app.submit_snapshots_impl(&mut FrameBudget::new([false,false,true],STREAM_EST_FLOOR_MS),|_,p|gpu.ticket(p)),0);
        while !app.mesh_queue.is_empty() || !app.mesh_ready.is_empty() {
            let uploaded=upload(&mut app,&mut gpu,false);
            let submitted=app.submit_snapshots_impl(&mut FrameBudget::new([false,false,true],STREAM_EST_FLOOR_MS),|_,p|gpu.ticket(p));
            assert!(uploaded+submitted>0);drain(&mut app);
            assert!(app.mesh_ready.len()<=cap);
        }
        assert_eq!(gpu.chunks.len(),21);
        assert_eq!(app.mesh_partial.as_ref().unwrap().gate.cached_bases(),16);
        assert_eq!(gpu.ticket(POS),Some(original));
        app.world.set_block_quiet(EDIT,GLASS);app.queue_mesh(POS);
        next(&mut app,Some(original));
        assert_eq!(app.mesh_ready.front().unwrap().partial.as_ref().unwrap().work,Work::Full);
        assert_eq!(upload(&mut app,&mut gpu,false),1);gpu.check(&app);
        println!("MESH_APP_BACKLOG_OK ready_cap={cap} cache_cap=16 evicted=1 full=1");
    }

    fn readback(device:&wgpu::Device,queue:&wgpu::Queue,buffer:&wgpu::Buffer)->Vec<u8> {
        let dst=device.create_buffer(&wgpu::BufferDescriptor{label:Some("readback mesh app"),
            size:buffer.size(),usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,
            mapped_at_creation:false});
        let mut encoder=device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(buffer,0,&dst,0,buffer.size());queue.submit([encoder.finish()]);
        let (tx,rx)=std::sync::mpsc::channel();
        dst.slice(..).map_async(wgpu::MapMode::Read,move|result|{let _=tx.send(result);});
        device.poll(wgpu::Maintain::Wait);
        rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        let data=dst.slice(..).get_mapped_range().to_vec();dst.unmap();data
    }

    fn gpu_bytes(device:&wgpu::Device,queue:&wgpu::Queue,chunk:&ChunkBuffers)->Vec<Bytes>{
        chunk.sections.iter().map(|s|{
            let pair=|b:&Option<BufferPair>| b.as_ref().map(|(v,i,_)|
                (readback(device,queue,v),readback(device,queue,i))).unwrap_or_default();
            let (a,b)=pair(&s.opaque);let(c,d)=pair(&s.transparent);
            Bytes{buffers:[a,b,c,d],quads:s.quads}
        }).collect()
    }

    #[test]
    #[ignore="requer adaptador GPU offscreen real, incluído no gate Linux"]
    fn mesh_app_partial_actual_gpu_bytes() {
        let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{
            backends:wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
        let adapter=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        let info=adapter.get_info();
        println!("MESH_APP_GPU_ADAPTER backend={:?} type={:?}",info.backend,info.device_type);
        let (device,queue)=pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor{
            label:Some("App mesh partial QA"),required_features:wgpu::Features::empty(),
            required_limits:wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints:wgpu::MemoryHints::default()},None)).unwrap();
        let mut app=fixture(true,false);
        let mut chunks=HashMap::<ChunkPos,ChunkBuffers>::new();
        let ticket=|c:&HashMap<ChunkPos,ChunkBuffers>|c.get(&POS).and_then(|chunk|chunk.ticket);
        let publish=|app:&mut App,c:&mut HashMap<ChunkPos,ChunkBuffers>,fail:bool|{
            app.upload_ready_impl(&mut FrameBudget::new([false,true,false],STREAM_EST_FLOOR_MS),|app,r|{
                let gpu=ticket(c);
                app.mesh_partial.as_mut().unwrap().publish(r,gpu,|t,w,e,n|apply_gpu(&device,c,t,w,e,n,true,fail))
            })
        };
        let check=|app:&App,c:&ChunkBuffers| {
            let (want,conn)=oracle(app);
            assert_eq!(gpu_bytes(&device,&queue,c),want);assert_eq!(c.connectivity,conn);
        };
        next(&mut app,None);assert_eq!(publish(&mut app,&mut chunks,false),1);
        check(&app,&chunks[&POS]);
        let initial=ticket(&chunks).unwrap();
        // Mantém a identidade do buffer de uma seção distante, além
        // de provar os bytes da malha completa depois da remoção.
        let kept=chunks[&POS].sections[10].opaque.as_ref().unwrap().0.global_id();
        app.world.set_block_quiet(EDIT,AIR);
        app.world.set_block_quiet(IVec3::new(10,80,8),AIR);
        app.queue_affected(EDIT);next(&mut app,Some(initial));
        assert_eq!(publish(&mut app,&mut chunks,false),1);check(&app,&chunks[&POS]);
        assert_eq!(chunks[&POS].sections[10].opaque.as_ref().unwrap().0.global_id(),kept);
        let old=ticket(&chunks);let before=gpu_bytes(&device,&queue,&chunks[&POS]);
        app.world.set_block_quiet(EDIT,STONE);app.queue_affected(EDIT);next(&mut app,old);
        assert_eq!(publish(&mut app,&mut chunks,true),0);
        assert_eq!(ticket(&chunks),old);assert_eq!(gpu_bytes(&device,&queue,&chunks[&POS]),before);
        next(&mut app,old);assert_eq!(app.mesh_ready.front().unwrap().partial.as_ref().unwrap().work,Work::Full);
        assert_eq!(publish(&mut app,&mut chunks,false),1);check(&app,&chunks[&POS]);
        // Novo dispositivo simulado pela perda de todas as identidades;
        // fluxo App invalida as bases e publica Full.
        chunks.clear();app.mesh_device_replaced();next(&mut app,None);
        assert_eq!(publish(&mut app,&mut chunks,false),1);check(&app,&chunks[&POS]);
        println!("MESH_APP_GPU_OK full=1 delta=1 retained=1 rollback=1 retry=1 recreate=1 bytes_equal=1");
    }

    fn percentile(mut ns:Vec<u128>,p:usize)->f64 {
        ns.sort_unstable();ns[(ns.len()*p).div_ceil(100).saturating_sub(1).min(ns.len()-1)] as f64/1_000_000.
    }
    #[test]
    #[ignore="medição release CPU; sem GPU/driver/FPS"]
    fn mesh_app_partial_release_cpu_ab() {
        let mut old=fixture(false,true);let mut new=fixture(true,true);let mut gpu=CpuGpu::default();
        // A/B no mesmo terreno; alterna ordem para reduzir viés térmico.
        let y=(0..crate::chunk::WORLD_HEIGHT).rev().find(|&y|old.world.get_block(IVec3::new(8,y,8))!=AIR).unwrap()+1;
        let p=IVec3::new(8,y,8);assert!(y<crate::chunk::WORLD_HEIGHT);
        let mut measurements=[Vec::<[u128;4]>::new(),Vec::<[u128;4]>::new()];
        let mut bytes=[0usize;2];
        for round in 0..13 {
            if round!=0 {
                let id=if round%2==0{AIR}else{GLASS};
                for app in [&mut old,&mut new] {app.world.set_block(p,id);app.queue_affected(p);}
            }
            let mut previous=None;
            for i in if round%2==0{[0,1]}else{[1,0]} {
                if i==0 {
                    let (capture,worker)=next(&mut old,None);
                    let t=Instant::now();
                    let base=old.mesh_ready.front().unwrap();
                    let packed=base.sections.iter().map(Bytes::from_mesh).collect::<Vec<_>>();
                    let conn=base.connectivity;
                    let count=packed.iter().map(Bytes::bytes).sum::<usize>();
                    assert_eq!(old.upload_ready(&mut FrameBudget::new([false,true,false],STREAM_EST_FLOOR_MS)),1);
                    let upload=t.elapsed();
                    previous=Some((packed,conn));
                    bytes[0]+=count;
                    measurements[0].push([capture.as_nanos(),worker.as_nanos(),upload.as_nanos(),
                        (capture+worker+upload).as_nanos()]);
                }else{
                    let (capture,worker)=next(&mut new,gpu.ticket(POS));
                    let t=Instant::now();assert_eq!(upload(&mut new,&mut gpu,false),1);let upload=t.elapsed();
                    bytes[1]+=gpu.last_bytes;
                    measurements[1].push([capture.as_nanos(),worker.as_nanos(),upload.as_nanos(),
                        (capture+worker+upload).as_nanos()]);
                }
            }
            let (expected,conn)=previous.unwrap();let got=&gpu.chunks[&POS];
            assert_eq!(got.sections,expected);assert_eq!(got.connectivity,conn);
        }
        for (i,mode) in ["full","partial"].into_iter().enumerate(){
            let m=&measurements[i];let cold=m[0][3] as f64/1_000_000.;
            let sample=|j,p|percentile(m[1..].iter().map(|row|row[j]).collect(),p);
            println!("MESH_APP_CPU_AB mode={mode} cold_ms={cold:.3} capture_p50={:.3} worker_p50={:.3} upload_guard_pack_p50={:.3} total_p50={:.3} total_p95={:.3} bytes={}",
                sample(0,50),sample(1,50),sample(2,50),sample(3,50),sample(3,95),bytes[i]);
        }
        println!("MESH_APP_CPU_AB_OK rounds=13 edits=12 byte_equal=1 conn_equal=1 proxy=1");
    }
}
