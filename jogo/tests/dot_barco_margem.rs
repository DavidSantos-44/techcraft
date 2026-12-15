use jogo_voxel::{
    block::{AIR, LAVA, STONE, WATER},
    boat::BoatFleet,
    chunk::{Chunk, ChunkPos},
    math::{IVec3, Vec3},
    physics::Player,
    world::World,
};

const BOAT_Y: f32 = 81.7;

fn sea() -> World {
    let mut w = World::new(17);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    for z in 1..15 {
        for x in 1..15 {
            w.set_block_quiet(IVec3::new(x, 80, z), STONE);
            w.set_block_quiet(IVec3::new(x, 81, z), WATER);
        }
    }
    w
}

fn board(w: &World, origin: Vec3, boat_yaw: f32) -> BoatFleet {
    let mut f = BoatFleet::default();
    let id = f.place(w, origin, boat_yaw).expect("barco livre");
    assert!(f.board(w, id, origin));
    f
}

fn settle(w: &World, dest: Vec3) -> Player {
    let mut p = Player::new(dest);
    for _ in 0..90 {
        p.update(w, Vec3::ZERO, false, false, 1. / 60.);
    }
    p
}

#[test]
fn margem_diagonal_obedece_olhar_e_nao_rotação_do_casco() {
    for (x, z, yaw, tx, tz) in [
        (8.08, 8.08, -3. * std::f32::consts::FRAC_PI_4, 9, 9),
        (8.92, 8.92, std::f32::consts::FRAC_PI_4, 7, 7),
    ] {
        let mut w = sea();
        w.set_block_quiet(IVec3::new(tx, 81, tz), STONE);
        let mut f = board(&w, Vec3::new(x, BOAT_Y, z), 0.);
        let original = f.boats()[0];
        let dest = f
            .disembark_facing(&w, yaw)
            .expect("há cais seco na diagonal");
        let p = settle(&w, dest);
        eprintln!("saída: {dest:?}; pés: {:?}; água: {}", p.pos, p.in_water);
        assert_eq!(dest.block_pos(), IVec3::new(tx, 82, tz));
        assert!(p.on_ground && !p.in_water);
        assert_eq!(p.pos.y, 82.);
        assert_eq!(f.boats()[0], original);
        assert!(f.ridden().is_none());
    }
}

#[test]
fn teto_e_parede_barram_margem_sem_cancelar_saida_livre_no_mar() {
    let origin = Vec3::new(8.08, BOAT_Y, 8.08);
    let yaw = -3. * std::f32::consts::FRAC_PI_4;
    let dock = IVec3::new(9, 81, 9);
    for limit in [IVec3::new(9, 83, 9), IVec3::new(9, 82, 8)] {
        let mut w = sea();
        w.set_block_quiet(dock, STONE);
        let mut f = board(&w, origin, yaw);
        // Um bloco colocado depois de subir também tem de ser respeitado.
        w.set_block_quiet(limit, STONE);
        if limit.z == 8 {
            w.set_block_quiet(limit + IVec3::new(0, 1, 0), STONE);
        }
        let dest = f.disembark_facing(&w, yaw).expect("há água lateral livre");
        assert_ne!(
            (dest.x.floor() as i32, dest.z.floor() as i32),
            (dock.x, dock.z)
        );
        assert!(
            settle(&w, dest).in_water,
            "fallback não pode deslocar para o cais ocupado: {dest:?}"
        );
    }
}

#[test]
fn mar_aberto_e_lava_na_direcao_nao_alteram_saida_de_segurança() {
    let origin = Vec3::new(8.08, BOAT_Y, 8.08);
    let yaw = -3. * std::f32::consts::FRAC_PI_4;
    for block in [WATER, LAVA, AIR] {
        let mut w = sea();
        w.set_block_quiet(IVec3::new(9, 81, 9), block);
        let mut f = board(&w, origin, 0.);
        let p = f.disembark_facing(&w, yaw).expect("há água lateral livre");
        assert!((p.x - origin.x - 1.2).abs() < 0.0001 && p.z == origin.z);
        let mut player = Player::new(p);
        let mut entered_water = false;
        for _ in 0..60 {
            player.update(&w, Vec3::ZERO, false, false, 1. / 60.);
            entered_water |= player.in_water && !player.in_lava;
        }
        assert!(
            entered_water,
            "fallback não alcançou água: {block:?}, {:?}",
            player.pos
        );
    }
}

#[test]
fn embarque_permanece_quando_nao_ha_nenhuma_saida_segura() {
    let origin = Vec3::new(8.5, BOAT_Y, 8.5);
    let mut w = sea();
    let mut f = board(&w, origin, 0.);
    let rider = f.ridden();
    for z in 7..=9 {
        for x in 7..=9 {
            if x == 8 && z == 8 {
                continue;
            }
            for y in 82..=84 {
                w.set_block_quiet(IVec3::new(x, y, z), STONE);
            }
        }
    }
    assert_eq!(
        f.disembark_facing(&w, -3. * std::f32::consts::FRAC_PI_4),
        None
    );
    assert_eq!(f.ridden(), rider);
    assert_eq!(f.boats().len(), 1);
}
