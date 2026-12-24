use jogo_voxel::{
    block::{gate_block, GRASS, OAK_FENCE, STONE},
    breeding::{
        advance, age, feed, AnimalAge, COURTSHIP_TICKS, COURT_APPROACH_RANGE, LOVE_TICKS,
        PAIR_RANGE,
    },
    chunk::ChunkPos,
    item::{ItemId, ITEM_WHEAT},
    math::{IVec3, Vec3},
    mobs::{update_mobs_weather_with_food, Mob, MobKind, MobState},
    world::World,
};

const PLAYER: Vec3 = Vec3::new(11.5, 81.0, 11.5);

fn pasture() -> World {
    let mut world = World::new(5);
    for x in 0..24 {
        for z in 0..24 {
            world.set_block_quiet(IVec3::new(x, 80, z), GRASS);
        }
    }
    world
}

fn sheep_pair(a: Vec3, b: Vec3) -> Vec<Mob> {
    let mut mobs = vec![
        Mob::new(MobKind::Sheep, a, 1),
        Mob::new(MobKind::Sheep, b, 3),
    ];
    for m in &mut mobs {
        m.think_timer = 999.0;
        assert!(feed(m, ITEM_WHEAT, 0));
    }
    mobs
}

fn replay(mobs: &mut Vec<Mob>, world: &World, start: u64, end: u64, hand: Option<ItemId>) {
    for now in start..end {
        advance(mobs, world, now, true);
        update_mobs_weather_with_food(mobs, world, PLAYER, true, 0.7, 0.05, false, hand);
    }
}

#[test]
fn aproxima_ovelhas_separadas_sem_comida_na_mao_e_nasce_so_uma() {
    let world = pasture();
    let a = Vec3::new(5.5, 81.0, 8.5);
    let b = Vec3::new(11.5, 81.0, 8.5);
    let mut mobs = sheep_pair(a, b);
    assert!((b - a).length() > PAIR_RANGE);
    replay(&mut mobs, &world, 0, 21, None);
    assert_eq!(mobs[0].state, MobState::Courtship);
    assert_eq!(mobs[1].state, MobState::Courtship);
    assert!(mobs[0].pos.x > a.x + 0.5 && mobs[1].pos.x < b.x - 0.5);
    assert_eq!(mobs.len(), 2);
    replay(&mut mobs, &world, 21, COURTSHIP_TICKS, None);
    assert_eq!(mobs.len(), 2, "não nasce antes do mesmo prazo do curral");
    replay(&mut mobs, &world, COURTSHIP_TICKS, 140, None);
    assert_eq!(mobs.len(), 3);
    assert_eq!(mobs.iter().filter(|m| m.is_juvenile()).count(), 1);
    assert!(mobs[..2].iter().all(
        |m| matches!(age(m, 140), AnimalAge::Cooldown { .. }) && m.state != MobState::Courtship
    ));
    let baby_id = mobs[2].id;
    replay(&mut mobs, &world, 140, LOVE_TICKS + 60, None);
    assert_eq!(mobs.len(), 3);
    assert_eq!(mobs[2].id, baby_id);
}

