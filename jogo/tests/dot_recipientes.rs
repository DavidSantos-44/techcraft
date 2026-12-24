use jogo_voxel::{
    block::{fluid_block, AIR, CAULDRON, CAULDRON_WATER, FluidKind, LAVA, LAVA_FLOWING, OBSIDIAN, STONE, WATER, WATER_FLOWING},
    bucket::{can_fill_water_bottle, source_in_sight, use_selected, BucketAction, FluidSource},
    chunk::WORLD_HEIGHT,
    dimension::Dimension,
    fluid::{empty_bucket, pour_bucket, FluidSystem, PourOutcome},
    item::{Inventory, ItemId, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_GLASS_BOTTLE, ITEM_LAVA_BUCKET, ITEM_STONE, ITEM_WATER_BOTTLE, ITEM_WATER_BUCKET},
    math::{IVec3, Vec3},
    save::{world_from_bytes, world_to_bytes},
    survival::GameMode,
    world::World,
};

const SURV: GameMode = GameMode::Survival;
const CREATIVE: GameMode = GameMode::Creative;
const EYE: Vec3 = Vec3::new(2.5, 81.5, 8.5);
const AIM: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const SRC: IVec3 = IVec3::new(4, 81, 8);
const IN_FRONT: IVec3 = IVec3::new(3, 81, 8);
const FAR: IVec3 = IVec3::new(6, 81, 8);

fn scene(dim: Dimension) -> World {
    let mut w = World::new_dimension(6, dim);
    for x in 0..12 {
        for z in 4..14 {
            w.set_block_quiet(IVec3::new(x, 80, z), STONE);
        }
    }
    w
}

fn pack(reg: &ItemRegistry, item: ItemId, count: u8, full: bool) -> Inventory {
    let mut i = Inventory::new();
    if full {
        i.slots.fill(Some(ItemStack::new(reg, ITEM_STONE, 64)));
    }
    i.slots[0] = Some(ItemStack::new(reg, item, count));
    i
}

#[test]
fn mira_primeira_fonte_real_fluxo_antes_nao_oculta_blocos_miram_normal() {
    let mut w = scene(Dimension::Overworld);
    w.set_block_quiet(SRC, LAVA);
    w.set_block_quiet(FAR, WATER);
    w.set_block_quiet(IN_FRONT, LAVA_FLOWING);
    let first = source_in_sight(&w, EYE, AIM);
    assert_eq!(first, Some(FluidSource { pos: SRC, kind: FluidKind::Lava }));
    assert!(!can_fill_water_bottle(&w, first.unwrap().pos));
    let r = ItemRegistry::new();
    let mut inv = pack(&r, ITEM_GLASS_BOTTLE, 1, false);
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::FillBottle(SRC)).is_none());
    assert_eq!(inv.held().unwrap().item, ITEM_GLASS_BOTTLE);
    assert_eq!(w.get_block(SRC), LAVA);
    w.set_block_quiet(SRC, WATER_FLOWING);
    assert_eq!(source_in_sight(&w, EYE, AIM), Some(FluidSource { pos: FAR, kind: FluidKind::Water }));
    w.set_block_quiet(IN_FRONT, STONE);
    assert!(source_in_sight(&w, EYE, AIM).is_none());
}

#[test]
fn balde_no_inferno_gasta_dose_em_ar_sem_mudar_terreno_exceto_caldeirao() {
    let mut w = scene(Dimension::Infernal);
    let r = ItemRegistry::new();
    let mut inv = pack(&r, ITEM_WATER_BUCKET, 1, true);
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(IVec3::new(4,80,8))).is_none());
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(IVec3::new(4,WORLD_HEIGHT,8))).is_none());
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(IVec3::new(32,81,8))).is_none());
    assert_eq!(inv.held().unwrap().item, ITEM_WATER_BUCKET);
    let before = world_to_bytes(&w);
    let used = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(SRC)).unwrap();
    assert!(used.evaporated && used.changed.is_none() && used.overflow.is_none());
    assert_eq!(used.sound, Some((jogo_voxel::audio::Sound::WaterEvaporate, SRC)));
    assert_eq!(inv.held().unwrap().item, ITEM_BUCKET);
    assert_eq!(world_to_bytes(&w), before, "nenhuma edição de voxel");
    assert_eq!(empty_bucket(&mut w, SRC, ITEM_WATER_BUCKET), None);
    assert_eq!(pour_bucket(&mut w, SRC, ITEM_WATER_BUCKET), Some(PourOutcome::Evaporated));
    w.set_block_quiet(SRC, CAULDRON);
    let mut inv = pack(&r, ITEM_WATER_BUCKET, 1, true);
    let result = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(SRC)).unwrap();
    assert_eq!(result.changed, Some(SRC));
    assert!(!result.evaporated);
    assert_eq!(result.sound, Some((jogo_voxel::audio::Sound::BucketEmpty(FluidKind::Water), SRC)));
    assert_eq!(w.get_block(SRC), CAULDRON_WATER);
    assert_eq!(inv.held().unwrap().item, ITEM_BUCKET);
    let mut f = FluidSystem::new();
    f.notify(SRC);
    for _ in 0..60 { f.tick(&mut w, 0.05); }
    assert_eq!(w.get_block(SRC), CAULDRON_WATER);
    assert_eq!(w.get_block(FAR), AIR);
}

