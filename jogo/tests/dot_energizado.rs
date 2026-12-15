use jogo_voxel::{
    block::{
        is_rail, rail_shape_at, RailShape, LEVER_OFF, LEVER_ON, POWERED_RAIL_OFF, POWERED_RAIL_ON,
        RAIL, STONE,
    },
    chunk::ChunkPos,
    crafting::{recipes, CraftingGrid},
    item::{
        ItemRegistry, ItemStack, ITEM_GOLD_INGOT, ITEM_POWERED_RAIL, ITEM_REDSTONE, ITEM_STICK,
    },
    math::{IVec3, Vec3},
    meshing::mesh_chunk,
    minecart::CartFleet,
    raycast::raycast_rail,
    redstone::{power_at, Redstone},
    save::{game_from_bytes, world_to_bytes},
    texture::{TILE_POWERED_RAIL_OFF, TILE_POWERED_RAIL_ON},
    world::World,
};
const Y: i32 = 81;
const Z: i32 = 8;
fn rail(x: i32, y: i32) -> IVec3 {
    IVec3::new(x, y, Z)
}
fn base() -> World {
    let mut w = World::new(20);
    for x in 0..=30 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, Y - 1, z), STONE);
        }
    }
    w
}
fn shape(w: &World, x: i32, y: i32) -> RailShape {
    rail_shape_at(|[x, y, z]| w.get_block(IVec3::new(x, y, z)), [x, y, Z])
}
fn settle(rs: &mut Redstone, w: &mut World, mut callback: impl FnMut(IVec3, &World)) {
    for _ in 0..200 {
        let changed = rs.tick(w, 0.05);
        for p in changed {
            callback(p, w);
        }
        if rs.pending() == 0 {
            return;
        }
    }
    panic!("fila não convergiu");
}
#[test]
fn oito_ligacoes_nao_nove_e_desliga_ao_perder_fonte() {
    let mut w = base();
    for x in 2..=15 {
        w.set_block_quiet(rail(x, Y), POWERED_RAIL_OFF);
    }
    let source = IVec3::new(2, Y, Z - 1);
    w.set_block_quiet(source, LEVER_OFF);
    let mut rs = Redstone::new();
    assert_eq!(rs.toggle_lever(&mut w, source), Some(true));
    settle(&mut rs, &mut w, |_, _| {});
    for x in 2..=10 {
        assert_eq!(w.get_block(rail(x, Y)), POWERED_RAIL_ON, "x={x}");
    }
    assert_eq!(w.get_block(rail(11, Y)), POWERED_RAIL_OFF);
    assert_eq!(power_at(&w, rail(9, Y)), 0, "variante ON não é fonte");
    assert_eq!(rs.toggle_lever(&mut w, source), Some(false));
    settle(&mut rs, &mut w, |_, _| {});
    for x in 2..=15 {
        assert_eq!(w.get_block(rail(x, Y)), POWERED_RAIL_OFF, "x={x}");
    }
}
#[test]
fn rampa_conduz_na_costura_e_fila_revalida_cache_ao_reabrir() {
    let mut w = base();
    for x in 13..=24 {
        if x >= 16 {
            w.set_block_quiet(rail(x, Y), STONE);
        }
        w.set_block_quiet(rail(x, Y + i32::from(x >= 16)), POWERED_RAIL_OFF);
    }
    let source = IVec3::new(13, Y, Z + 1);
    w.set_block_quiet(source, LEVER_ON);
    let mut rs = Redstone::new();
    rs.notify(source);
    settle(&mut rs, &mut w, |_, _| {});
    assert_eq!(shape(&w, 15, Y), RailShape::Ascending(2));
    assert_eq!(w.get_block(rail(16, Y + 1)), POWERED_RAIL_ON);
    assert_eq!(w.get_block(rail(21, Y + 1)), POWERED_RAIL_ON);
    assert_eq!(w.get_block(rail(22, Y + 1)), POWERED_RAIL_OFF);
    // Simula um arquivo salvo antes de consumir o evento de desligamento.
    w.set_block_quiet(source, LEVER_OFF);
    let mut back = game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    assert_eq!(back.get_block(rail(16, Y + 1)), POWERED_RAIL_ON);
    let mut rs = Redstone::new();
    rs.revalidate_powered_rails(&back, ChunkPos::new(0, 0));
    rs.revalidate_powered_rails(&back, ChunkPos::new(1, 0));
    settle(&mut rs, &mut back, |_, _| {});
    assert_eq!(back.get_block(rail(16, Y + 1)), POWERED_RAIL_OFF);
    assert_eq!(back.get_block(rail(21, Y + 1)), POWERED_RAIL_OFF);
}
#[test]
fn comum_interrompe_potencia_e_energizado_nao_desvia_em_curva() {
    let mut w = base();
    for x in 2..=10 {
        w.set_block_quiet(rail(x, Y), POWERED_RAIL_OFF);
    }
    w.set_block_quiet(rail(6, Y), RAIL);
    let source = IVec3::new(2, Y, Z + 1);
    w.set_block_quiet(source, LEVER_ON);
    let mut rs = Redstone::new();
    rs.notify(source);
    settle(&mut rs, &mut w, |_, _| {});
    assert_eq!(w.get_block(rail(5, Y)), POWERED_RAIL_ON);
    assert_eq!(w.get_block(rail(6, Y)), RAIL);
    assert_eq!(w.get_block(rail(7, Y)), POWERED_RAIL_OFF);
    w.set_block_quiet(IVec3::new(8, Y, 12), POWERED_RAIL_OFF);
    w.set_block_quiet(IVec3::new(8, Y, 11), RAIL);
    w.set_block_quiet(IVec3::new(9, Y, 12), RAIL);
    assert_eq!(
        rail_shape_at(|[x, y, z]| w.get_block(IVec3::new(x, y, z)), [8, Y, 12]),
        RailShape::NorthSouth
    );
}
fn drive(w: &World, f: &mut CartFleet, input: f32, n: usize) {
    for _ in 0..n {
        let near = f.carts()[0].record.pos;
        f.tick(w, near, input, 0.02);
    }
}
#[test]
fn parte_contra_bloco_se_ligado_e_para_em_trilho_desligado() {
    let mut w = base();
    w.set_block_quiet(rail(2, Y), STONE);
    for x in 3..=12 {
        w.set_block_quiet(rail(x, Y), POWERED_RAIL_OFF);
    }
    let mut carts = CartFleet::default();
    carts
        .place(&w, rail(3, Y), -std::f32::consts::FRAC_PI_2)
        .unwrap();
    drive(&w, &mut carts, 0., 15);
    assert_eq!(carts.carts()[0].record.pos.x, 3.5);
    let lever = IVec3::new(3, Y, Z - 1);
    w.set_block_quiet(lever, LEVER_ON);
    let mut rs = Redstone::new();
    rs.notify(lever);
    settle(&mut rs, &mut w, |p, w| {
        if w.get_block(p) == POWERED_RAIL_ON {
            carts.wake_powered_rail(p);
        }
    });
    drive(&w, &mut carts, 0., 60);
    let speed = carts.carts()[0].speed.abs();
    assert!(
        carts.carts()[0].record.pos.x > 6.0 && speed > 5.5,
        "{:?}",
        carts.carts()[0]
    );
    assert_eq!(rs.toggle_lever(&mut w, lever), Some(false));
    settle(&mut rs, &mut w, |_, _| {});
    drive(&w, &mut carts, 0., 88);
    assert_eq!(carts.carts()[0].speed, 0.);
    assert!(carts.carts()[0].record.pos.x < 12.0);
}
#[test]
fn receita_ids_mira_e_duas_camadas_proprias() {
    let reg = ItemRegistry::new();
    let mut g = CraftingGrid::new(3, 3);
    for idx in [0, 2, 3, 5, 6, 8] {
        g.cells[idx] = Some(ItemStack::new(&reg, ITEM_GOLD_INGOT, 1));
    }
    g.cells[4] = Some(ItemStack::new(&reg, ITEM_STICK, 1));
    g.cells[7] = Some(ItemStack::new(&reg, ITEM_REDSTONE, 1));
    assert_eq!(
        g.craft_once(&recipes(), &reg),
        Some(ItemStack::new(&reg, ITEM_POWERED_RAIL, 6))
    );
    assert_eq!(
        (POWERED_RAIL_OFF.0, POWERED_RAIL_ON.0, ITEM_POWERED_RAIL.0),
        (287, 288, 630)
    );
    assert_eq!(
        reg.get(ITEM_POWERED_RAIL).unwrap().places,
        Some(POWERED_RAIL_OFF)
    );
    assert!(is_rail(POWERED_RAIL_ON) && is_rail(POWERED_RAIL_OFF));
    let mut w = base();
    w.set_block_quiet(rail(4, Y), POWERED_RAIL_OFF);
    w.set_block_quiet(rail(5, Y), POWERED_RAIL_ON);
    let mesh = mesh_chunk(
        w.chunk(ChunkPos::new(0, 0)).unwrap(),
        &w.registry,
        |p| w.get_block(p),
        |_| (15, 0),
    );
    let tiles: Vec<_> = mesh.vertices.iter().map(|v| v.tile).collect();
    assert!(
        tiles.contains(&u32::from(TILE_POWERED_RAIL_OFF))
            && tiles.contains(&u32::from(TILE_POWERED_RAIL_ON))
    );
    let hit = raycast_rail(&w, Vec3::new(5.5, 85., 8.5), Vec3::new(0., -1., 0.), 6.).unwrap();
    assert_eq!(hit.id, POWERED_RAIL_ON);
}
