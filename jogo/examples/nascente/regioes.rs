//! QA de território: regiões fixas 5x5, faixa externa sempre intacta.
//! Não é chamado pela geração normal e não define a raridade vanilla.
use super::*;

const SIDE: i32 = 5;
const TRY_BUDGET: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Tile { x: i32, z: i32 }

impl Tile {
    fn owner(self) -> ChunkPos {
        ChunkPos::new(self.x * SIDE + 2, self.z * SIDE + 2)
    }

    fn of(pos: ChunkPos) -> Self {
        Self { x: pos.x.div_euclid(SIDE), z: pos.z.div_euclid(SIDE) }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum RegionError { Duplicate(Tile), InvalidTiles, Apply(ApplyError) }

struct RegionPlan { tile: Tile, spring: SpringPlan }

fn solve(seed: u64, owner: ChunkPos, base: &[Arc<Chunk>], sites: &[Mouth], order: usize, checked: usize)
    -> Result<(SpringProof, World), SiteVeto>
{
    let read = |p| halo_block(base, owner, p);
    let w = World::spring_probe_from_chunks(seed, copy_in_order(base, order));
    let (result, obs, ticks) = settle_sites_in_world(w, base, read, sites, order, true);
    finish_proof(seed, owner, base, sites, checked, result, obs, ticks)
}

/// Varre o miolo com a mesma leitura do halo para todos os chunks.
fn regional_mouths(seed:u64, owner:ChunkPos, base:&[Arc<Chunk>]) -> (Vec<Mouth>,usize) {
    let read=|p| halo_block(base, owner, p);
    let mut candidates=Vec::new();
    let mut heights=0;
    for z in -1..=1 {
        for x in -1..=1 {
            let (mouths,calls)=mouths_geometry_first(read,seed,owner.offset(x,z));
            candidates.extend(mouths);
            heights+=calls;
        }
    }
    candidates.sort_unstable_by_key(|m|(-m.clear_drop,m.origin.y,m.origin.x,m.origin.z));
    (candidates,heights)
}

fn tile_plan(seed: u64, tile: Tile, mut base: Vec<Arc<Chunk>>) -> Result<Option<RegionPlan>, ProofError> {
    let owner = tile.owner();
    sort_validated_halo(owner, &mut base)?;
    // Mantém só o miolo de 3×3; o próprio solver veta se qualquer
    // célula tocar o anel externo. Não tapamos saídas para caber.
    let (candidates,_) = regional_mouths(seed,owner,&base);
    // Tentativas iniciais devem cobrir trechos diferentes da caverna.
    // Do contrário oito bocas vizinhas repetem a mesma queda recusada.
    let mut visited=HashSet::new();
    let (front,rest):(Vec<_>,Vec<_>)=candidates.into_iter().partition(|m|
        visited.insert((m.origin.x.div_euclid(6),m.origin.z.div_euclid(6))));

    let mut selected: Option<RegionPlan> = None;
    for (rank, candidate) in front.into_iter().chain(rest).take(TRY_BUDGET).enumerate() {
        if selected.as_ref().is_some_and(|p| p.spring.proof.sites.iter().any(|m|
            m.origin.x.abs_diff(candidate.origin.x) + m.origin.y.abs_diff(candidate.origin.y)
                + m.origin.z.abs_diff(candidate.origin.z) < 4))
        {
            continue;
        }
        let mut together=selected.as_ref().map_or_else(Vec::new, |p| p.spring.proof.sites.clone());
        together.push(candidate);
        let Ok((normal, w))=solve(seed,owner,&base,&together,0,rank+1) else { continue; };
        // Prova de determinismo após ordens diferentes de notificação,
        // sempre com TODAS as fontes da região no mesmo solver.
        if ![1,2].into_iter().all(|order|
            solve(seed,owner,&base,&together,order,rank+1).is_ok_and(|(other,_)| other==normal)) {
            continue;
        }
        // Não sacrificar a primeira queda para encaixar a segunda.
        if together.iter().any(|site| !(1..=site.clear_drop).any(|d|
            water_flow_direction(&w, IVec3::new(site.outlet.x,site.outlet.y-d,site.outlet.z)).y < -1e-6))
        {
            continue;
        }
        // Detecta também o fluxo que parece estável antes da primeira
        // recolocação de chunks editados. Em caso de veto preserva a
        // última escolha estável e tenta outra boca no mesmo orçamento.
        let proposed=RegionPlan {tile,spring:pack_plan(seed,base.clone(),normal,&w)};
        let cache:HashMap<_,_>=base.iter().map(|c|(c.pos,Arc::clone(c))).collect();
        if stage_regions(seed,&cache,&[&proposed]).is_err() { continue; }
        selected=Some(proposed);
        if together.len()==2 { break; }
    }
    Ok(selected)
}

fn apply_regions(seed: u64, cache: &mut HashMap<ChunkPos, Arc<Chunk>>, plans: &[&RegionPlan])
    -> Result<usize, RegionError>
{
    let mut seen=HashSet::new();
    for plan in plans {
        if !seen.insert(plan.tile) { return Err(RegionError::Duplicate(plan.tile)); }
        if plan.spring.base.iter().any(|c| Tile::of(c.pos)!=plan.tile)
            || plan.spring.ready.iter().any(|(pos,_)| plan.tile.owner().chebyshev(*pos)>=2)
        {
            return Err(RegionError::InvalidTiles);
        }
        // Primeiro valida TODOS os halos. Nem um bloco é trocado quando
        // outra região tem estado velho, chunk editado ou não residente.
        plan.spring.validate(seed,cache).map_err(RegionError::Apply)?;
    }
    let count=plans.iter().map(|plan|plan.spring.install_validated(cache)).sum();
    Ok(count)
}

/// Os chunks que seriam gravados têm as mesmas máscaras de retomada
/// que o leitor DVXL criaria. Usar clone aqui deixava o interior de um
/// chunk recém-editado sem aviso na prova de seleção.
fn reopened_chunk(c: &Chunk) -> Chunk {
    if !c.edited { return c.clone(); }
    Chunk::from_blocks(c.pos, c.blocks().to_vec()).expect("volume de chunk válido")
}

#[derive(Debug)]
struct SeamRun { changes: usize, ticks: usize, settled: bool }

fn probe_seams(seed:u64, cache:&HashMap<ChunkPos,Arc<Chunk>>, inverse:bool)->(World,SeamRun) {
    let mut assembled:Vec<_>=cache.values().collect();
    assembled.sort_unstable_by_key(|c|(c.pos.z,c.pos.x));
    if inverse { assembled.reverse(); }
    let w=World::spring_probe_from_chunks(seed, assembled.iter().map(|c|reopened_chunk(c)).collect());
    wait_for_seams(w, assembled.iter().map(|c|c.pos), STEPS, true)
}

fn wait_for_seams(mut w:World, order:impl IntoIterator<Item=ChunkPos>, limit:usize, early:bool)
    -> (World,SeamRun)
{
    let mut fluid=FluidSystem::new();
    for pos in order {
        fluid.notify_primed_chunk_border(&w,pos);
        fluid.notify_reopened_chunk_interior(&w,pos);
    }
    let mut changes=0;
    let mut ticks=0;
    while ticks<limit && (!early || !fluid.spring_probe_quiescent()) {
        changes+=fluid.tick(&mut w,0.05).len();
        ticks+=1;
    }
    (w,SeamRun {changes,ticks,settled:fluid.spring_probe_quiescent()})
}

#[derive(Debug, PartialEq, Eq)]
enum SeamError {
    Plan(RegionError),
    MissingOuter(ChunkPos),
    BudgetExhausted(usize),
    BorderDrift { base:usize, trial:usize },
}

fn stage_regions(seed:u64, base:&HashMap<ChunkPos,Arc<Chunk>>, plans:&[&RegionPlan])
    -> Result<HashMap<ChunkPos,Arc<Chunk>>,SeamError>
{
    // Operação exclusivamente de preparação, em cache descartável. O
    // terreno de entrada não é uma fila do jogo e nunca é reescrito.
    let mut candidate=base.clone();
    apply_regions(seed,&mut candidate,plans).map_err(SeamError::Plan)?;
    for reverse in [false,true] {
        let (world,trial)=probe_seams(seed,&candidate,reverse);
        if !trial.settled { return Err(SeamError::BudgetExhausted(trial.ticks)); }
        if trial.changes!=0 || candidate.iter().any(|(p,c)|world.chunk(*p).unwrap().blocks()!=c.blocks()) {
            let (_,base)=probe_seams(seed,base,reverse);
            return Err(SeamError::BorderDrift {base:base.changes,trial:trial.changes});
        }
    }
    Ok(candidate)
}

/// Uma região 5×5 fechada não prova a reação quando o terreno
/// seguinte chega. Exigimos o anel real (7×7) inclusive diagonais
/// e conservamos o veto absoluto antes de preparar qualquer mundo.
fn stage_surrounded_regions(
    seed: u64,
    base: &HashMap<ChunkPos, Arc<Chunk>>,
    plans: &[&RegionPlan],
) -> Result<HashMap<ChunkPos, Arc<Chunk>>, SeamError> {
    for plan in plans {
        let owner = plan.tile.owner();
        for z in -3..=3 {
            for x in -3..=3 {
                let pos = owner.offset(x, z);
                if !base.get(&pos).is_some_and(|c| c.pos == pos) {
                    return Err(SeamError::MissingOuter(pos));
                }
            }
        }
    }
    stage_regions(seed, base, plans)
}

/// Prova complementar com o formato real de save. Diferentemente
/// do cache, o decodificador marca interiores de chunks persistidos.
#[cfg(test)]
fn verify_serialized(seed:u64, cache:&HashMap<ChunkPos,Arc<Chunk>>) -> usize {
    use jogo_voxel::save::{world_from_bytes,world_to_bytes};
    let mut ordered:Vec<_>=cache.values().cloned().collect();
    ordered.sort_unstable_by_key(|c|(c.pos.z,c.pos.x));
    let scratch=World::spring_probe_from_chunks(seed,copy_in_order(&ordered,0));
    let bytes=world_to_bytes(&scratch);
    for reversed in [false,true] {
        let mut reopened=world_from_bytes(&bytes).expect("salvamento sintético válido");
        assert_eq!(reopened.chunk_count(),cache.values().filter(|c|c.edited).count());
        if reversed { ordered.reverse(); }
        let regenerate=ordered.iter().filter(|c|!reopened.contains_chunk(c.pos))
            .map(|c|c.as_ref().clone()).collect();
        reopened.insert_chunks_batch(regenerate);
        let (reopened, movements)=wait_for_seams(reopened,ordered.iter().map(|c|c.pos), STEPS, true);
        assert!(movements.settled && movements.changes==0,
            "mudança ou trabalho pendente ao reabrir: seed={seed} ordem_inversa={reversed} {movements:?}");
        assert!(cache.iter().all(|(p,c)|reopened.chunk(*p).unwrap().blocks()==c.blocks()));
    }
    bytes.len()
}

fn tile_base(seed:u64,tile:Tile)->Vec<Arc<Chunk>> {
    chunks_at(seed,tile.owner()).into_iter().map(Arc::new).collect()
}

pub(super) fn make_scene(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    make_scene_at(root, 7, Tile { x: 2, z: 0 }, false)
}

/// Preparador opt-in, apenas no exemplo de QA. Limita coordenadas e
/// terreno residente antes de calcular a seed; nunca altera um mundo.
pub(super) fn make_surrounded_scene(
    root: &Path,
    seed: u64,
    x: i32,
    z: i32,
) -> Result<(), Box<dyn std::error::Error>> {
    if !(-128..=128).contains(&x) || !(-128..=128).contains(&z) {
        return Err("região QA fora de -128..=128".into());
    }
    make_scene_at(root, seed, Tile { x, z }, true)
}

fn surrounding_chunks(
    seed: u64,
    tiles: [Tile; 2],
    original: &mut HashMap<ChunkPos, Arc<Chunk>>,
) {
    for tile in tiles {
        let owner = tile.owner();
        for dz in -3..=3 {
            for dx in -3..=3 {
                let pos = owner.offset(dx, dz);
                original.entry(pos).or_insert_with(|| Arc::new(generate_chunk(seed, pos)));
            }
        }
    }
}

fn make_scene_at(
    root: &Path,
    seed: u64,
    tile: Tile,
    with_outer: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if root.exists() { return Err("a bancada precisa de uma pasta nova".into()); }
    let tiles = [tile, Tile { x: tile.x + 1, z: tile.z }];
    let bases = tiles.map(|t| tile_base(seed, t));
    let plan = tile_plan(seed, tile, bases[0].clone()).map_err(|e| format!("{e:?}"))?
        .ok_or("nenhuma nascente contida na região")?;
    let mut original: HashMap<_, _> = bases.into_iter().flatten().map(|c| (c.pos, c)).collect();
    let ready = if with_outer {
        surrounding_chunks(seed, tiles, &mut original);
        stage_surrounded_regions(seed, &original, &[&plan])
    } else {
        stage_regions(seed, &original, &[&plan])
    }.map_err(|e| format!("{e:?}"))?;
    let mut chunks: Vec<_> = ready.values().cloned().collect();
    chunks.sort_unstable_by_key(|c| (c.pos.z, c.pos.x));
    let world = loaded(seed, &chunks, 0);
    let wet: Vec<_> = plan.spring.proof.writes.iter().filter_map(|&(x, y, z, old, new)|
        (old == AIR && is_water(new)).then_some((x, y, z, new.0))).collect();
    let Some((site, view)) = plan.spring.proof.sites.iter().copied()
        .filter_map(|site| find_spring_view(&world, site, &wet, with_outer).map(|view| (site, view)))
        .max_by_key(|(_, view)| view.clear) else { return Err("a região não tem observação seca".into()); };
    let lamp_pos = ChunkPos::from_world(view.floor.x, view.floor.z);
    if with_outer && tile.owner().chebyshev(lamp_pos) >= 2 {
        return Err("a luz de QA ficaria fora do miolo da região".into());
    }

    let base: Vec<_> = chunks.iter().map(|c| original[&c.pos].as_ref().clone()).collect();
    persist_named_scene(root, "QA Nascente de Regiao", world, base.clone(), site, view, wet.len())?;
    let saved = load_game(&root.join("mundos/qa-nascente-de-regiao/mundo.dvxl"))?;
    let mut reopen = saved.world;
    let edited_path_is_local = reopen.chunk_positions().into_iter()
        .all(|p| !with_outer || tile.owner().chebyshev(p) < 2);
    reopen.insert_chunks_batch(base.into_iter().filter(|c| !reopen.contains_chunk(c.pos)).collect());
    let mut order = reopen.chunk_positions();
    order.sort_unstable_by_key(|p| (p.z, p.x));
    order.reverse();
    let (reopen, moves) = wait_for_seams(reopen, order, STEPS, true);
    // Esperado = cada bloco da proposta mais a única lâmpada seca.
    // Contar voxels de água não detectava troca de posição compensada.
    let mut expected_lamp_chunk = ready[&lamp_pos].as_ref().clone();
    expected_lamp_chunk.set(
        view.floor.x.rem_euclid(CHUNK_SIZE), view.floor.y, view.floor.z.rem_euclid(CHUNK_SIZE), GLOWSTONE,
    );
    if !edited_path_is_local || !moves.settled || moves.changes != 0 || reopen.chunk_count() != chunks.len() ||
        chunks.iter().any(|c| {
            let expected = if c.pos == lamp_pos { &expected_lamp_chunk } else { c.as_ref() };
            reopen.chunk(c.pos).is_none_or(|actual| actual.blocks() != expected.blocks())
        })
    {
        return Err("a região desserializada não preservou todos os blocos".into());
    }
    println!("SPRING_REGION_WORLD_OK seed={seed} sources={} writes={} visible={} chunks={}",
        plan.spring.proof.sites.len(), plan.spring.proof.writes.len(), view.clear, chunks.len());
    if with_outer {
        let halo = chunks.iter().filter(|c| tile.owner().chebyshev(c.pos) >= 2).count();
        println!("SPRING_REGION_CLI_OK seed={seed} tile_x={} tile_z={} source_x={} source_y={} source_z={} untouched_halo={halo}",
            tile.x, tile.z, site.origin.x, site.origin.y, site.origin.z);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn nascente_regional_escoa_ao_recolher_e_reabrir_sem_espalhar() {
        use jogo_voxel::{
            fluid::fill_bucket,
            item::ITEM_WATER_BUCKET,
            save::{world_from_bytes, world_to_bytes},
        };
        let seed = 7;
        let tile = Tile { x: 2, z: 0 };
        let owner = tile.owner();
        let inner = tile_base(seed, tile);
        let plan = tile_plan(seed, tile, inner.clone()).unwrap().expect("região conhecida de QA");
        let mut original: HashMap<_, _> = inner.iter().map(|c| (c.pos, Arc::clone(c))).collect();
        for dz in -3..=3 {
            for dx in -3..=3 {
                let pos = owner.offset(dx, dz);
                original.entry(pos).or_insert_with(|| Arc::new(generate_chunk(seed, pos)));
            }
        }
        let prepared = stage_surrounded_regions(seed, &original, &[&plan]).unwrap();
        let footprint: HashSet<_> = plan.spring.proof.writes.iter()
            .map(|&(x, y, z, _, _)| IVec3::new(x, y, z)).collect();
        let sources: Vec<_> = plan.spring.proof.sites.iter().map(|s| s.origin).collect();
        let mut ordered: Vec<_> = prepared.values().cloned().collect();
        ordered.sort_unstable_by_key(|c| (c.pos.z, c.pos.x));
        assert_eq!(ordered.len(), 49);
        assert!(!sources.is_empty());

        for cut in [5, 10, 17, 22] {
            let mut initial = loaded(seed, &ordered, 0);
            let mut fluid = FluidSystem::new();
            for &mouth in &sources {
                assert_eq!(fill_bucket(&mut initial, mouth), Some(ITEM_WATER_BUCKET));
                assert_eq!(fill_bucket(&mut initial, mouth), None, "a mesma boca não enche outro balde");
                fluid.notify(mouth);
            }
            let mut first_changes = 0;
            for _ in 0..cut {
                let changes = fluid.tick(&mut initial, 0.05);
                assert!(changes.iter().all(|p| footprint.contains(p)));
                first_changes += changes.len();
            }
            assert!(!fluid.spring_probe_quiescent(),
                "a amostra deve ser gravada ainda drenando");

            let bytes = world_to_bytes(&initial);
            let mut reopened = world_from_bytes(&bytes).unwrap();
            for c in ordered.iter().rev() {
                if !reopened.contains_chunk(c.pos) {
                    assert!(reopened.insert_generated_chunk(generate_chunk(seed, c.pos)));
                }
            }
            assert!(ordered.iter().all(|c| initial.chunk(c.pos).unwrap().blocks() ==
                reopened.chunk(c.pos).unwrap().blocks()), "o save precisa começar do mesmo instante");
            let snapshot = fluid.spring_probe_capture_schedule(&initial)
                .expect("prova sem fila de streaming nem drops");
            assert!(snapshot.restore(&World::new(seed + 1)).is_none());
            assert!(snapshot.restore(&World::new(seed)).is_none());
            use jogo_voxel::fluid::SpringProbeSchedule;
            let pending_bytes = snapshot.encode();
            // Um pacote de teste separado guarda juntos o save original
            // e a fila. O leitor do jogo não conhece este cabeçalho.
            let scratch = std::env::temp_dir().join(format!(
                "techcraft-fila-qa-{}-{cut}-{}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            ));
            std::fs::create_dir(&scratch).unwrap();
            let path = scratch.join("nascente.tcqa");
            let mut envelope = b"FQA1".to_vec();
            envelope.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            envelope.extend_from_slice(&bytes);
            envelope.extend_from_slice(&pending_bytes);
            std::fs::write(&path, envelope).unwrap();
            let read = std::fs::read(&path);
            std::fs::remove_dir_all(&scratch).unwrap();
            let read = read.unwrap();
            assert_eq!(&read[..4], b"FQA1");
            let world_len = u32::from_le_bytes(read[4..8].try_into().unwrap()) as usize;
            let (world_disk, queue_disk) = read[8..].split_at_checked(world_len).unwrap();
            assert_eq!(world_disk, bytes.as_slice(), "legado não recebe a fila");
            assert!(world_from_bytes(&read).is_err(), "envelope não é um save do jogo");
            let from_disk = SpringProbeSchedule::decode(queue_disk).unwrap();
            assert_eq!(from_disk.encode(), pending_bytes, "codec deve preservar a ordem");
            for size in 0..queue_disk.len() {
                assert!(SpringProbeSchedule::decode(&queue_disk[..size]).is_none());
            }
            let mut broken = queue_disk.to_vec();
            broken.push(0);
            assert!(SpringProbeSchedule::decode(&broken).is_none());
            broken.pop();
            broken[3] = b'9';
            assert!(SpringProbeSchedule::decode(&broken).is_none());
            broken[3] = b'1';
            let mut broken_count = broken.clone();
            broken_count[25..29].copy_from_slice(&u32::MAX.to_le_bytes());
            assert!(SpringProbeSchedule::decode(&broken_count).is_none());
            broken[21..25].copy_from_slice(&f32::NAN.to_le_bytes());
            assert!(SpringProbeSchedule::decode(&broken).is_none());
            let mut same_schedule = world_from_bytes(world_disk).unwrap();
            for c in ordered.iter().rev() {
                if !same_schedule.contains_chunk(c.pos) {
                    assert!(same_schedule.insert_generated_chunk(generate_chunk(seed, c.pos)));
                }
            }
            assert!(ordered.iter().all(|c| reopened.chunk(c.pos).unwrap().blocks() ==
                same_schedule.chunk(c.pos).unwrap().blocks()));
            // Sem revarrer o interior nesta comparação causal: as
            // células pendentes e o relógio vêm do mesmo instante.
            let mut restored_schedule = from_disk.restore(&same_schedule).unwrap();
            let mut resumed = FluidSystem::new();
            for c in ordered.iter().rev() {
                resumed.notify_primed_chunk_border(&reopened, c.pos);
                resumed.notify_reopened_chunk_interior(&reopened, c.pos);
            }
            let mut movements = [0; 3];
            let mut ticks = [0; 3];
            let mut last_write = [0; 3];
            let mut peak_pending = [fluid.pending(), resumed.pending(), restored_schedule.pending()];
            let mut events: [HashMap<IVec3, Vec<(usize, BlockId)>>; 3] =
                std::array::from_fn(|_| HashMap::new());
            let mut trace: [Vec<(usize, IVec3, BlockId)>; 3] = std::array::from_fn(|_| Vec::new());
            let mut queue_len: [Vec<usize>; 3] = std::array::from_fn(|_| Vec::new());
            for (run, (world, fs)) in [
                (&mut initial, &mut fluid), (&mut reopened, &mut resumed),
                (&mut same_schedule, &mut restored_schedule),
            ].into_iter().enumerate()
            {
                while ticks[run] < STEPS && !fs.spring_probe_quiescent() {
                    let changes = fs.tick(world, 0.05);
                    assert!(changes.iter().all(|p| footprint.contains(p)),
                        "drenagem alterou água antiga ou saiu da área comprovada");
                    ticks[run] += 1;
                    movements[run] += changes.len();
                    peak_pending[run] = peak_pending[run].max(fs.pending());
                    queue_len[run].push(fs.pending());
                    if !changes.is_empty() { last_write[run] = ticks[run]; }
                    for p in changes {
                        let id = world.get_block(p);
                        events[run].entry(p).or_default().push((ticks[run], id));
                        trace[run].push((ticks[run], p, id));
                    }
                }
                assert!(fs.spring_probe_quiescent());
            }
            assert!(movements.into_iter().all(|n| n > 0), "reabertura não pode mascarar fila parada");

            assert_eq!(ticks[0], ticks[2], "tempo de fila não foi preservado em {cut}");
            assert_eq!(queue_len[0], queue_len[2], "tamanho da fila divergiu em {cut}");
            assert_eq!(trace[0], trace[2], "ordem ou cadência visível divergiu em {cut}");
            for c in &ordered {
                let a = initial.chunk(c.pos).unwrap();
                assert!(a.blocks() == same_schedule.chunk(c.pos).unwrap().blocks());
                let b = reopened.chunk(c.pos).unwrap();
                assert!(a.blocks() == b.blocks(), "reabertura mudou o destino da drenagem em {:?}", c.pos);
                let (ox, oz) = c.pos.origin();
                for (i, (&before, &after)) in original[&c.pos].blocks().iter().zip(b.blocks()).enumerate() {
                    let p = IVec3::new(ox + (i as i32 % 16), i as i32 / 256, oz + (i as i32 / 16) % 16);
                    let expected = if sources.contains(&p) { AIR } else { before };
                    assert_eq!(after, expected, "sobrou água nova ou mudou terreno original em {p:?}");
                }
            }
            println!("SPRING_REGION_SCHEDULE_CAUSE_OK cut={cut} events={} ticks={} identical=1 bad_context_rejected=2",
                trace[0].len(), ticks[0]);
            println!("SPRING_REGION_DISK_QUEUE_OK cut={cut} payload={} bad_inputs={} legacy_unchanged=1 trace_exact=1",
                pending_bytes.len(), pending_bytes.len() + 4);
            let keys: HashSet<_> = events[..2].iter().flat_map(|trace| trace.keys()).copied().collect();
            let mut same_states = 0;
            let mut same_times = 0;
            let mut min_shift = i32::MAX;
            let mut max_shift = i32::MIN;
            for pos in &keys {
                let (Some(a), Some(b)) = (events[0].get(pos), events[1].get(pos)) else { continue; };
                if !a.iter().map(|e| e.1).eq(b.iter().map(|e| e.1)) { continue; }
                same_states += 1;
                if a == b { same_times += 1; }
                for (without, reloaded) in a.iter().zip(b) {
                    let shift = reloaded.0 as i32 - without.0 as i32;
                    min_shift = min_shift.min(shift);
                    max_shift = max_shift.max(shift);
                }
            }
            let empty_shift = same_states == 0;
            println!("SPRING_REGION_DRAIN_TRACE cut={cut} cells={} same_states={same_states} same_times={same_times} shift_defined={} shift_min={} shift_max={} last_writes={},{} quiet={},{} peak={},{}",
                keys.len(), u8::from(!empty_shift), if empty_shift {0} else {min_shift},
                if empty_shift {0} else {max_shift}, last_write[0], last_write[1],
                ticks[0], ticks[1], peak_pending[0], peak_pending[1]);
            if cut == 10 {
                println!("SPRING_REGION_BUCKET_REOPEN_OK seed={seed} sources={} footprint={} chunks=49 before_moves={first_changes} after_moves={},{} drain_ticks={},{} original_preserved=1",
                sources.len(), footprint.len(), movements[0], movements[1], ticks[0], ticks[1]);
            }
        }
    }

    #[test]
    fn triagem_regional_preserva_bocas_e_ordem_inclusive_no_limite() {
        use std::time::Instant;
        let regions=[(0,2,0),(7,2,0),(23,0,1),(7,-2,-2),(8675309,-4,3),(1,0,0)];
        let mut before=Vec::new();
        let mut after=Vec::new();
        let mut mouths=0;
        let mut empty_regions=0;
        let mut heights=0;
        let mut crossing=0;
        for (i,(seed,x,z)) in regions.into_iter().enumerate() {
            let tile=Tile {x,z};
            let owner=tile.owner();
            let mut base=tile_base(seed,tile);
            if i%2==1 {base.reverse();}
            sort_validated_halo(owner,&mut base).unwrap();
            let read=|p|halo_block(&base,owner,p);
            for repeat in 0..5 {
                let mut old=|| {
                    let now=Instant::now();
                    let mut mouths=Vec::new();
                    for dz in -1..=1 {for dx in -1..=1 {
                        mouths.extend(volumes_from(read,seed,owner.offset(dx,dz),0));
                    }}
                    mouths.sort_unstable_by_key(|m|(-m.clear_drop,m.origin.y,m.origin.x,m.origin.z));
                    before.push(now.elapsed());
                    mouths
                };
                let mut new=|| {
                    let now=Instant::now();
                    let result=regional_mouths(seed,owner,&base);
                    after.push(now.elapsed());
                    result
                };
                let (old,(new,calls))=if (i+repeat)%2==0 {(old(),new())} else {let n=new();(old(),n)};
                assert_eq!(old,new,"seed={seed}, tile={tile:?}");
                if repeat==0 {
                    mouths+=old.len();
                    heights+=calls;
                    empty_regions+=usize::from(calls==0);
                    crossing+=new.iter().filter(|m| ChunkPos::from_world(m.origin.x,m.origin.z)
                        != ChunkPos::from_world(m.outlet.x,m.outlet.z)).count();
                }
            }
        }
        let baseline=regions.len()*9*(CHUNK_SIZE as usize).pow(2);
        assert!(mouths>0 && crossing>0 && heights<baseline/2,
            "mouths={mouths} crossing={crossing} heights={heights}");
        before.sort_unstable();
        after.sort_unstable();
        println!("SPRING_REGION_SCAN_OK regions={} mouths={mouths} crossing={crossing} empty_regions={empty_regions} heights_before={baseline} heights_after={heights} old_p50_us={} new_p50_us={}",
            regions.len(),before[before.len()/2].as_micros(),after[after.len()/2].as_micros());
    }

    #[test]
    fn interior_de_save_nao_parece_estavel_antes_de_ser_varrido() {
        use jogo_voxel::{block::WATER_FLOWING, save::{world_from_bytes,world_to_bytes}};
        let pos=ChunkPos::new(0,0);
        let flow=IVec3::new(13,47,13); // última faixa vertical da seção do chunk
        let mut old=World::new(18);
        old.set_block_quiet(flow,WATER_FLOWING);
        let snapshot=old.chunk(pos).unwrap();
        assert!(snapshot.edited);
        let cache=HashMap::from([(pos,Arc::new(snapshot.clone()))]);

        // Caminho anterior: chunks gerados/editados em memória não
        // chegaram pelo leitor, portanto a região parecia estável.
        let raw=World::spring_probe_from_chunks(18,vec![snapshot.clone()]);
        let (raw,scan)=wait_for_seams(raw,[pos],STEPS,true);
        assert!(scan.settled && scan.ticks==0 && scan.changes==0);
        assert_eq!(raw.get_block(flow),WATER_FLOWING);

        let restored=world_from_bytes(&world_to_bytes(&old)).unwrap();
        let (partial,initial)=wait_for_seams(world_from_bytes(&world_to_bytes(&old)).unwrap(),[pos],1,true);
        assert!(!initial.settled && initial.changes==0);
        assert_eq!(partial.get_block(flow),WATER_FLOWING);
        let (reference,fixed)=wait_for_seams(restored,[pos],STEPS,false);
        let (actual,probe)=probe_seams(18,&cache,false);
        assert!(fixed.settled && probe.settled && probe.ticks>1 && probe.ticks<STEPS);
        assert!(probe.changes>0);
        assert_eq!(actual.get_block(flow),AIR);
        assert_eq!(probe.changes,fixed.changes);
        assert!(actual.chunk(pos).unwrap().blocks()==reference.chunk(pos).unwrap().blocks());
        assert!(matches!(stage_regions(18,&cache,&[]),
            Err(SeamError::BorderDrift { trial, .. }) if trial==probe.changes));
        assert_eq!(cache[&pos].get(flow.x,flow.y,flow.z),WATER_FLOWING);
        println!("SPRING_REGION_DRAIN_OK old_changes=0 true_changes={} work_ticks={} fixed_ticks={}",
            probe.changes,probe.ticks,fixed.ticks);
    }

    #[test]
    fn mapa_em_regioes_fecha_a_costura_e_rejeita_lote_velho_sem_tocar_nada() {
        let mut accepted=0;
        let mut sources=0;
        let mut wet=0;
        let mut border=0;
        let mut two_regions=0;
        let mut safe_regions=0;
        let mut serialized_bytes=0;
        for (seed, x,z) in [(0,2,0),(5,2,0),(7,2,0),(23,0,1),(7,-2,-2),(23,-1,0)] {
            let tiles=[Tile {x,z}, Tile {x:x+1,z}];
            let bases=tiles.map(|tile|tile_base(seed,tile));
            let original:HashMap<_,_>=bases.iter().flatten().map(|c|(c.pos,Arc::clone(c))).collect();
            assert_eq!(original.len(),50);
            let plans:Vec<_>=tiles.into_iter().zip(&bases).filter_map(|(tile,base)|
                tile_plan(seed,tile,base.clone()).unwrap()).collect();
            if (seed,x,z)==(7,2,0) {
                assert!(plans.iter().any(|p|p.tile==tiles[0]));
            }
            if plans.is_empty() { continue; }
            accepted+=plans.len();
            two_regions+=usize::from(plans.len()==2);
            let ordered:Vec<_>=plans.iter().collect();
            let reversed:Vec<_>=ordered.iter().rev().copied().collect();
            let mut a=original.clone();
            let mut b=original.clone();
            let applied=apply_regions(seed,&mut a,&ordered).unwrap();
            assert!(applied>=plans.len());
            assert_eq!(apply_regions(seed,&mut b,&reversed),Ok(applied));
            assert!(a.iter().all(|(pos,c)|Arc::ptr_eq(c,&b[pos])));
            let bad=&ordered.last().unwrap().spring.base[0];
            let mut stale=original.clone();
            let mut edited=bad.as_ref().clone();
            edited.edited=true;
            stale.insert(bad.pos,Arc::new(edited));
            let before=stale.clone();
            assert_eq!(apply_regions(seed,&mut stale,&ordered),Err(RegionError::Apply(ApplyError::Stale(bad.pos))));
            assert!(before.iter().all(|(p,c)|Arc::ptr_eq(c,&stale[p])));
            let mut duplicate=original.clone();
            assert_eq!(apply_regions(seed,&mut duplicate,&[ordered[0],ordered[0]]),
                Err(RegionError::Duplicate(ordered[0].tile)));
            assert!(original.iter().all(|(p,c)|Arc::ptr_eq(c,&duplicate[p])));
            let mut missing=original.clone();
            missing.remove(&bad.pos).unwrap();
            assert_eq!(apply_regions(seed,&mut missing,&ordered),
                Err(RegionError::Apply(ApplyError::Missing(bad.pos))));
            assert_eq!(missing.len(),49);
            assert!(missing.iter().all(|(p,c)|Arc::ptr_eq(c,&original[p])));
            assert_eq!(apply_regions(seed.wrapping_add(1),&mut duplicate,&ordered),
                Err(RegionError::Apply(ApplyError::WrongSeed)));
            assert!(original.iter().all(|(p,c)|Arc::ptr_eq(c,&duplicate[p])));
            assert!(matches!(apply_regions(seed,&mut b,&ordered),Err(RegionError::Apply(ApplyError::Stale(_)))));
            assert!(a.iter().all(|(p,c)|Arc::ptr_eq(c,&b[p])));
            for tile in tiles {
                for p in original.keys().filter(|p|Tile::of(**p)==tile && tile.owner().chebyshev(**p)==2) {
                    assert!(Arc::ptr_eq(&original[p],&a[p]));
                    border+=1;
                }
            }
            let original_ids=original.clone();
            // Reabre 50 chunks nas duas ordens, mesmo os do outro lado
            // da costura. Não entrega água que só parava sem vizinhos.
            match stage_regions(seed,&original,&ordered) {
                Ok(proven) => {
                    assert!(a.iter().all(|(p,c)|Arc::ptr_eq(c,&proven[p])));
                    serialized_bytes+=verify_serialized(seed,&proven);
                    safe_regions+=plans.len();
                    sources+=plans.iter().map(|p|p.spring.proof.sites.len()).sum::<usize>();
                    wet+=plans.iter().map(|p|p.spring.proof.writes.len()).sum::<usize>();
                }
                Err(e) => panic!("plano previamente válido: {e:?}"),
            }
            assert!(original_ids.iter().all(|(p,c)|Arc::ptr_eq(c,&original[p])));
        }
        assert!(accepted>=7 && two_regions>=1 && safe_regions==accepted && sources>safe_regions,
            "accepted={accepted}, pair={two_regions}, safe={safe_regions}, sources={sources}");
        println!("SPRING_REGION_BATCH_OK pairs={two_regions} regions={accepted} safe={safe_regions} safe_sources={sources} safe_writes={wet} intact_ring_chunks={border} serialized_bytes={serialized_bytes}");
    }

    fn verify_late_neighbors(seed: u64, tiles: [Tile; 2], after: &HashMap<ChunkPos, Arc<Chunk>>) {
        let (mut inner, mut outer): (Vec<_>, Vec<_>) = after.values().partition(|c|
            tiles.contains(&Tile::of(c.pos)));
        assert_eq!((inner.len(), outer.len()), (50, 34));
        inner.sort_unstable_by_key(|c| (c.pos.z, c.pos.x));
        outer.sort_unstable_by_key(|c| (c.pos.z, c.pos.x));
        for reverse in [false, true] {
            if reverse { outer.reverse(); }
            let world = World::spring_probe_from_chunks(seed, inner.iter().map(|c| reopened_chunk(c)).collect());
            let (mut world, first) = wait_for_seams(world, inner.iter().map(|c| c.pos), STEPS, true);
            assert!(first.settled && first.changes == 0);
            let mut fluid = FluidSystem::new();
            for batch in outer.chunks(5) {
                world.insert_chunks_batch(batch.iter().map(|c| reopened_chunk(c)).collect());
                for c in batch {
                    fluid.notify_primed_chunk_border(&world, c.pos);
                    fluid.notify_reopened_chunk_interior(&world, c.pos);
                }
                for _ in 0..5 {
                    assert!(fluid.tick(&mut world, 0.05).is_empty(),
                        "água mudou com chegada de vizinho: seed={seed}, inversa={reverse}");
                }
            }
            for _ in 0..STEPS {
                if fluid.spring_probe_quiescent() { break; }
                assert!(fluid.tick(&mut world, 0.05).is_empty());
            }
            assert!(fluid.spring_probe_quiescent());
            assert!(after.iter().all(|(p, c)| world.chunk(*p).unwrap().blocks() == c.blocks()));
        }
    }

    #[test]
    fn vizinhos_reais_em_volta_da_regiao_nao_acordam_as_nascentes() {
        let mut total = [0; 4];
        for (seed, x, z) in [(0,2,0),(5,2,0),(7,2,0),(23,0,1),(7,-2,-2),(23,-1,0)] {
            let tiles = [Tile { x, z }, Tile { x: x + 1, z }];
            let bases = tiles.map(|tile| tile_base(seed, tile));
            let mut cache: HashMap<_,_> = bases.iter().flatten()
                .map(|c| (c.pos, Arc::clone(c))).collect();
            let plans: Vec<_> = tiles.into_iter().zip(bases).filter_map(|(tile, base)|
                tile_plan(seed, tile, base).unwrap()).collect();
            if plans.is_empty() { continue; }
            let ordered: Vec<_> = plans.iter().collect();
            surrounding_chunks(seed, tiles, &mut cache);
            assert_eq!(cache.len(), 84);
            let uncut = cache.clone();
            // Diagonal é tão necessária quanto as faces; a versão
            // anterior conseguia provar o plano sem ter esse vizinho.
            let corner = ordered[0].tile.owner().offset(-3, -3);
            let chunk = cache.remove(&corner).unwrap();
            assert!(matches!(stage_surrounded_regions(seed, &cache, &ordered),
                Err(SeamError::MissingOuter(pos)) if pos == corner));
            cache.insert(corner, chunk);
            assert!(cache.iter().all(|(p, c)| Arc::ptr_eq(c, &uncut[p])));
            let expanded = stage_surrounded_regions(seed, &cache, &ordered);
            match expanded {
                Ok(after) => {
                    let outer_unchanged = cache.iter().filter(|(p, c)|
                        tiles.iter().all(|tile| tile.owner().chebyshev(**p) >= 2)
                            && Arc::ptr_eq(c, &after[p])).count();
                    assert_eq!(outer_unchanged, 66);
                    total[0] += 1;
                    total[1] += plans.len();
                    total[2] += outer_unchanged;
                    total[3] += verify_serialized(seed, &after);
                    verify_late_neighbors(seed, tiles, &after);
                }
                Err(e) => panic!("os vizinhos reais vetaram seed={seed}, tile=({x},{z}): {e:?}"),
            }
            assert!(cache.iter().all(|(p, c)| Arc::ptr_eq(c, &uncut[p])));
        }
        assert!(total[0] >= 4 && total[1] >= 7);
        println!("SPRING_SURROUNDED_OK pairs={} regions={} intact_chunks={} saved_bytes={}",
            total[0], total[1], total[2], total[3]);
    }

    #[test]
    fn plano_instavel_original_e_vetado_mas_semente_ganha_alternativa() {
        let seed=7;
        let tile=Tile {x:2,z:0};
        let base=tile_base(seed,tile);
        let owner=tile.owner();
        let read=|p|halo_block(&base,owner,p);
        let locations=[IVec3::new(219,32,46),IVec3::new(222,33,46)];
        let sites=locations.map(|p|candidate(read,p).unwrap());
        let (proof,w)=solve(seed,owner,&base,&sites,0,2).unwrap();
        let original=RegionPlan {tile,spring:pack_plan(seed,base.clone(),proof,&w)};
        let cache:HashMap<_,_>=base.iter().map(|c|(c.pos,Arc::clone(c))).collect();
        assert!(matches!(stage_regions(seed,&cache,&[&original]),
            Err(SeamError::BorderDrift {base:0,trial:48})));
        let started=std::time::Instant::now();
        let candidate=tile_plan(seed,tile,base).unwrap().expect("alternativa contida");
        let plan_us=started.elapsed().as_micros();
        let origins:Vec<_>=candidate.spring.proof.sites.iter().map(|p|p.origin).collect();
        assert!(origins.len()==1 || !locations.iter().all(|p|origins.contains(p)));
        assert!(candidate.spring.proof.checked<=TRY_BUDGET);
        let stable=stage_regions(seed,&cache,&[&candidate]).unwrap();
        let saved=verify_serialized(seed,&stable);
        println!("SPRING_REGION_RECOVERY_OK vetoed_steps=48 safe_origins={origins:?} attempts={} writes={} save_bytes={saved} plan_us={plan_us}",
            candidate.spring.proof.checked,candidate.spring.proof.writes.len());
    }
}

#[cfg(test)]
#[path = "regioes/stream.rs"]
mod stream;
