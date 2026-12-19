//! Prova de progressão para um mundo novo, fora do loop do jogo.
//! Só promove um plano depois de percorrer a rota e alcançar o élitro.
use super::{prepare_seeded_qa_layout, Catalog, EndCityWorkerPlan};
use crate::{dimension::Dimension, item_frame::ItemFrame, math::{IVec3, Vec3},
    physics::Player, raycast::raycast_selection, world::World};

pub use super::walk::{replay, walk};

pub fn ship_cabin_pose(world: &World, frame: ItemFrame, route: &[Vec3]) -> Option<Player> {
    if !frame.is_supported(world) { return None; }
    route.iter().rev().find_map(|&feet| {
        let mut player = Player::new(feet);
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
    })
}

/// Somente a prova de progressão pode autorizar a promoção de um plano
/// para mundo normal novo. Um plano ECP5 de QA, isoladamente, não autoriza.
pub struct VerifiedShipPlan(EndCityWorkerPlan);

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
        EndCityWorkerPlan::from_persisted_bytes(&bytes, end_seed).map(VerifiedShipPlan).map_err(|e| format!("reabertura do plano: {e:?}"))
    })
}

/// Auditoria do caminho normal até o End externo, sem teleporte de QA.
/// Usa mundo/portal descartáveis; não altera o plano nem o save real.
pub fn audit_new_world_gateway(
    base_seed: u64, proof: &VerifiedShipPlan,
) -> Result<u32, String> {
    use crate::{chunk::ChunkPos, endgame::{build_gateway, gateway_landing, EndGatewayPair}};
    use std::sync::Arc;

    let mut world = World::new_dimension(base_seed, Dimension::Final);
    let bytes = proof.plan().to_persisted_bytes().map_err(|e| format!("plano: {e:?}"))?;
    let plan = Arc::new(EndCityWorkerPlan::from_persisted_bytes(&bytes, world.seed)
        .map_err(|e| format!("plano: {e:?}"))?);
    if !world.bind_end_city_plan(Arc::clone(&plan)) {
        return Err("plano não aceito pelo End normal".into());
    }
    let pair = EndGatewayPair::for_seed(world.seed);
    let (outer, outer_landing) = pair.route(pair.inner).ok_or("par sem saída interna")?;
    let (inner, inner_landing) = pair.route(outer).ok_or("par sem volta externa")?;
    if inner != pair.inner || inner_landing != pair.inner_landing {
        return Err("retorno do gateway não corresponde à entrada".into());
    }
    build_gateway(&mut world, inner).ok_or("estrutura interna do gateway obstruída")?;
    build_gateway(&mut world, outer).ok_or("estrutura externa do gateway obstruída pelo plano")?;
    let arrival = gateway_landing(&mut world, outer_landing).ok_or("desembarque externo sem piso seguro")?;
    gateway_landing(&mut world, inner_landing).ok_or("retorno interno sem piso seguro")?;
    for x in -24..=24 {
        for z in -24..=24 {
            let pos = ChunkPos::new(x,z);
            if plan.writes_in(pos) > 0 { world.ensure_chunk(pos); }
        }
    }
    let frame = world.item_frames().first().filter(|f| f.is_supported(&world))
        .ok_or("moldura não materializada no fluxo normal")?;
    // Distância horizontal, não promessa de trajeto terrestre entre ilhas.
    Ok((arrival.x-frame.center().x).hypot(arrival.z-frame.center().z).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_incompleto_nao_promove_plano_nem_remove_recompensa_legada() {
        let catalog = Catalog::new();
        for seed in [0, 91, 20261218] {
            assert!(verify_new_world_ship(seed, &catalog).is_err());
        }
    }
}
