use jogo_voxel::{
    block::{fluid_block, FluidKind, STONE, WATER},
    boat::{BoatArchiveError, BoatFleet, BoatRecord, HALF_WIDTH, MAX_BOATS},
    crafting::{recipes, CraftingGrid},
    dimension::Dimension,
    item::{ItemRegistry, ItemStack, ITEM_OAK_BOAT, ITEM_PLANKS},
    math::{IVec3, Vec3},
    save::{game_from_bytes, game_to_bytes_dimensions, world_to_bytes, SaveError, SaveExtras},
    world::World,
};

const ORIGIN: Vec3 = Vec3::new(8.5, 81.7, 8.5);
fn pool() -> World {
    let mut world = World::new(11);
    for x in 0..16 {
        for z in 0..16 {
            world.set_block_quiet(IVec3::new(x, 80, z), STONE);
            world.set_block_quiet(IVec3::new(x, 81, z), WATER);
        }
    }
    world
}
fn advance(world: &World, fleet: &mut BoatFleet, wish: Vec3, ticks: usize) {
    for _ in 0..ticks {
        fleet.tick(world, ORIGIN, wish, 1. / 60.);
    }
}
fn wall(world: &mut World, x: i32) {
    for z in 0..16 {
        for y in 81..=84 {
            world.set_block_quiet(IVec3::new(x, y, z), STONE);
        }
    }
}
#[test]
fn receita_u_id_e_estado_nao_empilhaveis() {
    let reg = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    for idx in [0, 2, 3, 4, 5] {
        grid.cells[idx] = Some(ItemStack::new(&reg, ITEM_PLANKS, 1));
    }
    assert_eq!(ITEM_OAK_BOAT.0, 627);
    assert_eq!(reg.get(ITEM_OAK_BOAT).unwrap().max_stack, 1);
    assert_eq!(
        grid.craft_once(&recipes(), &reg),
        Some(ItemStack::new(&reg, ITEM_OAK_BOAT, 1))
    );
    assert!(grid.craft_once(&recipes(), &reg).is_none());
}
#[test]
fn coloca_mira_oclusao_empaque_e_desembarque_na_agua_sem_clonar() {
    let mut w = pool();
    assert!(BoatFleet::default()
        .place(&w, Vec3::new(39., 81., 39.), 0.)
        .is_none());
    let mut f = BoatFleet::default();
    let east = -std::f32::consts::FRAC_PI_2;
    let id = f.place(&w, ORIGIN, east).unwrap();
    assert!(f.place(&w, ORIGIN, east).is_none());
    let eye = Vec3::new(5.5, 82., 8.5);
    let aim = Vec3::new(1., 0., 0.);
    assert_eq!(f.target(&w, eye, aim, 4.), Some(id));
    wall(&mut w, 6);
    assert_eq!(f.target(&w, eye, aim, 4.), None);
    assert!(!f.board(&w, id, Vec3::new(eye.x, 81.72, eye.z)));
    wall(&mut w, 11);
    assert!(f.board(&w, id, ORIGIN));
    assert!(f.remove(id).is_none());
    advance(&w, &mut f, Vec3::new(0., 0., 1.), 120);
    let p = f.boats()[0].record.pos;
    assert!(p.x > ORIGIN.x + 1.5 && p.x + HALF_WIDTH <= 11.001, "{p:?}");
    assert_eq!(f.ridden(), Some(id));
    assert!(f.disembark(&w).is_some());
    assert_eq!(f.ridden(), None);
    assert_eq!(f.remove(id).unwrap().id, id);
    assert!(f.remove(id).is_none());
}
#[test]
fn remos_viram_sem_strafe_e_corrente_move_barco_vazio() {
    let mut w = pool();
    let mut f = BoatFleet::default();
    let id = f.place(&w, ORIGIN, 0.).unwrap();
    assert!(f.board(&w, id, ORIGIN));
    advance(&w, &mut f, Vec3::new(1., 0., 0.), 30);
    assert!(f.boats()[0].record.yaw > 4.0);
    assert_eq!(f.boats()[0].record.pos.x, ORIGIN.x);
    assert_eq!(f.boats()[0].record.pos.z, ORIGIN.z);
    f.detach();
    for z in 6..=11 {
        w.set_block_quiet(
            IVec3::new(9, 81, z),
            fluid_block(FluidKind::Water, 2, false),
        );
    }
    advance(&w, &mut f, Vec3::ZERO, 20);
    assert!(f.boats()[0].record.pos.x > ORIGIN.x + 0.05);
    let old = f.boats()[0];
    f.tick(&w, Vec3::new(200., 82., 200.), Vec3::ZERO, 0.05);
    assert_eq!(f.boats()[0], old);
}
fn empty_extras() -> SaveExtras<'static> {
    SaveExtras {
        furnaces: Box::leak(Box::default()),
        chests: Box::leak(Box::default()),
        button_timers: Box::leak(Box::default()),
        enchanting: Box::leak(Box::default()),
        anvils: Box::leak(Box::default()),
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    }
}
fn crc(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
        }
    }
    !crc
}
fn resign(v: &mut Vec<u8>) {
    let sum = crc(v);
    v.extend_from_slice(&sum.to_le_bytes());
}
fn boat(id: u32, x: f32) -> BoatRecord {
    BoatRecord {
        id,
        pos: Vec3::new(x, 82., 7.),
        yaw: 2.0,
    }
}
#[test]
fn bot1_preserva_arquivo_vazio_e_dimensoes_sem_restaurar_assento() {
    let mut ow = pool();
    let mut other = World::new_dimension(11, Dimension::Infernal);
    let ex = empty_extras();
    let before = game_to_bytes_dimensions(11, &other, None, &ex, &[(&ow, &ex)]);
    ow.set_boat_records(&[boat(17, -7.)]).unwrap();
    other.set_boat_records(&[boat(17, 8.)]).unwrap();
    let bytes = game_to_bytes_dimensions(11, &other, None, &ex, &[(&ow, &ex)]);
    let mut back = game_from_bytes(&bytes).unwrap();
    let mut f = BoatFleet::default();
    assert_eq!(back.others[0].world.boat_records(), &[boat(17, -7.)]);
    assert!(f.restore(&back.world.take_boat_records()));
    assert_eq!(f.boats()[0].record, boat(17, 8.));
    assert!(f.ridden().is_none());
    assert!(back.world.take_boat_records().is_empty());
    back.others[0].world.take_boat_records();
    assert_eq!(
        before,
        game_to_bytes_dimensions(11, &back.world, None, &ex, &[(&back.others[0].world, &ex)])
    );
}
#[test]
fn bot1_rejeita_limites_nan_ids_e_cauda_truncada() {
    let mut world = pool();
    let ok = [boat(3, 1.), boat(4, 2.)];
    world.set_boat_records(&ok).unwrap();
    assert_eq!(
        world.set_boat_records(&vec![boat(3, 1.); MAX_BOATS + 1]),
        Err(BoatArchiveError::TooMany)
    );
    assert_eq!(
        world.set_boat_records(&[boat(3, 1.), boat(3, 2.)]),
        Err(BoatArchiveError::DuplicateId)
    );
    assert_eq!(
        world.set_boat_records(&[boat(3, f32::NAN)]),
        Err(BoatArchiveError::Invalid)
    );
    assert_eq!(
        world.set_boat_records(&[boat(0, 1.)]),
        Err(BoatArchiveError::Invalid)
    );
    assert_eq!(world.boat_records(), &ok);
    let mut bytes = world_to_bytes(&world);
    let i = bytes.windows(4).rposition(|tag| tag == b"BOT1").unwrap();
    let mut truncated = bytes[..bytes.len() - 5].to_vec();
    resign(&mut truncated);
    assert!(matches!(
        game_from_bytes(&truncated),
        Err(SaveError::Truncated)
    ));
    bytes.truncate(bytes.len() - 4);
    bytes[i + 32..i + 36].copy_from_slice(&3u32.to_le_bytes());
    resign(&mut bytes);
    assert!(matches!(
        game_from_bytes(&bytes),
        Err(SaveError::CorruptChunk)
    ));
}

