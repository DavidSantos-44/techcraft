//! Prova de progressão para um mundo novo, fora do loop do jogo.
//! Só promove um plano depois de percorrer a rota e alcançar o élitro.
use super::{prepare_seeded_qa_layout, Catalog, EndCityWorkerPlan};
use crate::{dimension::Dimension, item_frame::ItemFrame, math::{IVec3, Vec3},
    physics::Player, raycast::raycast_selection, world::World};

pub use super::walk::{replay, walk};

pub fn ship_cabin_pose(world: &World, frame: ItemFrame, route: &[Vec3]) -> Option<Player> {
    if !frame.is_supported(world) { return None; }
    route.iter().rev().find_map(|&feet| aim_frame(world, frame, Player::new(feet)))
}

fn aim_frame(world: &World, frame: ItemFrame, mut player: Player) -> Option<Player> {
    let diff = frame.center() - player.eye();
    if !(0.40..=2.95).contains(&diff.length()) { return None; }
    player.yaw = (-diff.x).atan2(-diff.z);
    player.pitch = diff.y.atan2((diff.x*diff.x + diff.z*diff.z).sqrt());
    let ray = player.look_dir();
    let hit = frame.hit(player.eye(), ray, 3.)?;
    if raycast_selection(world, player.eye(), ray, 3.).is_some_and(|block| block.distance < hit) {
        return None;
    }
    Some(player)
}

/// Prova do caminho dentro da cidade e da persistência do plano. O menu
/// de mundos novos também exige a chegada pelo portal antes de gravar.
pub struct VerifiedShipPlan(EndCityWorkerPlan, IVec3);

impl VerifiedShipPlan {
    pub fn plan(&self) -> &EndCityWorkerPlan {
        &self.0
    }

    pub(crate) fn into_plan(self) -> EndCityWorkerPlan {
        self.0
    }
}

/// A chamada não cria mundo/arquivo nem altera uma sessão. Em erro,
/// o chamador deve manter o gerador legado. O plano é autossuficiente
/// após ser criado, mesmo se o catálogo Java local sair da máquina.
pub fn verify_new_world_ship(
    base_seed: u64, catalog: &Catalog,
) -> Result<VerifiedShipPlan, String> {
    verify_ship_where(base_seed, catalog, |_| Ok(())).map(|(proof, ())| proof)
}

/// Caminho completo do menu: prova o interior do navio e os dois
/// desembarques. Rejeitar uma ilha não impede tentar as demais.
pub fn verify_reachable_new_world_ship(
    base_seed: u64, catalog: &Catalog,
) -> Result<(VerifiedShipPlan, u32), String> {
    verify_ship_where(base_seed, catalog, |proof| audit_new_world_gateway(base_seed, proof))
}

fn verify_ship_where<T>(
    base_seed: u64, catalog: &Catalog,
    mut accept: impl FnMut(&VerifiedShipPlan) -> Result<T, String>,
) -> Result<(VerifiedShipPlan, T), String> {
    let end_seed = Dimension::Final.seed_for(base_seed);
    prepare_seeded_qa_layout(end_seed, catalog, |mut scene| {
        scene.use_ship_rewards_only();
        let mut world = World::new_dimension(base_seed, Dimension::Final);
        let (plan, chunks) = scene.prepared_geometry();
        let keys: Vec<_> = chunks.iter().map(|c| c.pos).collect();
        world.insert_chunks_batch(chunks);
        let installed: usize = keys.into_iter()
            .map(|p| plan.install_frames_on_arrival(p, &mut world)).sum();
        if installed != 1 || world.item_frames().len() != 1 || scene.install_ship_treasures(&mut world) != 2 {
            return Err("moldura e dois baús físicos não confirmados".into());
        }
        if scene.install_shulker_sentries(&world).guards.len() < 3 {
            return Err("navio sem sentinelas apoiadas".into());
        }
        let entry = scene.entrance.ok_or("entrada ausente")?;
        let frame = world.item_frames()[0];
        let goal = frame.at + IVec3::new(0,-1,0);
        let route = walk(&world, entry, goal).ok_or("caminho até o navio ausente")?;
        replay(&world, entry, &route).map_err(|e| format!("rota bloqueada: {e}"))?;
        ship_cabin_pose(&world, frame, &route).ok_or("moldura fora do alcance")?;
        // Use o mesmo livro de regras que o save, não só a prova de cena.
        let bytes = plan.to_persisted_bytes().map_err(|e| format!("plano: {e:?}"))?;
        let proof = EndCityWorkerPlan::from_persisted_bytes(&bytes, end_seed)
            .map(|loaded| VerifiedShipPlan(loaded, entry)).map_err(|e| format!("reabertura do plano: {e:?}"))?;
        let arrival = accept(&proof)?;
        Ok((proof, arrival))
    })
}

