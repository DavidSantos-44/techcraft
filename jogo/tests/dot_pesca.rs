use jogo_voxel::{
    block::{AIR, STONE, WATER},
    chunk::ChunkPos,
    fishing::{
        world_cell, Catch, Context, Fishing, Phase, Reel, Tick, BITE_TICKS, MAX_WAIT, MIN_WAIT,
    },
    math::{IVec3, Vec3},
    world::World,
};

const EYE: Vec3 = Vec3::new(3.5, 43.0, 8.5);
const CTX: Context = Context {
    epoch: 7,
    actor: Vec3::new(3.5, 41.5, 8.5),
    rod_held: true,
};

fn pool(deep: bool) -> World {
    let mut w = World::new(0);
    for z in 3..14 {
        for x in 6..15 {
            w.set_block_quiet(IVec3::new(x, 40, z), WATER);
            w.set_block_quiet(IVec3::new(x, 39, z), if deep { WATER } else { STONE });
        }
    }
    w
}
fn land(f: &mut Fishing, w: &World) {
    f.cast(CTX, EYE, Vec3::new(1.0, -0.36, 0.0)).unwrap();
    assert!((0..40).any(|_| f.tick(CTX, |p| world_cell(w, p)) == Tick::Landed));
    assert_eq!(f.phase(), Phase::Waiting);
}

fn wait_bite(f: &mut Fishing, w: &World) -> u16 {
    for tick in 1..=MAX_WAIT {
        if f.tick(CTX, |p| world_cell(w, p)) == Tick::Bite {
            return tick;
        }
    }
    panic!("sem mordida");
}
#[test]
fn mundo_real_mordida_recolhe_uma_vez_e_repete_seed() {
    let w = pool(true);
    let mut a = Fishing::new(123);
    let mut b = Fishing::new(123);
    land(&mut a, &w);
    land(&mut b, &w);
    let t = wait_bite(&mut a, &w);
    assert!((MIN_WAIT..=MAX_WAIT).contains(&t));
    assert_eq!(t, wait_bite(&mut b, &w));
    let r = a.reel(CTX, |p| world_cell(&w, p));
    assert!(matches!(r, Reel::Caught(_)));
    assert_eq!(r, b.reel(CTX, |p| world_cell(&w, p)));
    assert_eq!(a.reel(CTX, |p| world_cell(&w, p)), Reel::Idle);
}
#[test]
fn janela_expira_e_recolher_cedo_nao_premia() {
    let w = pool(true);
    let mut f = Fishing::new(55);
    land(&mut f, &w);
    assert_eq!(f.reel(CTX, |p| world_cell(&w, p)), Reel::Empty);
    land(&mut f, &w);
    wait_bite(&mut f, &w);
    for _ in 1..BITE_TICKS {
        assert_eq!(f.tick(CTX, |p| world_cell(&w, p)), Tick::None)
    }
    assert_eq!(f.tick(CTX, |p| world_cell(&w, p)), Tick::MissedBite);
    assert_eq!(f.reel(CTX, |p| world_cell(&w, p)), Reel::Empty);
}
#[test]
fn raso_pesca_mas_agua_aberta_pode_dar_tesouro() {
    let deep = pool(true);
    let shallow = pool(false);
    let mut treasure = 0;
    let mut junk = 0;
    for seed in 0..200 {
        let mut f = Fishing::new(seed);
        let mut s = Fishing::new(seed);
        land(&mut f, &deep);
        land(&mut s, &shallow);
        assert_eq!(wait_bite(&mut f, &deep), wait_bite(&mut s, &shallow));
        treasure +=
            usize::from(f.reel(CTX, |p| world_cell(&deep, p)) == Reel::Caught(Catch::Treasure));
        let r = s.reel(CTX, |p| world_cell(&shallow, p));
        assert!(matches!(r, Reel::Caught(Catch::Fish | Catch::Salmon | Catch::Junk)));
        junk += usize::from(r == Reel::Caught(Catch::Junk));
    }
    eprintln!("200 seeds: {treasure} tesouros em água aberta; {junk} lixos em água rasa");
    assert!(treasure > 0 && junk > 0);
}
#[test]
fn remove_agua_troca_vara_muda_mundo_e_distancia_cancelam() {
    let mut w = pool(true);
    let mut f = Fishing::new(5);
    for ctx in [
        Context { epoch: 8, ..CTX },
        Context {
            rod_held: false,
            ..CTX
        },
        Context {
            actor: Vec3::new(40., 80., 90.),
            ..CTX
        },
    ] {
        land(&mut f, &w);
        wait_bite(&mut f, &w);
        assert_eq!(f.reel(ctx, |p| world_cell(&w, p)), Reel::Cancelled);
        assert_eq!(f.phase(), Phase::Idle);
    }
    land(&mut f, &w);
    let p = f.bobber().unwrap().block_pos();
    w.set_block_quiet(p, AIR);
    assert_eq!(f.tick(CTX, |p| world_cell(&w, p)), Tick::Cancelled);
}
#[test]
fn tiro_em_parede_ou_fora_da_agua_nao_cria_boia() {
    let mut w = pool(true);
    let mut f = Fishing::new(9);
    for y in 39..45 {
        w.set_block_quiet(IVec3::new(5, y, 8), STONE);
    }
    for aim in [Vec3::new(1., -0.36, 0.), Vec3::new(-1., 0.2, 0.)] {
        f.cast(CTX, EYE, aim).unwrap();
        assert!((0..41).any(|_| f.tick(CTX, |p| world_cell(&w, p)) == Tick::Cancelled));
        assert_eq!(f.phase(), Phase::Idle);
    }
    land(&mut f, &pool(true));
    w.remove_chunk(ChunkPos::new(0, 0));
    assert_eq!(f.tick(CTX, |p| world_cell(&w, p)), Tick::Cancelled);
}

