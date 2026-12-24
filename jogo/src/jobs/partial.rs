//! Caminho QA no worker real, com resposta separada da fila usada pelo App.
use super::{MeshPool, MeshRequest};
use crate::{
    block::BlockRegistry,
    mesh_publication_probe::{Ticket, Work},
    meshing::{ChunkSnapshot, Mesh, OwnedSectionBase},
    occlusion::{connectivity_with_summaries, Connectivity, SECTIONS_PER_CHUNK},
    vanilla_model::ModelBake,
};
use std::sync::{
    mpsc::{channel, Receiver, Sender},
    Arc,
};

pub(super) struct AppPartialJob {
    ticket: Ticket,
    snapshot: Arc<ChunkSnapshot>,
    registry: Arc<BlockRegistry>,
    models: Option<Arc<ModelBake>>,
    base: Option<PartialBase>,
}

pub(super) struct PartialJob {
    job: AppPartialJob,
    response: Sender<PartialResult>,
}

/// Não é possível trocar o ticket de uma base por engano.
#[derive(Clone)]
pub struct PartialBase {
    id: Ticket,
    data: Arc<OwnedSectionBase>,
}

pub struct PartialResult {
    pub ticket: Ticket,
    pub work: Work,
    pub sections: Vec<Option<Mesh>>,
    pub connectivity: [Connectivity; SECTIONS_PER_CHUNK],
    pub quad_count: usize,
    pub next: PartialBase,
    pub worker_elapsed: std::time::Duration,
}

impl MeshPool {
    /// Experimental. Compartilha workers, mas não polui a fila de resultados
    /// completos do App. O chamador limita quantos pedidos QA mantém pendentes.
    pub fn submit_partial(
        &mut self,
        ticket: Ticket,
        snapshot: Arc<ChunkSnapshot>,
        registry: Arc<BlockRegistry>,
        models: Option<Arc<ModelBake>>,
        base: Option<PartialBase>,
    ) -> Option<Receiver<PartialResult>> {
        if ticket.chunk != snapshot.pos {
            return None;
        }
        let (response, result) = channel();
        self.requests
            .as_ref()?
            .send(MeshRequest::Partial(PartialJob {
                job: AppPartialJob { ticket, snapshot, registry, models, base },
                response,
            }))
            .ok()?;
        Some(result)
    }

    /// Mesmo pool, fila e teto em voo do caminho antigo; resposta pela
    /// fila de MeshJobResult normal. Nenhum thread extra para o App.
    pub fn submit_partial_app(
        &mut self, ticket: Ticket, snapshot: ChunkSnapshot,
        registry: Arc<BlockRegistry>, models: Option<Arc<ModelBake>>, base: Option<PartialBase>,
    ) -> bool {
        if snapshot.pos != ticket.chunk { return false; }
        let Some(tx) = &self.requests else { return false };
        if tx.send(MeshRequest::AppPartial(AppPartialJob {
            ticket, snapshot: Arc::new(snapshot), registry, models, base,
        })).is_err() { return false; }
        self.in_flight += 1;
        true
    }
}

