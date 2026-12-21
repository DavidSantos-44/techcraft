//! Comprova a chegada assíncrona com o mesmo aviso de borda usado pelo jogo.
//! Compara com terreno idêntico sem a nascente, não exige que o terreno
//! original já seja estático. Não roda no jogo ou no preparo da prévia.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ArrivalReport {
    baseline_changes: usize,
    candidate_changes: usize,
    candidate_footprint_changes: usize,
    first_divergence: Option<(usize, IVec3)>,
    settled: bool,
}

fn compare_arrivals(
    seed: u64,
    tile: Tile,
    original: &HashMap<ChunkPos, Arc<Chunk>>,
    prepared: &HashMap<ChunkPos, Arc<Chunk>>,
    footprint: &HashSet<IVec3>,
    reverse: bool,
) -> ArrivalReport {
    let mut inner: Vec<_> = original.keys().copied().filter(|&p| Tile::of(p) == tile).collect();
    inner.sort_unstable();
    let mut late: Vec<_> = original.keys().copied().filter(|&p| Tile::of(p) != tile).collect();
    late.sort_unstable();
    if reverse { late.reverse(); }
    let make = |chunks: &HashMap<ChunkPos, Arc<Chunk>>| {
        let mut w = World::new(seed);
        w.insert_chunks_batch(inner.iter().map(|p| reopened_chunk(&chunks[p])).collect());
        let mut f = FluidSystem::new();
        for &pos in &inner {
            if f.notify_reopened_chunk_interior(&w, pos) {
                f.notify_primed_chunk_border(&w, pos);
            }
        }
        (w,f)
    };
    let ((mut initial,mut initial_f), (mut trial,mut trial_f)) = (make(original), make(prepared));
    let mut report = ArrivalReport::default();
    for tick in 0..STEPS {
        if tick % 5 == 0 {
            if let Some(&pos) = late.get(tick / 5) {
                let a = initial.insert_generated_chunk(reopened_chunk(&original[&pos]));
                let b = trial.insert_generated_chunk(reopened_chunk(&prepared[&pos]));
                assert!(a && b);
                initial_f.notify_chunk_border(&initial, pos);
                trial_f.notify_chunk_border(&trial, pos);
            }
        }
        let mut expected = initial_f.tick(&mut initial, 0.05);
        let mut observed = trial_f.tick(&mut trial, 0.05);
        report.baseline_changes += expected.len();
        report.candidate_changes += observed.len();
        report.candidate_footprint_changes += observed.iter().filter(|p| footprint.contains(p)).count();
        expected.retain(|p| !footprint.contains(p));
        observed.retain(|p| !footprint.contains(p));
        let block_updates = |points: Vec<IVec3>, w: &World| {
            let mut v: Vec<_> = points.into_iter().map(|p| (p.x,p.y,p.z,w.get_block(p).0)).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let expected = block_updates(expected, &initial);
        let observed = block_updates(observed, &trial);
        if report.first_divergence.is_none() && expected != observed {
            let first = expected.iter().zip(&observed).find(|(a,b)| a != b).map(|(a,b)| a.min(b))
                .or_else(|| expected.get(observed.len()).or_else(|| observed.get(expected.len()))).unwrap();
            report.first_divergence = Some((tick, IVec3::new(first.0,first.1,first.2)));
        }
        if tick >= late.len() * 5 && initial_f.spring_probe_quiescent() && trial_f.spring_probe_quiescent() {
            report.settled = true;
            break;
        }
    }
    // Além do histórico por tick, cobre qualquer diferença final que
    // apareceria sem ser notificada na lista de voxels modificados.
    for &pos in original.keys() {
        let a = initial.chunk(pos).unwrap();
        let b = trial.chunk(pos).unwrap();
        let (ox,oz) = pos.origin();
        for (i,(&left,&right)) in a.blocks().iter().zip(b.blocks()).enumerate() {
            if left != right {
                let n = CHUNK_SIZE as usize;
                let p = IVec3::new(ox+(i%n) as i32, (i/(n*n)) as i32, oz+(i/n%n) as i32);
                if !footprint.contains(&p) && report.first_divergence.is_none() {
                    report.first_divergence = Some((STEPS, p));
                }
            }
        }
    }
    report
}

#[test]
fn chegada_assincrona_compara_mundo_com_nascente_ao_terreno_original() {
    let mut total = [0; 6];
    for (seed,x,z) in [(0,2,0),(5,2,0),(7,2,0),(23,0,1),(7,-2,-2),(23,-1,0)] {
        let tile = Tile {x,z};
        let base = tile_base(seed,tile);
        let Some(plan) = tile_plan(seed,tile,base.clone()).unwrap() else { continue; };
        let mut original: HashMap<_,_> = base.into_iter().map(|c|(c.pos,c)).collect();
        surrounding_chunks(seed,[tile,tile],&mut original);
        let prepared = stage_surrounded_regions(seed,&original,&[&plan]).unwrap();
        let footprint: HashSet<_> = plan.spring.proof.writes.iter()
            .map(|&(x,y,z,_,_)| IVec3::new(x,y,z)).collect();
        for inverse in [false,true] {
            let report = compare_arrivals(seed,tile,&original,&prepared,&footprint,inverse);
            println!("SPRING_NORMAL_STREAM_CASE seed={seed} tile=({x},{z}) inverse={inverse} {report:?}");
            total[0] += 1;
            total[1] += usize::from(report.settled);
            total[2] += usize::from(report.first_divergence.is_some());
            total[3] += report.baseline_changes;
            total[4] += report.candidate_changes;
            total[5] += report.candidate_footprint_changes;
        }
        if (seed,x,z)==(23,0,1) {
            // Controle negativo: um erro em superfície pode não emitir
            // evento de fluido, mas deve vetar a comparação final.
            let pos=tile.owner().offset(3,3);
            let (ox,oz)=pos.origin();
            let y=WORLD_HEIGHT-1;
            let mut corrupt=prepared.clone();
            let mut chunk=corrupt[&pos].as_ref().clone();
            assert_eq!(chunk.get(0,y,0),AIR);
            chunk.set(0,y,0,STONE);
            corrupt.insert(pos,Arc::new(chunk));
            let report=compare_arrivals(seed,tile,&original,&corrupt,&footprint,false);
            assert_eq!(report.first_divergence,Some((STEPS,IVec3::new(ox,y,oz))));
            println!("SPRING_NORMAL_STREAM_OUTSIDE_VETO_OK seed={seed}");
        }
    }
    assert!(total[0]>=8 && total[3]>0,"amostra não cobriu água do terreno ativo: {total:?}");
    assert_eq!((total[1],total[2],total[4],total[5]),(total[0],0,total[3],0),
        "o candidato alterou a cadência, o terreno ou a própria nascente: {total:?}");
    println!("SPRING_NORMAL_STREAM_AUDIT cases={} settled={} divergent={} baseline_changes={} candidate_changes={} footprint_changes={}",
        total[0],total[1],total[2],total[3],total[4],total[5]);
}


// Mesmo recorte de dot_aquifero_stream_gate, com chunks extras de
// uma nascente perto da queda entrando só depois dos 25 originais.
const FALL_SEED:u64=10972397103727567392;
const FALL_X:i32=379;
const FALL_Z:i32=-231;
const FALL_HORIZON:usize=1400;
type WaterStep = (usize, i32, i32, i32, u16);
type WaterfallReplay = (Vec<WaterStep>, Vec<(u16,u8)>, usize, usize);

fn waterfall_order(reverse:bool)->Vec<ChunkPos> {
    let center=ChunkPos::from_world(FALL_X,FALL_Z);
    let mut order:Vec<_>=(-2..=2).flat_map(|dz|(-2..=2).map(move |dx|center.offset(dx,dz))).collect();
    order.sort_by_key(|&p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    if reverse {order[9..].reverse();}
    order
}

fn waterfall_replay(cache:&HashMap<ChunkPos,Arc<Chunk>>, footprint:&[(IVec3,BlockId)], period:usize, reverse:bool, bucket:Option<IVec3>)->WaterfallReplay {
    assert!(period>0);
    let mut order=waterfall_order(reverse);
    let mut east:Vec<_>=cache.keys().copied().filter(|p|!order.contains(p)).collect();
    east.sort_unstable();
    if reverse {east.reverse();}
    order.extend(east);
    let mut w=World::new(FALL_SEED);
    w.insert_chunks_batch(order[..9].iter().map(|p|reopened_chunk(&cache[p])).collect());
    let mut f=FluidSystem::new();
    let mut trace=Vec::new();
    let mut ordinary=0;
    let tracked=|p:IVec3|p.y>=146 && p.x.abs_diff(FALL_X)<=8 && p.z.abs_diff(FALL_Z)<=8;
    for tick in 0..FALL_HORIZON {
        if tick%period==0 {
            if let Some(&pos)=order.get(9+tick/period) {
                assert!(w.insert_generated_chunk(reopened_chunk(&cache[&pos])));
                f.notify_chunk_border(&w,pos);
                if f.notify_reopened_chunk_interior(&w,pos) {
                    f.notify_primed_chunk_border(&w,pos);
                }
            }
        }
        if let Some(at)=bucket {
            match tick {
                10 => {assert_eq!(w.get_block(at),AIR); w.set_block_quiet(at,WATER); f.notify(at);}
                180 => {assert_eq!(w.get_block(at),WATER); w.set_block_quiet(at,AIR); f.notify(at);}
                _ => (),
            }
        }
        let mut points=f.tick(&mut w,0.05);
        ordinary+=points.len();
        points.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        points.dedup();
        trace.extend(points.into_iter().filter(|&p|tracked(p))
            .map(|p|(tick,p.x,p.y,p.z,w.get_block(p).0)));
    }
    let mut surface=Vec::new();
    for x in FALL_X-8..=FALL_X+8 {for z in FALL_Z-8..=FALL_Z+8 {for y in 146..=220 {
        let ch=w.chunk(ChunkPos::from_world(x,z)).unwrap();
        surface.push((w.get_block(IVec3::new(x,y,z)).0,
            ch.river_surface_current(x.rem_euclid(CHUNK_SIZE),y,z.rem_euclid(CHUNK_SIZE))));
    }}}
    let intact=footprint.iter().filter(|&&(p,id)|w.get_block(p)==id).count();
    (trace,surface,ordinary,intact)
}

#[test]
fn nascente_vizinha_mantem_a_cachoeira_com_os_mesmos_blocos_e_ticks() {
    // As duas regiões que cruzam a queda não passaram no filtro
    // conservador. Use a primeira vizinha a leste que passou.
    for z in [-4,-3] {
        let tile=Tile {x:4,z};
        assert!(tile_plan(FALL_SEED,tile,tile_base(FALL_SEED,tile)).unwrap().is_none());
    }
    let tile=Tile {x:5,z:-3};
    let base=tile_base(FALL_SEED,tile);
    let plan=tile_plan(FALL_SEED,tile,base.clone()).unwrap().expect("nascente vizinha estável");
    let mut original:HashMap<_,_>=base.into_iter().map(|c|(c.pos,c)).collect();
    surrounding_chunks(FALL_SEED,[tile,tile],&mut original);
    let mut focused=HashMap::new();
    for pos in waterfall_order(false) {
        let chunk=original.entry(pos).or_insert_with(||Arc::new(generate_chunk(FALL_SEED,pos)));
        focused.insert(pos,Arc::clone(chunk));
    }
    let prepared=stage_surrounded_regions(FALL_SEED,&original,&[&plan]).unwrap();
    let footprint:Vec<_>=plan.spring.proof.writes.iter()
        .map(|&(x,y,z,_,new)|(IVec3::new(x,y,z),new)).collect();
    assert!(footprint.len()>1 && footprint.iter().all(|(p,_)|p.y<146));
    // A cascata esculpida já está estável neste commit. Não confundir
    // zero eventos naturais com prova de que escoamento ativo funciona.
    let (trail_x,trail_z)=(FALL_X,FALL_Z);
    let reference=loaded(FALL_SEED,&focused.values().cloned().collect::<Vec<_>>(),0);
    let bucket=(146..=215).rev().find_map(|y| {
        (trail_x-6..=trail_x+6).flat_map(move |x|(trail_z-6..=trail_z+6).map(move |z| IVec3::new(x,y,z)))
            .find(|&p| reference.get_block(p)==AIR && spring_support(reference.get_block(p+DOWN))
                && SIDES.iter().any(|&d| reference.get_block(p+d)==AIR
                    && reference.get_block(p+d+DOWN)==AIR
                    && reference.get_block(p+d+DOWN+DOWN)==AIR))
    }).expect("abertura para queda de teste ao lado da cascata");
    let mut totals=[0;3];
    for (period,rev) in [(1,false),(2,true),(5,false),(10,true)] {
        for stimulus in [None,Some(bucket)] {
            let (focused_trace,focused_surface,_,_)=waterfall_replay(&focused,&[],period,rev,stimulus);
            let (before,before_surface,base_changes,_)=waterfall_replay(&original,&[],period,rev,stimulus);
            let (after,after_surface,trial_changes,intact)=waterfall_replay(&prepared,&footprint,period,rev,stimulus);
            println!("SPRING_WATERFALL_CASE period={period} inverse={rev} bucket={} focused_events={} before_events={} after_events={} base_changes={base_changes} trial_changes={trial_changes} intact={intact}",
                stimulus.is_some(),focused_trace.len(),before.len(),after.len());
            assert!(before==after,"eventos com ticks absolutos: cadence={period} inverse={rev}");
            assert!(before_surface==after_surface,"blocos de superfície e vetores da correnteza");
            assert!(focused_trace==before,"ampliar recorte não pode mexer nos eventos observados");
            assert!(focused_surface==before_surface,"ampliar recorte não pode mexer na superfície");
            assert_eq!(intact,footprint.len(),"a nascente candidata precisa permanecer no resultado");
            if stimulus.is_some() {
                assert!(before.iter().any(|&(t,_,y,_,_)|t<180 && y<bucket.y)
                    && before.iter().any(|&(t,_,_,_,_)|t>=180),
                    "controle do balde deve descer e reagir à retirada");
                totals[0]+=before.len();
                totals[1]+=1;
            }
            totals[2]+=usize::from(intact==footprint.len());
        }
    }
    assert!(totals[0]>0 && totals[1]==4 && totals[2]==8);
    println!("SPRING_WATERFALL_REFERENCE_OK schedules=8 active={} surface_events={} footprint={} rejected_core_tiles=2",totals[1],totals[0],footprint.len());
}
