use jogo_voxel::{
    block::{rail_shape_at, RailShape, AIR, RAIL, STONE},
    chunk::ChunkPos,
    math::{IVec3, Vec3},
    meshing::{mesh_chunk, mesh_snapshot, ChunkSnapshot},
    minecart::CartFleet,
    raycast::raycast_rail,
    save::{game_from_bytes, game_to_bytes},
    texture::TILE_RAIL,
    world::World,
};
const Y: i32 = 81;
const Z: i32 = 8;
fn rail(x: i32, y: i32) -> IVec3 {
    IVec3::new(x, y, Z)
}
fn shape(w: &World, x: i32, y: i32) -> RailShape {
    rail_shape_at(|[x, y, z]| w.get_block(IVec3::new(x, y, z)), [x, y, Z])
}
fn ramp() -> World {
    let mut w = World::new(24);
    for x in 9..=23 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, Y - 1, z), STONE);
            if x >= 16 {
                w.set_block_quiet(IVec3::new(x, Y, z), STONE);
            }
        }
        w.set_block_quiet(rail(x, Y + i32::from(x >= 16)), RAIL);
    }
    w
}
fn fleet(w: &World) -> CartFleet {
    let mut f = CartFleet::default();
    let id = f
        .place(w, rail(13, Y), -std::f32::consts::FRAC_PI_2)
        .unwrap();
    assert!(f.board(w, id, f.carts()[0].record.pos));
    f
}
fn advance(f: &mut CartFleet, w: &World, axis: f32, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|_| {
            let p = f.carts()[0].record.pos;
            f.tick(w, p, axis, 0.02);
            f.carts()[0].record.pos
        })
        .collect()
}
#[test]
fn mesma_topologia_e_alturas_do_mesher_dos_dois_lados_da_costura() {
    let w = ramp();
    assert_eq!(shape(&w, 14, Y), RailShape::EastWest);
    assert_eq!(shape(&w, 15, Y), RailShape::Ascending(2));
    assert_eq!(shape(&w, 16, Y + 1), RailShape::EastWest);
    let left = w.chunk(ChunkPos::new(0, 0)).unwrap();
    let right = w.chunk(ChunkPos::new(1, 0)).unwrap();
    let get = |p| w.get_block(p);
    let l = mesh_chunk(left, &w.registry, get, |_| (15, 0));
    let r = mesh_chunk(right, &w.registry, get, |_| (15, 0));
    let snap = ChunkSnapshot::capture(left, get, |_| (15, 0));
    let from_snapshot = mesh_snapshot(&snap, &w.registry);
    let at = |m: &jogo_voxel::meshing::Mesh, x: f32, y: f32| {
        m.vertices
            .iter()
            .any(|v| v.tile == TILE_RAIL as u32 && v.position[0] == x && v.position[1] == y)
    };
    assert!(at(&l, 15., 81.0625) && at(&l, 16., 82.0625));
    assert!(at(&from_snapshot, 15., 81.0625) && at(&from_snapshot, 16., 82.0625));
    assert!(at(&r, 16., 82.0625));
    assert!(l
        .vertices
        .iter()
        .any(|v| v.tile == TILE_RAIL as u32 && v.normal[0] < -0.7 && v.normal[1] > 0.7));
}
#[test]
fn atravessa_subida_e_descida_sem_pulo_e_sem_flutuar() {
    let w = ramp();
    let mut f = fleet(&w);
    let mut points = vec![f.carts()[0].record.pos];
    points.extend(advance(&mut f, &w, 1., 155));
    assert!(points.last().unwrap().x > 20.0, "{:?}", points.last());
    assert!(points.iter().any(|p| p.y > 81.20 && p.y < 81.85));
    assert!(points.windows(2).all(|w| (w[1] - w[0]).length() < 0.13));
    let down = advance(&mut f, &w, -1., 230);
    assert!(down.last().unwrap().x < 14.0, "{:?}", down.last());
    assert!(down.iter().any(|p| p.y > 81.20 && p.y < 81.85));
    assert!(down.windows(2).all(|w| (w[1] - w[0]).length() < 0.13));
}
#[test]
fn teto_do_assento_e_falha_nas_bordas_param_sem_teleporte() {
    let mut w = ramp();
    w.set_block_quiet(IVec3::new(16, Y + 2, Z), STONE);
    let mut f = fleet(&w);
    advance(&mut f, &w, 1., 140);
    assert!(f.carts()[0].record.pos.x < 16.0);
    w.set_block_quiet(IVec3::new(16, Y + 2, Z), AIR);
    w.set_block_quiet(rail(17, Y + 1), AIR);
    advance(&mut f, &w, 1., 100);
    let stopped = f.carts()[0].record.pos;
    assert!(stopped.x > 16.0 && stopped.x < 17.0, "{stopped:?}");
    w.set_block_quiet(rail(17, Y + 1), RAIL);
    advance(&mut f, &w, 1., 80);
    assert!(f.carts()[0].record.pos.x > 18.);
}
#[test]
fn raio_na_ponta_alta_devolve_voxel_do_trilho_baixo_e_respeita_laje() {
    let mut w = ramp();
    let eye = Vec3::new(15.97, 85., 8.5);
    let down = Vec3::new(0., -1., 0.);
    let hit = raycast_rail(&w, eye, down, 5.).unwrap();
    assert_eq!(hit.block, rail(15, Y));
    assert!((eye.y - hit.distance - (81.0625 + 0.97)).abs() < 1e-4);
    w.set_block_quiet(IVec3::new(15, 83, Z), jogo_voxel::block::STONE_SLAB_BOTTOM);
    assert!(raycast_rail(&w, eye, down, 5.).is_none());
}
#[test]
fn crt1_reabre_no_miolo_da_rampa_ate_reconectar_o_trilho() {
    let mut w = ramp();
    let mut f = fleet(&w);
    for _ in 0..180 {
        let p = advance(&mut f, &w, 1., 1)[0];
        if p.x > 15.90 && p.x < 16.0 {
            break;
        }
    }
    let rows = f.records().collect::<Vec<_>>();
    assert!(rows[0].pos.y >= 81.90 && rows[0].pos.x < 16., "{rows:?}");
    assert!(w.set_cart_records(&rows));
    let bytes = game_to_bytes(&w, None, &Default::default());
    let back = game_from_bytes(&bytes).unwrap();
    assert_eq!(back.world.cart_records(), rows.as_slice());
    let mut restored = CartFleet::default();
    assert!(restored.restore(back.world.cart_records()));
    assert!(restored.board(&back.world, rows[0].id, rows[0].pos));
    advance(&mut restored, &back.world, 1., 120);
    assert!(restored.carts()[0].record.pos.x > 17.0);
}

