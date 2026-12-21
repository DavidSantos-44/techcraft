//! Bancada só de leitura: abre numa parede natural de água subterrânea.
//! O save guarda a câmera, nunca os chunks inspecionados.
use jogo_voxel::{
    block::{AIR, WATER},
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
use std::{collections::HashMap, path::Path};

const SEED: u64 = 0;
const AREA: [(i32, i32); 3] = [(172, 55), (260, 90), (106, 35)];
const DEEP_AREA: [(i32, i32); 8] = [(172, 55), (260, 90), (106, 35), (204, 58),
    (0, 0), (-64, 96), (160, -64), (384, 96)];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile { Original, Deep }

impl Profile {
    fn title(self) -> &'static str {
        match self {
            Self::Original => "QA parede do aquifero",
            Self::Deep => "QA aquifero profundo",
        }
    }
    fn area(self) -> &'static [(i32, i32)] {
        match self { Self::Original => &AREA, Self::Deep => &DEEP_AREA }
    }
    // O mundo usa Y interno = Y exibido + 64. Lava ocupa Y interno <= 9.
    fn roof_cap(self) -> i32 {
        match self { Self::Original => 70, Self::Deep => 36 }
    }
    fn start_cap(self) -> i32 {
        match self { Self::Original => 65, Self::Deep => 33 }
    }
    fn ticks(self) -> usize {
        match self { Self::Original => 100, Self::Deep => 1_200 }
    }
}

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

