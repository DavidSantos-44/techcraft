use jogo_voxel::{
    crafting::{recipes, CraftingGrid},
    drops::DroppedItem,
    item::{
        Inventory, ItemRegistry, ItemStack, ITEM_IRON_INGOT, ITEM_PLANKS, ITEM_SHIELD,
        ITEM_SPRUCE_PLANKS, SHIELD_MAX_DURABILITY,
    },
    math::Vec3,
    mobs::{MobOutcome, PlayerStrike},
    save::{game_from_bytes, game_to_bytes, world_to_bytes, PlayerSave},
    shield::{ShieldBlock, ShieldUse},
    survival::{GameMode, SurvivalState},
    world::World,
};

const NORTH: Vec3 = Vec3::new(0., 0., -1.);
const SOUTH: Vec3 = Vec3::new(0., 0., 1.);
const SURV: GameMode = GameMode::Survival;
fn shield(reg: &ItemRegistry, durability: u16) -> Inventory {
    let mut inv = Inventory::new();
    let mut stack = ItemStack::new(reg, ITEM_SHIELD, 1);
    stack.durability = Some(durability);
    inv.slots[0] = Some(stack);
    inv
}
fn ready(inv: &Inventory) -> ShieldUse {
    let mut usage = ShieldUse::default();
    assert!(usage.begin(inv));
    for _ in 0..5 {
        usage.advance(inv, 0.05);
    }
    assert!(usage.is_blocking(inv));
    usage
}
#[test]
fn cinco_ticks_sem_frame_rate_atalhos_e_interrupcao_por_slot() {
    let r = ItemRegistry::new();
    for (frames, hz) in [(5, 20.), (15, 60.), (30, 120.), (45, 180.), (60, 240.)] {
        let mut inv = shield(&r, 336);
        inv.slots[1] = inv.slots[0];
        let mut usage = ShieldUse::default();
        assert!(usage.begin(&inv));
        for _ in 0..frames - 1 {
            usage.advance(&inv, 1. / hz);
        }
        assert!(!usage.is_blocking(&inv), "{hz}");
        usage.advance(&inv, 1. / hz);
        assert!(usage.is_blocking(&inv), "{hz}");
        inv.selected = 1;
        assert!(!usage.is_blocking(&inv));
        usage.advance(&inv, 0.05);
        inv.selected = 0;
        assert!(!usage.is_active(&inv));
    }
    let inv = shield(&r, 0);
    assert!(!ShieldUse::default().begin(&inv));
}
#[test]
fn frente_e_flecha_versus_costas_lado_e_sobre_cabeca() {
    let r = ItemRegistry::new();
    let mut inv = shield(&r, 336);
    let mut usage = ready(&inv);
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, SOUTH, 4.),
        ShieldBlock::Miss
    );
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, Vec3::new(1., 0., 0.), 4.),
        ShieldBlock::Miss
    );
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, Vec3::new(0., 1., 0.), 4.),
        ShieldBlock::Miss
    );
    let arrow_vel = Vec3::new(0., -2., 5.);
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, arrow_vel * -1., 4.),
        ShieldBlock::Blocked { broke: false }
    );
    assert_eq!(inv.held().unwrap().durability, Some(331));
    assert!(usage.is_blocking(&inv));
    usage.cancel();
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, NORTH, 4.),
        ShieldBlock::Miss
    );
}
#[test]
fn dano_baixo_e_criativo_preservam_uso_e_quebra_e_unica() {
    let r = ItemRegistry::new();
    let mut inv = shield(&r, 4);
    let mut usage = ready(&inv);
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, NORTH, 2.99),
        ShieldBlock::Blocked { broke: false }
    );
    assert_eq!(
        usage.block_hit(&mut inv, GameMode::Creative, NORTH, NORTH, 10.),
        ShieldBlock::Blocked { broke: false }
    );
    assert_eq!(inv.held().unwrap().durability, Some(4));
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, NORTH, 3.0),
        ShieldBlock::Blocked { broke: true }
    );
    assert_eq!(inv.held(), None);
    assert_eq!(
        usage.block_hit(&mut inv, SURV, NORTH, NORTH, 3.0),
        ShieldBlock::Miss
    );
}
#[test]
fn agregado_inclui_os_dois_sem_escudo_e_preserva_so_o_golpe_de_tras() {
    let r = ItemRegistry::new();
    let from_front = PlayerStrike {
        husk_unarmed:false,
        cave_spider_bite:false,
        source: NORTH,
        damage: 4.,
        knockback: SOUTH * 7.,
        wither_secs: 6.,
    };
    let from_back = PlayerStrike {
        husk_unarmed:false,
        cave_spider_bite:false,
        source: SOUTH,
        damage: 2.,
        knockback: NORTH * 7.,
        wither_secs: 0.,
    };
    let mut out = MobOutcome::default();
    out.add_player_strike(from_front);
    out.add_player_strike(from_back);
    assert_eq!(out.player_damage, 6.);
    assert_eq!(out.player_knockback, Vec3::ZERO);
    assert_eq!(out.player_wither_secs, 6.);
    let mut inv = shield(&r, 336);
    let mut usage = ready(&inv);
    out.filter_player_strikes(|hit| {
        matches!(
            usage.block_hit(&mut inv, SURV, NORTH, hit.source, hit.damage),
            ShieldBlock::Blocked { .. }
        )
    });
    assert_eq!(out.player_strikes, vec![from_back]);
    assert_eq!(out.player_damage, 2.);
    assert_eq!(out.player_knockback, from_back.knockback);
    assert_eq!(out.player_wither_secs, 0.);
}
#[test]
fn receita_y_aceita_mistura_e_produz_um_escudo() {
    let r = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    for (slot, id) in [
        (0, ITEM_PLANKS),
        (1, ITEM_IRON_INGOT),
        (2, ITEM_PLANKS),
        (3, ITEM_SPRUCE_PLANKS),
        (4, ITEM_PLANKS),
        (5, ITEM_SPRUCE_PLANKS),
        (7, ITEM_SPRUCE_PLANKS),
    ] {
        grid.cells[slot] = Some(ItemStack::new(&r, id, 1));
    }
    assert_eq!(ITEM_SHIELD.0, 628);
    assert_eq!(SHIELD_MAX_DURABILITY, 336);
    assert_eq!(
        grid.craft_once(&recipes(), &r),
        Some(ItemStack::new(&r, ITEM_SHIELD, 1))
    );
    assert!(grid.cells.iter().all(Option::is_none));
}
#[test]
fn escudo_desgastado_reabre_no_jogador_e_no_chao() {
    let r = ItemRegistry::new();
    let inv = shield(&r, 331);
    let mut survival = SurvivalState::new();
    survival.inventory = inv;
    let pos = Vec3::new(8.5, 70.0, 8.5);
    let p = PlayerSave::new(pos, 0., 0., pos, survival);
    let w = World::new(11);
    let loaded = game_from_bytes(&game_to_bytes(&w, Some(&p), &Default::default())).unwrap();
    let stack = loaded.player.unwrap().survival.inventory.held().unwrap();
    assert_eq!(stack.item, ITEM_SHIELD);
    assert_eq!(stack.durability, Some(331));
    let mut w = w;
    w.set_drop_records(&[DroppedItem::new(stack, pos, Vec3::ZERO)], &r)
        .unwrap();
    let loaded = game_from_bytes(&world_to_bytes(&w)).unwrap();
    assert_eq!(loaded.world.drop_records()[0].stack, stack);
}

