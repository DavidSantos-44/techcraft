use jogo_voxel::{
    block::{AIR, CAMPFIRE_LIT, STONE, WATER},
    campfire::{CampfireRecord, FoodSlot},
    chunk::ChunkPos,
    cod::{submerged, CodFleet},
    dimension::Dimension,
    horse::HorseRecord,
    item::*,
    math::{IVec3, Vec3},
    save::{
        game_from_bytes, game_to_bytes, save_version_of, world_to_bytes, PlayerSave,
        SAVE_VERSION_COD,
    },
    survival::SurvivalState,
    world::World,
};
const CELL: IVec3 = IVec3::new(8, 80, 8);
const EYE: Vec3 = Vec3::new(8.5, 80.4, 11.5);
const DIR: Vec3 = Vec3::new(0., 0., -1.);
fn inv(r: &ItemRegistry, id: ItemId) -> Inventory {
    let mut i = Inventory::new();
    i.slots[0] = Some(ItemStack::new(r, id, 1));
    i
}
fn tank() -> World {
    let mut w = World::new(9);
    for x in 6..=10 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, 80, z), WATER);
        }
    }
    w
}
#[test]
fn mira_bloqueada_e_balde_troca_exatamente_um_slot() {
    let mut w = tank();
    let reg = ItemRegistry::new();
    let mut f = CodFleet::default();
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    i.slots[1] = Some(ItemStack::new(&reg, ITEM_STONE, 64));
    assert_eq!(
        f.release_selected(&mut w, &mut i, &reg, CELL)
            .unwrap()
            .changed,
        None
    );
    assert_eq!(i.held().unwrap().item, ITEM_BUCKET);
    assert!(f.release_selected(&mut w, &mut i, &reg, CELL).is_none());
    i.slots[0] = Some(ItemStack::new(&reg, ITEM_WATER_BUCKET, 1));
    let wall = IVec3::new(8, 80, 10);
    w.set_block_quiet(wall, STONE);
    assert!(f.capture_selected(&w, &mut i, &reg, EYE, DIR).is_none());
    assert_eq!(i.held().unwrap().item, ITEM_WATER_BUCKET);
    w.set_block_quiet(wall, WATER);
    assert!(f.capture_selected(&w, &mut i, &reg, EYE, DIR).is_some());
    assert_eq!(i.held().unwrap().item, ITEM_COD_BUCKET);
    assert_eq!(i.slots[1].unwrap().count, 64);
    assert_eq!(f.records().count(), 0);
    assert!(f.capture_selected(&w, &mut i, &reg, EYE, DIR).is_none());
}

#[test]
fn soltar_em_ar_cria_fonte_e_destino_invalido_nao_muda_nada() {
    let mut w = tank();
    let reg = ItemRegistry::new();
    let mut f = CodFleet::default();
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    let pos = IVec3::new(12, 80, 8);
    w.set_block_quiet(IVec3::new(12, 79, 8), STONE);
    w.set_block_quiet(pos, STONE);
    assert!(f.release_selected(&mut w, &mut i, &reg, pos).is_none());
    assert!(f
        .release_selected(&mut w, &mut i, &reg, IVec3::new(99, 80, 8))
        .is_none());
    let mut nether = World::new_dimension(9, Dimension::Infernal);
    nether.set_block_quiet(IVec3::new(12, 79, 8), STONE);
    assert!(f.release_selected(&mut nether, &mut i, &reg, pos).is_none());
    assert_eq!(nether.get_block(pos), AIR);
    assert_eq!(i.held().unwrap().item, ITEM_COD_BUCKET);
    w.set_block_quiet(pos, AIR);
    assert_eq!(
        f.release_selected(&mut w, &mut i, &reg, pos)
            .unwrap()
            .changed,
        Some(pos)
    );
    assert_eq!(w.get_block(pos), WATER);
    assert_eq!(f.records().count(), 1);
}

#[test]
fn nadador_respeita_superficie_paredes_e_sufoca_quando_molhado_acaba() {
    let mut w = tank();
    let mut f = CodFleet::default();
    let reg = ItemRegistry::new();
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    f.release_selected(&mut w, &mut i, &reg, CELL).unwrap();
    let near = Vec3::new(8.5, 80.3, 8.5);
    let before = f.records().next().unwrap().pos;
    for _ in 0..900 {
        assert!(f.tick(&w, near, 0.1).is_empty());
        let p = f.records().next().unwrap().pos;
        assert!(submerged(&w, p) && p.y + 0.24 < 80.8751);
    }
    assert_ne!(f.records().next().unwrap().pos, before);
    for x in 6..=10 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, 80, z), AIR);
        }
    }
    let mut count = 0;
    for _ in 0..90 {
        count += f.tick(&w, near, 0.1).len();
    }
    assert_eq!(count, 1);
    assert_eq!(f.records().count(), 0);
}

