// Solver compartilhado pela sonda de QA e pelo piloto de mundo novo.
const UP: IVec3 = IVec3::new(0, 1, 0);
const DOWN: IVec3 = IVec3::new(0, -1, 0);
const SIDES: [IVec3; 4] = [IVec3::new(1, 0, 0), IVec3::new(-1, 0, 0),
    IVec3::new(0, 0, 1), IVec3::new(0, 0, -1)];
const SAMPLES: [(i32, i32); 7] = [(172,55),(260,90),(106,35),(204,58),(0,0),(-64,96),(160,-64)];
const STEPS: usize = 1200;
const WET_BUDGET: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mouth { origin: IVec3, outlet: IVec3, clear_drop: i32 }

fn spring_support(block: BlockId) -> bool {
    // Subconjunto dos materiais de suporte Java 1.21.1 presentes no
    // registro atual. A sonda procura a boca em rocha, não no solo.
    matches!(block, STONE | DEEPSLATE | DIRT | SNOW_BLOCK)
}

/// Testa só a geometria. A posição conhecida não é uma amostra de
/// frequência nem altera a distribuição de fontes do jogo.
#[cfg(test)]
fn mouth(w: &World, p: IVec3) -> Option<IVec3> {
    mouth_from(|q| w.is_resident(q).then(|| w.get_block(q)),p)
}

fn mouth_from(get: impl Fn(IVec3)->Option<BlockId>, p: IVec3) -> Option<IVec3> {
    if !get(p + UP).is_some_and(spring_support) || !get(p + DOWN).is_some_and(spring_support)
        || !get(p).is_some_and(|b| b == AIR || spring_support(b)) {
        return None;
    }
    let mut opening = None;
    for side in SIDES {
        let next = p + side;
        match get(next)? {
            AIR if opening.is_none() => opening = Some(next),
            b if spring_support(b) => (),
            _ => return None,
        }
    }
    opening
}

fn volumes(w: &World, seed: u64, center: ChunkPos) -> Vec<Mouth> {
    volumes_with_margin(w,seed,center,8)
}

fn volumes_with_margin(w: &World, seed: u64, center: ChunkPos, margin: i32) -> Vec<Mouth> {
    volumes_from(|p| w.is_resident(p).then(|| w.get_block(p)), seed, center, margin)
}

fn volumes_from(get: impl Fn(IVec3)->Option<BlockId> + Copy, seed:u64, center:ChunkPos, margin:i32) -> Vec<Mouth> {
    let (ox, oz) = center.origin();
    let mut options = Vec::new();
    for z in oz-margin..oz+16+margin {
        for x in ox-margin..ox+16+margin {
            let max_y = (terrain_height(seed,x,z)-12).min(60);
            for y in 17..max_y {
                let p=IVec3::new(x,y,z);
                if let Some(site)=candidate(get,p) { options.push(site); }
            }
        }
    }
    options.sort_by_key(|m| (-m.clear_drop,m.origin.y,m.origin.x,m.origin.z));
    options
}

fn candidate(get:impl Fn(IVec3)->Option<BlockId> + Copy,p:IVec3)->Option<Mouth> {
    // Boca de parede submersa ou escavada no solo não é candidata.
    if !matches!(get(p),Some(STONE | DEEPSLATE)) { return None; }
    let outlet=mouth_from(get,p)?;
    let clear_drop=(1..=10).take_while(|d|
        get(IVec3::new(outlet.x,p.y-d,outlet.z))==Some(AIR)).count() as i32;
    (clear_drop>=2).then_some(Mouth {origin:p,outlet,clear_drop})
}

fn loaded(seed: u64, chunks: &[impl Borrow<Chunk>], order: usize) -> World {
    let mut w = World::new(seed);
    w.insert_chunks_batch(copy_in_order(chunks, order));
    w
}

