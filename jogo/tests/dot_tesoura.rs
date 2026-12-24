use jogo_voxel::block::{AIR, DIRT, GRASS, STONE, TALL_GRASS};
use jogo_voxel::breeding::{self, COURTSHIP_TICKS};
use jogo_voxel::crafting::{recipes, CraftingGrid};
use jogo_voxel::item::{
    ItemRegistry, ItemStack, ITEM_IRON_INGOT, ITEM_RAW_MUTTON, ITEM_SHEARS, ITEM_WHEAT, ITEM_WOOL,
    SHEARS_DURABILITY,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{update_mobs, Mob, MobKind};
use jogo_voxel::shearing::{apply_graze, shear_held, GrazeRequest};
use jogo_voxel::survival::{GameMode, SurvivalState};
use jogo_voxel::world::World;

const FEET: IVec3 = IVec3::new(8, 80, 8);
const FLOOR: IVec3 = IVec3::new(8, 79, 8);
const POS: Vec3 = Vec3::new(8.5, 80.0, 8.5);

fn player(reg: &ItemRegistry) -> SurvivalState {
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(reg, ITEM_SHEARS, 1));
    player
}

fn next_request(mobs: &mut Vec<Mob>, world: &World) -> Option<GrazeRequest> {
    for _ in 0..120 {
        mobs[0].think_timer = 0.0; // Replay actual AI decisions, not a mock graze.
        let out = update_mobs(mobs, world, POS, true, 0.0, 0.0);
        if let Some(req) = out.wool_grazes.first() {
            return Some(*req);
        }
    }
    None
}

#[test]
fn craft_mirrored_diagonal_and_consume_exactly_two_iron() {
    let reg = ItemRegistry::new();
    for (width, a, b) in [(2, 0, 3), (2, 1, 2), (3, 4, 8), (3, 5, 7)] {
        let mut grid = CraftingGrid::new(width, width);
        grid.cells[a] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 2));
        grid.cells[b] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 1));
        let result = grid.craft_once(&recipes(), &reg).unwrap();
        assert_eq!(
            (result.item, result.count, result.durability),
            (ITEM_SHEARS, 1, Some(238))
        );
        assert_eq!(grid.cells[a].unwrap().count, 1);
        assert!(grid.cells[b].is_none());
    }
    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[0] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 1));
    grid.cells[1] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 1));
    assert_ne!(
        grid.preview(&recipes(), &reg).map(|it| it.item),
        Some(ITEM_SHEARS)
    );
    assert_eq!(reg.get(ITEM_SHEARS).unwrap().max_stack, 1);
}

#[test]
fn one_harvest_one_wear_with_creative_and_breakage() {
    let reg = ItemRegistry::new();
    let mut p = player(&reg);
    let mut sheep = Mob::new(MobKind::Sheep, POS, 1);
    let first = shear_held(&mut sheep, &mut p, &reg).unwrap();
    assert!(sheep.is_sheared());
    assert_eq!(first.wool.item, ITEM_WOOL);
    assert!((1..=3).contains(&first.wool.count));
    assert_eq!(
        p.inventory.held().unwrap().durability,
        Some(SHEARS_DURABILITY - 1)
    );
    assert!(!first.tool_broke);
    assert!(shear_held(&mut sheep, &mut p, &reg).is_none());
    assert_eq!(
        p.inventory.held().unwrap().durability,
        Some(SHEARS_DURABILITY - 1)
    );
    sheep.restore_sheared(false);
    p.inventory.slots[0].as_mut().unwrap().durability = Some(1);
    p.mode = GameMode::Creative;
    assert!(!shear_held(&mut sheep, &mut p, &reg).unwrap().tool_broke);
    assert_eq!(p.inventory.held().unwrap().durability, Some(1));
    sheep.restore_sheared(false);
    p.mode = GameMode::Survival;
    assert!(shear_held(&mut sheep, &mut p, &reg).unwrap().tool_broke);
    assert!(p.inventory.held().is_none());
}