#[test]
fn arremesso_rejeita_entrada_invalida_sem_criar_sessao() {
    let mut f = Fishing::new(0);
    for aim in [
        Vec3::ZERO,
        Vec3::new(f32::INFINITY, 0., 0.),
        Vec3::new(f32::NAN, 0., 0.),
    ] {
        assert!(f.cast(CTX, EYE, aim).is_err());
    }
    let p = Vec3::new(i32::MAX as f32, 42., 8.);
    assert!(f
        .cast(Context { actor: p, ..CTX }, p, Vec3::new(1., 0., 0.))
        .is_err());
    assert!(!jogo_voxel::fishing::open_water(
        IVec3::new(0, i32::MAX, 0),
        &|_| panic!("amostra fora do domínio")
    ));
    assert_eq!(f.phase(), Phase::Idle);
    eprintln!(
        "estado de pesca: {} bytes, sem heap",
        std::mem::size_of::<Fishing>()
    );
}

#[test]
fn lance_visual_interpola_sem_mudar_o_tick_de_colisao_ou_recompensa() {
    let w=pool(true);
    let mut raw=Fishing::new(123);
    let mut drawn=Fishing::new(123);
    for f in [&mut raw,&mut drawn] {
        f.cast(CTX,EYE,Vec3::new(1.,-0.36,0.)).unwrap();
    }
    let mut airborne=0;
    for _ in 0..40 {
        let prev=drawn.bobber().unwrap();
        let tick=raw.tick(CTX,|p|world_cell(&w,p));
        assert_eq!(drawn.tick(CTX,|p|world_cell(&w,p)),tick);
        let next=drawn.bobber().unwrap();
        assert_eq!(raw.bobber(),Some(next));
        if tick==Tick::Landed {
            assert_eq!(drawn.visual_bobber(0.5),Some(next));
            break;
        }
        assert_eq!(drawn.visual_bobber(0.),Some(prev));
        assert!((drawn.visual_bobber(1.).unwrap()-next).length()<0.0001);
        assert_eq!(drawn.visual_bobber(f32::NAN),Some(next));
        let mid=drawn.visual_bobber(0.5).unwrap();
        assert!((mid-(prev+next)*0.5).length()<0.0001);
        airborne+=1;
    }
    assert!(airborne>2);
    assert_eq!(raw.phase(),Phase::Waiting);
    assert_eq!(wait_bite(&mut raw,&w),wait_bite(&mut drawn,&w));
    assert_eq!(raw.reel(CTX,|p|world_cell(&w,p)),drawn.reel(CTX,|p|world_cell(&w,p)));
    assert!(drawn.visual_bobber(0.5).is_none());
}