/// Auditoria do caminho normal até o End externo, sem teleporte de QA.
/// Usa mundo/portal descartáveis; não altera o plano nem o save real.
pub fn audit_new_world_gateway(
    base_seed: u64, proof: &VerifiedShipPlan,
) -> Result<u32, String> {
    audit_new_world_gateway_with(base_seed, proof, |_, _| {})
}

fn audit_new_world_gateway_with(
    base_seed: u64, proof: &VerifiedShipPlan,
    prepare_world: impl FnOnce(&mut World, crate::endgame::EndGatewayPair),
) -> Result<u32, String> {
    let (_, arrival, frame) = gateway_world(base_seed, proof, prepare_world)?;
    // Distância horizontal, não promessa de trajeto terrestre entre ilhas.
    Ok((arrival.x-frame.center().x).hypot(arrival.z-frame.center().z).round() as u32)
}

fn gateway_world(
    base_seed: u64, proof: &VerifiedShipPlan,
    prepare_world: impl FnOnce(&mut World, crate::endgame::EndGatewayPair),
) -> Result<(World, Vec3, ItemFrame), String> {
    use crate::endgame::{build_gateway, gateway_landing, EndGatewayPair};
    use std::sync::Arc;

    let mut world = World::new_dimension(base_seed, Dimension::Final);
    let bytes = proof.plan().to_persisted_bytes().map_err(|e| format!("plano: {e:?}"))?;
    let plan = Arc::new(EndCityWorkerPlan::from_persisted_bytes(&bytes, world.seed)
        .map_err(|e| format!("plano: {e:?}"))?);
    if !world.bind_end_city_plan(Arc::clone(&plan)) {
        return Err("plano não aceito pelo End normal".into());
    }
    let pair = EndGatewayPair::for_seed(world.seed);
    prepare_world(&mut world, pair);
    let (outer, outer_landing) = pair.route(pair.inner).ok_or("par sem saída interna")?;
    let (inner, inner_landing) = pair.route(outer).ok_or("par sem volta externa")?;
    if inner != pair.inner || inner_landing != pair.inner_landing {
        return Err("retorno do gateway não corresponde à entrada".into());
    }
    // A pérola resolve o ponto de chegada antes de construir a saída.
    // Verifique que o ponto escolhido continua livre após essa construção.
    build_gateway(&mut world, inner).ok_or("estrutura interna do gateway obstruída")?;
    let arrival = gateway_landing(&mut world, outer_landing).ok_or("desembarque externo sem piso seguro")?;
    build_gateway(&mut world, outer).ok_or("estrutura externa do gateway obstruída pelo plano")?;
    let feet = arrival.block_pos();
    if world.get_block(feet + IVec3::new(0, -1, 0)) != crate::block::VOID_STONE
        || world.get_block(feet) != crate::block::AIR
        || world.get_block(feet + IVec3::new(0, 1, 0)) != crate::block::AIR
    {
        return Err("a estrutura externa ocupou o ponto de chegada".into());
    }
    gateway_landing(&mut world, inner_landing).ok_or("retorno interno sem piso seguro")?;
    materialize_route_plan(&mut world, &plan);
    let frame = world.item_frames().first().copied().filter(|f| f.is_supported(&world))
        .ok_or("moldura não materializada no fluxo normal")?;
    Ok((world, arrival, frame))
}

