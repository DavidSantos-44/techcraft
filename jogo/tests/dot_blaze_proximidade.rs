use jogo_voxel::{
    block::{AIR, BLAZE_SPAWNER, INFERNAL_BRICKS},
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{blaze_spawner_positions, infernal_fortress_center},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind, Spawner},
    world::World,
};
const SEED: u64 = 91;
fn fortress() -> (World, IVec3, [IVec3; 2]) {
    let mut w = World::new_dimension(SEED, Dimension::Infernal);
    let c = infernal_fortress_center(w.seed);
    let s = blaze_spawner_positions(c);
    for pos in s {
        w.ensure_chunk(ChunkPos::from_world(pos.x, pos.z));
        assert_eq!(w.get_block(pos), BLAZE_SPAWNER);
        assert_eq!(w.get_block(IVec3::new(pos.x, c.y, pos.z)), INFERNAL_BRICKS);
    }
    (w, c, s)
}
fn first_blaze(w: &World, at: Vec3, mobs: &[Mob], cap: usize) -> Option<Mob> {
    let mut runtime = Spawner::new(12345);
    (0..80).find_map(|_| {
        runtime
            .tick_difficulty(w, mobs, at, 0.0, 2.0, cap)
            .filter(|m| m.kind == MobKind::Blaze)
    })
}
fn east(pos: IVec3, delta: f32) -> Vec3 {
    Vec3::new(
        pos.x as f32 + 0.5 + delta,
        pos.y as f32 - 1.,
        pos.z as f32 + 0.5,
    )
}
#[test]
fn visita_as_duas_torres_naturais_ativa_o_gerador_que_o_jogador_alcancou() {
    let (w, _, [west, right]) = fortress();
    let a = first_blaze(&w, east(west, 2.), &[], 12).unwrap();
    let b = first_blaze(&w, east(right, -2.), &[], 12).unwrap();
    eprintln!(
        "torres oeste={west:?}, leste={right:?}; primeira aparição {:?} / {:?}",
        a.pos, b.pos
    );
    assert_eq!(
        (a.pos.block_pos().x, b.pos.block_pos().x),
        (west.x, right.x)
    );
}
#[test]
fn ausencia_distancia_vertical_e_pacifico_nao_ativam_gerador() {
    let (mut w, _, [west, right]) = fortress();
    let east_player = east(right, -2.);
    assert!(first_blaze(&w, east_player, &[], 0).is_none());
    assert!(first_blaze(&w, east_player + Vec3::new(0., 20., 0.), &[], 12).is_none());
    let door = right + IVec3::new(0, 1, 0);
    w.set_block_quiet(door, INFERNAL_BRICKS);
    assert!(first_blaze(&w, east_player, &[], 12).is_none());
    w.set_block_quiet(door, AIR);
    assert!(first_blaze(&w, east_player, &[], 12).is_some());
    let unloaded = World::new_dimension(SEED, Dimension::Infernal);
    assert!(first_blaze(&unloaded, east_player, &[], 12).is_none());
    w.set_block_quiet(right, AIR);
    assert!(first_blaze(&w, east_player, &[], 12).is_none());
    assert!(first_blaze(&w, east(west, 2.), &[], 12).is_some());
}

#[test]
fn alcance_esferico_de_dezesseis_e_teto_persistem() {
    let (w, _, [_, east]) = fortress();
    let c = Vec3::new(
        east.x as f32 + 0.5,
        east.y as f32 + 0.5,
        east.z as f32 + 0.5,
    );
    assert!(first_blaze(&w, c + Vec3::new(0., 15.9, 0.), &[], 12).is_some());
    assert!(first_blaze(&w, c + Vec3::new(0., 16.1, 0.), &[], 12).is_none());
    assert!(first_blaze(&w, c + Vec3::new(0., 16.0, 0.), &[], 12).is_none());
    assert!(first_blaze(&w, c + Vec3::new(12., 12., 0.), &[], 12).is_none());
    let full = (0..4)
        .map(|i| Mob::new(MobKind::Blaze, c, i))
        .collect::<Vec<_>>();
    assert!(first_blaze(&w, c, &full, 12).is_none());
}