#[test]
fn fonte_lava_da_um_balde_so_e_fluxo_nao_entra_nem_com_inventario_cheio() {
    let mut w = scene(Dimension::Overworld);
    let r = ItemRegistry::new();
    let mut inv = pack(&r, ITEM_BUCKET, 2, true);
    w.set_block_quiet(IN_FRONT, fluid_block(FluidKind::Lava, 2, true));
    w.set_block_quiet(SRC, LAVA);
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Collect(IN_FRONT)).is_none());
    let used = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Collect(SRC)).unwrap();
    assert_eq!(used.changed, Some(SRC));
    assert_eq!(used.overflow, Some(ItemStack::new(&r, ITEM_LAVA_BUCKET, 1)));
    assert_eq!(used.sound, Some((jogo_voxel::audio::Sound::BucketFill(FluidKind::Lava), SRC)));
    assert_eq!(inv.count_item(ITEM_BUCKET), 1);
    assert_eq!(inv.count_item(ITEM_LAVA_BUCKET), 0);
    assert_eq!(w.get_block(SRC), AIR);
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Collect(SRC)).is_none());
}

#[test]
fn garrafa_tira_so_agua_sem_consumir_fonte_e_criativo_sem_spam() {
    let mut w = scene(Dimension::Overworld);
    let r = ItemRegistry::new();
    w.set_block_quiet(SRC, WATER);
    let mut inv = pack(&r, ITEM_GLASS_BOTTLE, 2, true);
    let result = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::FillBottle(SRC)).unwrap();
    assert!(result.changed.is_none() && !result.evaporated);
    assert_eq!(result.overflow, Some(ItemStack::new(&r, ITEM_WATER_BOTTLE, 1)));
    assert_eq!(inv.held().unwrap().count, 1);
    assert_eq!(w.get_block(SRC), WATER);
    let mut inv = pack(&r, ITEM_GLASS_BOTTLE, 3, false);
    assert!(use_selected(&mut w, &mut inv, &r, CREATIVE, BucketAction::FillBottle(SRC)).is_some());
    assert_eq!(inv.count_item(ITEM_GLASS_BOTTLE), 3);
    assert_eq!(inv.count_item(ITEM_WATER_BOTTLE), 1);
    assert!(use_selected(&mut w, &mut inv, &r, CREATIVE, BucketAction::FillBottle(SRC)).is_none());
    let mut inv = pack(&r, ITEM_GLASS_BOTTLE, 3, true);
    w.set_block_quiet(SRC, CAULDRON_WATER);
    assert!(use_selected(&mut w, &mut inv, &r, CREATIVE, BucketAction::FillBottle(SRC)).is_none());
    assert_eq!(w.get_block(SRC), CAULDRON_WATER);
    assert_eq!(inv.count_item(ITEM_WATER_BOTTLE), 0);
}

#[test]
fn lava_colocada_usa_reacao_existente_e_criativo_mantem_balde() {
    let mut w = scene(Dimension::Overworld);
    let r = ItemRegistry::new();
    let mut inv = pack(&r, ITEM_LAVA_BUCKET, 1, false);
    assert_eq!(pour_bucket(&mut w, IVec3::new(4,80,8), ITEM_LAVA_BUCKET), None);
    w.set_block_quiet(IN_FRONT, WATER);
    assert_eq!(use_selected(&mut w, &mut inv, &r, CREATIVE, BucketAction::Pour(SRC)).unwrap().changed, Some(SRC));
    assert_eq!(inv.held().unwrap().item, ITEM_LAVA_BUCKET);
    assert_eq!(w.get_block(SRC), LAVA);
    let mut engine = FluidSystem::new();
    engine.notify(SRC);
    for _ in 0..60 { engine.tick(&mut w, 0.05); }
    assert_eq!(w.get_block(SRC), OBSIDIAN);
    assert_eq!(w.get_block(IN_FRONT), WATER);
}

#[test]
fn bloco_e_item_existentes_reabrem_sem_schema_novo() {
    let mut w = scene(Dimension::Overworld);
    assert_eq!(ITEM_LAVA_BUCKET.0, 127);
    w.set_block_quiet(SRC, LAVA);
    assert_eq!(LAVA.0, 22);
    let data = world_to_bytes(&w);
    let mut loaded = world_from_bytes(&data).unwrap();
    assert_eq!(loaded.get_block(SRC), LAVA);
    let r = ItemRegistry::new();
    let mut i = pack(&r, ITEM_BUCKET, 1, false);
    assert!(use_selected(&mut loaded, &mut i, &r, SURV, BucketAction::Collect(SRC)).is_some());
    assert_eq!(i.held().unwrap().item, ITEM_LAVA_BUCKET);
    assert_eq!(loaded.get_block(SRC), AIR);
}

#[test]
fn balde_gera_um_evento_posicional_so_para_acao_real_da_mao() {
    use jogo_voxel::audio::Sound;
    let r = ItemRegistry::new();
    let mut w = scene(Dimension::Overworld);
    w.set_block_quiet(SRC, WATER);
    let mut inv = pack(&r, ITEM_BUCKET, 1, false);
    inv.slots[1] = Some(ItemStack::new(&r, ITEM_LAVA_BUCKET, 1));
    inv.selected = 1;
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Collect(SRC)).is_none());
    inv.selected = 0;
    let collected = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Collect(SRC)).unwrap();
    assert_eq!(collected.sound, Some((Sound::BucketFill(FluidKind::Water), SRC)));
    assert_eq!(inv.held().unwrap().item, ITEM_WATER_BUCKET);
    assert_eq!(inv.slots[1].unwrap().item, ITEM_LAVA_BUCKET);
    let poured = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(FAR)).unwrap();
    assert_eq!(poured.sound, Some((Sound::BucketEmpty(FluidKind::Water), FAR)));
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(FAR)).is_none());
    inv.selected = 1;
    let lava = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::Pour(SRC)).unwrap();
    assert_eq!(lava.sound, Some((Sound::BucketEmpty(FluidKind::Lava), SRC)));
}
