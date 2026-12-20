//! Nascentes próximas só podem ser provadas juntas. Nada chama este
//! protótipo a partir de render, streaming ou geração normal.
use super::*;

const SEED:u64=23;
const OWNER:ChunkPos=ChunkPos{x:0,z:7};
const SOURCES:[IVec3;2]=[IVec3::new(17,28,107),IVec3::new(14,37,113)];

#[derive(Debug, PartialEq, Eq)]
enum PairError { Halo(ProofError), Duplicate, Geometry, Veto(SiteVeto) }

fn plan_pair(seed:u64,owner:ChunkPos,mut base:Vec<Arc<Chunk>>,mut positions:[IVec3;2])
    -> Result<SpringPlan,PairError>
{
    sort_validated_halo(owner,&mut base).map_err(PairError::Halo)?;
    positions.sort_unstable_by_key(|p|(p.x,p.y,p.z));
    if positions[0]==positions[1] {return Err(PairError::Duplicate);}
    // Uma das origens não pode consumir o suporte que torna a outra válida.
    let [a,b]=positions;
    if u64::from(a.x.abs_diff(b.x))+u64::from(a.y.abs_diff(b.y))+u64::from(a.z.abs_diff(b.z))==1 {
        return Err(PairError::Geometry);
    }
    std::thread::spawn(move || {
        let mut sites=Vec::with_capacity(2);
        for p in positions {
            if !(17..60).contains(&p.y)
                || owner.x.abs_diff(p.x.div_euclid(CHUNK_SIZE))>=2
                || owner.z.abs_diff(p.z.div_euclid(CHUNK_SIZE))>=2
                || p.y>=terrain_height(seed,p.x,p.z)-12 {
                return Err(PairError::Geometry);
            }
            let site=candidate(|q|halo_block(&base,owner,q),p).ok_or(PairError::Geometry)?;
            sites.push(site);
        }
        let (proof,solved)=evaluate_group(seed,owner,&base,&sites,0,sites.len()).map_err(PairError::Veto)?;
        Ok(pack_plan(seed,base,proof,&solved))
    }).join().map_err(|_|PairError::Halo(ProofError::WorkerPanicked))?
}

fn fixture()->Vec<Arc<Chunk>> {
    chunks_at(SEED,OWNER).into_iter().map(Arc::new).collect()
}

fn after_insert(cache:&HashMap<ChunkPos,Arc<Chunk>>,base:&[Arc<Chunk>])->bool {
    let prepared:Vec<_>=base.iter().map(|c|Arc::clone(&cache[&c.pos])).collect();
    let mut world=loaded(SEED,&prepared,1);
    let mut fluid=FluidSystem::new();
    for c in prepared.iter().rev() {
        fluid.notify_primed_chunk_border(&world,c.pos);
        fluid.notify_reopened_chunk_interior(&world,c.pos);
    }
    for _ in 0..STEPS {fluid.tick(&mut world,0.05);}
    prepared.iter().all(|c|world.chunk(c.pos).unwrap().blocks()==c.blocks())
}

