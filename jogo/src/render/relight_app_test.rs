//! A/B de CPU no caminho real de publicação de chunks e relight orçado do App.
use super::*;
use crate::{block::{AIR,GLOWSTONE,STONE,WATER,GLASS},chunk::Chunk,
    generation::generate_chunk_for,streaming::STREAM_EST_FLOOR_MS};
use std::{hint::black_box,time::Instant};

const SEED:u64=23;
const CENTER:ChunkPos=ChunkPos{x:-1,z:-1};
const LAMP:IVec3=IVec3::new(-1,96,-1);
const NEAR:IVec3=IVec3::new(0,96,-1);

struct Mode(Option<u8>);
impl Mode{fn new(mode:u8)->Self{Self(crate::light::qa_replace_light_mode(Some(mode)))}}
impl Drop for Mode{fn drop(&mut self){crate::light::qa_replace_light_mode(self.0);}}

fn fixture(dim:Dimension,radius:i32,cave:bool)->App{
    let _guard=Mode::new(0);
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new_dimension(SEED,dim);
    app.config.load_budget=0;
    app.streamer=ChunkStreamer::new(StreamConfig{radius,unload_margin:1,load_budget:0});
    app.player.pos=Vec3::new(-8.5,97.,-8.5);
    app.screen=ShellScreen::Playing;
    app.relight_legacy_mesh=false;
    app.mesh_queue.clear();app.mesh_queued.clear();app.mesh_version.clear();app.mesh_ready.clear();app.mesh_next_seq=0;
    app.fluids=FluidSystem::new();
    if cave {
        let chunks:Vec<Chunk>=(-1..=1).flat_map(|dz|(-1..=1).map(move |dx|CENTER.offset(dx,dz)))
            .map(|p|generate_chunk_for(dim,SEED,p)).collect();
        app.world.insert_chunks_batch(chunks);
        // Cavidade fechada atravessando costura x/z negativa, fonte
        // luminosa em borda, piso de água no Overworld (o Nether não
        // ganha água artificial). Teto, paredes e chão bloqueiam lava
        // natural fora da área de controle.
        for y in 90..=102{for z in -8..=7{for x in -8..=7{
            let wall=y==90||y==102||x==-8||x==7||z==-8||z==7;
            let block=if wall{STONE}else if y==91&&dim==Dimension::Overworld&&x<0{WATER}else{AIR};
            app.world.set_block_quiet(IVec3::new(x,y,z),block);
        }}}
        app.world.set_block_quiet(LAMP,AIR);
        let mut all=app.world.chunk_positions();all.sort();
        app.world.relight_positions(&all);
        let loaded=app.streamer.prime(&mut app.world,CENTER,1);
        assert_eq!(loaded.len(),9);
    }
    app
}