fn materialize_route_plan(world: &mut World, plan: &EndCityWorkerPlan) {
    // Usa o próprio plano, inclusive apoio de moldura que entra em
    // outro chunk sem alterar seus blocos. Mantém ordem de coordenadas
    // sem assumir um raio em torno da ilha central.
    let mut positions: Vec<_> = plan.writes.keys().copied().chain(plan.marker_chunks()).collect();
    positions.sort_unstable();
    positions.dedup();
    for at in positions {
        world.ensure_chunk(at);
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatewayWalk {
    Proven {
        arrival: IVec3,
        entry: IVec3,
        reward: IVec3,
        approach_steps: usize,
        cabin_steps: usize,
        ticks: usize,
    },
    OutsideSearch { horizontal_max: i32, height_delta: i32 },
    NoPath,
    ReplayRejected,
}

/// Bancada opcional, não faz parte da decisão do menu. Procura uma
/// caminhada sem quebrar/colocar blocos ou usar itens, a partir da saída
/// real da pérola no End descartável. "Sem caminho" é só o resultado
/// sob os limites desta busca; não implica que um jogador não chegue.
pub fn audit_gateway_walk(
    base_seed: u64, proof: &VerifiedShipPlan,
) -> Result<GatewayWalk, String> {
    audit_gateway_walk_mode(base_seed, proof, false)
}

/// Variante para a bancada de QA. Não altera critérios do menu nem
/// posicionamento de portais; exige o mesmo replay e a mesma moldura.
pub fn audit_gateway_walk_long(
    base_seed: u64, proof: &VerifiedShipPlan,
) -> Result<GatewayWalk, String> {
    audit_gateway_walk_mode(base_seed, proof, true)
}

fn audit_gateway_walk_mode(
    base_seed: u64, proof: &VerifiedShipPlan, allow_corridor: bool,
) -> Result<GatewayWalk, String> {
    let (mut world, arrival, frame) = gateway_world(base_seed, proof, |_, _| {})?;
    let (report, _) = walk_after_gateway_mode(&mut world, proof, arrival, frame, allow_corridor)?;
    if matches!(report, GatewayWalk::Proven { .. }) &&
        (!world.take_frame_elytra(frame.at) || world.take_frame_elytra(frame.at))
    {
        return Err("a moldura alcançada não entregou exatamente um élitro".into());
    }
    Ok(report)
}

/// Reproduz a rota em um mundo que já recebeu a pérola. Não move o
/// jogador da sessão, não altera a moldura e não cria recompensa.
pub(crate) fn walk_after_gateway(
    world: &mut World, proof: &VerifiedShipPlan, arrival: Vec3, frame: ItemFrame,
) -> Result<(GatewayWalk, Option<Player>), String> {
    walk_after_gateway_mode(world, proof, arrival, frame, false)
}

fn walk_corridor_chunks(from: IVec3, entry: IVec3) -> std::collections::BTreeSet<crate::chunk::ChunkPos> {
    use crate::chunk::ChunkPos;
    let (dx, dz) = (entry.x - from.x, entry.z - from.z);
    let count = dx.abs().max(dz.abs()).max(1);
    let mut chunks = std::collections::BTreeSet::new();
    for i in 0..=count {
        let cp = ChunkPos::from_world(from.x + i * dx / count, from.z + i * dz / count);
        for oz in -1..=1 {
            for ox in -1..=1 {
                chunks.insert(cp.offset(ox, oz));
            }
        }
    }
    chunks
}

fn walk_after_gateway_mode(
    world: &mut World, proof: &VerifiedShipPlan, arrival: Vec3, frame: ItemFrame,
    allow_corridor: bool,
) -> Result<(GatewayWalk, Option<Player>), String> {
    use crate::chunk::ChunkPos;
    if !proof.plan().matches_seed(world.seed) || world.dimension != Dimension::Final {
        return Err("percurso não pertence a este End".into());
    }
    let from = arrival.block_pos();
    let entry = proof.1;
    // O caminhante de QA alcança até 57 blocos em cada eixo. Reserva
    // 9 para contornar degraus sem transformar a auditoria em exploração
    // de todas as ilhas.
    let horizontal_max = (from.x - entry.x).abs().max((from.z - entry.z).abs());
    let height_delta = (from.y - entry.y).abs();
    let long = allow_corridor && horizontal_max > 48;
    let max_horizontal = if long { 448 } else { 48 };
    if horizontal_max > max_horizontal || height_delta > 20 {
        return Ok((GatewayWalk::OutsideSearch { horizontal_max, height_delta }, None));
    }
    // Depois de reabrir na ilha, só o entorno do jogador está
    // residente. A cabine pode atravessar chunks fora desse entorno.
    // A sonda prepara a geometria pelo plano de streaming do próprio mundo.
    materialize_route_plan(world, proof.plan());
    let approach = if long {
        let chunks = walk_corridor_chunks(from, entry);
        for at in chunks {
            world.ensure_chunk(at);
        }
        super::walk::walk_corridor(world, from, entry)
    } else {
        let lo = ChunkPos::from_world(from.x.min(entry.x)-9, from.z.min(entry.z)-9);
        let hi = ChunkPos::from_world(from.x.max(entry.x)+9, from.z.max(entry.z)+9);
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                world.ensure_chunk(ChunkPos::new(x,z));
            }
        }
        walk(world, from, entry)
    };
    let Some(approach) = approach else {
        return Ok((GatewayWalk::NoPath, None));
    };
    let goal = frame.at + IVec3::new(0,-1,0);
    let Some(cabin) = walk(world, entry, goal) else {
        return Ok((GatewayWalk::NoPath, None));
    };
    let Some(cabin_end) = cabin.iter().rposition(|&feet| {
        aim_frame(world, frame, Player::new(feet)).is_some()
    }) else {
        return Ok((GatewayWalk::ReplayRejected, None));
    };
    let steps = (approach.len(), cabin_end + 1);
    let path: Vec<_> = approach.into_iter().chain(cabin.into_iter().take(steps.1)).collect();
    let Ok((player, ticks)) = super::walk::replay_player(world, from, &path) else {
        return Ok((GatewayWalk::ReplayRejected, None));
    };
    let Some(pose) = aim_frame(world, frame, player) else {
        return Ok((GatewayWalk::ReplayRejected, None));
    };
    Ok((GatewayWalk::Proven {
        arrival: from, entry, reward: frame.at,
        approach_steps: steps.0, cabin_steps: steps.1, ticks,
    }, Some(pose)))
}

