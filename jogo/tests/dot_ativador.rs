use jogo_voxel::{
    block::{
        rail_shape_at, RailShape, ACTIVATOR_RAIL_OFF, ACTIVATOR_RAIL_ON, AIR, LEVER_OFF, LEVER_ON,
        RAIL, STONE,
    },
    chunk::ChunkPos,
    crafting::{recipes, CraftingGrid},
    item::{
        ItemRegistry, ItemStack, ITEM_ACTIVATOR_RAIL, ITEM_IRON_INGOT, ITEM_REDSTONE_TORCH,
        ITEM_STICK,
    },
    math::{IVec3, Vec3},
    minecart::CartFleet,
    raycast::raycast_rail,
    redstone::Redstone,
    save::{game_from_bytes, world_to_bytes},
    world::World,
};

const Y: i32 = 81;
const Z: i32 = 8;
fn rail(x: i32, y: i32) -> IVec3 {
    IVec3::new(x, y, Z)
}
fn base() -> World {
    let mut w = World::new(43);
    for x in 0..26 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, Y - 1, z), STONE);
        }
    }
    w
}
fn load_cart(w: &World, x: i32) -> CartFleet {
    let mut f = CartFleet::default();
    let id = f
        .place(w, rail(x, Y), -std::f32::consts::FRAC_PI_2)
        .unwrap();
    assert!(f.board(w, id, f.carts()[0].record.pos));
    f
}
fn drive(w: &World, f: &mut CartFleet, input: f32, n: usize) -> Option<Vec3> {
    let mut out = None;
    for _ in 0..n {
        let near = f.carts()[0].record.pos;
        f.tick(w, near, input, 0.02);
        if let Some(p) = f.take_safe_ejection() {
            assert!(out.replace(p).is_none());
        }
    }
    out
}
#[test]
fn ativado_ejeta_uma_vez_no_plano_desligado_nao_e_ctrl_funciona() {
    let mut w = base();
    for x in 3..=11 {
        w.set_block_quiet(rail(x, Y), if x == 7 { ACTIVATOR_RAIL_OFF } else { RAIL });
    }
    let mut f = load_cart(&w, 4);
    assert!(drive(&w, &mut f, 1., 160).is_none());
    assert!(f.ridden().is_some());
    assert!(f.disembark(&w).is_some());
    w.set_block_quiet(rail(7, Y), ACTIVATOR_RAIL_ON);
    let mut f = load_cart(&w, 4);
    let exit = drive(&w, &mut f, 1., 160).unwrap();
    assert!((7.0..9.2).contains(&exit.x));
    assert!((81.0..81.2).contains(&exit.y));
    assert!(f.ridden().is_none());
    assert!(f.take_safe_ejection().is_none());
}
#[test]
fn sem_destino_preserva_assento_e_nao_repete_no_mesmo_bloco() {
    let mut w = base();
    let sensor = rail(7, Y);
    w.set_block_quiet(sensor, ACTIVATOR_RAIL_ON);
    for (x, z) in [(6, Z), (8, Z), (7, Z - 1), (7, Z + 1)] {
        for y in Y..=Y + 3 {
            w.set_block_quiet(IVec3::new(x, y, z), STONE);
        }
    }
    let mut f = load_cart(&w, 7);
    assert!(drive(&w, &mut f, 0., 60).is_none());
    assert!(f.ridden().is_some());
    assert!(f.disembark(&w).is_none());
    for y in Y..=Y + 3 {
        w.set_block_quiet(IVec3::new(7, y, Z + 1), AIR);
    }
    assert!(drive(&w, &mut f, 0., 60).is_none());
    assert!(
        f.disembark(&w).is_some(),
        "saída manual não perde contato após tentativa bloqueada"
    );
}
#[test]
fn ativador_em_rampa_sofre_inclinacao_e_ejeta_antes_da_costura() {
    let mut w = base();
    for x in 12..=22 {
        if x >= 16 {
            w.set_block_quiet(rail(x, Y), STONE);
        }
        w.set_block_quiet(
            rail(x, Y + i32::from(x >= 16)),
            if x == 15 { ACTIVATOR_RAIL_ON } else { RAIL },
        );
    }
    let shape = rail_shape_at(|[x, y, z]| w.get_block(IVec3::new(x, y, z)), [15, Y, Z]);
    assert_eq!(shape, RailShape::Ascending(2));
    let mut f = load_cart(&w, 13);
    let exit = drive(&w, &mut f, 1., 170).unwrap();
    assert!((15.0..16.0).contains(&exit.x), "{exit:?}");
    assert_ne!(exit.z, 8.5);
    assert!(f.ridden().is_none());
    assert!(
        f.carts()[0].record.pos.x > 16.,
        "o carrinho continua livre após a ejeção"
    );
}
#[test]
fn apenas_potencia_direta_e_revalida_ao_recarregar() {
    let mut w = base();
    let source = IVec3::new(6, Y, Z + 1);
    w.set_block_quiet(rail(6, Y), ACTIVATOR_RAIL_OFF);
    w.set_block_quiet(rail(7, Y), ACTIVATOR_RAIL_OFF);
    w.set_block_quiet(source, LEVER_ON);
    let mut redstone = Redstone::new();
    redstone.notify(source);
    for _ in 0..10 {
        redstone.tick(&mut w, 0.05);
    }
    assert_eq!(w.get_block(rail(6, Y)), ACTIVATOR_RAIL_ON);
    assert_eq!(w.get_block(rail(7, Y)), ACTIVATOR_RAIL_OFF);
    let hit = raycast_rail(&w, Vec3::new(6.5, 84., 8.5), Vec3::new(0., -1., 0.), 4.).unwrap();
    assert_eq!(hit.id, ACTIVATOR_RAIL_ON);
    w.set_block_quiet(source, LEVER_OFF);
    let mut loaded = game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    assert_eq!(loaded.get_block(rail(6, Y)), ACTIVATOR_RAIL_ON);
    let mut redstone = Redstone::new();
    redstone.revalidate_powered_rails(&loaded, ChunkPos::new(0, 0));
    for _ in 0..10 {
        redstone.tick(&mut loaded, 0.05);
    }
    assert_eq!(loaded.get_block(rail(6, Y)), ACTIVATOR_RAIL_OFF);
}
#[test]
fn ativador_nao_acelera_nem_freia_e_receita_produz_seis() {
    let mut normal = base();
    for x in 3..=12 {
        normal.set_block_quiet(rail(x, Y), RAIL);
    }
    let mut with = base();
    for x in 3..=12 {
        with.set_block_quiet(rail(x, Y), if x == 7 { ACTIVATOR_RAIL_OFF } else { RAIL });
    }
    let mut a = load_cart(&normal, 4);
    let mut b = load_cart(&with, 4);
    drive(&normal, &mut a, 1., 70);
    drive(&with, &mut b, 1., 70);
    assert_eq!(a.carts()[0].record, b.carts()[0].record);
    assert_eq!(a.carts()[0].speed, b.carts()[0].speed);
    let reg = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    for i in [0, 2, 3, 5, 6, 8] {
        grid.cells[i] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 1));
    }
    for i in [1, 7] {
        grid.cells[i] = Some(ItemStack::new(&reg, ITEM_STICK, 1));
    }
    grid.cells[4] = Some(ItemStack::new(&reg, ITEM_REDSTONE_TORCH, 1));
    assert_eq!(
        grid.craft_once(&recipes(), &reg),
        Some(ItemStack::new(&reg, ITEM_ACTIVATOR_RAIL, 6))
    );
    assert_eq!(
        (
            ACTIVATOR_RAIL_OFF.0,
            ACTIVATOR_RAIL_ON.0,
            ITEM_ACTIVATOR_RAIL.0
        ),
        (291, 292, 632)
    );
}
