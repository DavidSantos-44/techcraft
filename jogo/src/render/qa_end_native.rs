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
        let has_squid=std::env::var_os("TECHCRAFT_TEST_GENERAL_SQUID_ROOT").as_deref()==Some(root.as_os_str());
        let has_sign=std::env::var_os("TECHCRAFT_TEST_GENERAL_SIGN_ROOT").as_deref()==Some(root.as_os_str());
        let has_bees=std::env::var_os("TECHCRAFT_TEST_GENERAL_BEES_ROOT").as_deref()==Some(root.as_os_str());
        let has_sheep=std::env::var_os("TECHCRAFT_TEST_GENERAL_SHEEP_ROOT").as_deref()==Some(root.as_os_str());
        let has_geral17=std::env::var_os("TECHCRAFT_TEST_GENERAL17_ROOT").as_deref()==Some(root.as_os_str());
        let mut expected = vec!["qa-arvores-na-neve", "qa-nascente-subterranea", "qa-navio-do-end",
            "qa-phantom-relogio", "qa-texturas-no-criativo", "qa-texturas-no-mundo"];
        for (enabled, slug) in [(has_trail, "qa-travessia-do-end"), (has_pair, "qa-duas-nascentes"),
            (has_cat, "qa-gato"), (has_cave, "qa-caverna-profunda"),
            (has_stations, "qa-recipientes-e-bigorna"),(has_squid,"qa-lulas-e-tinta"),(has_sign,"qa-placas-escreviveis"),(has_bees,"qa-abelhas-coleta-e-cria"),(has_sheep,"qa-ovelhas-e-cores")] {
            if enabled { expected.push(slug); }
        }
        if has_geral17{expected.extend(["qa-observador","qa-reposicao-diaria","qa-quadros-decorativos"]);}
        let has_geral18=std::env::var_os("TECHCRAFT_TEST_GENERAL18_ROOT").as_deref()==Some(root.as_os_str());
        if has_geral18 {
            expected.extend([
                "qa-reivindicacoes-da-vila",
                "qa-coguvacas-e-ensopado",
                "qa-alimentos-do-curral",
                "qa-montaria-de-porco",
                "qa-lobo-e-domesticacao",
                "qa-colmeia-toque-suave",
                "qa-placas-cor-brilho-e-cera",
                "qa-bloco-de-mel",
                "qa-correntes-de-ferro",
                "qa-carvalho-descascado",
                "qa-placa-suspensa-seca",
                "qa-suporte-de-armadura",
                "qa-argila-e-vasos",
                "qa-ejetor-e-dispensador",
                "qa-toca-discos",
                "qa-avancos",
            ]);
        }
        let has_geral19=std::env::var_os("TECHCRAFT_TEST_GENERAL19_ROOT").as_deref()==Some(root.as_os_str());
        if has_geral19 { expected.extend(["qa-barris","qa-cacau-e-biscoito"]); }
        let has_geral20=std::env::var_os("TECHCRAFT_TEST_GENERAL20_ROOT").as_deref()==Some(root.as_os_str());
        let scenes20=["qa-farol-e-efeitos-sobrepostos","qa-nove-lobos-e-coleiras","qa-tatu-e-filhote","qa-salmao-e-bacalhau",
            "qa-bruxa","qa-bloco-musical","qa-bagas-doces-e-luminosas"];
        if has_geral20 {expected.extend(scenes20);}
        let has_geral21=std::env::var_os("TECHCRAFT_TEST_GENERAL21_ROOT").as_deref()==Some(root.as_os_str());
        let scenes21=["qa-cozinha-e-efeitos","qa-baiacu-e-peixes-tropicais","qa-slimes-e-cubos-de-magma",
            "qa-zumbis-do-deserto","qa-aranhas-das-cavernas","qa-ejetor-escudo-e-suporte"];
        if has_geral21 {expected.extend(scenes21);}
        let has_geral22=std::env::var_os("TECHCRAFT_TEST_GENERAL22_ROOT").as_deref()==Some(root.as_os_str());
        let scenes22=["qa-flechas-com-efeitos-e-esqueleto-erran","qa-caixa-shulker","qa-pocoes-persistentes-e-flechas"];
        if has_geral22 {expected.extend(scenes22);}
        let has_geral23=std::env::var_os("TECHCRAFT_TEST_GENERAL23_ROOT").as_deref()==Some(root.as_os_str());
        let scenes23=["qa-cardume-de-peixes","qa-bolo-e-comparador"];
        if has_geral23 {expected.extend(scenes23);}
        let has_geral25=std::env::var_os("TECHCRAFT_TEST_GENERAL25_ROOT").as_deref()==Some(root.as_os_str());
        let scenes25=["qa-janela-de-dano-magico","qa-bloco-redstone"];
        if has_geral25 {expected.extend(scenes25);}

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
        app.survival.mode=GameMode::Survival; // F7 só posiciona; a recompensa é de Survival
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

        if has_squid && has_sign {
            let squid=entry("qa-lulas-e-tinta");
            let squid_bytes=fs::read(&squid.save_path).unwrap();
            app.load_save_with_phantom_scope(&squid.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.mobs.iter().filter(|m|m.kind==crate::mobs::MobKind::Squid).count(),1);
            assert_eq!(app.mobs.iter().filter(|m|m.kind==crate::mobs::MobKind::GlowSquid).count(),1);
            assert!(app.world.sign_texts().is_empty());
            assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_ITEM_FRAME),2);
            let sign=entry("qa-placas-escreviveis");
            let sign_bytes=fs::read(&sign.save_path).unwrap();
            app.load_save_with_phantom_scope(&sign.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.world.sign_texts().len(),2);
            assert!(app.mobs.iter().all(|m|!m.kind.is_squid()));
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert!(app.world.sign_texts().is_empty());
            assert!(app.sign_edit.is_none());
            assert!(app.mobs.iter().all(|m|!m.kind.is_squid()));
            assert_eq!(fs::read(&squid.save_path).unwrap(),squid_bytes);
            assert_eq!(fs::read(&sign.save_path).unwrap(),sign_bytes);
            println!("GENERAL_NEW_SCENES_APP_OK squid=2 signs=2 switch=3 source_unchanged=2");
        }

        if has_bees {
            let bees=entry("qa-abelhas-coleta-e-cria");
            let bytes=fs::read(&bees.save_path).unwrap();
            app.load_save_with_phantom_scope(&bees.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.world.bees.bees.len(),2);
            assert_eq!(app.world.bees.hives.len(),3);
            assert!(app.world.sign_texts().is_empty());
            assert!(app.mobs.iter().all(|m|!m.kind.is_squid()));
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert!(app.world.bees.bees.is_empty()&&app.world.bees.hives.is_empty());
            assert_eq!(fs::read(&bees.save_path).unwrap(),bytes);
            println!("GENERAL_BEES_MENU_OK hives=3 adults=2 switch=2 source_unchanged=1");
        }

        if has_sheep {
            let sheep=entry("qa-ovelhas-e-cores");
            let bytes=fs::read(&sheep.save_path).unwrap();
            app.load_save_with_phantom_scope(&sheep.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.mobs.iter().filter(|m|m.kind==crate::mobs::MobKind::Sheep&&m.farm_kept).count(),3);
            assert!(app.world.bees.bees.is_empty());
            assert!(app.world.sign_texts().is_empty());
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert!(!app.mobs.iter().any(|m|m.id==((1u64<<63)|101)||m.id==((1u64<<63)|103)||m.id==((1u64<<63)|105)));
            assert_eq!(fs::read(&sheep.save_path).unwrap(),bytes);
            println!("GENERAL_SHEEP_MENU_OK adults=3 switch=2 source_unchanged=1");
        }

        if has_geral17 {
            let observer=entry("qa-observador");
            let restock=entry("qa-reposicao-diaria");
            let paintings=entry("qa-quadros-decorativos");
            let sources=[&observer,&restock,&paintings].map(|e|fs::read(&e.save_path).unwrap());
            app.load_save_with_phantom_scope(&observer.save_path,Some(&root),None,Some(&root),true).unwrap();
            for (p,facing) in [(IVec3::new(6,141,7),1),(IVec3::new(11,143,7),4),(IVec3::new(4,141,9),1)]{
                assert_eq!(app.world.get_block(p),crate::observer::block(facing,false));
            }
            assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_OBSERVER),8);
            app.load_save_with_phantom_scope(&restock.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert!(app.world.restock_clock.is_some());
            let mut counts:Vec<_>=app.mobs.iter().filter_map(|m|m.villager.and_then(|v|v.daily_restock).map(|d|d.count)).collect();
            counts.sort_unstable();assert_eq!(counts,vec![1,2]);
            assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_OBSERVER),0);
            app.load_save_with_phantom_scope(&paintings.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert!(app.world.restock_clock.is_none());
            assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_PAINTING),8);
            assert!(app.world.paintings().is_empty());
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_PAINTING),0);
            for (e,source) in [&observer,&restock,&paintings].into_iter().zip(sources){
                assert_eq!(fs::read(&e.save_path).unwrap(),source);
            }
            println!("GENERAL17_SCENES_MENU_OK observers=3 villagers=2 paintings=8 switch=4 source_unchanged=3");
        }

        if has_geral19 {
            let barrel=entry("qa-barris");let cocoa=entry("qa-cacau-e-biscoito");
            let sources=[&barrel,&cocoa].map(|e|fs::read(&e.save_path).unwrap());
            app.load_save_with_phantom_scope(&barrel.save_path,Some(&root),None,Some(&root),true).unwrap();
            let covered=IVec3::new(3,150,5);
            assert_eq!(app.world.get_block(covered),crate::barrel::Facing(0).id());
            assert_eq!(app.world.get_block(covered+IVec3::new(0,1,0)),crate::block::STONE);
            assert_eq!(app.chests[&covered].slots[0].unwrap().count,1);
            app.open_chest(covered);assert_eq!(app.chest_open,Some(covered));app.close_ui();
            app.load_save_with_phantom_scope(&cocoa.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.world.get_block(IVec3::new(5,152,8)),crate::cocoa::State{age:2,facing:0}.id());
            assert_eq!(app.survival.inventory.count_item(crate::dye_palette::COCOA_BEANS_ITEM),2);
            assert_eq!(app.survival.hunger,8.);
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert_eq!(app.survival.inventory.count_item(crate::dye_palette::COCOA_BEANS_ITEM),0);
            for (e,source) in [&barrel,&cocoa].into_iter().zip(sources){assert_eq!(fs::read(&e.save_path).unwrap(),source);}
            println!("GENERAL19_SCENES_MENU_OK barrel=1 cacao=1 switch=3 source_unchanged=2");
            let machine=entry("qa-ejetor-e-dispensador");
            let source=fs::read(&machine.save_path).unwrap();
            app.load_save_with_phantom_scope(&machine.save_path,Some(&root),None,Some(&root),true).unwrap();
            super::super::dispenser_ui::verify_prepared_machine_app(&mut app);
            assert_eq!(fs::read(&machine.save_path).unwrap(),source);
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
            assert!(app.survival.armor.iter().all(Option::is_none));
            println!("GENERAL19_MACHINE_MENU_OK stations=6 growth=1 bottle=1 sheep=1 paper=1 helmet=1 elytra=1 source_unchanged=1");
        }

        if has_geral20{
            for slug in scenes20{
                let e=entry(slug);let source=fs::read(&e.save_path).unwrap();
                app.load_save_with_phantom_scope(&e.save_path,Some(&root),None,Some(&root),true).unwrap();
                match slug{
                    "qa-farol-e-efeitos-sobrepostos"=>{assert_eq!(app.beacons.len(),1);assert_eq!(crate::beacon::beacon_level(&app.world,IVec3::new(8,194,8)),4);},
                    "qa-nove-lobos-e-coleiras"=>{assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Wolf).count(),9);},
                    "qa-tatu-e-filhote"=>{assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Armadillo).count(),2);},
                    "qa-salmao-e-bacalhau"=>{assert_eq!(app.cod.records().count(),2);},
                    "qa-bruxa"=>{assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Witch).count(),1);},
                    "qa-bloco-musical"=>assert!(crate::note_block::qa_scope(&app.world)),
                    "qa-bagas-doces-e-luminosas"=>assert!(crate::cave_vine::State::from_id(app.world.get_block(IVec3::new(4,152,4))).is_some()),
                    _=>unreachable!(),
                }
                assert_eq!(fs::read(&e.save_path).unwrap(),source);
                app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
                assert!(app.beacons.is_empty());
                assert_eq!(app.cod.records().count(),0);
                assert!(!app.mobs.iter().any(|m|matches!(m.kind,MobKind::Armadillo|MobKind::Witch)));
            }
            println!("GENERAL20_SCENES_MENU_OK worlds=7 switch=14 source_unchanged=7 isolated=1");
        }

        if has_geral21{
            for slug in scenes21{
                let e=entry(slug);let source=fs::read(&e.save_path).unwrap();
                app.load_save_with_phantom_scope(&e.save_path,Some(&root),None,Some(&root),true).unwrap();
                match slug{
                    "qa-cozinha-e-efeitos"=>{assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_HONEY_BOTTLE),2);
                        assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_ENCHANTED_GOLDEN_APPLE),2);},
                    "qa-baiacu-e-peixes-tropicais"=>{assert_eq!(app.cod.records().count(),3);
                        assert_eq!(app.cod.records().filter(|r|r.species==crate::cod::FishSpecies::Tropical).count(),2);},
                    "qa-slimes-e-cubos-de-magma"=>{assert_eq!(app.mobs.iter().filter(|m|m.kind.is_slime()).count(),2);},
                    "qa-zumbis-do-deserto"=>{assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Husk).count(),2);},
                    "qa-aranhas-das-cavernas"=>{assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::CaveSpider).count(),2);},
                    "qa-ejetor-escudo-e-suporte"=>{assert!(crate::armor_stand::qa_scope(&app.world));assert!(app.survival.offhand().is_none());
                        assert_eq!(app.world.dispensers.inventories[&IVec3::new(4,150,4)].slots[0].unwrap().item,crate::item::ITEM_SHIELD);},
                    _=>unreachable!(),
                }
                assert_eq!(fs::read(&e.save_path).unwrap(),source);
                app.load_save_with_phantom_scope(&snow.save_path,Some(&root),None,Some(&root),true).unwrap();
                assert!(app.beacons.is_empty());assert_eq!(app.cod.records().count(),0);
                assert!(!app.mobs.iter().any(|m|m.kind.is_slime()||matches!(m.kind,MobKind::Husk|MobKind::CaveSpider)));
                assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_ENCHANTED_GOLDEN_APPLE),0);
            }
            println!("GENERAL21_SCENES_MENU_OK worlds=6 switch=12 source_unchanged=6 isolated=1");
        }

        if has_geral22{
            // Reproduce T's simultaneous root authorizations, but never
            // combine the two signed save formats in one session.
            app.advancement_scope=Some(root.clone());
            let advances=entry("qa-avancos");let advances_bytes=fs::read(&advances.save_path).unwrap();
            let shulker=entry("qa-caixa-shulker");let shulker_bytes=fs::read(&shulker.save_path).unwrap();
            app.load_save_with_phantom_scope(&advances.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.advancement_session.is_some()&&app.shulker_session.is_none());
            app.load_save_with_phantom_scope(&shulker.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.shulker_session.is_some()&&app.advancement_session.is_none());
            app.load_save_with_phantom_scope(&advances.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.advancement_session.is_some()&&app.shulker_session.is_none());
            assert_eq!(fs::read(&advances.save_path).unwrap(),advances_bytes);
            assert_eq!(fs::read(&shulker.save_path).unwrap(),shulker_bytes);
            println!("GENERAL22_SIGNED_ROOTS_OK advancement=1 shulker=1 switched=2 sources_unchanged=2");
            for slug in scenes22{
                let e=entry(slug);let source=fs::read(&e.save_path).unwrap();
                app.load_save_with_phantom_scope(&e.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
                match slug{
                    "qa-flechas-com-efeitos-e-esqueleto-erran"=>{
                        assert_eq!(app.mobs.iter().filter(|m|m.kind==MobKind::Stray).count(),1);
                        assert_eq!(app.survival.inventory.count_item(crate::tipped_arrow::item_for_key("slowness").unwrap()),8);
                        assert!(app.shulker_session.is_none());},
                    "qa-caixa-shulker"=>{
                        let p=app.survival.inventory.slots[0].unwrap();assert_eq!(p.item,crate::item::ITEM_SHULKER_BOX);
                        let store=&app.shulker_session.as_ref().unwrap().boxes;
                        assert_eq!(store.contents(p.shulker_box.unwrap()).unwrap().slots.iter().flatten().count(),27);
                        assert!(app.advancement_session.is_none());},
                    "qa-pocoes-persistentes-e-flechas"=>{
                        assert_eq!(app.endgame.lingering.clouds.len(),1);
                        assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_BLAZE_POWDER),2);
                        assert!(app.shulker_session.is_none());},
                    _=>unreachable!(),
                }
                assert_eq!(fs::read(&e.save_path).unwrap(),source);
                app.load_save_with_phantom_scope(&snow.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
                assert!(app.shulker_session.is_none()&&app.advancement_session.is_none()&&app.endgame.lingering.clouds.is_empty());
                assert!(!app.mobs.iter().any(|m|m.kind==MobKind::Stray));
            }
            println!("GENERAL22_SCENES_MENU_OK worlds=3 switch=6 source_unchanged=3 isolated=1");
        }

        if has_geral23{
            let school=entry(scenes23[0]);let school_source=fs::read(&school.save_path).unwrap();
            app.load_save_with_phantom_scope(&school.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.cod.school_metrics_qa().is_some());assert_eq!(app.cod.records().count(),10);
            assert!(app.cod.records().all(|r|app.cod.school_leader_qa(r.id).is_none()));
            let analog=entry(scenes23[1]);let analog_source=fs::read(&analog.save_path).unwrap();
            app.load_save_with_phantom_scope(&analog.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.cod.school_metrics_qa().is_none());
            assert_eq!(crate::block::comparator_state(app.world.get_block(IVec3::new(8,150,7))).unwrap().output,14);
            assert_eq!(crate::block::comparator_state(app.world.get_block(IVec3::new(8,150,18))).unwrap().output,0);
            app.load_save_with_phantom_scope(&school.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.cod.school_metrics_qa().is_some());assert_eq!(app.cod.records().count(),10);
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.cod.school_metrics_qa().is_none());assert_eq!(app.cod.records().count(),0);
            assert_eq!(fs::read(&school.save_path).unwrap(),school_source);
            assert_eq!(fs::read(&analog.save_path).unwrap(),analog_source);
            println!("GENERAL23_SCENES_MENU_OK worlds=2 switch=4 signed_school=1 ordinary_off=1 source_unchanged=2");
        }

        if has_geral25 {
            let magic=entry(scenes25[0]);let magic_source=fs::read(&magic.save_path).unwrap();
            let redstone=entry(scenes25[1]);let redstone_source=fs::read(&redstone.save_path).unwrap();
            assert_eq!(crate::save::save_version_of(&redstone_source),Some(111));
            app.magic_test_root=Some(root.clone());
            app.load_save_with_phantom_scope(&magic.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.magic_qa.is_some());
            assert!(app.mobs.iter().any(|m|m.kind==MobKind::Witch&&m.health>0.));
            app.load_save_with_phantom_scope(&redstone.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.magic_qa.is_none());
            assert_eq!(app.world.get_block(IVec3::new(8,150,8)),crate::block::REDSTONE_BLOCK);
            assert_eq!(app.world.get_block(IVec3::new(9,150,8)),crate::block::REDSTONE_LAMP_ON);
            app.load_save_with_phantom_scope(&magic.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.magic_qa.is_some());
            app.load_save_with_phantom_scope(&snow.save_path,Some(&root),Some(&root),Some(&root),true).unwrap();
            assert!(app.magic_qa.is_none());
            assert_ne!(app.world.get_block(IVec3::new(8,150,8)),crate::block::REDSTONE_BLOCK);
            app.magic_test_root=None;
            assert_eq!(fs::read(&magic.save_path).unwrap(),magic_source);
            assert_eq!(fs::read(&redstone.save_path).unwrap(),redstone_source);
            println!("GENERAL25_SCENES_MENU_OK worlds=2 switch=4 signed_magic=1 ordinary_off=1 source_unchanged=2");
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
        shell_ui::test_end_return_without_shortcut(true);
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
        app.survival.mode=GameMode::Survival;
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

#[cfg(all(test,feature="qa-native-end-procedural"))]
#[test]
fn native_end_procedural_prepared_app_reopens_interactions_without_legacy_reward(){
    use crate::{dimension::Dimension,item::ITEM_ELYTRA,item_frame::FrameState};
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-end-procedural-{}-{stamp}",std::process::id()));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());
    let entry=crate::end_city::prepare_native_end_qa_save(&root,42).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.screen=ShellScreen::Playing;app.eco=None;
    assert_eq!(app.world.dimension,Dimension::Final);
    assert!(!app.survival.mode.is_creative());
    assert_eq!(app.structures.delivered.len(),8);
    let frame=app.frame_hit(app.player.eye(),app.player.look_dir(),3.).expect("real pose ray hits frame");
    assert_eq!(frame.state,FrameState::Elytra);
    let total=app.world.item_frames().len();
    assert!(app.attack_ship_frame(app.player.eye(),app.player.look_dir()));
    let count_elytra=|app:&App|app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(count_elytra(&app),1);
    assert_eq!(app.world.item_frames().iter().find(|f|f.at==frame.at).unwrap().state,FrameState::Empty);
    assert!(app.save_game(),"{}",app.error_message);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    assert_eq!(count_elytra(&app),1);
    assert_eq!(app.world.item_frames().len(),total);
    // An actual chest UI transaction with a synthetic, non-vanilla loot
    // row tests conservation. No local asset or table is distributed.
    let marker=app.world.ship_treasures().iter().min_by_key(|m|{
        let x=i64::from(m.at.x-frame.at.x);let z=i64::from(m.at.z-frame.at.z);x*x+z*z
    }).unwrap().at;
    app.world.ensure_chunk(ChunkPos::from_world(marker.x,marker.z));
    app.open_chest_with_loot(marker,|_,_|None);
    assert!(app.world.ship_treasures().iter().any(|m|m.at==marker&&!m.resolved));
    app.close_ui();
    app.open_chest_with_loot(marker,|_,r|Some(vec![ItemStack::new(r,crate::item::ITEM_DIAMOND,1)]));
    assert!(app.world.ship_treasures().iter().any(|m|m.at==marker&&m.resolved));
    app.close_ui();
    assert!(app.save_game(),"{}",app.error_message);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(count_elytra(&app),1);
    assert_eq!(app.structures.delivered.len(),8);
    app.world.ensure_chunk(ChunkPos::from_world(marker.x,marker.z));
    let mut rerolls=0;
    app.open_chest_with_loot(marker,|_,_|{rerolls+=1;None});
    assert_eq!(rerolls,0);
    assert_eq!(app.chests[&marker].slots.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>(),1);
    println!("NATIVE_END_PREPARED_APP_OK frame_hit=1 elytra=1 reopens=2 tombstones=8 loot_once=1 missing_catalog_refused=1");
}

// Exercise the actual fourteen old scenes whose saves now carry certified
// natural-material envelopes. The preparers prove exact inner headers;
// this gate verifies the real App can switch between them and save/reopen
// copies without touching any package world or reinterpreting its blocks.
#[cfg(test)]
#[test]
#[ignore = "requires the exact prepared Geral27 legacy fixtures"]
fn geral27_legacy_envelopes_app_load_save_and_switch(){
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GERAL27_LEGACY_ROOT").expect("prepared fixture root"));
    let entries=crate::shell::list_worlds(&root.join("mundos"));
    let specs=[
        ("qa-abelhas-coleta-e-cria",116),("qa-lobo-e-domesticacao",116),
        ("qa-colmeia-toque-suave",116),("qa-placas-cor-brilho-e-cera",116),
        ("qa-bloco-de-mel",116),("qa-placa-suspensa-seca",116),
        ("qa-suporte-de-armadura",116),("qa-ejetor-e-dispensador",116),
        ("qa-barris",116),("qa-farol-e-efeitos-sobrepostos",116),
        ("qa-tatu-e-filhote",116),("qa-bloco-musical",116),
        ("qa-reivindicacoes-da-vila",75),("qa-correntes-de-ferro",75),
    ];
    let copy=std::env::temp_dir().join(format!("tc-geral27-legacy-app-{}",std::process::id()));
    std::fs::create_dir(&copy).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    let mut sources=Vec::new();let mut reopen=0;
    for (slug,version) in specs {
        let entry=entries.iter().find(|e|e.slug==slug).unwrap_or_else(||panic!("missing {slug}"));
        let original=std::fs::read(&entry.save_path).unwrap();
        assert_eq!(save::save_version_of(&original),Some(version),"{slug}");
        let raw=save::game_from_bytes(&original).unwrap();
        let dir=copy.join(slug);std::fs::create_dir(&dir).unwrap();
        let mut local=entry.clone();local.dir=dir.clone();local.save_path=dir.join(crate::shell::WORLD_SAVE_FILE);
        std::fs::write(&local.save_path,&original).unwrap();
        app.current_world=Some(local.clone());
        app.load_save_with_phantom_scope(&local.save_path,None,None,None,false).unwrap_or_else(|e|panic!("{slug} App load: {e}"));
        assert_eq!(app.world.seed,raw.world.seed,"{slug} seed");
        for c in raw.world.chunks().filter(|c|c.edited){
            assert_eq!(app.world.chunk(c.pos).expect("edited scene chunk").blocks(),c.blocks(),"{slug} source blocks");
        }
        app.current_world=Some(local.clone());
        assert!(app.save_game(),"{slug} App save");
        app.load_save_with_phantom_scope(&local.save_path,None,None,None,false).unwrap_or_else(|e|panic!("{slug} App reopen: {e}"));
        assert_eq!(app.world.seed,raw.world.seed,"{slug} reopened seed");
        for c in raw.world.chunks().filter(|c|c.edited){
            assert_eq!(app.world.chunk(c.pos).expect("reopened scene chunk").blocks(),c.blocks(),"{slug} reloaded blocks");
        }
        reopen+=1;sources.push((entry.save_path.clone(),original));
    }
    for (path,bytes) in &sources {assert_eq!(&std::fs::read(path).unwrap(),bytes);}
    assert_eq!((reopen,sources.len()),(14,14));
    std::fs::remove_dir_all(copy).unwrap();
    println!("GERAL27_LEGACY_APP_OK worlds=14 reopens=14 source_unchanged=14 exact_edited_blocks=1");
}
