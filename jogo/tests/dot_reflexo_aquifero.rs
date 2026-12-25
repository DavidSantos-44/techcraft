use jogo_voxel::{
    chunk::ChunkPos,
    generation::generate_chunk,
    meshing::{mesh_snapshot_sections, ChunkSnapshot},
    world::World,
};
// Recorte gerado da seed original da bancada, não da captura do jogador.
fn aquifero_natural() -> (World, ChunkPos) {
    let mut world = World::new(0);
    let center = ChunkPos::from_world(172, 55);
    world.insert_chunks_batch(
        (-3..=3)
            .flat_map(|z| (-3..=3).map(move |x| center.offset(x, z)))
            .map(|p| generate_chunk(0, p))
            .collect(),
    );
    (world, center)
}

#[test]
fn aquifero_natural_tem_faces_inclinadas_sem_luz_do_ceu() {
    let (world, center) = aquifero_natural();
    let mut counts = [0; 4];
    for dz in -1..=1 {
        for dx in -1..=1 {
            let c = world.chunk(center.offset(dx, dz)).unwrap();
            let snap = ChunkSnapshot::capture_world(c, &world, Some(0));
            for mesh in mesh_snapshot_sections(&snap, &world.registry) {
                for q in mesh.transparent_vertices.chunks_exact(4) {
                    if q[0].tile & 65535 != 11 || q[0].position[1] > 40.0 {
                        continue;
                    }
                    let lit = q.iter().any(|v| v.light[0] > 0.06);
                    if lit {
                        counts[0] += 1;
                        continue;
                    }
                    if q[0].normal[1] > 0.5 {
                        if q.windows(2)
                            .any(|ab| ab[0].position[1] != ab[1].position[1])
                        {
                            counts[1] += 1;
                        } else {
                            counts[2] += 1;
                        }
                    } else {
                        counts[3] += 1;
                    }
                }
            }
        }
    }
    println!("agua sub Y=40 (interno) [luz do ceu, topo escuro inclinado, topo escuro plano, outros escuros] = {counts:?}");
    assert!(counts[1] > 0 && counts[2] > 0 && counts[3] > 0);
}

#[test]
fn sol_na_agua_depende_do_ceu_sem_mudar_o_difuso_da_tocha() {
    let src = jogo_voxel::shaders::world_shader();
    let naga_module = naga::front::wgsl::parse_str(src).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&naga_module)
    .unwrap();
    // Vincula os termos do oráculo à implementação compilada; não é leitura de pixels da GPU.
    for term in [
        "let water_sun = sun_up * clamp((in.light.x - 0.06) / 0.94, 0.0, 1.0);",
        "* spec * 0.38 * water_sun * sky_factor;",
        "fresnel * 0.18 * water_sun);",
        "let block = in.light.y * vec3<f32>(1.0, 0.82, 0.58);",
        "var lit = tex.rgb * in.color.rgb * max(sky, block);",
    ] {
        assert!(src.contains(term), "{term}");
    }
    let out = |sky: f32, block: f32, access: f32, sun: f32| {
        let diffuse = 0.4 * (sky * 0.75_f32).max(block);
        let access = (((0.06_f32 + 0.94 * access) - 0.06) / 0.94).clamp(0.0, 1.0);
        let specular = 0.38 * (sun * access) * 0.75;
        let horizon_mix = 0.18 * (sun * access);
        [diffuse, specular, horizon_mix]
    };
    for sun in [0.0, 0.25, 1.0] {
        assert_eq!(out(0.0, 0.0, 0.0, sun), [0.0; 3]);
        assert_eq!(out(0.0, 0.8, 0.0, sun), out(0.0, 0.8, 0.0, 0.0));
        assert!(out(0.0, 0.8, 0.0, sun)[0] > 0.0);
        for sky in [0.25, 0.5, 0.75, 1.0] {
            let old = out(sky, 0.8, 1.0, sun);
            let new = out(sky, 0.8, sky, sun);
            assert_eq!(new[0], old[0]);
            for i in 1..=2 {
                assert!((new[i] - old[i] * sky).abs() < 1e-6);
                if sky == 1.0 {
                    assert_eq!(new[i].to_bits(), old[i].to_bits());
                }
            }
        }
    }
    println!(
        "Caverna antes {:?}, depois {:?}; tocha antes {:?}, depois {:?}; céu 0,5 {:?}, 1,0 {:?}.",
        out(0.0, 0.0, 1.0, 1.0),
        out(0.0, 0.0, 0.0, 1.0),
        out(0.0, 0.8, 1.0, 1.0),
        out(0.0, 0.8, 0.0, 1.0),
        out(0.5, 0.0, 0.5, 1.0),
        out(1.0, 0.0, 1.0, 1.0)
    );
}

