//! Acesso curto para a validação visual do navio gerado pelo menu.
//! Este módulo só existe no executável da prévia.
use super::*;
use crate::end_city_scene::ship_progression::ship_cabin_pose;
use crate::physics::aabb_collides;

impl App {
    pub(super) fn qa_end_native_key(&mut self) {
        let root = std::env::var_os(shell_ui::NATIVE_CITY_QA_ROOT_ENV);
        if let Some(root) = root.as_deref().map(Path::new) {
            if let Err(err) = self.qa_end_native_arrive(root) {
                self.show_error("TESTE DO NAVIO", err.into(), ShellScreen::Paused);
            }
        }
    }

    fn qa_end_native_arrive(&mut self, root: &Path) -> Result<(), &'static str> {
        if self.ui_open || !self.survival.mode.is_creative() { return Ok(()); }
        let entry = self.current_world.as_ref().ok_or("Crie um mundo novo no Criativo.")?;
        let worlds = entry.dir.parent().ok_or("Pasta de testes inválida.")?;
        if !shell_ui::native_city_qa_scope(worlds, root) {
            return Ok(());
        }
        let profile = self.city_profile.as_ref()
            .filter(|s| s.is_native() && s.matches_save_path(&entry.save_path))
            .ok_or("Este mundo ficou com o baú antigo. Crie outro com a seed indicada pelo lançador.")?;
        let plan = profile.plan();
        match self.world.dimension {
            Dimension::Overworld => self.travel_through_final_portal(),
            Dimension::Final => {},
            Dimension::Infernal => return Err("Volte ao mundo normal antes de testar o navio."),
        }
        let markers: Vec<_> = plan.marker_chunks().collect();
        for at in &markers { self.world.ensure_chunk(*at); }
        let frame = self.world.item_frames().iter().copied().find(|f| f.is_supported(&self.world))
            .ok_or("A moldura do navio está ausente ou sem suporte.")?;
        let chunk = ChunkPos::from_world(frame.at.x, frame.at.z);
        for z in -1..=1 {
            for x in -1..=1 {
                self.world.ensure_chunk(ChunkPos::new(chunk.x+x,chunk.z+z));
            }
        }
        let center = frame.center();
        let mut feet = Vec::new();
        for dz in -12..=12 {
            for dx in -12..=12 {
                for dy in -12..=4 {
                    let p = Vec3::new(
                        frame.at.x as f32+0.5+dx as f32*0.25,
                        frame.at.y as f32+dy as f32*0.25,
                        frame.at.z as f32+0.5+dz as f32*0.25,
                    );
                    let pl = Player::new(p);
                    if (pl.eye()-center).length() > 2.95 || (pl.eye()-center).dot(frame.normal()) < 0.2 {
                        continue;
                    }
                    let below = Player::new(p-Vec3::new(0.,0.10,0.));
                    if !aabb_collides(&self.world,pl.aabb()) && aabb_collides(&self.world,below.aabb()) {
                        feet.push(p);
                    }
                }
            }
        }
        // Busca primeiro os pontos próximos, sem tocar as células
        // da cidade nem criar outra moldura ou recompensa.
        feet.sort_by(|a,b|(*b-center).length().total_cmp(&(*a-center).length()));
        let pose = ship_cabin_pose(&self.world,frame,&feet).ok_or("Não encontrei um ponto seguro na cabine.")?;
        self.player.pos=pose.pos;
        self.player.vel=Vec3::ZERO;
        self.player.yaw=pose.yaw;
        self.player.pitch=pose.pitch;
        self.fall_peak_y=pose.pos.y;
        self.reset_streaming_around_player();
        println!("END_NATIVE_PREVIEW_ARRIVAL");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use std::{fs,path::PathBuf};

