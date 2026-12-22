use std::collections::HashMap;
use jogo_voxel::{
    audio::{synth, Sound},
    block::{STONE, STONE_SLAB_BOTTOM, WATER},
    bow::{step_player_arrow, ArrowEvent, BowDraw, FULL_DRAW_SECS},
    crafting::{recipes, CraftingGrid},
    drops::{update_drops, DroppedItem},
    endgame::{step_projectile, Projectile, ProjectileEvent, ProjectileKind},
    item::{
        Inventory, ItemRegistry, ItemStack, BOW_MAX_DURABILITY, ITEM_ARROW, ITEM_BOW,
        ITEM_FEATHER, ITEM_FLINT, ITEM_STICK, ITEM_STRING,
    },
    math::{Aabb, IVec3, Vec3},
    mobs::{Mob, MobKind},
    save::{game_from_bytes, game_to_bytes_dimensions, PlayerSave, SaveExtras},
    soundpack::candidate_stems,
    survival::{GameMode, SurvivalState},
    texture::{generate_atlas, ATLAS_LAYERS, TILE_BOW, TILE_SIZE},
    world::World,
};

const S: GameMode = GameMode::Survival;
const C: GameMode = GameMode::Creative;
const EYE: Vec3 = Vec3::new(4.5, 82.45, 8.5);
const AIM: Vec3 = Vec3::new(1.0, 0.0, 0.0);

fn kit(reg: &ItemRegistry, arrows: u8) -> Inventory {
    let mut inv = Inventory::new();
    inv.slots[0] = Some(ItemStack::new(reg, ITEM_BOW, 1));
    if arrows > 0 {
        inv.slots[14] = Some(ItemStack::new(reg, ITEM_ARROW, arrows));
    }
    inv
}

fn fire(inv: &mut Inventory, mode: GameMode, charge: f32) -> Option<Projectile> {
    let mut d = BowDraw::default();
    if !d.begin(inv, mode) {
        return None;
    }
    d.advance(charge, inv, mode);
    let shot=d.release(inv, mode, EYE, AIM);
    if let Some(p)=shot{assert_eq!(p.origin,jogo_voxel::endgame::ProjectileOrigin::Player);}
    shot
}

fn flat() -> World {
    let mut w = World::new(41);
    for x in 0..16 {
        for z in 0..16 {
            w.set_block_quiet(IVec3::new(x, 80, z), STONE);
        }
    }
    w
}

fn resolve(p: &mut Projectile, world: &World, mobs: &[Mob]) -> ArrowEvent {
    for _ in 0..130 {
        let event = step_player_arrow(p, world, mobs, 0.05);
        if event != ArrowEvent::Flying { return event; }
    }
    panic!("trajetória não terminou");
}

#[test]
fn receita_espelhada_do_arco_e_flechas_na_coluna() {
    let reg = ItemRegistry::new();
    let r = recipes();
    let s = Some(ITEM_STICK);
    let a = Some(ITEM_STRING);
    for ids in [[None,s,a,s,None,a,None,s,a], [a,s,None,a,None,s,a,s,None]] {
        let mut grid = CraftingGrid::new(3, 3);
        grid.cells = ids.map(|id| id.map(|i| ItemStack::new(&reg, i, 1))).into();
        let result = grid.craft_once_with_remainders(&r, &reg).unwrap().output;
        assert_eq!((result.item, result.count, result.durability), (ITEM_BOW, 1, Some(BOW_MAX_DURABILITY)));
    }
    let mut grid = CraftingGrid::new(3, 3);
    for (y, id) in [ITEM_FLINT, ITEM_STICK, ITEM_FEATHER].into_iter().enumerate() {
        grid.cells[y * 3 + 1] = Some(ItemStack::new(&reg, id, 1));
    }
    let result = grid.craft_once_with_remainders(&r, &reg).unwrap().output;
    assert_eq!((result.item, result.count, result.durability), (ITEM_ARROW, 4, None));
}

