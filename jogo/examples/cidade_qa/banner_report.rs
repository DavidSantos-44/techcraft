//! Diagnóstico no gerador de QA; não roda no frame ou em mundos normais.
use jogo_voxel::{
    block::is_full_cube,
    chunk::ChunkPos,
    end_city::{BannerDescriptor, BannerOrientation},
    end_city_scene::EndCityWorkerPlan,
    math::{IVec3, Vec3},
    raycast::raycast_collision,
    texpack::banner::bake_from_local,
    world::World,
};
use std::{collections::HashSet, fmt::Write as _, path::Path, sync::Arc};

const MAX_ATLAS_TILES: usize = 16;
const MAX_TARGETS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Finding {
    Visible { step: usize, feet: IVec3 },
    NoView,
    NoSupport,
    InvalidImage,
    NoSlot,
}

fn wall_normal(orientation: BannerOrientation) -> Option<IVec3> {
    use BannerOrientation::*;
    Some(match orientation {
        North => IVec3::new(0, 0, -1),
        East => IVec3::new(1, 0, 0),
        South => IVec3::new(0, 0, 1),
        West => IVec3::new(-1, 0, 0),
        Standing(_) => return None,
    })
}

fn viewpoint(world: &World, at: IVec3, normal: IVec3, route: &[Vec3]) -> Finding {
    let support = IVec3::new(at.x - normal.x, at.y, at.z - normal.z);
    let block = world.get_block(support);
    if world.chunk(ChunkPos::from_world(at.x, at.z)).is_none()
        || world
            .chunk(ChunkPos::from_world(support.x, support.z))
            .is_none()
        || !world.get_block(at).is_air()
        || !world.registry.get(block).solid
        || !is_full_cube(block)
    {
        return Finding::NoSupport;
    }
    let n = Vec3::new(normal.x as f32, 0., normal.z as f32);
    let target = Vec3::new(at.x as f32 + 0.5, at.y as f32 + 0.45, at.z as f32 + 0.5) - n * 0.375;
    route
        .iter()
        .enumerate()
        .filter_map(|(step, &feet)| {
            let eye = feet + Vec3::new(0., 1.62, 0.);
            let to = target - eye;
            let distance_sq = to.dot(to);
            if !(1.0..=144.0).contains(&distance_sq) || to.dot(n) >= -0.15 {
                return None;
            }
            let distance = distance_sq.sqrt();
            raycast_collision(world, eye, to * (1.0 / distance), distance - 0.025)
                .is_none()
                .then_some((distance_sq, step, quarter_block(feet)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map_or(Finding::NoView, |(_, step, feet)| Finding::Visible {
            step,
            feet,
        })
}

fn quarter_block(p: Vec3) -> IVec3 {
    IVec3::new(
        (p.x * 4.).round() as i32,
        (p.y * 4.).round() as i32,
        (p.z * 4.).round() as i32,
    )
}

fn coords(p: IVec3) -> String {
    format!(
        "X={} Y={} Z={}",
        p.x,
        p.y + jogo_voxel::chunk::WORLD_MIN_Y,
        p.z
    )
}

fn feet_coords(p: IVec3) -> String {
    format!(
        "X={:.2} Y={:.2} Z={:.2}",
        p.x as f64 / 4.,
        p.y as f64 / 4. + f64::from(jogo_voxel::chunk::WORLD_MIN_Y),
        p.z as f64 / 4.
    )
}

fn render_report(
    total: usize,
    rows: impl Iterator<Item = (IVec3, Finding, Option<String>)>,
) -> String {
    let mut out = String::from("Diagnóstico de estandartes da Cidade do End (QA)\n");
    let mut visible = Vec::new();
    let (mut wall, mut no_view, mut support, mut image, mut over) = (0, 0, 0, 0, 0);
    let mut reasons = Vec::new();
    for (at, result, reason) in rows {
        wall += 1;
        match result {
            Finding::Visible { step, feet } => visible.push((step, at, feet)),
            Finding::NoView => no_view += 1,
            Finding::NoSupport => support += 1,
            Finding::InvalidImage => image += 1,
            Finding::NoSlot => over += 1,
        }
        if let Some(reason) = reason {
            if reasons.len() < 5 {
                reasons.push((at, reason));
            }
        }
    }
    let _ = writeln!(
        out,
        "Descritores salvos: {total}; de parede: {wall}; alvos no caminho: {}.",
        visible.len()
    );
    let _=writeln!(out,"Sem apoio/espaço: {support}; sem imagem utilizável: {image}; fora das 16 folhas: {over}; fora da vista da rota: {no_view}.");
    if visible.is_empty() {
        out.push_str("Nenhum alvo de tela confirmado. Não use este mundo para avaliar a aparência dos estandartes.\n");
    } else {
        visible.sort_unstable_by_key(|&(step, at, _)| (step, at.x, at.y, at.z));
        out.push_str("De pé no ponto indicado, com F3 para conferir a posição, olhe para o estandarte. As coordenadas usam o Y exibido pelo HUD.\n");
        for (i, (_, at, feet)) in visible.into_iter().take(MAX_TARGETS).enumerate() {
            let _ = writeln!(
                out,
                "{}. Fique em {}; olhe para {}.",
                i + 1,
                feet_coords(feet),
                coords(at)
            );
        }
        out.push_str("A imagem foi composta com os arquivos locais; esta verificação não mede a GPU nem substitui o teste de tela.\n");
    }
    for (at, reason) in reasons {
        let _ = writeln!(out, "Imagem ignorada em {}: {reason}.", coords(at));
    }
    out
}

pub fn report(jar: &Path, plan: &EndCityWorkerPlan, world: &World, route: &[Vec3]) -> String {
    let mut entries = Vec::<(IVec3, &BannerDescriptor, IVec3)>::new();
    let mut total = 0;
    for (at, descriptor) in plan.banners() {
        total += 1;
        if let Some(n) = wall_normal(descriptor.orientation) {
            entries.push((at, descriptor, n));
        }
    }
    if entries.is_empty() {
        return render_report(total, std::iter::empty());
    }
    let input: Vec<_> = entries
        .iter()
        .map(|(_, d, _)| (d.block.as_str(), &d.layers))
        .collect();
    let baked = match bake_from_local(jar, &input) {
        Ok(baked) => baked,
        Err(_) => {
            return render_report(
                total,
                entries.iter().map(|(at, _, _)| {
                    (
                        *at,
                        Finding::InvalidImage,
                        Some("a fonte local não abriu".into()),
                    )
                }),
            )
        }
    };
    let mut slots = HashSet::new();
    render_report(
        total,
        entries
            .into_iter()
            .zip(&baked)
            .map(|((at, _, normal), sheet)| {
                let result = match sheet {
                    Err(error) => return (at, Finding::InvalidImage, Some(format!("{error:?}"))),
                    Ok(sheet) if sheet.width == sheet.height && matches!(sheet.width, 64 | 128) => {
                        let key = Arc::as_ptr(sheet);
                        if slots.len() == MAX_ATLAS_TILES && !slots.contains(&key) {
                            Finding::NoSlot
                        } else {
                            slots.insert(key);
                            viewpoint(world, at, normal, route)
                        }
                    }
                    _ => {
                        return (
                            at,
                            Finding::InvalidImage,
                            Some("a folha não mede 64² nem 128²".into()),
                        )
                    }
                };
                (at, result, None)
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jogo_voxel::{
        block::{AIR, PURPUR_BLOCK},
        dimension::Dimension,
    };

    #[test]
    fn rota_nao_recomenda_parede_cega_nem_fundo_do_estandarte() {
        let mut world = World::new_dimension(17, Dimension::Final);
        let at = IVec3::new(0, 200, 0);
        let west = IVec3::new(-1, 0, 0);
        world.ensure_chunk(ChunkPos::new(-1, 0));
        world.set_block(IVec3::new(1, 200, 0), PURPUR_BLOCK);
        let left = Vec3::new(-3.5, 199., 0.5);
        let behind = Vec3::new(2.5, 199., 0.5);
        assert_eq!(viewpoint(&world, at, west, &[behind]), Finding::NoView);
        assert_eq!(
            viewpoint(&world, at, west, &[behind, left]),
            Finding::Visible {
                step: 1,
                feet: quarter_block(left)
            }
        );
        let blocker = IVec3::new(-2, 200, 0);
        world.set_block(blocker, PURPUR_BLOCK);
        assert_eq!(viewpoint(&world, at, west, &[left]), Finding::NoView);
        world.set_block(blocker, AIR);
        world.set_block(IVec3::new(1, 200, 0), AIR);
        assert_eq!(viewpoint(&world, at, west, &[left]), Finding::NoSupport);
    }

    #[test]
    fn zero_alvos_nao_diz_para_testar_e_limita_instrucao_a_tres_pontos() {
        let pos = IVec3::new(0, 10, 20);
        let empty = render_report(
            2,
            [(pos, Finding::InvalidImage, Some("MissingAsset".into()))].into_iter(),
        );
        assert!(empty.contains("Nenhum alvo de tela confirmado") && empty.contains("MissingAsset"));
        let full = render_report(
            5,
            (0..5).rev().map(|i| {
                (
                    IVec3::new(i, 10, 20),
                    Finding::Visible {
                        step: i as usize,
                        feet: pos,
                    },
                    None,
                )
            }),
        );
        assert!(full.contains("3. Fique") && !full.contains("4. Fique"));
        assert!(full.contains("olhe para X=0 Y=-54 Z=20"));
        assert_eq!(
            feet_coords(IVec3::new(-14, 796, 2)),
            "X=-3.50 Y=135.00 Z=0.50"
        );
        assert!(full.find("olhe para X=0").unwrap() < full.find("olhe para X=1").unwrap());
    }
}
