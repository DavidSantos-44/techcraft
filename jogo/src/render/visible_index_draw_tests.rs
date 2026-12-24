//! Prova integrada da BFS até as listas ordenadas e os bytes de upload.
//! Não mede GPU/FPS; usa exatamente a conversão GpuVertex do renderer.
use super::*;
use crate::{dimension::Dimension,generation::{generate_chunk_for,terrain_height,infernal_floor_height},
    occlusion::{chunk_connectivity,visible_sections_qa},meshing::{mesh_snapshot_sections,Vertex}};
use std::hint::black_box;

#[derive(Debug,PartialEq,Eq)]
struct Payload {
    id:(ChunkPos,usize,bool),
    vertices:Vec<u8>,
    indices:Vec<u8>,
    count:usize,
}
fn pack(cp:ChunkPos,section:usize,transparent:bool,v:&[Vertex],i:&[u32])->Option<Payload>{
    if i.is_empty(){return None;}
    let gpu:Vec<GpuVertex>=v.iter().map(GpuVertex::from).collect();
    Some(Payload{id:(cp,section,transparent),vertices:bytemuck::cast_slice(&gpu).to_vec(),
        indices:bytemuck::cast_slice(i).to_vec(),count:i.len()})
}
impl Payload {fn bytes(&self)->usize{self.vertices.len()+self.indices.len()}}
struct Section {
    quads:usize,opaque:Option<Payload>,transparent:Option<Payload>,
}
struct Scene {
    active:HashSet<ChunkPos>,
    published:HashMap<ChunkPos,([Connectivity;SECTIONS_PER_CHUNK],Vec<Section>)>,
    center:ChunkPos,dim:Dimension,seed:u64,
}
impl Scene {
    fn new(dim:Dimension,base:u64,center:ChunkPos)->Self{
        let mut world=World::new_dimension(base,dim);
        let seed=world.seed;
        let mut active=HashSet::new();
        for dz in -6..=6{for dx in -6..=6{
            let cp=center.offset(dx,dz);
            active.insert(cp);world.insert_chunk(generate_chunk_for(dim,seed,cp));
        }}
        let mut published=HashMap::new();
        for &cp in &active{
            let chunk=world.chunk(cp).unwrap();
            let snapshot=ChunkSnapshot::capture_world(chunk,&world,Some(seed));
            let conn=chunk_connectivity(chunk,&world.registry);
            let sections=mesh_snapshot_sections(&snapshot,&world.registry).into_iter().enumerate().map(|(section,m)|Section{
                quads:m.quad_count(),opaque:pack(cp,section,false,&m.vertices,&m.indices),
                transparent:pack(cp,section,true,&m.transparent_vertices,&m.transparent_indices),
            }).collect();
            published.insert(cp,(conn,sections));
        }
        Self{active,published,center,dim,seed}
    }
    fn connectivity(&self)->HashMap<SectionPos,Connectivity>{
        self.published.iter().flat_map(|(&p,(conn,_))|conn.iter().enumerate().map(move |(i,&c)|(SectionPos::new(p,i),c))).collect()
    }
    fn rows(&self,eye:Vec3,frustum:&Frustum,visible:&HashSet<SectionPos>)->WorldDrawLists<'_,Payload>{
        // Mesma iteração (HashMap de chunks, seguida de índice da seção)
        // e mesmas funções de coleção e sort utilizadas por Gfx::draw.
        let sections=self.published.iter().flat_map(|(&p,(_,sections))|sections.iter().enumerate()
            .map(move |(i,s)|(p,i,s.quads,s.opaque.as_ref(),s.transparent.as_ref())));
        let (mut opaque,mut transparent)=collect_world_draw_lists(sections,eye,|sp,b|visible.contains(&sp)&&frustum.intersects_aabb(b));
        sort_world_opaque(&mut opaque);sort_world_transparent(&mut transparent);
        (opaque,transparent)
    }
    fn camera(&self,i:i32)->(Vec3,Frustum){
        let (x,z)=self.center.origin();
        let x=x+(i%8-4)*16+7;let z=z+(i/8-2)*16+9;
        let ground=match self.dim{Dimension::Infernal=>infernal_floor_height(self.seed,x,z),
            _=>terrain_height(self.seed,x,z)}as f32;
        let y=match i%3{0=>ground+3.,1=>ground-12.,_=>ground+30.};
        let eye=Vec3::new(x as f32+0.5,y,z as f32+0.5);
        let a=i as f32*std::f32::consts::TAU/24.;
        let dir=Vec3::new(a.sin(),-0.27,a.cos()).normalized();
        let f=Frustum::from_view_proj(mat_mul(perspective(1.22,16./9.,0.1,260.),view_matrix(eye,dir)));
        (eye,f)
    }
}
#[derive(Default)]
struct Counters {opaque:usize,transparent:usize,bytes:usize,views:usize,hits:usize,misses:usize}
fn verify(a:WorldDrawLists<'_,Payload>,b:WorldDrawLists<'_,Payload>,count:&mut Counters){
    assert_eq!(a.0.len(),b.0.len());assert_eq!(a.1.len(),b.1.len());
    for ((da,ca,pa),(db,cb,pb)) in a.0.into_iter().zip(b.0){
        assert_eq!(da.to_bits(),db.to_bits());assert_eq!(ca,cb);
        assert!(std::ptr::eq(pa,pb),"buffer opaco diferente");
        assert_eq!(pa,pb);count.opaque+=1;count.bytes+=pa.bytes();
    }
    for ((da,pa),(db,pb)) in a.1.into_iter().zip(b.1){
        assert_eq!(da.to_bits(),db.to_bits());
        assert!(std::ptr::eq(pa,pb),"buffer translúcido diferente");
        assert_eq!(pa,pb);count.transparent+=1;count.bytes+=pa.bytes();
    }
    count.views+=1;
}

