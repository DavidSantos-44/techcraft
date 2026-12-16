use jogo_voxel::{
    block::{
        BlockId, AIR, COAL_ORE, DIAMOND_ORE, GRAVEL, IRON_ORE, LAVA, LOG, OBSIDIAN, STONE, WATER,
    },
    bucket::{source_in_sight, use_selected, BucketAction},
    chunk::{Chunk, ChunkPos},
    crafting::{recipes, CraftingGrid},
    dimension::{ignite_portal, PortalTravel},
    drops::{update_drops, DroppedItem},
    fluid::FluidSystem,
    furnace::FurnaceState,
    hud::{furnace_hit_test, furnace_layout, FurnaceHit},
    item::{
        click_stack_slot, take_result_slot, ItemId, ItemRegistry, ItemStack, ITEM_BUCKET,
        ITEM_COAL, ITEM_COBBLESTONE, ITEM_CRAFTING_TABLE, ITEM_DIAMOND, ITEM_DIAMOND_PICKAXE,
        ITEM_FLINT, ITEM_FLINT_AND_STEEL, ITEM_FURNACE, ITEM_IRON_INGOT, ITEM_IRON_PICKAXE,
        ITEM_LOG, ITEM_OBSIDIAN, ITEM_PLANKS, ITEM_RAW_IRON, ITEM_STICK, ITEM_STONE_PICKAXE,
        ITEM_WATER_BUCKET, ITEM_WOODEN_PICKAXE,
    },
    math::{IVec3, Vec3},
    raycast::raycast_selection,
    survival::{block_drops_with, damage_held_tool, Breaking, GameMode, SurvivalState},
    world::World,
};

fn pos(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}
fn middle(p: IVec3) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
}
fn center((x0, y0, x1, y1): (f32, f32, f32, f32)) -> (f32, f32) {
    ((x0 + x1) / 2., (y0 + y1) / 2.)
}
fn select(state: &mut SurvivalState, id: ItemId) -> Option<ItemStack> {
    let i = state
        .inventory
        .slots
        .iter()
        .position(|s| s.is_some_and(|s| s.item == id));
    i.map(|i| {
        state.inventory.selected = i;
        state.inventory.held().unwrap()
    })
}
fn mine(
    w: &mut World,
    state: &mut SurvivalState,
    r: &ItemRegistry,
    p: IVec3,
    tool: Option<ItemId>,
) -> u32 {
    mine_from(w, state, r, p, tool, middle(p) + Vec3::new(0., 1.12, 2.))
}

fn mine_from(
    w: &mut World,
    state: &mut SurvivalState,
    r: &ItemRegistry,
    p: IVec3,
    tool: Option<ItemId>,
    eye: Vec3,
) -> u32 {
    let held = tool.map(|tool| select(state, tool).unwrap());
    let hit = raycast_selection(w, eye, middle(p) - eye, 4.).unwrap();
    assert_eq!(hit.block, p);
    let mut cutting = Breaking::default();
    assert!((0..2000).any(|_| cutting.advance(
        hit.block,
        hit.id,
        w.registry.get(hit.id),
        held,
        r,
        GameMode::Survival,
        0.05
    )));
    let mut drops = block_drops_with(None, hit.id, w.registry.get(hit.id), p, held, r, None, true)
        .into_iter()
        .map(|s| DroppedItem::from_block(s, p))
        .collect::<Vec<_>>();
    w.set_block(p, AIR);
    if held.is_some() {
        damage_held_tool(state, r);
    }
    let feet = middle(p) - Vec3::new(0., 0.5, 0.);
    let mut n = 0;
    for _ in 0..90 {
        n += update_drops(&mut drops, w, feet, &mut state.inventory, r, 0.05);
    }
    assert!(drops.is_empty(), "não coletado {p:?}");
    n
}
fn craft(
    state: &mut SurvivalState,
    r: &ItemRegistry,
    n: usize,
    items: &[(usize, ItemId)],
    result: ItemId,
) {
    let mut grid = CraftingGrid::new(n, n);
    for &(i, id) in items {
        let index = state
            .inventory
            .slots
            .iter()
            .position(|s| s.is_some_and(|s| s.item == id))
            .unwrap();
        let hand = click_stack_slot(&mut state.inventory.slots[index], None, false, r);
        let rest = click_stack_slot(&mut grid.cells[i], hand, true, r);
        assert!(state.inventory.slots[index].is_none());
        state.inventory.slots[index] = rest;
    }
    let result_stack = grid
        .craft_once_with_remainders(&recipes(), r)
        .expect("receita da jornada");
    assert!(grid.cells.iter().all(Option::is_none) && result_stack.overflow.is_empty());
    assert_eq!(result_stack.output.item, result);
    assert!(state.inventory.add(result_stack.output, r).is_none());
}
fn place(
    w: &mut World,
    s: &mut SurvivalState,
    r: &ItemRegistry,
    id: ItemId,
    block: BlockId,
    p: IVec3,
    support: IVec3,
    eye: Vec3,
) {
    let held = select(s, id).unwrap();
    assert_eq!(r.get(held.item).unwrap().places, Some(block));
    let ray = raycast_selection(w, eye, middle(support) - eye, 4.).expect("apoio visível");
    assert_eq!((ray.block, ray.place_pos()), (support, p));
    assert_eq!(w.get_block(p), AIR);
    w.set_block(p, block);
    assert!(s.inventory.consume_from(s.inventory.selected, 1));
}