#[test]
fn salmao_pescado_cozinha_e_reabre_no_inventario() {
    use jogo_voxel::{
        fishing::award_catch,
        furnace::{FurnaceKind, FurnaceState},
        item::{ItemRegistry, ItemStack, ITEM_COAL, ITEM_COOKED_SALMON, ITEM_FISHING_ROD, ITEM_SALMON},
        save::{game_from_bytes, game_to_bytes, PlayerSave},
        survival::SurvivalState,
    };
    let w = pool(true);
    let count = (0..200).filter(|&seed| {
        let mut f = Fishing::new(seed);
        land(&mut f, &w);
        wait_bite(&mut f, &w);
        f.reel(CTX, |p| world_cell(&w, p)) == Reel::Caught(Catch::Salmon)
    }).count();
    assert!(count > 0 && count < 200);

    let items = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_FISHING_ROD, 1));
    assert!(award_catch(Catch::Salmon, &mut player, &items).is_none());
    assert_eq!(player.inventory.count_item(ITEM_SALMON), 1);
    assert_eq!(player.inventory.slots[0].unwrap().durability, Some(63));
    assert_eq!(player.experience.total, 1);

    let raw = player.inventory.slots[1].take().unwrap();
    assert_eq!(raw.item, ITEM_SALMON);
    let loaded = || FurnaceState {
        input: Some(raw),
        fuel: Some(ItemStack::new(&items, ITEM_COAL, 1)),
        ..FurnaceState::new()
    };
    for (kind, seconds) in [(FurnaceKind::Furnace, 10.), (FurnaceKind::Smoker, 5.)] {
        let mut furnace = loaded();
        assert_eq!(furnace.tick_for(kind, seconds - 0.125, &items), 0);
        assert_eq!(furnace.tick_for(kind, 0.125, &items), 1);
        assert_eq!(furnace.output, Some(ItemStack::new(&items, ITEM_COOKED_SALMON, 1)));
        assert!(furnace.input.is_none());
        assert_eq!(furnace.xp_pending, 0.35);
    }
    player.inventory.slots[1] = Some(ItemStack::new(&items, ITEM_COOKED_SALMON, 1));
    player.inventory.selected = 1;
    player.hunger = 8.0;
    player.saturation = 0.0;
    let bytes = game_to_bytes(
        &w, Some(&PlayerSave::new(CTX.actor, 0., 0., CTX.actor, player)), &Default::default(),
    );
    let mut player = game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert!(player.eat_selected(&items));
    assert_eq!((player.hunger, player.saturation), (14.0, 9.6));
    assert_eq!(player.inventory.count_item(ITEM_COOKED_SALMON), 0);
    println!("SALMON_CHAIN_OK seeds=200 catches={count} smoker_s=5 furnace_s=10");
}

#[test]
fn livro_pescado_reabre_e_pode_ser_usado_na_bigorna() {
    use jogo_voxel::{
        enchant::{anvil_preview, Enchantment},
        fishing::award_catch,
        item::{ItemRegistry, ItemStack, ITEM_BOOK, ITEM_ENCHANTED_BOOK, ITEM_FISHING_ROD, ITEM_IRON_PICKAXE},
        save::{game_from_bytes, game_to_bytes, PlayerSave},
        survival::SurvivalState,
    };

    let world = pool(true);
    let (seed, catch) = (0..200)
        .find_map(|seed| {
            let mut f = Fishing::new(seed);
            land(&mut f, &world);
            wait_bite(&mut f, &world);
            match f.reel(CTX, |p| world_cell(&world, p)) {
                Reel::Caught(catch @ Catch::Treasure) => {
                    assert_eq!(f.reel(CTX, |p| world_cell(&world, p)), Reel::Idle);
                    Some((seed, catch))
                }
                _ => None,
            }
        })
        .expect("um dos 200 lances em água aberta deve trazer tesouro");

    let items = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_FISHING_ROD, 1));
    assert!(award_catch(catch, &mut player, &items).is_none());
    let saved = PlayerSave::new(CTX.actor, 0., 0., CTX.actor, player);
    let bytes = game_to_bytes(&world, Some(&saved), &Default::default());
    let reopened = game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert_eq!(reopened.inventory.count_item(ITEM_BOOK), 0);
    assert_eq!(reopened.inventory.count_item(ITEM_ENCHANTED_BOOK), 1);
    let book = reopened.inventory.slots.iter().flatten()
        .find(|s| s.item == ITEM_ENCHANTED_BOOK).copied().unwrap();
    assert_eq!(book.enchants.level(Enchantment::Unbreaking), 1);
    assert_eq!(reopened.inventory.slots[0].unwrap().durability, Some(63));
    assert_eq!(reopened.experience.total, 1);

    let pickaxe = ItemStack::new(&items, ITEM_IRON_PICKAXE, 1);
    let plan = anvil_preview(pickaxe, Some(book), "", &items)
        .expect("a bigorna deve aceitar o livro pescado");
    assert_eq!(plan.output.enchants.level(Enchantment::Unbreaking), 1);
    assert_eq!(plan.output.durability, pickaxe.durability);
    assert_eq!(plan.right_consumed, 1);
    println!("FISH_TREASURE_BOOK_OK seed={seed} enchanted_books=1 anvil_books=1");
}