pub(super) fn run()->Result<(),Box<dyn std::error::Error>> {
    let base=fixture();
    let mut cache=base.iter().map(|c|(c.pos,Arc::clone(c))).collect();
    let plan=plan_pair(SEED,OWNER,base.clone(),SOURCES).map_err(|e|format!("{e:?}"))?;
    let changed=plan.apply(SEED,&mut cache).map_err(|e|format!("{e:?}"))?;
    if !after_insert(&cache,&base) {return Err("a reinserção modificou a água preparada".into());}
    println!("SPRING_PAIR_QA seed={SEED} writes={} chunks={changed} ticks={}",plan.proof.writes.len(),plan.proof.ticks);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transacao_dupla_corresponde_ao_solver_conjunto_em_tres_ordens() {
        let base=fixture();
        let plan=plan_pair(SEED,OWNER,base.clone(),SOURCES).unwrap();
        let mut reordered=base.clone();
        reordered.reverse();
        let flipped=plan_pair(SEED,OWNER,reordered,[SOURCES[1],SOURCES[0]]).unwrap();
        assert_eq!(plan.proof,flipped.proof);
        let mut cache=base.iter().map(|c|(c.pos,Arc::clone(c))).collect();
        let changed=plan.apply(SEED,&mut cache).unwrap();
        assert_eq!(plan.proof.writes.len(),69);
        let mut count=0;
        for order in 0..3 {
            let read=|p|halo_block(&base,OWNER,p);
            let (world,obs,_)=settle_sites(SEED,&base,read,&plan.proof.sites,order,false);
            assert!(!obs.spilled);
            assert!(base.iter().all(|c|cache[&c.pos].blocks()==world.chunk(c.pos).unwrap().blocks()));
            count+=1;
        }
        assert!(after_insert(&cache,&base));
        let before:Vec<_>=base.iter().map(|c|Arc::clone(&cache[&c.pos])).collect();
        assert!(matches!(plan.apply(SEED,&mut cache),Err(ApplyError::Stale(_))));
        assert!(before.iter().all(|c|Arc::ptr_eq(&cache[&c.pos],c)));
        println!("SPRING_PAIR_COMMIT_OK seed={SEED} orders={count} writes=69 chunks={changed} reopen_ticks={STEPS}");
    }

    #[test]
    fn par_salva_os_chunks_editados_e_reabre_sem_mudar_niveis() {
        let root=std::env::temp_dir().join(format!("techcraft-par-nascente-{}",std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path=root.join("par.dvxl");
        let base=fixture();
        let plan=plan_pair(SEED,OWNER,base.clone(),SOURCES).unwrap();
        let mut cache=base.iter().map(|c|(c.pos,Arc::clone(c))).collect();
        let changed=plan.apply(SEED,&mut cache).unwrap();
        let prepared:Vec<_>=base.iter().map(|c|Arc::clone(&cache[&c.pos])).collect();
        let world=loaded(SEED,&prepared,0);
        jogo_voxel::save::save_world(&world,&path).unwrap();
        let mut reopened=jogo_voxel::save::load_world(&path).unwrap();
        assert_eq!(reopened.chunk_count(),changed);
        for c in &base {
            if !reopened.contains_chunk(c.pos) {reopened.insert_generated_chunk(c.as_ref().clone());}
        }
        assert!(prepared.iter().all(|c|c.blocks()==reopened.chunk(c.pos).unwrap().blocks()));
        let mut fluid=FluidSystem::new();
        for c in &base {
            fluid.notify_primed_chunk_border(&reopened,c.pos);
            fluid.notify_reopened_chunk_interior(&reopened,c.pos);
        }
        for _ in 0..STEPS {fluid.tick(&mut reopened,0.05);}
        assert!(prepared.iter().all(|c|c.blocks()==reopened.chunk(c.pos).unwrap().blocks()));
        println!("SPRING_PAIR_SAVE_OK seed={SEED} chunks={changed} writes={} reopen_ticks={STEPS}",plan.proof.writes.len());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn par_no_streamer_preserva_niveis_na_ida_e_na_volta() {
        use jogo_voxel::streaming::{ChunkStreamer, StreamConfig};
        let base = fixture();
        let plan = plan_pair(SEED, OWNER, base.clone(), SOURCES).unwrap();
        let mut cache: HashMap<_, _> = base.iter().map(|c| (c.pos, Arc::clone(c))).collect();
        let edited = plan.apply(SEED, &mut cache).unwrap();
        let prepared: Vec<_> = base.iter().map(|c| Arc::clone(&cache[&c.pos])).collect();
        let mut world = loaded(SEED, &prepared, 0);
        let mut fluid = FluidSystem::new();
        let mut streamer = ChunkStreamer::new(StreamConfig {radius:2, unload_margin:1, load_budget:4});
        for pos in streamer.prime(&mut world, OWNER, 2) {
            fluid.notify_primed_chunk_border(&world, pos);
            fluid.notify_reopened_chunk_interior(&world, pos);
        }
        let parked = streamer.plan(&mut world, OWNER.offset(8,0), 0);
        assert_eq!(parked.unloaded.len(), 25);
        for pos in parked.unloaded { fluid.cancel_reopened_chunk_interior(pos); }
        assert_eq!(world.chunk_count(), edited, "chunks editados ficam residentes");
        assert_eq!(streamer.active_count(), 0);
        let mut changes = 0;
        for _ in 0..40 { changes += fluid.tick(&mut world, 0.05).len(); }
        let mut inserted = 0;
        let mut reactivated = 0;
        for _ in 0..25 {
            let mut frame = streamer.plan(&mut world, OWNER, 4);
            reactivated += frame.loaded.len();
            for pos in frame.loaded {
                if fluid.notify_reopened_chunk_interior(&world, pos) {
                    fluid.notify_primed_chunk_border(&world, pos);
                }
            }
            frame.load_requests.reverse(); // o worker não tem ordem prometida
            for pos in frame.load_requests {
                assert!(streamer.complete_load(pos));
                assert!(world.insert_generated_chunk(generate_chunk(SEED, pos)));
                fluid.notify_chunk_border(&world, pos);
                inserted += 1;
            }
            for _ in 0..5 { changes += fluid.tick(&mut world, 0.05).len(); }
            if streamer.pending_count() == 0 { break; }
        }
        assert_eq!(inserted + edited, 25);
        assert_eq!(reactivated, edited);
        assert_eq!(streamer.active_count(), 25);
        for _ in 0..STEPS { changes += fluid.tick(&mut world, 0.05).len(); }
        let diff: usize = prepared.iter().map(|c| c.blocks().iter()
            .zip(world.chunk(c.pos).unwrap().blocks()).filter(|(a,b)| a != b).count()).sum();
        assert_eq!(diff, 0, "diferença final no retorno real ({changes} notificações)");
        assert_eq!(changes, 0, "alterações transitórias também seriam visíveis");
        println!("SPRING_PAIR_STREAMER_OK seed={SEED} inserted={inserted} resident={reactivated} writes={} ticks={STEPS}",
            plan.proof.writes.len());
    }

    #[test]
    fn par_retorna_por_bordas_assincronas_sem_alagar_a_caverna() {
        let base = fixture();
        let plan = plan_pair(SEED, OWNER, base.clone(), SOURCES).unwrap();
        let mut cache: HashMap<_, _> = base.iter().map(|c| (c.pos, Arc::clone(c))).collect();
        assert_eq!(plan.apply(SEED, &mut cache).unwrap(), 4);
        let prepared: Vec<_> = base.iter().map(|c| Arc::clone(&cache[&c.pos])).collect();
        let mut edited: Vec<_> = plan.proof.writes.iter()
            .map(|&(x, _, z, _, _)| ChunkPos::from_world(x, z)).collect();
        edited.sort_by_key(|p| (p.x, p.z));
        edited.dedup();

        // Estresse extra para um eventual carregador de saves parciais.
        // O streamer atual não descarta chunks editados: este teste
        // força a ausência física deles, diferente da viagem normal.
        let mut cuts = edited.iter().map(|p| vec![*p]).collect::<Vec<_>>();
        cuts.push(edited[..2].to_vec());
        cuts.push(edited[2..].iter().rev().copied().collect());
        let mut changes = 0;
        let mut newly_wet = HashSet::new();
        let mut observe = |world: &mut World, fluid: &mut FluidSystem, ticks| {
            for _ in 0..ticks {
                for p in fluid.tick(world, 0.05) {
                    changes += 1;
                    let at = ChunkPos::from_world(p.x,p.z);
                    let old = cache[&at].get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE));
                    if !is_water(old) && is_water(world.get_block(p)) {
                        newly_wet.insert((p.x,p.y,p.z));
                    }
                }
            }
        };
        for cut in &cuts {
            let mut world = loaded(SEED, &prepared, 0);
            let mut fluid = FluidSystem::new();
            for c in &prepared {
                fluid.notify_primed_chunk_border(&world, c.pos);
                fluid.notify_reopened_chunk_interior(&world, c.pos);
            }
            let parked: Vec<_> = cut.iter().map(|&at| {
                fluid.cancel_reopened_chunk_interior(at);
                world.remove_chunk(at).unwrap()
            }).collect();

            // Não injeta notificações de edição explícita: o jogador
            // só saiu e voltou, não abriu nenhuma boca nova.
            observe(&mut world, &mut fluid, 40);
            for chunk in parked {
                let at = chunk.pos;
                world.insert_chunk(chunk);
                fluid.notify_chunk_border(&world, at);
                fluid.notify_reopened_chunk_interior(&world, at);
                observe(&mut world, &mut fluid, 20);
            }
            observe(&mut world, &mut fluid, STEPS);
            let diff: usize = prepared.iter().map(|c| c.blocks().iter()
                .zip(world.chunk(c.pos).unwrap().blocks()).filter(|(a,b)| a != b).count()).sum();
            assert_eq!(diff, 0, "diferença final após descarregar {cut:?}");
        }
        assert!(newly_wet.is_empty(), "novas células molhadas durante retorno: {}", newly_wet.len());
        println!("SPRING_PAIR_ASYNC_OK seed={SEED} cuts={} writes={} ticks={STEPS} transients={changes}",
            cuts.len(), plan.proof.writes.len());
    }

    #[test]
    fn transacao_dupla_recusa_origem_repetida_ou_invalida() {
        let base=fixture();
        assert!(matches!(plan_pair(SEED,OWNER,base.clone(),[SOURCES[0];2]),Err(PairError::Duplicate)));
        assert!(matches!(plan_pair(SEED,OWNER,base.clone(),[SOURCES[0],SOURCES[0]+UP]),Err(PairError::Geometry)));
        assert!(matches!(plan_pair(SEED,OWNER,base.clone(),[SOURCES[0],IVec3::new(47,40,113)]),Err(PairError::Geometry)));
        assert!(matches!(plan_pair(SEED,OWNER,base,[SOURCES[0],IVec3::new(14,-1,113)]),Err(PairError::Geometry)));
    }
}