#[test]
fn mira_de_colocacao_pega_fluxo_e_respeita_teto() {
    let mut w = pool();
    for x in 6..=10 {
        for z in 6..=10 {
            w.set_block_quiet(
                IVec3::new(x, 81, z),
                fluid_block(FluidKind::Water, 3, false),
            );
        }
    }
    let eye = Vec3::new(8.5, 85., 8.5);
    let down = Vec3::new(0., -1., 0.);
    let hit = jogo_voxel::boat::water_target(&w, eye, down, 5.).unwrap();
    assert!(hit.y > 81.0 && hit.y < 81.875);
    assert!(BoatFleet::default().place(&w, hit, 0.).is_some());
    w.set_block_quiet(IVec3::new(8, 83, 8), STONE);
    assert!(jogo_voxel::boat::water_target(&w, eye, down, 5.).is_none());
}

#[test]
fn casco_so_cede_apos_golpes_validos_e_recolhe_uma_vez() {
    use jogo_voxel::boat::BoatHit;
    let w = pool();
    let mut f = BoatFleet::default();
    let id = f.place(&w, ORIGIN, 0.).unwrap();
    assert_eq!(f.hit(id, f32::NAN, false), BoatHit::Ignored);
    assert_eq!(f.hit(id, 0., false), BoatHit::Ignored);
    for _ in 0..4 {
        assert_eq!(f.hit(id, 1., false), BoatHit::Hit);
        assert_eq!(f.boats().len(), 1);
    }
    assert!(matches!(f.hit(id, 1., false), BoatHit::Broken(b) if b.id == id));
    assert_eq!(f.hit(id, 1., false), BoatHit::Ignored);
    assert!(f.boats().is_empty());

    let id = f.place(&w, ORIGIN, 0.).unwrap();
    assert!(f.board(&w, id, ORIGIN));
    assert_eq!(f.hit(id, 5., false), BoatHit::Ignored);
    f.detach();
    assert!(matches!(f.hit(id, 1., true), BoatHit::Broken(b) if b.id == id));
}

