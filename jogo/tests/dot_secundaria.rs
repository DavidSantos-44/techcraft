use jogo_voxel::{
    boat::BoatRecord,
    drops::{DroppedItem, XpOrb},
    enchant::Enchantment,
    item::{ItemName, ItemRegistry, ItemStack, ITEM_SHIELD, ITEM_STONE},
    math::Vec3,
    save::{
        game_from_bytes, game_to_bytes, game_to_bytes_dimensions_weather_ecossistema,
        save_version_of, PlayerSave, SaveError, SaveExtras, SAVE_VERSION, SAVE_VERSION_ECO,
        SAVE_VERSION_OFFHAND,
    },
    shield::{ShieldBlock, ShieldHand, ShieldUse},
    survival::SurvivalState,
    weather::Weather,
    world::World,
};

const POS: Vec3 = Vec3::new(8.5, 70., 8.5);
const NORTH: Vec3 = Vec3::new(0., 0., -1.);
fn state() -> (SurvivalState, ItemStack, ItemStack) {
    let registry = ItemRegistry::new();
    let mut shield = ItemStack::new(&registry, ITEM_SHIELD, 1);
    shield.durability = Some(8);
    shield.name = ItemName::new("Guardião");
    shield.enchants.set(Enchantment::Unbreaking, 2);
    let stone = ItemStack::new(&registry, ITEM_STONE, 64);
    let mut state = SurvivalState::new();
    state.inventory.slots.fill(Some(stone));
    state.inventory.slots[0] = Some(shield);
    (state, shield, stone)
}
fn player(state: SurvivalState) -> PlayerSave {
    PlayerSave::new(POS, 0., 0., POS, state)
}
fn position(bytes: &[u8], tag: &[u8; 4]) -> usize {
    bytes[..bytes.len() - 4]
        .windows(4)
        .rposition(|s| s == tag)
        .unwrap()
}
fn crc(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
        }
    }
    !crc
}
fn resign(bytes: &mut Vec<u8>) {
    bytes.extend_from_slice(&crc(bytes).to_le_bytes());
}
#[test]
fn troca_inteira_duas_vezes_com_inventario_cheio_e_campos_preservados() {
    let registry = ItemRegistry::new();
    let (mut state, shield, stone) = state();
    state.set_offhand(Some(stone), &registry).unwrap();
    assert!(state.swap_offhand(&registry));
    assert_eq!(state.offhand(), Some(shield));
    assert_eq!(state.inventory.held(), Some(stone));
    assert!(state.swap_offhand(&registry));
    assert_eq!(state.offhand(), Some(stone));
    assert_eq!(state.inventory.held(), Some(shield));
    let mut invalid = stone;
    invalid.count = 65;
    assert!(state.set_offhand(Some(invalid), &registry).is_err());
    assert_eq!(state.offhand(), Some(stone));
    state.inventory.slots[0] = Some(invalid);
    assert!(!state.swap_offhand(&registry));
    assert_eq!(state.inventory.held(), Some(invalid));
    assert_eq!(state.offhand(), Some(stone));
}
#[test]
fn escudo_secundario_so_desgasta_selecionado_e_quebra_uma_vez() {
    let registry = ItemRegistry::new();
    let (mut state, shield, stone) = state();
    state.set_offhand(Some(shield), &registry).unwrap();
    let mut usage = ShieldUse::default();
    assert!(usage.begin_in_hand(&state, ShieldHand::Off));
    assert_eq!(usage.hand(), Some(ShieldHand::Off));
    for _ in 0..5 {
        usage.advance_hands(&state, 0.05);
    }
    assert!(usage.is_blocking_in_hands(&state));
    assert_eq!(
        usage.block_hit_in_hands(&mut state, NORTH, NORTH, 3.),
        ShieldBlock::Blocked { broke: false }
    );
    assert_eq!(state.offhand().unwrap().durability, Some(4));
    assert_eq!(state.inventory.held(), Some(shield));
    state.inventory.selected = 1;
    assert_eq!(state.inventory.held(), Some(stone));
    assert!(usage.is_blocking_in_hands(&state));
    assert_eq!(
        usage.block_hit_in_hands(&mut state, NORTH, NORTH, 3.),
        ShieldBlock::Blocked { broke: true }
    );
    assert_eq!(state.offhand(), None);
    assert_eq!(state.inventory.held(), Some(stone));
    assert_eq!(
        usage.block_hit_in_hands(&mut state, NORTH, NORTH, 3.),
        ShieldBlock::Miss
    );
}
#[test]
fn morte_devolve_secundaria_uma_vez_e_deleta_do_slot() {
    let registry = ItemRegistry::new();
    let (mut state, shield, _) = state();
    assert!(state.swap_offhand(&registry));
    assert_eq!(state.inventory.held(), None);
    let drops = state.die_and_respawn();
    assert_eq!(drops.iter().filter(|&&stack| stack == shield).count(), 1);
    assert_eq!(state.offhand(), None);
    assert!(state.die_and_respawn().is_empty());
}
#[test]
fn layout_v16_vazio_identico_e_v18_coexiste_com_bot1_drp1_xpo1() {
    let registry = ItemRegistry::new();
    let (mut state, shield, stone) = state();
    let mut world = World::new(1);
    world
        .set_boat_records(&[BoatRecord {
            id: 7,
            pos: POS,
            yaw: 0.,
        }])
        .unwrap();
    world
        .set_drop_records(&[DroppedItem::new(stone, POS, Vec3::ZERO)], &registry)
        .unwrap();
    world.set_orb_records(&[XpOrb::new(7, POS)]).unwrap();
    let empty = game_to_bytes(&world, Some(&player(state.clone())), &Default::default());
    assert_eq!(save_version_of(&empty), Some(SAVE_VERSION));
    state.set_offhand(Some(shield), &registry).unwrap();
    let filled = game_to_bytes(&world, Some(&player(state)), &Default::default());
    assert_eq!(save_version_of(&filled), Some(SAVE_VERSION_OFFHAND));
    let mut loaded = game_from_bytes(&filled).unwrap();
    let p = loaded.player.as_mut().unwrap();
    assert_eq!(p.survival.offhand(), Some(shield));
    assert_eq!(loaded.world.boat_records(), world.boat_records());
    assert_eq!(loaded.world.drop_records(), world.drop_records());
    assert_eq!(loaded.world.orb_records(), world.orb_records());
    p.survival.set_offhand(None, &registry).unwrap();
    assert_eq!(
        game_to_bytes(&loaded.world, Some(p), &loaded.furnaces),
        empty
    );
    let mut naked = filled[..filled.len() - 4].to_vec();
    let start = naked.windows(4).position(|s| s == b"DRP1").unwrap();
    assert_eq!(naked.remove(start - 1), 0); // flag eco explícita só na v18
    let start = naked.windows(4).rposition(|s| s == b"OFF1").unwrap();
    naked.truncate(start);
    naked[4..8].copy_from_slice(&SAVE_VERSION.to_le_bytes());
    resign(&mut naked);
    assert_eq!(naked, empty);
}
#[test]
fn layout_v17_ecossistema_permanece_identico_quando_esvazia_slot() {
    let registry = ItemRegistry::new();
    let (mut state, shield, _) = state();
    let world = World::new(1);
    let ex = SaveExtras {
        furnaces: &Default::default(),
        chests: &Default::default(),
        button_timers: &Default::default(),
        enchanting: &Default::default(),
        anvils: &Default::default(),
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let encode = |state| {
        game_to_bytes_dimensions_weather_ecossistema(
            1,
            &world,
            Some(&player(state)),
            &ex,
            &[],
            &Weather::new(1),
            Some("{}"),
        )
    };
    let empty = encode(state.clone());
    assert_eq!(save_version_of(&empty), Some(SAVE_VERSION_ECO));
    state.set_offhand(Some(shield), &registry).unwrap();
    let filled = encode(state);
    let loaded = game_from_bytes(&filled).unwrap();
    assert_eq!(loaded.ecossistema.as_deref(), Some("{}"));
    assert_eq!(loaded.player.unwrap().survival.offhand(), Some(shield));
    let mut naked = filled[..position(&filled, b"OFF1")].to_vec();
    naked[4..8].copy_from_slice(&SAVE_VERSION_ECO.to_le_bytes());
    resign(&mut naked);
    assert_eq!(naked, empty);
}
#[test]
fn v18_sem_secao_truncada_crc_invalido_duplicada_ou_pilha_invalida_recusa() {
    let registry = ItemRegistry::new();
    let (mut state, shield, _) = state();
    state.set_offhand(Some(shield), &registry).unwrap();
    let data = game_to_bytes(&World::new(1), Some(&player(state)), &Default::default());
    let start = position(&data, b"OFF1");
    let mut no_crc = data.clone();
    no_crc[start + 7] = 0;
    assert!(matches!(
        game_from_bytes(&no_crc),
        Err(SaveError::ChecksumMismatch)
    ));
    let mut missing = data[..start].to_vec();
    resign(&mut missing);
    assert!(matches!(
        game_from_bytes(&missing),
        Err(SaveError::Truncated)
    ));
    let mut truncated = data[..data.len() - 5].to_vec();
    resign(&mut truncated);
    assert!(matches!(
        game_from_bytes(&truncated),
        Err(SaveError::Truncated)
    ));
    let mut duplicate = data[..data.len() - 4].to_vec();
    duplicate.extend_from_slice(&data[start..data.len() - 4]);
    resign(&mut duplicate);
    assert!(matches!(
        game_from_bytes(&duplicate),
        Err(SaveError::CorruptChunk)
    ));
    let mut invalid_stack = data[..data.len() - 4].to_vec();
    invalid_stack[start + 7] = 2;
    resign(&mut invalid_stack);
    assert!(matches!(
        game_from_bytes(&invalid_stack),
        Err(SaveError::CorruptChunk)
    ));
}