impl PartialJob {
    pub(super) fn process(self,#[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset:bool) {
        let _ = self.response.send(self.job.process(#[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset));
    }
}

impl AppPartialJob {
    pub(super) fn process(self,#[cfg(any(test,feature="qa-mesh-ordered-bitset"))] qa_bitset:bool) -> PartialResult {
        let began = std::time::Instant::now();
        let Self { ticket, snapshot, registry, models, base } = self;
        let base = base.filter(|b| {
            b.id.chunk == ticket.chunk
                && b.id.epoch == ticket.epoch
                && b.id.residency == ticket.residency
                && b.id.seq < ticket.seq
        });
        let connectivity = connectivity_with_summaries(
            &|x, y, z| snapshot.block_local(x, y, z),
            &registry,
            snapshot.section_summaries(),
        );
        #[cfg(any(test,feature="qa-mesh-ordered-bitset"))]
        let (next,sections)=if qa_bitset{
            OwnedSectionBase::build_qa_bitset(snapshot,registry,models,ticket.epoch,base.as_ref().map(|b|b.data.as_ref()))
        }else{
            OwnedSectionBase::build(snapshot,registry,models,ticket.epoch,base.as_ref().map(|b|b.data.as_ref()))
        };
        #[cfg(not(any(test,feature="qa-mesh-ordered-bitset")))]
        let (next, sections) = OwnedSectionBase::build(
            snapshot,
            registry,
            models,
            ticket.epoch,
            base.as_ref().map(|b| b.data.as_ref()),
        );
        let work = if sections.iter().all(Option::is_some) {
            Work::Full
        } else {
            Work::Delta {
                base: base.expect("seção reutilizada sem base").id,
            }
        };
        PartialResult {
            ticket,
            work,
            sections,
            connectivity,
            quad_count: next.total_quads(),
            next: PartialBase { id: ticket, data: Arc::new(next) },
            worker_elapsed: began.elapsed(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{AIR, STONE},
        chunk::ChunkPos,
        math::IVec3,
        mesh_publication_probe::{MeshPublicationProbe, Outcome},
        world::World,
    };
    use std::time::Duration;

    #[test]
    fn mesh_worker_partial_preserva_ordem_conectividade_e_totais() {
        let mut pool = MeshPool::new(2);
        let mut gate = MeshPublicationProbe::<PartialBase>::default();
        let mut world = World::new(68);
        let p = ChunkPos::new(0, 0);
        let capture = |w: &World| ChunkSnapshot::capture_world(w.chunk(p).unwrap(), w, None);
        let registry = Arc::new(world.registry.clone());
        let upper = IVec3::new(8, 16, 8);
        let lower = IVec3::new(8, 15, 8);
        let distant = IVec3::new(8, 80, 8);
        for point in [upper, lower, distant] {
            world.set_block_quiet(point, STONE);
        }
        let first = gate.enter(p);
        let receive =
            |rx: Receiver<PartialResult>| rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let result = receive(
            pool.submit_partial(
                first,
                Arc::new(capture(&world)),
                registry.clone(),
                None,
                None,
            )
            .unwrap(),
        );
        assert_eq!(result.work, Work::Full);
        let mut visible = result
            .sections
            .into_iter()
            .map(Option::unwrap)
            .collect::<Vec<_>>();
        let mut gpu = Some(first);
        assert_eq!(
            gate.publish(first, result.work, None, result.next, || true),
            Outcome::Published
        );

        world.set_block_quiet(upper, AIR);
        let previous = gate.dirty(p).unwrap();
        let (_, data) = gate.base_for(previous, gpu).unwrap();
        let old_rx = pool
            .submit_partial(
                previous,
                Arc::new(capture(&world)),
                registry.clone(),
                None,
                Some(data.clone()),
            )
            .unwrap();
        world.set_block_quiet(lower, AIR);
        let last = gate.dirty(p).unwrap();
        let (_, data) = gate.base_for(last, gpu).unwrap();
        let rx = pool
            .submit_partial(
                last,
                Arc::new(capture(&world)),
                registry.clone(),
                None,
                Some(data.clone()),
            )
            .unwrap();
        pool.submit(last.epoch, last.seq, capture(&world), (*registry).clone());

        let result = receive(rx);
        assert_eq!(result.ticket, last);
        assert_eq!(result.work, Work::Delta { base: first });
        assert_eq!(result.sections.iter().flatten().count(), 2);
        assert_eq!(
            gate.publish(last, result.work, gpu, result.next, || {
                for (slot, replacement) in visible.iter_mut().zip(result.sections) {
                    if let Some(mesh) = replacement {
                        *slot = mesh;
                    }
                }
                gpu = Some(last);
                true
            }),
            Outcome::Published
        );
        let late = receive(old_rx);
        assert_eq!(
            gate.publish(late.ticket, late.work, gpu, late.next, || panic!(
                "late upload"
            )),
            Outcome::Discarded
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let full = loop {
            if let Some(full) = pool.try_recv() {
                break full;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "worker completo indisponível"
            );
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(visible[0].vertices.is_empty() && visible[1].vertices.is_empty());
        assert!(!visible[5].vertices.is_empty());
        assert_eq!(visible, full.sections);
        assert_eq!(result.connectivity, full.connectivity);
        assert_eq!(result.quad_count, full.quad_count);
        assert_eq!(pool.in_flight(), 0);
        let current = gate.dirty(p).unwrap();
        let (_, data) = gate.base_for(current, gpu).unwrap();
        let fallback = receive(
            pool.submit_partial(
                current,
                Arc::new(capture(&world)),
                Arc::new((*registry).clone()),
                None,
                Some(data.clone()),
            )
            .unwrap(),
        );
        assert_eq!(
            fallback.work,
            Work::Full,
            "um registro novo invalida o reuso"
        );
        assert_eq!(
            fallback
                .sections
                .into_iter()
                .map(Option::unwrap)
                .collect::<Vec<_>>(),
            visible
        );
        println!(
            "MESH_PARTIAL_WORKER_OK workers=2 replaced=2 stale=1 full_oracle=1 registry_fallback=1"
        );
    }
}

#[cfg(test)]
mod qa_bitset_partial {
    use super::*;
    use crate::{block::{AIR,GLOWSTONE,WATER,WATER_FLOWING,WATER_FALLING},chunk::ChunkPos,math::IVec3,mesh_publication_probe::{MeshPublicationProbe,Outcome},world::World,meshing::{Vertex,mesh_snapshot_sections_with_models}};
    use std::time::{Duration,Instant};
    fn vb(a:&Vertex,b:&Vertex)->bool{a.position.map(f32::to_bits)==b.position.map(f32::to_bits)&&a.normal.map(f32::to_bits)==b.normal.map(f32::to_bits)&&a.color.map(f32::to_bits)==b.color.map(f32::to_bits)&&a.uv.map(f32::to_bits)==b.uv.map(f32::to_bits)&&a.tile==b.tile&&a.light.map(f32::to_bits)==b.light.map(f32::to_bits)}
    fn exact(a:&Mesh,b:&Mesh)->bool{a.indices==b.indices&&a.transparent_indices==b.transparent_indices&&a.vertices.len()==b.vertices.len()&&a.transparent_vertices.len()==b.transparent_vertices.len()&&a.vertices.iter().zip(&b.vertices).all(|(a,b)|vb(a,b))&&a.transparent_vertices.iter().zip(&b.transparent_vertices).all(|(a,b)|vb(a,b))}
    fn compare_visible(a:&[Mesh],b:&[Mesh])->usize{
        assert_eq!(a.len(),b.len());let mut bytes=0;
        for(x,y)in a.iter().zip(b){assert!(exact(x,y));bytes+=(x.vertices.len()+x.transparent_vertices.len())*std::mem::size_of::<Vertex>()+(x.indices.len()+x.transparent_indices.len())*4;}
        bytes
    }
    fn job(pool:&mut MeshPool,w:&World,t:Ticket,reg:&Arc<BlockRegistry>,base:Option<PartialBase>){
        let snap=ChunkSnapshot::capture_world(w.chunk(t.chunk).unwrap(),w,Some(7));
        assert!(pool.submit_partial_app(t,snap,reg.clone(),None,base));
    }
    fn receive(pool:&mut MeshPool)->PartialResult{
        let start=Instant::now();loop{
            if let Some(r)=pool.try_recv(){let p=r.partial.unwrap();assert_eq!((r.pos,r.epoch,r.seq,r.quad_count),(p.ticket.chunk,p.ticket.epoch,p.ticket.seq,p.quad_count));assert_eq!(r.connectivity,p.connectivity);return p;}
            assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(100));
        }
    }
    #[derive(Default)]
    struct RowStats{compared:usize,block_diff:usize,light_diff:usize,old_rows:usize,new_rows:usize}
    fn rows(a:&PartialBase,b:&PartialBase,stats:&mut RowStats){
        for (x,y) in a.data.qa_read_ranges().into_iter().zip(b.data.qa_read_ranges()){
            stats.compared+=1;stats.block_diff+=usize::from((x.0,x.1)!=(y.0,y.1));stats.light_diff+=usize::from((x.2,x.3)!=(y.2,y.3));
            stats.old_rows+=(x.1-x.0).max(0)as usize;stats.new_rows+=(y.1-y.0).max(0)as usize;
        }
    }
    fn apply(old:&mut Vec<Mesh>,sections:Vec<Option<Mesh>>){
        if old.is_empty(){*old=sections.into_iter().map(Option::unwrap).collect();}
        else{for(slot,d)in old.iter_mut().zip(sections){if let Some(m)=d{*slot=m;}}}
    }
    fn pct(v:&mut[f64],p:usize)->f64{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]}
    #[test]
    #[ignore="G29 actual worker partial Full+Delta+stale, exact read ranges"]
    fn mesh_bitset_partial_full_delta_stale_rows(){
        let(mut world,center)=crate::mesh_bitset_dense_qa::natural_fixture();
        let registry=Arc::new(world.registry.clone());let mut old_pool=MeshPool::new(1);let mut new_pool=MeshPool::new_qa_bitset(1);
        let mut positions:Vec<_>=world.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
        let mut selected=positions.iter().take(25).copied().collect::<Vec<_>>();selected.extend(positions.iter().rev().take(4).copied());
        let mut old_full=Vec::new();let mut new_full=Vec::new();let mut full_bytes=0;let mut row_stats=RowStats::default();
        for(i,&p)in selected.iter().enumerate(){
            let t=Ticket{chunk:p,epoch:1,residency:(i+1)as u64,seq:(i+1)as u64};
            let(a,b)=if i%2==0{job(&mut old_pool,&world,t,&registry,None);let a=receive(&mut old_pool);job(&mut new_pool,&world,t,&registry,None);(a,receive(&mut new_pool))}
                else{job(&mut new_pool,&world,t,&registry,None);let b=receive(&mut new_pool);job(&mut old_pool,&world,t,&registry,None);(receive(&mut old_pool),b)};
            assert_eq!((a.ticket,a.work,a.connectivity,a.quad_count),(b.ticket,b.work,b.connectivity,b.quad_count));assert_eq!(a.work,Work::Full);
            rows(&a.next,&b.next,&mut row_stats);
            old_full.push(a.worker_elapsed.as_secs_f64()*1000.);new_full.push(b.worker_elapsed.as_secs_f64()*1000.);
            let a=a.sections.into_iter().map(Option::unwrap).collect::<Vec<_>>();let b=b.sections.into_iter().map(Option::unwrap).collect::<Vec<_>>();full_bytes+=compare_visible(&a,&b);
        }
        // Actual publication protocol, one center chunk with x+1 halo.
        let p=center;let(x,z)=p.origin();let mut og=MeshPublicationProbe::<PartialBase>::default();let mut ng=MeshPublicationProbe::<PartialBase>::default();
        let first=og.enter(p);assert_eq!(ng.enter(p),first);
        job(&mut old_pool,&world,first,&registry,None);let a=receive(&mut old_pool);job(&mut new_pool,&world,first,&registry,None);let b=receive(&mut new_pool);
        assert_eq!(a.work,Work::Full);assert_eq!(b.work,Work::Full);rows(&a.next,&b.next,&mut row_stats);
        let mut visible_old=Vec::new();let mut visible_new=Vec::new();apply(&mut visible_old,a.sections);apply(&mut visible_new,b.sections);compare_visible(&visible_old,&visible_new);
        assert_eq!(og.publish(first,a.work,None,a.next,||true),Outcome::Published);assert_eq!(ng.publish(first,b.work,None,b.next,||true),Outcome::Published);
        let mut accepted=first;let mut delta_old=0;let mut delta_new=0;let mut section_pattern_diff=0;let mut old_delta_ms=0.;let mut new_delta_ms=0.;
        // Four deterministic edits: cross-section/halo water, then
        // metadata-only candle/copper (same_columns must invalidate).
        for step in 0..4{
            match step{
                0=>{world.set_block(IVec3::new(x+15,127,z+8),WATER);world.set_block(IVec3::new(x+16,127,z+8),WATER_FLOWING);world.set_block(IVec3::new(x+16,128,z+8),WATER_FALLING);}
                1=>{world.set_block(IVec3::new(x+15,127,z+8),AIR);world.set_block(IVec3::new(x+16,128,z+8),AIR);}
                2=>{let c=IVec3::new(x+11,130,z+8);world.set_block(c,crate::vela_corda::candle_block(3,true));world.set_candle_color(c,Some(crate::dye_palette::DyeColor::Red));}
                _=>{let c=IVec3::new(x+12,130,z+8);world.set_block(c,crate::cobre::alcapao(false,false,0));crate::cobre::aplicar_item(&mut world,c,crate::cobre::item(crate::cobre::Familia::Alcapao,2,true));}
            }
            let t=og.dirty(p).unwrap();assert_eq!(ng.dirty(p).unwrap(),t);
            let (_,ob)=og.base_for(t,Some(accepted)).unwrap();let(_,nb)=ng.base_for(t,Some(accepted)).unwrap();
            job(&mut old_pool,&world,t,&registry,Some(ob.clone()));let a=receive(&mut old_pool);job(&mut new_pool,&world,t,&registry,Some(nb.clone()));let b=receive(&mut new_pool);
            assert_eq!(a.ticket,b.ticket);assert_eq!(a.connectivity,b.connectivity);assert_eq!(a.quad_count,b.quad_count);
            rows(&a.next,&b.next,&mut row_stats);
            let ac=a.sections.iter().flatten().count();let bc=b.sections.iter().flatten().count();delta_old+=ac;delta_new+=bc;
            section_pattern_diff+=usize::from(a.sections.iter().map(Option::is_some).ne(b.sections.iter().map(Option::is_some)));
            old_delta_ms+=a.worker_elapsed.as_secs_f64()*1000.;new_delta_ms+=b.worker_elapsed.as_secs_f64()*1000.;
            apply(&mut visible_old,a.sections);apply(&mut visible_new,b.sections);compare_visible(&visible_old,&visible_new);
            let snap=ChunkSnapshot::capture_world(world.chunk(p).unwrap(),&world,Some(7));let oracle=mesh_snapshot_sections_with_models(&snap,&registry,None);compare_visible(&visible_new,&oracle);
            assert_eq!(og.publish(t,a.work,Some(accepted),a.next,||true),Outcome::Published);assert_eq!(ng.publish(t,b.work,Some(accepted),b.next,||true),Outcome::Published);
            if step>=2{assert_eq!((ac,bc),(16,16),"metadata must invalidate full columns");}
            accepted=t;
        }
        // Submit stale and latest before collecting; old publication is
        // refused by actual gate; latest exact, same accepted base.
        world.set_block(IVec3::new(x+8,127,z+8),GLOWSTONE);
        let stale=og.dirty(p).unwrap();assert_eq!(ng.dirty(p).unwrap(),stale);
        let(_,ob)=og.base_for(stale,Some(accepted)).unwrap();let(_,nb)=ng.base_for(stale,Some(accepted)).unwrap();
        job(&mut old_pool,&world,stale,&registry,Some(ob.clone()));job(&mut new_pool,&world,stale,&registry,Some(nb.clone()));
        world.set_block(IVec3::new(x+8,127,z+8),AIR);let latest=og.dirty(p).unwrap();assert_eq!(ng.dirty(p).unwrap(),latest);
        let(_,ob)=og.base_for(latest,Some(accepted)).unwrap();let(_,nb)=ng.base_for(latest,Some(accepted)).unwrap();
        job(&mut old_pool,&world,latest,&registry,Some(ob.clone()));job(&mut new_pool,&world,latest,&registry,Some(nb.clone()));
        let a=receive(&mut old_pool);let b=receive(&mut new_pool);assert_eq!((a.ticket,b.ticket),(stale,stale));
        assert_eq!(og.publish(stale,a.work,Some(accepted),a.next,||panic!("stale old upload")),Outcome::Discarded);
        assert_eq!(ng.publish(stale,b.work,Some(accepted),b.next,||panic!("stale bitset upload")),Outcome::Discarded);
        let a=receive(&mut old_pool);let b=receive(&mut new_pool);assert_eq!((a.ticket,b.ticket),(latest,latest));assert_eq!(a.connectivity,b.connectivity);
        rows(&a.next,&b.next,&mut row_stats);apply(&mut visible_old,a.sections);apply(&mut visible_new,b.sections);compare_visible(&visible_old,&visible_new);
        assert_eq!(og.publish(latest,a.work,Some(accepted),a.next,||true),Outcome::Published);assert_eq!(ng.publish(latest,b.work,Some(accepted),b.next,||true),Outcome::Published);
        assert_eq!((old_pool.in_flight(),new_pool.in_flight()),(0,0));
        let ot=old_full.iter().sum::<f64>();let nt=new_full.iter().sum::<f64>();let gain=1.-nt/ot;
        let op95=pct(&mut old_full,95);let np95=pct(&mut new_full,95);
        let reuse_ok=section_pattern_diff==0&&delta_new==delta_old;let row_equal=row_stats.block_diff==0&&row_stats.light_diff==0;
        println!("MESH_BITSET_PARTIAL_OK full29=29 bytes={full_bytes} old_full_ms={ot:.3} new_full_ms={nt:.3} old_p95_ms={op95:.4} new_p95_ms={np95:.4} gain_percent={:.2} threshold15={} delta4=4 replaced_old={delta_old} replaced_new={delta_new} delta_pattern_diff={section_pattern_diff} delta_old_ms={old_delta_ms:.3} delta_new_ms={new_delta_ms:.3} reuse_ok={} rows_compared={} block_row_diff={} light_row_diff={} old_rows={} new_rows={} row_equal={} stale_discarded=2 exact=1 connectivity=1 final=0/0 test_only=1",gain*100.,u8::from(gain>=0.15&&np95<=op95),u8::from(reuse_ok),row_stats.compared,row_stats.block_diff,row_stats.light_diff,row_stats.old_rows,row_stats.new_rows,u8::from(row_equal));
    }
}
