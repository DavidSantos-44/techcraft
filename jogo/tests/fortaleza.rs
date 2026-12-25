use jogo_voxel::{
    block::*,
    building::toggle_door,
    chunk::*,
    endgame::{fortaleza::*, *},
    generation::{find_spawn, generate_chunk},
    item::ItemRegistry,
    math::{IVec3, Vec3},
    redstone::Redstone,
    save::*,
    structures::*,
    world::World,
};
use std::collections::{HashMap, HashSet};
fn mapa(seed: u64, c: IVec3) -> HashMap<IVec3, BlockId> {
    stronghold_placements(seed, c).into_iter().collect()
}
#[test]
fn aneis_e_localizador() {
    for s in [0, 7, 39, u64::MAX] {
        let a = centros(s);
        assert_eq!(a, centros(s));
        assert_eq!(a[..3], stronghold_centers(s));
        let (x, z) = find_spawn(s);
        let mut alturas = HashSet::new();
        for (i, &c) in a.iter().enumerate() {
            if i >= 3 {
                let d = ((c.x - x) as f32).hypot((c.z - z) as f32);
                let esperado = if i < 9 { 2400. } else { 3700. };
                assert!((d - esperado).abs() < 82.);
                alturas.insert(c.y);
            }
            assert!(proximos(s, c.x, c.z).any(|p| p == c));
            for b in &a[..i] {
                assert!((b.x - c.x).abs() > 2 * RAIO || (b.z - c.z).abs() > 2 * RAIO)
            }
            let p = Vec3::new(c.x as f32 + 21., 100., c.z as f32 + 6.);
            let alvo = nearest_stronghold(s, p).0;
            assert_eq!(alvo, c);
            let v = eye_throw_velocity(p, alvo);
            assert!(v.x < 0. && v.z < 0. && v.y > 0.);
            let perto = Vec3::new(c.x as f32, 100., c.z as f32);
            assert!(eye_throw_velocity(perto, c).y < 0.);
            assert!(eye_throw_velocity(Vec3::new(perto.x, 2., perto.z), c).y > 0.);
        }
        assert!(alturas.len() > 1)
    }
    assert_eq!((0..100).filter(|&n| quebra(n)).count(), 20);
}
#[test]
fn alas_e_molduras() {
    for c in centros(7) {
        let m = mapa(7, c);
        assert_eq!(mapa(7, c), m);
        for f in final_frame_positions(c) {
            assert!(matches!(m[&f], FINAL_FRAME | FINAL_FRAME_EYE))
        }
        let olhos = m.values().filter(|&&id| id == FINAL_FRAME_EYE).count();
        assert!((1..=4).contains(&olhos));
        assert!(m.values().filter(|&&id| id == BOOKSHELF).count() > 100);
        for id in [
            MUSGOSO,
            RACHADO,
            WATER,
            BUTTON_OFF,
            porta(false, false),
            stairs_block(true, 3),
        ] {
            assert!(m.values().any(|&b| b == id))
        }
        for (p, _) in baus(c) {
            assert_eq!(m[&p], CHEST)
        }
        for n in [7, 15] {
            for (x, z) in [(n, 0), (-n, 0), (0, n), (0, -n)] {
                for y in 1..=2 {
                    let b = m[&(c + IVec3::new(x, y, z))];
                    assert!(b == AIR || ferro(b))
                }
            }
        }
        let (g, inf) = pontos_peixe_prata(c);
        #[cfg(feature="qa-masmorra")]
        {
            assert_eq!(m[&g],jogo_voxel::masmorra::GERADOR);
            for p in inf {assert_eq!(m[&p],jogo_voxel::masmorra::infestada(2));}
        }
        #[cfg(not(feature="qa-masmorra"))]
        {
            assert_eq!(m[&g],AIR);
            for p in inf {assert_eq!(m[&p],STONE_BRICKS);}
        }
    }
}
#[test]
fn botao_abre_e_fecha_sem_trocar_material() {
    let mut w = World::new(5);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    let d = IVec3::new(8, 60, 8);
    let b = d + IVec3::new(0, 0, 1);
    w.set_block_quiet(d, porta(false, false));
    w.set_block_quiet(d + IVec3::new(0, 1, 0), porta(true, false));
    w.set_block_quiet(b, BUTTON_OFF);
    assert!(toggle_door(&mut w, d).is_none());
    let mut r = Redstone::new();
    assert!(r.press_button(&mut w, b));
    r.tick(&mut w, 0.05);
    assert_eq!(w.get_block(d), porta(false, true));
    for _ in 0..30 {
        r.tick(&mut w, 0.05);
    }
    assert_eq!(w.get_block(d), porta(false, false));
}
#[test]
fn chunks_saque_e_ativacao() {
    let seed = 7;
    let c = centros(seed)[3];
    let mut w = World::new(seed);
    let origem = ChunkPos::from_world(c.x, c.z);
    let mut lista = vec![];
    for z in -2..=2 {
        for x in -2..=2 {
            lista.push(generate_chunk(seed, origem.offset(x, z)))
        }
    }
    w.insert_chunks_batch(lista);
    for (p, id) in mapa(seed, c) {
        assert_eq!(w.get_block(p), id, "{p:?}")
    }
    let mut chests = HashMap::new();
    let mut st = StructureState::default();
    let r = ItemRegistry::new();
    for _ in 0..2 {
        // Entrega única pela via existente (fortalezas.rs), com as
        // tabelas de saque; o PR não duplica o sistema.
        jogo_voxel::fortalezas::activate_stronghold_chests(
            seed, &w, &mut chests, &mut st, &r, c.x as f32, c.z as f32, |_| {},
        );
    }
    for (p, _) in baus(c) {
        assert!(st.delivered.contains(&p));
        assert!(chests[&p].slots.iter().flatten().count() >= 2);
    }
    let f = final_frame_positions(c)
        .into_iter()
        .find(|&p| w.get_block(p) == FINAL_FRAME)
        .unwrap();
    insert_eye(&mut w, f).unwrap();
    let mut w = world_from_bytes(&world_to_bytes(&w)).unwrap();
    assert_eq!(w.get_block(f), FINAL_FRAME_EYE);
    // O arquivo guarda só os chunks editados. O restante da moldura entra pelo streaming.
    w.generate_area(origem, 1);
    assert_eq!(
        final_portal_eye_count(&w, c),
        stronghold_prefilled_eyes(seed, c).len() + 1
    );
    for p in final_frame_positions(c) {
        if w.get_block(p) == FINAL_FRAME {
            insert_eye(&mut w, p).unwrap();
        }
    }
    let w = world_from_bytes(&world_to_bytes(&w)).unwrap();
    for p in final_portal_cells(c) {
        assert_eq!(w.get_block(p), FINAL_PORTAL)
    }
}
#[test]
fn legado_c7060e03() {
    // Nove chunks da construção original, um olho colocado e uma edição manual.
    let w = world_from_bytes(include_bytes!("fixtures/fortaleza_c7060e03.dvxl")).unwrap();
    let c = stronghold_centers(7)[0];
    assert_eq!(w.get_block(c + IVec3::new(5, 1, 5)), IRON_BLOCK);
    assert_eq!(
        final_portal_eye_count(&w, c),
        stronghold_prefilled_eyes(7, c).len() + 1
    );
    assert_eq!(w.get_block(c + IVec3::new(7, 1, 0)), STONE_BRICKS);
    assert_eq!(
        nearest_stronghold(7, Vec3::new(c.x as f32, 90., c.z as f32)).0,
        c
    );
}
#[test]
fn custo_plano_e_busca() {
    use std::{hint::black_box, time::Instant};
    let c = stronghold_centers(7)[0];
    let p = Vec3::new(1400., 144., -237.);
    black_box(nearest_stronghold(7, p));
    let mut tempos = vec![];
    for _ in 0..7 {
        let t = Instant::now();
        for _ in 0..100 {
            black_box(stronghold_placements(black_box(7), c));
        }
        let plano = t.elapsed().as_nanos() / 100;
        let t = Instant::now();
        for _ in 0..10000 {
            black_box(nearest_stronghold(black_box(7), p));
        }
        tempos.push((plano, t.elapsed().as_nanos() / 10000));
    }
    tempos.sort();
    let plano = tempos[3].0;
    tempos.sort_by_key(|t| t.1);
    println!("plano {plano} ns, busca quente {} ns", tempos[3].1);
}