/// Mundo descartável para avaliação manual: os dois gateways físicos
/// existem, e o jogador começa no destino calculado pela pérola. O
/// gerador comum não chama este preparador.
#[cfg(feature = "qa-end-native")]
pub fn prepare_gateway_arrival_qa(
    base_seed: u64, proof: &VerifiedShipPlan,
) -> Result<(World, Vec3, IVec3), String> {
    let (mut world, arrival, frame) = gateway_world(base_seed, proof, |_, _| {})?;
    let (report, _) = walk_after_gateway(&mut world, proof, arrival, frame)?;
    let GatewayWalk::Proven { entry, .. } = report else {
        return Err(format!("Caminho a pé não comprovado: {report:?}"));
    };
    crate::endgame::build_exit_portal(&mut world);
    Ok((world, arrival, entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corredor_diagonal_materializa_faixa_e_nao_retangulo() {
        use crate::chunk::ChunkPos;
        let from = IVec3::new(-224, 160, 224);
        let entry = IVec3::new(224, 160, -224);
        let chunks = walk_corridor_chunks(from, entry);
        for i in 0..=448 {
            let mid = ChunkPos::from_world(from.x + i, from.z - i);
            for oz in -1..=1 {
                for ox in -1..=1 {
                    assert!(chunks.contains(&mid.offset(ox, oz)));
                }
            }
        }
        assert!(!chunks.contains(&ChunkPos::from_world(entry.x, from.z)));
        assert_eq!(chunks, walk_corridor_chunks(entry, from));
        // Retângulo com halo: 31 * 31 chunks.
        assert!(chunks.len() < 220);
        println!("END_LONG_CHUNKS_OK corridor={} rectangle=961", chunks.len());
    }

    #[test]
    fn rota_carrega_geometria_e_apoio_fora_do_quadrado_legado() {
        use crate::{block::PURPUR_BLOCK, chunk::ChunkPos, end_city_scene::{Foundation, QaCity}};
        use std::sync::Arc;

        let seed = 24;
        let mut world = World::new_dimension(seed, Dimension::Final);
        let at = IVec3::new(642, 200, -481);
        let frame = ItemFrame::from_ship_marker(at, 2);
        let support = frame.support();
        let owner = ChunkPos::from_world(at.x, at.z);
        let dependency = ChunkPos::from_world(support.x, support.z);
        assert_ne!(owner, dependency);
        let mut scene = QaCity::new(world.seed, Foundation { origin: at, fills: vec![] });
        scene.add_fixture_block(support, PURPUR_BLOCK);
        let mut plan = scene.chunk_index().worker_plan();
        plan.frame_dependencies.insert(owner, vec![frame]);
        plan.frame_dependencies.insert(dependency, vec![frame]);
        assert_eq!(plan.writes_in(owner), 0);
        let plan = Arc::new(plan);
        assert!(world.bind_end_city_plan(Arc::clone(&plan)));

        materialize_route_plan(&mut world, &plan);
        assert_eq!(world.get_block(support), PURPUR_BLOCK);
        assert_eq!(world.item_frames(), &[frame]);
        assert_eq!(world.chunk_positions().len(), 2);
        assert!(world.contains_chunk(owner));
        assert!(world.contains_chunk(dependency));
        assert!(!world.contains_chunk(ChunkPos::new(0, 0)));
    }

    #[test]
    fn catalogo_incompleto_nao_promove_plano_nem_remove_recompensa_legada() {
        let catalog = Catalog::new();
        for seed in [0, 91, 20261218] {
            assert!(verify_new_world_ship(seed, &catalog).is_err());
        }
    }

    #[test]
    #[ignore = "precisa de TECHCRAFT_TEST_END_FIXTURE sintética"]
    fn portal_do_end_recusa_cais_bloqueado_e_procura_outra_ilha() {
        use crate::{block::VOID_STONE, chunk::ChunkPos, end_city::load_baked_catalog};

        let jar = std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").unwrap());
        let catalog = load_baked_catalog(&jar).unwrap();
        let seed = 81;
        let block_outer = |world: &mut World, pair: crate::endgame::EndGatewayPair| {
            world.ensure_chunk(ChunkPos::from_world(pair.outer.x, pair.outer.z));
            world.set_block_quiet(pair.outer, VOID_STONE);
        };
        let first = verify_new_world_ship(seed, &catalog).unwrap();
        let mut attempts = 0;
        let (alternate, distance) = verify_ship_where(seed, &catalog, |proof| {
            attempts += 1;
            if attempts == 1 {
                let denied = audit_new_world_gateway_with(seed, proof, block_outer);
                assert_eq!(denied.as_ref().unwrap_err(), "estrutura externa do gateway obstruída pelo plano");
                denied
            } else {
                audit_new_world_gateway(seed, proof)
            }
        }).unwrap();
        assert!(attempts > 1);
        assert_ne!(first.plan().to_persisted_bytes().unwrap(), alternate.plan().to_persisted_bytes().unwrap());
        assert_eq!(audit_new_world_gateway(seed, &alternate).unwrap(), distance);

        let failure = verify_ship_where(seed, &catalog, |proof| {
            audit_new_world_gateway_with(seed, proof, block_outer)
        }).err().unwrap();
        assert!(failure.contains("estrutura externa do gateway obstruída"));
        println!("END_GATEWAY_FALLBACK_OK seed={seed} attempts={attempts}");
    }

}
