use jogo_voxel::{
    block::{crop_block, crop_stage, BEETROOT_0, BEETROOT_LAST, DIRT, FARMLAND, STONE},
    crafting::{recipes, CraftingGrid},
    farming::{apply_bone_meal, crop_drops, plant_crop, random_tick, BoneMealResult, FarmRng},
    item::{
        ItemRegistry, ItemStack, ITEM_BEETROOT, ITEM_BEETROOT_SEEDS, ITEM_BEETROOT_SOUP, ITEM_BOWL,
        ITEM_STONE,
    },
    math::IVec3,
    save::{world_from_bytes, world_to_bytes},
    survival::{block_drops_with, SurvivalState},
    village::{village_plan, PoiKind},
    world::World,
};
use std::collections::HashMap;
const BED: IVec3 = IVec3::new(8, 80, 8);
const TOP: IVec3 = IVec3::new(8, 81, 8);
#[test]
fn semente_so_em_terra_arada_sem_sobrescrever_e_quatro_estagios_no_save() {
    let mut w = World::new(7);
    assert!(!plant_crop(&mut w, TOP, ITEM_BEETROOT_SEEDS));
    w.set_block(BED, DIRT);
    assert!(!plant_crop(&mut w, TOP, ITEM_BEETROOT_SEEDS));
    w.set_block(BED, FARMLAND);
    assert!(!plant_crop(&mut w, TOP, ITEM_BEETROOT));
    assert!(plant_crop(&mut w, TOP, ITEM_BEETROOT_SEEDS));
    assert_eq!(w.get_block(TOP), BEETROOT_0);
    assert!(!plant_crop(&mut w, TOP, ITEM_BEETROOT_SEEDS));
    for stage in 0..4 {
        let b = crop_block(BEETROOT_0, stage);
        assert_eq!(b.0, 293 + u16::from(stage));
        assert_eq!(crop_stage(b), Some((BEETROOT_0, stage)));
        w.set_block_quiet(TOP, b);
        let bytes = world_to_bytes(&w);
        let restored = world_from_bytes(&bytes).unwrap();
        assert_eq!(restored.get_block(TOP), b);
        assert_eq!(restored.get_block(BED), FARMLAND);
    }
}
#[test]
fn farinha_tem_falha_valida_e_so_avanca_um_estagio() {
    let mut w = World::new(7);
    w.set_block(BED, FARMLAND);
    w.set_block(TOP, BEETROOT_0);
    let mut rng = FarmRng::new(95);
    let mut success = 0;
    let mut failure = 0;
    for _ in 0..512 {
        w.set_block_quiet(TOP, BEETROOT_0);
        match apply_bone_meal(&mut w, TOP, &mut rng) {
            BoneMealResult::Grew(pos) => {
                assert_eq!(pos, vec![TOP]);
                assert_eq!(w.get_block(TOP), crop_block(BEETROOT_0, 1));
                success += 1;
            }
            BoneMealResult::ConsumedNoGrowth => {
                assert_eq!(w.get_block(TOP), BEETROOT_0);
                failure += 1;
            }
            BoneMealResult::Invalid => panic!("terra arada e estágio válido deveriam consumir"),
        }
    }
    assert!((350..420).contains(&success), "{success}/{failure}");
    w.set_block_quiet(TOP, BEETROOT_LAST);
    assert_eq!(
        apply_bone_meal(&mut w, TOP, &mut rng),
        BoneMealResult::Invalid
    );
    w.set_block_quiet(BED, STONE);
    w.set_block_quiet(TOP, BEETROOT_0);
    assert_eq!(
        apply_bone_meal(&mut w, TOP, &mut rng),
        BoneMealResult::Invalid
    );
}
#[test]
fn tick_natural_usa_luz_e_nao_avanca_em_chao_errado() {
    let mut w = World::new(7);
    for x in 2..14 {
        for z in 2..14 {
            w.set_block_quiet(IVec3::new(x, 80, z), FARMLAND);
            w.set_block_quiet(IVec3::new(x, 81, z), BEETROOT_0);
        }
    }
    let wrong = IVec3::new(14, 81, 8);
    w.set_block_quiet(IVec3::new(wrong.x, 80, wrong.z), STONE);
    w.set_block(wrong, BEETROOT_0);
    let mut rng = FarmRng::new(90);
    let advanced = random_tick(&mut w, TOP, 2048, &mut rng);
    assert!(advanced
        .iter()
        .any(|&p| crop_stage(w.get_block(p)).is_some_and(|(_, s)| s > 0)));
    assert_eq!(w.get_block(wrong), BEETROOT_0);
}
#[test]
fn loot_prematuro_so_semente_maduro_raiz_e_de_uma_a_quatro_sementes() {
    let r = ItemRegistry::new();
    let w = World::new(7);
    for stage in 0..3 {
        assert_eq!(
            crop_drops(crop_block(BEETROOT_0, stage), TOP, &r),
            vec![ItemStack::new(&r, ITEM_BEETROOT_SEEDS, 1)]
        );
    }
    let mut sizes = Vec::new();
    for x in -60..60 {
        let p = IVec3::new(x, 81, -8);
        let loot = block_drops_with(
            None,
            BEETROOT_LAST,
            w.registry.get(BEETROOT_LAST),
            p,
            None,
            &r,
            None,
            true,
        );
        assert_eq!(loot[0], ItemStack::new(&r, ITEM_BEETROOT, 1));
        assert_eq!(loot[1].item, ITEM_BEETROOT_SEEDS);
        assert!((1..=4).contains(&loot[1].count));
        sizes.push(loot[1].count);
    }
    assert!(sizes.contains(&1) && sizes.contains(&4));
}
#[test]
fn sopa_exige_seis_em_slots_e_devolve_tigela_com_mochila_cheia() {
    let r = ItemRegistry::new();
    let mut g = CraftingGrid::new(3, 3);
    for slot in [0, 1, 2, 3, 6] {
        g.cells[slot] = Some(ItemStack::new(&r, ITEM_BEETROOT, 1));
    }
    g.cells[8] = Some(ItemStack::new(&r, ITEM_BOWL, 1));
    assert_eq!(g.preview(&recipes(), &r), None);
    g.cells[5] = Some(ItemStack::new(&r, ITEM_BEETROOT, 1));
    let soup = g.craft_once(&recipes(), &r).unwrap();
    assert_eq!(soup, ItemStack::new(&r, ITEM_BEETROOT_SOUP, 1));
    assert!(g.cells.iter().all(Option::is_none));
    let mut p = SurvivalState::new();
    p.inventory
        .slots
        .fill(Some(ItemStack::new(&r, ITEM_STONE, 64)));
    p.inventory.slots[0] = Some(soup);
    p.hunger = 3.;
    p.saturation = 0.;
    assert!(p.eat_selected(&r));
    assert_eq!((p.hunger, p.saturation), (9., 7.2));
    assert_eq!(p.inventory.held(), Some(ItemStack::new(&r, ITEM_BOWL, 1)));
    assert!(!p.eat_selected(&r));
    p.inventory.slots[0] = Some(ItemStack::new(&r, ITEM_BEETROOT, 2));
    p.saturation = 0.;
    assert!(p.eat_selected(&r));
    assert_eq!((p.hunger, p.saturation), (10., 1.2));
    assert_eq!(
        p.inventory.held(),
        Some(ItemStack::new(&r, ITEM_BEETROOT, 1))
    );
}
#[test]
fn vila_tem_fileira_de_beterraba_na_horta_existente() {
    let plan = (-3..=3)
        .flat_map(|z| (-3..=3).map(move |x| (x, z)))
        .find_map(|region| village_plan(20261212, region))
        .unwrap();
    let farm = plan.poi(PoiKind::Farm).unwrap().pos;
    let entries: HashMap<_, _> = plan.placements.into_iter().collect();
    let beet: Vec<_> = entries
        .iter()
        .filter(|(_, id)| matches!(crop_stage(**id), Some((BEETROOT_0, _))))
        .collect();
    assert!((1..=9).contains(&beet.len()));
    assert!(beet.iter().any(|(_, id)| **id == BEETROOT_LAST));
    for (&p, _) in beet {
        assert_eq!((p.y, p.z), (farm.y, farm.z + 2));
        assert!((p.x - farm.x).abs() <= 4);
        assert_eq!(entries.get(&IVec3::new(p.x, p.y - 1, p.z)), Some(&FARMLAND));
    }
}

