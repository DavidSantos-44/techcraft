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

// Outro par da mesma seed: a dupla de estresse tem uma queda quase
// inteira fora da linha de visão. Esta tem duas colunas e piso seco
// entre as duas posições, sem editar rocha para abrir a vista.
const VIEW_SOURCES: [IVec3; 2] = [IVec3::new(14, 37, 113), IVec3::new(14, 37, 116)];

fn own_column(site: Mouth, proof: &SpringProof) -> Vec<(i32, i32, i32, u16)> {
    proof.writes.iter().filter_map(|&(x, y, z, before, after)| {
        (before == AIR && is_water(after) && x == site.outlet.x
            && z == site.outlet.z && y <= site.outlet.y).then_some((x, y, z, after.0))
    }).collect()
}

fn framed_fall(world: &World, view: View, column: &[(i32, i32, i32, u16)]) -> usize {
    let eye = Player::new(view.feet).eye();
    let axis = (view.target - eye).normalized();
    // Cone de 30°: margem dentro da abertura padrão, sem depender
    // do aspecto da janela ou contar pontos fora do quadro.
    column.iter().filter(|&&(x,y,z,_)| {
        let p = IVec3::new(x,y,z);
        let sight = center(p) - eye;
        let dir = sight.normalized();
        axis.dot(dir) >= 30_f32.to_radians().cos()
            && water_flow_direction(world,p).y < -1e-6
            && raycast_solid(world,eye,dir,sight.length()).is_none()
    }).count()
}

fn paired_views(world: &World, proof: &SpringProof) -> Result<Vec<View>, &'static str> {
    proof.sites.iter().map(|&site| {
        let column = own_column(site, proof);
        let view = spring_view(world, site, &column).ok_or("queda da própria boca não visível")?;
        let framed = framed_fall(world, view, &column);
        if framed < 3 { return Err("menos de três pontos da queda dentro da câmera"); }
        Ok(View {clear: framed, ..view})
    }).collect()
}

fn walk_between(world: &World, views: &[View]) -> Result<usize, &'static str> {
    let [a, b] = views else { return Err("esperadas duas vistas") };
    let mut player = Player::new(a.feet);
    for t in 0..80 {
        let delta = b.feet - player.pos;
        let wish = Vec3::new(delta.x, 0., delta.z);
        player.update(world, wish * 4., t >= 2 && wish.length() > 0.3, false, 0.05);
        if player.in_water || player.head_in_water || player.in_lava {
            return Err("travessia encostou no fluido");
        }
        if (player.pos - b.feet).length() < 0.15 && player.on_ground { return Ok(t + 1); }
    }
    Err("o salto pelo piso seco não alcançou a segunda vista")
}

