//! Sonda de QA: uma nascente da parede não é uma fonte de aquífero
//! acordada pelo streaming. Nenhum gerador ou save normal chama esta sonda.
use jogo_voxel::{
    block::{is_water, BlockId, AIR, DEEPSLATE, DIRT, GLOWSTONE, SNOW_BLOCK, STONE, WATER},
    chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    fluid::{water_flow_direction, FluidSystem},
    generation::{generate_chunk, terrain_height},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast_solid,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{borrow::Borrow, collections::{HashMap,HashSet},path::Path,sync::Arc};

#[path = "nascente/amostragem.rs"]
mod amostragem;
#[path = "nascente/par.rs"]
mod par;
#[cfg(feature = "qa-spring-probe")]
#[path = "nascente/regioes.rs"]
mod regioes;

include!("../src/spring_proof_shared.rs");

fn scan(seed:u64)->Option<(ChunkPos,Mouth,Observation)> {
    for (x,z) in SAMPLES {
        let center=ChunkPos::from_world(x,z);
        let chunks=chunks_at(seed,center);
        let initial=loaded(seed,&chunks,0);
        for site in volumes(&initial,seed,center).into_iter().take(64) {
            let obs=measure(seed,&chunks,&initial,site,0);
            if !obs.spilled && obs.falling>=2 && obs.wet.len() <= WET_BUDGET {
                assert_eq!(obs,measure(seed,&chunks,&initial,site,1));
                assert_eq!(obs,measure(seed,&chunks,&initial,site,2));
                return Some((center,site,obs));
            }
        }
    }
    None
}

#[derive(Clone, Copy)]
struct View { floor:IVec3, feet:Vec3, target:Vec3, yaw:f32, pitch:f32, clear:usize }

fn center(p: IVec3) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5,p.y as f32 + 0.5,p.z as f32 + 0.5)
}

fn spring_view(w:&World, mouth:Mouth, wet:&[(i32,i32,i32,u16)]) -> Option<View> {
    find_spring_view(w, mouth, wet, false)
}

fn find_spring_view(w:&World, mouth:Mouth, wet:&[(i32,i32,i32,u16)], framed: bool) -> Option<View> {
    let falls:Vec<_>=wet.iter().filter_map(|&(x,y,z,_)| {
        let p=IVec3::new(x,y,z);
        (water_flow_direction(w,p).y < -1e-6).then(||center(p))
    }).collect();
    let mut best:Option<View>=None;
    for dy in -13..=2 { for dz in -9..=9 { for dx in -9..=9 {
        let p=mouth.outlet+IVec3::new(dx,dy,dz);
        if !w.is_resident(p) || w.get_block(p)!=AIR || w.get_block(p+UP)!=AIR
            || !matches!(w.get_block(p+DOWN),STONE | DEEPSLATE) { continue; }
        let feet=center(p)-Vec3::new(0.,0.5,0.);
        let eye=Player::new(feet).eye();
        let visible:Vec<_>=falls.iter().filter(|&&point| {
            let v=point-eye;
            (2.5..=10.).contains(&v.length()) && raycast_solid(w,eye,v.normalized(),v.length()).is_none()
        }).collect();
        if visible.len()<3 || best.is_some_and(|v|v.clear>=visible.len()) { continue; }
        if framed {
            // Linhas livres fora da direção do olhar não valem.
            // Mirar uma célula real evita o ponto médio entre duas quedas.
            for &&target in &visible {
                let v = target - eye;
                let aim = v.normalized();
                let mut count = 0;
                let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
                for &&point in &visible {
                    let ray = point - eye;
                    if ray.length() < 10.0 && ray.normalized().dot(aim) > 0.92 {
                        count += 1;
                        low = low.min(point.y);
                        high = high.max(point.y);
                    }
                }
                if count < 3 || high - low < 2.0 || best.is_some_and(|view| view.clear >= count) {
                    continue;
                }
                best = Some(View {
                    floor: p + DOWN, feet, target,
                    yaw: (-v.x).atan2(-v.z), pitch: v.y.atan2(v.x.hypot(v.z)), clear: count,
                });
            }
            continue;
        }
        let bottom=visible.iter().min_by(|a,b|a.y.total_cmp(&b.y)).unwrap();
        let top=visible.iter().max_by(|a,b|a.y.total_cmp(&b.y)).unwrap();
        if top.y-bottom.y<2. { continue; }
        let target=(**bottom+**top)*0.5;
        let v=target-eye;
        if raycast_solid(w,eye,v.normalized(),v.length()).is_some() { continue; }
        best=Some(View {floor:p+DOWN,feet,target,yaw:(-v.x).atan2(-v.z),pitch:v.y.atan2(v.x.hypot(v.z)),clear:visible.len()});
    }}}
    best
}