#[test]
fn dano_do_casco_dissipa_e_nao_altera_bot1() {
    use jogo_voxel::boat::BoatHit;
    let mut w = pool();
    let mut f = BoatFleet::default();
    let id = f.place(&w, ORIGIN, 0.).unwrap();
    let rows: Vec<_> = f.records().collect();
    w.set_boat_records(&rows).unwrap();
    let bytes = world_to_bytes(&w);
    assert_eq!(f.hit(id, 4., false), BoatHit::Hit);
    assert_eq!(f.records().collect::<Vec<_>>(), rows);
    w.set_boat_records(&f.records().collect::<Vec<_>>()).unwrap();
    assert_eq!(world_to_bytes(&w), bytes);
    let reopened = jogo_voxel::save::world_from_bytes(&bytes).unwrap();
    let mut reload = BoatFleet::default();
    assert!(reload.restore(reopened.boat_records()));
    assert_eq!(reload.hit(id, 1., false), BoatHit::Hit);
    for _ in 0..3 {
        assert_eq!(f.hit(id, 0., false), BoatHit::Ignored);
    }
    for _ in 0..20 {
        f.tick(&w, ORIGIN, Vec3::ZERO, 0.1);
    }
    assert_eq!(f.hit(id, 4., false), BoatHit::Hit);
    assert!(matches!(f.hit(id, 1., false), BoatHit::Broken(_)));
}
