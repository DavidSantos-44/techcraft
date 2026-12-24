use jogo_voxel::{
    block::STONE,
    chunk::{ChunkPos, WORLD_HEIGHT},
    farm_save::FarmRecord,
    generation::generate_chunk,
    geography::SEA_LEVEL,
    item::{ItemRegistry, ItemStack, ITEM_SHEARS, SHEARS_DURABILITY},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    save::{game_from_bytes, game_to_bytes, save_version_of, PlayerSave, SAVE_VERSION_AQUIFER_PERIMETER},
    shearing::shear_held,
    survival::SurvivalState,
    world::World,
};

#[test]
fn rio_natural_e_ovelha_tosquiada_preservam_seus_estados_no_mesmo_save() {
    let seed = 10972397103727567392;
    let cp = ChunkPos::from_world(-3592, -753);
    let (ox, oz) = cp.origin();
    let chunk = generate_chunk(seed, cp);
    let (x, y, z, dir) = (0..16)
        .flat_map(|x| (0..16).map(move |z| (x, z)))
        .find_map(|(x, z)| {
            (SEA_LEVEL + 1..WORLD_HEIGHT).find_map(|y| {
                let d = chunk.river_surface_current(x, y, z);
                (d > 0).then_some((x, y, z, d))
            })
        })
        .expect("a cena contém corrente natural");
    let mut w = World::new(seed);
    w.insert_chunk(chunk);
    let marker = IVec3::new(ox, 254, oz);
    w.set_block_quiet(marker, STONE);
    assert_eq!(w.get_block(marker), STONE);
    let p = Vec3::new(ox as f32 + 0.5, 200., oz as f32 + 0.5);
    let mut sheep = Mob::new(MobKind::Sheep, p, 11);
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_SHEARS, 1));
    assert!(shear_held(&mut sheep, &mut state, &reg).is_some());
    w.set_farm_records(&[FarmRecord {
        id: sheep.id,
        kind: MobKind::Sheep,
        pos: p,
        yaw: 0.,
        health: sheep.health,
        juvenile_ticks: 0,
        cooldown_ticks: 0,
        egg_seconds_left: None,
        sheared: sheep.is_sheared(),
        wool_color: jogo_voxel::dye_palette::DyeColor::White,
        extra: None,
    }])
    .unwrap();
    let player = PlayerSave::new(p, 0., 0., p, state);
    let bytes = game_to_bytes(&w, Some(&player), &std::collections::HashMap::new());
    assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_AQUIFER_PERIMETER));
    let recovered = game_from_bytes(&bytes).unwrap();
    assert_eq!(
        recovered
            .world
            .chunk(cp)
            .unwrap()
            .river_surface_current(x, y, z),
        dir
    );
    assert_eq!(recovered.world.get_block(marker), STONE);
    assert!(recovered.world.farm_records()[0].sheared);
    let resaved = game_to_bytes(&recovered.world, recovered.player.as_ref(), &recovered.furnaces);
    assert_eq!(save_version_of(&resaved), Some(SAVE_VERSION_AQUIFER_PERIMETER));
    assert!(game_from_bytes(&resaved).unwrap().world.farm_records()[0].sheared);
    assert_eq!(
        recovered
            .player
            .unwrap()
            .survival
            .inventory
            .held()
            .unwrap()
            .durability,
        Some(SHEARS_DURABILITY - 1)
    );
}
