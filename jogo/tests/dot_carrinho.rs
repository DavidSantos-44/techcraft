use jogo_voxel::{
    block::{AIR, RAIL, STONE},
    boat::BoatRecord,
    crafting::{recipes, CraftingGrid},
    dimension::Dimension,
    item::{ItemRegistry, ItemStack, ITEM_IRON_INGOT, ITEM_MINECART, ITEM_SHIELD},
    math::{IVec3, Vec3},
    minecart::{CartFleet, CartRecord, HALF_WIDTH},
    save::{
        game_from_bytes, game_to_bytes, game_to_bytes_dimensions, PlayerSave, SaveError, SaveExtras,
    },
    survival::SurvivalState,
    world::World,
};

const Y: i32 = 81;
fn at(x: i32, z: i32) -> IVec3 {
    IVec3::new(x, Y, z)
}
fn flat() -> World {
    let mut w = World::new(2);
    for x in 0..16 {
        for z in 0..16 {
            w.set_block_quiet(IVec3::new(x, Y - 1, z), STONE);
        }
    }
    w
}
fn ticks(f: &mut CartFleet, w: &World, aim: f32, n: usize) {
    for _ in 0..n {
        f.tick(w, Vec3::new(8.5, 81., 8.5), aim, 0.025);
    }
}
fn east() -> f32 {
    -std::f32::consts::FRAC_PI_2
}

#[test]
fn reta_falha_e_retoma_sem_sair_do_caminho_e_desembarque_seco() {
    let mut w = flat();
    for x in 2..=12 {
        if x != 7 {
            w.set_block_quiet(at(x, 8), RAIL);
        }
    }
    let mut f = CartFleet::default();
    assert!(f.place(&w, at(2, 7), east()).is_none());
    let id = f.place(&w, at(3, 8), east()).unwrap();
    assert!(f.place(&w, at(3, 8), east()).is_none());
    let start = f.carts()[0].record.pos;
    assert!(f.board(&w, id, start));
    ticks(&mut f, &w, 1., 180);
    let stopped = f.carts()[0].record.pos;
    assert!(stopped.x > 6.5 && stopped.x < 7.0, "{stopped:?}");
    assert_eq!(stopped.z, 8.5);
    assert_eq!(f.carts()[0].speed, 0.);
    w.set_block_quiet(at(7, 8), RAIL);
    ticks(&mut f, &w, 1., 50);
    assert!(f.carts()[0].record.pos.x > 9.);
    let pos = f.disembark(&w).unwrap();
    assert_eq!(f.ridden(), None);
    assert!(pos.y > 81. && pos.y < 81.2);
    assert_eq!(f.remove(id).unwrap().id, id);
    assert!(f.remove(id).is_none());
}

#[test]
fn termina_curva_na_perna_sul_e_nao_passa_parede_ou_rampa_inexistente() {
    let mut w = flat();
    for x in 2..=7 {
        w.set_block_quiet(at(x, 6), RAIL);
    }
    for z in 7..=10 {
        w.set_block_quiet(at(7, z), RAIL);
    }
    w.set_block_quiet(at(7, 11), STONE); // trilho um bloco acima não é ligação
    w.set_block_quiet(IVec3::new(7, 83, 11), RAIL);
    let mut f = CartFleet::default();
    let id = f.place(&w, at(3, 6), east()).unwrap();
    assert!(f.board(&w, id, f.carts()[0].record.pos));
    ticks(&mut f, &w, 1., 200);
    let pos = f.carts()[0].record.pos;
    assert!(
        (pos.x - 7.5).abs() < 0.0001 && pos.z > 10. && pos.z + HALF_WIDTH <= 11.0,
        "{pos:?}"
    );
    assert_eq!(pos.y, 81.0625);
    let yaw = f.carts()[0].record.yaw;
    assert!((yaw - std::f32::consts::PI).abs() < 0.0001, "{yaw:?}");
    w.set_block_quiet(at(7, 11), RAIL);
    w.set_block_quiet(IVec3::new(7, 83, 11), AIR);
    w.set_block_quiet(at(7, 12), RAIL);
    ticks(&mut f, &w, 1., 45);
    assert!(f.carts()[0].record.pos.z > 11.5);
}

