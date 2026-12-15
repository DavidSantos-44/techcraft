use jogo_voxel::{
    block::{
        rail_shape_at, wire_block, wire_power, RailShape, AIR, DETECTOR_RAIL_OFF, DETECTOR_RAIL_ON,
        POWERED_RAIL_OFF, POWERED_RAIL_ON, RAIL, REDSTONE_LAMP_OFF, REDSTONE_LAMP_ON, STONE,
    },
    chunk::ChunkPos,
    crafting::{recipes, CraftingGrid},
    item::{
        ItemRegistry, ItemStack, ITEM_DETECTOR_RAIL, ITEM_IRON_INGOT, ITEM_PRESSURE_PLATE,
        ITEM_REDSTONE,
    },
    math::{IVec3, Vec3},
    minecart::{CartFleet, DetectorContact},
    redstone::{power_at, Redstone},
    save::{game_from_bytes, world_to_bytes},
    world::World,
};

const Y: i32 = 81;
const Z: i32 = 8;
fn track(x: i32, y: i32) -> IVec3 {
    IVec3::new(x, y, Z)
}
fn pos(x: f32, y: f32) -> Vec3 {
    Vec3::new(x, y, 8.5)
}
fn base() -> World {
    let mut w = World::new(88);
    for x in 0..30 {
        for z in 6..12 {
            w.set_block_quiet(IVec3::new(x, Y - 1, z), STONE);
        }
    }
    w
}
fn drain(f: &mut CartFleet, r: &mut Redstone, w: &mut World) -> Vec<IVec3> {
    r.apply_detector_contacts(w, f.take_detector_events())
}
fn run(r: &mut Redstone, w: &mut World, n: usize) {
    for _ in 0..n {
        r.tick(w, 0.05);
    }
}
fn touch(id: u32, p: Option<IVec3>) -> DetectorContact {
    DetectorContact {
        cart_id: id,
        cell: p,
    }
}

