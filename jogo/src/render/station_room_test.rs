//! Exercita o save criado pelo preparador, sem alterar a cópia original.
use super::*;

#[test]
#[ignore = "precisa do save criado por dot_qa_estacoes"]
fn estacoes_abre_caminha_descarta_renomeia_e_reabre() {
    use crate::{
        furnace::FurnaceKind,
        enchant::Enchantment,
        item::{ITEM_BOOK, ITEM_ENCHANTED_BOOK, ITEM_IRON_SWORD, ITEM_LAPIS, ITEM_SUGAR},
        math::IVec3,
    };
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let fixture = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_STATION_ROOM").unwrap());
    let source = list_worlds(&fixture.join(WORLDS_DIR))
        .into_iter()
        .find(|entry| entry.name == "QA Recipientes e Bigorna")
        .expect("a sala de estações não foi incluída");
    let original = fs::read(&source.save_path).unwrap();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        Temp(std::env::temp_dir().join(format!("tc-estacoes-app-{}-{nonce}", std::process::id())));
    fs::create_dir(&root.0).unwrap();
    let worlds = root.0.join(WORLDS_DIR);
    let entry =
        crate::shell::create_world_entry(&worlds, &source.name, 42081, GameMode::Survival.name())
            .unwrap();
    fs::copy(&source.save_path, &entry.save_path).unwrap();

    fn open(app: &mut App, worlds: &Path) {
        app.goto(ShellScreen::Worlds);
        app.worlds = list_worlds(worlds);
        assert_eq!(app.worlds.len(), 1);
        app.world_selected = 0;
        assert!(!app.shell_key(KeyCode::Enter));
        for _ in 0..8 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_title);
        assert_eq!(app.survival.mode, GameMode::Survival);
        assert_eq!(app.world.seed, 42081);
    }

    let mut app = App::build(AudioEngine::silent_for_test);
    open(&mut app, &worlds);
    let center = |(l, b, r, t): (f32, f32, f32, f32)| ((l + r) / 2., (b + t) / 2.);
    let interact = |app: &mut App, x: i32| {
        for _ in 0..20 {
            let dx = x as f32 + 0.5 - app.player.pos.x;
            if dx.abs() < 0.16 { break; }
            app.player
                .update(&app.world, Vec3::new(dx.signum(), 0., 0.), false, false, 0.05);
        }
        assert!((app.player.pos.x - (x as f32 + 0.5)).abs() < 0.18);
        assert!((app.player.pos.y - 151.).abs() < 0.02);
        assert!(!app.player.flying);
        let at = IVec3::new(x, 151, 4);
        let aim = Vec3::new(x as f32 + 0.5, 151.45, 4.5) - app.player.eye();
        app.player.yaw = (-aim.x).atan2(-aim.z);
        app.player.pitch = aim.y.atan2(aim.x.hypot(aim.z));
        app.use_right(true);
        assert!(app.ui_open);
        at
    };
    let level = app.survival.experience.level;
    for (x, kind) in [(3, FurnaceKind::Furnace), (6, FurnaceKind::Smoker)] {
        let at = interact(&mut app, x);
        assert_eq!(app.furnace_open, Some(at));
        app.mouse_ndc = center(app.furnace_layout_for(kind).0.output);
        app.drop_key();
        assert_eq!(app.furnaces[&at].output.unwrap().count, 3);
        assert_eq!(app.furnaces[&at].xp_pending, 0.);
        app.close_ui();
    }
    let brew = interact(&mut app, 9);
    assert_eq!(app.brewing_open, Some(brew));
    let layout = app.brewing_layout_for().0;
    app.mouse_ndc = center(layout.ingredient);
    app.keys.insert(KeyCode::ControlLeft);
    app.drop_key();
    app.keys.remove(&KeyCode::ControlLeft);
    assert!(app.brewing[&brew].ingredient.is_none());
    assert_eq!(app.brewing[&brew].fuel_charges, 17);
    assert_eq!(app.drops.last().unwrap().stack.item, ITEM_SUGAR);
    assert_eq!(app.drops.last().unwrap().stack.count, 4);
    app.close_ui();

    let anvil = interact(&mut app, 12);
    assert_eq!(app.anvil_open, Some(anvil));
    let layout = app.anvil_layout_for().0;
    app.mouse_ndc = center(layout.inventory[0]);
    app.ui_click(false);
    assert_eq!(app.cursor_stack.unwrap().item, ITEM_IRON_SWORD);
    app.mouse_ndc = center(layout.left);
    app.ui_click(false);
    assert!(app.anvil_key(KeyCode::KeyA, Some("Aço do Açude")));
    app.mouse_ndc = center(layout.output);
    app.keys.insert(KeyCode::ShiftLeft);
    app.ui_click(false);
    app.keys.remove(&KeyCode::ShiftLeft);
    assert!(app.cursor_stack.is_none());
    assert_eq!(app.survival.experience.level, level - 1);
    let renamed = |app: &App| {
        app.survival.inventory.slots.iter().flatten().any(|stack| {
            stack.item == ITEM_IRON_SWORD
                && stack.name.is_some_and(|n| n.as_str() == "Aço do Açude")
        })
    };
    assert!(renamed(&app));
    app.close_ui();

    let drops: Vec<_> = app.drops.iter().map(|drop| drop.stack).collect();
    assert_eq!(drops.len(), 3);
    assert_eq!(app.orbs.iter().map(|orb| orb.amount).sum::<u32>(), 6);
    app.goto(ShellScreen::Paused);
    assert!(!app.activate(ButtonId::SaveAndTitle));
    assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
    open(&mut app, &worlds);
    assert!(renamed(&app));
    assert_eq!(app.survival.experience.level, level - 1);
    assert_eq!(
        app.drops.iter().map(|drop| drop.stack).collect::<Vec<_>>(),
        drops
    );
    assert_eq!(app.orbs.iter().map(|orb| orb.amount).sum::<u32>(), 6);
    assert_eq!(app.brewing[&brew].fuel_charges, 17);
    assert_eq!(fs::read(&source.save_path).unwrap(), original);
    println!("STATION_ROOM_APP_OK stations=4 drops=3 furnace_xp=6 anvil_cost=1 reopened=1 source_unchanged=1");
    let table = interact(&mut app, 13);
    assert_eq!(app.enchant_open, Some(table));
    let layout = app.enchant_layout_for().0;
    let select = |app: &mut App, rect| {
        app.mouse_ndc = center(rect);
        app.ui_click(false);
    };
    let slot_of = |app: &App, id| app.survival.inventory.slots.iter()
        .position(|s| s.is_some_and(|stack| stack.item == id)).unwrap();
    for (id, destination) in [(ITEM_BOOK, layout.item), (ITEM_LAPIS, layout.lapis)] {
        let slot = slot_of(&app, id);
        select(&mut app, layout.inventory[slot]);
        select(&mut app, destination);
    }
    assert!(app.cursor_stack.is_none());
    let before = app.survival.experience.level;
    select(&mut app, layout.options[0]);
    let made = app.enchanting[&table].item.unwrap();
    assert_eq!(made.item, ITEM_ENCHANTED_BOOK);
    let sharpness = made.enchants.level(Enchantment::Sharpness);
    assert!((1..=2).contains(&sharpness));
    assert_eq!(made.enchants.iter().count(), 1);
    assert_eq!(app.survival.experience.level, before - 1);
    app.close_ui();

    let at = interact(&mut app, 12);
    assert_eq!(app.anvil_open, Some(at));
    let layout = app.anvil_layout_for().0;
    let old = app.survival.inventory.slots[slot_of(&app, ITEM_IRON_SWORD)].unwrap();
    for (id, destination) in [(ITEM_IRON_SWORD, layout.left), (ITEM_ENCHANTED_BOOK, layout.right)] {
        let slot = slot_of(&app, id);
        select(&mut app, layout.inventory[slot]);
        select(&mut app, destination);
    }
    let preview = app.anvils[&at].preview(&app.items).unwrap();
    assert_eq!(preview.output.enchants.level(Enchantment::Sharpness), sharpness);
    assert_eq!(preview.output.durability, old.durability);
    assert_eq!(preview.output.name, old.name);
    let xp = app.survival.experience.level;
    app.keys.insert(KeyCode::ShiftLeft);
    select(&mut app, layout.output);
    select(&mut app, layout.output); // não pode cobrar ou gerar outro
    app.keys.remove(&KeyCode::ShiftLeft);
    assert!(app.cursor_stack.is_none());
    assert_eq!(app.survival.experience.level, xp - preview.level_cost);
    app.close_ui();

    app.goto(ShellScreen::Paused);
    assert!(!app.activate(ButtonId::SaveAndTitle));
    assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
    open(&mut app, &worlds);
    assert_eq!(app.survival.experience.level, xp - preview.level_cost);
    assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS), 2);
    assert_eq!(app.survival.inventory.count_item(ITEM_ENCHANTED_BOOK), 0);
    assert_eq!(app.survival.inventory.count_item(ITEM_BOOK), 0);
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_SWORD), 1);
    assert!(app.survival.inventory.slots.contains(&Some(preview.output)));
    assert_eq!(app.drops.iter().map(|drop| drop.stack).collect::<Vec<_>>(), drops);
    assert_eq!(fs::read(&source.save_path).unwrap(), original);
    println!("STATION_BOOK_APP_OK stations=5 book_made=1 book_used=1 sword=1 lapis=2 reopened=2 source_unchanged=1");
}