fn find(w: &World, center: ChunkPos, profile: Profile) -> Option<Site> {
    let up = IVec3::new(0, 1, 0);
    let (ox, oz) = center.offset(-1, -1).origin();
    let mut best: Option<Site> = None;
    let id = |p| w.get_block(p);
    for z in oz..oz + 48 {
        for x in ox..ox + 48 {
            let ceiling = terrain_height(SEED, x, z);
            for y in 11..(ceiling - 10).min(profile.start_cap()) {
                let base = IVec3::new(x, y, z);
                if id(base) != WATER { continue; }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let normal = IVec3::new(dx, 0, dz);
                    let open_face = |h| {
                        let p = IVec3::new(x, h, z);
                        id(p) == WATER && id(p + normal) == AIR
                    };
                    if open_face(y - 1) || !open_face(y) { continue; }
                    let height = (y..(ceiling - 8).min(profile.roof_cap())).take_while(|&h| open_face(h)).count() as i32;
                    if height < 3 || best.is_some_and(|site| site.height >= height) { continue; }
                    'foot: for d in (3..=6).rev() {
                        for lift in [-1, 0, 1, 2] {
                            let foot = IVec3::new(x + dx*d, y + lift, z + dz*d);
                            if profile == Profile::Deep && !(13..36).contains(&foot.y) {
                                continue;
                            }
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

fn inspect(profile: Profile) -> Result<Site, Box<dyn std::error::Error>> {
    for &(x,z) in profile.area() {
        let center = ChunkPos::from_world(x, z);
        let mut w = build_world(center);
        let Some(site) = find(&w, center, profile) else { continue };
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
        for _ in 0..profile.ticks() {
            nearby_changes += f.tick(&mut w, 0.05).into_iter().filter(|p| {
                (p.x-site.base.x).abs() <= 2 && (p.z-site.base.z).abs() <= 2
                    && (site.base.y-1..=site.base.y+site.height).contains(&p.y)
            }).count();
        }
        assert!(band().all(|p| w.get_block(p) == WATER && w.get_block(p + site.normal) == AIR));
        assert_eq!(nearby_changes, 0);
        println!("AQUIFERO_PAREDE seed={SEED} base={:?} camera={:?} altura={} fontes={} direcao_nao_zero={motion} descendo={descent} ticks={} mudancas={nearby_changes}",
            site.base, site.foot, site.height, site.height, profile.ticks());
        return Ok(site);
    }
    Err("nenhum paredão com câmera segura na amostra".into())
}

fn make(out: &Path, site: Site, profile: Profile) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(out)?;
    let base = out.join("mundos");
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let feet = camera(site.foot);
    let player = PlayerSave::new(feet, site.yaw, site.pitch, feet, state);
    let entry = create_world_entry(&base, profile.title(), SEED, GameMode::Creative.name())?;
    save_game(&World::new(SEED), &player, &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.player, Some(player));
    assert_eq!(back.world.chunk_count(), 0);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args.next().ok_or("uso: dot_qa_queda_aquifero <pasta-nova> [--profundo]")?;
    let profile = match args.next().as_deref() {
        None => Profile::Original,
        Some(flag) if flag == "--profundo" => Profile::Deep,
        _ => return Err("opção desconhecida: use somente --profundo".into()),
    };
    if args.next().is_some() { return Err("há argumentos extras".into()); }
    make(Path::new(&out), inspect(profile)?, profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cena_original_sem_editar_agua_ou_saves_existentes() {
        verify_readonly_scene(Profile::Original);
    }

    #[test]
    fn cena_natural_na_ardosia_sem_editar_agua_ou_saves_existentes() {
        verify_readonly_scene(Profile::Deep);
    }

    #[test]
    fn parede_natural_tem_faces_continuas_independente_do_escoamento() {
        use jogo_voxel::{
            block::BlockRegistry,
            meshing::{mesh_snapshot_sections, ChunkSnapshot},
            texture::TILE_WATER,
        };
        let registry = BlockRegistry::new();
        for (profile, label) in [(Profile::Original, "original"), (Profile::Deep, "profundo")] {
            let site = inspect(profile).unwrap();
            let pos = ChunkPos::from_world(site.base.x, site.base.z);
            let mut world = build_world(pos);
            let capture = |world: &World| {
                let chunk = world.chunk(pos).unwrap();
                let snapshot = ChunkSnapshot::capture_tinted_resident(
                    chunk, |p| world.get_block(p), |p| world.get_light(p),
                    Some(SEED), |p| world.is_resident(p),
                );
                let mut faces = Vec::new();
                let normal = Vec3::new(site.normal.x as f32, 0.0, site.normal.z as f32);
                for section in mesh_snapshot_sections(&snapshot, &registry) {
                    for tri in section.transparent_indices.chunks_exact(3) {
                        let va = &section.transparent_vertices[tri[0] as usize];
                        let [nx, ny, nz] = va.normal;
                        if (va.tile & 0xffff) != u32::from(TILE_WATER)
                            || Vec3::new(nx, ny, nz).dot(normal) < 0.999
                        { continue; }
                        let points = [tri[0], tri[1], tri[2]].map(|i| {
                            let [x,y,z] = section.transparent_vertices[i as usize].position;
                            Vec3::new(x,y,z)
                        });
                        let cross = (points[1]-points[0]).cross(points[2]-points[0]);
                        faces.push((points, cross.dot(normal)));
                    }
                }
                faces
            };
            let normal = Vec3::new(site.normal.x as f32, 0.0, site.normal.z as f32);
            let tangent = Vec3::new(-normal.z, 0.0, normal.x);
            let matches = |point: Vec3, faces: &[([Vec3; 3], f32)]| {
                faces.iter().filter(|(points, winding)| {
                    if *winding <= 1.0e-5 || (point-points[0]).dot(normal).abs() > 0.012 {
                        return false;
                    }
                    // Teste ponto-em-triângulo no plano da face, depois
                    // de confirmar normal, orientação e distância.
                    (0..3).all(|i| {
                        (points[(i+1)%3]-points[i]).cross(point-points[i]).dot(normal) >= -1.0e-5
                    })
                }).count()
            };
            let center = camera(site.base) + normal * 0.5;
            let faces = capture(&world);
            let mut probe_count = 0;
            let mut descendo = 0;
            for dy in 0..site.height {
                let p = site.base + IVec3::new(0,dy,0);
                descendo += usize::from(water_flow_direction(&world,p).y < -1e-6);
                let heights: &[f32] = if dy == site.height - 1 {
                    &[0.11,0.37,0.52]
                } else {
                    &[0.11,0.37,0.67,0.91]
                };
                for &h in heights {
                    for offset in [-0.35, -0.12, 0.18, 0.34] {
                        let sample = center + Vec3::new(0.0,dy as f32+h,0.0) + tangent*offset;
                        assert!(matches(sample,&faces)>0,
                            "{label}: buraco ou face invertida em {sample:?}");
                        probe_count += 1;
                    }
                }
            }
            assert_eq!(descendo,0,"{label}: fonte parada não é uma nascente");
            // Retirar uma célula (somente no teste) deve abrir um buraco
            // na mesma face. O controle rejeita positivos por fundo/halo.
            let middle = site.height / 2;
            let removed = site.base + IVec3::new(0,middle,0);
            world.set_block_quiet(removed,AIR);
            let after = capture(&world);
            let sample = center + Vec3::new(0.0,middle as f32+0.37,0.0) + tangent*0.18;
            assert_eq!(matches(sample,&after),0, "{label}: o controle não detectou o buraco");
            println!("AQUIFERO_PAREDE_MESH_OK perfil={label} seed={SEED} altura={} sondas={probe_count} buracos=0 corrente_vertical={descendo} controle_buraco=1", site.height);
        }
    }

    fn verify_readonly_scene(profile: Profile) {
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let out=std::env::temp_dir().join(format!("tc-parede-aquifero-{}-{stamp}",std::process::id()));
        let site = inspect(profile).unwrap();
        if profile == Profile::Deep {
            assert!(site.foot.y < 36 && site.base.y + site.height <= 36);
        }
        make(&out, site, profile).unwrap();
        let entries = jogo_voxel::shell::list_worlds(&out.join("mundos"));
        assert_eq!(entries.len(), 1);
        let path = &entries[0].save_path;
        let before = std::fs::read(path).unwrap();
        assert!(make(&out, site, profile).is_err());
        assert_eq!(std::fs::read(path).unwrap(), before);
        std::fs::remove_dir_all(out).unwrap();
    }
}