#[test]
fn peixes_locais_completam_a_pesca_sem_mudar_o_ritmo() {
    use jogo_voxel::{
        fishing::award_catch,
        furnace::FurnaceKind,
        item::{ItemRegistry, ItemStack, ITEM_PUFFERFISH, ITEM_TROPICAL_FISH, ITEM_FISHING_ROD},
        save::{game_from_bytes, game_to_bytes, PlayerSave},
        survival::SurvivalState,
        vanilla_data::load_from_path,
    };
    use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = Scratch(std::env::temp_dir().join(format!("tc-fish-{}-{nonce}", std::process::id())));
    let folder = dir.0.join("data/minecraft/loot_table/gameplay/fishing");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("fish.json");
    // Pesos sintéticos, diferentes dos do original, para provar que
    // lemos o arquivo em vez de fixar as probabilidades no código.
    let fixture = r#"{"type":"minecraft:fishing","pools":[{"rolls":1.0,"bonus_rolls":0.0,"entries":[
        {"type":"minecraft:item","name":"minecraft:cod"},
        {"type":"minecraft:item","name":"minecraft:salmon","weight":2},
        {"type":"minecraft:item","name":"minecraft:tropical_fish","weight":3},
        {"type":"minecraft:item","name":"minecraft:pufferfish","weight":4}
    ]}],"random_sequence":"minecraft:gameplay/fishing/fish"}"#;
    fs::write(&file, fixture).unwrap();
    let data = load_from_path(&dir.0).expect("bake do arquivo local");
    let weights = data.loot.fishing_fish.as_ref().expect("quatro pesos válidos");

    let items = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_FISHING_ROD, 1));
    let world = pool(true);
    let mut seen = [0; 6];
    for seed in 0..512 {
        let (mut old, mut local) = (Fishing::new(seed), Fishing::new(seed));
        for _ in 0..2 {
            land(&mut old, &world);
            land(&mut local, &world);
            assert_eq!(wait_bite(&mut old, &world), wait_bite(&mut local, &world));
            let previous = old.reel(CTX, |p| world_cell(&world, p));
            let actual = local.reel_with_fish(CTX, |p| world_cell(&world, p), Some(weights));
            let Reel::Caught(catch) = actual else { panic!("não recolheu") };
            let (slot, item) = match catch {
                Catch::Fish => (0, None),
                Catch::Salmon => (1, None),
                Catch::TropicalFish => (2, Some(ITEM_TROPICAL_FISH)),
                Catch::Pufferfish => (3, Some(ITEM_PUFFERFISH)),
                Catch::Junk => (4, None),
                Catch::Treasure => (5, None),
            };
            if slot < 4 {
                assert!(matches!(previous, Reel::Caught(Catch::Fish | Catch::Salmon)));
            } else {
                assert_eq!(previous, actual);
            }
            if let Some(item) = item.filter(|_| seen[slot] == 0) {
                assert!(award_catch(catch, &mut player, &items).is_none());
                assert_eq!(player.inventory.count_item(item), 1);
                assert!(FurnaceKind::Furnace.recipe(item).is_none());
                assert!(FurnaceKind::Smoker.recipe(item).is_none());
                assert!(jogo_voxel::campfire::recipe_for(item, &items).is_none());
            }
            seen[slot] += 1;
            assert_eq!(local.reel_with_fish(CTX, |p| world_cell(&world, p), Some(weights)), Reel::Idle);
        }
    }
    assert!(seen.iter().all(|&x| x > 0));
    assert!(seen[0] < seen[1] && seen[1] < seen[2] && seen[2] < seen[3], "{seen:?}");
    let save = PlayerSave::new(CTX.actor, 0., 0., CTX.actor, player);
    let bytes = game_to_bytes(&world, Some(&save), &Default::default());
    let loaded = game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert_eq!(loaded.inventory.count_item(ITEM_TROPICAL_FISH), 1);
    assert_eq!(loaded.inventory.count_item(ITEM_PUFFERFISH), 1);
    assert_eq!(loaded.experience.total, 2);
    assert_eq!(loaded.inventory.slots[0].unwrap().durability, Some(62));
    verifica_baiacu_na_pocao(world, loaded, &items);

    for invalid in [
        fixture.replace("minecraft:pufferfish", "minecraft:cod"),
        fixture.replace("\"weight\":4", "\"weight\":0"),
        fixture.replace("\"weight\":4", "\"weight\":1.5"),
        fixture.replace("\"weight\":4", "\"weight\":4294967295"),
        fixture.replace("\"weight\":4", "\"weight\":4,\"conditions\":[]"),
        fixture.replace("\"weight\":4", "\"weight\":4,\"weight\":1"),
        fixture.replace("\"rolls\":1.0", "\"rolls\":2.0"),
        fixture.replace("\"bonus_rolls\":0.0", "\"bonus_rolls\":1.0"),
    ] {
        fs::write(&file, invalid).unwrap();
        assert!(load_from_path(&dir.0).ok().and_then(|d| d.loot.fishing_fish).is_none());
    }
    println!("FISH_LOCAL_SPECIES_OK draws=1024 fish={:?} persisted=2 rejected=8", &seen[..4]);
}