#[test]
#[ignore = "precisa da sala de estações com alimentos criada pelo pacote geral"]
fn comida_contaminada_no_app_reabre_com_fome_e_leite_remove() {
    use crate::{alchemy::EffectKind, eating::EAT_TICKS,
        item::{ITEM_ROTTEN_FLESH, ITEM_SPIDER_EYE, ITEM_MILK_BUCKET, ITEM_BUCKET}};
    use std::{fs,time::{SystemTime,UNIX_EPOCH}};
    struct Temp(PathBuf);
    impl Drop for Temp { fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); } }
    let fixture=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_STATION_ROOM").unwrap());
    let source=list_worlds(&fixture.join(WORLDS_DIR)).into_iter()
        .find(|entry|entry.name=="QA Recipientes e Bigorna").unwrap();
    let original=fs::read(&source.save_path).unwrap();
    let nonce=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root=Temp(std::env::temp_dir().join(format!("tc-food-app-{}-{nonce}",std::process::id())));
    fs::create_dir(&root.0).unwrap();
    let worlds=root.0.join(WORLDS_DIR);
    let entry=crate::shell::create_world_entry(&worlds,&source.name,42081,GameMode::Survival.name()).unwrap();
    fs::copy(&source.save_path,&entry.save_path).unwrap();
    let open=|app:&mut App| {
        app.goto(ShellScreen::Worlds);
        app.worlds=list_worlds(&worlds);
        assert_eq!(app.worlds.len(),1);
        app.world_selected=0;
        assert!(!app.shell_key(KeyCode::Enter));
        for _ in 0..8 { app.shell_after_draw(); }
        assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_title);
        assert_eq!(app.survival.mode,GameMode::Survival);
        app.player.pitch=0.9;
        app.grabbed=true; app.ui_open=false; app.mouse_right=false;
    };
    let mut app=App::build(AudioEngine::silent_for_test);
    open(&mut app);
    let consume=|app:&mut App,id| {
        let slot=app.survival.inventory.slots.iter().position(|s|s.is_some_and(|st|st.item==id)).unwrap();
        app.survival.inventory.slots.swap(slot,8);
        app.survival.inventory.selected=8;
        let before=app.survival.inventory.held();
        app.mouse_right=true;
        app.use_right(true);
        assert!(app.eating.is_active(),"food {id:?}");
        for _ in 1..EAT_TICKS { app.tick_eating(0.05); }
        assert_eq!(app.survival.inventory.held(),before);
        app.tick_eating(0.05);
        assert!(app.survival.inventory.held().is_none());
        app.mouse_right=false;
        app.tick_eating(0.05);
    };
    assert_eq!(app.survival.hunger,10.);
    consume(&mut app,ITEM_ROTTEN_FLESH);
    assert_eq!(app.survival.effects.amplifier(EffectKind::Hunger),Some(0));
    assert_eq!(app.survival.hunger,14.);
    for _ in 0..11 { app.survival.tick(0.05); }
    consume(&mut app,ITEM_SPIDER_EYE);
    assert_eq!(app.survival.effects.amplifier(EffectKind::Poison),Some(0));
    assert_eq!(app.survival.hunger,16.);
    app.survival.tick(0.05);
    let state=app.survival.clone();
    assert!(state.exhaustion>0.);
    assert!(state.health<20.);
    let reopen=|app:&mut App| {
        app.goto(ShellScreen::Paused);
        assert!(!app.activate(ButtonId::SaveAndTitle));
        assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_title);
        open(app);
    };
    reopen(&mut app);
    assert_eq!(app.survival.effects,state.effects);
    assert_eq!(app.survival.exhaustion,state.exhaustion);
    assert_eq!(app.survival.hunger,state.hunger);
    assert_eq!(app.survival.health,state.health);
    assert_eq!(app.survival.inventory.slots,state.inventory.slots);
    let milk=app.survival.inventory.slots.iter().position(|s|s.is_some_and(|st|st.item==ITEM_MILK_BUCKET)).unwrap();
    app.survival.inventory.slots.swap(milk,8);
    app.survival.inventory.selected=8;
    app.mouse_right=true;
    app.use_right(true);
    assert!(app.drink.is_some());
    for _ in 0..30 { app.drink_tick(0.05); }
    assert!(app.survival.effects.has(EffectKind::Hunger));
    assert!(app.survival.effects.has(EffectKind::Poison));
    for _ in 0..4 { app.drink_tick(0.05); }
    assert!(app.drink.is_none());
    assert!(app.survival.effects.is_empty());
    assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
    app.mouse_right=false;
    reopen(&mut app);
    assert!(app.survival.effects.is_empty());
    assert_eq!(app.survival.inventory.count_item(ITEM_BUCKET),1);
    assert_eq!(app.survival.inventory.count_item(ITEM_ROTTEN_FLESH),0);
    assert_eq!(app.survival.inventory.count_item(ITEM_SPIDER_EYE),0);
    assert_eq!(app.survival.exhaustion,state.exhaustion);
    assert_eq!(fs::read(&source.save_path).unwrap(),original);
    println!("GENERAL_FOOD_APP_OK ate=2 reopens=2 milk=1 exhaustion_preserved=1 source_unchanged=1");
    // Segundo grupo da mesma sala: alimentos mais efeitos de câmera e moldura
    // simultâneos, sem criar outro mundo de teste nem reutilizar o save original.
    use crate::item::{ITEM_PUFFERFISH,ITEM_GOLDEN_APPLE,ITEM_ITEM_FRAME,ITEM_STICK,ITEM_IRON_CHESTPLATE};
    use crate::item_frame::FrameState;
    let armor_slot=app.survival.inventory.slots.iter().position(|s|s.is_some_and(|st|st.item==ITEM_IRON_CHESTPLATE)).unwrap();
    app.survival.inventory.slots.swap(armor_slot,8);
    app.survival.inventory.selected=8;
    app.player.pitch=0.9;
    app.use_right(true);
    assert_eq!(app.survival.armor_points(&app.items),6);
    assert!(app.survival.inventory.held().is_none());
    let projection=app.world_projection(16./9.,128.);
    consume(&mut app,ITEM_PUFFERFISH);
    for _ in 0..20 {app.tick_survival_effects(0.05);}
    assert!(app.survival.effects.has(EffectKind::Nausea));
    assert_eq!(crate::hud::HeartStyle::for_effects(&app.survival.effects),crate::hud::HeartStyle::Poisoned);
    assert_ne!(app.world_projection(16./9.,128.),projection);
    consume(&mut app,ITEM_GOLDEN_APPLE);
    assert_eq!(app.survival.absorption(),4.);
    // Parede oeste da sala: mesma altura dos olhos, a cerca de 1,5 bloco.
    app.player.yaw=std::f32::consts::FRAC_PI_2;
    app.player.pitch=0.;
    let slot_of=|app:&App,id|app.survival.inventory.slots.iter().position(|s|s.is_some_and(|st|st.item==id)).unwrap();
    let slot=slot_of(&app,ITEM_ITEM_FRAME);
    app.survival.inventory.slots.swap(slot,8);
    app.survival.inventory.selected=8;
    app.use_right(true);
    assert!(app.survival.inventory.held().is_none());
    assert_eq!(app.world.item_frames().len(),1);
    let frame=app.world.item_frames()[0];
    assert_eq!(frame.state,FrameState::Empty);
    // Mire na moldura, não no bloco de fundo.
    let aim=frame.center()-app.player.eye();
    app.player.yaw=(-aim.x).atan2(-aim.z);
    app.player.pitch=aim.y.atan2(aim.x.hypot(aim.z));
    let slot=slot_of(&app,ITEM_STICK);
    app.survival.inventory.slots.swap(slot,8);
    app.use_right(true);
    assert_eq!(app.survival.inventory.held().unwrap().count,1);
    app.use_right(true);
    let frame=app.world.item_frames()[0];
    assert_eq!(frame.rotation,1);
    assert_eq!(frame.content.unwrap().item,ITEM_STICK);
    let state=app.survival.clone();
    reopen(&mut app);
    assert_eq!(app.world.item_frames(),&[frame]);
    assert_eq!(app.survival.effects,state.effects);
    assert_eq!(app.survival.absorption(),state.absorption());
    assert_eq!(app.survival.exhaustion,state.exhaustion);
    for _ in 0..20 {app.tick_survival_effects(0.05);}
    assert_ne!(app.world_projection(16./9.,128.),projection);
    let aim=frame.center()-app.player.eye();
    app.player.yaw=(-aim.x).atan2(-aim.z);
    app.player.pitch=aim.y.atan2(aim.x.hypot(aim.z));
    app.attack_cooldown=0.;
    assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
    assert_eq!(app.world.item_frames()[0].state,FrameState::Empty);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_STICK).count(),1);
    app.attack_cooldown=0.;
    assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
    assert!(app.world.item_frames().is_empty());
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ITEM_FRAME).count(),1);
    app.player.pitch=0.9;
    let slot=slot_of(&app,ITEM_MILK_BUCKET);
    app.survival.inventory.slots.swap(slot,8);
    app.mouse_right=true;
    app.use_right(true);
    for _ in 0..34 {app.drink_tick(0.05);}
    app.mouse_right=false;
    assert!(app.survival.effects.is_empty());
    assert_eq!(app.survival.absorption(),0.);
    for _ in 0..21 {app.tick_survival_effects(0.05);}
    assert_eq!(app.world_projection(16./9.,128.),projection);
    reopen(&mut app);
    assert!(app.world.item_frames().is_empty());
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_STICK).count(),1);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ITEM_FRAME).count(),1);
    assert!(app.survival.effects.is_empty());
    assert_eq!(app.survival.inventory.count_item(ITEM_BUCKET),2);
    assert_eq!(fs::read(&source.save_path).unwrap(),original);
    println!("GENERAL_FOOD_FRAME_APP_OK puffer=1 apple=1 frames=1 rotation=1 recovered=2 milk=2 reopens=4 source_unchanged=1");
    assert_eq!(app.survival.armor_points(&app.items),6);
    assert_eq!(crate::hud::HeartStyle::for_effects(&app.survival.effects),crate::hud::HeartStyle::Normal);
    println!("GENERAL_14_ARMOR_APP_OK equipped=6 poison=1 milk=2 kept=6 reopens=4");
}