fn copy_in_order(chunks: &[impl Borrow<Chunk>], order: usize) -> Vec<Chunk> {
    let mut copy:Vec<Chunk>=chunks.iter().map(|c|c.borrow().clone()).collect();
    match order {
        0 => (),
        1 => copy.reverse(),
        _ => copy.rotate_left(9),
    }
    copy
}

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    wet: Vec<(i32,i32,i32,u16)>,
    falling: usize,
    max_reach: i32,
    spilled: bool,
}

fn measure(seed: u64, chunks: &[Chunk], initial: &World, site: Mouth, order: usize) -> Observation {
    settle(seed,chunks,initial,site,order,false).1
}

fn settle(seed: u64, chunks: &[Chunk], initial: &World, site: Mouth, order: usize, stop_when_idle: bool) -> (World,Observation,usize) {
    settle_from(seed,chunks,|p|initial.is_resident(p).then(||initial.get_block(p)),site,order,stop_when_idle)
}

fn settle_from(seed:u64,chunks:&[impl Borrow<Chunk>],original:impl Fn(IVec3)->Option<BlockId>,site:Mouth,order:usize,
    stop_when_idle:bool)->(World,Observation,usize)
{
    settle_sites(seed,chunks,original,std::slice::from_ref(&site),order,stop_when_idle)
}

fn settle_sites(seed:u64,chunks:&[impl Borrow<Chunk>],original:impl Fn(IVec3)->Option<BlockId>,
    sites:&[Mouth],order:usize,stop_when_idle:bool)->(World,Observation,usize)
{
    settle_sites_in_world(loaded(seed,chunks,order),chunks,original,sites,order,stop_when_idle)
}

fn settle_sites_in_world(mut w:World,chunks:&[impl Borrow<Chunk>],original:impl Fn(IVec3)->Option<BlockId>,
    sites:&[Mouth],order:usize,stop_when_idle:bool)->(World,Observation,usize)
{
    let top=sites.iter().map(|site|site.origin.y).max().expect("sem fonte");
    let mut fluid=FluidSystem::new();
    let mut order_of_notices: Vec<_> = chunks.iter().map(|c| c.borrow().pos).collect();
    if order == 1 { order_of_notices.reverse(); }
    if order == 2 { order_of_notices.rotate_left(9); }
    for pos in order_of_notices {
        fluid.notify_primed_chunk_border(&w, pos);
    }
    // O surgimento é explícito, uma vez, depois de registrar os vizinhos.
    // Não reativa uma fonte de aquífero existente nem usa wake geral.
    for site in sites {w.set_block_quiet(site.origin,WATER);}
    if order==1 {
        for site in sites.iter().rev() {fluid.notify(site.origin);}
    } else {
        for site in sites {fluid.notify(site.origin);}
    }
    let mut affected=HashSet::new();
    let mut escaped=false;
    let mut ticks=0;
    for _ in 0..STEPS {
        ticks+=1;
        for p in fluid.tick(&mut w,0.05) {
            let Some(before)=original(p) else { escaped=true; break; };
            let after = w.get_block(p);
            if p.y > top + 2 || SIDES.into_iter().any(|d| !w.is_resident(p+d))
                || (before!=AIR && !sites.iter().any(|site|site.origin==p) && after!=before)
                || (before == AIR && after != AIR && !is_water(after))
            {
                escaped = true;
            }
            affected.insert(p);
        }
        // Rejeita a sonda cedo, não corta o fluxo no mundo do jogo.
        if affected.len()>WET_BUDGET*2 || escaped { break; }
        // Na sonda fechada todos os chunks já estão residentes; não
        // haverá edição futura ou reabertura de derivados.
        if stop_when_idle && fluid.pending()==0 { break; }
    }
    let flowing: Vec<_>=affected.iter().copied().filter(|&p|
        original(p)==Some(AIR) && is_water(w.get_block(p))).collect();
    let falling=flowing.iter().filter(|&&p| water_flow_direction(&w,p).y < -1e-6).count();
    let max_reach=flowing.iter().map(|p| sites.iter().map(|site|
        (p.x-site.origin.x).abs()+(p.z-site.origin.z).abs()).min().unwrap_or(0)).max().unwrap_or(0);
    let mut wet:Vec<_>=flowing.iter().map(|p|(p.x,p.y,p.z,w.get_block(*p).0)).collect();
    wet.sort_unstable();
    (w, Observation { wet, falling, max_reach, spilled: escaped || affected.len()>WET_BUDGET*2 },ticks)
}

