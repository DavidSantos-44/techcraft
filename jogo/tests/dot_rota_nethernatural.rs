use jogo_voxel::{
    block::{AIR, SPRUCE_LOG},
    chunk::ChunkPos,
    crafting::{recipes, CraftingGrid, Recipe},
    drops::{update_drops, DroppedItem},
    generation::{find_spawn, generate_chunk},
    hud::{inventory_hit_test, inventory_layout, UiHit},
    item::{
        click_stack_slot, ItemId, ItemRegistry, ItemStack, ITEM_CRAFTING_TABLE, ITEM_OAK_BOAT,
        ITEM_PLANKS, ITEM_SPRUCE_LOG, ITEM_SPRUCE_PLANKS, ITEM_STICK, ITEM_WOODEN_PICKAXE,
    },
    math::{IVec3, Vec3},
    raycast::raycast_selection,
    survival::{block_drops_with, Breaking, GameMode, SurvivalState},
    vanilla_data::load_from_path,
    world::World,
};

fn center((x0, y0, x1, y1): (f32, f32, f32, f32)) -> (f32, f32) {
    ((x0 + x1) / 2., (y0 + y1) / 2.)
}
fn grid_shape(
    r: &ItemRegistry,
    width: usize,
    height: usize,
    cells: &[(usize, ItemId)],
) -> CraftingGrid {
    let ui = inventory_layout(16. / 9., width, height);
    let mut grid = CraftingGrid::new(width, height);
    for &(index, id) in cells {
        assert_eq!(
            inventory_hit_test(&ui, center(ui.craft[index])),
            Some(UiHit::Craft(index))
        );
        assert_eq!(
            click_stack_slot(
                &mut grid.cells[index],
                Some(ItemStack::new(r, id, 1)),
                true,
                r
            ),
            None
        );
    }
    assert_eq!(
        inventory_hit_test(&ui, center(ui.output)),
        Some(UiHit::Output)
    );
    grid
}

fn pinheiro_natural() -> (World, Vec3, IVec3) {
    let seed = 0;
    let log = IVec3::new(-90, 139, -2301);
    let mut w = World::new(seed);
    let cp = ChunkPos::from_world(log.x, log.z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            w.insert_chunk(generate_chunk(seed, cp.offset(dx, dz)));
        }
    }
    assert_eq!(w.get_block(log), SPRUCE_LOG);
    for layer in 0..=2 {
        for (dx, dz) in [
            (1, 0),
            (0, 1),
            (-1, 0),
            (0, -1),
            (2, 0),
            (0, 2),
            (-2, 0),
            (0, -2),
        ] {
            let p = log + IVec3::new(dx, layer, dz);
            if w.is_solid(p + IVec3::new(0, -1, 0))
                && !w.is_solid(p)
                && !w.is_solid(p + IVec3::new(0, 1, 0))
            {
                let feet = Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5);
                let eye = feet + Vec3::new(0., 1.62, 0.);
                let dir =
                    Vec3::new(log.x as f32 + 0.5, log.y as f32 + 0.5, log.z as f32 + 0.5) - eye;
                if raycast_selection(&w, eye, dir, 4.).is_some_and(|hit| hit.block == log) {
                    return (w, feet, log);
                }
            }
        }
    }
    panic!("sem posição jogável de mineração");
}

