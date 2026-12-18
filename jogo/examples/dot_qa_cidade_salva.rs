//! Mundo descartável de QA. Usa o JAR escolhido da instalação local.
#[path = "cidade_qa/walk.rs"]
mod walk;

use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    chunk::{Chunk,ChunkPos},
    dimension::Dimension,
    end_city::load_baked_catalog,
    end_city_scene::{qa_layout,EndCityWorkerPlan},
    endgame::EndgameState,
    math::{IVec3,Vec3},
    save::{load_game,save_game_dimensions,PlayerSave,SaveExtras},
    shell::create_world_entry,
    survival::{GameMode,SurvivalState},
    world::World,
};

const SEED:u64=91;
const TITLE:&str="QA Cidade do End";

fn mark_city_chunks(plan:&EndCityWorkerPlan, chunks:&mut [Chunk]) -> Vec<ChunkPos> {
    chunks.iter_mut().filter_map(|chunk| {
        if plan.writes_in(chunk.pos)==0 { return None; }
        // O jogo padrão não conhece a montagem QA. Somente os
        // chunks que receberam edições entram no save descartável.
        chunk.edited=true;
        Some(chunk.pos)
    }).collect()
}

fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let jar=PathBuf::from(args.next().ok_or("use dot_qa_cidade_salva <JAR Java local> <pasta nova>")?);
    let out=PathBuf::from(args.next().ok_or("informe uma pasta nova para o mundo descartável")?);
    if args.next().is_some() { return Err("apenas JAR local e pasta nova".into()); }
    if out.try_exists()? { return Err("o destino já existe; nenhum arquivo foi alterado".into()); }
    let catalog=load_baked_catalog(&jar)?;
    let mut world=World::new_dimension(SEED,Dimension::Final);
    let scene=qa_layout(world.seed,&catalog)?;
    let plan=scene.chunk_index().worker_plan();
    let mut chunks=scene.chunks();
    let edited_positions=mark_city_chunks(&plan,&mut chunks);
    let saved_chunks=edited_positions.len();
    if saved_chunks==0 { return Err("nenhuma peça da cidade seria salva".into()); }
    let positions=chunks.iter().map(|c|c.pos).collect::<Vec<_>>();
    world.insert_chunks_batch(chunks);
    let frame_count=positions.into_iter().map(|pos|plan.install_frames_on_arrival(pos,&mut world)).sum::<usize>();
    if frame_count!=1 || scene.install_ship_treasures(&mut world)!=2 {
        return Err("a montagem não tem a moldura e os dois baús do navio".into());
    }
    let sentries=scene.install_shulker_sentries(&world);
    if sentries.guards.len()<3 { return Err("sentinelas sem apoio na montagem".into()); }
    let frame=world.item_frames()[0];
    let start=scene.entrance.ok_or("entrada ausente")?;
    let goal=frame.at+IVec3::new(0,-1,0);
    let route=walk::walk(&world,start,goal).ok_or("sem caminho da entrada até o navio")?;
    walk::replay(&world,start,&route).map_err(|e|format!("caminho bloqueado: {e}"))?;
    let endgame=EndgameState { boss_defeated:true,shulkers:sentries,..EndgameState::default() };
    let mut state=SurvivalState::new();
    state.mode=GameMode::Creative;
    let feet=Vec3::new(start.x as f32+0.5,start.y as f32,start.z as f32+0.5);
    let direction=route.iter().map(|p|*p-feet)
        .find(|d| d.x*d.x+d.z*d.z>0.01).unwrap_or(Vec3::new(0.,0.,-1.));
    let yaw=(-direction.x).atan2(-direction.z);
    let player=PlayerSave::new(feet,yaw,0.,feet,state);
    let extras=SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:Some(&endgame),structures:None,brewing:None,wither:None,beacons:None,
    };
    // Criação exclusiva: não sobrescreve pasta existente mesmo que
    // apareça entre a checagem inicial e a escrita.
    std::fs::create_dir(&out)?;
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
