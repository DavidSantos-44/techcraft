use jogo_voxel::{
    block::STONE,
    horse::{HorseFleet, HorseRecord},
    item::*,
    math::{IVec3, Vec3},
    world::World,
};
fn row(id: u32, live: u8, tamed: bool) -> HorseRecord {
    HorseRecord {
        id,
        pos: Vec3::new(8.5, 80., 8.5),
        yaw: 0.,
        temper: 7,
        tamed,
        saddled: tamed,
        health: live,
    }
}
#[test]
fn alimenta_so_quando_cura_ou_reduz_dificuldade() {
    let mut f = HorseFleet::new(9);
    assert!(f.restore(&[row(1, 1, false), row(2, 30, true), row(3, 0, false)]));
    assert!(f.feed(1, ITEM_SUGAR));
    assert_eq!((f.records()[0].health, f.records()[0].temper), (2, 10));
    assert!(f.feed(1, ITEM_WHEAT));
    assert_eq!((f.records()[0].health, f.records()[0].temper), (4, 13));
    assert!(f.feed(1, ITEM_APPLE));
    assert_eq!((f.records()[0].health, f.records()[0].temper), (7, 16));
    assert!(f.feed(1, ITEM_GOLDEN_CARROT));
    assert_eq!((f.records()[0].health, f.records()[0].temper), (11, 21));
    assert!(f.feed(1, ITEM_GOLDEN_APPLE));
    assert!((15..=21).contains(&f.records()[0].health));
    assert_eq!(f.records()[0].temper, 31);
    assert!(!f.feed(2, ITEM_GOLDEN_APPLE));
    assert!(!f.feed(3, ITEM_WHEAT));
    assert!(!f.feed(1, ITEM_STONE));
    assert!(!f.feed(999, ITEM_WHEAT));
    assert!(f.restore(&[row(1, 1, true)]));
    assert!(f.feed(1, ITEM_GOLDEN_APPLE));
    assert_eq!((f.records()[0].health, f.records()[0].temper), (11, 7));
    assert!(f.records()[0].saddled);
}
fn floor() -> World {
    let mut w = World::new(9);
    for x in 5..=11 {
        for z in 5..=11 {
            w.set_block_quiet(IVec3::new(x, 79, z), STONE);
        }
    }
    for x in 5..=11 {
        for y in 80..=83 {
            w.set_block_quiet(IVec3::new(x, y, 5), STONE);
        }
    }
    w
}
#[test]
fn deambula_deterministico_proximo_sem_cair_ou_atravessar() {
    let w = floor();
    let mut a = HorseFleet::new(9);
    let mut b = HorseFleet::new(9);
    for f in [&mut a, &mut b] {
        assert!(f.restore(&[row(1, 20, false), row(2, 0, false)]));
    }
    let p = Vec3::new(8.5, 80., 8.5);
    let mut moves = 0;
    for _ in 0..2400 {
        moves += a.wander_near(&w, p, 0.125);
        b.wander_near(&w, p, 0.125);
        assert_eq!(a.records(), b.records());
        let h = a.records()[0].pos;
        assert!(
            (5.53..=11.47).contains(&h.x) && (6.68..=11.47).contains(&h.z),
            "{h:?}"
        );
        assert_eq!(h.y, 80.);
        assert_eq!(a.records()[1].pos, p);
    }
    assert!(moves > 10);
    let snapshot = a.records().to_vec();
    for _ in 0..100 {
        assert_eq!(a.wander_near(&w, Vec3::new(100., 80., 100.), 0.125), 0);
    }
    assert_eq!(a.records(), snapshot);
}
#[test]
fn montado_nao_e_movido_pelo_deambular_e_orcamento_e_limitado() {
    let w = floor();
    let p = Vec3::new(8.5, 80., 8.5);
    let mut f = HorseFleet::new(9);
    let rows = (1..=32).map(|id| row(id, 20, true)).collect::<Vec<_>>();
    assert!(f.restore(&rows));
    assert!(f.board(&w, 1, p + Vec3::new(0., 0., 2.0)));
    for _ in 0..100 {
        assert!(f.wander_near(&w, p, 0.3) <= 8);
    }
    assert_eq!(f.records()[0].pos, p);
}
