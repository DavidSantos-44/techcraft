//! Adaptador do App para a cena descartável. Não entra no build padrão.
use super::{App, GpuVertex};
use crate::{
    cat_arena::{self as arena, Pose},
    cat_qa::{use_cat, visual::atlas::CatAtlas, Cat, CatUse, Pet, PlayerUse},
    math::Vec3,
    survival::GameMode,
    world::World,
};
use std::{
    num::{NonZeroU32, NonZeroU64},
    path::Path,
};

const OWNER: NonZeroU64 = NonZeroU64::MIN;
const CAT_ID: NonZeroU32 = NonZeroU32::MIN;
const REACH: f32 = 4.5;

fn open(path: &Path, world: &World, scope: Option<(&Path, bool)>) -> Result<Option<Cat>, String> {
    let Some((_, visible)) = scope.filter(|(root, _)| arena::scoped(path, root)) else {
        return Ok(None);
    };
    let state = arena::pose(world).ok_or("Arena de gato sem assinatura válida")?;
    if !visible {
        return Err("A arena de gato precisa da textura Java local e de uma camada livre".into());
    }
    let mut cat = Cat::spawn(world, CAT_ID, arena::CAT)
        .ok_or("O piso ou espaço do gato de QA foi alterado")?;
    if state != Pose::Wild {
        cat.restore_qa_pet(Some(Pet {
            owner: OWNER,
            ordered_sit: state == Pose::Sitting,
        }));
    }
    Ok(Some(cat))
}

impl App {
    pub(super) fn load_cat_qa(&self, path: &Path, world: &World) -> Result<Option<Cat>, String> {
        #[cfg(test)]
        if let Some((root, visible)) = &self.cat_test_scope {
            return open(path, world, Some((root.as_path(), *visible)));
        }
        let scope = std::env::var_os(arena::ROOT_ENV);
        let visible = self.gfx.is_some(); // Felpa has a built-in procedural palette.
        open(
            path,
            world,
            scope.as_deref().map(|root| (Path::new(root), visible)),
        )
    }

    fn visible_cat_qa(&self) -> Option<Cat> {
        let cat = self.cat_qa?;
        let chunk = crate::chunk::ChunkPos::from_world(arena::CAT.x, arena::CAT.z);
        (arena::pose(&self.world).is_some()
            && self.streamer.is_active(chunk)
            && Cat::spawn(&self.world, CAT_ID, arena::CAT).is_some())
        .then_some(cat)
    }

    pub(super) fn use_cat_qa(&mut self, eye: Vec3, direction: Vec3) -> bool {
        let Some(mut cat) = self.visible_cat_qa() else {
            return false;
        };
        if cat.pet().is_some() {
            if let Some(dye)=self.held_stack().and_then(|item|crate::dye_palette::DyeColor::from_dye(item.item)){
                if crate::vehicle::target(&self.world,eye,direction,REACH,std::iter::once((cat.id().get(),cat.pos(),cat.bounds()))).is_none(){return false}
                let marker=crate::math::IVec3::new(6,arena::FLOOR_Y-3,4);
                let old=crate::dye_palette::DyeColor::from_block(self.world.get_block(marker)).unwrap_or(crate::dye_palette::DyeColor::Red);
                let inv=&mut self.survival.inventory;
                if old!=dye && (self.survival.mode.is_creative()||inv.consume_from(inv.selected,1)){
                    self.world.set_block(marker,dye.block());
                    self.queue_affected(marker);
                }
                return true
            }
        }
        let result = use_cat(
            &self.world,
            std::slice::from_mut(&mut cat),
            &mut self.survival.inventory,
            PlayerUse {
                player: OWNER,
                mode: self.survival.mode,
                eye,
                direction,
                reach: if self.survival.mode == GameMode::Creative {
                    5.0
                } else {
                    REACH
                },
            },
            || 0, // Apenas nesta cena: pose testável com o primeiro peixe. As regras 1/3 têm suíte própria.
        );
        let pose = match result {
            CatUse::Tamed(_) | CatUse::OrderedSit(true) => Pose::Sitting,
            CatUse::OrderedSit(false) => Pose::Standing,
            CatUse::Ignored => return false,
            CatUse::FailedTaming => return true,
        };
        self.cat_qa = Some(cat);
        let changed = arena::preserve_pose(&mut self.world, pose);
        self.queue_affected(changed);
        true
    }

