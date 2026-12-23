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
        let settings=Settings::default();
        let preset=settings.preset.settings();
        let far=settings.radius as f32*16.*preset.fog_end_frac+160.;
        let f=Frustum::from_view_proj(mat_mul(perspective(settings.fov_deg.to_radians(),16./9.,0.1,far),view_matrix(eye,dir)));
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

#[test]
#[ignore="medição release com coleta direta dos arrays publicados"]
fn visible_direct_draw_trace_real(){
    use crate::occlusion::visible_sections_from_published;
    let mut totals=[Counters::default(),Counters::default()];
    for (dim,seed,center) in [(Dimension::Overworld,10972397103727567392,ChunkPos::new(23,-15)),
        (Dimension::Infernal,23,ChunkPos::new(-2,-3))]{
        let mut scene=Scene::new(dim,seed,center);
        let mut elapsed=[Vec::<f64>::new(),Vec::<f64>::new(),Vec::<f64>::new()];
        for phase in 0..2{
            if phase==1{
                scene.active.retain(|p|(p.x+p.z).rem_euclid(5)!=0);
                // Além dos uploads faltantes, alguns buffers antigos
                // continuam publicados após perder o estado ativo.
                scene.published.retain(|p,_|(p.x-p.z).rem_euclid(7)!=0);
                assert!(scene.active.iter().any(|p|!scene.published.contains_key(p)));
                assert!(scene.published.keys().any(|p|!scene.active.contains(p)));
            }
            for repeat in 0..6{
                for i in 0..24{
                    let (eye,frustum)=scene.camera(i);
                    let run=|mode|{
                        let t=Instant::now();
                        let visible=if mode==2{
                            visible_sections_from_published(eye,scene.published.iter().map(|(&cp,(conn,_))|(cp,conn)),&scene.active)
                        }else{
                            // Mesmo orçamento de Gfx::connectivity_map e
                            // streamer.active_positions no caminho anterior.
                            let mut conn=HashMap::with_capacity(scene.published.len()*SECTIONS_PER_CHUNK);
                            for (&cp,(c,_)) in &scene.published{for (i,&v) in c.iter().enumerate(){
                                conn.insert(SectionPos::new(cp,i),v);
                            }}
                            let active=scene.active.clone();
                            if mode==0{visible_sections_qa::<false>(eye,&conn,&active)}else{visible_sections_qa::<true>(eye,&conn,&active)}
                        };
                        let rows=scene.rows(eye,&frustum,&visible);
                        black_box(&rows);(visible,rows,t.elapsed().as_secs_f64()*1000.)
                    };
                    let mut result=[None,None,None];
                    let start=(i+repeat+phase)%3;
                    for offset in 0..3{let mode=((start+offset)%3)as usize;result[mode]=Some(run(mode));}
                    let [(a,rows_a,ta),(b,rows_b,tb),(c,rows_c,tc)]=result.map(Option::unwrap);
                    assert_eq!(a,b);assert_eq!(b,c);
                    // Idênticos inclusive ordem e bytes, com os mesmos
                    // buffers que o outro algoritmo teria selecionado.
                    verify(rows_a,(rows_b.0.clone(),rows_b.1.clone()),&mut totals[0]);
                    verify(rows_b,rows_c,&mut totals[1]);
                    if repeat>0{for (v,t) in elapsed.iter_mut().zip([ta,tb,tc]){v.push(t);}}
                }
            }
            // Fallback fora do mundo ativo, mas ainda com uploads pendentes.
            let eye=Vec3::new(99999.,80.,-99999.);
            let c=visible_sections_from_published(eye,scene.published.iter().map(|(&cp,(conn,_))|(cp,conn)),&scene.active);
            assert_eq!(c.len(),scene.active.len()*SECTIONS_PER_CHUNK);
            assert_eq!(c,visible_sections_qa::<false>(eye,&scene.connectivity(),&scene.active));
        }
        let p=|v:&mut Vec<f64>|{v.sort_by(f64::total_cmp);(v[v.len()/2],v[v.len()*95/100])};
        let (a50,a95)=p(&mut elapsed[0]);let (b50,b95)=p(&mut elapsed[1]);let (c50,c95)=p(&mut elapsed[2]);
        println!("VISIBLE_DIRECT_CPU dim={dim:?} samples={} p50_legacy={a50:.5} p50_queue={b50:.5} p50_direct={c50:.5} p95_legacy={a95:.5} p95_queue={b95:.5} p95_direct={c95:.5}",elapsed[0].len());
    }
    let [a,b]=totals;
    assert_eq!(a.views,576);assert_eq!(b.views,576);
    assert_eq!((a.bytes,a.opaque,a.transparent),(b.bytes,b.opaque,b.transparent));
    assert!(a.bytes>0&&a.opaque>0&&a.transparent>0);
    println!("VISIBLE_DIRECT_EXACT_OK worlds=2 radius=6 views={} opaque={} transparent={} bytes={} outside=4 missing_upload=1 stale_upload=1 stable_sort=1 chunk_copy=1 gpu=0",a.views,a.opaque,a.transparent,a.bytes);
}

#[test]
fn visible_direct_requires_both_flags(){
    let on=|name|std::env::var_os(name).as_deref()==Some(std::ffi::OsStr::new("1"));
    let queue=on("TECHCRAFT_PERF_VISIBLE_QUEUE");
    let direct=on("TECHCRAFT_PERF_VISIBLE_DIRECT");
    assert_eq!(crate::occlusion::visible_direct_enabled(),queue&&direct);
    println!("VISIBLE_DIRECT_FLAGS_OK queue={} direct={} enabled={}",u8::from(queue),u8::from(direct),u8::from(queue&&direct));
}
