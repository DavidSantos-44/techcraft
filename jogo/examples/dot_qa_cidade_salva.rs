//! Mundo descartável de QA. Usa o JAR escolhido da instalação local.
#[path = "cidade_qa/walk.rs"]
mod walk;
#[path = "cidade_qa/banner_report.rs"]
mod banner_report;

use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    chunk::{Chunk,ChunkPos},
    dimension::Dimension,
    end_city::load_baked_catalog,
    end_city_scene::{qa_layout,prepare_seeded_qa_layout,EndCityWorkerPlan,QaCity},
    endgame::EndgameState,
    math::{IVec3,Vec3},
    physics::Player,
    save::{load_game,game_to_bytes_dimensions,save_game_dimensions,PlayerSave,SaveExtras},
    save::end_city_profile::{CityProfile,QA_CITY_SLUG},
    shell::{create_world_entry,write_world_meta,WorldEntry,WORLD_SAVE_FILE},
    survival::{GameMode,SurvivalState},
    world::World,
};

const SEED:u64=91;
const TITLE:&str="QA Cidade do End";
const STREAM_TITLE:&str="QA Cidade do End em movimento";
const SHIP_TITLE:&str="QA Navio do End";

fn mark_city_chunks(plan:&EndCityWorkerPlan, chunks:&mut [Chunk]) -> Vec<ChunkPos> {
    chunks.iter_mut().filter_map(|chunk| {
        if plan.writes_in(chunk.pos)==0 { return None; }
        // O jogo padrão não conhece a montagem QA. Somente os
        // chunks que receberam edições entram no save descartável.
        chunk.edited=true;
        Some(chunk.pos)
    }).collect()
}

struct PreparedCity {
    world: World,
    plan: EndCityWorkerPlan,
    edited_positions: Vec<ChunkPos>,
    positions: Vec<ChunkPos>,
    frame: jogo_voxel::item_frame::ItemFrame,
    start: IVec3,
    goal: IVec3,
    route: Vec<Vec3>,
    endgame: EndgameState,
}

fn checked_route(world: &World, start: IVec3, frame_at: IVec3) -> Result<(IVec3,Vec<Vec3>),String> {
    let goal=frame_at+IVec3::new(0,-1,0);
    let route=walk::walk(world,start,goal).ok_or("sem caminho da entrada até o navio")?;
    walk::replay(world,start,&route).map_err(|e|format!("caminho bloqueado: {e}"))?;
    Ok((goal,route))
}

// O caminho até a moldura já foi percorrido pela física. Escolha o
// último ponto do corredor que pode atingir a frente sem furar parede.
fn ship_cabin_pose(world:&World, frame:jogo_voxel::item_frame::ItemFrame, route:&[Vec3]) -> Option<Player> {
    if !frame.is_supported(world) { return None; }
    route.iter().rev().find_map(|&feet| {
        let mut player=Player::new(feet);
        let diff=frame.center()-player.eye();
        let dist=diff.length();
        if !(0.40..=2.95).contains(&dist) { return None; }
        player.yaw=(-diff.x).atan2(-diff.z);
        player.pitch=diff.y.atan2((diff.x*diff.x+diff.z*diff.z).sqrt());
        let ray=player.look_dir();
        let hit=frame.hit(player.eye(),ray,3.)?;
        if jogo_voxel::raycast::raycast_selection(world,player.eye(),ray,3.)
            .is_some_and(|block|block.distance<hit) { return None; }
        Some(player)
    })
}

