use jogo_voxel::{
    block::{
        cauldron_block, cauldron_level, collision_shape_boxes, fluid_info, is_full_cube, AIR,
        CAULDRON, CAULDRON_WATER, STONE, WATER,
    },
    bucket::{source_in_sight, use_selected, BucketAction},
    dimension::Dimension,
    fluid::{fill_bucket, pour_bucket, PourOutcome},
    item::{
        Inventory, ItemId, ItemRegistry, ItemStack, ITEM_GLASS_BOTTLE, ITEM_STONE,
        ITEM_WATER_BOTTLE, ITEM_WATER_BUCKET,
    },
    math::{IVec3, Vec3},
    save::{world_from_bytes, world_to_bytes},
    survival::GameMode,
    weather::rain_fill_cauldron,
    world::World,
};

const POS: IVec3 = IVec3::new(4, 81, 8);
const SURV: GameMode = GameMode::Survival;
fn setup(dim: Dimension, level: u8) -> World {
    let mut w = World::new_dimension(6, dim);
    w.set_block(POS, cauldron_block(level).unwrap());
    w
}
fn held(reg: &ItemRegistry, id: ItemId, count: u8) -> Inventory {
    let mut inv = Inventory::new();
    inv.slots.fill(Some(ItemStack::new(reg, ITEM_STONE, 64)));
    inv.slots[0] = Some(ItemStack::new(reg, id, count));
    inv
}

#[test]
fn doses_uma_a_uma_inclusive_com_inventario_cheio() {
    let r = ItemRegistry::new();
    let mut w = setup(Dimension::Overworld, 3);
    let mut inv = held(&r, ITEM_GLASS_BOTTLE, 3);
    for next in (0..3).rev() {
        let out = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::FillBottle(POS)).unwrap();
        assert_eq!(out.changed, Some(POS));
        assert_eq!(cauldron_level(w.get_block(POS)), Some(next));
        assert_eq!(out.overflow.is_some(), next != 0);
        if let Some(output) = out.overflow {
            assert_eq!(output, ItemStack::new(&r, ITEM_WATER_BOTTLE, 1));
        }
    }
    assert_eq!(inv.held().unwrap().item, ITEM_WATER_BOTTLE);
    for next in 1..=3 {
        inv.slots[0] = Some(ItemStack::new(&r, ITEM_WATER_BOTTLE, 1));
        let out = use_selected(&mut w, &mut inv, &r, SURV, BucketAction::PourBottle(POS)).unwrap();
        assert_eq!(out.changed, Some(POS));
        assert_eq!(out.overflow, None);
        assert_eq!(inv.held().unwrap().item, ITEM_GLASS_BOTTLE);
        assert_eq!(cauldron_level(w.get_block(POS)), Some(next));
    }
    inv.slots[0] = Some(ItemStack::new(&r, ITEM_WATER_BOTTLE, 1));
    assert!(use_selected(&mut w, &mut inv, &r, SURV, BucketAction::PourBottle(POS)).is_none());
    assert_eq!(inv.held().unwrap().item, ITEM_WATER_BOTTLE);
}

#[test]
fn balde_so_recolhe_tres_e_completa_parciais_ate_no_nether() {
    for dim in [Dimension::Overworld, Dimension::Infernal] {
        for level in 0..=2 {
            let mut w = setup(dim, level);
            assert!(fill_bucket(&mut w, POS).is_none());
            assert_eq!(cauldron_level(w.get_block(POS)), Some(level));
            assert_eq!(
                pour_bucket(&mut w, POS, ITEM_WATER_BUCKET),
                Some(PourOutcome::Placed)
            );
            assert_eq!(w.get_block(POS), CAULDRON_WATER);
            assert_eq!(fill_bucket(&mut w, POS), Some(ITEM_WATER_BUCKET));
            assert_eq!(w.get_block(POS), CAULDRON);
        }
    }
}
#[test]
fn recipiente_oculta_fonte_atras_em_todos_os_niveis() {
    for level in 0..=3 {
        let mut w = setup(Dimension::Overworld, level);
        w.set_block_quiet(IVec3::new(5, 81, 8), WATER);
        assert!(source_in_sight(&w, Vec3::new(3.5, 81.5, 8.5), Vec3::new(1.0, 0.0, 0.0)).is_none());
    }
}
#[test]
fn ids_binarios_antigos_e_novos_roundtrip_e_nao_viram_fluido() {
    for (level, id) in [210, 285, 286, 211].into_iter().enumerate() {
        let w = setup(Dimension::Overworld, level as u8);
        let block = w.get_block(POS);
        assert_eq!(block.0, id);
        assert_eq!(fluid_info(block), None);
        assert!(!is_full_cube(block));
        let bytes = world_to_bytes(&w);
        let restored = world_from_bytes(&bytes).unwrap();
        assert_eq!(restored.get_block(POS).0, id);
        assert_eq!(world_to_bytes(&restored), bytes);
    }
}
#[test]
fn chuva_respeita_ceus_e_nao_transborda() {
    let mut w = setup(Dimension::Overworld, 0);
    assert!(!rain_fill_cauldron(&mut w, POS, false));
    for level in 1..=3 {
        assert!(rain_fill_cauldron(&mut w, POS, true));
        assert_eq!(cauldron_level(w.get_block(POS)), Some(level));
    }
    assert!(!rain_fill_cauldron(&mut w, POS, true));
    let mut w = setup(Dimension::Overworld, 1);
    w.set_block(IVec3::new(4, 83, 8), STONE);
    assert!(!rain_fill_cauldron(&mut w, POS, true));
    let mut w = setup(Dimension::Infernal, 2);
    assert!(!rain_fill_cauldron(&mut w, POS, true));
}

#[test]
fn niveis_tem_colisao_identica_e_estado_do_modelo_correto() {
    use jogo_voxel::{
        vanilla_loot::{block_state_props, block_vanilla_id},
        vanilla_model::block_mappings,
    };
    let base = collision_shape_boxes(CAULDRON, [AIR; 4], [false; 4]);
    assert!(!base.is_empty());
    let mappings = block_mappings();
    for (level, expected) in ["", "1", "2", "3"].into_iter().enumerate() {
        let block = cauldron_block(level as u8).unwrap();
        let name = if level == 0 {
            "cauldron"
        } else {
            "water_cauldron"
        };
        let state = if level == 0 {
            vec![]
        } else {
            vec![("level", expected)]
        };
        assert_eq!(collision_shape_boxes(block, [AIR; 4], [false; 4]), base);
        let model = mappings.iter().find(|model| model.block == block).unwrap();
        assert_eq!(model.blockstate, name);
        assert_eq!(model.state, state);
        assert_eq!(block_vanilla_id(block), Some(name));
        assert_eq!(block_state_props(block), state);
    }
}
