use jogo_voxel::{
    block::{CAMPFIRE_LIT, CAMPFIRE_UNLIT, STONE},
    campfire::{set_lit, CampfireRecord, Campfires, CookRecipe, FoodSlot, COOK_TICKS},
    chunk::ChunkPos,
    crafting::{recipes, CraftingGrid},
    dimension::Dimension,
    item::{
        Inventory, ItemRegistry, ItemStack, ITEM_BAKED_POTATO, ITEM_CAMPFIRE, ITEM_CHARCOAL,
        ITEM_COOKED_BEEF, ITEM_LOG, ITEM_POTATO, ITEM_RAW_BEEF, ITEM_RAW_IRON, ITEM_SPRUCE_LOG,
        ITEM_STICK,
    },
    math::IVec3,
    save::{
        game_from_bytes, game_to_bytes_dimensions, save_version_of, world_to_bytes, SaveError,
        SaveExtras, SAVE_VERSION, SAVE_VERSION_CAMPFIRE,
    },
    survival::{block_drops_with, GameMode},
    world::World,
};
const POS: IVec3 = IVec3::new(5, 81, 8);
const SURV: GameMode = GameMode::Survival;

fn setup(dimension: Dimension) -> World {
    let mut world = World::new_dimension(31, dimension);
    world.set_block(POS, CAMPFIRE_LIT);
    world
}

fn inv(reg: &ItemRegistry, item: jogo_voxel::item::ItemId, count: u8) -> Inventory {
    let mut inventory = Inventory::new();
    inventory.slots[0] = Some(ItemStack::new(reg, item, count));
    inventory
}

#[test]
fn quatro_preparam_em_paralelo_e_cada_saida_sai_uma_vez() {
    let world = setup(Dimension::Overworld);
    let r = ItemRegistry::new();
    let mut holding = inv(&r, ITEM_RAW_BEEF, 5);
    let mut fire = Campfires::default();
    for expected in 0..4 {
        assert_eq!(
            fire.insert(&world, POS, &mut holding, SURV, &r),
            Some(expected)
        );
    }
    assert_eq!(holding.held().unwrap().count, 1);
    assert_eq!(fire.insert(&world, POS, &mut holding, SURV, &r), None);
    assert_eq!(holding.held().unwrap().count, 1);
    for _ in 0..COOK_TICKS - 1 {
        assert!(fire.tick(&world, 0.05, &r).is_empty());
    }
    let results = fire.tick(&world, 0.05, &r);
    assert_eq!(results.len(), 4);
    for (slot, out) in results.iter().enumerate() {
        assert_eq!(
            (out.pos, out.slot, out.stack),
            (POS, slot, ItemStack::new(&r, ITEM_COOKED_BEEF, 1))
        );
    }
    assert!(fire.tick(&world, 0.05, &r).is_empty());
    assert_eq!(fire.records().len(), 0);
}