fn prepare_city(base_seed: u64, scene: QaCity<'_>) -> Result<PreparedCity,String> {
    let mut world=World::new_dimension(base_seed,Dimension::Final);
    let (plan,mut chunks)=scene.prepared_geometry();
    let edited_positions=mark_city_chunks(&plan,&mut chunks);
    let saved_chunks=edited_positions.len();
    if saved_chunks==0 { return Err("nenhuma peça da cidade seria salva".into()); }
    let positions=chunks.iter().map(|c|c.pos).collect::<Vec<_>>();
    world.insert_chunks_batch(chunks);
    let frame_count=positions.iter().copied().map(|pos|plan.install_frames_on_arrival(pos,&mut world)).sum::<usize>();
    if frame_count!=1 || scene.install_ship_treasures(&mut world)!=2 {
        return Err("a montagem não tem a moldura e os dois baús do navio".into());
    }
    let sentries=scene.install_shulker_sentries(&world);
    if sentries.guards.len()<3 { return Err("sentinelas sem apoio na montagem".into()); }
    let frame=world.item_frames()[0];
    let start=scene.entrance.ok_or("entrada ausente")?;
    let (goal,route)=checked_route(&world,start,frame.at)?;
    let endgame=EndgameState { boss_defeated:true,shulkers:sentries,..EndgameState::default() };
    Ok(PreparedCity {world,plan,edited_positions,positions,frame,start,goal,route,endgame})
}

fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let jar=PathBuf::from(args.next().ok_or("use dot_qa_cidade_salva <JAR Java local> <pasta nova>")?);
    let out=PathBuf::from(args.next().ok_or("informe uma pasta nova para o mundo descartável")?);
    let streaming=match args.next().as_deref() {
        None=>false,
        Some(mode) if mode=="--streaming" => true,
        _ => return Err("use apenas JAR local, pasta nova e opcional --streaming".into()),
    };
    let mut ship_first=false;
    let seeded=match args.next() {
        None => None,
        Some(flag) if streaming && flag=="--ship-first" => { ship_first=true; None },
        Some(flag) if streaming && flag=="--seed" => Some(args.next().ok_or("informe a seed")?
            .to_str().ok_or("seed inválida")?.parse::<u64>()?),
        _ => return Err("use --streaming --seed <número> ou --streaming --ship-first para o navio".into()),
    };
    if args.next().is_some() { return Err("argumentos a mais".into()); }
    let base_seed=seeded.unwrap_or(SEED);
    if out.try_exists()? { return Err("o destino já existe; nenhum arquivo foi alterado".into()); }
    let catalog=load_baked_catalog(&jar)?;
    let world_seed=Dimension::Final.seed_for(base_seed);
    let prepared=if ship_first {
        prepare_seeded_qa_layout(world_seed,&catalog,|mut scene|{
            scene.use_ship_rewards_only();
            let p=prepare_city(base_seed,scene)?;
            let _=ship_cabin_pose(&p.world,p.frame,&p.route).ok_or("mira para a moldura bloqueada")?;
            Ok(p)
        })?
    } else if seeded.is_some() {
        prepare_seeded_qa_layout(world_seed,&catalog,|scene|prepare_city(base_seed,scene))?
    } else {
        prepare_city(base_seed,qa_layout(world_seed,&catalog)?)?
    };
    let PreparedCity {world,plan,edited_positions,positions,frame,start,goal,route,endgame}=prepared;
    let saved_chunks=edited_positions.len();
    let mut state=SurvivalState::new();
    state.mode=GameMode::Creative;
    let feet=Vec3::new(start.x as f32+0.5,start.y as f32,start.z as f32+0.5);
    let direction=route.iter().map(|p|*p-feet)
        .find(|d| d.x*d.x+d.z*d.z>0.01).unwrap_or(Vec3::new(0.,0.,-1.));
    let yaw=(-direction.x).atan2(-direction.z);
    let (pos,yaw,pitch)=if ship_first {
        let cabin=ship_cabin_pose(&world,frame,&route).ok_or("sem posição segura na cabine")?;
        (cabin.pos,cabin.yaw,cabin.pitch)
    } else { (feet,yaw,0.) };
    let player=PlayerSave::new(pos,yaw,pitch,pos,state);
    let extras=SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:Some(&endgame),structures:None,brewing:None,wither:None,beacons:None,
    };
    // Criação exclusiva: não sobrescreve pasta existente mesmo que
    // apareça entre a checagem inicial e a escrita.
    std::fs::create_dir(&out)?;
    if streaming {
        let worlds=out.join("mundos");
        std::fs::create_dir(&worlds)?;
        let dir=worlds.join(QA_CITY_SLUG);
        let empty=World::new_dimension(base_seed,Dimension::Final);
        let state=EndgameState { boss_defeated:true,..Default::default() };
        let ex=SaveExtras {endgame:Some(&state),..extras};
        let bytes=game_to_bytes_dimensions(base_seed,&empty,Some(&player),&ex,&[]);
        CityProfile::create_new(&dir,&bytes,plan)?;
        let (profile,mut loaded)=CityProfile::open(&dir)?;
        if loaded.world.chunk_count()!=0 || !loaded.endgame.shulkers.guards.is_empty() {
            return Err("o mundo de streaming não deve guardar cenário nem sentinelas prontas".into());
        }
        let mut pool=profile.generation_pool(2);
        for pos in positions.iter().rev() {
            pool.submit_dimension(Dimension::Final,loaded.world.seed,*pos);
        }
        let deadline=std::time::Instant::now()+std::time::Duration::from_secs(30);
        while pool.in_flight()>0 {
            if let Some((dimension,seed,chunk))=pool.try_recv() {
                if dimension!=Dimension::Final || seed!=loaded.world.seed {
                    return Err("worker respondeu para outra sessão".into());
                }
                let pos=chunk.pos;
                loaded.world.insert_generated_chunk(chunk);
                profile.accept_sentries(pos,&loaded.world,&mut loaded.endgame);
            } else {
                if std::time::Instant::now()>=deadline { return Err("o streaming não terminou a tempo".into()); }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        let stream_route=walk::walk(&loaded.world,start,goal).ok_or("rota falhou no streaming")?;
        walk::replay(&loaded.world,start,&stream_route).map_err(|e|format!("rota do streaming bloqueada: {e}"))?;
        if loaded.world.item_frames()!=[frame] || loaded.world.ship_treasures().len()!=2
            || loaded.endgame.shulkers.guards.len()<3 {
            return Err("streaming não registrou moldura, tesouros e sentinelas".into());
        }
        if ship_first && ship_cabin_pose(&loaded.world,frame,&[pos])
            .is_none_or(|cabin| (cabin.yaw,cabin.pitch)!=(yaw,pitch)) {
            return Err("mira na moldura mudou após o streaming".into());
        }
        write_world_meta(&WorldEntry {
            name:if ship_first {SHIP_TITLE} else {STREAM_TITLE}.into(), slug:QA_CITY_SLUG.into(), save_path:dir.join(WORLD_SAVE_FILE),
            dir, seed:Some(base_seed), mode:Some(GameMode::Creative.name().into()),
            size_bytes:0, modified_unix:None,
        })?;
        let report=banner_report::report(&jar,&profile.plan(),&loaded.world,&stream_route);
        std::fs::write(out.join("ESTANDARTES-QA.txt"), &report)?;
        print!("{report}");
        let instructions=if ship_first {concat!(
            "Mundo descartável: QA Navio do End (Criativo).\n",
            "Você começa na cabine mirando o élitro na moldura: clique esquerdo uma vez.\n",
            "Recolha o élitro, salve e reabra o mesmo mundo: a moldura continua vazia.\n",
            "Volte pela ponte para ver o casco do navio; os dois baús guardam saque, não o élitro.\n",
            "Outros mundos e baús legados não são alterados.\n",
        )} else {concat!(
            "Mundo descartável: QA Cidade do End em movimento (Criativo).\n",
            "Só use ESTANDARTES-QA.txt para conferir a aparência se ele listar um alvo.\n",
            "Caminhe da entrada até o navio e observe os trechos carregando.\n",
            "Confira as sentinelas e abra um baú. Saia pelo menu e retorne ao mesmo mundo.\n",
            "O baú não deve sortear de novo. O cenário não toca mundos existentes.\n"
        )};
        std::fs::write(out.join("LEIA-TESTE.txt"),instructions)?;
        println!("Streaming validado: {} chunks, dois baús e {} sentinelas.",positions.len(),loaded.endgame.shulkers.guards.len());
        return Ok(());
    }
    let entry=create_world_entry(&out.join("mundos"),TITLE,SEED,GameMode::Creative.name())?;
    save_game_dimensions(SEED,&world,&player,&extras,&[],&entry.save_path)?;
    let restored=load_game(&entry.save_path)?;
    if restored.world.dimension!=Dimension::Final || restored.player.as_ref()!=Some(&player)
        || restored.world.item_frames()!=[frame] || restored.world.ship_treasures().len()!=2
        || restored.endgame.shulkers.guards.len()!=endgame.shulkers.guards.len()
        || !frame.is_supported(&restored.world)
        || edited_positions.iter().any(|&pos| {
            world.chunk(pos).map(|c| c.blocks())!=restored.world.chunk(pos).map(|c|c.blocks())
        })
    {
        return Err("o mundo descartável mudou ao reabrir".into());
    }
    std::fs::write(out.join("LEIA-TESTE.txt"),concat!(
        "Mundo descartável: QA Cidade do End (Criativo).\n",
        "Confira se dá para caminhar da entrada ao navio.\n",
        "Retire os élitros da moldura, salve e confira se ela continua vazia ao reabrir.\n",
        "Este cenário fixo não ativa geração natural de cidades nos seus mundos.\n"
    ))?;
    println!("Mundo descartável criado e reaberto: {saved_chunks} chunks com peças, um navio.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jogo_voxel::{
        block::PURPUR_BLOCK,
        end_city_scene::{find_foundation,QaCity},
        save::{game_from_bytes,world_to_bytes},
    };

    #[test]
    fn rota_fisica_reprova_barreira_e_aceita_travessia_com_costura() {
        use jogo_voxel::block::{AIR,STONE};
        let mut world=World::new_dimension(SEED,Dimension::Final);
        let start=IVec3::new(14,245,-1);
        let frame=IVec3::new(19,246,-1);
        for x in 13..=20 {
            world.set_block_quiet(IVec3::new(x,244,-1),STONE);
            for y in 245..=247 {
                world.set_block_quiet(IVec3::new(x,y,-1),AIR);
            }
        }
        for y in 245..=247 { world.set_block_quiet(IVec3::new(16,y,-1),STONE); }
        assert!(checked_route(&world,start,frame).is_err());
        for y in 245..=247 { world.set_block_quiet(IVec3::new(16,y,-1),AIR); }
        let (goal,path)=checked_route(&world,start,frame).unwrap();
        assert_eq!(goal,IVec3::new(19,245,-1));
        assert!(path.iter().any(|p|p.x<16.0) && path.iter().any(|p|p.x>16.0));
    }

    #[test]
    fn save_descartavel_preserva_pecas_sem_reter_terreno_nao_editado() {
        let mut world=World::new_dimension(SEED,Dimension::Final);
        let p=IVec3::new(4,210,-9);
        let at=ChunkPos::from_world(p.x,p.z);
        let unrelated=at.offset(1,0);
        let foundation=(0..8).find_map(|island|find_foundation(world.seed,island,[1,1])).unwrap();
        let mut fixture=QaCity::new(world.seed,foundation);
        fixture.add_fixture_block(p,PURPUR_BLOCK);
        let plan=fixture.chunk_index().worker_plan();
        let mut chunks=[plan.new_chunk(at),plan.new_chunk(unrelated)];
        assert_eq!(mark_city_chunks(&plan,&mut chunks),vec![at]);
        world.insert_chunks_batch(Vec::from(chunks));
        let reopened=game_from_bytes(&world_to_bytes(&world)).unwrap().world;
        assert_eq!(reopened.get_block(p),PURPUR_BLOCK);
        assert!(reopened.chunk(unrelated).is_none());
    }
}