fn water_slice(w:&World, mouth:Mouth) -> Vec<BlockId> {
    let p=mouth.origin;
    (p.y-16..=p.y+3).flat_map(|y|
        (p.z-12..=p.z+12).flat_map(move |z|
            (p.x-12..=p.x+12).map(move |x|w.get_block(IVec3::new(x,y,z)))
        )
    ).collect()
}

fn persist_scene(root:&Path, world:World, chunks:Vec<Chunk>, site:Mouth, view:View, wet:usize)
    -> Result<(),Box<dyn std::error::Error>>
{
    persist_named_scene(root,"QA Nascente Subterranea",world,chunks,site,view,wet)
}

fn persist_named_scene(root:&Path, name:&str, mut world:World, chunks:Vec<Chunk>, site:Mouth, view:View, wet:usize)
    -> Result<(),Box<dyn std::error::Error>>
{
    let seed=world.seed;
    // Uma luz de QA no piso seco, sem cavar, fechar ou adicionar água.
    world.set_block_quiet(view.floor,GLOWSTONE);
    world.relight_area(ChunkPos::from_world(view.floor.x,view.floor.z));
    let before=water_slice(&world,site);
    let original_light=world.get_light(view.floor).1;
    assert!(original_light>0);
    std::fs::create_dir(root)?;
    let entry=create_world_entry(&root.join("mundos"),name,seed,GameMode::Creative.name())?;
    let mut survival=SurvivalState::new();
    survival.mode=GameMode::Creative;
    let player=PlayerSave::new(view.feet,view.yaw,view.pitch,view.feet,survival);
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let saved=load_game(&entry.save_path)?;
    assert_eq!(saved.player,Some(player));
    let mut reopened=saved.world;
    let edited=reopened.chunk_count();
    assert!((1..=9).contains(&edited));
    for chunk in chunks {
        if !reopened.contains_chunk(chunk.pos) { reopened.insert_generated_chunk(chunk); }
    }
    assert!(before==water_slice(&reopened,site),"a janela mudou ao carregar");
    let opened=reopened.chunk_positions();
    let mut fluids=FluidSystem::new();
    for pos in opened {
        fluids.notify_primed_chunk_border(&reopened,pos);
        fluids.notify_reopened_chunk_interior(&reopened,pos);
    }
    for _ in 0..STEPS { fluids.tick(&mut reopened,0.05); }
    assert!(before==water_slice(&reopened,site),"reabrir não pode expandir ou parar a nascente");
    assert_eq!(reopened.get_light(view.floor).1,original_light);
    let eye=Player::new(view.feet).eye();
    assert!(raycast_solid(&reopened,eye,(view.target-eye).normalized(),(view.target-eye).length()).is_none());
    println!("SPRING_SCENE_OK seed={seed} camera={:?} source={:?} visible={} wet={} chunks={edited} ticks={STEPS}",
        view.feet,site.origin,view.clear,wet);
    Ok(())
}

fn make_scene(root:&Path) -> Result<(),Box<dyn std::error::Error>> {
    if root.exists() { return Err("a bancada precisa de uma pasta nova".into()); }
    for (seed,c,p) in [
        (7,ChunkPos::new(10,3),IVec3::new(161,29,70)),
        (5,ChunkPos::new(16,5),IVec3::new(253,30,72)),
    ] {
        let chunks=chunks_at(seed,c);
        let initial=loaded(seed,&chunks,0);
        let site=volumes(&initial,seed,c).into_iter().find(|candidate|candidate.origin==p).unwrap();
        let (world,observed,_)=settle(seed,&chunks,&initial,site,0,false);
        if observed.spilled || observed.falling<2 || observed.wet.len()>WET_BUDGET { continue; }
        let Some(view)=spring_view(&world,site,&observed.wet) else { continue; };
        return persist_scene(root,world,chunks,site,view,observed.wet.len());
    }
    Err("nenhuma câmera seca vê a queda natural da bancada".into())
}