#[test]
#[ignore="usa somente o JAR Java local fornecido pelo jogador"]
fn beetroot_soup_real_local_recipe_1211(){
    let path=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_STEW_JAVA").unwrap());
    let data=jogo_voxel::vanilla_data::load_from_path(&path).unwrap();let r=ItemRegistry::new();
    let recipe=data.recipes.iter().find(|recipe|recipe.output==ITEM_BEETROOT_SOUP).unwrap();
    assert!(data.local_recipe_keys(recipe).iter().any(|k|k.ends_with("beetroot_soup")));
    let mut placements=0;
    for a in 0..9{for b in a+1..9{for bowl in 0..9{
        if bowl==a || bowl==b {continue}
        let mut g=CraftingGrid::new(3,3);
        for slot in 0..9{
            if slot==a || slot==b{continue}
            g.cells[slot]=Some(ItemStack::new(&r,if slot==bowl{ITEM_BOWL}else{ITEM_BEETROOT},1));
        }
        assert_eq!(g.craft_once(&data.recipes,&r).unwrap(),ItemStack::new(&r,ITEM_BEETROOT_SOUP,1));
        placements+=1;
    }}}
    assert_eq!(placements,252);println!("BEETROOT_SOUP_REAL_RECIPE_OK placements=252");
}