#[test]
fn contato_de_zumbi_e_flecha_da_simulacao_passam_pela_mesma_defesa() {
    use jogo_voxel::{
        block::STONE,
        endgame::{step_projectile, Projectile, ProjectileEvent},
        math::IVec3,
        mobs::{update_mobs, Mob, MobKind},
    };
    let mut world = World::new(11);
    for z in 0..16 {
        for x in 0..16 {
            world.set_block_quiet(IVec3::new(x, 80, z), STONE);
        }
    }
    let pos = Vec3::new(8.5, 81., 8.5);
    let mut zombies = vec![Mob::new(MobKind::Zombie, pos + NORTH, 11)];
    let mut out = update_mobs(&mut zombies, &world, pos, true, -0.3, 0.05);
    assert_eq!(out.player_strikes.len(), 1);
    assert!(out.player_damage > 0.);
    let r = ItemRegistry::new();
    let mut inv = shield(&r, 336);
    let mut use_shield = ready(&inv);
    out.filter_player_strikes(|hit| {
        matches!(
            use_shield.block_hit(&mut inv, SURV, NORTH, hit.source - pos, hit.damage),
            ShieldBlock::Blocked { .. }
        )
    });
    assert_eq!(out.player_damage, 0.);
    assert_eq!(out.player_knockback, Vec3::ZERO);
    let mut shot = Projectile::skeleton_arrow(Vec3::new(8.5, 82.1, 5.5), Vec3::new(8.5, 82., 8.5));
    let mut hit = ProjectileEvent::Flying;
    for _ in 0..40 {
        hit = step_projectile(&mut shot, &world, pos, true, 0.05);
        if hit != ProjectileEvent::Flying {
            break;
        }
    }
    assert_eq!(hit, ProjectileEvent::HitPlayer);
    assert!(matches!(
        use_shield.block_hit(&mut inv, SURV, NORTH, shot.vel * -1., shot.damage),
        ShieldBlock::Blocked { .. }
    ));
}