fn chunks_at(seed: u64, center: ChunkPos) -> Vec<Chunk> {
    (-2..=2).flat_map(|dz| (-2..=2).map(move |dx| generate_chunk(seed,center.offset(dx,dz)))).collect()
}

// Worker de bancada: um recorte completo de terreno puro entra; só sai uma
// proposta de diferenças. Nenhum chunk vivo ou fila do jogo é compartilhado.
#[derive(Debug, PartialEq, Eq)]
struct SpringProof {
    sites: Vec<Mouth>,
    writes: Vec<(i32,i32,i32,BlockId,BlockId)>,
    ticks: usize,
    checked: usize,
}

#[derive(Debug, PartialEq, Eq)]
enum ProofError { InvalidHalo, WorkerPanicked }

const MAX_PROBES_PER_JOB: usize = 8;

// O chamador valida o halo inteiro e o ordena por Z/X; coordenada fora
// dele é desconhecida, nunca ar. Ler os chunks não inicializa luz/World.
fn halo_block(chunks:&[impl Borrow<Chunk>],owner:ChunkPos,p:IVec3)->Option<BlockId> {
    if !(0..WORLD_HEIGHT).contains(&p.y) { return None; }
    let cp=ChunkPos::from_world(p.x,p.z);
    let dx=i64::from(cp.x)-i64::from(owner.x)+2;
    let dz=i64::from(cp.z)-i64::from(owner.z)+2;
    if !(0..5).contains(&dx) || !(0..5).contains(&dz) { return None; }
    let chunk=chunks.get((dx+5*dz) as usize).map(Borrow::borrow).filter(|c|c.pos==cp)?;
    Some(chunk.get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE)))
}

#[cfg(any(test, not(feature = "qa-spring-probe")))]
fn halo_mouths(chunks:&[impl Borrow<Chunk>],seed:u64,owner:ChunkPos)->Vec<Mouth> {
    volumes_from(|p|halo_block(chunks,owner,p),seed,owner,0)
}

// A maior parte das colunas não tem boca de caverna nesse intervalo.
// A altitude do terreno só é necessária depois da primeira boca, e
// continua impondo a mesma distância da superfície às demais da coluna.
#[cfg(feature = "qa-spring-probe")]
fn halo_mouths_geometry_first(chunks:&[impl Borrow<Chunk>],seed:u64,owner:ChunkPos)
    ->(Vec<Mouth>,usize)
{
    mouths_geometry_first(|p|halo_block(chunks,owner,p),seed,owner)
}

#[cfg(feature = "qa-spring-probe")]
fn mouths_geometry_first(get:impl Fn(IVec3)->Option<BlockId> + Copy,seed:u64,center:ChunkPos)
    ->(Vec<Mouth>,usize)
{
    let (ox,oz)=center.origin();
    let mut sites=Vec::new();
    let mut heights=0;
    for z in oz..oz+CHUNK_SIZE {
        for x in ox..ox+CHUNK_SIZE {
            let mut ceiling=None;
            for y in 17..60 {
                if ceiling.is_some_and(|max| y>=max) { break; }
                if let Some(site)=candidate(get,IVec3::new(x,y,z)) {
                    let max=*ceiling.get_or_insert_with(||{
                        heights+=1;
                        (terrain_height(seed,x,z)-12).min(60)
                    });
                    if y>=max { break; }
                    sites.push(site);
                }
            }
        }
    }
    sites.sort_by_key(|m|(-m.clear_drop,m.origin.y,m.origin.x,m.origin.z));
    (sites,heights)
}

#[derive(Debug, PartialEq, Eq)]
enum ApplyError { WrongSeed, Missing(ChunkPos), Stale(ChunkPos) }

