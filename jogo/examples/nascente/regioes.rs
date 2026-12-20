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

fn tile_plan(seed: u64, tile: Tile, mut base: Vec<Arc<Chunk>>) -> Result<Option<RegionPlan>, ProofError> {
    let owner = tile.owner();
    sort_validated_halo(owner, &mut base)?;
    let read = |p| halo_block(&base, owner, p);
    // Mantém só o miolo de 3×3; o próprio solver veta se qualquer
    // célula tocar o anel externo. Não tapamos saídas para caber.
    let mut candidates: Vec<_> = (-1..=1).flat_map(|z| (-1..=1).map(move |x| owner.offset(x,z)))
        .flat_map(|pos| volumes_from(read, seed, pos, 0)).collect();
    candidates.sort_unstable_by_key(|m| (-m.clear_drop,m.origin.y,m.origin.x,m.origin.z));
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

fn probe_seams(seed:u64, cache:&HashMap<ChunkPos,Arc<Chunk>>, inverse:bool)->(World,usize) {
    let mut assembled:Vec<_>=cache.values().cloned().collect();
    assembled.sort_unstable_by_key(|c|(c.pos.z,c.pos.x));
    if inverse { assembled.reverse(); }
    let w=World::spring_probe_from_chunks(seed,copy_in_order(&assembled,0));
    wait_for_seams(w, assembled.iter().map(|c|c.pos))
}

fn wait_for_seams(mut w:World, order:impl IntoIterator<Item=ChunkPos>)->(World,usize) {
    let mut fluid=FluidSystem::new();
    for pos in order {
        fluid.notify_primed_chunk_border(&w,pos);
        fluid.notify_reopened_chunk_interior(&w,pos);
    }
    let changes=(0..STEPS).map(|_|fluid.tick(&mut w,0.05).len()).sum();
    (w,changes)
}

#[derive(Debug, PartialEq, Eq)]
enum SeamError { Plan(RegionError), BorderDrift { base:usize, trial:usize } }

fn stage_regions(seed:u64, base:&HashMap<ChunkPos,Arc<Chunk>>, plans:&[&RegionPlan])
    -> Result<HashMap<ChunkPos,Arc<Chunk>>,SeamError>
{
    // Operação exclusivamente de preparação, em cache descartável. O
    // terreno de entrada não é uma fila do jogo e nunca é reescrito.
    let mut candidate=base.clone();
    apply_regions(seed,&mut candidate,plans).map_err(SeamError::Plan)?;
    for reverse in [false,true] {
        let (world,trial)=probe_seams(seed,&candidate,reverse);
        if trial!=0 || candidate.iter().any(|(p,c)|world.chunk(*p).unwrap().blocks()!=c.blocks()) {
            let (_,base)=probe_seams(seed,base,reverse);
            return Err(SeamError::BorderDrift {base,trial});
        }
    }
    Ok(candidate)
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
        let (reopened, movements)=wait_for_seams(reopened,ordered.iter().map(|c|c.pos));
        assert_eq!(movements,0,"mudança ao reabrir: seed={seed} ordem_inversa={reversed}");
        assert!(cache.iter().all(|(p,c)|reopened.chunk(*p).unwrap().blocks()==c.blocks()));
    }
    bytes.len()
}

fn tile_base(seed:u64,tile:Tile)->Vec<Arc<Chunk>> {
    chunks_at(seed,tile.owner()).into_iter().map(Arc::new).collect()
}

pub(super) fn make_scene(root:&Path) -> Result<(),Box<dyn std::error::Error>> {
    if root.exists() { return Err("a bancada precisa de uma pasta nova".into()); }
    let seed=7;
    let tile=Tile {x:2,z:0};
    let bases=[tile,Tile {x:3,z:0}].map(|t|tile_base(seed,t));
    let plan=tile_plan(seed,tile,bases[0].clone()).map_err(|e|format!("{e:?}"))?
        .ok_or("nenhuma nascente contida na região")?;
    let original:HashMap<_,_>=bases.iter().flatten().map(|c|(c.pos,Arc::clone(c))).collect();
    let ready=stage_regions(seed,&original,&[&plan]).map_err(|e|format!("{e:?}"))?;
    let mut chunks:Vec<_>=ready.values().cloned().collect();
    chunks.sort_unstable_by_key(|c|(c.pos.z,c.pos.x));
    let world=loaded(seed,&chunks,0);
    let wet:Vec<_>=plan.spring.proof.writes.iter().filter_map(|&(x,y,z,old,new)|
        (old==AIR && is_water(new)).then_some((x,y,z,new.0))).collect();
    let Some((site,view))=plan.spring.proof.sites.iter().copied()
        .filter_map(|site|spring_view(&world,site,&wet).map(|view|(site,view)))
        .max_by_key(|(_,view)|view.clear) else { return Err("a região não tem observação seca".into()); };
    let base:Vec<_>=bases.iter().flatten().map(|c|c.as_ref().clone()).collect();
    let before:Vec<_>=chunks.iter().map(|c|(c.pos,c.blocks().iter().filter(|&&id|is_water(id)).count())).collect();
    persist_named_scene(root,"QA Nascente de Regiao",world,base.clone(),site,view,wet.len())?;
    let saved=load_game(&root.join("mundos/qa-nascente-de-regiao/mundo.dvxl"))?;
    let mut reopen=saved.world;
    for c in base { if !reopen.contains_chunk(c.pos) { reopen.insert_generated_chunk(c); } }
    let mut order=reopen.chunk_positions();
    order.sort_unstable_by_key(|p|(p.z,p.x));
    order.reverse();
    let (reopen,moves)=wait_for_seams(reopen,order);
    if moves!=0 || before.iter().any(|(p,n)|
        reopen.chunk(*p).unwrap().blocks().iter().filter(|&&id|is_water(id)).count()!=*n)
        || !plan.spring.proof.writes.iter().all(|&(x,y,z,_,expected)|
            reopen.get_block(IVec3::new(x,y,z))==expected) {
        return Err("a região desserializada não preservou a água".into());
    }
    println!("SPRING_REGION_WORLD_OK seed={seed} sources={} writes={} visible={} chunks={}",
        plan.spring.proof.sites.len(),plan.spring.proof.writes.len(),view.clear,chunks.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
