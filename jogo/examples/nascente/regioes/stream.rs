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