#[test]
fn permanece_ligado_com_dois_contatos_e_solta_vinte_ticks_depois_do_ultimo() {
    let mut w = base();
    let mut r = Redstone::new();
    let sensor = track(5, Y);
    w.set_block_quiet(sensor, DETECTOR_RAIL_OFF);
    assert_eq!(
        r.apply_detector_contacts(&mut w, [touch(1, Some(sensor)), touch(2, Some(sensor))]),
        vec![sensor]
    );
    assert!(r
        .apply_detector_contacts(&mut w, [touch(1, Some(sensor)), touch(1, None)])
        .is_empty());
    run(&mut r, &mut w, 30);
    assert_eq!(w.get_block(sensor), DETECTOR_RAIL_ON);
    r.apply_detector_contacts(&mut w, [touch(2, None), touch(2, None)]);
    run(&mut r, &mut w, 19);
    assert_eq!(w.get_block(sensor), DETECTOR_RAIL_ON);
    run(&mut r, &mut w, 1);
    assert_eq!(w.get_block(sensor), DETECTOR_RAIL_OFF);
    assert_eq!(r.pending(), 0);
}
#[test]
fn carrinho_estacionado_ativa_fio_lampada_e_energizado_no_mesmo_circuito() {
    let mut w = base();
    let mut r = Redstone::new();
    let mut f = CartFleet::default();
    let sensor = track(5, Y);
    let powered = track(6, Y);
    let dust = IVec3::new(5, Y, Z + 1);
    let lamp = IVec3::new(5, Y, Z + 2);
    w.set_block_quiet(sensor, DETECTOR_RAIL_OFF);
    w.set_block_quiet(powered, POWERED_RAIL_OFF);
    w.set_block_quiet(dust, wire_block(0));
    w.set_block_quiet(lamp, REDSTONE_LAMP_OFF);
    let id = f.place(&w, sensor, 0.).unwrap();
    assert_eq!(drain(&mut f, &mut r, &mut w), vec![sensor]);
    for _ in 0..60 {
        f.tick(&w, pos(5.5, 81.), 0., 0.05);
        assert!(f.take_detector_events().is_empty());
        r.tick(&mut w, 0.05);
    }
    assert_eq!(wire_power(w.get_block(dust)), Some(15));
    assert_eq!(power_at(&w, powered), 15);
    assert_eq!(w.get_block(powered), POWERED_RAIL_ON);
    assert_eq!(w.get_block(lamp), REDSTONE_LAMP_ON);
    assert!(f.remove(id).is_some());
    assert!(f.remove(id).is_none());
    assert!(drain(&mut f, &mut r, &mut w).is_empty());
    run(&mut r, &mut w, 21);
    assert_eq!(w.get_block(sensor), DETECTOR_RAIL_OFF);
    assert_eq!(wire_power(w.get_block(dust)), Some(0));
    assert_eq!(w.get_block(lamp), REDSTONE_LAMP_OFF);
    assert_eq!(w.get_block(powered), POWERED_RAIL_OFF);
}
#[test]
fn rampa_na_costura_emite_contato_da_base_e_nao_transmite_como_trilho_de_potencia() {
    let mut w = base();
    for x in 12..=22 {
        if x >= 16 {
            w.set_block_quiet(track(x, Y), STONE);
        }
        w.set_block_quiet(
            track(x, Y + i32::from(x >= 16)),
            if x == 15 { DETECTOR_RAIL_OFF } else { RAIL },
        );
    }
    let sensor = track(15, Y);
    assert_eq!(
        rail_shape_at(|[x, y, z]| w.get_block(IVec3::new(x, y, z)), [15, Y, Z]),
        RailShape::Ascending(2)
    );
    let mut f = CartFleet::default();
    let id = f
        .place(&w, track(13, Y), -std::f32::consts::FRAC_PI_2)
        .unwrap();
    assert!(f.board(&w, id, f.carts()[0].record.pos));
    let mut r = Redstone::new();
    let mut contacts = Vec::new();
    for _ in 0..120 {
        f.tick(&w, pos(15.5, 81.), 1., 0.02);
        let events = f.take_detector_events();
        contacts.extend_from_slice(&events);
        r.apply_detector_contacts(&mut w, events);
        r.tick(&mut w, 0.02);
    }
    assert_eq!(contacts, vec![touch(id, Some(sensor)), touch(id, None)]);
    assert!(f.carts()[0].record.pos.x > 17.0);
    run(&mut r, &mut w, 20);
    assert_eq!(w.get_block(sensor), DETECTOR_RAIL_OFF);
}
#[test]
fn recarga_revalida_on_persistido_com_ou_sem_carrinho_e_nao_faz_fantasma() {
    let mut w = base();
    let sensor = track(18, Y);
    w.set_block_quiet(sensor, DETECTOR_RAIL_ON);
    let mut cart = CartFleet::default();
    cart.place(&w, sensor, 0.).unwrap();
    assert!(w.set_cart_records(&cart.records().collect::<Vec<_>>()));
    let encoded = world_to_bytes(&w);
    let mut loaded = game_from_bytes(&encoded).unwrap().world;
    let mut f = CartFleet::default();
    let mut r = Redstone::new();
    let chunk = ChunkPos::new(1, 0);
    assert!(f.restore(&loaded.take_cart_records()));
    f.refresh_detector_chunk(&loaded, chunk);
    drain(&mut f, &mut r, &mut loaded);
    r.revalidate_detector_chunk(&loaded, chunk);
    run(&mut r, &mut loaded, 30);
    assert_eq!(loaded.get_block(sensor), DETECTOR_RAIL_ON);
    let removed = loaded.remove_chunk(chunk).unwrap();
    f.refresh_detector_chunk(&loaded, chunk);
    drain(&mut f, &mut r, &mut loaded);
    run(&mut r, &mut loaded, 30);
    assert_eq!(loaded.get_block(sensor), AIR);
    loaded.insert_chunk(removed);
    let id = f.carts()[0].record.id;
    assert!(f.remove(id).is_some());
    f.refresh_detector_chunk(&loaded, chunk);
    drain(&mut f, &mut r, &mut loaded);
    r.revalidate_detector_chunk(&loaded, chunk);
    run(&mut r, &mut loaded, 1);
    assert_eq!(loaded.get_block(sensor), DETECTOR_RAIL_OFF);
}
#[test]
fn receita_e_identificadores() {
    let reg = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    for i in [0, 2, 3, 5, 6, 8] {
        grid.cells[i] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 1));
    }
    grid.cells[4] = Some(ItemStack::new(&reg, ITEM_PRESSURE_PLATE, 1));
    grid.cells[7] = Some(ItemStack::new(&reg, ITEM_REDSTONE, 1));
    assert_eq!(
        grid.craft_once(&recipes(), &reg),
        Some(ItemStack::new(&reg, ITEM_DETECTOR_RAIL, 6))
    );
    assert_eq!(
        (
            DETECTOR_RAIL_OFF.0,
            DETECTOR_RAIL_ON.0,
            ITEM_DETECTOR_RAIL.0
        ),
        (289, 290, 631)
    );
    assert_eq!(
        reg.get(ITEM_DETECTOR_RAIL).unwrap().places,
        Some(DETECTOR_RAIL_OFF)
    );
}