fn exact(a:&App,b:&App)->usize{
    let(mut pa,mut pb)=(a.world.chunk_positions(),b.world.chunk_positions());pa.sort();pb.sort();assert_eq!(pa,pb);
    let mut bytes=0;
    for p in pa{
        let x=a.world.chunk(p).unwrap();let y=b.world.chunk(p).unwrap();
        assert_eq!(x.blocks(),y.blocks(),"blocks {p:?}");
        assert_eq!(x.sky_light(),y.sky_light(),"sky {p:?}");
        assert_eq!(x.block_light(),y.block_light(),"block {p:?}");
        bytes+=x.sky_light().len()+x.block_light().len();
    }
    assert_eq!(a.mesh_queue,b.mesh_queue);
    assert_eq!(a.mesh_queued,b.mesh_queued);
    assert_eq!(a.mesh_version,b.mesh_version);
    assert_eq!(a.mesh_next_seq,b.mesh_next_seq);
    bytes
}
fn edit(app:&mut App,i:usize,stale:bool){
    // Alterna a lâmpada; alterna trecho do teto só em controle extra
    // para exercitar céu e alteração de atenuação.
    let want=if i%2==0{GLOWSTONE}else{AIR};
    app.world.set_block_quiet(LAMP,want);
    let roof=IVec3::new(-2,102,0);
    app.world.set_block_quiet(roof,if i%4<2{STONE}else{GLASS});
    app.fluids.notify_external_voxel_light(&mut app.world,&[LAMP,roof]);
    if stale {
        // Revoga uma fase 1 parcial com edição externa antes de
        // aceitar a próxima unidade; a lâmpada quebrada não revive.
        let _=app.fluids.process_light_units_for_mesh(&mut app.world,Some(CENTER),1);
        app.world.set_block_quiet(IVec3::new(1,99,-1),STONE);
        app.fluids.notify_external_voxel_light(&mut app.world,&[IVec3::new(1,99,-1)]);
    }
}
fn unit(app:&mut App,mode:u8)->Vec<ChunkPos>{
    let _guard=Mode::new(mode);
    let relit=app.fluids.process_light_units_for_mesh(&mut app.world,Some(CENTER),1);
    app.publish_fluid_relight(&relit);
    relit
}
fn drain(app:&mut App,mode:u8)->(f64,Vec<f64>,Vec<ChunkPos>){
    let _guard=Mode::new(mode);
    let mut frames=Vec::new();let mut published=Vec::new();
    let start=Instant::now();
    while app.fluids.light_backlog()>0{
        let t=Instant::now();
        let relit=app.drain_fluid_relight();
        frames.push(t.elapsed().as_secs_f64()*1000.);
        published.extend(relit);
        assert!(frames.len()<100,"fila sem progresso");
    }
    (start.elapsed().as_secs_f64()*1000.,frames,published)
}
fn next_request(app:&mut App)->ChunkPos{
    let plan=app.streamer.plan(&mut app.world,CENTER,1);
    assert!(plan.loaded.is_empty()&&plan.unloaded.is_empty()&&plan.cancelled.is_empty());
    assert_eq!(plan.load_requests.len(),1);
    plan.load_requests[0]
}
fn insert(app:&mut App,mode:u8,chunk:Chunk)->f64{
    let pos=chunk.pos;
    assert!(app.streamer.complete_load(pos));
    let _guard=Mode::new(mode);
    let mut budget=FrameBudget::new([true,false,false],STREAM_EST_FLOOR_MS);
    assert!(budget.allow(StreamQueue::Insert));
    let t=Instant::now();
    app.publish_streamed_chunk(chunk,&mut budget);
    let dt=t.elapsed().as_secs_f64()*1000.;
    assert_eq!(budget.units(StreamQueue::Insert),1);
    black_box(budget.worst_ms());
    dt
}
fn p(v:&mut[f64],n:usize)->f64{
    v.sort_by(f64::total_cmp);v[(v.len()*n).div_ceil(100)-1]
}
fn result(name:&str,dim:Dimension,a:&mut[f64],b:&mut[f64]){
    let na=a.len();let nb=b.len();assert!(na>=120&&nb>=120);
    println!("LIGHT_APP_CPU dim={dim:?} scene={name} samples_a={na} samples_b={nb} p50_a={:.5} p50_b={:.5} p95_a={:.5} p95_b={:.5}",p(a,50),p(b,50),p(a,95),p(b,95));
}
#[test]
fn light_app_exact_units_and_stream_order(){
    let mut bytes=0;let mut units=0;let mut inserts=0;
    for dim in [Dimension::Overworld,Dimension::Infernal]{
        let(mut a,mut b)=(fixture(dim,6,true),fixture(dim,6,true));
        for i in 0..8{
            {let _m=Mode::new(0);edit(&mut a,i,i==3);}
            {let _m=Mode::new(3);edit(&mut b,i,i==3);}
            assert_eq!(a.fluids.light_backlog(),b.fluids.light_backlog());
            while a.fluids.light_backlog()>0{
                assert_eq!(unit(&mut a,0),unit(&mut b,3));
                assert_eq!(a.fluids.light_backlog(),b.fluids.light_backlog());
                bytes+=exact(&a,&b);units+=1;
                assert!(units<1000);
            }
            assert_eq!(a.world.get_light(NEAR).1,if i%2==0{14}else{0});
        }
        let(mut a,mut b)=(fixture(dim,6,false),fixture(dim,6,false));
        for _ in 0..16{
            let pos=next_request(&mut a);assert_eq!(pos,next_request(&mut b));
            let chunk={let _m=Mode::new(0);generate_chunk_for(dim,SEED,pos)};
            insert(&mut a,0,chunk.clone());insert(&mut b,3,chunk);
            bytes+=exact(&a,&b);inserts+=1;
        }
    }
    println!("LIGHT_APP_ORDER_OK dims=2 edits=16 inserts={inserts} units={units} bytes={bytes} glowstone=1 stale=1");
}
#[test]
#[ignore="release CPU paired App benchmark"]
fn light_app_bench_stream_budget(){
    for dim in [Dimension::Overworld,Dimension::Infernal]{
        {
            let(mut a,mut b)=(fixture(dim,6,true),fixture(dim,6,true));
            let(mut ta,mut tb,mut fa,mut fb)=(Vec::new(),Vec::new(),Vec::new(),Vec::new());
            let(mut count_a,mut count_b)=(0,0);
            for i in 0..124{
                edit(&mut a,i,false);edit(&mut b,i,false);
                let ((ma,mut frames_a,pa),(mb,mut frames_b,pb))=if i%2==0{(drain(&mut a,0),drain(&mut b,3))}
                    else{let b=drain(&mut b,3);(drain(&mut a,0),b)};
                assert_eq!(pa,pb,"ordem de publicação");exact(&a,&b);
                assert_eq!(a.world.get_light(NEAR).1,if i%2==0{14}else{0});
                if i>=4{
                    ta.push(ma);tb.push(mb);count_a+=frames_a.len();count_b+=frames_b.len();
                    fa.append(&mut frames_a);fb.append(&mut frames_b);
                }
            }
            result("budget_edit_total",dim,&mut ta,&mut tb);
            result("budget_frame",dim,&mut fa,&mut fb);
            println!("LIGHT_APP_BUDGET dim={dim:?} edits=120 frames_a={count_a} frames_b={count_b} exact=1");
        }
        {
            let(mut a,mut b)=(fixture(dim,6,false),fixture(dim,6,false));
            let(mut ta,mut tb)=(Vec::new(),Vec::new());
            for i in 0..124{
                let pos=next_request(&mut a);assert_eq!(pos,next_request(&mut b));
                // Geração idêntica fora da medição: o tempo abaixo é
                // o custo de inserção/relight/notificações do App.
                let c={let _m=Mode::new(0);generate_chunk_for(dim,SEED,pos)};
                let (x,y)=if i%2==0{(insert(&mut a,0,c.clone()),insert(&mut b,3,c))}
                    else{let y=insert(&mut b,3,c.clone());(insert(&mut a,0,c),y)};
                exact(&a,&b);
                if i>=4{ta.push(x);tb.push(y);}
            }
            result("stream_insert",dim,&mut ta,&mut tb);
            println!("LIGHT_APP_STREAM dim={dim:?} samples=120 exact=1 order=1");
        }
    }
}
