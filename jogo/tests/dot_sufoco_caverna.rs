use jogo_voxel::{
    block::{AIR, GLASS, LEAVES, SAND, STONE, STONE_SLAB_BOTTOM, WATER},
    chunk::{Chunk, ChunkPos},
    falling_blocks::FallingRuntime,
    item::{ItemRegistry, ItemStack, ITEM_IRON_HELMET, ITEM_IRON_PICKAXE, ITEM_IRON_SHOVEL},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast,
    survival::{Breaking, GameMode, SurvivalState},
    world::World,
};

fn shaft() -> (World, Player, IVec3) {
    let mut w = World::new(17);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    for x in 6..=10 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, 80, z), STONE);
        }
    }
    let support = IVec3::new(8, 86, 8);
    w.set_block_quiet(support, STONE);
    w.set_block_quiet(support + IVec3::new(0, 1, 0), SAND);
    w.set_block_quiet(support + IVec3::new(0, 2, 0), SAND);
    (w, Player::new(Vec3::new(8.5, 81., 8.5)), support)
}

#[test]
fn areia_de_mineracao_real_sufoca_so_enquanto_cobre_os_olhos() {
    let (mut w, mut p, support) = shaft();
    let r = ItemRegistry::new();
    let mut state = SurvivalState::new();
    let mut runtime = FallingRuntime::default();
    let hit = raycast(&w, p.eye(), Vec3::new(0., 1., 0.), 4.).unwrap();
    assert_eq!((hit.block, hit.normal), (support, IVec3::new(0, -1, 0)));
    quarry(
        &mut w,
        hit.block,
        ItemStack::new(&r, ITEM_IRON_PICKAXE, 1),
        &r,
    );
    runtime.notice(&w, hit.block, true);
    let mut buried = 0;
    let mut first = None;
    let mut damage_frames = Vec::new();
    for frame in 1..=230 {
        let dt = 1. / 60.;
        p.update(&w, Vec3::ZERO, false, false, dt);
        state.tick_environment(dt, p.in_water, p.head_in_water, p.in_lava, &r);
        let damage = state.tick_suffocation(&w, &p, dt);
        if damage > 0. {
            assert_eq!(damage, 1.);
            damage_frames.push(frame);
        }
        if w.get_block(p.eye().block_pos()) == SAND {
            first.get_or_insert(frame);
            buried += 1;
        }
        let falls = runtime.advance(&mut w, dt, |_| true);
        for pos in falls.changed {
            runtime.notice(&w, pos, true);
        }
    }
    eprintln!(
        "olhos em areia a partir do frame {first:?} por {buried} passos; pés {:?}; vida {}",
        p.pos, state.health
    );
    assert!(buried > 90, "queda física concluiu");
    assert_eq!(p.pos.y, 81.);
    assert_eq!(damage_frames.first().copied(), first);
    assert!(damage_frames.windows(2).all(|pair| pair[1] - pair[0] == 30));
    assert_eq!(damage_frames.len(), 6);
    assert_eq!(state.health, 14.);
    assert_eq!(state.air_timer, 15.);
    let found = raycast(&w, p.eye(), Vec3::new(0., 0., 1.), 4.).unwrap();
    assert_eq!(found.id, SAND);
    assert_eq!(found.block, p.eye().block_pos());
    quarry(
        &mut w,
        found.block,
        ItemStack::new(&r, ITEM_IRON_SHOVEL, 1),
        &r,
    );
    runtime.notice(&w, found.block, true);
    for _ in 0..60 {
        let dt = 1. / 60.;
        p.update(&w, Vec3::ZERO, false, false, dt);
        assert_eq!(state.tick_suffocation(&w, &p, dt), 0.);
    }
    assert_eq!(state.health, 14.);
}

fn quarry(w: &mut World, pos: IVec3, tool: ItemStack, r: &ItemRegistry) {
    let mut breaking = Breaking::default();
    let id = w.get_block(pos);
    for _ in 0..300 {
        if breaking.advance(
            pos,
            id,
            w.registry.get(id),
            Some(tool),
            r,
            GameMode::Survival,
            0.05,
        ) {
            w.set_block(pos, AIR);
            return;
        }
    }
    panic!("ferramenta deveria minerar {id:?}");
}

#[test]
fn agua_laje_folha_vidro_pe_e_face_sem_intersecao_nao_sufocam() {
    let (mut w, mut p, _) = shaft();
    let mut s = SurvivalState::new();
    for id in [WATER, STONE_SLAB_BOTTOM, LEAVES, GLASS] {
        // Olhos dentro da célula; para a laje, dentro da própria metade sólida.
        p.pos = Vec3::new(8.5, 80.63, 8.5);
        w.set_block_quiet(p.eye().block_pos(), id);
        assert_eq!(s.tick_suffocation(&w, &p, 0.05), 0., "{id:?}");
    }
    w.set_block_quiet(p.eye().block_pos(), AIR);
    p.pos = Vec3::new(8.5, 81., 8.5);
    w.set_block_quiet(p.pos.block_pos(), SAND);
    assert_eq!(s.tick_suffocation(&w, &p, 0.05), 0.);
    w.set_block_quiet(IVec3::new(9, 82, 8), STONE);
    p.pos.x = 8.76;
    assert_eq!(s.tick_suffocation(&w, &p, 0.05), 0.);
    p.pos.x = 8.80;
    assert_eq!(s.tick_suffocation(&w, &p, 0.05), 1.);
    assert_eq!(s.air_timer, 15.);
}

#[test]
fn armadura_base_nao_bloqueia_mas_protecao_resistencia_e_criativo_sim() {
    use jogo_voxel::{alchemy::EffectKind, enchant::Enchantment};
    let (mut w, p, _) = shaft();
    w.set_block_quiet(p.eye().block_pos(), STONE);
    let r = ItemRegistry::new();
    let armor = ItemStack::new(&r, ITEM_IRON_HELMET, 1);
    for (protection, resistance, mode, expected) in [
        (0, false, GameMode::Survival, 1.),
        (4, false, GameMode::Survival, 0.84),
        (0, true, GameMode::Survival, 0.80),
        (4, true, GameMode::Survival, 0.672),
        (0, false, GameMode::Creative, 0.),
    ] {
        let mut s = SurvivalState::new();
        s.mode = mode;
        let mut piece = armor;
        piece.enchants.set(Enchantment::Protection, protection);
        s.armor[0] = Some(piece);
        if resistance {
            s.effects.apply(EffectKind::Resistance, 0, 30.);
        }
        let mut hits = Vec::new();
        for frame in 1..=31 {
            let applied = s.tick_suffocation(&w, &p, 0.05);
            if applied > 0. {
                assert!((applied - expected).abs() < 1e-6);
                hits.push(frame);
            }
        }
        assert_eq!(
            hits,
            if expected > 0. {
                vec![1, 11, 21, 31]
            } else {
                vec![]
            }
        );
        assert_eq!(s.armor[0], Some(piece));
    }
}