#[test]
fn cake_comparator_live_app_right_click_and_reopens(){
    use crate::block::{CAKE,STONE,AIR,comparator_block,comparator_state,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON};
    let mut a=App::build(AudioEngine::silent_for_test);let seed=28301;
    a.base_seed=seed;a.world=World::new(seed);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
    a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    let p=IVec3::new(7,150,7);let cmp=p+IVec3::new(1,0,0);let lamp=cmp+IVec3::new(1,0,0);
    for x in 5..=10{for z in 5..=11{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=153{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    a.player=Player::new(Vec3::new(7.88,150.,9.5));
    a.world.set_block_quiet(p,CAKE);a.world.set_block_quiet(cmp,comparator_block(2,false,0));a.world.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
    a.redstone.notify(p);a.redstone.notify(cmp);a.tick_scoped_redstone(0.);
    let output=|a:&App|comparator_state(a.world.get_block(cmp)).unwrap().output;
    a.tick_scoped_redstone(0.05);assert_eq!(output(&a),0);
    a.tick_scoped_redstone(0.05);assert_eq!(output(&a),14);
    assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_ON);
    let aim=|a:&mut App|{
        let d=Vec3::new(7.88,150.25,7.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    aim(&mut a);a.survival.hunger=20.;a.use_right(true);
    assert_eq!(a.world.get_block(p),CAKE);assert_eq!(output(&a),14);
    let dir=std::env::temp_dir().join(format!("tc-cake-comparator-{}",std::process::id()));
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA".into(),slug:"qa-cake-comparator".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    a.current_world=Some(entry.clone());
    for bite in 1..=7u8{
        aim(&mut a);a.survival.hunger=10.;a.use_right(true);
        assert_eq!(a.world.get_block(p),crate::block::cake_block(bite).unwrap_or(AIR),"click {bite}");
        assert_eq!(a.survival.hunger,12.);
        a.tick_scoped_redstone(0.);assert_eq!(output(&a),16-2*bite);
        a.tick_scoped_redstone(0.05);assert_eq!(output(&a),16-2*bite);
        a.tick_scoped_redstone(0.05);assert_eq!(output(&a),14-2*bite);
        let next=if bite==7{REDSTONE_LAMP_OFF}else{REDSTONE_LAMP_ON};assert_eq!(a.world.get_block(lamp),next);
        if bite==3||bite==7{
            assert!(a.save_game(),"{}",a.error_message);
            a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
            for _ in 0..4{a.tick_scoped_redstone(0.05);}
            assert_eq!(output(&a),14-2*bite);assert_eq!(a.world.get_block(p),crate::block::cake_block(bite).unwrap_or(AIR));
            assert_eq!(a.world.get_block(lamp),next);
        }
    }
    assert!(a.drops.is_empty());
    println!("CAKE_COMPARATOR_APP_OK bites=7 initial=14 final=0 full_refused=1 delay_ticks=2 reopens=2 drops=0");
}

#[test]
#[ignore="requires disposable scene dot_qa_bolo_comparador"]
fn general23_cake_prepared_scene_analog_line_and_reopen(){
    use crate::block::{CAKE,AIR,comparator_state,wire_power,REDSTONE_LAMP_ON};
    let source_root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_CAKE_COMPARATOR_ROOT").unwrap());
    let source=crate::shell::list_worlds(&source_root.join("mundos")).into_iter().find(|e|e.slug=="qa-bolo-e-comparador").unwrap();
    let original=std::fs::read(&source.save_path).unwrap();
    let dir=std::env::temp_dir().join(format!("tc-g23-cake-scene-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());let path=dir.join("mundo.dvxl");std::fs::write(&path,&original).unwrap();
    let entry=WorldEntry{dir,save_path:path.clone(),..source.clone()};
    let mut a=App::build(AudioEngine::silent_for_test);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    a.screen=ShellScreen::Playing;a.grabbed=true;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    let cake=IVec3::new(7,150,7);let cmp=IVec3::new(8,150,7);
    let output=|a:&App|comparator_state(a.world.get_block(cmp)).unwrap().output;
    let verify_line=|a:&App,power:u8|{
        for i in 0..14i32{
            let expected=power.saturating_sub(i as u8);
            assert_eq!(wire_power(a.world.get_block(IVec3::new(9+i,150,7))),Some(expected));
            assert_eq!(a.world.get_block(IVec3::new(9+i,150,8))==REDSTONE_LAMP_ON,expected>0);
        }
    };
    assert_eq!(a.survival.hunger,2.);assert_eq!(output(&a),14);verify_line(&a,14);
    for bite in 1..=7u8{
        let v=Vec3::new(7.88,150.25,7.5)-a.player.eye();a.player.yaw=(-v.x).atan2(-v.z);a.player.pitch=v.y.atan2(v.x.hypot(v.z));
        a.use_right(true);assert_eq!(a.world.get_block(cake),crate::block::cake_block(bite).unwrap_or(AIR));
        assert_eq!(a.survival.hunger,2.+2.*f32::from(bite));
        a.tick_scoped_redstone(0.);assert_eq!(output(&a),16-2*bite);
        a.tick_scoped_redstone(0.05);assert_eq!(output(&a),16-2*bite);
        a.tick_scoped_redstone(0.05);assert_eq!(output(&a),14-2*bite);
        for _ in 0..20{a.tick_scoped_redstone(0.05);}verify_line(&a,14-2*bite);
        if bite==3||bite==7{
            assert!(a.save_game(),"{}",a.error_message);
            a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
            assert_eq!(output(&a),14-2*bite);verify_line(&a,14-2*bite);
        }
    }
    assert!(a.world.get_block(cake).is_air());assert!(a.drops.is_empty());
    // The second station is a complete but empty End-frame ring.
    use crate::{block::{FINAL_FRAME,FINAL_FRAME_EYE,REDSTONE_LAMP_OFF},endgame::final_portal_cells,item::ITEM_EYE_OF_ENDER};
    let center=IVec3::new(8,148,21);let frame=IVec3::new(8,150,19);
    let frame_cmp=IVec3::new(8,150,18);let frame_lamp=IVec3::new(8,150,17);
    assert_eq!(a.world.get_block(frame),FINAL_FRAME);assert_eq!(comparator_state(a.world.get_block(frame_cmp)).unwrap().output,0);
    assert_eq!(a.world.get_block(frame_lamp),REDSTONE_LAMP_OFF);
    a.player=Player::new(Vec3::new(8.5,150.,21.5));let aim=Vec3::new(8.5,150.6,19.5)-a.player.eye();
    a.player.yaw=(-aim.x).atan2(-aim.z);a.player.pitch=aim.y.atan2(aim.x.hypot(aim.z));
    a.survival.inventory.selected=1;assert_eq!(a.held_stack().unwrap().item,ITEM_EYE_OF_ENDER);
    a.use_right(true);assert_eq!(a.world.get_block(frame),FINAL_FRAME_EYE);
    assert_eq!(a.survival.inventory.count_item(ITEM_EYE_OF_ENDER),0);
    a.tick_scoped_redstone(0.);a.tick_scoped_redstone(0.05);
    assert_eq!(comparator_state(a.world.get_block(frame_cmp)).unwrap().output,0);
    a.tick_scoped_redstone(0.05);assert_eq!(comparator_state(a.world.get_block(frame_cmp)).unwrap().output,15);
    assert_eq!(a.world.get_block(frame_lamp),REDSTONE_LAMP_ON);
    assert!(final_portal_cells(center).into_iter().all(|p|a.world.get_block(p)==AIR));
    assert!(a.save_game(),"{}",a.error_message);
    a.load_save_in_preview_scope(&path,None).unwrap();
    assert_eq!(a.world.get_block(frame),FINAL_FRAME_EYE);
    assert_eq!(comparator_state(a.world.get_block(frame_cmp)).unwrap().output,15);
    assert!(final_portal_cells(center).into_iter().all(|p|a.world.get_block(p)==AIR));
    assert_eq!(std::fs::read(&source.save_path).unwrap(),original);
    println!("GENERAL_CAKE_COMPARATOR_SCENE_OK bites=7 initial=14 final=0 line=14 delay=2 frame0to15=1 reopens=3 source_unchanged=1");
}

#[test]
fn frame_comparator_real_eye_click_persists_no_portal_side_effect(){
    use crate::{block::{FINAL_FRAME,FINAL_FRAME_EYE,STONE,AIR,comparator_block,comparator_state,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON},
        endgame::{final_frame_positions,final_portal_cells,final_portal_eye_count},item::ITEM_EYE_OF_ENDER};
    let mut a=App::build(AudioEngine::silent_for_test);let seed=28302;
    a.base_seed=seed;a.world=World::new(seed);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
    a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    let center=IVec3::new(8,148,8);let p=IVec3::new(8,150,6);let cmp=p+IVec3::new(0,0,-1);let lamp=cmp+IVec3::new(0,0,-1);
    for x in 4..=12{for z in 3..=12{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);for y in 150..=153{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    for at in final_frame_positions(center){a.world.set_block_quiet(at,FINAL_FRAME);}
    a.world.set_block_quiet(cmp,comparator_block(0,false,0));a.world.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
    a.player=Player::new(Vec3::new(8.5,150.,8.5));
    let aim=Vec3::new(8.5,150.6,6.5)-a.player.eye();a.player.yaw=(-aim.x).atan2(-aim.z);a.player.pitch=aim.y.atan2(aim.x.hypot(aim.z));
    assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),6.).unwrap().block,p);
    let output=|a:&App|comparator_state(a.world.get_block(cmp)).unwrap().output;
    a.redstone.notify(cmp);for _ in 0..3{a.tick_scoped_redstone(0.05);}
    assert_eq!(output(&a),0);assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_OFF);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_EYE_OF_ENDER,1));a.survival.inventory.selected=0;
    a.use_right(true);assert_eq!(a.world.get_block(p),FINAL_FRAME_EYE);
    assert_eq!(a.survival.inventory.count_item(ITEM_EYE_OF_ENDER),0);assert_eq!(final_portal_eye_count(&a.world,center),1);
    assert!(final_portal_cells(center).iter().all(|&at|a.world.get_block(at)==AIR));
    a.tick_scoped_redstone(0.);assert_eq!(output(&a),0);
    a.tick_scoped_redstone(0.05);assert_eq!(output(&a),0);
    a.tick_scoped_redstone(0.05);assert_eq!(output(&a),15);assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_ON);
    let dir=std::env::temp_dir().join(format!("tc-frame-comparator-{}",std::process::id()));
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA".into(),slug:"qa-frame-comparator".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
    for _ in 0..4{a.tick_scoped_redstone(0.05);}
    assert_eq!(a.world.get_block(p),FINAL_FRAME_EYE);assert_eq!(output(&a),15);assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_ON);
    assert_eq!(a.survival.inventory.count_item(ITEM_EYE_OF_ENDER),0);assert_eq!(final_portal_eye_count(&a.world,center),1);
    assert!(final_portal_cells(center).iter().all(|&at|a.world.get_block(at)==AIR));
    assert!(a.endgame.projectiles.is_empty());assert!(a.drops.is_empty());
    println!("FRAME_COMPARATOR_APP_OK eye_consumed=1 eye_count=1 initial=0 final=15 delay_ticks=2 reopens=1 portal_unchanged=1 duplicate=0");
}

