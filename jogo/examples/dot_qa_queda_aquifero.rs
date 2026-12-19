//! Bancada só de leitura: abre numa parede natural de água subterrânea.
//! O save guarda a câmera, nunca os chunks inspecionados.
use jogo_voxel::{
    block::{fluid_info, FluidKind, AIR, WATER},
    chunk::ChunkPos,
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
use std::{collections::{HashMap, HashSet}, path::Path};

const SEED: u64 = 0;
const AREA: [(i32, i32); 3] = [(172, 55), (260, 90), (106, 35)];

#[derive(Clone, Copy, Debug)]
struct Site {
    foot: IVec3,
    base: IVec3,
    height: i32,
    normal: IVec3,
    yaw: f32,
    pitch: f32,
}

fn build_world(center: ChunkPos) -> World {
    let mut w = World::new(SEED);
    w.insert_chunks_batch(
        (-2..=2)
            .flat_map(|z| (-2..=2).map(move |x| center.offset(x, z)))
            .map(|p| generate_chunk(SEED, p))
            .collect(),
    );
    w
}

fn camera(feet: IVec3) -> Vec3 {
    Vec3::new(feet.x as f32 + 0.5, feet.y as f32, feet.z as f32 + 0.5)
}

fn find(w: &World, center: ChunkPos) -> Option<Site> {
    let up = IVec3::new(0, 1, 0);
    let (ox, oz) = center.offset(-1, -1).origin();
    let mut best: Option<Site> = None;
    let id = |p| w.get_block(p);
    for z in oz..oz + 48 {
        for x in ox..ox + 48 {
            let ceiling = terrain_height(SEED, x, z);
            for y in 11..(ceiling - 10).min(65) {
                let base = IVec3::new(x, y, z);
                if id(base) != WATER { continue; }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let normal = IVec3::new(dx, 0, dz);
                    let open_face = |h| {
                        let p = IVec3::new(x, h, z);
                        id(p) == WATER && id(p + normal) == AIR
                    };
                    if open_face(y - 1) || !open_face(y) { continue; }
                    let height = (y..(ceiling - 8).min(70)).take_while(|&h| open_face(h)).count() as i32;
                    if height < 3 || best.is_some_and(|site| site.height >= height) { continue; }
                    'foot: for d in (3..=6).rev() {
                        for lift in [-1, 0, 1, 2] {
                            let foot = IVec3::new(x + dx*d, y + lift, z + dz*d);
                            if id(foot) != AIR || id(foot + up) != AIR || !w.is_solid(foot + IVec3::new(0, -1, 0)) { continue; }
                            let eye = Player::new(camera(foot)).eye();
                            // Mira no centro da parede, mas exige também vista
                            // livre tanto do pé como das últimas células.
                            let to = |h: f32| Vec3::new(
                                x as f32 + 0.5 + dx as f32 * 0.49, h,
                                z as f32 + 0.5 + dz as f32 * 0.49,
                            ) - eye;
                            if [y as f32 + 0.35, (y + height) as f32 - 0.35].into_iter().any(|h| {
                                let v = to(h);
                                raycast_solid(w, eye, v.normalized(), v.length()).is_some()
                            }) {
                                continue;
                            }
                            let v = to(y as f32 + height as f32 * 0.5);
                            best = Some(Site {
                                foot, base, height, normal,
                                yaw: (-v.x).atan2(-v.z),
                                pitch: v.y.atan2(v.x.hypot(v.z)),
                            });
                            break 'foot;
                        }
                    }
                }
            }
        }
    }
    best
}

fn inspect() -> Result<Site, Box<dyn std::error::Error>> {
    for (x,z) in AREA {
        let center = ChunkPos::from_world(x, z);
        let mut w = build_world(center);
        let Some(site) = find(&w, center) else { continue };
        let band = || (0..site.height).map(|i| site.base + IVec3::new(0, i, 0));
        let (mut motion, mut descent) = (0, 0);
        for p in band() {
            let direction = water_flow_direction(&w, p);
            motion += usize::from(direction.length() > 1.0e-6);
            descent += usize::from(direction.y < -1.0e-6);
        }
        let mut f = FluidSystem::new();
        for dz in -2..=2 {
            for dx in -2..=2 { f.notify_primed_chunk_border(&w, center.offset(dx,dz)); }
        }
        let mut nearby_changes = 0;
        for _ in 0..100 {
            nearby_changes += f.tick(&mut w, 0.05).into_iter().filter(|p| {
                (p.x-site.base.x).abs() <= 2 && (p.z-site.base.z).abs() <= 2
                    && (site.base.y-1..=site.base.y+site.height).contains(&p.y)
            }).count();
        }
        assert!(band().all(|p| w.get_block(p) == WATER && w.get_block(p + site.normal) == AIR));
        assert_eq!(nearby_changes, 0);
        println!("AQUIFERO_PAREDE seed={SEED} base={:?} camera={:?} altura={} fontes={} direcao_nao_zero={motion} descendo={descent} mudancas_100ticks={nearby_changes}",
            site.base, site.foot, site.height, site.height);
        return Ok(site);
    }
    Err("nenhum paredão com câmera segura na amostra".into())
}