pub(super) fn make_view_scene(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if root.exists() { return Err("a bancada precisa de uma pasta nova".into()); }
    let base = fixture();
    let plan = plan_pair(SEED, OWNER, base.clone(), VIEW_SOURCES)
        .map_err(|e| format!("{e:?}"))?;
    let mut cache: HashMap<_, _> = base.iter().map(|c| (c.pos, Arc::clone(c))).collect();
    let changed = plan.apply(SEED, &mut cache).map_err(|e| format!("{e:?}"))?;
    let prepared: Vec<_> = base.iter().map(|c| Arc::clone(&cache[&c.pos])).collect();
    let mut world = loaded(SEED, &prepared, 0);
    let views = paired_views(&world, &plan.proof)?;
    let ticks = walk_between(&world, &views)?;
    for v in &views {
        world.set_block_quiet(v.floor, GLOWSTONE);
        world.relight_area(ChunkPos::from_world(v.floor.x,v.floor.z));
    }
    let expected: Vec<_> = prepared.iter().map(|c| world.chunk(c.pos).unwrap().clone()).collect();
    std::fs::create_dir(root)?;
    let entry = create_world_entry(&root.join("mundos"), "QA Duas Nascentes", SEED, GameMode::Creative.name())?;
    let mut survival = SurvivalState::new();
    survival.mode = GameMode::Creative;
    let v = views[0];
    let player = PlayerSave::new(v.feet, v.yaw, v.pitch, v.feet, survival);
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let opened = load_game(&entry.save_path)?;
    if opened.player != Some(player) { return Err("save não preservou a câmera".into()); }
    let mut reopened = opened.world;
    for c in &base {
        if !reopened.contains_chunk(c.pos) { reopened.insert_generated_chunk(c.as_ref().clone()); }
    }
    let mut fluid = FluidSystem::new();
    for c in &expected {
        fluid.notify_primed_chunk_border(&reopened, c.pos);
        fluid.notify_reopened_chunk_interior(&reopened, c.pos);
    }
    for _ in 0..STEPS { fluid.tick(&mut reopened, 0.05); }
    if !expected.iter().all(|c| c.blocks() == reopened.chunk(c.pos).unwrap().blocks()) {
        return Err("a reabertura alterou blocos do halo".into());
    }
    if !plan.proof.writes.iter().all(|&(x,y,z,_,after)| reopened.get_block(IVec3::new(x,y,z)) == after) {
        return Err("a iluminação ou reabertura alterou a prova das duas fontes".into());
    }
    if walk_between(&reopened, &views)? != ticks
        || !views.iter().zip(&plan.proof.sites).all(|(&v, &site)|
            reopened.get_light(v.floor).1 > 0
            && framed_fall(&reopened, v, &own_column(site, &plan.proof)) == v.clear) {
        return Err("a reabertura mudou a rota ou as duas vistas".into());
    }
    println!("SPRING_PAIR_VIEW_SCENE_OK seed={SEED} visible={},{} writes={} chunks={changed} walk_ticks={ticks} reopen_ticks={STEPS}",
        views[0].clear, views[1].clear, plan.proof.writes.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malha_da_dupla_nao_emite_triangulos_suspensos() {
        use jogo_voxel::{block::BlockRegistry, meshing::{mesh_snapshot_sections, ChunkSnapshot},texture::TILE_WATER};
        let base = fixture();
        let plan = plan_pair(SEED, OWNER, base.clone(), VIEW_SOURCES).unwrap();
        let mut cache=base.iter().map(|c|(c.pos,Arc::clone(c))).collect();
        plan.apply(SEED,&mut cache).unwrap();
        let chunks:Vec<_>=base.iter().map(|c|Arc::clone(&cache[&c.pos])).collect();
        let mut world=loaded(SEED,&chunks,0);
        let waters:HashSet<_>=plan.proof.writes.iter().map(|&(x,y,z,_,_)| IVec3::new(x,y,z)).collect();
        let by_chunk:HashSet<_>=waters.iter().map(|p|ChunkPos::from_world(p.x,p.z)).collect();
        let registry=BlockRegistry::new();
        let mut tris=0;
        let mut witnesses=HashMap::<IVec3,usize>::new();
        let mut unsupported=Vec::new();
        for pos in by_chunk {
            let c=world.chunk(pos).unwrap();
            let snap=ChunkSnapshot::capture_tinted_resident(c,
                |p|world.get_block(p),|p|world.get_light(p),Some(SEED),|p|world.is_resident(p));
            for m in mesh_snapshot_sections(&snap,&registry) {
                for tri in m.transparent_indices.chunks_exact(3) {
                    let [a,b,c]=[tri[0],tri[1],tri[2]].map(|i|&m.transparent_vertices[i as usize]);
                    if (a.tile & 0xffff) != u32::from(TILE_WATER) {continue;}
                    let as_v = |[x,y,z]: [f32; 3]| Vec3::new(x,y,z);
                    let n=as_v(a.normal);
                    let centroid=(as_v(a.position)+as_v(b.position)+as_v(c.position))*(1./3.);
                    if !(12.0..20.).contains(&centroid.x) || !(16.0..39.).contains(&centroid.y) ||
                       !(108.0..122.).contains(&centroid.z) {continue;}
                    // Sonda geométrica: um ponto imediatamente atrás da
                    // face precisa pertencer à água, não a ar ou rocha.
                    let inner=(centroid-n*0.002).block_pos();
                    if !is_water(world.get_block(inner)) {
                        unsupported.push((centroid,n,inner,world.get_block(inner)));
                    }
                    if waters.contains(&inner) {
                        let area = (as_v(b.position)-as_v(a.position))
                            .cross(as_v(c.position)-as_v(a.position)).length();
                        assert!(area > 1e-6, "triângulo degenerado em {inner:?}");
                        *witnesses.entry(inner).or_default() += 1;
                        tris+=1;
                    }
                }
            }
        }
        assert_eq!(tris,270);
        assert!(unsupported.is_empty(), "triângulos sem apoio: {unsupported:?}");
        // Controle negativo: uma malha antiga, após remover uma célula
        // que gerou faces, deve ser denunciada mesmo se o halo ficar.
        let sample = witnesses.keys().min_by_key(|p|(p.x,p.y,p.z)).copied().unwrap();
        world.set_block_quiet(sample,AIR);
        let invalid = witnesses.iter().filter_map(|(p,n)|
            (!is_water(world.get_block(*p))).then_some(*n)).sum::<usize>();
        assert_eq!(invalid,witnesses[&sample]);
        assert!(invalid > 0);
        println!("SPRING_PAIR_MESH_OK seed={SEED} triangles={tris} unsupported=0 negative={invalid}");
    }

    #[test]
    fn par_cenario_tem_duas_vistas_e_salto_seco_apos_reabrir() {
        let root = std::env::temp_dir().join(format!("techcraft-nascentes-vistas-{}",std::process::id()));
        make_view_scene(&root).unwrap();
        assert!(make_view_scene(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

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
    fn dupla_drena_com_balde_sem_alterar_o_aquifero() {
        use jogo_voxel::{
            bucket::{use_selected, BucketAction},
            item::{Inventory, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_WATER_BUCKET},
        };
        let base = fixture();
        let registry = ItemRegistry::new();
        let dir = std::env::temp_dir().join(format!("techcraft-spring-bucket-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("descartavel.dvxl");
        for sources in [SOURCES, VIEW_SOURCES] {
            let plan = plan_pair(SEED, OWNER, base.clone(), sources).unwrap();
            let mut cache: HashMap<_,_> = base.iter().map(|c| (c.pos, Arc::clone(c))).collect();
            plan.apply(SEED, &mut cache).unwrap();
            let prepared: Vec<_> = base.iter().map(|c| Arc::clone(&cache[&c.pos])).collect();
            let mut baseline = HashMap::new();
            for reopen in [false, true] {
                for order in [sources, [sources[1], sources[0]]] {
                    let mut world = loaded(SEED, &prepared, 0);
                    let mut fluid = FluidSystem::new();
                    for c in &prepared {
                        fluid.notify_primed_chunk_border(&world, c.pos);
                        fluid.notify_reopened_chunk_interior(&world, c.pos);
                    }
                    let mut inventory = Inventory::new();
                    let [first, last] = order;
                    let mut once_wet = 0;
                    let mut ticks = [0, 0];
                    for (i, pos) in order.into_iter().enumerate() {
                        inventory.selected = i;
                        inventory.slots[i] = Some(ItemStack::new(&registry, ITEM_BUCKET, 1));
                        let result = use_selected(&mut world, &mut inventory, &registry,
                            GameMode::Survival, BucketAction::Collect(pos)).expect("fonte alcançável");
                        assert_eq!(result.changed, Some(pos));
                        assert_eq!(result.overflow, None);
                        assert_eq!(world.get_block(pos), AIR);
                        fluid.notify(pos);
                        let mut last_change = 0;
                        let mut reopen_changed = false;
                        for tick in 1..=STEPS {
                            if reopen && tick == 21 {
                                assert!(fluid.pending() > 0, "precisa salvar enquanto a coluna ainda escoa");
                                let mut state = SurvivalState::new();
                                state.inventory = inventory.clone();
                                let player = PlayerSave::new(Vec3::new(17.5, 38., 115.5), 0., 0., Vec3::new(17.5, 38., 115.5), state);
                                save_game(&world, &player, &HashMap::new(), &path).unwrap();
                                let restored = load_game(&path).unwrap();
                                let player = restored.player.unwrap();
                                assert!(player.survival.inventory.slots == inventory.slots);
                                inventory = player.survival.inventory;
                                world = restored.world;
                                let missing: Vec<_> = base.iter().filter(|chunk| world.chunk(chunk.pos).is_none())
                                    .map(|chunk| chunk.as_ref().clone()).collect();
                                world.insert_chunks_batch(missing);
                                fluid = FluidSystem::new();
                                for chunk in &base {
                                    fluid.notify_primed_chunk_border(&world, chunk.pos);
                                    fluid.notify_reopened_chunk_interior(&world, chunk.pos);
                                }
                                reopen_changed = true;
                            }
                            let changed = fluid.tick(&mut world, 0.05);
                            if !changed.is_empty() { last_change = tick; }
                            for changed in changed {
                                let before = halo_block(&base, OWNER, changed).expect("fora do halo");
                                assert!(before == AIR || sources.contains(&changed),
                                    "balde mudou o aquífero ou rocha em {changed:?}");
                                if is_water(world.get_block(changed)) {
                                    assert!(halo_block(&prepared, OWNER, changed).is_some_and(is_water),
                                        "retirar fonte molhou uma zona que antes era seca em {changed:?}");
                                }
                            }
                        }
                        assert_eq!(reopen_changed, reopen);
                        assert_eq!(world.get_block(first), AIR);
                        assert_eq!(world.get_block(last), if i == 0 { WATER } else { AIR });
                        if i == 0 {
                            once_wet = prepared.iter().map(|chunk| {
                                let initial = base.iter().find(|original| original.pos == chunk.pos).unwrap();
                                initial.blocks().iter().zip(world.chunk(chunk.pos).unwrap().blocks())
                                    .filter(|(a,b)| **a == AIR && is_water(**b)).count()
                            }).sum();
                            assert!(once_wet > 0);
                        }
                        ticks[i] = last_change;
                    }
                    assert_eq!(inventory.count_item(ITEM_WATER_BUCKET), 2);
                    let mut different = 0;
                    for original in &base {
                        let (ox, oz) = original.pos.origin();
                        let live = world.chunk(original.pos).unwrap();
                        for (index, (&a, &b)) in original.blocks().iter().zip(live.blocks()).enumerate() {
                            let (x,y,z) = (index as i32 % 16, index as i32 / 256, (index as i32 / 16) % 16);
                            let p = IVec3::new(ox+x, y, oz+z);
                            let expected = if sources.contains(&p) { AIR } else { a };
                            if b != expected {
                                different += 1;
                            }
                        }
                    }
                    assert_eq!(different, 0, "sobrou água fora das duas bocas: {order:?}");
                    if reopen {
                        assert_eq!(baseline.get(&order), Some(&(once_wet, ticks)),
                            "reabrir durante o escoamento alterou volume ou cadência da drenagem");
                    } else {
                        baseline.insert(order, (once_wet, ticks));
                    }
                    println!("SPRING_PAIR_BUCKET_OK reopen={reopen} first={first:?} last={last:?} wet_with_one={once_wet} drain_ticks={ticks:?}");
                }
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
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