/// Exercita o baiacu que veio da pesca, não um item criado pelo teste.
fn verifica_baiacu_na_pocao(
    mut world: World,
    mut player: jogo_voxel::survival::SurvivalState,
    items: &jogo_voxel::item::ItemRegistry,
) {
    use jogo_voxel::{
        alchemy::{apply_potion_to_player, potion_spec, BrewingStandState, EffectKind,
            PotionKind, PotionVariant, BREW_SECS, BREWS_PER_BLAZE_POWDER},
        block::BREWING_STAND,
        item::{ItemStack, ITEM_BLAZE_POWDER, ITEM_NETHER_WART, ITEM_PUFFERFISH,
            ITEM_TROPICAL_FISH, ITEM_WATER_BOTTLE},
        save::{game_from_bytes, game_to_bytes_extras, PlayerSave, SaveExtras},
    };
    use std::collections::HashMap;

    let at = IVec3::new(2, 42, 8);
    world.set_block_quiet(at, BREWING_STAND);
    let save_and_open = |world: &World, player, brewing: &HashMap<_, _>| {
        let snap = PlayerSave::new(CTX.actor, 0.0, 0.0, CTX.actor, player);
        game_from_bytes(&game_to_bytes_extras(world, Some(&snap), &SaveExtras {
            furnaces: &HashMap::new(), chests: &HashMap::new(), button_timers: &HashMap::new(),
            enchanting: &HashMap::new(), anvils: &HashMap::new(),
            tech: None, village: None, endgame: None, structures: None, brewing: Some(brewing),
            wither: None, beacons: None,
        })).expect("save com suporte de poções")
    };

    let index = player.inventory.slots.iter().position(|s|
        s.is_some_and(|s| s.item == ITEM_PUFFERFISH)).unwrap();
    let caught = player.inventory.slots[index].take().unwrap();
    let mut stand = BrewingStandState::new();
    stand.bottles = [Some(ItemStack::new(items, ITEM_WATER_BOTTLE, 1)); 3];
    stand.fuel = Some(ItemStack::new(items, ITEM_BLAZE_POWDER, 1));
    stand.ingredient = Some(caught);
    assert!(!stand.can_brew(), "baiacu não transforma água diretamente");
    stand.ingredient = Some(ItemStack::new(items, ITEM_NETHER_WART, 1));
    assert!(stand.tick(BREW_SECS));
    stand.ingredient = Some(caught);
    assert!(!stand.tick(7.0));
    let mut loaded = save_and_open(&world, player, &HashMap::from([(at, stand)]));
    let stand = loaded.brewing.get_mut(&at).unwrap();
    assert_eq!(stand.brew_remaining, BREW_SECS - 7.0);
    assert_eq!(stand.ingredient, Some(caught));
    assert!(!stand.tick(BREW_SECS - 7.0 - 0.25));
    assert!(stand.tick(0.25));
    assert!(!stand.tick(BREW_SECS));
    assert_eq!(stand.fuel_charges, BREWS_PER_BLAZE_POWDER - 2);
    assert!(stand.ingredient.is_none() && stand.fuel.is_none());
    let mut made = Vec::new();
    for bottle in &mut stand.bottles {
        let stack = bottle.take().unwrap();
        let spec = potion_spec(stack.item).unwrap();
        assert_eq!(spec.kind, PotionKind::Effect(EffectKind::WaterBreathing));
        assert_eq!(spec.variant, PotionVariant::Base);
        assert!(!spec.splash);
        made.push((stack, spec));
    }
    let mut player = loaded.player.take().unwrap().survival;
    assert_eq!(player.inventory.count_item(ITEM_PUFFERFISH), 0);
    let (one, spec) = made.remove(0);
    assert_eq!(one.count, 1);
    for (stack, _) in made {
        assert!(player.inventory.add(stack, items).is_none());
    }
    assert_eq!(player.inventory.count_item(one.item), 2);
    apply_potion_to_player(&mut player, spec, 1.0);
    let air = player.air_timer;
    let health = player.health;
    let dt = 2.0;
    player.tick(dt);
    player.tick_environment(dt, true, true, false, items);
    assert_eq!(player.air_timer, air);
    assert_eq!(player.health, health);

    let loaded = save_and_open(&loaded.world, player, &loaded.brewing);
    let mut player = loaded.player.unwrap().survival;
    assert_eq!(player.inventory.count_item(one.item), 2);
    assert_eq!(player.inventory.count_item(ITEM_PUFFERFISH), 0);
    assert_eq!(player.effects.get(EffectKind::WaterBreathing).unwrap().remaining, 178.0);
    assert!(loaded.brewing[&at].bottles.iter().all(Option::is_none));
    player.tick_environment(dt, true, true, false, items);
    assert_eq!(player.air_timer, air);
    player.effects.clear();
    player.tick_environment(dt, true, true, false, items);
    assert_eq!(player.air_timer, air - dt);

    player.inventory.selected = player.inventory.slots.iter().position(|s|
        s.is_some_and(|s| s.item == ITEM_TROPICAL_FISH)).unwrap();
    player.hunger = 8.0;
    player.saturation = 0.0;
    assert!(player.eat_selected(items));
    assert_eq!((player.hunger, player.saturation), (9.0, 0.2));
    println!("FISH_BREW_CHAIN_OK fish_spent=1 bottles=3 remaining=2 reopens=2 air_preserved=1");
}