#[test]
fn rejects_invalid_tool_species_dead_ecology_and_baby_without_wear() {
    let reg = ItemRegistry::new();
    let mut p = player(&reg);
    let mut sheep = Mob::new(MobKind::Sheep, POS, 1);
    let mut pig = Mob::new(MobKind::Pig, POS, 3);
    assert!(shear_held(&mut pig, &mut p, &reg).is_none());
    sheep.eco_id = Some(11);
    assert!(shear_held(&mut sheep, &mut p, &reg).is_none());
    sheep.eco_id = None;
    sheep.health = 0.0;
    assert!(shear_held(&mut sheep, &mut p, &reg).is_none());
    sheep.health = 2.0;
    p.inventory.slots[0].as_mut().unwrap().durability = Some(0);
    assert!(shear_held(&mut sheep, &mut p, &reg).is_none());
    p.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_WHEAT, 1));
    assert!(shear_held(&mut sheep, &mut p, &reg).is_none());
    p = player(&reg);

    let mut world = World::new(1);
    world.set_block_quiet(FLOOR, GRASS);
    let mut mobs = vec![sheep, Mob::new(MobKind::Sheep, POS, 5)];
    for sheep in &mut mobs {
        assert!(breeding::feed(sheep, ITEM_WHEAT, 0));
    }
    assert_eq!(breeding::tick(&mut mobs, &world, COURTSHIP_TICKS), 1);
    assert!(mobs[2].is_juvenile());
    assert!(shear_held(&mut mobs[2], &mut p, &reg).is_none());
    assert_eq!(
        p.inventory.held().unwrap().durability,
        Some(SHEARS_DURABILITY)
    );
}

#[test]
fn graze_real_turf_only_and_stale_graze_cannot_regrow() {
    let reg = ItemRegistry::new();
    let mut p = player(&reg);
    let mut world = World::new(1);
    world.set_block_quiet(FLOOR, DIRT);
    let mut mobs = vec![Mob::new(MobKind::Sheep, POS, 1)];
    assert!(shear_held(&mut mobs[0], &mut p, &reg).is_some());
    assert!(next_request(&mut mobs, &world).is_none());
    assert!(mobs[0].is_sheared());
    world.set_block_quiet(FLOOR, GRASS);
    let graze = next_request(&mut mobs, &world).unwrap();
    world.set_block_quiet(FLOOR, STONE);
    assert!(apply_graze(&mut mobs, &mut world, graze).is_none());
    assert!(mobs[0].is_sheared());
    world.set_block_quiet(FLOOR, GRASS);
    let graze = next_request(&mut mobs, &world).unwrap();
    assert_eq!(apply_graze(&mut mobs, &mut world, graze), Some(FLOOR));
    assert_eq!(world.get_block(FLOOR), DIRT);
    assert!(!mobs[0].is_sheared());
    assert!(apply_graze(&mut mobs, &mut world, graze).is_none());
    assert!(shear_held(&mut mobs[0], &mut p, &reg).is_some());
    world.set_block_quiet(FEET, TALL_GRASS);
    let graze = next_request(&mut mobs, &world).unwrap();
    assert_eq!(apply_graze(&mut mobs, &mut world, graze), Some(FEET));
    assert_eq!(world.get_block(FEET), AIR);
    assert_eq!(world.get_block(FLOOR), DIRT);
    assert!(!mobs[0].is_sheared());
}

#[test]
fn loot_and_environment_death_keep_meat_but_never_wool_if_shorn() {
    let reg = ItemRegistry::new();
    let mut sheep = Mob::new(MobKind::Sheep, POS, 1);
    assert!(sheep
        .death_loot_with(None, &reg, true)
        .0
        .iter()
        .any(|s| s.item == ITEM_WOOL));
    let mut p = player(&reg);
    assert!(shear_held(&mut sheep, &mut p, &reg).is_some());
    let (loot, xp) = sheep.death_loot_with(None, &reg, true);
    assert!(!loot.iter().any(|s| s.item == ITEM_WOOL));
    assert!(loot.iter().any(|s| s.item == ITEM_RAW_MUTTON));
    assert!(xp >= 1);
    sheep.health = 0.0;
    let mut mobs = vec![sheep];
    let world = World::new(1);
    let outcome = update_mobs(&mut mobs, &world, POS, true, 0.0, 0.0);
    let death = &outcome.deaths[0];
    assert!(death.sheared);
    let mut ghost = Mob::new(death.kind, death.pos, death.id);
    ghost.restore_sheared(death.sheared);
    assert!(!ghost
        .death_loot_with(None, &reg, false)
        .0
        .iter()
        .any(|s| s.item == ITEM_WOOL));
}