#[cfg(feature="qa-redstone-block")]
#[test]
fn redstone_block_qa_live_craft_place_power_break_and_reopen(){
    use crate::{block::{REDSTONE_BLOCK,STONE,AIR,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON},
        item::{ITEM_REDSTONE_BLOCK,ITEM_REDSTONE,ITEM_WOODEN_PICKAXE}};
    let mut a=App::build(AudioEngine::silent_for_test);let seed=28313;
    a.base_seed=seed;a.world=World::new(seed);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
    a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    let p=IVec3::new(8,150,8);let lamp=p+IVec3::new(1,0,0);let solid=p+IVec3::new(-1,0,0);let indirect=solid+IVec3::new(-1,0,0);
    for x in 5..=11{for z in 6..=12{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=153{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    a.world.set_block_quiet(lamp,REDSTONE_LAMP_OFF);a.world.set_block_quiet(solid,STONE);a.world.set_block_quiet(indirect,REDSTONE_LAMP_OFF);
    a.open_ui(3,3);a.keys.insert(KeyCode::ShiftLeft);
    a.craft_grid.cells.fill(Some(ItemStack::new(&a.items,ITEM_REDSTONE,1)));
    let rect=inventory_layout(a.aspect(),3,3).output;a.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);
    a.ui_click(false);assert_eq!(a.survival.inventory.count_item(ITEM_REDSTONE_BLOCK),1);assert!(a.craft_grid.cells.iter().all(Option::is_none));
    a.close_ui();a.keys.clear();a.grabbed=true;
    a.survival.inventory.selected=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==ITEM_REDSTONE_BLOCK)).unwrap();
    a.player=Player::new(Vec3::new(8.5,150.,10.5));
    let aim=Vec3::new(8.5,149.99,8.5)-a.player.eye();a.player.yaw=(-aim.x).atan2(-aim.z);a.player.pitch=aim.y.atan2(aim.x.hypot(aim.z));
    a.use_right(true);assert_eq!(a.world.get_block(p),REDSTONE_BLOCK);assert_eq!(a.survival.inventory.count_item(ITEM_REDSTONE_BLOCK),0);
    a.tick_scoped_redstone(0.05);assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_ON);assert_eq!(a.world.get_block(indirect),REDSTONE_LAMP_OFF);
    let dir=std::env::temp_dir().join(format!("tc-redstone-block-{}",std::process::id()));
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA".into(),slug:"qa-redstone-block".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(111));
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    assert_eq!(a.world.get_block(p),REDSTONE_BLOCK);assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_ON);
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_WOODEN_PICKAXE,1));
    let aim=Vec3::new(8.5,150.5,8.5)-a.player.eye();a.player.yaw=(-aim.x).atan2(-aim.z);a.player.pitch=aim.y.atan2(aim.x.hypot(aim.z));
    a.grabbed=true;a.mouse_left=true;
    for _ in 0..700{if a.world.get_block(p).is_air(){break;}a.break_tick(0.05);}
    a.mouse_left=false;assert_eq!(a.world.get_block(p),AIR);a.tick_scoped_redstone(0.05);
    assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_OFF);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_REDSTONE_BLOCK).map(|d|d.stack.count as u32).sum::<u32>(),1);
    assert!(a.save_game(),"{}",a.error_message);
    assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(111));
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_REDSTONE_BLOCK).map(|d|d.stack.count as u32).sum::<u32>(),1);
    assert_eq!(a.world.get_block(p),AIR);assert_eq!(a.world.get_block(lamp),REDSTONE_LAMP_OFF);
    println!("REDSTONE_BLOCK_APP_OK craft=1 consumed=1 lamp_direct=1 indirect_off=1 mine_wood=1 drop_exact=1 reopens=2 v111=2");
}

