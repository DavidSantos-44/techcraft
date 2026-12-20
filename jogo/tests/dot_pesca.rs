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