    fn cat_vertices_qa(&self, atlas: &CatAtlas, out: &mut Vec<GpuVertex>) {
        let Some(cat) = self.visible_cat_qa() else {
            return;
        };
        if (cat.pos() - self.player.pos).length() > 48.0 {
            return;
        }
        let light = self.light_at(cat.pos());
        let Some(triangles) = atlas.triangles(&cat, std::f32::consts::PI, true) else {
            return;
        };
        let tile = u32::from(atlas.tile());
        out.extend(triangles.map(|v| GpuVertex {
            position: [v.position.x, v.position.y, v.position.z],
            normal: [v.normal.x, v.normal.y, v.normal.z],
            color: [1.; 4],
            uv: v.uv,
            tile,
            light,
        }));
    }

    pub(super) fn append_cat_qa_vertices(&self, _out: &mut Vec<GpuVertex>) {
        let Some(cat)=self.visible_cat_qa() else{return};
        let marker=crate::math::IVec3::new(6,arena::FLOOR_Y-3,4);
        let color=crate::dye_palette::DyeColor::from_block(self.world.get_block(marker)).unwrap_or(crate::dye_palette::DyeColor::Red);
        let m=super::felpa::Motion{
            t:self.start.elapsed().as_secs_f32(),
            sit:cat.pet().is_some_and(|a|a.ordered_sit) as u8 as f32,
            collar:cat.pet().map(|_|color as u8),
            ..Default::default()
        };
        self.felpa.borrow_mut().add(1,cat.pos(),self.player.eye(),std::f32::consts::PI,self.light_at(cat.pos()),m);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ShellScreen;
    use super::*;
    use crate::{
        audio::AudioEngine,
        block::{AIR, STONE},
        cat_qa::visual::tests::{png, Scratch, SHEET},
        item::{ItemStack, ITEM_COD},
        math::IVec3,
        save::{self, PlayerSave},
        shell::{create_world_entry, WorldEntry},
        survival::SurvivalState,
    };
    use std::{collections::HashMap, fs};

    fn make_fixture(root: &Path, name: &str, signed: bool) -> WorldEntry {
        let mut world = World::new(arena::SEED);
        for x in 0..16 {
            for z in 0..16 {
                world.set_block_quiet(IVec3::new(x, arena::FLOOR_Y, z), STONE);
            }
        }
        if signed {
            assert!(arena::stamp(&mut world));
        }
        let entry = create_world_entry(
            &root.join("mundos"),
            name,
            arena::SEED,
            GameMode::Survival.name(),
        )
        .unwrap();
        let mut player = SurvivalState::new();
        player.inventory.slots[0] = Some(ItemStack::new(
            &crate::item::ItemRegistry::new(),
            ITEM_COD,
            2,
        ));
        let player = PlayerSave::new(arena::FEET, 0., -1.25_f32.atan2(3.), arena::FEET, player);
        save::save_game(&world, &player, &HashMap::new(), &entry.save_path).unwrap();
        entry
    }

    fn open_in_menu(app: &mut App, entry: &WorldEntry) {
        app.start_loading(
            "Arena de teste",
            super::super::shell_ui::PendingAction::Open(entry.clone()),
        );
        for _ in 0..5 {
            app.shell_after_draw();
        }
    }

    fn save_to_menu(app: &mut App) {
        app.goto(ShellScreen::Paused);
        let button = crate::shell::pause_buttons(16.0 / 9.0)
            .into_iter()
            .find(|b| b.id == crate::shell::ButtonId::SaveAndTitle)
            .unwrap();
        app.mouse_ndc = (
            (button.rect.x0 + button.rect.x1) * 0.5,
            (button.rect.y0 + button.rect.y1) * 0.5,
        );
        assert!(!app.shell_click());
        assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
    }

    #[test]
    fn cat_arena_app_click_save_reopen_and_switch() {
        let tmp = Scratch::new("app");
        let root = tmp.0.canonicalize().unwrap();
        let sheet = root.join(SHEET);
        fs::create_dir_all(sheet.parent().unwrap()).unwrap();
        fs::write(sheet, png(64, 32, 255)).unwrap();
        let atlas = CatAtlas::append(&mut vec![0; 64 * 64 * 4], 3, 1, true, Some(&root))
            .unwrap()
            .unwrap();
        let entry = make_fixture(&root, arena::NAME, true);
        let other = make_fixture(&root, "QA Vizinho", true);
        let untouched = fs::read(&other.save_path).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.cat_test_scope = Some((root.clone(), true));
        open_in_menu(&mut app, &entry);
        assert_eq!(app.screen, ShellScreen::Playing);
        assert_eq!(arena::pose(&app.world), Some(Pose::Wild));
        assert_eq!(app.visible_cat_qa().unwrap().pet(), None);
        let vertices = |app: &App| {
            let mut out = Vec::new();
            app.cat_vertices_qa(&atlas, &mut out);
            out
        };
        let stand = vertices(&app);
        assert_eq!(stand.len(), 396);
        assert!(stand.iter().all(|v| v.tile == 1 && v.uv[1] < 0.5));

        // Não alcança a cena através da parede nem por manter o botão.
        let wall = IVec3::new(8, arena::FLOOR_Y + 2, 10);
        app.world.set_block(wall, STONE);
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 2);
        assert_eq!(arena::pose(&app.world), Some(Pose::Wild));
        app.world.set_block(wall, AIR);
        app.use_right(false);
        assert_eq!(arena::pose(&app.world), Some(Pose::Wild));
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 1);
        assert_eq!(arena::pose(&app.world), Some(Pose::Sitting));
        let sit = vertices(&app);
        assert_eq!(sit.len(), 396);
        assert_ne!(
            bytemuck::cast_slice::<_, u8>(&stand),
            bytemuck::cast_slice::<_, u8>(&sit)
        );
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 1);

        save_to_menu(&mut app);
        open_in_menu(&mut app, &entry);
        assert_eq!(
            app.visible_cat_qa().unwrap().pet().map(|p| p.ordered_sit),
            Some(true)
        );
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 1);
        app.survival.inventory.selected = 1;
        app.use_right(true);
        assert_eq!(arena::pose(&app.world), Some(Pose::Standing));
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&stand),
            bytemuck::cast_slice::<_, u8>(&vertices(&app))
        );
        save_to_menu(&mut app);
        open_in_menu(&mut app, &other);
        assert_eq!(app.screen, ShellScreen::Playing);
        assert!(app.cat_qa.is_none());
        assert!(vertices(&app).is_empty());
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 2);
        assert_eq!(fs::read(&other.save_path).unwrap(), untouched);
        open_in_menu(&mut app, &entry);
        assert_eq!(
            app.visible_cat_qa().unwrap().pet().map(|p| p.ordered_sit),
            Some(false)
        );
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 1);
        println!("CAT_ARENA_APP_OK vertices=396 fish_spent=1 poses_saved=2");
    }

    #[test]
    fn cat_arena_app_salmao_pescado_domestica_e_reabre() {
        use crate::{
            fishing::{Fishing, Phase, MAX_WAIT},
            item::{ITEM_COOKED_SALMON, ITEM_FISHING_ROD, ITEM_SALMON},
            physics::Player,
            survival::MAX_HUNGER,
        };
        let tmp = Scratch::new("salmao-app");
        let root = tmp.0.canonicalize().unwrap();
        let entry = make_fixture(&root, arena::NAME, true);
        let mut app = App::build(AudioEngine::silent_for_test);
        app.cat_test_scope = Some((root.clone(), true));
        open_in_menu(&mut app, &entry);
        assert!(arena::prepare_fishing_basin(&mut app.world));
        assert!(app.visible_cat_qa().is_some());
        let items = &app.items;
        app.survival.inventory.slots[2] = Some(ItemStack::new(items, ITEM_FISHING_ROD, 1));
        app.survival.inventory.slots[3] = Some(ItemStack::new(items, ITEM_COOKED_SALMON, 1));
        let pose = (app.player.pos, app.player.yaw, app.player.pitch);
        app.player = Player::new(arena::FISH_FEET);
        app.player.yaw = -std::f32::consts::FRAC_PI_2;
        app.player.pitch = (-0.36_f32).atan();
        app.fishing = Fishing::new(2);
        app.survival.inventory.selected = 2;
        app.use_right(true);
        assert_eq!(app.fishing.phase(), Phase::Cast);
        assert!((0..MAX_WAIT + 40).any(|_| {
            app.tick_fishing(0.05);
            app.fishing.phase() == Phase::Biting
        }));
        app.use_right(true);
        assert_eq!(app.fishing.phase(), Phase::Idle);
        assert_eq!(app.survival.inventory.count_item(ITEM_SALMON), 1);
        assert_eq!(app.survival.experience.total, 1);
        assert!(app.drops.is_empty());
        app.player = Player::new(pose.0);
        app.player.yaw = pose.1;
        app.player.pitch = pose.2;
        // Cozido não serve. Com fome cheia também não é comido pelo jogador.
        assert_eq!(app.survival.hunger, MAX_HUNGER);
        app.survival.inventory.selected = 3;
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_COOKED_SALMON), 1);
        assert_eq!(arena::pose(&app.world), Some(Pose::Wild));
        assert_eq!(app.survival.inventory.slots[1].unwrap().item, ITEM_SALMON);
        app.survival.inventory.selected = 1;
        app.use_right(true);
        assert_eq!(app.survival.inventory.count_item(ITEM_SALMON), 0);
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 2);
        assert_eq!(arena::pose(&app.world), Some(Pose::Sitting));

        save_to_menu(&mut app);
        open_in_menu(&mut app, &entry);
        assert_eq!(app.survival.inventory.count_item(ITEM_SALMON), 0);
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 2);
        assert_eq!(app.survival.inventory.count_item(ITEM_COOKED_SALMON), 1);
        assert_eq!(app.survival.inventory.slots[2].unwrap().durability, Some(63));
        assert_eq!(app.survival.experience.total, 1);
        assert_eq!(app.visible_cat_qa().unwrap().pet().map(|p| p.ordered_sit), Some(true));
        assert!(crate::fishing::open_water(IVec3::new(16, arena::FLOOR_Y, 11), &|p| crate::fishing::world_cell(&app.world, p)));
        println!("CAT_CAUGHT_SALMON_OK rod=63 raw=0 cooked=1 cod=2 xp=1 pose=sitting");
    }

    #[test]
    #[ignore = "precisa da cópia descartável da Prévia Geral e do JAR sintético"]
    fn cat_arena_app_do_pacote_geral_troca_sem_vazar_estado() {
        use crate::item::ITEM_FISHING_ROD;
        use std::path::PathBuf;
        let root = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_CAT_ROOT").unwrap());
        let jar = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_JAVA").unwrap());
        let entries = crate::shell::list_worlds(&root.join("mundos"));
        let entry = entries.iter().find(|e| e.slug == arena::SLUG).unwrap();
        let pair = entries.iter().find(|e| e.slug == "qa-duas-nascentes").unwrap();
        let pair_original = fs::read(&pair.save_path).unwrap();
        assert!(arena::scoped(&entry.save_path, &root));
        let atlas = CatAtlas::append(&mut vec![0; 64 * 64 * 4], 3, 1, true, Some(&jar))
            .unwrap().unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.cat_test_scope = Some((root, true));
        open_in_menu(&mut app, entry);
        assert_eq!(app.screen, ShellScreen::Playing);
        assert_eq!(arena::pose(&app.world), Some(Pose::Wild));
        assert_eq!(app.survival.inventory.count_item(ITEM_FISHING_ROD), 1);
        assert!(crate::fishing::open_water(
            IVec3::new(16, arena::FLOOR_Y, 11),
            &|p| crate::fishing::world_cell(&app.world, p),
        ));
        let mut vertices = Vec::new();
        app.cat_vertices_qa(&atlas, &mut vertices);
        assert_eq!(vertices.len(), 396);
        app.use_right(true);
        assert_eq!(arena::pose(&app.world), Some(Pose::Sitting));
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 1);
        save_to_menu(&mut app);
        open_in_menu(&mut app, pair);
        assert_eq!(app.screen, ShellScreen::Playing);
        assert_eq!(app.world.seed, 23);
        assert!(app.cat_qa.is_none());
        let mut fallback_vertices = Vec::new();
        app.cat_vertices_qa(&atlas, &mut fallback_vertices);
        assert!(fallback_vertices.is_empty());
        assert_eq!(fs::read(&pair.save_path).unwrap(), pair_original);
        open_in_menu(&mut app, entry);
        assert_eq!(arena::pose(&app.world), Some(Pose::Sitting));
        assert_eq!(app.survival.inventory.count_item(ITEM_COD), 1);
        println!("GENERAL_CAT_SESSION_OK vertices=396 fish_spent=1 neighbor_unchanged=1");
    }

    #[test]
    fn cat_arena_app_requires_path_signature_and_visual() {
        let tmp = Scratch::new("scope");
        let root = tmp.0.canonicalize().unwrap();
        let entry = make_fixture(&root, arena::NAME, false);
        let original = fs::read(&entry.save_path).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.cat_test_scope = Some((root.clone(), true));
        assert!(app
            .load_save_from(&entry.save_path)
            .unwrap_err()
            .contains("assinatura"));
        assert!(app.cat_qa.is_none());
        assert_eq!(fs::read(&entry.save_path).unwrap(), original);

        let other = root.join("copia");
        let entry = make_fixture(&other, arena::NAME, true);
        assert!(!arena::scoped(&entry.save_path, &root));
        app.load_save_from(&entry.save_path).unwrap();
        assert!(app.cat_qa.is_none());
        app.cat_test_scope = Some((other, false));
        let original = fs::read(&entry.save_path).unwrap();
        assert!(app
            .load_save_from(&entry.save_path)
            .unwrap_err()
            .contains("textura Java local"));
        assert_eq!(fs::read(&entry.save_path).unwrap(), original);
    }
}