#[test]
fn corrente_e_queda_nao_dao_tesouro_mas_preservam_o_lance() {
    use jogo_voxel::block::{WATER_FALLING, WATER_FLOWING};

    let mut world = pool(true);
    let mut probe = Fishing::new(0);
    land(&mut probe, &world);
    let bobber = probe.bobber().unwrap().block_pos();
    let mut base = Vec::new();
    for seed in 0..256 {
        let mut f = Fishing::new(seed);
        land(&mut f, &world);
        let bite_tick = wait_bite(&mut f, &world);
        let catch = f.reel(CTX, |p| world_cell(&world, p));
        land(&mut f, &world);
        let next_tick = wait_bite(&mut f, &world);
        base.push((bite_tick, catch, next_tick));
    }
    let open_treasures = base.iter().filter(|&&(_, c, _)| c == Reel::Caught(Catch::Treasure)).count();
    assert!(open_treasures > 0, "controle deve sortear tesouro");

    // Corrente e queda não equivalem a fonte: embaixo da própria boia
    // ou no canto da camada inferior. O lago e a trajetória são iguais.
    for (cell, fluid) in [
        (bobber, WATER_FLOWING),
        (bobber, WATER_FALLING),
        (bobber + IVec3::new(2, -1, 2), WATER_FLOWING),
        (bobber + IVec3::new(2, -1, 2), WATER_FALLING),
    ] {
        assert_eq!(world.get_block(cell), WATER);
        world.set_block_quiet(cell, fluid);
        for (seed, &(bite_tick, ordinary, next_tick)) in base.iter().enumerate() {
            let mut f = Fishing::new(seed as u64);
            land(&mut f, &world);
            assert_eq!(f.bobber().unwrap().block_pos(), bobber);
            assert_eq!(wait_bite(&mut f, &world), bite_tick);
            let catch = f.reel(CTX, |p| world_cell(&world, p));
            if ordinary == Reel::Caught(Catch::Treasure) {
                assert!(matches!(catch, Reel::Caught(Catch::Fish | Catch::Salmon)),
                    "água não-fonte concedeu {catch:?}: {cell:?}, {fluid:?}, seed={seed}");
            } else {
                assert_eq!(catch, ordinary);
            }
            land(&mut f, &world);
            assert_eq!(wait_bite(&mut f, &world), next_tick);
        }
        world.set_block_quiet(cell, WATER);
    }
    println!("FISH_SOURCE_TREASURE_OK seeds=256 variants=4 open_treasures={open_treasures} invalid_treasures=0");
}