#[test]
fn rota_de_sobrevivencia_apoios_expostos_sem_dar_itens_e_ativa_portal() {
    let mut w = World::new(17);
    for x in 0..=4 {
        w.insert_chunk(Chunk::new(ChunkPos::new(x, 0)));
    }
    for x in 2..70 {
        for z in 3..14 {
            w.set_block_quiet(pos(x, 80, z), STONE);
        }
    }
    // Veios/exposições estáticos sintéticos para baratear a prova.
    // Nenhum item/obsidiana pronta vem do save/fixture.
    for x in 5..8 {
        w.set_block_quiet(pos(x, 81, 6), LOG);
    }
    for x in 8..19 {
        w.set_block_quiet(pos(x, 81, 6), STONE);
    }
    for x in 19..26 {
        w.set_block_quiet(pos(x, 81, 6), IRON_ORE);
    }
    for x in 26..29 {
        w.set_block_quiet(pos(x, 81, 6), DIAMOND_ORE);
    }
    w.set_block_quiet(pos(29, 81, 6), COAL_ORE);
    for x in 31..60 {
        w.set_block_quiet(pos(x, 81, 6), GRAVEL);
    }
    w.set_block_quiet(pos(16, 81, 10), WATER);
    // Lá embaixo, a vala retém lava de fonte; em cima, a parede
    // lateral fornece a face clicável para despejar e recolher água.
    for x in 24..=39 {
        for y in 81..=82 {
            for z in [9, 11] {
                w.set_block_quiet(pos(x, y, z), STONE);
            }
        }
    }
    for x in [24, 39] {
        for y in 81..=82 {
            w.set_block_quiet(pos(x, y, 10), STONE);
        }
    }
    for x in 25..39 {
        w.set_block_quiet(pos(x, 81, 10), LAVA);
    }
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    assert_eq!(s.mode, GameMode::Survival);
    assert!(s.inventory.slots.iter().all(Option::is_none));
    for x in 5..8 {
        assert_eq!(mine(&mut w, &mut s, &r, pos(x, 81, 6), None), 1);
        craft(&mut s, &r, 2, &[(0, ITEM_LOG)], ITEM_PLANKS);
    }
    craft(
        &mut s,
        &r,
        2,
        &[
            (0, ITEM_PLANKS),
            (1, ITEM_PLANKS),
            (2, ITEM_PLANKS),
            (3, ITEM_PLANKS),
        ],
        ITEM_CRAFTING_TABLE,
    );
    for _ in 0..2 {
        craft(
            &mut s,
            &r,
            2,
            &[(0, ITEM_PLANKS), (2, ITEM_PLANKS)],
            ITEM_STICK,
        );
    }
    place(
        &mut w,
        &mut s,
        &r,
        ITEM_CRAFTING_TABLE,
        jogo_voxel::block::CRAFTING_TABLE,
        pos(9, 81, 4),
        pos(9, 80, 4),
        Vec3::new(9.5, 82.62, 3.55),
    );
    craft(
        &mut s,
        &r,
        3,
        &[
            (0, ITEM_PLANKS),
            (1, ITEM_PLANKS),
            (2, ITEM_PLANKS),
            (4, ITEM_STICK),
            (7, ITEM_STICK),
        ],
        ITEM_WOODEN_PICKAXE,
    );
    for x in 8..19 {
        assert_eq!(
            mine(&mut w, &mut s, &r, pos(x, 81, 6), Some(ITEM_WOODEN_PICKAXE)),
            1
        );
    }
    craft(
        &mut s,
        &r,
        3,
        &[0, 1, 2, 3, 5, 6, 7, 8].map(|cell| (cell, ITEM_COBBLESTONE)),
        ITEM_FURNACE,
    );
    craft(
        &mut s,
        &r,
        3,
        &[
            (0, ITEM_COBBLESTONE),
            (1, ITEM_COBBLESTONE),
            (2, ITEM_COBBLESTONE),
            (4, ITEM_STICK),
            (7, ITEM_STICK),
        ],
        ITEM_STONE_PICKAXE,
    );
    place(
        &mut w,
        &mut s,
        &r,
        ITEM_FURNACE,
        jogo_voxel::block::FURNACE,
        pos(18, 81, 4),
        pos(18, 80, 4),
        Vec3::new(18.5, 82.62, 3.55),
    );
    for x in 19..26 {
        assert_eq!(
            mine(&mut w, &mut s, &r, pos(x, 81, 6), Some(ITEM_STONE_PICKAXE)),
            1
        );
    }
    assert_eq!(s.inventory.count_item(ITEM_RAW_IRON), 7);
    assert_eq!(
        mine(&mut w, &mut s, &r, pos(29, 81, 6), Some(ITEM_STONE_PICKAXE)),
        1
    );
    let mut furnace = FurnaceState::new();
    let ui = furnace_layout(16. / 9.);
    for (slot, rect, hit, id) in [
        (
            &mut furnace.input,
            ui.input,
            FurnaceHit::Input,
            ITEM_RAW_IRON,
        ),
        (&mut furnace.fuel, ui.fuel, FurnaceHit::Fuel, ITEM_COAL),
    ] {
        assert_eq!(furnace_hit_test(&ui, center(rect)), Some(hit));
        select(&mut s, id).unwrap();
        let hand = click_stack_slot(
            &mut s.inventory.slots[s.inventory.selected],
            None,
            false,
            &r,
        );
        assert!(click_stack_slot(slot, hand, false, &r).is_none());
    }
    let mut cooked = 0;
    for _ in 0..1401 {
        cooked += furnace.tick(0.05, &r);
    }
    assert_eq!(cooked, 7);
    assert_eq!(
        furnace_hit_test(&ui, center(ui.output)),
        Some(FurnaceHit::Output)
    );
    assert!(s
        .inventory
        .add(
            take_result_slot(&mut furnace.output, None, false, &r).unwrap(),
            &r
        )
        .is_none());
    assert_eq!(s.inventory.count_item(ITEM_IRON_INGOT), 7);
    craft(
        &mut s,
        &r,
        3,
        &[
            (0, ITEM_IRON_INGOT),
            (1, ITEM_IRON_INGOT),
            (2, ITEM_IRON_INGOT),
            (4, ITEM_STICK),
            (7, ITEM_STICK),
        ],
        ITEM_IRON_PICKAXE,
    );
    for x in 26..29 {
        assert_eq!(
            mine(&mut w, &mut s, &r, pos(x, 81, 6), Some(ITEM_IRON_PICKAXE)),
            1
        );
    }
    craft(
        &mut s,
        &r,
        3,
        &[
            (0, ITEM_DIAMOND),
            (1, ITEM_DIAMOND),
            (2, ITEM_DIAMOND),
            (4, ITEM_STICK),
            (7, ITEM_STICK),
        ],
        ITEM_DIAMOND_PICKAXE,
    );
    craft(
        &mut s,
        &r,
        3,
        &[
            (0, ITEM_IRON_INGOT),
            (2, ITEM_IRON_INGOT),
            (4, ITEM_IRON_INGOT),
        ],
        ITEM_BUCKET,
    );
    for x in 31..60 {
        mine(&mut w, &mut s, &r, pos(x, 81, 6), None);
        if s.inventory.count_item(ITEM_FLINT) > 0 {
            break;
        }
    }
    craft(
        &mut s,
        &r,
        2,
        &[(0, ITEM_IRON_INGOT), (1, ITEM_FLINT)],
        ITEM_FLINT_AND_STEEL,
    );
    let source = source_in_sight(&w, Vec3::new(16.5, 82.62, 10.5), Vec3::new(0., -1., 0.)).unwrap();
    assert_eq!(source.pos, pos(16, 81, 10));
    select(&mut s, ITEM_BUCKET).unwrap();
    use_selected(
        &mut w,
        &mut s.inventory,
        &r,
        GameMode::Survival,
        BucketAction::Collect(source.pos),
    )
    .unwrap();
    assert_eq!(s.inventory.held().unwrap().item, ITEM_WATER_BUCKET);
    let mut f = FluidSystem::new();
    // Um único balde na lateral não garante que a água toque as 14
    // fontes: entre dois fluidos a corrente de lava pode virar rocha
    // e bloquear a passagem. Use o mesmo balde por cima da parte
    // ainda líquida da vala; não exija inundar toda a fileira de uma vez.
    let mut pours = 0;
    for x in 25..39 {
        let lava = pos(x, 81, 10);
        if w.get_block(lava) == OBSIDIAN {
            continue; // a água do despejo anterior já alcançou esta fonte
        }
        assert_eq!(w.get_block(lava), LAVA, "veio perdeu uma fonte em {lava:?}");
        let poured = pos(x, 82, 10);
        let eye = Vec3::new(x as f32 + 0.5, 84.62, 9.5);
        let hit = raycast_selection(&w, eye, Vec3::new(0., -1.38, 1.), 4.)
            .expect("apoio acima da lava, na parede da vala");
        assert_eq!((hit.block, hit.place_pos()), (pos(x, 82, 11), poured));
        use_selected(
            &mut w,
            &mut s.inventory,
            &r,
            GameMode::Survival,
            BucketAction::Pour(hit.place_pos()),
        )
        .unwrap();
        f.notify(poured);
        for _ in 0..160 {
            let _ = f.tick(&mut w, 0.05);
        }
        assert_eq!(w.get_block(lava), OBSIDIAN, "água por cima não converteu a fonte {lava:?}");
        let source = source_in_sight(&w, eye, middle(poured) - eye)
            .expect("a água do balde ainda pode ser recolhida");
        assert_eq!(source.pos, poured);
        select(&mut s, ITEM_BUCKET).unwrap();
        use_selected(
            &mut w,
            &mut s.inventory,
            &r,
            GameMode::Survival,
            BucketAction::Collect(source.pos),
        )
        .unwrap();
        assert_eq!(s.inventory.held().unwrap().item, ITEM_WATER_BUCKET);
        f.notify(poured);
        for _ in 0..160 {
            let _ = f.tick(&mut w, 0.05);
        }
        pours += 1;
    }
    assert!((1..=14).contains(&pours));
    assert!((25..39).all(|x| w.get_block(pos(x, 81, 10)) == OBSIDIAN));
    println!("vala: 14 fontes convertidas com {pours} despejo(s) do mesmo balde");
    // Mineração das obsidianas a partir da margem seca próxima.
    for x in 25..39 {
        let p = pos(x, 81, 10);
        let eye = Vec3::new(x as f32 + 0.5, 84.62, 11.5);
        assert_eq!(mine_from(&mut w, &mut s, &r, p, Some(ITEM_DIAMOND_PICKAXE), eye), 1);
    }
    assert_eq!(s.inventory.count_item(ITEM_OBSIDIAN), 14);
    // Apoie laterais no chão e complete a travessa pelas faces laterais.
    let (x, z) = (60, 8);
    let top = 85;
    for j in 0..4 {
        let p = pos(x + j, 81, z);
        place(
            &mut w,
            &mut s,
            &r,
            ITEM_OBSIDIAN,
            OBSIDIAN,
            p,
            p + pos(0, -1, 0),
            middle(p) + Vec3::new(0., 2., 0.9),
        );
    }
    for (xx, yy) in [x, x + 3]
        .into_iter()
        .flat_map(|xx| (82..=top).map(move |yy| (xx, yy)))
    {
        let p = pos(xx, yy, z);
        place(
            &mut w,
            &mut s,
            &r,
            ITEM_OBSIDIAN,
            OBSIDIAN,
            p,
            p + pos(0, -1, 0),
            middle(p) + Vec3::new(0., 2., 0.9),
        );
    }
    place(
        &mut w,
        &mut s,
        &r,
        ITEM_OBSIDIAN,
        OBSIDIAN,
        pos(x + 1, top, z),
        pos(x, top, z),
        middle(pos(x + 1, top, z)) + Vec3::new(0., 0., 0.9),
    );
    place(
        &mut w,
        &mut s,
        &r,
        ITEM_OBSIDIAN,
        OBSIDIAN,
        pos(x + 2, top, z),
        pos(x + 3, top, z),
        middle(pos(x + 2, top, z)) + Vec3::new(0., 0., 0.9),
    );
    assert_eq!(s.inventory.count_item(ITEM_OBSIDIAN), 0);
    let lighter = select(&mut s, ITEM_FLINT_AND_STEEL).unwrap();
    let hit = raycast_selection(
        &w,
        Vec3::new(x as f32 + 1.5, 83.62, z as f32 + 0.5),
        Vec3::new(0., -1., 0.),
        4.,
    )
    .unwrap();
    assert_eq!(hit.id, OBSIDIAN);
    let portal = ignite_portal(&mut w, hit.place_pos()).expect("portal legítimo");
    assert_eq!(portal.interior_cells().len(), 6);
    assert!(
        !damage_held_tool(&mut s, &r),
        "o isqueiro novo não quebra no primeiro uso"
    );
    assert_eq!(
        s.inventory.held().unwrap().durability,
        lighter.durability.map(|d| d - 1)
    );
    let mut traveler = PortalTravel::default();
    assert!((0..81).any(|_| traveler.tick(true, false, 0.05)));
    eprintln!("zero itens -> carvalho -> pedra -> 7 ferros (30+40s), balde recolhe e despeja, 14 obsidianas, isqueiro e portal de 6 células; sem modo Criativo");
}