#[test]
fn quatro_direcoes_e_curva_preexistente_tem_prioridade() {
    use jogo_voxel::block::facing_offset;
    let cell = IVec3::new(8, Y, Z);
    for high in 0..4 {
        let (dx, dz) = facing_offset(high);
        let mut w = World::new(24);
        w.set_block_quiet(cell, RAIL);
        w.set_block_quiet(IVec3::new(cell.x - dx, Y, cell.z - dz), RAIL);
        w.set_block_quiet(IVec3::new(cell.x + dx, Y, cell.z + dz), STONE);
        w.set_block_quiet(IVec3::new(cell.x + dx, Y + 1, cell.z + dz), RAIL);
        let shape = shape(&w, cell.x, cell.y);
        assert_eq!(shape, RailShape::Ascending(high));
        for side in 0..4 {
            assert_eq!(shape.edge_height(side), u8::from(side == high));
        }
        let middle = Vec3::new(8.5, 81.5625, 8.5);
        let mut carts = CartFleet::default();
        let id = carts.place(&w, cell, 0.).unwrap();
        assert_eq!(carts.carts()[0].record.pos, middle);
        assert_eq!(carts.remove(id).unwrap().id, id);
    }
    let mut w = ramp();
    w.set_block_quiet(IVec3::new(15, Y, Z - 1), RAIL);
    assert_eq!(shape(&w, 15, Y), RailShape::Curve(3));
}

#[test]
fn carrinho_vazio_desce_ao_liberar_a_rampa_mas_nao_atravessa_o_teto_com_jogador() {
    let mut w = ramp();
    let mut f = CartFleet::default();
    let id = f
        .place(&w, rail(15, Y), -std::f32::consts::FRAC_PI_2)
        .unwrap();
    let origin = f.carts()[0].record.pos;
    advance(&mut f, &w, 0., 80);
    let downhill = f.carts()[0].record.pos;
    assert!(downhill.x < 15.0 && downhill.y == 81.0625 && downhill.x < origin.x);
    assert!(f.remove(id).is_some());
    let mut f = fleet(&w);
    w.set_block_quiet(IVec3::new(16, Y + 2, Z), STONE);
    let points = advance(&mut f, &w, 1., 100);
    assert!(points
        .iter()
        .all(|p| p.x + jogo_voxel::physics::PLAYER_HALF_WIDTH <= 16.001));
    assert!(f.ridden().is_some());
}