#[cfg(feature="qa-redstone-block")]
#[test]
#[ignore="requires redstone_block_prepare_disposable_scene disposable source"]
fn redstone_block_prepared_scene_app_craft_mine_and_reopen(){
    use crate::{block::{REDSTONE_BLOCK,AIR,REDSTONE_LAMP_ON,REDSTONE_LAMP_OFF,CRAFTING_TABLE},
        item::{ITEM_REDSTONE,ITEM_REDSTONE_BLOCK,ITEM_WOODEN_PICKAXE}};
    let source_root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_REDSTONE_PREP_ROOT").unwrap());
    let source=crate::shell::list_worlds(&source_root.join("mundos")).into_iter().find(|e|e.slug=="qa-bloco-redstone").unwrap();
    let original=std::fs::read(&source.save_path).unwrap();
    let dir=std::env::temp_dir().join(format!("tc-rsb-prepared-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());let path=dir.join("mundo.dvxl");std::fs::write(&path,&original).unwrap();
    let entry=WorldEntry{dir,save_path:path.clone(),..source.clone()};
    let mut a=App::build(AudioEngine::silent_for_test);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    a.screen=ShellScreen::Playing;a.grabbed=true;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    let first=IVec3::new(8,150,8);let second=IVec3::new(18,150,8);
    let east=IVec3::new(1,0,0);let indirect=IVec3::new(-2,0,0);
    assert_eq!(a.world.get_block(first),REDSTONE_BLOCK);assert_eq!(a.world.get_block(first+east),REDSTONE_LAMP_ON);
    assert_eq!(a.world.get_block(first+indirect),REDSTONE_LAMP_OFF);assert_eq!(a.world.get_block(second),AIR);
    assert_eq!(a.held_stack().unwrap().item,ITEM_WOODEN_PICKAXE);
    let aim=|a:&mut App,target:Vec3|{let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    aim(&mut a,Vec3::new(8.5,150.5,8.5));
    a.mouse_left=true;
    for _ in 0..700{if a.world.get_block(first).is_air(){break;}a.break_tick(0.05);}
    a.mouse_left=false;assert_eq!(a.world.get_block(first),AIR);a.tick_scoped_redstone(0.05);
    assert_eq!(a.world.get_block(first+east),REDSTONE_LAMP_OFF);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_REDSTONE_BLOCK).map(|d|d.stack.count as u32).sum::<u32>(),1);
    assert!(a.save_game(),"{}",a.error_message);
    assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(111));
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_REDSTONE_BLOCK).map(|d|d.stack.count as u32).sum::<u32>(),1);
    // Crafting table in the actual prepared scene; use_right opens it.
    a.player=Player::new(Vec3::new(14.5,150.,13.5));a.grabbed=true;
    assert_eq!(a.world.get_block(IVec3::new(14,150,11)),CRAFTING_TABLE);
    aim(&mut a,Vec3::new(14.5,150.5,11.5));a.use_right(true);
    assert_eq!((a.craft_grid.width,a.craft_grid.height),(3,3));
    // Populate grid through the same inventory semantics as existing
    // App crafting regression: no extra dust created by fixture setup.
    let dust=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==ITEM_REDSTONE)).unwrap();
    let stack=a.survival.inventory.slots[dust].take().unwrap();assert_eq!(stack.count,9);
    a.craft_grid.cells.fill(Some(ItemStack::new(&a.items,ITEM_REDSTONE,1)));
    a.keys.insert(KeyCode::ShiftLeft);
    let rect=inventory_layout(a.aspect(),3,3).output;a.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);
    a.ui_click(false);assert_eq!(a.survival.inventory.count_item(ITEM_REDSTONE_BLOCK),1);assert!(a.craft_grid.cells.iter().all(Option::is_none));
    a.close_ui();a.keys.clear();a.grabbed=true;
    a.survival.inventory.selected=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==ITEM_REDSTONE_BLOCK)).unwrap();
    a.player=Player::new(Vec3::new(18.5,150.,10.5));aim(&mut a,Vec3::new(18.5,149.99,8.5));
    a.use_right(true);assert_eq!(a.world.get_block(second),REDSTONE_BLOCK);a.tick_scoped_redstone(0.05);
    assert_eq!(a.world.get_block(second+east),REDSTONE_LAMP_ON);assert_eq!(a.world.get_block(second+indirect),REDSTONE_LAMP_OFF);
    assert!(a.save_game(),"{}",a.error_message);
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
    assert_eq!(a.world.get_block(first),AIR);assert_eq!(a.world.get_block(second),REDSTONE_BLOCK);
    assert_eq!(a.world.get_block(second+east),REDSTONE_LAMP_ON);assert_eq!(a.world.get_block(second+indirect),REDSTONE_LAMP_OFF);
    assert_eq!(a.survival.inventory.count_item(ITEM_REDSTONE),0);assert_eq!(a.survival.inventory.count_item(ITEM_REDSTONE_BLOCK),0);
    assert_eq!(std::fs::read(&source.save_path).unwrap(),original);
    println!("REDSTONE_PREPARED_APP_OK mined=1 crafted=1 placed=1 direct=1 indirect_off=2 reopens=2 source_unchanged=1");
}

