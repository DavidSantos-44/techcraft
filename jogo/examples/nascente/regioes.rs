//! QA de território: regiões fixas 5x5, faixa externa sempre intacta.
//! Não é chamado pela geração normal e não define a raridade vanilla.
use super::*;

const SIDE: i32 = 5;
const TRY_BUDGET: usize = 8;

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

fn tile_plan(seed: u64, tile: Tile, mut base: Vec<Arc<Chunk>>) -> Result<Option<RegionPlan>, ProofError> {
    let owner = tile.owner();
    sort_validated_halo(owner, &mut base)?;
    let read = |p| halo_block(&base, owner, p);
    // Mantém só o miolo de 3×3; o próprio solver veta se qualquer
    // célula tocar o anel externo. Não tapamos saídas para caber.
    let mut candidates: Vec<_> = (-1..=1).flat_map(|z| (-1..=1).map(move |x| owner.offset(x,z)))
        .flat_map(|pos| volumes_from(read, seed, pos, 0)).collect();
    candidates.sort_unstable_by_key(|m| (-m.clear_drop,m.origin.y,m.origin.x,m.origin.z));

    let probe = |sites: &[Mouth], order, checked| {
        let w = World::spring_probe_from_chunks(seed, copy_in_order(&base, order));
        let (result, obs, ticks) = settle_sites_in_world(w, &base, read, sites, order, true);
        finish_proof(seed, owner, &base, sites, checked, result, obs, ticks)
    };
    let mut selected: Option<(SpringProof, World)> = None;
    for (rank, candidate) in candidates.into_iter().take(TRY_BUDGET).enumerate() {
        if selected.as_ref().is_some_and(|(p,_)| p.sites.iter().any(|m|
            m.origin.x.abs_diff(candidate.origin.x) + m.origin.y.abs_diff(candidate.origin.y)
                + m.origin.z.abs_diff(candidate.origin.z) < 4))
        {
            continue;
        }
        let mut together=selected.as_ref().map_or_else(Vec::new, |(p,_)| p.sites.clone());
        together.push(candidate);
        let Ok((normal, w))=probe(&together,0,rank+1) else { continue; };
        // Prova de determinismo após ordens diferentes de notificação,
        // sempre com TODAS as fontes da região no mesmo solver.
        if ![1,2].into_iter().all(|order|
            probe(&together,order,rank+1).is_ok_and(|(other,_)| other==normal)) {
            continue;
        }
        // Não sacrificar a primeira queda para encaixar a segunda.
        if together.iter().any(|site| !(1..=site.clear_drop).any(|d|
            water_flow_direction(&w, IVec3::new(site.outlet.x,site.outlet.y-d,site.outlet.z)).y < -1e-6))
        {
            continue;
        }
        selected=Some((normal,w));
        if together.len()==2 { break; }
    }
    Ok(selected.map(|(proof,w)| RegionPlan {tile,spring:pack_plan(seed,base,proof,&w)}))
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
    let mut w=World::spring_probe_from_chunks(seed,copy_in_order(&assembled,0));
    let mut fluid=FluidSystem::new();
    for c in &assembled {
        fluid.notify_primed_chunk_border(&w,c.pos);
        fluid.notify_reopened_chunk_interior(&w,c.pos);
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

fn tile_base(seed:u64,tile:Tile)->Vec<Arc<Chunk>> {
    chunks_at(seed,tile.owner()).into_iter().map(Arc::new).collect()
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
        let mut denied=0;
        for (seed, x,z) in [(0,2,0),(5,2,0),(7,2,0),(23,0,1),(7,-2,-2),(23,-1,0)] {
            let tiles=[Tile {x,z}, Tile {x:x+1,z}];
            let bases=tiles.map(|tile|tile_base(seed,tile));
            let original:HashMap<_,_>=bases.iter().flatten().map(|c|(c.pos,Arc::clone(c))).collect();
            assert_eq!(original.len(),50);
            let plans:Vec<_>=tiles.into_iter().zip(&bases).filter_map(|(tile,base)|
                tile_plan(seed,tile,base.clone()).unwrap()).collect();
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
                    safe_regions+=plans.len();
                    sources+=plans.iter().map(|p|p.spring.proof.sites.len()).sum::<usize>();
                    wet+=plans.iter().map(|p|p.spring.proof.writes.len()).sum::<usize>();
                }
                Err(SeamError::BorderDrift {base,trial}) => {
                    assert!(trial>0);
                    if (seed,x,z)==(7,2,0) { assert_eq!((base,trial),(0,48)); }
                    println!("SPRING_REGION_VETO seed={seed} x={x} z={z} base_transitions={base} trial_transitions={trial}");
                    denied+=1;
                }
                Err(e) => panic!("plano previamente válido: {e:?}"),
            }
            assert!(original_ids.iter().all(|(p,c)|Arc::ptr_eq(c,&original[p])));
        }
        assert!(accepted>=4 && two_regions>=1 && safe_regions>=3 && denied>=1 && sources>safe_regions,
            "accepted={accepted}, pair={two_regions}, safe={safe_regions}, denied={denied}, sources={sources}");
        println!("SPRING_REGION_BATCH_OK pairs={two_regions} regions={accepted} safe={safe_regions} vetoed_pairs={denied} safe_sources={sources} safe_writes={wet} intact_ring_chunks={border}");
    }
}