fn obtain_planks(
    w: &mut World,
    feet: Vec3,
    log: IVec3,
    r: &ItemRegistry,
) -> (SurvivalState, ItemStack) {
    let eye = feet + Vec3::new(0., 1.62, 0.);
    let aim = Vec3::new(log.x as f32 + 0.5, log.y as f32 + 0.5, log.z as f32 + 0.5) - eye;
    let hit = raycast_selection(w, eye, aim, 4.).unwrap();
    assert_eq!((hit.block, hit.id), (log, SPRUCE_LOG));
    let mut s = SurvivalState::new();
    assert!(s.inventory.slots.iter().all(|slot| slot.is_none()));
    let mut breaking = Breaking::default();
    assert!((0..500).any(|_| breaking.advance(
        hit.block,
        hit.id,
        w.registry.get(hit.id),
        None,
        r,
        GameMode::Survival,
        0.05
    )));
    let drops = block_drops_with(
        None,
        hit.id,
        w.registry.get(hit.id),
        hit.block,
        None,
        r,
        None,
        true,
    );
    assert_eq!(
        drops.iter().map(|s| s.item).collect::<Vec<_>>(),
        [ITEM_SPRUCE_LOG]
    );
    w.set_block(hit.block, AIR);
    let mut drops = drops
        .into_iter()
        .map(|stack| DroppedItem::from_block(stack, hit.block))
        .collect::<Vec<_>>();
    for _ in 0..60 {
        update_drops(&mut drops, w, feet, &mut s.inventory, r, 0.05);
    }
    if let Some(drop) = drops.first() {
        assert_eq!(drop.vel, Vec3::ZERO, "drop precisa estar pousado");
        let at = drop.pos - Vec3::new(0., 0.15, 0.);
        eprintln!(
            "No pinheiro real, desce até o chão a {:.2}m: {at:?}",
            (at - feet).length()
        );
        assert!((at - feet).length() < 4.0);
        let actor = jogo_voxel::physics::Player::new(at + Vec3::new(0., 0.0001, 0.)).aabb();
        let cell = (at + Vec3::new(0., 0.2, 0.)).block_pos();
        assert!(
            !w.collision_boxes(cell)
                .iter()
                .any(|bb| actor.intersects(*bb)),
            "a coleta é a partir do piso parcial real"
        );

        assert_eq!(
            update_drops(&mut drops, w, at, &mut s.inventory, r, 0.05),
            1
        );
    }
    assert_eq!(s.inventory.count_item(ITEM_SPRUCE_LOG), 1);
    let index = s.inventory.slots.iter().position(Option::is_some).unwrap();
    let mut grid = CraftingGrid::new(2, 2);
    let cursor = click_stack_slot(&mut s.inventory.slots[index], None, false, r);
    assert_eq!(click_stack_slot(&mut grid.cells[0], cursor, false, r), None);
    let plank = grid
        .craft_once_with_remainders(&recipes(), r)
        .unwrap()
        .output;
    assert_eq!(plank, ItemStack::new(r, ITEM_SPRUCE_PLANKS, 4));
    (s, plank)
}

fn first_wood_set(
    r: &ItemRegistry,
    table: &[Recipe],
    plank: ItemId,
    other: ItemId,
) -> [Option<ItemId>; 3] {
    let mut bench = grid_shape(r, 2, 2, &[(0, plank), (1, plank), (2, plank), (3, other)]);
    let mut stick = grid_shape(r, 2, 2, &[(0, plank), (2, other)]);
    let mut pick = grid_shape(
        r,
        3,
        3,
        &[
            (0, plank),
            (1, other),
            (2, plank),
            (4, ITEM_STICK),
            (7, ITEM_STICK),
        ],
    );
    [&mut bench, &mut stick, &mut pick].map(|g| {
        g.craft_once_with_remainders(table, r)
            .map(|made| made.output.item)
    })
}

#[test]
fn tronco_natural_e_cadeia_de_arranque_sem_arquivo_local() {
    let r = ItemRegistry::new();
    let (mut w, feet, log) = pinheiro_natural();
    let (s, planks) = obtain_planks(&mut w, feet, log, &r);
    assert!(s.inventory.slots.iter().all(|slot| slot.is_none()));
    let own = recipes();
    let plain = first_wood_set(&r, &own, ITEM_PLANKS, ITEM_PLANKS);
    let pine = first_wood_set(&r, &own, planks.item, planks.item);
    let mixed = first_wood_set(&r, &own, planks.item, ITEM_PLANKS);
    let (sx, sz) = find_spawn(0);
    eprintln!("Seed 0: spawn ({sx},{sz}), coleta pinheiro naturalmente gerado em {log:?}, aproximação {feet:?}, fallback carvalho={plain:?}, pinheiro={pine:?}, misto={mixed:?}");
    assert_eq!(
        plain,
        [
            Some(ITEM_CRAFTING_TABLE),
            Some(ITEM_STICK),
            Some(ITEM_WOODEN_PICKAXE)
        ]
    );
    assert_eq!(pine, plain);
    assert_eq!(mixed, plain);
    let boat = grid_shape(
        &r,
        3,
        3,
        &[
            (0, ITEM_SPRUCE_PLANKS),
            (2, ITEM_SPRUCE_PLANKS),
            (3, ITEM_SPRUCE_PLANKS),
            (4, ITEM_SPRUCE_PLANKS),
            (5, ITEM_SPRUCE_PLANKS),
        ],
    );
    assert_ne!(boat.preview(&own, &r).map(|s| s.item), Some(ITEM_OAK_BOAT));
}