#[test]
#[ignore="medição release integrada, terreno real raio 6; apenas CPU"]
fn visible_index_draw_trace_real(){
    let preset=GraphicsPreset::Bonito.settings();
    assert_eq!(preset.shadow_resolution,1280);
    assert_eq!(preset.radius,6);
    assert!(preset.occlusion_culling);
    let mut total=Counters::default();
    for (dim,seed,center) in [(Dimension::Overworld,10972397103727567392,ChunkPos::new(23,-15)),
        (Dimension::Infernal,23,ChunkPos::new(-2,-3))]{
        let mut scene=Scene::new(dim,seed,center);
        assert_eq!(scene.active.len(),169);
        let mut elapsed=[Vec::<f64>::new(),Vec::<f64>::new()];
        let mut caches=[VisibleCache::default(),VisibleCache::default()];
        for phase in 0..2{
            if phase==1{
                // Alguns chunks ativos ainda não têm upload/conectividade,
                // e outros saíram do raio. A versão do publisher muda.
                scene.active.retain(|p|(p.x+p.z).rem_euclid(5)!=0);
                scene.published.retain(|p,_|scene.active.contains(p)&&(p.x-p.z).rem_euclid(7)!=0);
            }
            let conn=scene.connectivity();
            let version=phase as u64+1;
            for repeat in 0..6{
                for i in 0..24{
                    let (eye,frustum)=scene.camera(i);
                    // Cache real: a primeira consulta usa a BFS; a segunda
                    // na mesma chave precisa devolver a mesma Rc.
                    let a=caches[0].get_or_compute(eye,version,scene.active.len(),6,||visible_sections_qa::<false>(eye,&conn,&scene.active));
                    let b=caches[1].get_or_compute(eye,version,scene.active.len(),6,||visible_sections_qa::<true>(eye,&conn,&scene.active));
                    assert_eq!(a,b);
                    let again_a=caches[0].get_or_compute(eye,version,scene.active.len(),6,||panic!("cache A perdeu chave"));
                    let again_b=caches[1].get_or_compute(eye,version,scene.active.len(),6,||panic!("cache B perdeu chave"));
                    assert!(std::rc::Rc::ptr_eq(&a,&again_a)&&std::rc::Rc::ptr_eq(&b,&again_b));
                    let run=|dense|{
                        // Erro de cache: BFS e listas/ordenação (não
                        // inclui geração, leitura de bytes nem GPU).
                        let t=Instant::now();
                        let v=if dense{visible_sections_qa::<true>(eye,&conn,&scene.active)}else{visible_sections_qa::<false>(eye,&conn,&scene.active)};
                        let lists=scene.rows(eye,&frustum,&v);
                        black_box(&lists);(lists,t.elapsed().as_secs_f64()*1000.)
                    };
                    let ((rows_a,ta),(rows_b,tb))=if (i+repeat+phase)%2==0{(run(false),run(true))}else{let b=run(true);(run(false),b)};
                    verify(rows_a,rows_b,&mut total);
                    if repeat>0{elapsed[0].push(ta);elapsed[1].push(tb);}
                }
            }
        }
        assert_eq!(caches[0].hits,caches[1].hits);assert_eq!(caches[0].misses,caches[1].misses);
        total.hits+=caches[0].hits as usize;total.misses+=caches[0].misses as usize;
        let p=|v:&mut Vec<f64>|{v.sort_by(f64::total_cmp);(v[v.len()/2],v[v.len()*95/100])};
        let (a50,a95)=p(&mut elapsed[0]);let (b50,b95)=p(&mut elapsed[1]);
        println!("VISIBLE_DRAW_CPU dim={dim:?} samples={} p50_old={a50:.5} p50_new={b50:.5} p95_old={a95:.5} p95_new={b95:.5}",elapsed[0].len());
    }
    assert_eq!(total.views,576);assert!(total.opaque>0&&total.transparent>0&&total.bytes>0);
    assert!(total.hits>0&&total.misses>0);
    println!("VISIBLE_DRAW_EXACT_OK worlds=2 radius=6 shadows=1280 views={} opaque={} transparent={} bytes={} cache_hits={} cache_misses={} stable_sort=1 missing_upload=1 gpu=0",total.views,total.opaque,total.transparent,total.bytes,total.hits,total.misses);
}