#[test]
fn alvo_antes_da_parede_e_receita_cinco_ferros() {
    let mut w = flat();
    w.set_block_quiet(at(8, 8), RAIL);
    let mut f = CartFleet::default();
    let id = f.place(&w, at(8, 8), 0.).unwrap();
    let eye = Vec3::new(5.5, 81.4, 8.5);
    let target = Vec3::new(1., 0., 0.);
    assert_eq!(f.target(&w, eye, target, 4.0), Some(id));
    w.set_block_quiet(at(7, 8), STONE);
    assert_eq!(f.target(&w, eye, target, 4.0), None);
    assert!(!f.board(&w, id, eye));
    let reg = ItemRegistry::new();
    let mut g = CraftingGrid::new(3, 3);
    for index in [0, 2, 3, 4, 5] {
        g.cells[index] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 1));
    }
    assert_eq!(ITEM_MINECART.0, 629);
    assert_eq!(reg.get(ITEM_MINECART).unwrap().max_stack, 1);
    assert_eq!(
        g.craft_once(&recipes(), &reg),
        Some(ItemStack::new(&reg, ITEM_MINECART, 1))
    );
    assert!(g.cells.iter().all(Option::is_none));
}
fn archive(id: u32, x: f32) -> CartRecord {
    CartRecord {
        id,
        pos: Vec3::new(x, 81.0625, 8.5),
        yaw: 0.,
    }
}
fn extra() -> SaveExtras<'static> {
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
#[test]
fn crt1_coexiste_com_bot1_off1_e_nao_descarta_carrinho_sem_chunk() {
    let reg = ItemRegistry::new();
    let mut ow = flat();
    let mut nether = World::new_dimension(2, Dimension::Infernal);
    let mut st = SurvivalState::new();
    let shield = ItemStack::new(&reg, ITEM_SHIELD, 1);
    st.set_offhand(Some(shield), &reg).unwrap();
    let ex = extra();
    let p = PlayerSave::new(
        Vec3::new(8.5, 81., 8.5),
        0.,
        0.,
        Vec3::new(8.5, 81., 8.5),
        st,
    );
    let boat = BoatRecord {
        id: 4,
        pos: Vec3::new(3., 81., 8.),
        yaw: 0.,
    };
    ow.set_boat_records(&[boat]).unwrap();
    let empty = game_to_bytes_dimensions(2, &ow, Some(&p), &ex, &[(&nether, &ex)]);
    assert!(ow.set_cart_records(&[archive(4, 8.5)]));
    assert!(nether.set_cart_records(&[archive(4, -102.5)]));
    let bytes = game_to_bytes_dimensions(2, &ow, Some(&p), &ex, &[(&nether, &ex)]);
    let mut got = game_from_bytes(&bytes).unwrap();
    assert_eq!(got.world.boat_records(), &[boat]);
    assert_eq!(got.player.unwrap().survival.offhand(), Some(shield));
    assert_eq!(got.world.take_cart_records(), vec![archive(4, 8.5)]);
    assert_eq!(got.others[0].world.cart_records(), &[archive(4, -102.5)]);
    let mut f = CartFleet::default();
    assert!(f.restore(&got.others[0].world.take_cart_records()));
    ticks(&mut f, &got.others[0].world, 1., 80);
    assert_eq!(f.records().collect::<Vec<_>>(), vec![archive(4, -102.5)]);
    assert_eq!(
        game_to_bytes_dimensions(2, &got.world, Some(&p), &ex, &[(&got.others[0].world, &ex)]),
        empty
    );
}
fn resign(bytes: &mut Vec<u8>) {
    let mut crc = !0u32;
    for &b in &*bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
        }
    }
    bytes.extend_from_slice(&(!crc).to_le_bytes());
}
#[test]
fn crt1_invalido_ou_truncado_nao_abre_nem_troca_snapshot() {
    let mut w = flat();
    let ok = [archive(2, 1.5), archive(3, 2.5)];
    assert!(w.set_cart_records(&ok));
    assert!(!w.set_cart_records(&[archive(4, f32::NAN)]));
    assert!(!w.set_cart_records(&[archive(4, 1.5), archive(4, 2.5)]));
    assert!(!w.set_cart_records(&vec![archive(4, 1.5); 257]));
    assert_eq!(w.cart_records(), &ok);
    let original = game_to_bytes(&w, None, &Default::default());
    let mut trunc = original[..original.len() - 5].to_vec();
    resign(&mut trunc);
    assert!(matches!(game_from_bytes(&trunc), Err(SaveError::Truncated)));
    let start = original.windows(4).rposition(|t| t == b"CRT1").unwrap();
    let mut duplicate = original[..original.len() - 4].to_vec();
    duplicate[start + 32..start + 36].copy_from_slice(&2u32.to_le_bytes());
    resign(&mut duplicate);
    assert!(matches!(
        game_from_bytes(&duplicate),
        Err(SaveError::CorruptChunk)
    ));
}