#[test]
fn soltura_curta_troca_cancelamento_e_municao_ausente_nao_gastam() {
    let reg = ItemRegistry::new();
    let mut inv = kit(&reg, 2);
    let original = inv.clone();
    assert!(fire(&mut inv, S, 0.1).is_none());
    assert_eq!(inv, original);
    let mut d = BowDraw::default();
    assert!(d.begin(&inv, S));
    assert!(!d.begin(&inv, S), "pressionamento repetido não reinicia");
    inv.selected = 1;
    d.advance(0.05, &inv, S);
    inv.selected = 0;
    assert!(d.release(&mut inv, S, EYE, AIM).is_none());
    assert_eq!(inv, original);
    assert!(d.begin(&inv, S));
    d.advance(1.0, &inv, S);
    d.cancel();
    assert!(d.release(&mut inv, S, EYE, AIM).is_none());
    assert_eq!(inv, original);
    assert!(d.begin(&inv, S));
    d.advance(1.0, &inv, S);
    inv.slots[14] = None;
    assert!(d.release(&mut inv, S, EYE, AIM).is_none());
    assert_eq!(inv.held(), original.held());
    assert!(fire(&mut inv, S, 1.0).is_none());
}

#[test]
fn cada_disparo_gasta_uma_flecha_e_uma_durabilidade_criativo_nunca() {
    let reg = ItemRegistry::new();
    let mut inv = kit(&reg, 2);
    let slow = fire(&mut inv, S, 0.35).unwrap();
    let fast = fire(&mut inv, S, FULL_DRAW_SECS).unwrap();
    assert!(slow.damage < fast.damage && slow.vel.length() < fast.vel.length());
    assert_eq!(fast.damage, 9.0);
    assert_eq!(inv.count_item(ITEM_ARROW), 0);
    assert_eq!(inv.held().unwrap().durability, Some(382));
    assert!(fast.recoverable && slow.recoverable);
    let before = inv.clone();
    assert!(!fire(&mut inv, C, 1.0).unwrap().recoverable);
    assert_eq!(inv, before);
    inv.slots[0].as_mut().unwrap().durability = Some(1);
    inv.slots[14] = Some(ItemStack::new(&reg, ITEM_ARROW, 1));
    assert!(fire(&mut inv, S, 1.0).is_some());
    assert!(inv.held().is_none());
    assert_eq!(inv.count_item(ITEM_ARROW), 0);
}

#[test]
fn alvo_mais_proximo_dono_imune_e_impacto_terminal() {
    let mut inv = kit(&ItemRegistry::new(), 2);
    let mut arrow = fire(&mut inv, S, 1.0).unwrap();
    let w = flat();
    let mobs = [
        Mob::new(MobKind::Zombie, Vec3::new(11.5, 81.0, 8.5), 3),
        Mob::new(MobKind::Zombie, Vec3::new(8.5, 81.0, 8.5), 9),
    ];
    let owner = EYE - Vec3::new(0.0, 1.6, 0.0);
    assert_eq!(step_projectile(&mut arrow, &w, owner, true, 0.01), ProjectileEvent::Flying);
    assert_eq!(resolve(&mut arrow, &w, &mobs), ArrowEvent::HitMob { index: 1, damage: 9.0 });
    assert_eq!(step_player_arrow(&mut arrow, &w, &mobs, 0.05), ArrowEvent::Expired);
}

#[test]
fn cobertura_respeita_laje_parede_e_fronteira_do_chunk() {
    let mut inv = kit(&ItemRegistry::new(), 4);
    let mut w = flat();
    let target = Mob::new(MobKind::Zombie, Vec3::new(9.5, 81.0, 8.5), 9);
    let u = IVec3::new(6, 81, 8);
    w.set_block_quiet(u, STONE_SLAB_BOTTOM);
    let mut p = fire(&mut inv, S, 1.0).unwrap();
    p.pos.y = 81.85;
    assert!(matches!(resolve(&mut p, &w, &[target.clone()]), ArrowEvent::HitMob { .. }));
    let mut p = fire(&mut inv, S, 1.0).unwrap();
    p.pos.y = 81.30;
    assert_eq!(resolve(&mut p, &w, &[target.clone()]), ArrowEvent::HitBlock { recoverable: true });
    assert!(p.pos.x < 6.0);
    assert_eq!(resolve(&mut p, &w, &[]), ArrowEvent::Expired);
    w.set_block_quiet(IVec3::new(6, 82, 8), STONE);
    let mut p = fire(&mut inv, C, 1.0).unwrap();
    assert_eq!(resolve(&mut p, &w, &[target]), ArrowEvent::HitBlock { recoverable: false });
    let mut p = fire(&mut inv, S, 1.0).unwrap();
    p.pos.x = 15.95;
    assert_eq!(resolve(&mut p, &w, &[]), ArrowEvent::HitBlock { recoverable: false });
}