fn profile_render_map(scene:&Scene)->HashMap<SectionPos,Connectivity>{
    let mut map=HashMap::with_capacity(scene.published.len()*SECTIONS_PER_CHUNK);
    for (&pos,(conn,_)) in &scene.published{for (section,c) in conn.iter().enumerate(){map.insert(SectionPos::new(pos,section),*c);}}
    map
}
fn profile_p50(mut v:Vec<u128>)->f64{v.sort_unstable();v[(v.len()-1)/2]as f64/1e6}
fn profile_ratio(mut v:Vec<f64>)->f64{v.sort_by(f64::total_cmp);v[(v.len()-1)/2]}
#[test]
#[ignore="QA profile-only dense BFS HashSet emission and exact draw probes"]
fn dense_hash_emission_and_draw_probe_profile(){
    let preset=GraphicsPreset::Bonito.settings();assert_eq!((preset.radius,preset.shadow_resolution),(6,1280));
    let mut total=Counters::default();let mut eligible=true;
    for (dim,seed,center) in [(Dimension::Overworld,10972397103727567392,ChunkPos::new(23,-15)),(Dimension::Infernal,23,ChunkPos::new(-2,-3))]{
        let mut scene=Scene::new(dim,seed,center);let chosen=center.offset(4,4);
        for cadence in [0usize,3,1]{
            let mut removed=None;let mut samples:[Vec<u128>;7]=std::array::from_fn(|_|Vec::new());
            let mut ratios=Vec::new();let mut without_map=Vec::new();let mut cap=0;let mut probes_total=0;let mut hits_total=0;
            for frame in 0..144{
                if cadence!=0&&frame%cadence==0{
                    if let Some(row)=removed.take(){assert!(scene.published.insert(chosen,row).is_none());if cadence==1{assert!(scene.active.insert(chosen));}}
                    else{removed=Some(scene.published.remove(&chosen).unwrap());if cadence==1{assert!(scene.active.remove(&chosen));}}
                }
                let (eye,frustum)=scene.camera((frame%24)as i32);
                let t=Instant::now();let conn=profile_render_map(&scene);let map_ns=t.elapsed().as_nanos();
                let (vis,[grid,bfs,emit],fallback)=crate::occlusion::qa_dense_emit_profile(eye,&conn,&scene.active);assert!(!fallback);
                let t=Instant::now();let rows=scene.rows(eye,&frustum,&vis);black_box(&rows);let rows_ns=t.elapsed().as_nanos();
                let real=visible_sections_qa::<true>(eye,&conn,&scene.active);assert_eq!(vis,real);
                verify(rows,scene.rows(eye,&frustum,&real),&mut total);
                // Exact membership call footprint of collect_world_draw_lists;
                // repeat hot lookup batch, excluding frustum/sort. This is
                // an upper bound on removable hash cost (dense probe isn't free).
                let probes:Vec<_>=scene.published.iter().flat_map(|(&p,(_,sections))|sections.iter().enumerate().filter_map(move|(i,s)|{
                    ((s.quads!=0&&s.opaque.is_some())||s.transparent.is_some()).then_some(SectionPos::new(p,i))
                })).collect();
                let mut hits=0usize;let t=Instant::now();
                for _ in 0..4{for p in &probes{hits+=usize::from(black_box(&vis).contains(black_box(p)));}}
                let probe=t.elapsed().as_nanos()/4;assert_eq!(hits%4,0);black_box(hits);
                probes_total+=probes.len();hits_total+=hits/4;
                let full=map_ns+grid+bfs+emit+rows_ns;
                for (slot,value) in samples.iter_mut().zip([map_ns,grid,bfs,emit,rows_ns,probe,full]){slot.push(value);}
                ratios.push(100.*(emit+probe) as f64/full.max(1)as f64);
                without_map.push(100.*(emit+probe)as f64/(full-map_ns).max(1)as f64);
                cap=cap.max(vis.capacity());
            }
            if let Some(row)=removed.take(){assert!(scene.published.insert(chosen,row).is_none());if cadence==1{assert!(scene.active.insert(chosen));}}
            assert_eq!((scene.published.len(),scene.active.len()),(169,169));
            let p=profile_ratio(ratios);let q=profile_ratio(without_map);
            let phase_eligible=p>=20.;eligible&=phase_eligible;
            let times=samples.map(profile_p50);
            println!("DENSE_HASH_PROFILE dim={dim:?} cadence={cadence} views=144 map_ms={:.5} grid_ms={:.5} bfs_ms={:.5} hash_emit_ms={:.5} rows_ms={:.5} hash_probes_ms={:.5} total_ms={:.5} upper_bound_percent={p:.2} excluding_map_percent={q:.2} potential20={} probes={probes_total} hits={hits_total} hash_capacity={cap} hash_payload_min_bytes={} dense_rectangle_bytes={} exact=1",times[0],times[1],times[2],times[3],times[4],times[5],times[6],usize::from(phase_eligible),cap*std::mem::size_of::<SectionPos>(),13*13*SECTIONS_PER_CHUNK);
        }
        let outside=Vec3::new((center.x+100)as f32*16.,128.,center.z as f32*16.);
        let conn=profile_render_map(&scene);let(v,_,fallback)=crate::occlusion::qa_dense_emit_profile(outside,&conn,&scene.active);
        assert!(fallback);assert_eq!(v,visible_sections_qa::<true>(outside,&conn,&scene.active));
        assert_eq!(v.len(),169*SECTIONS_PER_CHUNK);
    }
    assert_eq!(total.views,864);
    println!("DENSE_HASH_PROFILE_OK worlds=2 views=864 opaque={} transparent={} bytes={} exact=1 order=1 fallback=1 eligible20_all={} profile_only=1",total.opaque,total.transparent,total.bytes,usize::from(eligible));
}