#[test]
fn save_cod1_preserva_hor1_cfi1_off1_far2_e_retorna_um_peixe() {
    let reg = ItemRegistry::new();
    let mut w = tank();
    let mut f = CodFleet::default();
    assert!(!world_to_bytes(&w).windows(4).any(|x| x == b"COD1"));
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    f.release_selected(&mut w, &mut i, &reg, CELL).unwrap();
    assert!(w.set_cod_records(&f.archive()));
    let p = IVec3::new(9, 81, 12);
    w.set_block_quiet(p, CAMPFIRE_LIT);
    let mut slots = [None; 4];
    slots[0] = Some(FoodSlot {
        input: ItemStack::new(&reg, ITEM_COD, 1),
        recipe: jogo_voxel::campfire::own_recipe(ITEM_COD).unwrap(),
        elapsed: 1,
    });
    assert!(w.set_campfire_records(&[CampfireRecord { pos: p, slots }], &reg));
    assert!(w.set_horse_records(&[HorseRecord {
        id: 7,
        pos: EYE,
        yaw: 0.,
        temper: 0,
        tamed: true,
        saddled: true,
        health: 20., armor: None
    }]));
    let sheep = jogo_voxel::farm_save::FarmRecord {
        id: 51,
        kind: jogo_voxel::mobs::MobKind::Sheep,
        pos: Vec3::new(9.5, 81., 10.5), yaw: 0., health: 8.,
        juvenile_ticks: 0, cooldown_ticks: 0, egg_seconds_left: None, sheared: true,
        wool_color: jogo_voxel::dye_palette::DyeColor::White,
    };
    w.set_farm_records(&[sheep]).unwrap();
    let mut player = SurvivalState::new();
    let mut shears = ItemStack::new(&reg, ITEM_SHEARS, 1);
    shears.durability = Some(237);
    player.inventory.slots[0] = Some(shears);
    let shield = ItemStack::new(&reg, ITEM_SHIELD, 1);
    player.set_offhand(Some(shield), &reg).unwrap();
    let player = PlayerSave::new(EYE, 0., 0., EYE, player);
    let bytes = game_to_bytes(&w, Some(&player), &Default::default());
    assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_COD));
    let recovered = game_from_bytes(&bytes).unwrap();
    assert_eq!(recovered.world.cod_records(), w.cod_records());
    assert_eq!(recovered.world.horse_records(), w.horse_records());
    assert_eq!(recovered.world.campfire_records(), w.campfire_records());
    assert_eq!(recovered.world.farm_records(), vec![sheep]);
    assert!(bytes.windows(4).any(|x| x == b"FAR2"));
    let again = game_to_bytes(&recovered.world, recovered.player.as_ref(), &recovered.furnaces);
    assert_eq!(again,bytes);
    let state = recovered.player.unwrap().survival;
    assert_eq!(state.offhand(), Some(shield));
    assert_eq!(state.inventory.held(), Some(shears));
    let mut restored = CodFleet::default();
    assert!(restored.restore(recovered.world.cod_records()));
    let mut i = inv(&reg, ITEM_WATER_BUCKET);
    assert!(restored
        .capture_selected(&recovered.world, &mut i, &reg, EYE, DIR)
        .is_some());
    assert!(restored.archive().is_empty());
    assert!(restored
        .capture_selected(&recovered.world, &mut i, &reg, EYE, DIR)
        .is_none());
}

#[test]
fn id_natural_removido_nao_pode_voltar_na_recarga() {
    let reg = ItemRegistry::new();
    let mut f = CodFleet::default();
    let (mut w, c) = (-96..96)
        .flat_map(|z| (-96..96).map(move |x| ChunkPos::new(x * 3, z * 3)))
        .filter(|&c| jogo_voxel::cod::spawn_site(7, c).is_some())
        .find_map(|c| {
            f = CodFleet::default();
            let mut w = World::new(7);
            w.insert_chunk(jogo_voxel::generation::generate_chunk(7, c));
            (f.spawn_chunk(&w, c) >= 3).then_some((w, c))
        })
        .expect("escola em oceano moderado");
    let initial = f.records().count();
    assert!((3..=6).contains(&initial));
    let p = f.records().next().unwrap().pos;
    let mut i = inv(&reg, ITEM_WATER_BUCKET);
    let caught = f
        .capture_selected(&w, &mut i, &reg, p + Vec3::new(0., 0.12, 0.42), DIR)
        .unwrap();
    assert_eq!(f.archive().len(), 1);
    assert!(f.archive().iter().any(|r| r.id == caught && r.health == 0));
    assert!(w.set_cod_records(&f.archive()));
    let recovered = game_from_bytes(&world_to_bytes(&w)).unwrap();
    let mut anew = CodFleet::default();
    assert!(anew.restore(recovered.world.cod_records()));
    assert_eq!(anew.spawn_chunk(&w, c), initial - 1);
    anew.unload_chunk(c);
    assert_eq!(anew.spawn_chunk(&w, c), initial - 1);
    assert!(!anew.records().any(|r| r.id == caught));
}