#[test]
fn lectern_java_recipe_real_app_output_and_debit(){
    use crate::item::{ITEM_WOOD_SLAB,ITEM_BOOKSHELF,ITEM_LECTERN};
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(28421);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
    a.survival.mode=GameMode::Survival;
    a.open_ui(3,3);a.keys.insert(KeyCode::ShiftLeft);
    let slab=Some(ITEM_WOOD_SLAB);let book=Some(ITEM_BOOKSHELF);
    let grid=[slab,slab,slab,None,book,None,None,slab,None];
    a.craft_grid.cells=grid.iter().map(|id|id.map(|i|ItemStack::new(&a.items,i,1))).collect();
    let rect=inventory_layout(a.aspect(),3,3).output;
    a.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);
    a.craft_grid.cells[8]=Some(ItemStack::new(&a.items,ITEM_WOOD_SLAB,1));
    let invalid=a.craft_grid.clone();
    a.ui_click(false);
    assert_eq!(a.craft_grid,invalid);assert_eq!(a.survival.inventory.count_item(ITEM_LECTERN),0);
    a.craft_grid.cells[8]=None;
    a.ui_click(false);
    assert_eq!(a.survival.inventory.count_item(ITEM_LECTERN),1);assert!(a.craft_grid.cells.iter().all(Option::is_none));
    assert!(a.drops.is_empty());a.ui_click(false);
    assert_eq!(a.survival.inventory.count_item(ITEM_LECTERN),1);
    println!("LECTERN_JAVA_APP_OK extra_refused=1 crafted=1 consumed=5 duplicate=0 drops=0");
}