fn fixture_planks(label: &str, values: &str) -> jogo_voxel::vanilla_data::VanillaData {
    // Metadados sintéticos criados para o teste, não arquivos do jogo.
    let root = std::env::temp_dir().join(format!(
        "dot-nether-wood-fixture-{label}-{}",
        std::process::id()
    ));
    let recipes_dir = root.join("data/minecraft/recipe");
    let tags = root.join("data/minecraft/tags/item");
    std::fs::create_dir_all(&recipes_dir).unwrap();
    std::fs::create_dir_all(&tags).unwrap();
    std::fs::write(tags.join("planks.json"), values).unwrap();
    for (name, pattern, count, stick) in [
        ("crafting_table", r#"["pp","pp"]"#, 1, false),
        ("stick", r#"["p","p"]"#, 4, false),
        ("wooden_pickaxe", r#"["ppp"," s "," s "]"#, 1, true),
    ] {
        let optional = if stick {
            r#","s":{"item":"minecraft:stick"}"#
        } else {
            ""
        };
        let json = format!(
            r#"{{"type":"minecraft:crafting_shaped","pattern":{pattern},"key":{{"p":{{"tag":"minecraft:planks"}}{optional}}},"result":{{"id":"minecraft:{name}","count":{count}}}}}"#
        );
        std::fs::write(recipes_dir.join(format!("{name}.json")), json).unwrap();
    }
    let data = load_from_path(&root).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    data
}

#[test]
fn controle_com_tag_local_sintetica_valida_a_lista_e_nao_duplica_catalogo() {
    let r = ItemRegistry::new();
    let want = [
        Some(ITEM_CRAFTING_TABLE),
        Some(ITEM_STICK),
        Some(ITEM_WOODEN_PICKAXE),
    ];
    for (label, values, common, spruce) in [
        (
            "ambas",
            r#"{"values":["minecraft:oak_planks","minecraft:spruce_planks"]}"#,
            true,
            true,
        ),
        (
            "comum",
            r#"{"values":["minecraft:oak_planks"]}"#,
            true,
            false,
        ),
        (
            "pinheiro",
            r#"{"values":["minecraft:spruce_planks"]}"#,
            false,
            true,
        ),
    ] {
        let data = fixture_planks(label, values);
        assert_eq!(data.tag_contains_item("planks", ITEM_PLANKS), common);
        assert_eq!(data.tag_contains_item("planks", ITEM_SPRUCE_PLANKS), spruce);
        assert_eq!(data.recipes.len(), 3);
        let merged = data.merged_recipes();
        let oak = first_wood_set(&r, &merged, ITEM_PLANKS, ITEM_PLANKS);
        let pine = first_wood_set(&r, &merged, ITEM_SPRUCE_PLANKS, ITEM_SPRUCE_PLANKS);
        let mixed = first_wood_set(&r, &merged, ITEM_SPRUCE_PLANKS, ITEM_PLANKS);
        eprintln!("tag {label}: receitas {}, carvalho={oak:?}, pinheiro={pine:?}, mista={mixed:?}, catálogo {} vs {} próprio",data.recipes.len(),merged.len(),recipes().len());
        assert_eq!(oak, if common { want } else { [None; 3] });
        assert_eq!(pine, if spruce { want } else { [None; 3] });
        assert_eq!(mixed, if common && spruce { want } else { [None; 3] });
        assert_eq!(merged.len(), recipes().len());
        for id in [ITEM_CRAFTING_TABLE,ITEM_WOODEN_PICKAXE] {
            assert_eq!(merged.iter().filter(|r|r.output==id).count(),1);
        }
        let sticks=merged.iter().filter(|r|r.output==ITEM_STICK).collect::<Vec<_>>();
        assert_eq!(sticks.len(),2,"plank and distinct bamboo recipes, no duplicate");
        assert_eq!(sticks.iter().filter(|r|r.output_count==4).count(),1);
        assert_eq!(sticks.iter().filter(|r|r.output_count==1&&r.pattern.iter().flatten().all(|i|*i==jogo_voxel::panda::ITEM_BAMBU)).count(),1);
        // A tag geral não muda uma receita por espécie.
        let spruce_boat = grid_shape(
            &r,
            3,
            3,
            &[
                (0, ITEM_SPRUCE_PLANKS),
                (2, ITEM_SPRUCE_PLANKS),
                (3, ITEM_SPRUCE_PLANKS),
                (4, ITEM_SPRUCE_PLANKS),
                (5, ITEM_SPRUCE_PLANKS),
            ],
        );
        assert_ne!(
            spruce_boat.preview(&merged, &r).map(|s| s.item),
            Some(ITEM_OAK_BOAT)
        );
    }
}
#[test]
fn tres_troncos_da_mesma_arvore_virao_bancada_gravetos_e_picareta() {
    let r = ItemRegistry::new();
    let own = recipes();
    let (mut w, feet, base) = pinheiro_natural();
    let mut state = SurvivalState::new();
    for dy in 0..3 {
        let (_, planks) = obtain_planks(&mut w, feet, base + IVec3::new(0, dy, 0), &r);
        assert!(state.inventory.add(planks, &r).is_none());
    }
    assert_eq!(state.inventory.count_item(ITEM_SPRUCE_PLANKS), 12);
    for (n, cells, expected) in [
        (
            2,
            vec![
                (0, ITEM_SPRUCE_PLANKS),
                (1, ITEM_SPRUCE_PLANKS),
                (2, ITEM_SPRUCE_PLANKS),
                (3, ITEM_SPRUCE_PLANKS),
            ],
            ITEM_CRAFTING_TABLE,
        ),
        (
            2,
            vec![(0, ITEM_SPRUCE_PLANKS), (2, ITEM_SPRUCE_PLANKS)],
            ITEM_STICK,
        ),
        (
            3,
            vec![
                (0, ITEM_SPRUCE_PLANKS),
                (1, ITEM_SPRUCE_PLANKS),
                (2, ITEM_SPRUCE_PLANKS),
                (4, ITEM_STICK),
                (7, ITEM_STICK),
            ],
            ITEM_WOODEN_PICKAXE,
        ),
    ] {
        let mut grid = CraftingGrid::new(n, n);
        for (i, id) in cells {
            let index = state
                .inventory
                .slots
                .iter()
                .position(|s| s.is_some_and(|s| s.item == id))
                .unwrap();
            let held = click_stack_slot(&mut state.inventory.slots[index], None, false, &r);
            state.inventory.slots[index] = click_stack_slot(&mut grid.cells[i], held, true, &r);
        }
        let crafted = grid.craft_once_with_remainders(&own, &r).unwrap();
        assert_eq!(crafted.output.item, expected);
        assert!(crafted.overflow.is_empty() && grid.cells.iter().all(Option::is_none));
        assert!(state.inventory.add(crafted.output, &r).is_none());
    }
    assert_eq!(state.inventory.count_item(ITEM_SPRUCE_PLANKS), 3);
    assert_eq!(state.inventory.count_item(ITEM_STICK), 2);
    assert_eq!(state.inventory.count_item(ITEM_CRAFTING_TABLE), 1);
    assert_eq!(state.inventory.count_item(ITEM_WOODEN_PICKAXE), 1);
}