struct SpringPlan {
    seed:u64,
    base:Vec<Arc<Chunk>>,
    proof:SpringProof,
    ready:Vec<(ChunkPos,Arc<Chunk>)>,
}

impl SpringPlan {
    // Só o cache de geração descartável. As dependências ficam vivas
    // e imutáveis até aplicar; qualquer edição com make_mut troca o Arc.
    // Depois da validação, só trocamos handles já preparados no worker.
    fn apply(&self, seed:u64, target:&mut HashMap<ChunkPos,Arc<Chunk>>)->Result<usize,ApplyError> {
        self.validate(seed,target)?;
        Ok(self.install_validated(target))
    }

    fn validate(&self, seed:u64, target:&HashMap<ChunkPos,Arc<Chunk>>)->Result<(),ApplyError> {
        if seed!=self.seed { return Err(ApplyError::WrongSeed); }
        for expected in &self.base {
            match target.get(&expected.pos) {
                None => return Err(ApplyError::Missing(expected.pos)),
                Some(actual) if !Arc::ptr_eq(expected,actual) => return Err(ApplyError::Stale(expected.pos)),
                Some(_) => (),
            }
        }
        Ok(())
    }

    fn install_validated(&self, target:&mut HashMap<ChunkPos,Arc<Chunk>>)->usize {
        for (pos,prepared) in &self.ready {
            *target.get_mut(pos).expect("todos os destinos foram validados")=Arc::clone(prepared);
        }
        self.ready.len()
    }
}

fn prove_on_worker(seed:u64,owner:ChunkPos,chunks:Vec<Chunk>)->Result<Option<SpringProof>,ProofError> {
    plan_on_worker(seed,owner,chunks.into_iter().map(Arc::new).collect()).map(|p|p.map(|p|p.proof))
}

fn plan_on_worker(seed: u64, owner: ChunkPos, mut chunks: Vec<Arc<Chunk>>)
    -> Result<Option<SpringPlan>, ProofError>
{
    sort_validated_halo(owner,&mut chunks)?;
    std::thread::spawn(move || {
        #[cfg(not(feature = "qa-spring-probe"))]
        let owned=halo_mouths(&chunks,seed,owner);
        #[cfg(feature = "qa-spring-probe")]
        let owned=halo_mouths_geometry_first(&chunks,seed,owner).0;
        if owned.is_empty() { return None; }
        for (index,site) in owned.into_iter().take(MAX_PROBES_PER_JOB).enumerate() {
            let Ok((proof,result))=evaluate_worker_site(seed,owner,&chunks,site,index+1) else { continue; };
            return Some(pack_plan(seed,chunks,proof,&result));
        }
        None
    }).join().map_err(|_| ProofError::WorkerPanicked)
}


fn sort_validated_halo(owner:ChunkPos,chunks:&mut [Arc<Chunk>])->Result<(),ProofError> {
    if chunks.len()!=25 || chunks.iter().any(|c|
        c.edited || owner.x.abs_diff(c.pos.x)>2 || owner.z.abs_diff(c.pos.z)>2)
        || chunks.iter().map(|c| (c.pos.x,c.pos.z)).collect::<HashSet<_>>().len()!=25 {
        return Err(ProofError::InvalidHalo);
    }
    chunks.sort_unstable_by_key(|c|(c.pos.z,c.pos.x));
    Ok(())
}

fn pack_plan(seed:u64,base:Vec<Arc<Chunk>>,proof:SpringProof,result:&World)->SpringPlan {
    let mut changed_chunks:Vec<_>=proof.writes.iter().map(|&(x,_,z,_,_)|
        ChunkPos::from_world(x,z)).collect();
    changed_chunks.sort_unstable();
    changed_chunks.dedup();
    // Blocos consolidados pelo solver; o cache ainda não publica
    // luz/malha. Um consumidor teria que recalcular luz ao inserir.
    let ready=changed_chunks.into_iter().map(|pos|
        (pos,Arc::new(result.chunk(pos).unwrap().clone()))).collect();
    SpringPlan {seed,base,proof,ready}
}

