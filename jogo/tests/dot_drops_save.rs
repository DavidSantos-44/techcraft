use std::collections::HashMap;

use jogo_voxel::{
    dimension::Dimension,
    drops::{update_drops, DropArchiveError, DroppedItem, DROP_ARCHIVE_LIMIT, DROP_LIFETIME_SECS},
    enchant::Enchantment,
    farm_save::FarmRecord,
    item::{
        Inventory, ItemName, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_DIAMOND_PICKAXE, ITEM_STONE,
    },
    math::Vec3,
    mobs::MobKind,
    save::{
        game_from_bytes, game_to_bytes_dimensions_weather_ecossistema, world_to_bytes, SaveError,
        SaveExtras,
    },
    texpack::crc32,
    weather::Weather,
    world::World,
};

fn tool(reg: &ItemRegistry) -> DroppedItem {
    let mut stack = ItemStack::new(reg, ITEM_DIAMOND_PICKAXE, 1);
    stack.durability = Some(731);
    stack.name = ItemName::new("Picareta de teste");
    stack.enchants.set(Enchantment::Unbreaking, 2);
    stack.enchants.set(Enchantment::SilkTouch, 1);
    let mut drop = DroppedItem::new(
        stack,
        Vec3::new(21.25, 87.75, -11.5),
        Vec3::new(0.5, -3.25, -1.0),
    );
    drop.age = 74.25;
    drop.pickup_delay = 0.0;
    drop
}

fn buckets(reg: &ItemRegistry) -> DroppedItem {
    let mut drop = DroppedItem::new(
        ItemStack::new(reg, ITEM_BUCKET, 3),
        Vec3::new(-9.0, 56.0, 14.0),
        Vec3::new(0.0, 0.75, 0.0),
    );
    drop.pickup_delay = 1.0;
    drop
}

fn dormant_save(active: &World, inactive: &World, eco: Option<&str>) -> Vec<u8> {
    let extras = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    game_to_bytes_dimensions_weather_ecossistema(
        91,
        active,
        None,
        &extras,
        &[(inactive, &extras)],
        &Weather::new(91),
        eco,
    )
}

fn with_crc(mut body: Vec<u8>) -> Vec<u8> {
    let crc = crc32(&body);
    body.extend_from_slice(&crc.to_le_bytes());
    body
}

fn offset(data: &[u8]) -> usize {
    data.windows(4).rposition(|w| w == b"DRP1").unwrap()
}

#[test]
fn ativo_inativo_pilha_nome_encanto_e_captura_unica() {
    let reg = ItemRegistry::new();
    let mut active = World::new_dimension(91, Dimension::Infernal);
    let mut inactive = World::new(91);
    let tool = tool(&reg);
    let buckets = buckets(&reg);
    active.set_drop_records(&[tool, buckets], &reg).unwrap();
    let mut void = tool;
    void.pos.y = -8_995.0;
    void.vel.y = -30.0;
    void.age = 299.9;
    inactive.set_drop_records(&[buckets, void], &reg).unwrap();
    let farm = FarmRecord {
        id: 21,
        kind: MobKind::Chicken,
        pos: Vec3::new(4.5, 80.0, 2.5),
        yaw: 1.0,
        health: 4.0,
        juvenile_ticks: 0,
        cooldown_ticks: 7, sheared: false, wool_color: jogo_voxel::dye_palette::DyeColor::White, egg_seconds_left: None,
        extra: None,
    };
    inactive.set_farm_records(&[farm]).unwrap();
    for eco in [None, Some("fixture ecologia")] {
        let bytes = dormant_save(&active, &inactive, eco);
        let mut save = game_from_bytes(&bytes).unwrap();
        assert_eq!(save.world.dimension, Dimension::Infernal);
        assert_eq!(save.world.drop_records(), &[tool, buckets]);
        assert_eq!(save.others[0].world.drop_records(), &[buckets, void]);
        assert_eq!(save.others[0].world.farm_records(), [farm]);
        assert_eq!(save.ecossistema.as_deref(), eco);
        assert_eq!(dormant_save(&save.world, &save.others[0].world, eco), bytes);
        assert_eq!(save.world.take_drop_records(), vec![tool, buckets]);
        assert!(save.world.take_drop_records().is_empty());
        assert_eq!(
            save.others[0].world.take_drop_records(),
            vec![buckets, void]
        );
        assert!(save.others[0].world.drop_records().is_empty());
    }
}

