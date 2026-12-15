use jogo_voxel::{
    chunk::ChunkPos,
    generation::generate_chunk,
    meshing::{mesh_snapshot_sections, ChunkSnapshot},
    world::World,
};
#[test]
fn aquifero_natural_tem_faces_inclinadas_sem_luz_do_ceu() {
    // Recorte do mundo QA gerado no #77; não é a coordenada da captura.
    let mut world = World::new(0);
    let center = ChunkPos::from_world(172, 55);
    world.insert_chunks_batch(
        (-2..=2)
            .flat_map(|z| (-2..=2).map(move |x| center.offset(x, z)))
            .map(|p| generate_chunk(0, p))
            .collect(),
    );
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
    let src = jogo_voxel::shaders::SHADER;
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