#[derive(Debug, PartialEq, Eq)]
enum SiteVeto { Spread, Pending, NoFall, WetBudget, OutsideMargin, UnexpectedWrite }

fn evaluate_worker_site(seed:u64,owner:ChunkPos,chunks:&[Arc<Chunk>],site:Mouth,checked:usize)
    -> Result<(SpringProof,World),SiteVeto>
{
    #[cfg(not(feature = "qa-spring-probe"))]
    { evaluate_site(seed,owner,chunks,site,0,checked) }
    #[cfg(feature = "qa-spring-probe")]
    { evaluate_worker_order(seed,owner,chunks,site,0,checked) }
}

#[cfg(feature = "qa-spring-probe")]
fn evaluate_worker_order(seed:u64,owner:ChunkPos,chunks:&[Arc<Chunk>],site:Mouth,order:usize,checked:usize)
    -> Result<(SpringProof,World),SiteVeto>
{
    let read=|p|halo_block(chunks,owner,p);
    let w=World::spring_probe_from_chunks(seed, copy_in_order(chunks,order));
    let (result,obs,ticks)=settle_sites_in_world(w,chunks,read,std::slice::from_ref(&site),order,true);
    finish_proof(seed,owner,chunks,std::slice::from_ref(&site),checked,result,obs,ticks)
}

fn evaluate_site(seed:u64,owner:ChunkPos,chunks:&[Arc<Chunk>],site:Mouth,order:usize,checked:usize)
    -> Result<(SpringProof,World),SiteVeto>
{
    evaluate_group(seed,owner,chunks,std::slice::from_ref(&site),order,checked)
}

fn evaluate_group(seed:u64,owner:ChunkPos,chunks:&[Arc<Chunk>],sites:&[Mouth],order:usize,checked:usize)
    -> Result<(SpringProof,World),SiteVeto>
{
    let original=|p|halo_block(chunks,owner,p);
    let (result,obs,ticks)=settle_sites(seed,chunks,original,sites,order,true);
    finish_proof(seed,owner,chunks,sites,checked,result,obs,ticks)
}

#[allow(clippy::too_many_arguments)]
fn finish_proof(seed:u64,owner:ChunkPos,chunks:&[Arc<Chunk>],sites:&[Mouth],checked:usize,
    result:World,obs:Observation,ticks:usize)->Result<(SpringProof,World),SiteVeto>
{
    let original=|p|halo_block(chunks,owner,p);
    if obs.spilled { return Err(SiteVeto::Spread); }
    if ticks==STEPS { return Err(SiteVeto::Pending); }
    if obs.falling<2 { return Err(SiteVeto::NoFall); }
    if obs.wet.len()>WET_BUDGET { return Err(SiteVeto::WetBudget); }
    let mut writes:Vec<_>=sites.iter().map(|site|(site.origin.x,site.origin.y,site.origin.z,
        original(site.origin).expect("boca dentro do halo validado"),WATER)).collect();
    writes.extend(obs.wet.iter().map(|&(x,y,z,id)|(x,y,z,AIR,BlockId(id))));
    // A faixa externa fica intacta. Nenhum fluxo é cortado para caber.
    if writes.iter().any(|&(x,y,z,_,_)|
        owner.chebyshev(ChunkPos::from_world(x,z))>=2 || y>=terrain_height(seed,x,z)-12) {
        return Err(SiteVeto::OutsideMargin);
    }
    let mut diff=0;
    for c in chunks {
        diff+=c.blocks().iter().zip(result.chunk(c.pos).unwrap().blocks()).filter(|(a,b)|a!=b).count();
    }
    if diff!=writes.len() || writes.iter().any(|&(x,y,z,_,after)|
        result.get_block(IVec3::new(x,y,z))!=after) { return Err(SiteVeto::UnexpectedWrite); }
    writes.sort_unstable_by_key(|&(x,y,z,_,_)|(x,y,z));
    Ok((SpringProof {sites:sites.to_vec(),writes,ticks,checked},result))
}