#[test]
fn sem_drop_arquivo_antigo_byte_a_byte_e_inativo_isolado() {
    let reg = ItemRegistry::new();
    let mut active = World::new(91);
    let mut inactive = World::new_dimension(91, Dimension::Final);
    let legacy = dormant_save(&active, &inactive, None);
    assert!(!legacy.windows(4).any(|w| w == b"DRP1"));
    assert!(game_from_bytes(&legacy)
        .unwrap()
        .world
        .drop_records()
        .is_empty());
    active.set_drop_records(&[tool(&reg)], &reg).unwrap();
    inactive.set_drop_records(&[buckets(&reg)], &reg).unwrap();
    active.set_drop_records(&[], &reg).unwrap();
    let save = game_from_bytes(&dormant_save(&active, &inactive, None)).unwrap();
    assert!(save.world.drop_records().is_empty());
    assert_eq!(save.others[0].world.drop_records(), &[buckets(&reg)]);
    inactive.set_drop_records(&[], &reg).unwrap();
    assert_eq!(dormant_save(&active, &inactive, None), legacy);
}

#[test]
fn uma_seccao_truncada_com_crc_valido_jamais_abre_parcialmente() {
    let reg = ItemRegistry::new();
    let mut world = World::new(91);
    world.set_drop_records(&[tool(&reg)], &reg).unwrap();
    let intact = world_to_bytes(&world);
    let start = offset(&intact);
    // A ausência completa de DRP1 é um save sem drops; qualquer prefixo
    // incompleto de seção presente, inclusive parte da magic, falha.
    for end in start + 1..intact.len() - 4 {
        let shortened = with_crc(intact[..end].to_vec());
        assert!(
            matches!(
                game_from_bytes(&shortened),
                Err(SaveError::Truncated | SaveError::CorruptChunk)
            ),
            "corte {end}"
        );
    }
    // ID desconhecido da dimensão, count absurdo, nome não canônico.
    for (at, value) in [(start + 5, 33), (start + 11, 255), (start + 22, 0xFF)] {
        let mut body = intact[..intact.len() - 4].to_vec();
        body[at] = value;
        assert!(matches!(
            game_from_bytes(&with_crc(body)),
            Err(SaveError::CorruptChunk)
        ));
    }
    let mut duplicate = intact[..intact.len() - 4].to_vec();
    duplicate.extend_from_slice(&intact[start..intact.len() - 4]);
    assert!(matches!(
        game_from_bytes(&with_crc(duplicate)),
        Err(SaveError::CorruptChunk)
    ));
}

#[test]
fn validacao_atomica_nao_silencia_excesso_nem_dados_invalidos() {
    let reg = ItemRegistry::new();
    let mut world = World::new(91);
    let good = tool(&reg);
    world.set_drop_records(&[good], &reg).unwrap();
    let mut bad = good;
    for mode in 0..8 {
        match mode {
            0 => bad.pos.y = f32::NAN,
            1 => bad.vel.z = f32::INFINITY,
            2 => bad.age = DROP_LIFETIME_SECS + 0.1,
            3 => bad.pickup_delay = -0.03,
            4 => bad.stack.count = 0,
            5 => bad.stack.count = 2,
            6 => bad.stack.durability = Some(0xFFFF),
            _ => bad.stack.name = Some(ItemName::default()),
        }
        assert_eq!(
            world.set_drop_records(&[bad], &reg),
            Err(DropArchiveError::InvalidRecord)
        );
        assert_eq!(world.drop_records(), &[good]);
        bad = good;
    }
    let many = vec![buckets(&reg); DROP_ARCHIVE_LIMIT + 1];
    assert_eq!(
        world.set_drop_records(&many, &reg),
        Err(DropArchiveError::TooMany)
    );
    assert_eq!(world.drop_records(), &[good]);
}

#[test]
fn idade_e_atraso_de_coleta_continuam_em_vez_de_reiniciar() {
    let reg = ItemRegistry::new();
    let mut world = World::new(91);
    let mut bucket = buckets(&reg);
    bucket.pos = Vec3::new(0.5, 90.9, 0.5);
    bucket.vel = Vec3::ZERO;
    bucket.pickup_delay = 0.07;
    let mut expired_next = tool(&reg);
    expired_next.age = DROP_LIFETIME_SECS;
    world
        .set_drop_records(&[bucket, expired_next], &reg)
        .unwrap();
    let save = world_to_bytes(&world);
    let mut reopened = game_from_bytes(&save).unwrap().world;
    let mut drops = reopened.take_drop_records();
    let mut inv = Inventory::new();
    let player = Vec3::new(0.5, 90.0, 0.5);
    assert_eq!(
        update_drops(&mut drops, &reopened, player, &mut inv, &reg, 0.05),
        0
    );
    assert_eq!(drops.len(), 1);
    assert!(drops[0].pickup_delay > 0.0);
    assert_eq!(
        update_drops(&mut drops, &reopened, player, &mut inv, &reg, 0.05),
        3
    );
    assert_eq!(inv.count_item(ITEM_BUCKET), 3);
    assert_eq!(inv.count_item(ITEM_STONE), 0);
    assert!(drops.is_empty());
}
