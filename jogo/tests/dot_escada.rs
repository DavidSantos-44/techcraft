use jogo_voxel::{
    block::{ladder_facing, AIR, STONE, WATER},
    building::{ladder_supported, place_ladder, prune_ladders_at_support},
    chunk::ChunkPos,
    crafting::{recipes, CraftingGrid},
    item::{ItemRegistry, ItemStack, ITEM_LADDER, ITEM_STICK},
    math::{IVec3, Vec3},
    meshing::mesh_chunk,
    physics::{Player, LADDER_DOWN_SPEED, LADDER_UP_SPEED},
    raycast::{raycast, raycast_collision},
    save::{world_from_bytes, world_to_bytes},
    survival::block_drops_with,
    texture::TILE_LADDER,
    world::World,
};

#[test]
fn quatro_faces_drop_unico_sem_apoio_e_save() {
    let mut w = World::new(30);
    let support = IVec3::new(8, 81, 8);
    let mut cells = Vec::new();
    w.set_block_quiet(support, STONE);
    assert!(place_ladder(&mut w, support, IVec3::new(0, 1, 0)).is_none());
    for (facing, normal) in [
        IVec3::new(0, 0, -1),
        IVec3::new(0, 0, 1),
        IVec3::new(1, 0, 0),
        IVec3::new(-1, 0, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let at = place_ladder(&mut w, support, normal).unwrap();
        let block = w.get_block(at);
        assert_eq!(block.0, 297 + facing as u16);
        assert_eq!(ladder_facing(block), Some(facing as u8));
        assert_eq!(at, support + normal);
        assert!(ladder_supported(&w, at));
        assert!(w.collision_boxes(at).is_empty());
        assert!(place_ladder(&mut w, support, normal).is_none());
        let reg = ItemRegistry::new();
        assert_eq!(
            block_drops_with(
                None,
                block,
                w.registry.get(block),
                at,
                None,
                &reg,
                None,
                true
            ),
            vec![ItemStack::new(&reg, ITEM_LADDER, 1)]
        );
        cells.push((at, block));
    }
    assert!(prune_ladders_at_support(&mut w, support).is_empty());
    let mut restored = world_from_bytes(&world_to_bytes(&w)).unwrap();
    for &(p, b) in &cells {
        assert_eq!(restored.get_block(p), b);
    }
    restored.set_block(support, AIR);
    assert_eq!(
        prune_ladders_at_support(&mut restored, support),
        cells.iter().map(|p| p.0).collect::<Vec<_>>()
    );
    assert!(prune_ladders_at_support(&mut restored, support).is_empty());
    for (p, _) in cells {
        assert_eq!(restored.get_block(p), AIR);
    }
}
fn wall(lo: i32, hi: i32) -> World {
    let mut w = World::new(30);
    for x in 4..=14 {
        for z in 7..=10 {
            w.set_block_quiet(IVec3::new(x, 79, z), STONE);
        }
    }
    for y in lo..=hi {
        let back = IVec3::new(7, y, 8);
        w.set_block_quiet(back, STONE);
        place_ladder(&mut w, back, IVec3::new(1, 0, 0)).unwrap();
    }
    w
}
#[test]
fn mira_lamina_e_nao_cubo_e_quad_tem_textura_recortada() {
    let w = wall(81, 81);
    let p = Vec3::new(10., 81.5, 8.5);
    let west = Vec3::new(-1., 0., 0.);
    let hit = raycast(&w, p, west, 4.).unwrap();
    assert_eq!(hit.block, IVec3::new(8, 81, 8));
    assert!((hit.distance - 1.875).abs() < 0.0001, "{}", hit.distance);
    assert_eq!(
        raycast_collision(&w, p, west, 4.).unwrap().block,
        IVec3::new(7, 81, 8)
    );
    assert!(raycast(&w, Vec3::new(8.8, 81.5, 7.5), Vec3::new(0., 0., 1.), 2.).is_none());
    let m = mesh_chunk(
        w.chunk(ChunkPos::new(0, 0)).unwrap(),
        &w.registry,
        |p| w.get_block(p),
        |_| (15, 0),
    );
    let plane: Vec<_> = m
        .vertices
        .iter()
        .filter(|v| v.tile == u32::from(TILE_LADDER))
        .collect();
    assert_eq!(plane.len(), 4);
    assert!(plane
        .iter()
        .all(|v| v.position[0] == 8.125 && v.normal == [1., 0., 0.]));
}
#[test]
fn sobe_por_contato_ou_espaco_ctrl_segura_e_sair_retorna_gravidade() {
    let w = wall(80, 87);
    let mut p = Player::new(Vec3::new(8.31, 80., 8.5));
    let toward = Vec3::new(-1., 0., 0.);
    for _ in 0..60 {
        p.update(&w, toward, false, false, 0.02);
    }
    assert!(p.pos.y > 84.5 && p.pos.y < 85.0, "{:?}", p.pos);
    assert!(p.on_ladder);
    assert!((p.vel.y - LADDER_UP_SPEED).abs() < 1e-5);
    let y = p.pos.y;
    for _ in 0..30 {
        p.update(&w, Vec3::ZERO, false, true, 0.02);
    }
    assert_eq!(p.pos.y, y);
    assert_eq!(p.vel.y, 0.);
    for _ in 0..25 {
        p.update(&w, Vec3::ZERO, true, false, 0.02);
    }
    assert!(p.pos.y > y + 1.9);
    for _ in 0..30 {
        p.update(&w, Vec3::ZERO, false, false, 0.02);
    }
    assert_eq!(p.vel.y, -LADDER_DOWN_SPEED);
    let before = p.pos.y;
    for _ in 0..20 {
        p.update(&w, Vec3::new(1., 0., 0.), false, false, 0.02);
    }
    assert!(!p.on_ladder);
    assert!(p.pos.y < before - 1.3);
    assert!(p.vel.y < -LADDER_DOWN_SPEED);
}
#[test]
fn agarra_na_queda_rapida_mas_voo_e_agua_ficam_com_as_regras_anteriores() {
    let mut w = wall(81, 81);
    let position = Vec3::new(8.31, 83.6, 8.5);
    let mut p = Player::new(position);
    p.vel.y = -50.;
    p.update(&w, Vec3::ZERO, false, false, 0.05);
    assert!(p.on_ladder, "{:?}", p.pos);
    assert_eq!(p.vel.y, -LADDER_DOWN_SPEED);
    assert!((81.98..82.).contains(&p.pos.y));
    let mut p = Player::new(Vec3::new(8.31, 81., 8.5));
    p.flying = true;
    p.update(&w, Vec3::ZERO, true, false, 0.05);
    assert!(!p.on_ladder);
    assert!((p.vel.y - 4.4).abs() < 1e-5);
    w.set_block_quiet(IVec3::new(9, 81, 8), WATER);
    let mut swimmer = Player::new(Vec3::new(9.1, 81., 8.5));
    swimmer.update(&w, Vec3::ZERO, true, false, 0.05);
    assert!(swimmer.in_water && !swimmer.on_ladder);
    assert!((swimmer.vel.y - 1.08).abs() < 1e-5);
}
#[test]
fn receita_sete_sticks_em_h_produz_tres() {
    let reg = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    for idx in [0, 2, 3, 4, 5, 6, 8] {
        grid.cells[idx] = Some(ItemStack::new(&reg, ITEM_STICK, 1));
    }
    assert_eq!(
        grid.craft_once(&recipes(), &reg),
        Some(ItemStack::new(&reg, ITEM_LADDER, 3))
    );
    assert!(grid.cells.iter().all(Option::is_none));
    assert_eq!(ITEM_LADDER.0, 637);
}

#[test]
fn queda_no_meio_do_bloco_da_escada_freia_e_control_segura() {
    let w = wall(81, 81);
    // Mesmo bloco da escada, mas a hitbox já não toca na lâmina.
    let start = Vec3::new(8.58, 83.6, 8.5);
    let mut p = Player::new(start);
    p.vel.y = -50.;
    p.update(&w, Vec3::ZERO, false, false, 0.05);
    assert!(p.on_ladder, "{:?}", p.pos);
    assert_eq!(p.vel.y, -LADDER_DOWN_SPEED);
    assert!((81.98..82.).contains(&p.pos.y));
    let caught = p.pos;
    for _ in 0..20 {
        p.update(&w, Vec3::ZERO, false, true, 0.05);
    }
    assert_eq!(p.pos, caught);
    assert_eq!(p.vel.y, 0.);

    let mut p = Player::new(Vec3::new(9.01, start.y, start.z));
    p.vel.y = -50.;
    p.update(&w, Vec3::ZERO, false, false, 0.05);
    assert!(!p.on_ladder);
    assert!(p.vel.y < -50.);
}

#[test]
fn cabeca_na_escada_sem_os_pes_nao_ativa_subida_e_apoio_removido_libera() {
    let mut w = wall(82, 83);
    let mut p = Player::new(Vec3::new(8.31, 81., 8.5));
    p.update(&w, Vec3::ZERO, true, false, 0.05);
    assert!(!p.on_ladder);
    assert!(p.vel.y < 0.);

    let mut p = Player::new(Vec3::new(8.5, 82.7, 8.5));
    p.update(&w, Vec3::ZERO, false, true, 0.05);
    assert!(p.on_ladder);
    w.set_block(IVec3::new(7, 82, 8), AIR);
    p.update(&w, Vec3::ZERO, false, true, 0.05);
    assert!(!p.on_ladder);
    assert!(p.vel.y < 0.);
}