#[test]
fn apagada_recua_e_descarga_congela_e_quebra_devolve_cru_uma_vez() {
    let mut world = setup(Dimension::Overworld);
    let r = ItemRegistry::new();
    let mut holding = inv(&r, ITEM_POTATO, 2);
    let mut fire = Campfires::default();
    assert_eq!(fire.insert(&world, POS, &mut holding, SURV, &r), Some(0));
    for _ in 0..40 {
        fire.tick(&world, 0.05, &r);
    }
    assert_eq!(fire.slots_at(POS).unwrap()[0].unwrap().elapsed, 40);
    assert!(set_lit(&mut world, POS, false));
    assert_eq!(world.get_block(POS), CAMPFIRE_UNLIT);
    assert_eq!(world.registry.get(CAMPFIRE_UNLIT).emission, 0);
    assert_eq!(world.registry.get(CAMPFIRE_LIT).emission, 15);
    assert!(fire.insert(&world, POS, &mut holding, SURV, &r).is_none());
    assert_eq!(holding.held().unwrap().count, 1);
    for _ in 0..7 {
        fire.tick(&world, 0.05, &r);
    }
    assert_eq!(fire.slots_at(POS).unwrap()[0].unwrap().elapsed, 26);
    let chunk = world.remove_chunk(ChunkPos::new(0, 0)).unwrap();
    for _ in 0..80 {
        assert!(fire.tick(&world, 0.05, &r).is_empty());
    }
    assert_eq!(fire.slots_at(POS).unwrap()[0].unwrap().elapsed, 26);
    world.insert_chunk(chunk);
    assert!(set_lit(&mut world, POS, true));
    fire.tick(&world, 0.05, &r);
    assert_eq!(fire.slots_at(POS).unwrap()[0].unwrap().elapsed, 27);
    world.set_block(POS, STONE);
    assert_eq!(
        fire.take_contents(POS),
        vec![ItemStack::new(&r, ITEM_POTATO, 1)]
    );
    assert!(fire.take_contents(POS).is_empty());
    assert!(fire.tick(&world, 0.05, &r).is_empty());
}
#[test]
fn nao_funde_minerio_ou_consome_criativo_e_receita_aceita_madeira_mista() {
    let w = setup(Dimension::Overworld);
    let r = ItemRegistry::new();
    let mut f = Campfires::default();
    let mut ore = inv(&r, ITEM_RAW_IRON, 20);
    assert_eq!(f.insert(&w, POS, &mut ore, SURV, &r), None);
    assert_eq!(ore.held().unwrap().count, 20);
    let mut food = inv(&r, ITEM_POTATO, 1);
    assert_eq!(
        f.insert(&w, POS, &mut food, GameMode::Creative, &r),
        Some(0)
    );
    assert_eq!(food.held().unwrap().count, 1);
    let mut g = CraftingGrid::new(3, 3);
    for i in [1, 3, 5] {
        g.cells[i] = Some(ItemStack::new(&r, ITEM_STICK, 1));
    }
    g.cells[4] = Some(ItemStack::new(&r, ITEM_CHARCOAL, 1));
    for (i, item) in [(6, ITEM_LOG), (7, ITEM_SPRUCE_LOG), (8, ITEM_LOG)] {
        g.cells[i] = Some(ItemStack::new(&r, item, 1));
    }
    assert_eq!(
        g.craft_once(&recipes(), &r),
        Some(ItemStack::new(&r, ITEM_CAMPFIRE, 1))
    );
    assert_eq!(ITEM_CAMPFIRE.0, 638);
    assert_eq!(r.get(ITEM_CAMPFIRE).unwrap().places, Some(CAMPFIRE_LIT));
    assert_eq!(
        block_drops_with(
            None,
            CAMPFIRE_LIT,
            w.registry.get(CAMPFIRE_LIT),
            POS,
            None,
            &r,
            None,
            true
        ),
        vec![ItemStack::new(&r, ITEM_CHARCOAL, 2)]
    );
}
fn records(r: &ItemRegistry, elapsed: u16) -> [CampfireRecord; 1] {
    // Duração e output de um recipe de runtime já escolhido.
    [CampfireRecord {
        pos: POS,
        slots: [
            None,
            Some(FoodSlot {
                input: ItemStack::new(r, ITEM_RAW_BEEF, 1),
                recipe: CookRecipe {
                    output: ITEM_BAKED_POTATO,
                    ticks: 177,
                },
                elapsed,
            }),
            None,
            None,
        ],
    }]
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
fn arquivo_vazio_igual_e_v20_guarda_saida_escolhida_ambas_dimensoes() {
    let r = ItemRegistry::new();
    let mut w = setup(Dimension::Overworld);
    let mut nether = setup(Dimension::Infernal);
    let ex = extra();
    let empty = game_to_bytes_dimensions(31, &w, None, &ex, &[(&nether, &ex)]);
    assert_eq!(save_version_of(&empty), Some(SAVE_VERSION));
    let active = records(&r, 176);
    let inactive = records(&r, 42);
    assert!(w.set_campfire_records(&active, &r));
    assert!(nether.set_campfire_records(&inactive, &r));
    let bytes = game_to_bytes_dimensions(31, &w, None, &ex, &[(&nether, &ex)]);
    assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_CAMPFIRE));
    let mut out = game_from_bytes(&bytes).unwrap();
    assert_eq!(out.world.campfire_records(), &active);
    assert_eq!(out.others[0].world.campfire_records(), &inactive);
    let mut fires = Campfires::default();
    assert!(fires.restore(&out.world.take_campfire_records(), &r));
    let drops = fires.tick(&out.world, 0.05, &r);
    assert_eq!(
        (drops[0].slot, drops[0].stack),
        (1, ItemStack::new(&r, ITEM_BAKED_POTATO, 1))
    );
    assert!(fires.tick(&out.world, 0.05, &r).is_empty());
    out.others[0].world.take_campfire_records();
    assert_eq!(
        game_to_bytes_dimensions(31, &out.world, None, &ex, &[(&out.others[0].world, &ex)]),
        empty
    );
}
fn resign(b: &mut Vec<u8>) {
    let mut crc = !0u32;
    for &x in &*b {
        crc ^= u32::from(x);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
        }
    }
    b.extend_from_slice(&(!crc).to_le_bytes());
}
#[test]
fn v20_recusa_cfi1_ausente_truncado_e_entrada_invalida() {
    let r = ItemRegistry::new();
    let mut w = setup(Dimension::Overworld);
    let ok = records(&r, 0);
    assert!(w.set_campfire_records(&ok, &r));
    assert!(!w.set_campfire_records(&records(&r, 177), &r));
    assert_eq!(w.campfire_records(), &ok);
    let bytes = world_to_bytes(&w);
    let i = bytes.windows(4).rposition(|t| t == b"CFI1").unwrap();
    let mut missing = bytes[..i].to_vec();
    resign(&mut missing);
    assert!(matches!(
        game_from_bytes(&missing),
        Err(SaveError::Truncated)
    ));
    let mut truncated = bytes[..bytes.len() - 5].to_vec();
    resign(&mut truncated);
    assert!(matches!(
        game_from_bytes(&truncated),
        Err(SaveError::Truncated)
    ));
    let mut bad = bytes[..bytes.len() - 4].to_vec();
    bad[i + 12 + 12] = 0; // máscara vazia não tem representação
    resign(&mut bad);
    assert!(matches!(
        game_from_bytes(&bad),
        Err(SaveError::CorruptChunk)
    ));
}