#[cfg(feature="qa-regular-stone-slab")]
#[test]
fn regular_stone_slab_java_app_place_merge_mine_and_reopen(){
    use crate::{block::{STONE,AIR,STONE_SLAB_BOTTOM},item::ITEM_WOODEN_PICKAXE,
        regular_stone_slab::{ITEM,BOTTOM,TOP,DOUBLE}};
    let mut a=App::build(AudioEngine::silent_for_test);let seed=28443;
    a.base_seed=seed;a.world=World::new(seed);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
    a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    for x in 5..=15{for z in 5..=14{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=155{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    let p=IVec3::new(8,150,8);let q=IVec3::new(11,151,8);let old=IVec3::new(14,150,8);
    a.world.set_block_quiet(q+IVec3::new(0,1,0),STONE);
    a.world.set_block_quiet(old,STONE_SLAB_BOTTOM);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM,4));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,ITEM_WOODEN_PICKAXE,1));
    a.survival.inventory.selected=0;
    let aim=|a:&mut App,at:Vec3|{let d=at-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    a.player=Player::new(Vec3::new(8.5,150.,10.5));
    aim(&mut a,Vec3::new(8.5,149.99,8.5));a.use_right(true);
    assert_eq!(a.world.get_block(p),BOTTOM);assert_eq!(a.survival.inventory.count_item(ITEM),3);
    aim(&mut a,Vec3::new(8.5,150.49,8.5));a.use_right(true);
    assert_eq!(a.world.get_block(p),DOUBLE);assert_eq!(a.survival.inventory.count_item(ITEM),2);
    a.player=Player::new(Vec3::new(11.5,150.,10.5));
    aim(&mut a,Vec3::new(11.5,152.01,8.5));a.use_right(true);
    assert_eq!(a.world.get_block(q),TOP);assert_eq!(a.survival.inventory.count_item(ITEM),1);
    a.player=Player::new(Vec3::new(14.5,150.,10.5));
    aim(&mut a,Vec3::new(14.5,150.49,8.5));a.use_right(true);
    assert_eq!(a.world.get_block(old),STONE_SLAB_BOTTOM);assert_eq!(a.world.get_block(old+IVec3::new(0,1,0)),BOTTOM);
    assert_eq!(a.survival.inventory.count_item(ITEM),0);
    let dir=std::env::temp_dir().join(format!("tc-regular-slab-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&dir).unwrap();let _clean=Clean(dir.clone());let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA".into(),slug:"qa-regular-slab".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(115));
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    assert_eq!(a.world.get_block(p),DOUBLE);assert_eq!(a.world.get_block(q),TOP);
    assert_eq!(a.world.get_block(old),STONE_SLAB_BOTTOM);assert_eq!(a.world.get_block(old+IVec3::new(0,1,0)),BOTTOM);
    a.player=Player::new(Vec3::new(8.5,150.,10.5));a.survival.inventory.selected=1;
    aim(&mut a,Vec3::new(8.5,150.5,8.5));a.grabbed=true;a.mouse_left=true;
    for _ in 0..700{if a.world.get_block(p).is_air(){break;}a.break_tick(0.05);}
    a.mouse_left=false;assert_eq!(a.world.get_block(p),AIR);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM).map(|d|d.stack.count as u32).sum::<u32>(),2);
    assert!(a.save_game(),"{}",a.error_message);
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
    assert_eq!(a.world.get_block(q),TOP);assert_eq!(a.world.get_block(old),STONE_SLAB_BOTTOM);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM).map(|d|d.stack.count as u32).sum::<u32>(),2);
    println!("REGULAR_SLAB_APP_OK bottom=1 double=1 top=1 cross_no_merge=1 consumed=4 drop=2 reopens=2 v115=1");
}