// Hipóteses em memória. O jogo nunca ativa esta simulação de diagnóstico.
fn replay_spill() -> Result<(), Box<dyn std::error::Error>> {
    let (x, z) = AREA[0];
    let center = ChunkPos::from_world(x, z);
    let reference = build_world(center);
    let site = find(&reference, center).ok_or("parede de referência ausente")?;
    let tip = site.base + IVec3::new(0, site.height - 1, 0);
    for (label, activation) in [
        ("controle", Vec::new()),
        ("topo", vec![tip]),
        ("face", (0..site.height).map(|i| site.base + IVec3::new(0, i, 0)).collect()),
    ] {
        let mut world = build_world(center);
        let mut fluid = FluidSystem::new();
        for dz in -2..=2 {
            for dx in -2..=2 { fluid.notify_primed_chunk_border(&world, center.offset(dx, dz)); }
        }
        for point in activation {
            fluid.notify(point);
            fluid.notify(point + site.normal);
        }
        let mut ever_wet = HashSet::new();
        let mut first = None;
        for tick in 1..=1200 {
            for p in fluid.tick(&mut world, 0.05) {
                if reference.get_block(p) == AIR
                    && matches!(fluid_info(world.get_block(p)), Some((FluidKind::Water, _, _)))
                {
                    first.get_or_insert(tick);
                    ever_wet.insert(p);
                }
            }
        }
        let (mut still_wet, mut falling, mut outside, mut above) = (0,0,0,0);
        for &p in &ever_wet {
            if let Some((FluidKind::Water, _, descends)) = fluid_info(world.get_block(p)) {
                still_wet += 1;
                falling += usize::from(descends);
            }
            outside += usize::from((p.x - site.base.x).abs() > 8 || (p.z - site.base.z).abs() > 8
                || p.y < site.base.y - 8 || p.y > tip.y + 1);
            above += usize::from(p.y >= terrain_height(SEED, p.x, p.z));
        }
        let face_open = (0..site.height).filter(|&i| {
            world.get_block(site.base + IVec3::new(0, i, 0) + site.normal) == AIR
        }).count();
        if label == "controle" {
            assert_eq!(ever_wet.len(), outside, "controle alagou o entorno sem edição");
            assert_eq!(face_open, site.height as usize);
        }
        println!("AQUIFERO_ESPERA modo={label} primeiro={first:?} novos={} ativos={still_wet} caindo={falling} fora={outside} superficie={above} face_aberta={face_open} fila={}",
            ever_wet.len(), fluid.pending());
    }
    Ok(())
}

fn make(out: &Path, site: Site) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(out)?;
    let base = out.join("mundos");
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let feet = camera(site.foot);
    let player = PlayerSave::new(feet, site.yaw, site.pitch, feet, state);
    let entry = create_world_entry(&base, "QA parede do aquifero", SEED, GameMode::Creative.name())?;
    save_game(&World::new(SEED), &player, &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.player, Some(player));
    assert_eq!(back.world.chunk_count(), 0);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args.next().ok_or("uso: dot_qa_queda_aquifero <pasta-nova>")?;
    if args.next().is_some() { return Err("informe somente uma pasta nova".into()); }
    if out == "--replay-spill" { return replay_spill(); }
    make(Path::new(&out), inspect()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cena_natural_sem_editar_agua_ou_saves_existentes() {
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let out=std::env::temp_dir().join(format!("tc-parede-aquifero-{}-{stamp}",std::process::id()));
        let site=inspect().unwrap();
        make(&out,site).unwrap();
        let entries = jogo_voxel::shell::list_worlds(&out.join("mundos"));
        assert_eq!(entries.len(), 1);
        let path = &entries[0].save_path;
        let before = std::fs::read(path).unwrap();
        assert!(make(&out,site).is_err());
        assert_eq!(std::fs::read(path).unwrap(), before);
        std::fs::remove_dir_all(out).unwrap();
    }
}