fn make_scene_staged(root:&Path) -> Result<(),Box<dyn std::error::Error>> {
    if root.exists() { return Err("a bancada precisa de uma pasta nova".into()); }
    let seed=7;
    let owner=ChunkPos::new(10,4);
    let original:Vec<_>=chunks_at(seed,owner).into_iter().map(Arc::new).collect();
    let mut cache=original.iter().map(|c|(c.pos,Arc::clone(c))).collect();
    let plan=plan_on_worker(seed,owner,original.clone()).map_err(|e|format!("{e:?}"))?
        .ok_or("nenhuma nascente contida no halo de prova")?;
    let changed=plan.apply(seed,&mut cache).map_err(|e|format!("{e:?}"))?;
    let after:Vec<_>=original.iter().map(|c|Arc::clone(&cache[&c.pos])).collect();
    // A inserção em lote recalcula toda a iluminação antes da câmera;
    // não publicamos os arrays de luz que vieram da prova do solver.
    let world=loaded(seed,&after,0);
    let site=plan.proof.sites[0];
    let wet:Vec<_>=plan.proof.writes.iter().filter_map(|&(x,y,z,before,id)|
        (before==AIR).then_some((x,y,z,id.0))).collect();
    let view=spring_view(&world,site,&wet).ok_or("nenhuma câmera seca vê a queda preparada")?;
    persist_scene(root,world,original.iter().map(|c|c.as_ref().clone()).collect(),site,view,wet.len())?;
    println!("SPRING_STAGED_SCENE_OK seed={seed} changed={changed} wet={}",wet.len());
    Ok(())
}

fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    if let Some(command)=args.next() {
        #[cfg(feature = "qa-spring-probe")]
        if command=="--world-regiao" {
            let path=args.next().ok_or("informe a pasta nova")?;
            if args.next().is_some() { return Err("argumentos a mais".into()); }
            return regioes::make_scene(Path::new(&path));
        }
        #[cfg(feature = "qa-spring-probe")]
        if command == "--world-regiao-anel" {
            let root = args.next().ok_or("informe a pasta nova")?;
            let mut field = |missing| -> Result<String, Box<dyn std::error::Error>> {
                args.next().ok_or(missing)?.into_string().map_err(|_| "campo QA não é texto".into())
            };
            let seed = field("informe a seed")?.parse::<u64>()?;
            let x = field("informe a região X")?.parse::<i32>()?;
            let z = field("informe a região Z")?.parse::<i32>()?;
            if args.next().is_some() { return Err("argumentos a mais".into()); }
            return regioes::make_surrounded_scene(Path::new(&root), seed, x, z);
        }
        if command=="--pair-qa" {
            if args.next().is_some() {return Err("argumentos a mais".into());}
            return par::run();
        }
        if command=="--sample-qa" {
            if args.next().is_some() { return Err("argumentos a mais".into()); }
            amostragem::audit();
            return Ok(());
        }
        if command=="--apply-qa" {
            if args.next().is_some() { return Err("argumentos a mais".into()); }
            let seed=7;
            let owner=ChunkPos::new(10,4);
            let chunks:Vec<_>=chunks_at(seed,owner).into_iter().map(Arc::new).collect();
            let mut target=chunks.iter().map(|c|(c.pos,Arc::clone(c))).collect();
            let plan=plan_on_worker(seed,owner,chunks).map_err(|e|format!("{e:?}"))?
                .ok_or("nenhuma nascente contida no halo de prova")?;
            let applied=plan.apply(seed,&mut target).map_err(|e|format!("{e:?}"))?;
            if plan.apply(seed,&mut target).is_ok() {return Err("proposta repetida foi aplicada".into());}
            println!("SPRING_APPLY_QA seed={seed} applied_chunks={applied} writes={}",plan.proof.writes.len());
            return Ok(());
        }
        if command=="--worker" {
            if args.next().is_some() { return Err("argumentos a mais".into()); }
            for (seed,owner) in [(0,ChunkPos::new(10,3)),(5,ChunkPos::new(15,4)),(7,ChunkPos::new(10,4))] {
                let chunks=chunks_at(seed,owner);
                let start=std::time::Instant::now();
                let proof=prove_on_worker(seed,owner,chunks).map_err(|e|format!("{e:?}"))?;
                println!("SPRING_WORKER_PROBE seed={seed} owner={owner:?} result={:?} worker_us={}",
                    proof.as_ref().map(|p|(p.sites[0].origin,p.writes.len(),p.ticks,p.checked)),start.elapsed().as_micros());
            }
            return Ok(());
        }
        if command!="--world" && command!="--world-staged" && command!="--world-pair" {
            return Err("use --world <pasta nova>, --world-staged <pasta nova>, --world-pair <pasta nova>, --worker, --apply-qa, --sample-qa, --pair-qa ou nenhum argumento".into());
        }
        let path=args.next().ok_or("informe a pasta nova")?;
        if args.next().is_some() { return Err("argumentos a mais".into()); }
        return if command=="--world-staged" {make_scene_staged(Path::new(&path))}
            else if command=="--world-pair" {par::make_view_scene(Path::new(&path))}
            else {make_scene(Path::new(&path))};
    }
    for seed in [0,5,7] {
        match scan(seed) {
            Some((c,m,o)) => println!("SPRING_QA seed={seed} chunk={c:?} origin={:?} outlet={:?} fall={} new_water={} reach={} steps={STEPS}",
                m.origin,m.outlet,o.falling,o.wet.len(),o.max_reach),
            None => println!("SPRING_QA seed={seed} no_bounded_outlet_in_sample"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nascente_em_cena_reabre_sem_regar_a_caverna() {
        let out=std::env::temp_dir().join(format!("techcraft-nascente-cena-{}",std::process::id()));
        make_scene(&out).unwrap();
        assert!(make_scene(&out).is_err());
        std::fs::remove_dir_all(out).unwrap();
    }


    #[test]
    fn bancada_preparada_e_direta_preservam_o_mesmo_save() {
        let root=std::env::temp_dir().join(format!("techcraft-staged-vs-direta-{}",std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let direct=root.join("direta");
        let staged=root.join("preparada");
        make_scene(&direct).unwrap();
        make_scene_staged(&staged).unwrap();
        assert!(make_scene_staged(&staged).is_err());
        let relative=Path::new("mundos/qa-nascente-subterranea/mundo.dvxl");
        let a=std::fs::read(direct.join(relative)).unwrap();
        let b=std::fs::read(staged.join(relative)).unwrap();
        assert!(a==b,"save preparado com tamanho {} difere do direto de {} bytes",b.len(),a.len());
        println!("SPRING_STAGED_EQ_OK save_bytes={}",b.len());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn solver_exato_para_em_fila_vazia_sem_mudar_os_blocos() {
        for (seed,c,origin) in [
            (0,ChunkPos::new(10,3),IVec3::new(170,53,42)),
            (5,ChunkPos::new(16,5),IVec3::new(253,30,72)),
            (7,ChunkPos::new(10,3),IVec3::new(161,29,70)),
        ] {
            let chunks=chunks_at(seed,c);
            let initial=loaded(seed,&chunks,0);
            let site=volumes(&initial,seed,c).into_iter().find(|p|p.origin==origin).unwrap();
            let start=std::time::Instant::now();
            let (full_world,full,_)=settle(seed,&chunks,&initial,site,0,false);
            let full_time=start.elapsed();
            let start=std::time::Instant::now();
            let (early_world,early,ticks)=settle(seed,&chunks,&initial,site,0,true);
            let early_time=start.elapsed();
            assert!(!early.spilled);
            assert_eq!(full,early);
            assert!(water_slice(&full_world,site)==water_slice(&early_world,site));
            assert!(ticks<STEPS/2);
            println!("SPRING_IDLE_OK seed={seed} early_ticks={ticks} full_ticks={STEPS} early_us={} full_us={}",
                early_time.as_micros(),full_time.as_micros());
        }
    }

    #[test]
    fn tres_nascentes_contidas_caem_sem_alterar_lago_ou_depender_da_ordem() {
        let cases = [
            (0, ChunkPos::new(10,3), IVec3::new(170,53,42), 69, 13),
            (5, ChunkPos::new(16,5), IVec3::new(253,30,72), 72, 5),
            (7, ChunkPos::new(10,3), IVec3::new(161,29,70), 38, 10),
        ];
        for (seed,center,origin,wet,falling) in cases {
            let chunks=chunks_at(seed,center);
            let initial=loaded(seed,&chunks,0);
            let site=volumes(&initial,seed,center).into_iter().find(|p|p.origin==origin).unwrap();
            let obs=measure(seed,&chunks,&initial,site,0);
            assert!(!obs.spilled, "{seed}: {obs:?}");
            assert_eq!((obs.wet.len(),obs.falling),(wet,falling));
            assert_eq!(obs,measure(seed,&chunks,&initial,site,1));
            assert_eq!(obs,measure(seed,&chunks,&initial,site,2));
            println!("SPRING_STABLE_OK seed={seed} new_water={wet} falling={falling}");
        }
    }




    fn shared_chunks(seed:u64,owner:ChunkPos)->Vec<Arc<Chunk>> {
        chunks_at(seed,owner).into_iter().map(Arc::new).collect()
    }

    fn staging(chunks:&[Arc<Chunk>])->HashMap<ChunkPos,Arc<Chunk>> {
        chunks.iter().map(|c|(c.pos,Arc::clone(c))).collect()
    }

    fn unchanged_handles(before:&HashMap<ChunkPos,Arc<Chunk>>,after:&HashMap<ChunkPos,Arc<Chunk>>) {
        assert_eq!(before.len(),after.len());
        assert!(before.iter().all(|(p,c)|after.get(p).is_some_and(|actual|Arc::ptr_eq(c,actual))));
    }

    #[test]
    fn plano_recusa_seed_halo_ausente_clone_e_edicao_sem_escrever_metade() {
        let seed=7;
        let owner=ChunkPos::new(10,4);
        let chunks=shared_chunks(seed,owner);
        let plan=plan_on_worker(seed,owner,chunks.clone()).unwrap().unwrap();
        let mut target=staging(&chunks);
        let pristine=target.clone();
        let edge=owner.offset(2,2);
        assert!(!plan.ready.iter().any(|(p,_)|*p==edge));
        assert_eq!(plan.apply(seed+1,&mut target),Err(ApplyError::WrongSeed));
        unchanged_handles(&pristine,&target);
        let last=target.remove(&edge).unwrap();
        let incomplete=target.clone();
        assert_eq!(plan.apply(seed,&mut target),Err(ApplyError::Missing(edge)));
        unchanged_handles(&incomplete,&target);
        target.insert(edge,Arc::new((*last).clone()));
        let cloned=target.clone();
        assert_eq!(plan.apply(seed,&mut target),Err(ApplyError::Stale(edge)));
        unchanged_handles(&cloned,&target);
        target.insert(edge,last);
        let edited=Arc::make_mut(target.get_mut(&edge).unwrap());
        let before=edited.get(0,25,0);
        edited.set(0,25,0,if before==GLOWSTONE { STONE } else { GLOWSTONE });
        let changed=target.clone();
        assert_eq!(plan.apply(seed,&mut target),Err(ApplyError::Stale(edge)));
        unchanged_handles(&changed,&target);
        println!("SPRING_APPLY_REJECT_OK seed={seed} cases=4");
    }

    #[test]
    fn plano_em_tres_seeds_aplica_uma_vez_e_reproduz_o_solver_exato() {
        for (seed,owner,expected_writes) in [
            (0,ChunkPos::new(10,3),63),(5,ChunkPos::new(15,4),73),(7,ChunkPos::new(10,4),39)
        ] {
            let chunks=shared_chunks(seed,owner);
            let mut target=staging(&chunks);
            let mut reversed=chunks.clone();
            reversed.reverse();
            let plan=plan_on_worker(seed,owner,reversed).unwrap().unwrap();
            let elapsed=std::time::Instant::now();
            let replaced=plan.apply(seed,&mut target).unwrap();
            let apply_us=elapsed.elapsed().as_micros();
            assert!(replaced>0 && replaced<=9);
            let after=target.clone();
            assert!(matches!(plan.apply(seed,&mut target),Err(ApplyError::Stale(_))));
            unchanged_handles(&after,&target);
            assert_eq!(plan.proof.writes.len(),expected_writes);

            let (exact,obs,_)=settle_from(seed,&chunks,|p|halo_block(&chunks,owner,p),
                plan.proof.sites[0],0,false);
            assert!(!obs.spilled);
            let mut blocks_changed=0;
            for c in &chunks {
                let actual=target.get(&c.pos).unwrap();
                let expected=exact.chunk(c.pos).unwrap();
                assert!(actual.blocks()==expected.blocks(),"diferença no chunk {:?}",c.pos);
                let diff=c.blocks().iter().zip(actual.blocks()).filter(|(a,b)|a!=b).count();
                assert_eq!(diff==0,Arc::ptr_eq(c,actual));
                blocks_changed+=diff;
            }
            assert_eq!(blocks_changed,expected_writes);
            println!("SPRING_APPLY_OK seed={seed} chunks={replaced} writes={blocks_changed} apply_us={apply_us}");
        }
    }

    #[test]
    fn triagem_sem_world_preserva_toda_a_lista_em_terreno_gerado() {
        let mut with_mouth=0;
        let mut without_mouth=0;
        for (seed,owner) in [
            (0,ChunkPos::new(10,3)),(5,ChunkPos::new(15,4)),(7,ChunkPos::new(10,4)),
            (0,ChunkPos::new(-4,6)),(5,ChunkPos::new(-10,-3)),
            (7,ChunkPos::new(10,-4)),(7,ChunkPos::new(0,0)),(0,ChunkPos::new(-1,-1)),
        ] {
            let chunks=chunks_at(seed,owner);
            let expected=volumes_with_margin(&loaded(seed,&chunks,0),seed,owner,0);
            let found=halo_mouths(&chunks,seed,owner);
            assert_eq!(found,expected,"{seed}, {owner:?}");
            if found.is_empty() {
                without_mouth+=1;
                assert_eq!(prove_on_worker(seed,owner,chunks),Ok(None));
            } else {
                with_mouth+=1;
            }
        }
        assert!(with_mouth>0 && without_mouth>0);
        println!("SPRING_PREFILTER_OK with_mouth={with_mouth} without_mouth={without_mouth}");
    }

    #[test]
    fn triagem_cruza_borda_negativa_sem_confundir_borda_franca_com_ar() {
        let owner=ChunkPos::new(-1,-1);
        let mut chunks:Vec<_>=(-2..=2).flat_map(|dz| (-2..=2).map(move |dx|
            Chunk::new(owner.offset(dx,dz)))).collect();
        let p=IVec3::new(-16,25,-8);
        let open=IVec3::new(-17,25,-8);
        for q in SIDES.into_iter().chain([UP,DOWN]).map(|d|p+d).chain([p]).filter(|&q|q!=open) {
            let pos=ChunkPos::from_world(q.x,q.z);
            let c=chunks.iter_mut().find(|c|c.pos==pos).unwrap();
            c.set(q.x.rem_euclid(CHUNK_SIZE),q.y,q.z.rem_euclid(CHUNK_SIZE),STONE);
        }
        let read=|q|halo_block(&chunks,owner,q);
        assert_eq!(read(open),Some(AIR));
        assert_eq!(mouth_from(read,p),Some(open));
        assert_eq!(read(IVec3::new(-49,25,-8)),None);
        assert_eq!(read(IVec3::new(-16,-1,-8)),None);
        assert_eq!(read(IVec3::new(-16,WORLD_HEIGHT,-8)),None);
    }

    #[test]
    fn worker_rejeita_halo_incompleto_duplicado_ou_editado() {
        let owner=ChunkPos::new(10,4);
        let chunks=chunks_at(7,owner);
        let mut invalid=chunks.clone();
        invalid.pop();
        assert_eq!(prove_on_worker(7,owner,invalid),Err(ProofError::InvalidHalo));
        let mut invalid=chunks.clone();
        invalid[0]=invalid[1].clone();
        assert_eq!(prove_on_worker(7,owner,invalid),Err(ProofError::InvalidHalo));
        let mut invalid=chunks;
        invalid[12].edited=true;
        assert_eq!(prove_on_worker(7,owner,invalid),Err(ProofError::InvalidHalo));
    }

    #[test]
    fn worker_propoe_so_diferencas_subterraneas_deterministicas() {
        for (seed,owner,expected_writes) in [
            (0,ChunkPos::new(10,3),63),
            (5,ChunkPos::new(15,4),73),
            (7,ChunkPos::new(10,4),39),
        ] {
            let chunks=chunks_at(seed,owner);
            let start=std::time::Instant::now();
            let proof=prove_on_worker(seed,owner,chunks.clone()).unwrap();
            let elapsed=start.elapsed();
            let mut reversed=chunks.clone();
            reversed.reverse();
            assert_eq!(proof,prove_on_worker(seed,owner,reversed).unwrap());
            let mut rotated=chunks.clone();
            rotated.rotate_left(9);
            assert_eq!(proof,prove_on_worker(seed,owner,rotated).unwrap());
            let proof=proof.expect("a caverna natural tem uma nascente contida");
            let initial=loaded(seed,&chunks,0);
            let old_search:Vec<_>=volumes(&initial,seed,owner).into_iter().filter(|m|
                ChunkPos::from_world(m.origin.x,m.origin.z)==owner).collect();
            assert_eq!(volumes_with_margin(&initial,seed,owner,0),old_search);
            assert_eq!(proof.writes.len(),expected_writes);
            assert!((3..=WET_BUDGET+1).contains(&proof.writes.len()));
            assert!(proof.checked<=MAX_PROBES_PER_JOB && proof.ticks<STEPS);
            let mut solid_replaced=0;
            for &(x,y,z,before,after) in &proof.writes {
                let p=IVec3::new(x,y,z);
                assert_eq!(initial.get_block(p),before);
                assert!(is_water(after));
                assert!(y<terrain_height(seed,x,z)-12);
                assert!(owner.chebyshev(ChunkPos::from_world(x,z))<2);
                if before!=AIR {
                    assert_eq!(p,proof.sites[0].origin);
                    assert!(matches!(before,STONE | DEEPSLATE));
                    assert_eq!(after,WATER);
                    solid_replaced+=1;
                }
            }
            assert_eq!(solid_replaced,1);
            println!("SPRING_WORKER_OK seed={seed} writes={} ticks={} probes={} elapsed_us={}",
                proof.writes.len(),proof.ticks,proof.checked,elapsed.as_micros());
        }
    }

    #[test]
    fn nascente_de_rocha_rejeita_boca_dupla_e_vizinho_ausente() {
        let mut w=World::new(0);
        w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let origin=IVec3::new(7,32,8);
        for delta in SIDES.into_iter().chain([UP,DOWN]) {
            w.set_block_quiet(origin+delta,STONE);
        }
        w.set_block_quiet(origin,DEEPSLATE);
        assert_eq!(mouth(&w,origin),None);
        w.set_block_quiet(origin+SIDES[0],AIR);
        assert_eq!(mouth(&w,origin),Some(origin+SIDES[0]));
        w.set_block_quiet(origin+SIDES[1],AIR);
        assert_eq!(mouth(&w,origin),None);
        let edge=IVec3::new(15,32,8);
        for delta in SIDES.into_iter().skip(1).chain([UP,DOWN]) {
            w.set_block_quiet(edge+delta,STONE);
        }
        assert_eq!(mouth(&w,edge),None,"chunk ausente não é ar");
    }
}

#[cfg(all(test, feature = "qa-spring-probe"))]
mod probe_ab {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn geometria_antes_da_altura_preserva_a_lista_ordenada() {
        let windows = [
            (0, ChunkPos::new(10, 3)), (5, ChunkPos::new(15, 4)),
            (7, ChunkPos::new(10, 4)), (23, ChunkPos::new(0, 7)),
            (7, ChunkPos::new(-5, -8)), (23, ChunkPos::new(-20, 13)),
            (20261220, ChunkPos::new(47, 213)), (1, ChunkPos::new(0, 0)),
        ];
        let mut first = Vec::new();
        let mut second = Vec::new();
        let mut evaluated = 0;
        let mut mouths = 0;
        for (i,(seed, owner)) in windows.into_iter().enumerate() {
            let chunks=chunks_at(seed,owner);
            let mut old=|| {
                let start=Instant::now();
                let value=halo_mouths(&chunks,seed,owner);
                first.push(start.elapsed());
                value
            };
            let mut new=|| {
                let start=Instant::now();
                let value=halo_mouths_geometry_first(&chunks,seed,owner);
                second.push(start.elapsed());
                value
            };
            let (old,(new,calls))=if i%2==0 {(old(),new())} else {let n=new();(old(),n)};
            assert_eq!(old,new,"seed {seed}, chunk {owner:?}");
            assert!(calls<=256);
            evaluated+=calls;
            mouths+=old.len();
        }
        assert!(mouths>=16 && evaluated<8*128, "a amostra não exercita a redução");
        first.sort_unstable();
        second.sort_unstable();
        println!("SPRING_PROBE_SCAN_OK windows=8 mouths={mouths} heights_before=2048 heights_after={evaluated} standard_p50_us={} probe_p50_us={}",
            first[4].as_micros(), second[4].as_micros());
    }

    #[test]
    fn prova_sem_luz_reproduz_blocos_fila_e_rejeicoes() {
        let windows = [
            (0, ChunkPos::new(10, 3), None),
            (5, ChunkPos::new(15, 4), None),
            (7, ChunkPos::new(10, 4), None),
            (23, ChunkPos::new(0, 7), None),
            (0, ChunkPos::new(10, 4), Some(IVec3::new(162, 53, 73))),
            (5, ChunkPos::new(17, 1), Some(IVec3::new(282, 56, 29))),
        ];
        let mut standard = Vec::<Duration>::new();
        let mut fast = Vec::<Duration>::new();
        let mut accepted = 0;
        let mut rejected = 0;
        for (seed, owner, known_veto) in windows {
            let base: Vec<_> = chunks_at(seed, owner).into_iter().map(Arc::new).collect();
            let sites: Vec<_> = if let Some(pos) = known_veto {
                vec![candidate(|p| halo_block(&base, owner, p), pos).unwrap()]
            } else {
                halo_mouths(&base, seed, owner).into_iter().take(4).collect()
            };
            for (index, site) in sites.into_iter().enumerate() {
                for order in [0, 1, 2] {
                    let mut compare = |opt: bool| {
                        let start = Instant::now();
                        let result = if opt {
                            evaluate_worker_order(seed, owner, &base, site, order, index + 1)
                        } else {
                            evaluate_site(seed, owner, &base, site, order, index + 1)
                        };
                        if opt { fast.push(start.elapsed()); }
                        else { standard.push(start.elapsed()); }
                        result
                    };
                    let (old, new) = if (index + order) % 2 == 0 {
                        (compare(false), compare(true))
                    } else {
                        let new = compare(true);
                        (compare(false), new)
                    };
                    match (old, new) {
                        (Ok((a, lit)), Ok((b, unlit))) => {
                            assert!(known_veto.is_none(), "o controle negativo deveria ser vetado");
                            assert_eq!(a, b, "seed {seed} ordem {order}");
                            for chunk in &base {
                                assert_eq!(lit.chunk(chunk.pos).unwrap().blocks(),
                                    unlit.chunk(chunk.pos).unwrap().blocks());
                            }
                            accepted += 1;
                        }
                        (Err(a), Err(b)) => {
                            assert_eq!(a, b, "seed {seed} ordem {order}");
                            rejected += 1;
                        }
                        _ => panic!("o resultado da prova mudou: seed {seed}, ordem {order}, ponto {site:?}"),
                    }
                }
            }
        }
        assert!(accepted >= 12 && rejected >= 6, "faltaram casos: {accepted} aceitos, {rejected} vetados");
        standard.sort_unstable();
        fast.sort_unstable();
        let p50 = standard.len() / 2;
        println!("SPRING_PROBE_AB_OK cases={} accepted={accepted} vetoed={rejected} standard_p50_us={} probe_p50_us={}",
            standard.len(), standard[p50].as_micros(), fast[p50].as_micros());
    }
}