#[test]
fn modelo_e_arquivo_trocam_so_a_camada_de_la() {
    use jogo_voxel::farm_save::{decode, encode, restore, FarmRecord};
    use jogo_voxel::mob_model::{live_mob_parts, EntitySheet, MobModelParams, PartTex};
    use jogo_voxel::save::{game_from_bytes, world_to_bytes};
    use jogo_voxel::icones::icone_plano_do_nome;
    let a = FarmRecord {
        id: 11, kind: MobKind::Sheep, pos: POS, yaw: 0.0,
        health: 8.0, juvenile_ticks: 0, cooldown_ticks: 0, egg_seconds_left: None, sheared: false,
        wool_color: jogo_voxel::dye_palette::DyeColor::White,
        extra: None,
    };
    let prior = encode(&[a]).unwrap();
    assert_eq!(&prior[..4], b"FAR1");
    assert!(!decode(&prior).unwrap().0[0].sheared);
    let mut world = World::new(1);
    world.set_farm_records(&[FarmRecord { sheared: true, ..a }]).unwrap();
    assert_eq!(&encode(&world.farm_records()).unwrap()[..4], b"FAR2");
    let reopened = game_from_bytes(&world_to_bytes(&world)).unwrap();
    let mut mobs = Vec::new();
    restore(&mut mobs, &reopened.world.farm_records(), 0);
    assert!(mobs[0].is_sheared());
    let shorn = live_mob_parts(&mobs[0], &MobModelParams::idle());
    assert!(!shorn.is_empty());
    assert!(!shorn.iter().any(|p| matches!(p.tex, PartTex::Sheet { sheet: EntitySheet::SheepFur,.. })));
    mobs[0].restore_sheared(false);
    let full = live_mob_parts(&mobs[0], &MobModelParams::idle());
    assert_eq!(full.len() - shorn.len(), 6); // corpo, capuz e quatro pernas
    assert!(icone_plano_do_nome("tesoura").is_some());
}

#[test]
fn as_16_cores_tingem_tosquiam_e_dao_loot_sem_duplicar() {
    use jogo_voxel::{dye_palette::DyeColor as C,shearing::dye_held};
    let reg=ItemRegistry::new();
    let mut p=player(&reg);
    for color in C::ALL {
        let mut m=Mob::new(MobKind::Sheep,POS,37);
        p.inventory.slots[0]=Some(ItemStack::new(&reg,C::Black.dye(),2));
        assert!(dye_held(&mut m,&mut p));
        p.inventory.slots[0]=Some(ItemStack::new(&reg,color.dye(),2));
        assert_eq!(dye_held(&mut m,&mut p),color!=C::Black);
        assert!(!dye_held(&mut m,&mut p));
        assert_eq!(m.wool_color(),color);
        p.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_SHEARS,1));
        let harvest=shear_held(&mut m,&mut p,&reg).unwrap();
        assert_eq!(harvest.wool.item,color.wool());
        assert!(shear_held(&mut m,&mut p,&reg).is_none());
        assert!(!m.death_loot_all(&reg).0.iter().any(|s|C::from_wool(s.item).is_some()));
        m.restore_sheared(false);
        let drops=m.death_loot_all(&reg).0;
        assert_eq!(drops.iter().filter(|s|C::from_wool(s.item).is_some()).map(|s|(s.item,s.count)).collect::<Vec<_>>(),vec![(color.wool(),1)]);
    }
    println!("SHEEP_COLOR_LOOT_OK colors=16 shorn=16 restored=16");
}

#[test]
fn casal_vermelho_amarelo_nasce_laranja_e_reabre() {
    use jogo_voxel::{dye_palette::DyeColor as C,shearing::dye_held,farm_save::{snapshot,restore},save::{world_to_bytes,game_from_bytes}};
    let reg=ItemRegistry::new();let mut p=player(&reg);
    let mut world=World::new(1);world.set_block_quiet(FLOOR,GRASS);
    let mut mobs=vec![Mob::new(MobKind::Sheep,POS,1),Mob::new(MobKind::Sheep,POS,3)];
    for (mob,color) in mobs.iter_mut().zip([C::Red,C::Yellow]){
        p.inventory.slots[0]=Some(ItemStack::new(&reg,color.dye(),1));
        assert!(dye_held(mob,&mut p));assert!(breeding::feed(mob,ITEM_WHEAT,0));
    }
    assert_eq!(breeding::tick(&mut mobs,&world,COURTSHIP_TICKS),1);
    assert!(mobs[2].is_juvenile());assert_eq!(mobs[2].wool_color(),C::Orange);
    world.set_farm_records(&snapshot(&mobs,COURTSHIP_TICKS)).unwrap();
    let game=game_from_bytes(&world_to_bytes(&world)).unwrap();
    let mut reopened=Vec::new();restore(&mut reopened,&game.world.farm_records(),0);
    let young=reopened.iter().find(|m|m.is_juvenile()).unwrap();
    assert_eq!(young.wool_color(),C::Orange);
    println!("SHEEP_COLOR_BREED_OK parents=2 orange=1 reopened=1");
}