#[cfg(all(feature="qa-regular-stone-slab",feature="qa-redstone-block"))]
#[test]
#[ignore="requires regular_stone_slab_prepare_runtime_scene disposable source"]
fn regular_stone_slab_prepared_app_both_recipes_merge_mine_and_reopen(){
    use crate::{block::{AIR,WATER,CRAFTING_TABLE,STONE_SLAB_BOTTOM,REDSTONE_BLOCK},
        item::{ITEM_STONE,ITEM_SMOOTH_STONE,ITEM_STONE_SLAB,ITEM_WOODEN_PICKAXE,ITEM_REDSTONE_BLOCK},
        regular_stone_slab::{ITEM,BOTTOM,TOP,DOUBLE}};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_REGULAR_SLAB_PREP_ROOT").unwrap());
    let source=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-lajes-pedra").unwrap();
    let paths=[source.save_path.clone(),source.dir.join("meta.cfg"),root.join("qa-regular-slab-root.txt"),root.join("qa-lajes-redstone-probe.dvxl")];
    let data=paths.each_ref().map(|p|std::fs::read(p).unwrap());let hashes=data.each_ref().map(|b|crate::updater::sha256_hex(b));
    let dir=std::env::temp_dir().join(format!("tc-slab-prepared-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());let path=dir.join("mundo.dvxl");std::fs::write(&path,&data[0]).unwrap();
    let entry=WorldEntry{dir:dir.clone(),save_path:path.clone(),..source.clone()};
    let mut a=App::build(AudioEngine::silent_for_test);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    a.screen=ShellScreen::Playing;a.grabbed=true;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    let at=|x|IVec3::new(x,150,8);let aim=|a:&mut App,target:Vec3|{let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    for (x,id) in [(8,BOTTOM),(9,TOP),(10,DOUBLE),(11,STONE_SLAB_BOTTOM),(14,CRAFTING_TABLE)]{assert_eq!(a.world.get_block(at(x)),id);}
    assert_eq!(a.survival.inventory.count_item(ITEM),2);assert_eq!(a.survival.inventory.count_item(ITEM_STONE),3);assert_eq!(a.survival.inventory.count_item(ITEM_SMOOTH_STONE),3);
    a.player=Player::new(Vec3::new(14.5,150.,10.5));a.grabbed=true;aim(&mut a,Vec3::new(14.5,150.5,8.5));a.use_right(true);
    assert_eq!((a.craft_grid.width,a.craft_grid.height),(3,3));
    let rect=inventory_layout(a.aspect(),3,3).output;
    for (input,output,expected) in [(ITEM_STONE,ITEM,8),(ITEM_SMOOTH_STONE,ITEM_STONE_SLAB,6)]{
        let slot=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==input)).unwrap();
        let stack=a.survival.inventory.slots[slot].take().unwrap();assert_eq!(stack.count,3);
        for i in 0..3{a.craft_grid.cells[i]=Some(ItemStack::new(&a.items,input,1));}
        a.keys.insert(KeyCode::ShiftLeft);a.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);a.ui_click(false);a.keys.clear();
        assert_eq!(a.survival.inventory.count_item(output),expected);assert_eq!(a.survival.inventory.count_item(input),0);
        assert!(a.craft_grid.cells.iter().all(Option::is_none));
    }
    a.close_ui();a.grabbed=true;a.survival.inventory.selected=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==ITEM)).unwrap();
    a.player=Player::new(Vec3::new(8.5,150.,10.5));aim(&mut a,Vec3::new(8.5,150.49,8.5));a.use_right(true);
    assert_eq!(a.world.get_block(at(8)),DOUBLE);assert_eq!(a.survival.inventory.count_item(ITEM),7);
    // Scratch-only water refusal: no new fluid rendering/waterlogging
    // behavior and no edit to the prepared dry scene itself.
    a.world.set_block_quiet(at(18),WATER);a.player=Player::new(Vec3::new(18.5,150.,10.5));
    aim(&mut a,Vec3::new(18.5,149.99,8.5));a.use_right(true);
    assert_eq!(a.world.get_block(at(18)),WATER);assert_eq!(a.survival.inventory.count_item(ITEM),7);
    a.world.set_block_quiet(at(18),AIR);
    a.survival.inventory.selected=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==ITEM_WOODEN_PICKAXE)).unwrap();
    a.player=Player::new(Vec3::new(10.5,150.,10.5));aim(&mut a,Vec3::new(10.5,150.5,8.5));a.grabbed=true;a.mouse_left=true;
    for _ in 0..700{if a.world.get_block(at(10)).is_air(){break;}a.break_tick(0.05);}
    a.mouse_left=false;assert_eq!(a.world.get_block(at(10)),AIR);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM).map(|d|d.stack.count as u32).sum::<u32>(),2);
    for _ in 0..2{
        assert!(a.save_game(),"{}",a.error_message);
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(115));
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        for (x,id) in [(8,DOUBLE),(9,TOP),(10,AIR),(11,STONE_SLAB_BOTTOM),(18,AIR)]{assert_eq!(a.world.get_block(at(x)),id);}
        assert_eq!(a.survival.inventory.count_item(ITEM),7);assert_eq!(a.survival.inventory.count_item(ITEM_STONE_SLAB),6);
        assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM).map(|d|d.stack.count as u32).sum::<u32>(),2);
    }
    // Second scratch copy of the exact coexistence probe; preserve V111
    // and V115 through the actual App save and real load entry too.
    let mixed=dir.join("mixed.dvxl");std::fs::write(&mixed,&data[3]).unwrap();
    let mixed_entry=WorldEntry{save_path:mixed.clone(),..entry};
    a.load_save_in_preview_scope(&mixed,None).unwrap();a.current_world=Some(mixed_entry.clone());a.eco=None;
    assert_eq!(a.world.get_block(at(13)),REDSTONE_BLOCK);assert_eq!(a.world.get_block(at(10)),DOUBLE);
    assert_eq!(a.survival.inventory.count_item(ITEM_REDSTONE_BLOCK),2);
    assert!(a.save_game(),"{}",a.error_message);
    let bytes=std::fs::read(&mixed).unwrap();assert_eq!(save::save_version_of(&bytes),Some(115));
    assert_eq!(u32::from_le_bytes(bytes[bytes.len()-12..bytes.len()-8].try_into().unwrap()),111);
    a.load_save_in_preview_scope(&mixed,None).unwrap();a.current_world=Some(mixed_entry);a.eco=None;
    assert_eq!(a.world.get_block(at(13)),REDSTONE_BLOCK);assert_eq!(a.world.get_block(at(10)),DOUBLE);assert_eq!(a.survival.inventory.count_item(ITEM_REDSTONE_BLOCK),2);
    for ((p,b),h) in paths.iter().zip(data.iter()).zip(hashes.iter()){
        let read=std::fs::read(p).unwrap();assert_eq!(&read,b);assert_eq!(&crate::updater::sha256_hex(&read),h);
    }
    println!("REGULAR_SLAB_PREPARED_APP_OK recipes=2 regular=6 smooth=6 merged=1 water_refused=1 mined=2 reopens=3 mixed_v111=1 source_hashes=4");
}
