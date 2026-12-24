// Prova regional compartilhada.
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

fn tile_plan(seed: u64, tile: Tile, base: Vec<Arc<Chunk>>) -> Result<Option<RegionPlan>, ProofError> {
    region_plan(seed,tile.owner(),base).map(|plan| plan.map(|spring| RegionPlan {tile,spring}))
}

/// Uma única região de mundo novo pode ser centrada no spawn sem
/// alterar a ordem de prime. Não existe combinação de regiões sobrepostas.
fn region_plan(seed:u64, owner:ChunkPos, mut base:Vec<Arc<Chunk>>)
    -> Result<Option<SpringPlan>,ProofError>
{
    sort_validated_halo(owner, &mut base)?;
    // Mantém só o miolo de 3×3; o próprio solver veta se qualquer
    // célula tocar o anel externo. Não tapamos saídas para caber.
    let (candidates,_) = regional_mouths(seed,owner,&base);
    // Tentativas iniciais devem cobrir trechos diferentes da caverna.
    // Do contrário oito bocas vizinhas repetem a mesma queda recusada.
    let mut visited=HashSet::new();
    let (front,rest):(Vec<_>,Vec<_>)=candidates.into_iter().partition(|m|
        visited.insert((m.origin.x.div_euclid(6),m.origin.z.div_euclid(6))));

    let mut selected: Option<SpringPlan> = None;
    for (rank, candidate) in front.into_iter().chain(rest).take(TRY_BUDGET).enumerate() {
        if selected.as_ref().is_some_and(|p| p.proof.sites.iter().any(|m|
            m.origin.x.abs_diff(candidate.origin.x) + m.origin.y.abs_diff(candidate.origin.y)
                + m.origin.z.abs_diff(candidate.origin.z) < 4))
        {
            continue;
        }
        let mut together=selected.as_ref().map_or_else(Vec::new, |p| p.proof.sites.clone());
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
        let proposed=pack_plan(seed,base.clone(),normal,&w);
        let cache:HashMap<_,_>=base.iter().map(|c|(c.pos,Arc::clone(c))).collect();
        if stage_single(seed,&cache,&proposed).is_err() { continue; }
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
    validate_seams(seed,base,candidate)
}

fn stage_single(seed:u64, base:&HashMap<ChunkPos,Arc<Chunk>>, plan:&SpringPlan)
    -> Result<HashMap<ChunkPos,Arc<Chunk>>,SeamError>
{
    let mut candidate=base.clone();
    plan.apply(seed,&mut candidate).map_err(|err|SeamError::Plan(RegionError::Apply(err)))?;
    validate_seams(seed,base,candidate)
}

fn validate_seams(seed:u64,base:&HashMap<ChunkPos,Arc<Chunk>>,candidate:HashMap<ChunkPos,Arc<Chunk>>)
    -> Result<HashMap<ChunkPos,Arc<Chunk>>,SeamError>
{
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
fn tile_base(seed:u64,tile:Tile)->Vec<Arc<Chunk>> {
    chunks_at(seed,tile.owner()).into_iter().map(Arc::new).collect()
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