#[test]
fn cabe_em_dois_eixos_quando_portao_abre_e_fechado_nunca_gera_filhote() {
    for (axis_x, facing) in [(true, 2), (false, 0)] {
        let mut world = pasture();
        for lateral in 4..14 {
            let pos = if axis_x {
                IVec3::new(8, 81, lateral)
            } else {
                IVec3::new(lateral, 81, 8)
            };
            world.set_block_quiet(pos, OAK_FENCE);
        }
        let gate = IVec3::new(8, 81, 8);
        world.set_block_quiet(gate, gate_block(false, facing));
        let a = if axis_x {
            Vec3::new(5.5, 81.0, 8.5)
        } else {
            Vec3::new(8.5, 81.0, 5.5)
        };
        let b = if axis_x {
            Vec3::new(11.5, 81.0, 8.5)
        } else {
            Vec3::new(8.5, 81.0, 11.5)
        };
        let mut mobs = sheep_pair(a, b);
        // Segurar trigo e ficar para o lado não supera preferência do par.
        replay(&mut mobs, &world, 0, 140, Some(ITEM_WHEAT));
        assert_eq!(mobs.len(), 2, "portão fechado gerou cria, eixo_x={axis_x}");
        assert!(mobs.iter().all(|m| m.state == MobState::Courtship));
        let along = |m: &Mob| if axis_x { m.pos.x } else { m.pos.z };
        let cross = |m: &Mob| if axis_x { m.pos.z } else { m.pos.x };
        assert!((7.2..8.5).contains(&along(&mobs[0])));
        assert!((8.5..9.9).contains(&along(&mobs[1])));
        assert!(mobs.iter().all(|m| (cross(m) - 8.5).abs() < 0.001));
        world.set_block_quiet(gate, gate_block(true, facing));
        replay(&mut mobs, &world, 140, 260, None);
        assert_eq!(mobs.len(), 3, "aberto não gerou cria, eixo_x={axis_x}");
        assert!(mobs[2].is_juvenile());
        replay(&mut mobs, &world, 260, 450, None);
        assert_eq!(mobs.len(), 3, "crias duplicadas, eixo_x={axis_x}");
    }
}

#[test]
fn barreira_pode_expirar_o_amor_e_abrir_depois_nao_gera_cria() {
    let mut world = pasture();
    for z in 4..14 {
        world.set_block_quiet(IVec3::new(8, 81, z), STONE);
    }
    let a = Vec3::new(5.5, 81.0, 8.5);
    let b = Vec3::new(11.5, 81.0, 8.5);
    let mut mobs = sheep_pair(a, b);
    replay(&mut mobs, &world, 0, LOVE_TICKS + 1, None);
    assert_eq!(mobs.len(), 2);
    assert!(mobs
        .iter()
        .all(|m| age(m, LOVE_TICKS + 1) == AnimalAge::Adult && m.state != MobState::Courtship));
    world.set_block_quiet(IVec3::new(8, 81, 8), gate_block(true, 2));
    replay(&mut mobs, &world, LOVE_TICKS + 1, LOVE_TICKS + 140, None);
    assert_eq!(mobs.len(), 2);
}

#[test]
fn par_descarregado_ou_fora_do_alcance_interrompe_e_carregado_pode_retomar() {
    let mut world = pasture();
    // Os dois chunks são residentes inicialmente, com seis blocos de distância.
    let a = Vec3::new(12.5, 81.0, 8.5);
    let b = Vec3::new(18.5, 81.0, 8.5);
    let mut mobs = sheep_pair(a, b);
    replay(&mut mobs, &world, 0, 5, None);
    assert_eq!(mobs[0].state, MobState::Courtship);
    let chunk = world.remove_chunk(ChunkPos::new(1, 0)).unwrap();
    // Movimento ainda pode rodar antes do próximo passo fixo: a residência
    // invalida imediatamente o alvo previamente armazenado.
    update_mobs_weather_with_food(&mut mobs, &world, PLAYER, false, 0.7, 0.05, false, None);
    assert_eq!(mobs[0].state, MobState::Idle);
    replay(&mut mobs, &world, 5, 44, None);
    assert_eq!(mobs.len(), 2);
    assert_ne!(mobs[0].state, MobState::Courtship);
    world.insert_chunk(chunk);
    let old = mobs[1].pos;
    mobs[1].pos.x = mobs[0].pos.x + COURT_APPROACH_RANGE + 1.0;
    replay(&mut mobs, &world, 44, 45, None);
    assert_ne!(mobs[0].state, MobState::Courtship);
    mobs[1].pos = old;
    replay(&mut mobs, &world, 45, 165, None);
    assert_eq!(mobs.len(), 3);
}