#[test]
fn bloqueio_de_flecha_ricocheteia_sem_dano_duplo_ou_drop() {
    use jogo_voxel::{
        block::STONE, bow::{step_player_arrow,ArrowEvent},
        endgame::{step_projectile,Projectile,ProjectileEvent,ProjectileKind},
        math::IVec3,
    };
    let mut w=World::new(19);
    for x in 0..16 {for z in 0..16 {w.set_block_quiet(IVec3::new(x,80,z),STONE);}}
    let pos=Vec3::new(8.5,81.0,8.5);
    let mut shot=Projectile::skeleton_arrow(Vec3::new(8.5,82.0,5.5),Vec3::new(8.5,82.,8.5));
    let mut hit=ProjectileEvent::Flying;
    for _ in 0..40 {
        hit=step_projectile(&mut shot,&w,pos,true,0.05);
        if hit!=ProjectileEvent::Flying {break;}
    }
    assert_eq!(hit,ProjectileEvent::HitPlayer);
    let r=ItemRegistry::new();
    let mut inv=shield(&r,5);
    let mut hand=ready(&inv);
    let incoming=shot.vel * -1.;
    assert_eq!(hand.block_hit(&mut inv,SURV,SOUTH,incoming,shot.damage),ShieldBlock::Miss);
    assert_eq!(inv.held().unwrap().durability,Some(5));
    assert_eq!(shot.kind,ProjectileKind::SkeletonArrow);
    assert_eq!(hand.block_hit(&mut inv,SURV,NORTH,incoming,shot.damage),ShieldBlock::Blocked{broke:true});
    assert!(inv.held().is_none());
    let at=shot.pos;
    assert!(shot.deflect_skeleton_arrow());
    assert_eq!(shot.pos,at);
    assert!(shot.vel.dot(NORTH)>0.);
    assert!((shot.vel.length()-incoming.length()*0.1).abs()<1e-4);
    assert_eq!(shot.kind,ProjectileKind::PlayerArrow);
    assert_eq!(shot.origin,jogo_voxel::endgame::ProjectileOrigin::Player);
    assert!(!shot.deflect_skeleton_arrow(),"mesmo projétil não ricocheteia duas vezes");
    // Mesmo com a vítima na posição inicial e ainda targetable,
    // segue o caminho outbound de flecha do jogador.
    assert_eq!(step_projectile(&mut shot,&w,pos,true,0.05),ProjectileEvent::Flying);
    assert!(shot.pos.z<at.z);
    let collision=(0..40).find_map(|_|{
        let e=step_player_arrow(&mut shot,&w,&[],0.05);
        (e!=ArrowEvent::Flying).then_some(e)
    });
    assert_eq!(collision,Some(ArrowEvent::HitBlock{recoverable:false}));
}