#[test]
fn cfi1_coexiste_com_hor1_off1_e_esvaziar_retorna_bytes_v19() {
    use jogo_voxel::{
        horse::HorseRecord,
        item::{ITEM_COD, ITEM_COOKED_COD, ITEM_FISHING_ROD, ITEM_SADDLE},
        math::Vec3,
        save::{game_to_bytes, PlayerSave, SAVE_VERSION_HORSE},
        survival::SurvivalState,
    };
    let r = ItemRegistry::new();
    let mut w = setup(Dimension::Overworld);
    let p = Vec3::new(6.5, 81., 8.5);
    let horse = HorseRecord {
        id: 9,
        pos: p,
        yaw: 0.,
        temper: 0,
        tamed: true,
        saddled: true,
        health: 21., armor: None,
    };
    assert!(w.set_horse_records(&[horse]));
    let mut state = SurvivalState::new();
    let saddle = ItemStack::new(&r, ITEM_SADDLE, 1);
    state.set_offhand(Some(saddle), &r).unwrap();
    let mut rod = ItemStack::new(&r, ITEM_FISHING_ROD, 1);
    rod.durability = Some(63);
    state.inventory.slots[0] = Some(rod);
    let player = PlayerSave::new(p, 0., 0., p, state);
    let empty = game_to_bytes(&w, Some(&player), &Default::default());
    assert_eq!(save_version_of(&empty), Some(SAVE_VERSION_HORSE));
    let mut fire = Campfires::default();
    let mut fish = inv(&r, ITEM_COD, 1);
    assert_eq!(fire.insert(&w, POS, &mut fish, SURV, &r), Some(0));
    assert_eq!(fish.count_item(ITEM_COD), 0);
    let mut record: Vec<_> = fire.records().collect();
    record[0].slots[0].as_mut().unwrap().elapsed = COOK_TICKS - 1;
    assert!(w.set_campfire_records(&record, &r));
    let mut loaded =
        game_from_bytes(&game_to_bytes(&w, Some(&player), &Default::default())).unwrap();
    assert_eq!(loaded.versao, SAVE_VERSION_CAMPFIRE);
    assert_eq!(
        loaded.player.as_ref().unwrap().survival.offhand(),
        Some(saddle)
    );
    assert_eq!(loaded.world.horse_records(), &[horse]);
    assert_eq!(loaded.player.as_ref().unwrap().survival.inventory.slots[0], Some(rod));
    assert!(fire.restore(&loaded.world.take_campfire_records(), &r));
    let cooked = fire.tick(&loaded.world, 0.05, &r);
    assert_eq!(cooked.len(), 1);
    assert_eq!(cooked[0].stack, ItemStack::new(&r, ITEM_COOKED_COD, 1));
    assert!(fire.tick(&loaded.world, 0.05, &r).is_empty());
    assert_eq!(
        game_to_bytes(&loaded.world, loaded.player.as_ref(), &loaded.furnaces),
        empty
    );
}