/// Compara as duas malhas reais junto a uma emenda. Um quad greedy
/// plano pode cobrir várias células; recortamos seu lado por célula.
#[test]
fn borda_do_aquifero_natural_compartilha_os_dois_cantos() {
    use jogo_voxel::{block::{AIR, WATER}, math::IVec3, meshing::Mesh, texture::TILE_WATER};
    use std::collections::HashMap;

    fn edges(meshes: &[Mesh], axis: usize, seam: i32) -> HashMap<(i32, i32), [f32; 2]> {
        let side_axis = 2 - axis;
        let mut out = HashMap::new();
        for mesh in meshes {
            for q in mesh.transparent_vertices.chunks_exact(4) {
                if q[0].tile & 65535 != u32::from(TILE_WATER) || q[0].normal[1] <= 0.5 {
                    continue;
                }
                // O y da célula pode estar uma unidade abaixo de um
                // canto cheio. O ponto mais baixo identifica o quad,
                // exceto o caso inteiramente cheio (vide busca abaixo).
                let lo = q.iter().map(|v| v.position[1]).fold(f32::INFINITY, f32::min);
                for i in 0..4 {
                    let mut a = q[i].position;
                    let mut b = q[(i + 1) % 4].position;
                    if a[axis] != seam as f32 || b[axis] != seam as f32 {
                        continue;
                    }
                    if a[side_axis] > b[side_axis] {
                        std::mem::swap(&mut a, &mut b);
                    }
                    let (from, to) = (a[side_axis] as i32, b[side_axis] as i32);
                    if from == to { continue; }
                    let y = lo.floor() as i32;
                    let h = |s| a[1] + (b[1] - a[1]) * (s - from) as f32 / (to - from) as f32;
                    for u in from..to {
                        out.insert((u, y), [h(u), h(u + 1)]);
                    }
                }
            }
        }
        out
    }

    let (world, center) = aquifero_natural();
    let mut meshes = HashMap::new();
    for z in -2..=2 {
        for x in -2..=2 {
            let pos = center.offset(x, z);
            let snap = ChunkSnapshot::capture_world(world.chunk(pos).unwrap(), &world, Some(0));
            meshes.insert(pos, mesh_snapshot_sections(&snap, &world.registry));
        }
    }
    let mut compared = [0; 2];
    let mut inclined = 0;
    let mut mismatches = Vec::new();
    for z in -2..=2 {
        for x in -2..=2 {
            let p = center.offset(x, z);
            for (dir, (dx, dz)) in [(1, 0), (0, 1)].into_iter().enumerate() {
                let q = p.offset(dx, dz);
                let Some(q_mesh) = meshes.get(&q) else { continue };
                let (gx, gz) = q.origin();
                let (axis, seam, origin) = if dx == 1 { (0, gx, gz) } else { (2, gz, gx) };
                let a = edges(&meshes[&p], axis, seam);
                let b = edges(q_mesh, axis, seam);
                for t in origin..origin + 16 {
                    for y in 10..40 {
                        let (px, pz) = if dx == 1 { (seam, t) } else { (t, seam) };
                        let right = IVec3::new(px, y, pz);
                        let left = IVec3::new(px - dx, y, pz - dz);
                        if [left, right].into_iter().any(|v| {
                            world.get_block(v) != WATER
                                || world.get_block(v + IVec3::new(0, 1, 0)) != AIR
                        }) {
                            continue;
                        }
                        let at = |m: &HashMap<(i32, i32), [f32; 2]>| {
                            m.get(&(t, y)).copied().or_else(|| {
                                // Uma face que só tem cantos cheios entra
                                // no índice como y+1. Só aceitamos se a
                                // célula acima não puder ser outra água.
                                m.get(&(t, y + 1)).copied().filter(|h| *h == [(y + 1) as f32; 2])
                            })
                        };
                        match (at(&a), at(&b)) {
                            (Some(ha), Some(hb)) if (0..2).all(|i| (ha[i] - hb[i]).abs() < 0.00003) => {
                                compared[dir] += 1;
                                inclined += usize::from((ha[0] - ha[1]).abs() > 0.00003);
                            }
                            (ha, hb) => mismatches.push((left, right, ha, hb)),
                        }
                    }
                }
            }
        }
    }
    println!("AQUIFERO_BORDAS malhas=25 x={} z={} inclinadas={inclined} divergentes={}", compared[0], compared[1], mismatches.len());
    assert!(mismatches.is_empty(), "primeiras divergências: {:?}", &mismatches[..mismatches.len().min(8)]);
    assert!(compared[0] >= 8 && compared[1] >= 22 && inclined >= 3, "amostra não cobriu ambos os eixos e inclinações");
}
