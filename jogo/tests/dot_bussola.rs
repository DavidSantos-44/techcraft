use jogo_voxel::{
    compass::{frame, tile, FRAMES},
    crafting::{recipes, CraftingGrid},
    dimension::Dimension,
    item::{ItemRegistry, ItemStack, ITEM_COMPASS, ITEM_IRON_INGOT, ITEM_REDSTONE},
    math::Vec3,
    texture::{generate_atlas, ATLAS_LAYERS, TILE_SIZE},
};

#[test]
fn norte_leste_sul_oeste_alvos_negativos_e_sem_altura_ou_cama() {
    let player = Vec3::new(-140.5, 190.0, -200.5);
    let north = Vec3::new(0.0, 0.4, -1.0);
    let compass = |dx, dz, facing| {
        frame(
            Dimension::Overworld,
            player,
            facing,
            Vec3::new(player.x + dx, -99.0, player.z + dz),
            23,
            456,
        )
    };
    assert_eq!(compass(0.0, -100.0, north), 0);
    assert_eq!(compass(10.0, 0.0, north), 8);
    assert_eq!(compass(0.0, 110.0, north), 16);
    assert_eq!(compass(-23.0, 0.0, north), 24);
    assert_eq!(compass(10.0, -10.0, north), 4);
    assert_eq!(compass(0.0, 0.0, north), 0);
    assert_eq!(compass(10.0, 0.0, Vec3::new(1.0, -0.8, 0.0)), 0);
    assert_eq!(compass(0.0, -10.0, Vec3::new(1.0, 0.0, 0.0)), 24);
}
#[test]
fn todas_as_32_direcoes_alinhadas_mais_continuidade_do_circulo() {
    let pos = Vec3::new(-40.0, 7.0, 12.0);
    for i in 0..FRAMES {
        let a = f32::from(i) * std::f32::consts::TAU / f32::from(FRAMES);
        let spawn = Vec3::new(pos.x + 20.0 * a.sin(), -49.0, pos.z - 20.0 * a.cos());
        assert_eq!(
            frame(
                Dimension::Overworld,
                pos,
                Vec3::new(0., 0., -1.),
                spawn,
                1,
                u64::MAX
            ),
            i
        );
    }
}
#[test]
fn outras_dimensoes_giram_sem_depender_da_posicao_do_spawn() {
    let p = Vec3::new(0., 8., 6.);
    let fwd = Vec3::new(1., 0., 0.);
    let run = |d, t, spawn| frame(d, p, fwd, spawn, 999, t);
    for d in [Dimension::Infernal, Dimension::Final] {
        let ticks: Vec<_> = (0..64).map(|t| run(d, t, p)).collect();
        assert!(ticks.windows(2).any(|w| w[0] != w[1]));
        assert!(ticks.iter().all(|&i| i < FRAMES));
        for (t, &index) in ticks.iter().enumerate() {
            assert_eq!(run(d, t as u64, Vec3::new(-6., -4., 0.)), index);
        }
        assert!(run(d, u64::MAX, p) < FRAMES);
    }
}
#[test]
fn ferro_em_cruz_e_redstone_produzem_uma_unica_bussola() {
    let reg = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    let recipes = recipes();
    for slot in [1, 3, 5, 7] {
        grid.cells[slot] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 1));
    }
    assert_eq!(grid.preview(&recipes, &reg), None);
    grid.cells[4] = Some(ItemStack::new(&reg, ITEM_REDSTONE, 1));
    let one = ItemStack::new(&reg, ITEM_COMPASS, 1);
    assert_eq!(ITEM_COMPASS.0, 626);
    assert_eq!(reg.get(ITEM_COMPASS).unwrap().tile, tile(0));
    assert_eq!(grid.craft_once(&recipes, &reg), Some(one));
    assert!(grid.cells.iter().all(Option::is_none));
    assert!(grid.craft_once(&recipes, &reg).is_none());
}
#[test]
fn fallback_tem_32_camadas_panorama_e_cor_certa_na_ponta() {
    let atlas = generate_atlas();
    let stride = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(atlas.len(), jogo_voxel::texture::atlas_layers() as usize * stride);
    let mut distinct = std::collections::HashSet::new();
    for frame in 0..FRAMES {
        let t = usize::from(tile(frame)) * stride;
        assert!(distinct.insert(&atlas[t..t + stride]));
    }
    for (f, x, y) in [(0, 7, 4), (8, 11, 7), (16, 7, 11), (24, 4, 7)] {
        let offset = usize::from(tile(f)) * stride + ((y * 4 * TILE_SIZE + x * 4) * 4) as usize;
        assert_eq!(&atlas[offset..offset + 4], &[221, 60, 45, 255]);
    }
}

#[test]
fn pilha_persiste_e_spawn_pessoal_do_save_nao_e_o_alvo() {
    use jogo_voxel::{
        save::{game_from_bytes, game_to_bytes, PlayerSave},
        survival::SurvivalState,
        world::World,
    };
    let reg = ItemRegistry::new();
    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_COMPASS, 2));
    let pos = Vec3::new(-301.5, 80., -201.5);
    let personal_bed = Vec3::new(-289.5, 80., -201.5);
    let world_spawn = Vec3::new(-301.5, 80., -333.5);
    let player = PlayerSave::new(pos, 0., 0., personal_bed, survival);
    let world = World::new(21);
    let bytes = game_to_bytes(&world, Some(&player), &Default::default());
    let round_trip = game_from_bytes(&bytes).unwrap().player.unwrap();
    assert_eq!(round_trip.spawn, personal_bed);
    assert_eq!(
        round_trip.survival.inventory.slots[0].unwrap().item,
        ITEM_COMPASS
    );
    assert_eq!(round_trip.survival.inventory.slots[0].unwrap().count, 2);
    let north = Vec3::new(0., 0., -1.);
    assert_eq!(
        frame(
            Dimension::Overworld,
            round_trip.pos,
            north,
            world_spawn,
            21,
            0
        ),
        0
    );
    assert_eq!(
        frame(
            Dimension::Overworld,
            round_trip.pos,
            north,
            personal_bed,
            21,
            0
        ),
        8
    );
}