    #[test]
    #[ignore = "precisa da cópia temporária da prévia geral"]
    fn previa_geral_troca_de_mundo_no_mesmo_app_sem_vazar_sessoes() {
        let root = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_ROOT").unwrap());
        let worlds = root.join("mundos");
        let entries = crate::shell::list_worlds(&worlds);
        let has_trail = std::env::var_os("TECHCRAFT_TEST_END_TRAIL_ROOT").as_deref() == Some(root.as_os_str());
        let has_pair = std::env::var_os("TECHCRAFT_TEST_SPRING_PAIR_ROOT").as_deref() == Some(root.as_os_str());
        let has_cat = cfg!(feature = "qa-cat-arena") &&
            std::env::var_os("TECHCRAFT_TEST_GENERAL_CAT_ROOT").as_deref() == Some(root.as_os_str());
        let has_cave = std::env::var_os("TECHCRAFT_TEST_DEEP_CAVE_WORLD").as_deref() == Some(root.as_os_str());
        let has_stations = std::env::var_os("TECHCRAFT_TEST_STATION_ROOM").as_deref() == Some(root.as_os_str());
        let mut expected = vec!["qa-arvores-na-neve", "qa-nascente-subterranea", "qa-navio-do-end",
            "qa-phantom-relogio", "qa-texturas-no-criativo", "qa-texturas-no-mundo"];
        for (enabled, slug) in [(has_trail, "qa-travessia-do-end"), (has_pair, "qa-duas-nascentes"),
            (has_cat, "qa-gato"), (has_cave, "qa-caverna-profunda"),
            (has_stations, "qa-recipientes-e-bigorna")] {
            if enabled { expected.push(slug); }
        }
        expected.sort_unstable();
        let mut actual: Vec<_> = entries.iter().map(|entry| entry.slug.as_str()).collect();
        actual.sort_unstable();
        assert_eq!(actual, expected, "o pacote precisa trazer exatamente os mundos contratados");
        let entry = |slug: &str| entries.iter().find(|e| e.slug == slug).unwrap().clone();
        let mut app = App::build(AudioEngine::silent_for_test);
        let survival = entry("qa-texturas-no-mundo");
        let original = fs::read(&survival.save_path).unwrap();

        app.load_save_with_phantom_scope(&survival.save_path, Some(&root), None, Some(&root), true).unwrap();
        assert_eq!(app.survival.mode, GameMode::Survival);
        assert!(app.city_profile.is_none() && app.phantom_clock_trial.is_none());
        let book = app.survival.inventory.slots[35].unwrap();
        assert_eq!(book.item, crate::item::ITEM_ENCHANTED_BOOK);
        assert_eq!(book.enchants.level(crate::enchant::Enchantment::Sharpness), 2);
        assert_eq!(app.survival.inventory.slots[30].unwrap().item, crate::item::ITEM_IRON_HELMET);

        let phantom = entry("qa-phantom-relogio");
        app.phantom_timing_opt_in = true;
        app.load_save_with_phantom_profile(&phantom.save_path, Some(&root), None, Some(&root), true, true).unwrap();
        app.current_world = Some(phantom.clone());
        assert!(app.phantom_clock_trial.is_none() && app.city_profile.is_none());
        let group = app.phantom_qa.as_ref().expect("bando da prévia");
        let size = group.len();
        assert!((2..=3).contains(&size));
        assert!(group.is_natural());
        assert!(app.day.time_of_day >= 0.65);
        let center = group.visible_flights(&app.world).next().unwrap().center;
        app.player.pos = center - Vec3::new(0., 1.62, 1.5);
        app.player.yaw = std::f32::consts::PI;
        app.player.pitch = 0.;
        for _ in 0..8 {
            app.attack_cooldown = 0.;
            assert!(app.attack_phantom_qa(app.player.eye(), app.player.look_dir()));
            if app.phantom_qa.as_ref().map_or(0, |e| e.len()) < size { break; }
        }
        assert_eq!(app.phantom_qa.as_ref().unwrap().len(),size-1);
        assert!(app.save_game());
        app.load_save_with_phantom_profile(&phantom.save_path, Some(&root), None, Some(&root), true, true).unwrap();
        assert_eq!(app.phantom_qa.as_ref().unwrap().len(),size-1);
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == crate::item::ITEM_PHANTOM_MEMBRANE).count(),1);
        assert_eq!(app.orbs.iter().map(|orb| orb.amount).sum::<u32>(),5);
        println!("GENERAL_PHANTOM_NATURAL_OK");
        if has_cave {
            let cave = entry("qa-caverna-profunda");
            let bytes = fs::read(&cave.save_path).unwrap();
            app.load_save_with_phantom_scope(&cave.save_path, Some(&root), None, Some(&root), true).unwrap();
            assert_eq!(app.world.dimension, Dimension::Overworld);
            assert_eq!(app.world.seed, 7);
            assert_eq!(app.survival.mode, GameMode::Survival);
            assert_eq!(app.player.pos, Vec3::new(-45.5, 26., 18.5));
            assert_eq!(app.fall_peak_y, app.player.pos.y);
            assert!(app.phantom_qa.is_none() && app.phantom_timing.is_none() && app.city_profile.is_none());
            assert!(app.drops.is_empty() && app.orbs.is_empty());
            let torch = app.held_stack().unwrap();
            assert_eq!((torch.item, torch.count), (crate::item::ITEM_TORCH, 64));
            assert_eq!(fs::read(&cave.save_path).unwrap(), bytes);
            println!("GENERAL_DEEP_CAVE_SESSION_OK seed=7 y=-38");
        }
        if has_stations {
            let stations = entry("qa-recipientes-e-bigorna");
            let original_stations = fs::read(&stations.save_path).unwrap();
            app.load_save_with_phantom_scope(&stations.save_path, Some(&root), None, Some(&root), true).unwrap();
            assert_eq!(app.world.dimension, Dimension::Overworld);
            assert_eq!(app.world.seed, 42081);
            assert_eq!(app.survival.mode, GameMode::Survival);
            assert!(app.phantom_qa.is_none() && app.city_profile.is_none());
            assert!(app.drops.is_empty() && app.orbs.is_empty());
            assert_eq!(fs::read(&stations.save_path).unwrap(), original_stations);
            println!("GENERAL_STATIONS_SESSION_OK");
        }
        let ship = entry("qa-navio-do-end");
        app.load_save_with_phantom_scope(&ship.save_path, Some(&root), None, Some(&root), true).unwrap();
        app.current_world = Some(ship.clone());
        assert!(app.phantom_clock_trial.is_none() && app.phantom_qa.is_none());
        assert_eq!(app.attack_cooldown,0.0);
        app.qa_end_native_arrive(&root).unwrap();
        assert_eq!(app.world.dimension, Dimension::Final);
        assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_ELYTRA).count(), 1);
        assert!(app.save_game());
        app.load_save_with_phantom_scope(&ship.save_path, Some(&root), None, Some(&root), true).unwrap();
        assert_eq!(app.world.item_frames()[0].state, crate::item_frame::FrameState::Empty);
        app.load_save_with_phantom_scope(&entry("qa-texturas-no-criativo").save_path, Some(&root), None, Some(&root), true).unwrap();
        assert!(app.city_profile.is_none() && app.phantom_qa.is_none());
        assert_eq!(app.world.dimension, Dimension::Overworld);
        assert_eq!(fs::read(&survival.save_path).unwrap(), original);
        assert!(app.survival.mode.is_creative());
        app.open_ui(2,2);
        use crate::hud::CreativeTab::{Building, Combat, Food, Search};
        let catalog=creative_layout(app.aspect());
        let center=|r:(f32,f32,f32,f32)|((r.0+r.2)*0.5,(r.1+r.3)*0.5);
        for (tab, expected) in [(Food,crate::item::ITEM_BREAD),(Combat,crate::item::ITEM_DIAMOND_SWORD)] {
            app.mouse_ndc=center(tab.rect(catalog.panel));
            app.ui_click(false);
            assert_eq!(app.creative_tab,tab);
            assert!(app.creative_filtered().contains(&CreativeOffer::Item(expected)));
        }
        app.mouse_ndc=center(Search.rect(catalog.panel));
        app.ui_click(false);
        assert!(app.creative_search_focused);
        app.creative_search="Afiação IV".into();
        app.mouse_ndc=center(catalog.catalog[0]);
        app.ui_click(false);
        let book=app.cursor_stack.unwrap();
        assert_eq!(book.item,crate::item::ITEM_ENCHANTED_BOOK);
        assert_eq!(book.enchants.level(crate::enchant::Enchantment::Sharpness),4);
        app.mouse_ndc=center(crate::hud::creative_personal_tab(&catalog));
        app.ui_click(false);
        assert!(app.creative_personal);
        let personal=app.creative_personal_layout();
        assert_eq!(app.cursor_stack,Some(book));
        let helmet=ItemStack::new(&app.items,crate::item::ITEM_IRON_HELMET,1);
        app.cursor_stack=Some(helmet);
        app.mouse_ndc=center(personal.items.equipment.unwrap()[0]);
        app.ui_click(false);
        assert_eq!(app.survival.armor[0],Some(helmet));
        app.mouse_ndc=center(Building.rect(personal.items.panel));
        app.ui_click(false);
        assert!(!app.creative_personal);
        assert_eq!(app.creative_tab,Building);
        app.close_ui();
        println!("GENERAL_CREATIVE_TABS_OK");

        let snow = entry("qa-arvores-na-neve");
        app.load_save_with_phantom_scope(&snow.save_path, Some(&root), None, Some(&root), true).unwrap();
        assert!(app.city_profile.is_none() && app.phantom_qa.is_none());
        assert!(app.survival.mode.is_creative());
        let y = crate::generation::terrain_height(0, -107, -2319);
        app.world.ensure_chunk(crate::chunk::ChunkPos::from_world(-107,-2319));
        assert_eq!(app.world.get_block(IVec3::new(-107,y+1,-2319)), crate::block::SPRUCE_LOG);
        println!("GENERAL_SNOW_TREES_OK");

        if has_pair {
            // Troca de cenário no mesmo App: a dupla não herda perfil
            // do End, entidade do phantom nem inventário do Criativo.
            let pair = entry("qa-duas-nascentes");
            let saved = fs::read(&pair.save_path).unwrap();
            app.load_save_with_phantom_scope(&pair.save_path, Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.world.seed,23);
            assert_eq!(app.player.pos,Vec3::new(17.5,26.,115.5));
            assert_eq!(app.world.get_block(IVec3::new(14,37,113)),crate::block::WATER);
            assert_eq!(app.world.get_block(IVec3::new(14,37,116)),crate::block::WATER);
            assert!(app.city_profile.is_none() && app.phantom_qa.is_none() && app.phantom_timing.is_none());
            assert_eq!(fs::read(&pair.save_path).unwrap(),saved);
            println!("GENERAL_PAIR_SESSION_OK seed=23");
        }

        // O arquivo que passou pelo lançador também é decodificado de verdade.
        let jar=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_JAVA").unwrap());
        let pack=crate::texpack::load_from_path(&jar).unwrap();
        use crate::texture::{generate_atlas,variant_tile,TILE_SIZE,TILE_GRASS_TOP,TILE_STONE,TILE_LEAVES};
        let mut atlas=generate_atlas();
        crate::texpack::apply_pack_to_atlas(&pack,&mut atlas);
        let bytes=(TILE_SIZE*TILE_SIZE*4) as usize;
        let layer=|id:u16| &atlas[usize::from(id)*bytes..(usize::from(id)+1)*bytes];
        for tile in [TILE_GRASS_TOP,TILE_STONE,TILE_LEAVES] {
            for hash in 1..=3 {
                assert_eq!(layer(tile),layer(variant_tile(tile,hash)));
            }
        }
        assert_eq!(&layer(TILE_STONE)[..4],&[111,117,126,255]);
        assert_ne!(layer(TILE_GRASS_TOP),layer(TILE_LEAVES));
        println!("GENERAL_TEXTURES_CREATIVE_OK");
        // Uma seed igual não faz um mundo novo herdar o encontro.
        app.load_save_with_phantom_profile(&phantom.save_path,Some(&root),None,Some(&root),true,true).unwrap();
        assert!(app.phantom_qa.is_some());
        app.new_game(crate::phantom_arena::CLOCK_SEED,GameMode::Survival,(8,209,12));
        assert!(app.phantom_qa.is_none() && app.phantom_timing.is_none());
        assert!(app.drops.is_empty() && app.orbs.is_empty());
        println!("GENERAL_SESSION_OK");
    }

    #[test]
    #[ignore = "precisa da pasta descartável do preparador da travessia"]
    fn cenario_travessia_abre_na_saida_real_e_preserva_posicao() {
        use crate::endgame::EndGatewayPair;
        let root = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_TRAIL_ROOT").unwrap());
        let worlds = root.join("mundos");
        let entry = crate::shell::list_worlds(&worlds).into_iter()
            .find(|e| e.slug == "qa-travessia-do-end").unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.load_save_in_preview_scope(&entry.save_path, Some(&root)).unwrap();
        app.current_world = Some(entry.clone());
        assert!(app.city_profile.as_ref().unwrap().plan().ship_rewards_only());
        assert_eq!(app.world.dimension, Dimension::Final);
        assert_eq!(app.survival.mode, GameMode::Survival);
        assert!(!app.player.flying);
        assert!(app.endgame.boss_defeated && app.endgame.exit_portal_built);
        assert!(app.endgame.boss.is_none());
        let arrival = app.player.pos;
        assert_eq!(arrival.block_pos(), IVec3::new(-45, 164, 166));
        assert!(!crate::physics::aabb_collides(&app.world, app.player.aabb()));
        assert_eq!(app.world.get_block(arrival.block_pos() + IVec3::new(0, -1, 0)), crate::block::VOID_STONE);
        let pair = EndGatewayPair::for_seed(app.world.seed);
        assert_eq!(app.world.get_block(pair.outer), crate::block::END_GATEWAY);
        assert!(app.save_game());
        app.load_save_in_preview_scope(&entry.save_path, Some(&root)).unwrap();
        assert_eq!(app.player.pos, arrival);
        let plan = app.city_profile.as_ref().unwrap().plan();
        for chunk in plan.marker_chunks() {
            app.world.ensure_chunk(chunk);
        }
        assert_eq!(app.world.item_frames().len(), 1);
        assert_eq!(app.world.item_frames()[0].state, crate::item_frame::FrameState::Elytra);
        println!("END_TRAIL_QA_APP_OK seed=6");
    }

    #[test]
    #[ignore = "precisa de TECHCRAFT_TEST_END_FIXTURE sintética"]
    fn perola_caminhada_e_reabertura_do_navio_sem_f7() {
        use crate::end_city::load_baked_catalog;
        use crate::end_city_scene::ship_progression::{
            verify_reachable_new_world_ship, walk_after_gateway, GatewayWalk,
        };
        use crate::endgame::EndGatewayPair;
        use crate::item_frame::FrameState;

        struct Tmp(PathBuf);
        impl Drop for Tmp {
            fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
        }

        let jar = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").unwrap());
        let catalog = load_baked_catalog(&jar).unwrap();
        let seed = 6;
        let (proof, _) = verify_reachable_new_world_ship(seed, &catalog).unwrap();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("tc-end-trilha-{}-{stamp}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let dir = Tmp(dir);
        let root = dir.0.join(shell_ui::NATIVE_CITY_QA_DIR);
        let worlds = root.join(shell_ui::WORLDS_DIR);
        fs::create_dir_all(&worlds).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        assert!(app.create_world_from_menu(&worlds, "QA Travessia End", seed,
            GameMode::Survival, Some(&root), Some(&jar), false).unwrap());
        let entry = app.current_world.clone().unwrap();
        let saved_plan = app.city_profile.as_ref().unwrap().plan().to_persisted_bytes().unwrap();
        assert_eq!(saved_plan, proof.plan().to_persisted_bytes().unwrap());
        app.travel_through_final_portal();
        assert_eq!(app.world.dimension, Dimension::Final);
        app.settings.difficulty = crate::shell::Difficulty::Peaceful;

        // O cenário começa depois do dragão, com um apoio temporário
        // antes da abertura. O outro lado não ganha ponte nem plataforma.
        app.on_dragon_death(app.player.pos);
        let pair = EndGatewayPair::for_seed(app.world.seed);
        assert_eq!(app.world.get_block(pair.inner), crate::block::END_GATEWAY);
        let foot = pair.inner + IVec3::new(-3, -1, 0);
        app.world.ensure_chunk(ChunkPos::from_world(foot.x, foot.z));
        app.world.set_block_quiet(foot + IVec3::new(0, -1, 0), crate::block::STONE);
        app.player = Player::new(Vec3::new(foot.x as f32 + 0.5, foot.y as f32, foot.z as f32 + 0.5));
        app.player.yaw = -std::f32::consts::FRAC_PI_2;
        app.player.pitch = -0.07;
        app.fall_peak_y = app.player.pos.y;
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_ENDER_PEARL, 2));
        app.use_right(true);
        assert_eq!(app.endgame.projectiles.len(), 1);
        for _ in 0..5 {
            app.update(0.05);
            if app.endgame.projectiles.is_empty() { break; }
        }
        assert!(app.endgame.projectiles.is_empty());
        assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL), 1);
        assert_eq!(app.world.get_block(pair.outer), crate::block::END_GATEWAY);
        let arrival = app.player.pos;
        assert_eq!(arrival.block_pos(), IVec3::new(-45, 164, 166));
        assert!(app.save_game());
        app.load_save_in_preview_scope(&entry.save_path, Some(&root)).unwrap();
        assert_eq!(app.player.pos, arrival);
        assert_eq!(app.world.get_block(pair.outer), crate::block::END_GATEWAY);

        let plan = app.city_profile.as_ref().unwrap().plan();
        for at in plan.marker_chunks() {
            app.world.ensure_chunk(at);
        }
        let frame = app.world.item_frames()[0];
        assert_eq!(frame.state, FrameState::Elytra);
        let (report, pose) = walk_after_gateway(&mut app.world, &proof, arrival, frame).unwrap();
        let GatewayWalk::Proven { approach_steps, cabin_steps, ticks, .. } = report
            else { panic!("sem caminho da chegada real: {report:?}") };
        assert!(approach_steps > 0 && cabin_steps > 0);
        assert_eq!(app.player.pos, arrival, "sonda não deve mover a sessão");
        // A física de passos chegou a esta pose, sem voo ou atalho.
        app.player = pose.unwrap();
        assert!(app.attack_ship_frame(app.player.eye(), app.player.look_dir()));
        assert_eq!(app.world.item_frames()[0].state, FrameState::Empty);
        app.attack_cooldown = 0.;
        assert!(app.attack_ship_frame(app.player.eye(), app.player.look_dir()));
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_ELYTRA).count(), 1);
        assert!(app.save_game());
        app.load_save_in_preview_scope(&entry.save_path, Some(&root)).unwrap();
        assert_eq!(app.world.item_frames()[0].state, FrameState::Empty);
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_ELYTRA).count(), 1);
        println!("END_APP_GATEWAY_WALK_OK seed={seed} approach={approach_steps} cabin={cabin_steps} ticks={ticks}");

        // A recompensa precisa chegar à mochila pelo próprio update do
        // jogo. Não insira o item por teste nem remova o drop manualmente.
        assert_eq!(app.survival.inventory.count_item(ITEM_ELYTRA), 0);
        let mut collect_ticks = 0;
        for tick in 1..=30 {
            app.update(0.05);
            if app.survival.inventory.count_item(ITEM_ELYTRA) == 1 {
                collect_ticks = tick;
                break;
            }
        }
        assert!(collect_ticks > 0, "drop não recolhido da pose alcançada a pé");
        assert!(app.drops.iter().all(|drop| drop.stack.item != ITEM_ELYTRA));

        // Simule a última laje de uma ponte do jogador como na ida. A
        // sonda não prova que haja escada pronta até o portal suspenso.
        let foot = pair.outer + IVec3::new(-3, -1, 0);
        let support = foot + IVec3::new(0, -1, 0);
        app.world.ensure_chunk(ChunkPos::from_world(foot.x, foot.z));
        assert_eq!(app.world.get_block(support), crate::block::AIR);
        app.world.set_block_quiet(support, crate::block::STONE);
        app.player = Player::new(Vec3::new(foot.x as f32 + 0.5, foot.y as f32, foot.z as f32 + 0.5));
        app.player.yaw = -std::f32::consts::FRAC_PI_2;
        app.player.pitch = -0.07;
        app.fall_peak_y = app.player.pos.y;
        assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL), 1);
        assert_eq!(app.endgame.gateway_cooldown, 0.);
        let health = app.survival.health;
        app.use_right(true);
        assert_eq!(app.endgame.projectiles.len(), 1);
        let mut return_ticks = 0;
        for tick in 1..=5 {
            app.update(0.05);
            if app.endgame.projectiles.is_empty() {
                return_ticks = tick;
                break;
            }
        }
        assert!(return_ticks > 0);
        assert_eq!(app.world.dimension, Dimension::Final);
        assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL), 0);
        let returned = app.player.pos.block_pos();
        assert!((returned.x - pair.inner_landing.x).abs() <= 5);
        assert!((returned.z - pair.inner_landing.z).abs() <= 5);
        assert_eq!(app.world.get_block(returned + IVec3::new(0, -1, 0)), crate::block::VOID_STONE);
        assert!(!crate::physics::aabb_collides(&app.world, app.player.aabb()));
        assert_eq!(app.survival.health, health);

        // Só o último passo no portal central é simulado, não todo o
        // percurso entre o portal de volta e o centro da ilha.
        app.world.ensure_chunk(ChunkPos::new(0, 0));
        app.world.ensure_chunk(ChunkPos::new(0, -1));
        app.player = Player::new(Vec3::new(1.5, 161., -1.08));
        app.player.yaw = std::f32::consts::PI;
        app.fall_peak_y = app.player.pos.y;
        assert!(!player_in_final_portal(&app.world, app.player.pos));
        assert!(!app.portal_travel.needs_exit);
        app.keys.insert(KeyCode::KeyW);
        app.update(0.05);
        app.keys.clear();
        assert_eq!(app.world.dimension, Dimension::Overworld);
        assert_eq!(app.player.pos, app.spawn);
        assert_eq!(app.survival.inventory.count_item(ITEM_ELYTRA), 1);
        assert!(app.save_game());
        app.load_save_in_preview_scope(&entry.save_path, Some(&root)).unwrap();
        assert_eq!(app.world.dimension, Dimension::Overworld);
        assert_eq!(app.survival.inventory.count_item(ITEM_ELYTRA), 1);
        let markers: Vec<_> = app.city_profile.as_ref().unwrap().plan().marker_chunks().collect();
        let end = app.inactive_mut(Dimension::Final);
        for chunk in markers {
            end.world.ensure_chunk(chunk);
        }
        end.world.ensure_chunk(ChunkPos::from_world(pair.outer.x, pair.outer.z));
        assert_eq!(end.world.item_frames().len(), 1);
        assert_eq!(end.world.item_frames()[0].state, FrameState::Empty);
        assert!(end.drops.iter().all(|drop| drop.stack.item != ITEM_ELYTRA));
        assert_eq!(end.world.get_block(pair.outer), crate::block::END_GATEWAY);
        assert!(end.endgame.boss_defeated && end.endgame.exit_portal_built);
        println!("END_APP_RETURN_AND_SAVE_OK seed={seed} collect_ticks={collect_ticks} return_ticks={return_ticks} elytra=1");
    }

    #[test]
    #[ignore = "precisa de TECHCRAFT_TEST_END_FIXTURE sintética"]
    fn atalho_da_previa_usa_cabine_segura_sem_aceitar_mundo_legado() {
        let jar = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").unwrap());
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir=std::env::temp_dir().join(format!("tc-end-short-{}-{stamp}",std::process::id()));
        let root=dir.join(shell_ui::NATIVE_CITY_QA_DIR);
        let worlds=root.join(shell_ui::WORLDS_DIR);
        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(app.create_world_from_menu(&worlds,"Legado",81,GameMode::Creative,Some(&root),None,false).unwrap());
        assert!(app.qa_end_native_arrive(&root).is_err());
        assert_eq!(app.world.dimension,Dimension::Overworld);
        assert!(app.create_world_from_menu(&worlds,"Novo",81,GameMode::Creative,Some(&root),Some(&jar),false).unwrap());
        app.qa_end_native_arrive(&dir).unwrap();
        assert_eq!(app.world.dimension,Dimension::Overworld);
        app.qa_end_native_arrive(&root).unwrap();
        assert_eq!(app.world.dimension,Dimension::Final);
        let (eye,ray)=(app.player.eye(),app.player.look_dir());
        assert!(app.attack_ship_frame(eye,ray));
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).count(),1);
        assert!(app.save_game());
        let path=app.current_world.as_ref().unwrap().save_path.clone();
        app.load_save_in_preview_scope(&path,None).unwrap();
        app.qa_end_native_arrive(&root).unwrap();
        assert_eq!(app.world.item_frames()[0].state,crate::item_frame::FrameState::Empty);
        fs::remove_dir_all(dir).unwrap();
        println!("END_NATIVE_SHORTCUT_OK");
    }
}