#[test]
fn agua_freia_e_gravidade_desloca_voo() {
    let mut w = flat();
    w.set_block_quiet(EYE.block_pos(), WATER);
    let mut inv = kit(&ItemRegistry::new(), 1);
    let mut p = fire(&mut inv, S, 1.0).unwrap();
    assert_eq!(p.kind, ProjectileKind::PlayerArrow);
    assert_eq!(step_player_arrow(&mut p, &w, &[], 0.05), ArrowEvent::Flying);
    assert!(p.vel.x < 30.0 && p.pos.y < EYE.y);
}

#[test]
fn save_inventario_e_drp1_preservam_arco_gasto_sem_schema_novo() {
    let reg = ItemRegistry::new();
    let mut w = flat();
    let mut survival = SurvivalState::new();
    survival.inventory = kit(&reg, 3);
    assert!(fire(&mut survival.inventory, S, 1.0).is_some());
    let stack = survival.inventory.held().unwrap();
    w.set_drop_records(&[DroppedItem::new(stack, EYE, Vec3::ZERO)], &reg).unwrap();
    let player = PlayerSave::new(EYE, 0.0, 0.0, EYE, survival);
    let extras = SaveExtras {
        furnaces: &HashMap::new(), chests: &HashMap::new(), button_timers: &HashMap::new(),
        enchanting: &HashMap::new(), anvils: &HashMap::new(), tech: None, village: None,
        endgame: None, structures: None, brewing: None, wither: None, beacons: None,
    };
    let bytes = game_to_bytes_dimensions(41, &w, Some(&player), &extras, &[]);
    let data = game_from_bytes(&bytes).unwrap();
    let loaded = data.player.unwrap().survival.inventory;
    assert_eq!(loaded.count_item(ITEM_ARROW), 2);
    assert_eq!(loaded.held().unwrap().durability, Some(383));
    assert_eq!(data.world.drop_records()[0].stack, stack);
    let invalid = ItemStack { durability: Some(385), ..stack };
    assert!(w.set_drop_records(&[DroppedItem::new(invalid, EYE, Vec3::ZERO)], &reg).is_err());
    let atlas = generate_atlas();
    let size = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(atlas.len(), ATLAS_LAYERS as usize * size);
    assert!(atlas[TILE_BOW as usize * size..].chunks_exact(4).any(|p| p[3] == 255));
}


#[test]
fn impacto_rasante_entrega_pilha_fora_da_rocha_e_coleta_so_uma_vez() {
    let mut w = flat();
    for z in 4..11 {
        w.set_block_quiet(IVec3::new(6, 82, z), STONE);
    }
    let reg = ItemRegistry::new();
    let mut inv = kit(&reg, 1);
    let mut arrow = fire(&mut inv, S, 1.0).unwrap();
    arrow.pos = Vec3::new(5.97, 82.55, 5.5);
    arrow.vel = Vec3::new(1.0, 0.0, 28.0);
    assert_eq!(resolve(&mut arrow, &w, &[]), ArrowEvent::HitBlock { recoverable: true });
    let radius = Vec3::new(0.12, 0.12, 0.12);
    let bb = Aabb { min: arrow.pos - radius, max: arrow.pos + radius };
    assert!((4..11).all(|z| !bb.intersects(Aabb::block(IVec3::new(6, 82, z)))));
    assert_eq!(step_player_arrow(&mut arrow, &w, &[], 0.05), ArrowEvent::Expired);
    let mut drop = DroppedItem::new(ItemStack::new(&reg, ITEM_ARROW, 1), arrow.pos, Vec3::ZERO);
    drop.pickup_delay = 0.0;
    let mut drops = vec![drop];
    assert_eq!(update_drops(&mut drops, &w, arrow.pos - Vec3::new(0.0, 0.9, 0.0), &mut inv, &reg, 0.05), 1);
    assert!(drops.is_empty());
    assert_eq!(update_drops(&mut drops, &w, arrow.pos, &mut inv, &reg, 0.05), 0);
    assert_eq!(inv.count_item(ITEM_ARROW), 1);
    let sound = synth(Sound::BowShoot, 8_000, 9);
    assert!(sound.iter().any(|v| v.abs() > 0.10));
    assert_eq!(candidate_stems(Sound::BowShoot), &["random/bow"]);
}
