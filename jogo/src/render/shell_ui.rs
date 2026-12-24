//! Casca do jogo: tela inicial com panorama do mundo gerado, lista de
//! mundos múltiplos, criar mundo (nome/seed/modo), pausa de verdade,
//! configurações persistidas, tela de morte/respawn, carregamento e
//! erro amigável de save corrompido (sem apagar o arquivo).
//!
//! A lógica pura (mundos no disco, configurações, dificuldade, layouts
//! e geometria dos menus) mora em `crate::shell`; aqui fica só a
//! ligação com o `App`: estados de tela, teclado/mouse e as transições
//! abrir/criar/salvar mundo. O mundo de fundo do título é o terreno
//! gerado da seed padrão (câmera orbitando devagar) — custo de um raio
//! de chunks normal, sem cena extra.

use super::*;
use crate::end_city_scene::ship_progression::VerifiedShipPlan;
use crate::hud::HudVertex;
use std::{path::PathBuf, sync::mpsc::{self, Receiver, TryRecvError}};
use crate::shell::{
    build_create_screen, build_death_screen, build_loading_screen, build_menu_screen,
    build_settings_screen, build_title_screen, build_worlds_screen, confirm_delete_buttons,
    create_buttons, create_field_rects, death_buttons, delete_world, ensure_legacy_migrated,
    error_buttons, list_worlds, parse_seed, pause_buttons, settings_buttons, settings_row_rects,
    title_buttons, title_buttons_with_update, world_row_rects, worlds_buttons, write_world_meta,
    ButtonId, Difficulty, MenuButton, MenuNav, SettingId, Settings, WorldEntry, WorldRowView,
    WORLD_ROWS_VISIBLE,
};

/// Pasta dos mundos, ao lado de onde o jogo foi aberto. Cada mundo é
/// uma subpasta com `mundo.dvxl` + `meta.cfg`.
pub(super) const WORLDS_DIR: &str = "mundos";
pub(super) const NATIVE_CITY_QA_ROOT_ENV: &str = "TECHCRAFT_QA_END_NATIVO_ROOT";
pub(super) const NATIVE_CITY_QA_DIR: &str = "qa-end-nativo";
const EXPERIMENTAL_SHIP_ENV: &str = "TECHCRAFT_END_NAVIO_NOVOS_MUNDOS";
const REQUIRE_SHIP_ENV: &str = "TECHCRAFT_END_NAVIO_EXIGIR";
/// Configurações persistidas (preset, raio, áudio, mouse, FOV,
/// dificuldade). O `audio.cfg` antigo continua sendo lido na primeira
/// vez e mantido em sincronia.
pub(super) const SETTINGS_PATH: &str = "configuracoes.cfg";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShellScreen {
    Title,
    Worlds,
    Create,
    Settings,
    Playing,
    Paused,
    Death,
    Loading,
    Error,
}

pub(super) enum PendingAction {
    Open(WorldEntry),
    Create { name: String, seed: u64, mode: GameMode },
    CreateShip {
        name: String,
        seed: u64,
        mode: GameMode,
        result: Receiver<Option<VerifiedShipPlan>>,
        worlds: PathBuf,
        require_ship: bool,
    },
    #[cfg(feature = "experimental-natural-springs")]
    CreateSpring {
        name: String,
        seed: u64,
        mode: GameMode,
        result: Receiver<Result<crate::spring_pilot::PreparedSpringWorld, crate::spring_pilot::SpringPilotError>>,
        worlds: PathBuf,
        ship: Option<VerifiedShipPlan>,
    },
    /// Troca de dimensão já feita: só mostra o carregamento e volta.
    Dimension,
}

pub(super) struct LoadingState {
    pub message: String,
    pub frames_left: u32,
    pub pending: PendingAction,
}

fn entropy_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x2026_1212);
    nanos ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub(super) fn native_city_qa_scope(worlds: &Path, root: &Path) -> bool {
    if !root.is_absolute() { return false; }
    let Ok(root) = root.canonicalize() else { return false; };
    if root.file_name().and_then(|name| name.to_str()) != Some(NATIVE_CITY_QA_DIR) { return false; }
    worlds.canonicalize().is_ok_and(|path| path == root.join(WORLDS_DIR))
}

fn end_ship_jar(
    worlds: &Path, qa_root: Option<&Path>, explicit: Option<&Path>, experimental: bool,
    java_roots: impl FnOnce() -> Vec<PathBuf>,
) -> Option<PathBuf> {
    if let Some(root) = qa_root {
        // A bancada continua dependendo da referência definida pelo lançador:
        // recusar um caminho QA inválido, em vez de abrir a instalação local.
        return explicit.filter(|jar| native_city_qa_scope(worlds, root) && jar.is_absolute())
            .map(Path::to_owned);
    }
    if !experimental { return None; }
    if let Some(path) = explicit {
        // Um override inválido não autoriza trocar silenciosamente de fonte.
        return path.is_absolute().then(|| path.to_owned());
    }
    java_roots().into_iter().filter(|root| root.is_absolute())
        .map(|root| root.join("versions/1.21.1/1.21.1.jar"))
        .find(|jar| jar.is_file())
}

fn prepare_end_ship(seed: u64, jar: &Path) -> Option<VerifiedShipPlan> {
    crate::end_city::load_baked_catalog(jar)
        .and_then(|catalog| crate::end_city_scene::ship_progression::verify_reachable_new_world_ship(seed, &catalog))
        .map(|(proof, _distance)| proof)
        .inspect_err(|e| eprintln!("End nativo: mantendo a recompensa legada ({e})"))
        .ok()
}

fn start_end_ship_worker(seed: u64, jar: PathBuf) -> std::io::Result<Receiver<Option<VerifiedShipPlan>>> {
    let (send, recv) = mpsc::channel();
    std::thread::Builder::new().name("techcraft-end-plan".into()).spawn(move || {
        let _ = send.send(prepare_end_ship(seed, &jar));
    })?;
    Ok(recv)
}

impl App {
    /// Arranque da casca: migra o save antigo, carrega configurações
    /// (importando o `audio.cfg` se ainda não há `configuracoes.cfg`),
    /// aplica tudo e lista os mundos. Nunca trava sem save: a tela
    /// inicial abre com "Jogar" desabilitado e "Novo mundo" pronto.
    pub(super) fn init_shell(&mut self) {
        match ensure_legacy_migrated(Path::new(WORLDS_DIR), Path::new(SAVE_PATH)) {
            Ok(Some(entry)) => println!(
                "Save antigo migrado (copiado, original preservado): {} em {}",
                entry.name,
                entry.save_path.display()
            ),
            Ok(None) => {}
            Err(e) => eprintln!("Migracao do save antigo falhou (original intacto): {e}"),
        }
        if Path::new(SETTINGS_PATH).exists() {
            self.settings = Settings::load(Path::new(SETTINGS_PATH));
        } else {
            // Primeira vez com a casca: o áudio que ele já configurou
            // (M, [ ], N) entra nas configurações novas.
            self.settings.apply_audio(self.audio.config);
        }
        self.apply_settings(false);
        // Atualizador: consulta o manifesto em fundo (sem travar a
        // abertura); sem release/rede, o jogo segue na versão atual.
        self.updater = crate::updater::UpdateInbox::new(crate::updater::check_in_background());
        // Dados vanilla (lang/receitas) assados em fundo uma vez.
        std::thread::spawn(|| {
            let _ = crate::vanilla_data::global();
        });
        self.refresh_worlds();
        self.screen = ShellScreen::Title;
        self.menu_nav = MenuNav::new(title_buttons(16.0 / 9.0, !self.worlds.is_empty()).len());
    }

    pub(super) fn refresh_worlds(&mut self) {
        #[cfg(feature = "qa-end-native")]
        let deferred = std::env::var_os("TECHCRAFT_QA_END_TRAIL_DEFERRED_ROOT").map(PathBuf::from);
        #[cfg(not(feature = "qa-end-native"))]
        let deferred: Option<PathBuf> = None;
        #[cfg(feature = "qa-end-native")]
        let ship_deferred = std::env::var_os("TECHCRAFT_QA_END_SHIP_DEFERRED_ROOT").map(PathBuf::from);
        #[cfg(not(feature = "qa-end-native"))]
        let ship_deferred: Option<PathBuf> = None;
        self.refresh_worlds_at(Path::new(WORLDS_DIR), deferred.as_deref(), ship_deferred.as_deref());
    }

    fn refresh_worlds_at(&mut self, worlds: &Path, trail_deferred: Option<&Path>, ship_deferred: Option<&Path>) {
        self.worlds = list_worlds(worlds);
        let hide_trail = trail_deferred.is_some_and(|root| native_city_qa_scope(worlds, root));
        let hide_ship = ship_deferred.is_some_and(|root| native_city_qa_scope(worlds, root));
        if hide_trail || hide_ship {
            self.worlds.retain(|entry| !(hide_trail && entry.slug == "qa-travessia-do-end")
                && !(hide_ship && entry.slug == "qa-navio-do-end"));
        }
        if self.world_selected >= self.worlds.len() {
            self.world_selected = self.worlds.len().saturating_sub(1);
        }
        // Mantém a janela da lista contendo a seleção.
        if self.world_selected < self.worlds_scroll {
            self.worlds_scroll = self.world_selected;
        }
        if self.world_selected >= self.worlds_scroll + WORLD_ROWS_VISIBLE {
            self.worlds_scroll = self.world_selected + 1 - WORLD_ROWS_VISIBLE;
        }
    }

    /// Aplica as configurações ao jogo de verdade: preset/raio no
    /// streaming e na GPU, áudio no motor, dificuldade pacífica remove
    /// hostis vivos. Salva em disco se pedido.
    pub(super) fn apply_settings(&mut self, save: bool) {
        self.settings = self.settings.clone().clamped();
        self.config.preset = self.settings.preset;
        self.config.radius = self.settings.radius;
        self.streamer.set_radius(self.settings.radius);
        if let Some(gfx) = &mut self.gfx {
            gfx.apply_graphics_settings(self.config.settings());
        }
        self.audio.apply_config(self.settings.audio_config());
        self.apply_fullscreen();
        if self.settings.difficulty == Difficulty::Peaceful {
            self.mobs.retain(|m| !m.def().hostile);
            for state in &mut self.inactive {
                state.mobs.retain(|m| !m.def().hostile);
            }
        }
        if save {
            self.settings.save(Path::new(SETTINGS_PATH));
        }
    }

    /// Aplica o estado de tela cheia das configurações na janela
    /// (borderless no monitor atual), só quando difere do já
    /// aplicado. Sem janela ainda (arranque) não faz nada: a janela
    /// nasce no estado certo em `resumed`. O resize que o winit
    /// dispara na troca reconfigura a surface/HUD pelo caminho
    /// normal; o mouse capturado é recapturado para não soltar.
    pub(super) fn apply_fullscreen(&mut self) {
        if self.fullscreen_applied == Some(self.settings.fullscreen) {
            return;
        }
        let Some(window) = self.gfx.as_ref().map(|gfx| gfx.window.clone()) else {
            return;
        };
        if self.settings.fullscreen {
            window.set_fullscreen(Some(Fullscreen::Borderless(
                window.current_monitor(),
            )));
        } else {
            window.set_fullscreen(None);
        }
        self.fullscreen_applied = Some(self.settings.fullscreen);
        if self.grabbed {
            self.set_grab(true);
        }
        window.request_redraw();
    }

    /// F11: alterna a tela cheia, aplica na janela e persiste nas
    /// configurações (a linha TELA CHEIA mostra o mesmo estado).
    pub(super) fn toggle_fullscreen(&mut self) {
        let on = self.settings.toggle_fullscreen();
        self.apply_settings(true);
        println!(
            "Tela cheia {} (F11 alterna; persiste nas configuracoes).",
            if on { "ligada" } else { "desligada" }
        );
    }

    /// Depois das teclas rápidas (P, +/-, M, [ ], N): o que mudou no
    /// jogo volta para as configurações e persiste.
    pub(super) fn sync_settings_from_game(&mut self) {
        self.settings.preset = self.config.preset;
        self.settings.radius = self.config.radius;
        self.settings.apply_audio(self.audio.config);
        self.settings.save(Path::new(SETTINGS_PATH));
    }

    /// Dano de origem hostil (mob, projétil, chefe, explosão) passa
    /// pela dificuldade. Queda, lava, fogo e fome não mudam.
    pub(super) fn hostile_damage(&self, amount: f32) -> f32 {
        amount * self.settings.difficulty.hostile_damage_multiplier()
    }

    pub(super) fn in_title_background(&self) -> bool {
        match self.screen {
            ShellScreen::Title
            | ShellScreen::Worlds
            | ShellScreen::Create
            | ShellScreen::Loading => true,
            ShellScreen::Settings | ShellScreen::Error => !self.settings_from_pause,
            _ => false,
        }
    }

    /// Câmera do panorama: orbita devagar sobre o spawn do mundo de
    /// fundo, olhando para o terreno. Leve: mesmo raio de chunks.
    pub(super) fn panorama_camera(&self) -> (Vec3, Vec3) {
        let t = self.start.elapsed().as_secs_f32() * 0.045;
        let center = self.world_spawn;
        let eye = Vec3::new(
            center.x + t.cos() * 20.0,
            center.y + 11.0 + (t * 0.7).sin() * 2.0,
            center.z + t.sin() * 20.0,
        );
        let target = Vec3::new(center.x, center.y + 1.0, center.z);
        (eye, (target - eye).normalized())
    }

    /// Coleta resultados do atualizador (consulta e download).
    /// Chamado TODO frame no RedrawRequested, em qualquer tela —
    /// inclusive na inicial, onde o botão precisa nascer.
    pub(super) fn poll_updater(&mut self) {
        match self.updater.poll() {
            crate::updater::UpdatePoll::Available => {
                // O ATUALIZAR entra no topo da pilha: desloca a
                // seleção para o mesmo botão continuar selecionado.
                if self.screen == ShellScreen::Title {
                    self.menu_nav.selected += 1;
                }
            }
            crate::updater::UpdatePoll::Done(exe) => {
                if crate::updater::relaunch(&exe).is_ok() {
                    std::process::exit(0);
                }
            }
            crate::updater::UpdatePoll::Error(message) => {
                crate::diag::warn(&format!("atualizador: {message}"));
            }
            crate::updater::UpdatePoll::None => {}
        }
    }

    fn buttons_for(&self, aspect: f32) -> Vec<MenuButton> {
        match self.screen {
            ShellScreen::Title => {
                let update = self.updater.button_label();
                title_buttons_with_update(
                    aspect,
                    !self.worlds.is_empty(),
                    update.as_ref().map(|(label, enabled)| (label.as_str(), *enabled)),
                )
            }
            ShellScreen::Worlds => {
                if self.confirm_delete {
                    confirm_delete_buttons(aspect)
                } else {
                    worlds_buttons(aspect, !self.worlds.is_empty())
                }
            }
            ShellScreen::Create => create_buttons(aspect),
            ShellScreen::Settings => settings_buttons(aspect),
            ShellScreen::Paused => pause_buttons(aspect),
            ShellScreen::Death => death_buttons(aspect),
            ShellScreen::Error => error_buttons(aspect),
            ShellScreen::Playing | ShellScreen::Loading => Vec::new(),
        }
    }

    fn hover_index(&self, buttons: &[MenuButton]) -> Option<usize> {
        buttons
            .iter()
            .position(|b| b.enabled && b.rect.contains(self.mouse_ndc))
    }

    /// Geometria da tela da casca atual (vazia jogando).
    pub(super) fn shell_hud(&self, aspect: f32) -> Vec<HudVertex> {
        let buttons = self.buttons_for(aspect);
        let hover = self.hover_index(&buttons);
        let selected = self.menu_nav.selected.min(buttons.len().saturating_sub(1));
        match self.screen {
            ShellScreen::Playing => Vec::new(),
            ShellScreen::Title => build_title_screen(
                aspect,
                &buttons,
                selected,
                hover,
                self.start.elapsed().as_secs_f32(),
            ),
            ShellScreen::Loading => {
                let (message, progress) = match &self.loading {
                    Some(loading) => (
                        loading.message.as_str(),
                        1.0 - (loading.frames_left as f32 / 4.0).clamp(0.0, 1.0),
                    ),
                    None => ("CARREGANDO", 0.5),
                };
                build_loading_screen(aspect, message, progress)
            }
            ShellScreen::Paused => build_menu_screen(
                aspect,
                "PAUSADO",
                "O mundo parou - Esc volta",
                &buttons,
                selected,
                hover,
            ),
            ShellScreen::Death => {
                build_death_screen(aspect, &self.death_message, &buttons, selected, hover)
            }
            ShellScreen::Error => build_menu_screen(
                aspect,
                &self.error_title,
                &self.error_message,
                &buttons,
                selected,
                hover,
            ),
            ShellScreen::Worlds => self.worlds_hud(aspect, &buttons, selected, hover),
            ShellScreen::Create => self.create_hud(aspect, &buttons, selected, hover),
            ShellScreen::Settings => self.settings_hud(aspect, &buttons, selected, hover),
        }
    }

    fn worlds_hud(
        &self,
        aspect: f32,
        buttons: &[MenuButton],
        selected: usize,
        hover: Option<usize>,
    ) -> Vec<HudVertex> {
        // Geometria pura em `shell::build_worlds_screen` (estilo do
        // menu principal, prévia headless e testes de layout).
        let rows: Vec<WorldRowView> = self
            .worlds
            .iter()
            .skip(self.worlds_scroll)
            .take(WORLD_ROWS_VISIBLE)
            .map(|entry| WorldRowView {
                name: entry.name.clone(),
                detail: format!(
                    "{} - {} - {} - {}",
                    entry.mode.as_deref().unwrap_or("modo ?"),
                    entry
                        .seed
                        .map(|seed| format!("seed {seed}"))
                        .unwrap_or_else(|| "seed ?".to_string()),
                    entry.date_text(),
                    entry.size_text()
                ),
            })
            .collect();
        let selected_row = self
            .world_selected
            .checked_sub(self.worlds_scroll)
            .filter(|row| *row < rows.len());
        let hover_row = world_row_rects(aspect)
            .iter()
            .position(|rect| rect.contains(self.mouse_ndc))
            .filter(|row| *row < rows.len());
        let confirm_text = if self.confirm_delete {
            self.worlds
                .get(self.world_selected)
                .map(|entry| format!("Apagar {} para sempre?", entry.name))
        } else {
            None
        };
        build_worlds_screen(
            aspect,
            &rows,
            selected_row,
            hover_row,
            buttons,
            selected,
            hover,
            confirm_text.as_deref(),
        )
    }

    fn create_hud(
        &self,
        aspect: f32,
        buttons: &[MenuButton],
        selected: usize,
        hover: Option<usize>,
    ) -> Vec<HudVertex> {
        let name = if self.create_name.is_empty() {
            "Mundo novo".to_string()
        } else {
            self.create_name.clone()
        };
        let seed = if self.create_seed.is_empty() {
            "(aleatória)".to_string()
        } else {
            self.create_seed.clone()
        };
        let mode = format!("< {} >", self.create_mode.name());
        build_create_screen(
            aspect,
            [&name, &seed, &mode],
            self.create_focus,
            buttons,
            selected,
            hover,
        )
    }

    fn settings_hud(
        &self,
        aspect: f32,
        buttons: &[MenuButton],
        _selected: usize,
        hover: Option<usize>,
    ) -> Vec<HudVertex> {
        // Geometria pura em `shell::build_settings_screen` (testável e
        // com prévia headless); aqui só entram os valores atuais.
        let rows: Vec<(String, String)> = SettingId::ALL
            .iter()
            .map(|id| {
                (
                    id.label().to_string(),
                    format!("< {} >", self.settings.value_text(*id)),
                )
            })
            .collect();
        let hover_row = settings_row_rects(aspect)
            .iter()
            .position(|rect| rect.contains(self.mouse_ndc));
        let back = buttons
            .first()
            .cloned()
            .unwrap_or_else(|| settings_buttons(aspect).remove(0));
        build_settings_screen(
            aspect,
            &rows,
            self.settings_selected,
            hover_row,
            &back,
            hover == Some(0),
        )
    }
}

impl App {
    pub(super) fn goto(&mut self, screen: ShellScreen) {
        self.bow_draw.cancel();
        self.eating.cancel();
        self.shield.cancel();
        self.screen = screen;
        self.confirm_delete = false;
        let aspect = self
            .gfx
            .as_ref()
            .map(|g| g.config.width as f32 / g.config.height.max(1) as f32)
            .unwrap_or(16.0 / 9.0);
        self.menu_nav = MenuNav::new(self.buttons_for(aspect).len());
        self.keys.clear();
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
    }

    pub(super) fn show_error(&mut self, title: &str, message: String, back: ShellScreen) {
        self.error_title = title.to_string();
        self.error_message = message;
        self.error_return = back;
        self.settings_from_pause = back == ShellScreen::Paused;
        self.set_grab(false);
        self.goto(ShellScreen::Error);
    }

    pub(super) fn start_loading(&mut self, message: &str, pending: PendingAction) {
        self.loading = Some(LoadingState {
            message: message.to_string(),
            frames_left: 4,
            pending,
        });
        self.set_grab(false);
        self.goto(ShellScreen::Loading);
    }

    /// Chamado depois de desenhar o frame de carregamento: a tela
    /// aparece de verdade antes do trabalho pesado (abrir/criar mundo).
    pub(super) fn shell_after_draw(&mut self) {
        if self.screen != ShellScreen::Loading {
            return;
        }
        let Some(loading) = &mut self.loading else {
            self.goto(ShellScreen::Title);
            return;
        };
        if loading.frames_left > 0 {
            loading.frames_left -= 1;
            return;
        }
        let loading = self.loading.take().expect("conferido acima");
        match loading.pending {
            PendingAction::Dimension => {
                self.goto(ShellScreen::Playing);
                self.set_grab(true);
            }
            PendingAction::Open(entry) => self.open_world(entry),
            PendingAction::Create { name, seed, mode } => {
                let qa_root = std::env::var_os(NATIVE_CITY_QA_ROOT_ENV);
                let local_jar = std::env::var_os("TECHCRAFT_JAVA_REF");
                let experimental_new_world = cfg!(feature = "experimental-end-new-world")
                    && std::env::var(EXPERIMENTAL_SHIP_ENV).as_deref() == Ok("1");
                let worlds = Path::new(WORLDS_DIR);
                let require_ship = experimental_new_world && qa_root.is_none() &&
                    std::env::var(REQUIRE_SHIP_ENV).as_deref() == Ok("1");
                if let Some(jar) = end_ship_jar(
                    worlds, qa_root.as_deref().map(Path::new),
                    local_jar.as_deref().map(Path::new), experimental_new_world, crate::texpack::java_roots,
                ) {
                    match start_end_ship_worker(seed, jar) {
                        Ok(result) => {
                            self.loading = Some(LoadingState {
                                pending: PendingAction::CreateShip { name, seed, mode, result, worlds: worlds.to_owned(), require_ship },
                                ..loading
                            });
                            return;
                        }
                        Err(err) => eprintln!("End nativo: mantendo a recompensa legada ({err})"),
                    }
                }
                if require_ship {
                    self.show_error("NAVIO NÃO PREPARADO",
                        "O catálogo local não pôde ser aberto. Nenhum mundo foi criado. Confira a instalação Java e tente novamente.".into(),
                        ShellScreen::Create);
                } else {
                    self.prepare_spring_or_publish(worlds, &name, seed, mode, None);
                }
            }
            PendingAction::CreateShip { name, seed, mode, result, worlds, require_ship } => {
                match result.try_recv() {
                    Ok(None) if require_ship => self.show_error("NAVIO NÃO PREPARADO",
                        "Não foi confirmado um navio com o catálogo local nesta seed. Nenhum mundo foi criado. Tente outra seed ou confira o Java 1.21.1.".into(),
                        ShellScreen::Create),
                    Ok(proof) => self.prepare_spring_or_publish(&worlds, &name, seed, mode, proof),
                    Err(TryRecvError::Empty) => {
                        self.loading = Some(LoadingState {
                            pending: PendingAction::CreateShip { name, seed, mode, result, worlds, require_ship },
                            ..loading
                        });
                    }
                    Err(TryRecvError::Disconnected) if require_ship => {
                        self.show_error("NAVIO NÃO PREPARADO", "A preparação foi interrompida. Nenhum mundo foi criado. Tente novamente.".into(), ShellScreen::Create);
                    }
                    Err(TryRecvError::Disconnected) => {
                        eprintln!("End nativo: mantendo a recompensa legada (worker encerrado)");
                        self.prepare_spring_or_publish(&worlds, &name, seed, mode, None);
                    }
                }
            }
            #[cfg(feature = "experimental-natural-springs")]
            PendingAction::CreateSpring {name,seed,mode,result,worlds,ship} => {
                match result.try_recv() {
                    Ok(Ok(prepared)) => self.publish_spring_world(&worlds,&name,seed,mode,ship,prepared),
                    Ok(Err(err)) => {
                        eprintln!("Piloto de nascente: {err:?}");
                        self.show_error("NASCENTE NÃO PREPARADA",
                            format!("{err} Nenhum mundo foi criado. Tente outra seed."),ShellScreen::Create);
                    }
                    Err(TryRecvError::Empty) => self.loading=Some(LoadingState {
                        pending:PendingAction::CreateSpring {name,seed,mode,result,worlds,ship}, ..loading
                    }),
                    Err(TryRecvError::Disconnected) => self.show_error("NASCENTE NÃO PREPARADA",
                        "O worker foi interrompido. Nenhum mundo foi criado.".into(),ShellScreen::Create),
                }
            }
        }
    }

    fn prepare_spring_or_publish(
        &mut self, worlds:&Path, name:&str, seed:u64, mode:GameMode,
        proof:Option<VerifiedShipPlan>,
    ) {
        #[cfg(feature = "experimental-natural-springs")]
        if std::env::var_os("TECHCRAFT_NASCENTES_NOVO_MUNDO").as_deref()==Some(std::ffi::OsStr::new("1")) {
            self.start_spring_creation(worlds,name,seed,mode,proof);
            return;
        }
        self.publish_world_creation(worlds,name,seed,mode,proof);
    }

    #[cfg(feature = "experimental-natural-springs")]
    fn spring_scope(worlds:&Path)->bool {
        let Ok(resolved)=worlds.canonicalize() else{return false;};
        let Some(parent)=resolved.parent() else{return false;};
        resolved.file_name().and_then(|name|name.to_str())==Some(WORLDS_DIR)
            && parent.file_name().and_then(|name|name.to_str())==Some("mundo-nascentes-piloto")
            && worlds.symlink_metadata().is_ok_and(|m|m.is_dir() && !m.file_type().is_symlink())
            && worlds.parent().and_then(|p|if p.as_os_str().is_empty(){std::env::current_dir().ok().and_then(|p|p.canonicalize().ok())}else{p.canonicalize().ok()})
                .is_some_and(|p|p==parent)
    }

    #[cfg(feature = "experimental-natural-springs")]
    fn start_spring_creation(
        &mut self, worlds:&Path, name:&str, seed:u64, mode:GameMode, ship:Option<VerifiedShipPlan>
    ) {
        if !Self::spring_scope(worlds) {
            self.show_error("PILOTO FORA DA PASTA",
                "O piloto só cria mundos novos na pasta descartável mundo-nascentes-piloto/mundos. Nenhum mundo foi criado.".into(),ShellScreen::Create);
            return;
        }
        let (tx,result)=mpsc::channel();
        let started=std::thread::Builder::new().name("nascente-mundo-novo".into()).spawn(move||{
            let _=tx.send(crate::spring_pilot::prepare_new_world(seed));
        });
        if started.is_err() {
            self.show_error("NASCENTE NÃO PREPARADA","Não foi possível iniciar a preparação. Nenhum mundo foi criado.".into(),ShellScreen::Create);
            return;
        }
        self.start_loading("Preparando nascente natural (piloto)",
            PendingAction::CreateSpring {name:name.to_owned(),seed,mode,result,worlds:worlds.to_owned(),ship});
    }

    #[cfg(feature = "experimental-natural-springs")]
    fn publish_spring_world(
        &mut self, worlds:&Path, name:&str, seed:u64, mode:GameMode, ship:Option<VerifiedShipPlan>,
        prepared:crate::spring_pilot::PreparedSpringWorld,
    ) {
        if !Self::spring_scope(worlds) || prepared.seed()!=seed {
            self.show_error("NASCENTE NÃO PREPARADA","Resultado incompatível com a criação. Nenhum mundo foi criado.".into(),ShellScreen::Create);
            return;
        }
        let entry=match crate::shell::create_world_entry(worlds,name,seed,mode.name()) {
            Ok(entry)=>entry,
            Err(err)=>{
                self.show_error("NÃO DEU PARA CRIAR O MUNDO",format!("ERRO DE ARQUIVO: {err}"),ShellScreen::Create);
                return;
            }
        };
        let (sources,writes,checks)=(prepared.source_count(),prepared.written_blocks().len(),prepared.arrival_checks());
        let (spawn,chunks)=prepared.into_initial();
        self.new_game_with_initial(seed,mode,spawn,Some(chunks));
        self.current_world=Some(entry);
        if !self.save_game_with_new_city(ship) {return;}
        self.refresh_worlds_at(worlds,None,None);
        self.goto(ShellScreen::Playing);
        self.set_grab(true);
        println!("SPRING_PILOT_CREATED seed={seed} sources={sources} writes={writes} arrival_checks={checks}");
    }

    fn publish_world_creation(
        &mut self, worlds: &Path, name: &str, seed: u64, mode: GameMode,
        proof: Option<VerifiedShipPlan>,
    ) {
        match self.create_world_with_proof(worlds, name, seed, mode, proof) {
            Ok(true) => {}
            Ok(false) => return, // save já exibiu o erro
            Err(e) => {
                self.show_error("NÃO DEU PARA CRIAR O MUNDO", e, ShellScreen::Create);
                return;
            }
        }
        self.refresh_worlds();
        self.goto(ShellScreen::Playing);
        self.set_grab(true);
        println!("Mundo criado: seed {seed}, modo {}", mode.name());
    }

    #[cfg(test)]
    pub(super) fn create_world_from_menu(
        &mut self, worlds: &Path, name: &str, seed: u64, mode: GameMode,
        qa_root: Option<&Path>, local_jar: Option<&Path>, experimental_new_world: bool,
    ) -> Result<bool, String> {
        let proof = end_ship_jar(worlds, qa_root, local_jar, experimental_new_world, Vec::new)
            .and_then(|jar| prepare_end_ship(seed, &jar));
        self.create_world_with_proof(worlds, name, seed, mode, proof)
    }

    fn create_world_with_proof(
        &mut self, worlds: &Path, name: &str, seed: u64, mode: GameMode,
        proof: Option<VerifiedShipPlan>,
    ) -> Result<bool, String> {
        let spawn = crate::generation::find_dry_spawn(seed)
            .ok_or("SEM PONTO SEGURO NESTA SEED. TENTE OUTRA SEED.")?;
        let entry = crate::shell::create_world_entry(worlds, name, seed, mode.name())
            .map_err(|e| format!("ERRO DE ARQUIVO: {e}"))?;
        self.new_game(seed, mode, spawn);
        self.current_world = Some(entry);
        Ok(self.save_game_with_new_city(proof))
    }

    fn open_world(&mut self, entry: WorldEntry) {
        if entry.save_path.exists() {
            match self.load_save_from(&entry.save_path.clone()) {
                Ok(()) => {
                    let mut entry = entry;
                    entry.seed = Some(self.base_seed);
                    entry.mode = Some(self.survival.mode.name().to_string());
                    let _ = write_world_meta(&entry);
                    // Lançador de QA opt-in, restrito ao mundo sintético.
                    // A cadência e a IA usam exatamente o caminho normal.
                    if entry.name == "QA esqueleto e parede"
                        && self.base_seed == 20261215
                        && self.settings.difficulty.hostile_cap() > 0
                        && self.world.dimension == crate::dimension::Dimension::Overworld
                        && std::env::var_os("TECHCRAFT_QA_ESQUELETO").as_deref()
                            == Some(std::ffi::OsStr::new("1"))
                    {
                        let cell=crate::math::IVec3::new(8,141,4);
                        if self.world.is_resident(cell) && !self.world.is_solid(cell) {
                            self.mobs.push(crate::mobs::Mob::new(
                                crate::mobs::MobKind::Skeleton,
                                crate::math::Vec3::new(8.5,141.0,4.5), 18239,
                            ));
                        }
                    }
                    if entry.name == "QA creeper e cobertura"
                        && self.base_seed == 20261215
                        && self.settings.difficulty.hostile_cap() > 0
                        && self.world.dimension == crate::dimension::Dimension::Overworld
                        && std::env::var_os("TECHCRAFT_QA_CREEPER").as_deref()
                            == Some(std::ffi::OsStr::new("1"))
                    {
                        let origin = crate::math::Vec3::new(8.5, 141.0, 4.5);
                        let cell = origin.block_pos();
                        if self.world.is_resident(cell) && !self.world.is_solid(cell) {
                            self.mobs.push(crate::mobs::Mob::new(
                                crate::mobs::MobKind::Creeper, origin, 18247,
                            ));
                        }
                    }
                    if entry.name == "QA arco e cobertura"
                        && self.base_seed == 20261215
                        && self.world.dimension == crate::dimension::Dimension::Overworld
                        && std::env::var_os("TECHCRAFT_QA_ARCO").as_deref()
                            == Some(std::ffi::OsStr::new("1"))
                    {
                        for (x, id) in [(4.5, 173), (10.5, 174)] {
                            let target = crate::math::Vec3::new(x, 141.0, 4.5);
                            let cell = target.block_pos();
                            if self.world.is_resident(cell) && !self.world.is_solid(cell) {
                                self.mobs.push(crate::mobs::Mob::new(
                                    crate::mobs::MobKind::Sheep, target, id,
                                ));
                            }
                        }
                    }
                    if matches!(entry.name.as_str(), "QA escudo e ataque frontal" | "QA secundária e escudo")
                        && self.base_seed == 20261215
                        && self.settings.difficulty.hostile_cap() > 0
                        && self.world.dimension == crate::dimension::Dimension::Overworld
                        && std::env::var_os("TECHCRAFT_QA_ESCUDO").as_deref()
                            == Some(std::ffi::OsStr::new("1"))
                    {
                        let origin = crate::math::Vec3::new(8.5, 141.0, 4.5);
                        let cell = origin.block_pos();
                        if self.world.is_resident(cell) && !self.world.is_solid(cell) {
                            self.mobs.push(crate::mobs::Mob::new(
                                crate::mobs::MobKind::Skeleton, origin, 18251,
                            ));
                        }
                    }
                    self.current_world = Some(entry);
                    self.goto(ShellScreen::Playing);
                    self.set_grab(true);
                }
                Err(message) => {
                    // Save corrompido: avisa sem apagar nem sobrescrever.
                    self.show_error(
                        "NÃO DEU PARA ABRIR O MUNDO",
                        format!("{message} - O ARQUIVO FICOU INTACTO"),
                        ShellScreen::Worlds,
                    );
                }
            }
        } else {
            // Pasta criada mas ainda sem save (ex.: fechou no meio):
            // nasce um mundo novo com a seed/modo do meta.
            let seed = entry.seed.unwrap_or_else(entropy_seed);
            let mode = if entry.mode.as_deref() == Some("criativo") {
                GameMode::Creative
            } else {
                GameMode::Survival
            };
            let Some(spawn) = crate::generation::find_dry_spawn(seed) else {
                self.show_error("NÃO DEU PARA ABRIR O MUNDO", "SEM PONTO SEGURO NESTA SEED. NENHUM SAVE FOI ALTERADO.".into(), ShellScreen::Worlds);
                return;
            };
            self.new_game(seed, mode, spawn);
            self.current_world = Some(entry);
            if !self.save_game() { return; }
            self.refresh_worlds();
            self.goto(ShellScreen::Playing);
            self.set_grab(true);
        }
    }

    /// Mundo novo do zero com seed/modo escolhidos: reseta dimensões,
    /// jogador, survival, entidades e streaming. O panorama do título
    /// é substituído por este mundo.
    pub(super) fn new_game(&mut self, seed: u64, mode: GameMode, spawn: (i32,i32,i32)) {
        self.new_game_with_initial(seed,mode,spawn,None);
    }

    fn new_game_with_initial(&mut self, seed:u64, mode:GameMode,
        (spawn_x,spawn_y,spawn_z):(i32,i32,i32), initial:Option<Vec<crate::chunk::Chunk>>) {
        self.magic_qa=None;
        self.phantom_timing = None;
        self.phantom_qa = None;
        self.phantom_clock_trial = None;
        self.attack_cooldown = 0.0;
        self.eating = crate::eating::EatingUse::default();
        self.furnace_clock.reset();
        self.boats = crate::boat::BoatFleet::default();
        self.carts = crate::minecart::CartFleet::default();
        self.horses = crate::horse::HorseFleet::new(seed);
        self.campfires = crate::campfire::Campfires::default();
        self.campfire_view.clear();
        self.cod = crate::cod::CodFleet::default();
        self.base_seed = seed;
        self.replace_city_profile(None);
        self.shulker_session=None;
        self.shulker_box_open=None;
        self.hopper_qa_open=None;
        self.world = World::new(seed);
        // Mesmo centro e ordem de prime do mundo normal. Somente o
        // piloto oferece chunks naturais completos já validados antes
        // da criação; não aplica uma proposta em um mundo vivo.
        if let Some(chunks)=initial {
            for chunk in chunks {self.world.insert_chunk(chunk);}
        }
        self.particles.clear();
        // Âncoras de copa do mundo anterior não emitem no novo.
        self.amb_copas.clear();
        self.inactive = vec![
            DimensionState::new(seed, Dimension::Infernal),
            DimensionState::new(seed, Dimension::Final),
        ];
        #[cfg(feature="experimental-jukebox")]
        self.bind_jukebox_catalogs();
        self.portal_travel = PortalTravel::default();
        self.streamer = ChunkStreamer::new(StreamConfig {
            radius: self.config.radius,
            unload_margin: 1,
            load_budget: self.config.load_budget,
        });
        let primed = self.streamer.prime(
            &mut self.world,
            ChunkPos::from_world(spawn_x, spawn_z),
            2,
        );
        let spawn_y = spawn_y as f32;
        let spawn = Vec3::new(spawn_x as f32 + 0.5, spawn_y, spawn_z as f32 + 0.5);
        self.spawn = spawn;
        self.world_spawn = spawn;
        self.compass_frame.set(None);
        self.compass_time = 0.0;
        self.swim_audio.reset();
        self.player = Player::new(spawn);
        self.survival = SurvivalState::new();
        self.nausea_camera = Default::default();
        self.survival.mode = mode;
        self.survival.enchant_seed = seed ^ 0xE7C4_2026_1212;
        self.breaking = Breaking::default();
        self.drops.clear();
        self.falling=crate::falling_blocks::FallingRuntime::default();
        self.orbs.clear();
        self.detach_pig();
        self.mobs.clear();
        self.farm_clock = 0;
        self.farm_acc = 0.0;
        self.farm_active = false;
        self.spawner = Spawner::new(seed);
        self.furnaces.clear();
        self.chests.clear();
        self.enchanting.clear();
        self.anvils.clear();
        self.brewing.clear();
        self.drink = None;
        self.fluids = FluidSystem::new();
        self.redstone = Redstone::new();
        self.tech = TechState::new();
        self.village = VillageState::default();
        self.endgame = EndgameState::default();
        self.structures = StructureState::default();
        self.weather = Weather::new(seed);
        self.lightning_pos = None;
        self.day = DayCycle {
            day_length_secs: self.config.day_length_secs,
            ..DayCycle::default()
        };
        self.farm_rng = FarmRng::new(seed);
        // Ecossistema: mundo novo nasce sem estado (versão 0 = ainda
        // sem arquivo; a primeira gravação já sai v17 se a chave
        // estiver ligada, sem backup de arquivo inexistente).
        self.eco_iniciar(None, 0);
        self.fall_peak_y = spawn_y;
        self.was_on_ground = false;
        self.audio_prev_health = 20.0;
        self.close_ui();
        self.stream_epoch = self.stream_epoch.wrapping_add(1);
        if let Some(gfx) = &mut self.gfx {
            gfx.clear_chunks();
        }
        self.mesh_queue.clear();
        self.mesh_queued.clear();
        self.mesh_version.clear();
        self.mesh_ready.clear();
        for pos in primed {
            self.horses.spawn_chunk(&self.world, pos);
            self.campfire_view.load(&self.world,pos);
            self.cod.spawn_chunk(&self.world,pos);
            self.queue_mesh(pos);
        }
    }

    fn create_world(&mut self) {
        let name = if self.create_name.trim().is_empty() {
            "Mundo novo".to_string()
        } else {
            self.create_name.trim().to_string()
        };
        let seed = parse_seed(&self.create_seed, entropy_seed());
        let message = format!("Criando {name}");
        self.start_loading(
            &message,
            PendingAction::Create { name, seed, mode: self.create_mode },
        );
    }

    pub(super) fn save_and_title(&mut self) {
        if self.screen == ShellScreen::Death {
            // Salva já renascido no spawn, não morto no lugar da morte.
            self.apply_respawn_position();
        }
        if !self.save_game() { return; }
        self.refresh_worlds();
        self.set_grab(false);
        self.goto(ShellScreen::Title);
    }

    fn apply_respawn_position(&mut self) {
        if self.world.dimension != Dimension::Overworld {
            self.swap_to_dimension(Dimension::Overworld);
        }
        let mut probe = probe_bed_respawn(&self.world, self.spawn);
        let primed_bed = probe == BedRespawnProbe::Unknown;
        self.swim_audio.reset();
        self.player.vel = Vec3::ZERO;
        if primed_bed {
            // Cama gerada e não editada não vem no save. Use só o
            // prime normal de chegada, antes de liberar a câmera.
            self.player.pos = self.spawn;
            self.reset_streaming_around_player();
            probe = probe_bed_respawn(&self.world, self.spawn);
        }
        let landing = match probe {
            BedRespawnProbe::NotBed => self.spawn,
            BedRespawnProbe::Ready(pos) => pos,
            BedRespawnProbe::Missing => {
                println!("Sua cama não existe mais. Renasceu no spawn do mundo.");
                self.spawn = self.world_spawn;
                self.world_spawn
            }
            BedRespawnProbe::Obstructed => {
                println!("Sua cama está bloqueada. Renasceu no spawn do mundo.");
                self.world_spawn
            }
            BedRespawnProbe::Unknown => {
                println!("Não foi possível verificar a cama. Renasceu no spawn do mundo.");
                self.world_spawn
            }
        };
        self.player.pos = landing;
        self.fall_peak_y = landing.y;
        if !primed_bed || !matches!(probe, BedRespawnProbe::Ready(_)) {
            self.reset_streaming_around_player();
        }
    }

    pub(super) fn respawn_player(&mut self) {
        self.apply_respawn_position();
        self.goto(ShellScreen::Playing);
        self.set_grab(true);
    }

    /// Morte: drops e XP caem no lugar, vida/fome resetam, e a tela de
    /// morte espera a decisão (renascer ou salvar e sair). O mundo
    /// para enquanto a tela está aberta.
    pub(super) fn on_player_death(&mut self) {
        self.nausea_camera = Default::default();
        self.detach_vehicle();
        self.player.on_ladder = false;
        self.drink = None;
        println!("Você morreu.");
        let death_pos = self.player.pos;
        let xp_dropped = self.survival.experience.die();
        if xp_dropped > 0 {
            for mut orb in split_xp_orbs(xp_dropped, death_pos + Vec3::new(0.0, 0.5, 0.0)) {
                orb.pickup_delay = 2.0;
                self.orbs.push(orb);
            }
        }
        self.drops.extend(crate::drops::player_death_drops(
            &mut self.survival, &mut self.craft_grid, &mut self.cpu_grid,
            &mut self.cursor_stack, death_pos,
        ));
        let enchanting_stacks = self.take_enchant_menu_stacks();
        self.drops.extend(enchanting_stacks.into_iter().flatten().map(|stack| {
            let mut drop = DroppedItem::new(
                stack, death_pos + Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 2.0, 0.0),
            );
            drop.pickup_delay = 1.0;
            drop
        }));
        self.death_message = format!(
            "Nível {} - seus itens ficaram onde você caiu",
            self.survival.experience.level
        );
        self.close_ui();
        self.set_grab(false);
        self.audio.play(Sound::Hurt, 1.0);
        self.goto(ShellScreen::Death);
    }

    /// Ativa um botão da casca. Devolve true se é para sair do jogo.
    fn activate(&mut self, id: ButtonId) -> bool {
        self.audio.play(Sound::UiClick, 0.8);
        match id {
            ButtonId::Play => {
                self.refresh_worlds();
                self.goto(ShellScreen::Worlds);
            }
            ButtonId::NewWorld => {
                self.create_name = String::new();
                self.create_seed = String::new();
                self.create_mode = GameMode::Survival;
                self.create_focus = 0;
                self.goto(ShellScreen::Create);
            }
            ButtonId::Settings => {
                self.settings_from_pause = self.screen == ShellScreen::Paused;
                self.settings_selected = 0;
                self.goto(ShellScreen::Settings);
            }
            ButtonId::Quit => return true,
            ButtonId::Back => match self.screen {
                ShellScreen::Settings => {
                    if self.settings_from_pause {
                        self.goto(ShellScreen::Paused);
                    } else {
                        self.goto(ShellScreen::Title);
                    }
                }
                ShellScreen::Error => {
                    let back = self.error_return;
                    self.goto(back);
                }
                _ => self.goto(ShellScreen::Title),
            },
            ButtonId::OpenWorld => {
                if let Some(entry) = self.worlds.get(self.world_selected).cloned() {
                    let message = format!("Abrindo {}", entry.name);
                    self.start_loading(&message, PendingAction::Open(entry));
                }
            }
            ButtonId::DeleteWorld => {
                if !self.worlds.is_empty() {
                    self.confirm_delete = true;
                    self.menu_nav = MenuNav::new(2);
                }
            }
            ButtonId::ConfirmDelete => {
                if let Some(entry) = self.worlds.get(self.world_selected).cloned() {
                    match delete_world(Path::new(WORLDS_DIR), &entry.slug) {
                        Ok(true) => println!("Mundo apagado: {}", entry.name),
                        Ok(false) => println!("Mundo nao apagado: {}", entry.name),
                        Err(e) => eprintln!("Falha ao apagar mundo: {e}"),
                    }
                    if self
                        .current_world
                        .as_ref()
                        .map(|c| c.slug == entry.slug)
                        .unwrap_or(false)
                    {
                        self.current_world = None;
                    }
                }
                self.confirm_delete = false;
                self.refresh_worlds();
                self.goto(ShellScreen::Worlds);
            }
            ButtonId::CancelDelete => {
                self.confirm_delete = false;
                self.goto(ShellScreen::Worlds);
            }
            ButtonId::CreateWorld => self.create_world(),
            ButtonId::ModeToggle => {
                self.create_mode = self.create_mode.toggle();
            }
            ButtonId::Continue => {
                self.goto(ShellScreen::Playing);
                self.set_grab(true);
            }
            ButtonId::SaveAndTitle => self.save_and_title(),
            ButtonId::Respawn => self.respawn_player(),
            ButtonId::Title => {
                self.set_grab(false);
                self.goto(ShellScreen::Title);
            }
            ButtonId::Update => {
                self.updater.start_download();
            }
        }
        false
    }

    /// Teclado nas telas da casca. Devolve true se é para sair.
    pub(super) fn shell_key(&mut self, code: KeyCode) -> bool {
        let aspect = self
            .gfx
            .as_ref()
            .map(|g| g.config.width as f32 / g.config.height.max(1) as f32)
            .unwrap_or(16.0 / 9.0);
        match self.screen {
            ShellScreen::Playing | ShellScreen::Loading => false,
            ShellScreen::Create => self.create_key(code),
            ShellScreen::Settings => self.settings_key(code),
            ShellScreen::Worlds if !self.confirm_delete => self.worlds_key(code, aspect),
            _ => {
                let buttons = self.buttons_for(aspect);
                self.menu_nav.count = buttons.len();
                self.menu_nav.clamp();
                match code {
                    KeyCode::ArrowUp | KeyCode::KeyW => self.menu_nav.move_by(-1),
                    KeyCode::ArrowDown | KeyCode::KeyS => self.menu_nav.move_by(1),
                    KeyCode::Enter | KeyCode::Space => {
                        if let Some(button) = buttons.get(self.menu_nav.selected) {
                            if button.enabled {
                                return self.activate(button.id);
                            }
                        }
                    }
                    KeyCode::Escape => match self.screen {
                        ShellScreen::Paused => return self.activate(ButtonId::Continue),
                        ShellScreen::Worlds => self.goto(ShellScreen::Title),
                        ShellScreen::Error => {
                            let back = self.error_return;
                            self.goto(back);
                        }
                        _ => {}
                    },
                    _ => {}
                }
                false
            }
        }
    }

    fn worlds_key(&mut self, code: KeyCode, aspect: f32) -> bool {
        match code {
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.world_selected = self.world_selected.saturating_sub(1);
                self.refresh_worlds();
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                if !self.worlds.is_empty() {
                    self.world_selected =
                        (self.world_selected + 1).min(self.worlds.len() - 1);
                }
                self.refresh_worlds();
            }
            KeyCode::Enter => return self.activate(ButtonId::OpenWorld),
            KeyCode::KeyN => return self.activate(ButtonId::NewWorld),
            KeyCode::Delete => return self.activate(ButtonId::DeleteWorld),
            KeyCode::Escape => self.goto(ShellScreen::Title),
            KeyCode::Tab => {
                let buttons = self.buttons_for(aspect);
                self.menu_nav.count = buttons.len();
                self.menu_nav.move_by(1);
            }
            _ => {}
        }
        false
    }

    fn create_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Escape => self.goto(ShellScreen::Worlds),
            KeyCode::Tab | KeyCode::ArrowDown => {
                self.create_focus = (self.create_focus + 1) % 5;
            }
            KeyCode::ArrowUp => {
                self.create_focus = (self.create_focus + 4) % 5;
            }
            KeyCode::Enter => match self.create_focus {
                2 => self.create_mode = self.create_mode.toggle(),
                3 => return self.activate(ButtonId::CreateWorld),
                4 => self.goto(ShellScreen::Worlds),
                _ => self.create_focus += 1,
            },
            KeyCode::ArrowLeft | KeyCode::ArrowRight if self.create_focus == 2 => {
                self.create_mode = self.create_mode.toggle();
            }
            KeyCode::Backspace => match self.create_focus {
                0 => {
                    self.create_name.pop();
                }
                1 => {
                    self.create_seed.pop();
                }
                _ => {}
            },
            KeyCode::Space if self.create_focus == 0 => {
                if self.create_name.len() < 32 && !self.create_name.is_empty() {
                    self.create_name.push(' ');
                }
            }
            KeyCode::Minus if self.create_focus == 1 => {
                if self.create_seed.is_empty() {
                    self.create_seed.push('-');
                }
            }
            _ => {
                if let Some(ch) = key_char(code) {
                    match self.create_focus {
                        0 if self.create_name.len() < 32 => {
                            // Nome com caixa normal: primeira letra de
                            // cada palavra maiúscula, resto minúscula.
                            let upper = self.create_name.is_empty()
                                || self.create_name.ends_with(' ');
                            self.create_name.push(if upper {
                                ch
                            } else {
                                ch.to_ascii_lowercase()
                            });
                        }
                        1 if self.create_seed.len() < 24 => {
                            self.create_seed.push(ch.to_ascii_lowercase());
                        }
                        _ => {}
                    }
                }
            }
        }
        false
    }

    fn settings_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Escape | KeyCode::Enter => {
                if code == KeyCode::Enter {
                    self.adjust_setting(1);
                } else if self.settings_from_pause {
                    self.goto(ShellScreen::Paused);
                } else {
                    self.goto(ShellScreen::Title);
                }
            }
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.settings_selected =
                    (self.settings_selected + SettingId::ALL.len() - 1) % SettingId::ALL.len();
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                self.settings_selected =
                    (self.settings_selected + 1) % SettingId::ALL.len();
            }
            KeyCode::ArrowLeft | KeyCode::KeyA => self.adjust_setting(-1),
            KeyCode::ArrowRight | KeyCode::KeyD => self.adjust_setting(1),
            _ => {}
        }
        false
    }

    fn adjust_setting(&mut self, dir: i32) {
        if let Some(id) = SettingId::ALL.get(self.settings_selected).copied() {
            self.settings.adjust(id, dir);
            self.apply_settings(true);
            self.audio.play(Sound::UiClick, 0.6);
        }
    }

    /// Clique esquerdo nas telas da casca. Devolve true se é para sair.
    pub(super) fn shell_click(&mut self) -> bool {
        let aspect = self
            .gfx
            .as_ref()
            .map(|g| g.config.width as f32 / g.config.height.max(1) as f32)
            .unwrap_or(16.0 / 9.0);
        // Linhas/campos primeiro (ficam acima dos botões no desenho).
        match self.screen {
            ShellScreen::Worlds if !self.confirm_delete => {
                for (row, rect) in world_row_rects(aspect).into_iter().enumerate() {
                    if rect.contains(self.mouse_ndc) {
                        if let Some(entry) = self.worlds.get(self.worlds_scroll + row) {
                            let index = self.worlds_scroll + row;
                            if index == self.world_selected {
                                return self.activate(ButtonId::OpenWorld);
                            }
                            self.world_selected = index;
                            let _ = entry;
                            self.audio.play(Sound::UiClick, 0.6);
                            return false;
                        }
                    }
                }
            }
            ShellScreen::Create => {
                for (i, rect) in create_field_rects(aspect).into_iter().enumerate() {
                    if rect.contains(self.mouse_ndc) {
                        self.create_focus = i;
                        if i == 2 {
                            self.create_mode = self.create_mode.toggle();
                        }
                        self.audio.play(Sound::UiClick, 0.6);
                        return false;
                    }
                }
            }
            ShellScreen::Settings => {
                for (i, rect) in settings_row_rects(aspect).into_iter().enumerate() {
                    if rect.contains(self.mouse_ndc) {
                        self.settings_selected = i;
                        // Metade esquerda diminui, direita aumenta.
                        let (cx, _) = rect.center();
                        self.adjust_setting(if self.mouse_ndc.0 < cx { -1 } else { 1 });
                        return false;
                    }
                }
            }
            _ => {}
        }
        let buttons = self.buttons_for(aspect);
        for (i, button) in buttons.iter().enumerate() {
            if button.enabled && button.rect.contains(self.mouse_ndc) {
                self.menu_nav.selected = i;
                return self.activate(button.id);
            }
        }
        false
    }

    pub(super) fn shell_wheel(&mut self, lines: i32) {
        match self.screen {
            ShellScreen::Worlds if !self.confirm_delete && !self.worlds.is_empty() => {
                let next = (self.world_selected as i32 + lines.signum())
                    .clamp(0, self.worlds.len() as i32 - 1);
                self.world_selected = next as usize;
                self.refresh_worlds();
            }
            ShellScreen::Settings => {
                let n = SettingId::ALL.len() as i32;
                self.settings_selected =
                    ((self.settings_selected as i32 + lines.signum()).rem_euclid(n)) as usize;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests_end_creation_worker {
    use super::*;

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
            Self(std::env::temp_dir().join(format!("tc-end-worker-{}-{}", std::process::id(), now.as_nanos())))
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
    }

    fn start_waiting(app: &mut App, worlds: &Path, result: Receiver<Option<VerifiedShipPlan>>) {
        app.start_loading("Criando teste", PendingAction::CreateShip {
            name: "Teste End".into(), seed: 81, mode: GameMode::Survival,
            worlds: worlds.to_owned(), result, require_ship: false,
        });
    }

    #[test]
    fn travessia_recusada_some_so_do_menu_qa_e_reaparece_sem_apagar_o_save() {
        let dir = Scratch::new();
        let root = dir.0.join(NATIVE_CITY_QA_DIR);
        let worlds = root.join(WORLDS_DIR);
        let trail = crate::shell::create_world_entry(
            &worlds, "QA Travessia do End", 6, GameMode::Survival.name()).unwrap();
        let person = dir.0.join("pessoal").join(WORLDS_DIR);
        let outside = crate::shell::create_world_entry(
            &person, "QA Travessia do End", 9, GameMode::Survival.name()).unwrap();
        let neighbor = crate::shell::create_world_entry(
            &worlds, "Mundo de controle", 7, GameMode::Survival.name()).unwrap();
        assert_eq!(trail.slug, "qa-travessia-do-end");
        assert_eq!(outside.slug, trail.slug);
        let corrupt = [0, 1, 2, 3];
        std::fs::write(&trail.save_path, corrupt).unwrap();
        let trail_meta = std::fs::read(trail.dir.join(crate::shell::WORLD_META_FILE)).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.refresh_worlds_at(&person, Some(&root), None);
        assert_eq!(app.worlds[0].slug, outside.slug);
        app.refresh_worlds_at(&worlds, Some(&root), None);
        app.goto(ShellScreen::Worlds);
        assert_eq!(app.worlds.len(), 1);
        assert_eq!(app.worlds[0].slug, neighbor.slug);
        assert!(!app.shell_key(KeyCode::Enter));
        for _ in 0..8 { app.shell_after_draw(); }
        assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
        assert_eq!(app.current_world.as_ref().unwrap().slug, neighbor.slug);
        assert_eq!(std::fs::read(&trail.save_path).unwrap(), corrupt);
        assert_eq!(std::fs::read(trail.dir.join(crate::shell::WORLD_META_FILE)).unwrap(), trail_meta);
        // Simula uma cópia boa recuperada na próxima execução: a
        // condição vem do lançador, nunca de um veto persistido.
        let (x, y, z) = crate::generation::find_dry_spawn(6).unwrap();
        let spawn = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        let mut survival = SurvivalState::new();
        survival.mode = GameMode::Survival;
        let player = crate::save::PlayerSave::new(spawn, 0., 0., spawn, survival);
        let recovered = dir.0.join("copia-recuperada.dvxl");
        crate::save::save_game(&World::new(6), &player, &HashMap::new(), &recovered).unwrap();
        std::fs::copy(recovered, &trail.save_path).unwrap();
        app.refresh_worlds_at(&worlds, None, None);
        assert_eq!(app.worlds.len(), 2);
        app.goto(ShellScreen::Worlds);
        app.world_selected = app.worlds.iter().position(|entry| entry.slug == trail.slug).unwrap();
        assert!(!app.shell_key(KeyCode::Enter));
        for _ in 0..8 { app.shell_after_draw(); }
        assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
        assert_eq!(app.current_world.as_ref().unwrap().slug, trail.slug);
        assert_eq!(app.base_seed, 6);
        println!("END_TRAIL_MENU_FALLBACK_OK hidden=1 other_open=1 outside_unchanged=1 reappears=1");
    }

    #[cfg(feature = "qa-end-native")]
    #[test]
    #[ignore = "precisa da cópia temporária do pacote consolidado"]
    fn navio_recusado_mantem_estacoes_e_nascentes_no_menu() {
        let root = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_SHIP_REFUSAL_ROOT").unwrap());
        let worlds = root.join(WORLDS_DIR);
        let outside = Scratch::new();
        let personal = outside.0.join(WORLDS_DIR);
        let external_ship = crate::shell::create_world_entry(
            &personal, "QA Navio do End", 9, GameMode::Survival.name()).unwrap();
        let ship = list_worlds(&worlds).into_iter().find(|entry| entry.slug == external_ship.slug).unwrap();
        let ship_bytes = std::fs::read(&ship.save_path).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.refresh_worlds_at(&personal, None, Some(&root));
        assert_eq!(app.worlds[0].slug, external_ship.slug);
        app.refresh_worlds_at(&worlds, None, Some(&root));
        assert!(!app.worlds.iter().any(|e| e.slug == ship.slug));
        assert!(app.worlds.iter().any(|e| e.slug == "qa-travessia-do-end"));
        for (slug, seed) in [("qa-recipientes-e-bigorna", 42081), ("qa-duas-nascentes", 23)] {
            app.goto(ShellScreen::Worlds);
            app.world_selected = app.worlds.iter().position(|e| e.slug == slug).unwrap();
            let save = app.worlds[app.world_selected].save_path.clone();
            let before = std::fs::read(&save).unwrap();
            assert!(!app.shell_key(KeyCode::Enter));
            for _ in 0..8 { app.shell_after_draw(); }
            assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
            assert_eq!(app.current_world.as_ref().unwrap().slug, slug);
            assert_eq!(app.base_seed, seed);
            assert_eq!(std::fs::read(save).unwrap(), before);
        }
        app.refresh_worlds_at(&worlds, None, None);
        assert!(app.worlds.iter().any(|e| e.slug == ship.slug));
        assert_eq!(std::fs::read(&ship.save_path).unwrap(), ship_bytes);
        println!("END_SHIP_MENU_FALLBACK_OK hidden=1 other_open=2 trail_visible=1 outside_visible=1 reappears=1");
    }

    #[test]
    fn end_worker_pending_keeps_render_pump_open_then_disconnect_falls_back_once() {
        let dir = Scratch::new();
        let worlds = dir.0.join("mundos");
        let (producer, result) = mpsc::channel();
        let mut app = App::build(AudioEngine::silent_for_test);
        start_waiting(&mut app, &worlds, result);
        for _ in 0..32 { app.shell_after_draw(); }
        assert_eq!(app.screen, ShellScreen::Loading);
        assert!(app.loading.is_some() && app.current_world.is_none() && !worlds.exists());
        drop(producer);
        for _ in 0..8 { app.shell_after_draw(); }
        assert_eq!(app.screen, ShellScreen::Playing);
        assert!(app.loading.is_none() && app.city_profile.is_none());
        assert_eq!(list_worlds(&worlds).len(), 1);
        assert!(app.current_world.as_ref().unwrap().save_path.is_file());
    }

    #[test]
    fn mundo_livre_exigindo_navio_recusa_falhas_sem_criar_ou_tocar_saves() {
        for disconnected in [false, true] {
            let dir = Scratch::new();
            let worlds = dir.0.join(WORLDS_DIR);
            let neighbor = crate::shell::create_world_entry(
                &worlds, "Controle existente", 7, GameMode::Survival.name()).unwrap();
            crate::save::save_world(&World::new(7), &neighbor.save_path).unwrap();
            let bytes = std::fs::read(&neighbor.save_path).unwrap();
            let (producer, result) = mpsc::channel();
            let mut app = App::build(AudioEngine::silent_for_test);
            app.start_loading("Criando teste", PendingAction::CreateShip {
                name: "Novo".into(), seed: 81, mode: GameMode::Survival,
                worlds: worlds.clone(), result, require_ship: true,
            });
            for _ in 0..12 { app.shell_after_draw(); }
            assert_eq!(app.screen, ShellScreen::Loading);
            if !disconnected { producer.send(None).unwrap(); }
            drop(producer);
            for _ in 0..8 { app.shell_after_draw(); }
            assert_eq!(app.screen, ShellScreen::Error);
            assert_eq!(app.error_return, ShellScreen::Create);
            assert!(app.error_message.contains("Nenhum mundo foi criado"));
            assert!(app.current_world.is_none());
            assert_eq!(list_worlds(&worlds).len(), 1);
            assert_eq!(std::fs::read(&neighbor.save_path).unwrap(), bytes);
        }
        println!("END_REQUIRED_FAIL_CLOSED_OK cases=2 new_worlds=0 unchanged=2");
    }

    #[test]
    fn end_discovery_uses_local_reference_only_when_opted_in() {
        let dir = Scratch::new();
        let worlds = dir.0.join("mundos");
        let first = dir.0.join("instalacao customizada");
        let fallback = dir.0.join("instalacao padrao");
        let release = |root: &Path, version: &str| {
            root.join("versions").join(version).join(format!("{version}.jar"))
        };
        for path in [release(&first, "1.21.8"), release(&fallback, "1.21.1")] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            // Marcador de descoberta; a validade do conteúdo é do worker.
            std::fs::write(path, []).unwrap();
        }
        let roots = || vec![PathBuf::from("relative"), first.clone(), fallback.clone()];
        let never = || panic!("descobriu instalação sem autorização");
        assert!(end_ship_jar(&worlds, None, None, false, never).is_none());
        assert!(end_ship_jar(&worlds, Some(&dir.0), None, true, never).is_none());
        assert!(end_ship_jar(&worlds, None, Some(Path::new("relative.jar")), true, never).is_none());

        let expected = release(&fallback, "1.21.1");
        assert_eq!(end_ship_jar(&worlds, None, None, true, roots), Some(expected.clone()));
        let override_path = release(&first, "1.21.8");
        assert_eq!(end_ship_jar(&worlds, None, Some(&override_path), true, never),
            Some(override_path.clone()));

        let qa = dir.0.join(NATIVE_CITY_QA_DIR);
        let qa_worlds = qa.join(WORLDS_DIR);
        std::fs::create_dir_all(&qa_worlds).unwrap();
        assert_eq!(end_ship_jar(&qa_worlds, Some(&qa), Some(&expected), false, never),
            Some(expected.clone()));
        assert!(end_ship_jar(&qa_worlds, Some(&qa), None, true, never).is_none());
        assert!(end_ship_jar(&worlds, Some(&qa), Some(&expected), true, never).is_none());

        std::fs::remove_file(&expected).unwrap();
        assert!(end_ship_jar(&worlds, None, None, true, roots).is_none());
        println!("END_LOCAL_DISCOVERY_OK opt_in=1 reference=1 no_other_version=1 isolated=1 explicit=1");
    }

    #[test]
    #[ignore = "precisa de TECHCRAFT_TEST_END_FIXTURE sintética"]
    fn end_worker_creates_a_native_save_from_the_loading_screen() {
        let jar = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").unwrap());
        let dir = Scratch::new();
        let worlds = dir.0.join("mundos");
        let neighbor_dir = dir.0.join("legado").join(WORLDS_DIR);
        let neighbor = crate::shell::create_world_entry(
            &neighbor_dir, "Mundo anterior", 7, GameMode::Survival.name(),
        ).unwrap();
        crate::save::save_world(&World::new(7), &neighbor.save_path).unwrap();
        let previous = std::fs::read(&neighbor.save_path).unwrap();
        let install = dir.0.join("minecraft");
        let installed = install.join("versions/1.21.1/1.21.1.jar");
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::copy(jar, &installed).unwrap();
        let jar = end_ship_jar(&worlds, None, None, true, || vec![install]).unwrap();
        assert_eq!(jar, installed);
        let result = start_end_ship_worker(81, jar).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        start_waiting(&mut app, &worlds, result);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while app.screen == ShellScreen::Loading && std::time::Instant::now() < until {
            app.shell_after_draw();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
        let entry = app.current_world.as_ref().unwrap();
        let (profile, loaded) = crate::save::end_city_profile::CityProfile::open_native(&entry.dir).unwrap();
        assert!(profile.plan().ship_rewards_only());
        assert_eq!(loaded.player.unwrap().survival.mode, GameMode::Survival);
        assert_eq!(list_worlds(&worlds).len(), 1);
        println!("END_ASYNC_MENU_OK seed=81");
        assert_eq!(std::fs::read(&neighbor.save_path).unwrap(), previous);
        assert!(crate::save::load_game(&neighbor.save_path).is_ok());
        println!("END_DISCOVERED_MENU_OK seed=81 native=1 legacy_unchanged=1");

        // Uma nova sessão, sem o catálogo na instalação e sem F7,
        // deve abrir pelo mesmo menu que abre os mundos legados.
        let entry = entry.clone();
        let encoded = profile.plan().to_persisted_bytes().unwrap();
        std::fs::remove_file(installed).unwrap();
        let mut reopened = App::build(AudioEngine::silent_for_test);
        reopened.open_world(entry.clone());
        assert_eq!(reopened.screen, ShellScreen::Playing, "{}", reopened.error_message);
        let plan = reopened.city_profile.as_ref().unwrap().plan();
        assert_eq!(plan.to_persisted_bytes().unwrap(), encoded);
        assert_eq!(reopened.world.dimension, Dimension::Overworld);
        assert!(reopened.world.item_frames().is_empty());
        reopened.travel_through_final_portal();
        assert_eq!(reopened.world.dimension, Dimension::Final);
        let chunks: Vec<_> = plan.marker_chunks().collect();
        assert!(!chunks.is_empty());
        for &chunk in &chunks {
            reopened.world.ensure_chunk(chunk);
        }
        assert_eq!(reopened.world.item_frames().len(), 1);
        let frame = reopened.world.item_frames()[0];
        assert!(frame.is_supported(&reopened.world));
        assert_eq!(frame.state, crate::item_frame::FrameState::Elytra);
        // Esta sonda testa persistência e recompensa, não mede o percurso
        // até a cabine. A bancada da travessia cobre a caminhada.
        assert!(reopened.attack_ship_frame(frame.center() + frame.normal() * 0.80, frame.normal() * -1.));
        assert_eq!(reopened.world.item_frames()[0].state, crate::item_frame::FrameState::Empty);
        assert_eq!(reopened.drops.iter().filter(|d| d.stack.item == ITEM_ELYTRA).count(), 1);
        assert!(reopened.save_game(), "{}", reopened.error_message);
        let mut from_end = App::build(AudioEngine::silent_for_test);
        from_end.open_world(entry);
        assert_eq!(from_end.screen, ShellScreen::Playing, "{}", from_end.error_message);
        assert_eq!(from_end.world.dimension, Dimension::Final);
        for chunk in chunks {
            from_end.world.ensure_chunk(chunk);
        }
        assert_eq!(from_end.world.item_frames().len(), 1);
        assert_eq!(from_end.world.item_frames()[0].state, crate::item_frame::FrameState::Empty);
        assert!(from_end.attack_ship_frame(frame.center() + frame.normal() * 0.80, frame.normal() * -1.));
        assert_eq!(from_end.world.item_frames()[0].state,crate::item_frame::FrameState::Removed);
        assert_eq!(from_end.drops.iter().filter(|d| d.stack.item == crate::item::ITEM_ITEM_FRAME).count(),1);
        assert_eq!(from_end.drops.iter().filter(|d| d.stack.item == ITEM_ELYTRA).count(), 1);
        assert_eq!(std::fs::read(&neighbor.save_path).unwrap(), previous);
        println!("END_ORDINARY_REOPEN_OK seed=81 reopens=2 frame=1 elytra=1 legacy_unchanged=1");
    }
}

#[cfg(test)]
mod tests_nascente_menu {
    use super::*;
    use crate::{block::{is_water, BlockId}, math::IVec3, raycast::raycast_solid};

    const MOUTH: IVec3 = IVec3::new(161,29,70);
    const FOOT: Vec3 = Vec3::new(165.5,19.,72.5);

    fn open_named_spring(app: &mut App, root: &Path, name: &str) {
        open_spring_in_mode(app, root, name, GameMode::Creative);
    }

    fn open_spring_in_mode(app: &mut App, root: &Path, name: &str, mode: GameMode) {
        app.goto(ShellScreen::Worlds);
        app.worlds = list_worlds(&root.join("mundos"));
        app.world_selected = app.worlds.iter().position(|entry|
            entry.name == name).unwrap();
        assert!(!app.shell_key(KeyCode::Enter));
        assert_eq!(app.screen,ShellScreen::Loading);
        for _ in 0..5 { app.shell_after_draw(); }
        assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_title);
        assert_eq!(app.survival.mode, mode);
        assert!(app.phantom_qa.is_none() && app.city_profile.is_none());
    }

    #[test]
    #[ignore = "precisa do save criado pelo preparador da caverna profunda"]
    fn caverna_profunda_abre_do_menu_caminha_acende_e_reabre() {
        use crate::{block::{AIR, TORCH}, item::ITEM_TORCH};
        const START: Vec3 = Vec3::new(-45.5, 26., 18.5);
        let root = std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_DEEP_CAVE_WORLD").unwrap());
        let worlds = root.join("mundos");
        let prepared = list_worlds(&worlds).into_iter()
            .find(|entry| entry.name == "QA Caverna Profunda").unwrap();
        let original_bytes = std::fs::read(&prepared.save_path).unwrap();
        let fixture = crate::save::load_game(&prepared.save_path).unwrap();
        let mut player = fixture.player.unwrap();
        player.survival.mode = GameMode::Survival;
        let name = "QA Caverna Sobrevivencia";
        let entry = crate::shell::create_world_entry(&worlds, name, 7, GameMode::Survival.name()).unwrap();
        crate::save::save_game(&fixture.world, &player, &HashMap::new(), &entry.save_path).unwrap();

        let mut app = App::build(AudioEngine::silent_for_test);
        // Reproduz o pico de outro mundo, acima da caverna.
        app.fall_peak_y = START.y + 112.;
        app.was_on_ground = false;
        open_spring_in_mode(&mut app, &root, name, GameMode::Survival);
        assert_eq!(app.world.seed, 7);
        assert_eq!(app.player.pos, START);
        let facing = app.player.look_dir();
        assert!(facing.x.max(facing.z) > 0.99);
        let stack = app.held_stack().unwrap();
        assert_eq!((stack.item, stack.count), (ITEM_TORCH, 64));

        let dry = |app: &App| {
            assert!(!app.player.flying && !app.player.in_water && !app.player.in_lava);
            assert!(!app.player.eyes_inside_wall(&app.world));
            assert!((app.player.pos.y - START.y).abs() < 0.02);
        };
        let health = app.survival.health;
        app.keys.insert(KeyCode::KeyW);
        for _ in 0..24 {
            app.update(0.05);
            assert_eq!(app.survival.health, health, "um save não herda a queda do mundo anterior");
            assert_eq!(app.screen, ShellScreen::Playing);
            assert!(!app.survival.is_dead());
            dry(&app);
        }
        app.keys.remove(&KeyCode::KeyW);
        let moved = (app.player.pos - START).length();
        assert!((4.0..6.0).contains(&moved));

        let ahead = (app.player.pos + facing * 1.5).block_pos();
        assert_eq!(app.world.get_block(ahead), AIR);
        let light_before = app.world.get_light(ahead).1;
        let aim = Vec3::new(ahead.x as f32 + 0.5, ahead.y as f32 - 0.01,
            ahead.z as f32 + 0.5) - app.player.eye();
        app.player.yaw = (-aim.x).atan2(-aim.z);
        app.player.pitch = aim.y.atan2(aim.x.hypot(aim.z));
        app.use_right(true);
        assert_eq!(app.world.get_block(ahead), TORCH, "a tocha não foi assentada");
        let light = app.world.get_light(ahead).1;
        assert!(light > light_before);
        assert_eq!(app.held_stack().unwrap().count, stack.count - 1);

        let pose = (app.player.pos, app.player.yaw, app.player.pitch);
        let path = app.current_world.as_ref().unwrap().save_path.clone();
        app.goto(ShellScreen::Paused);
        assert!(!app.activate(ButtonId::SaveAndTitle));
        assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
        let saved = crate::save::load_game(&path).unwrap().world;
        let modified = saved.chunk_positions();
        assert_eq!(modified.len(), 1, "só deve ser gravado o chunk da tocha");
        let pos = modified[0];
        let clean = crate::generation::generate_chunk(7, pos);
        let saved = saved.chunk(pos).unwrap();
        assert_eq!(saved.blocks().iter().zip(clean.blocks()).filter(|(a,b)| a != b).count(), 1);
        app.fall_peak_y = START.y + 112.;
        app.was_on_ground = false;
        open_spring_in_mode(&mut app, &root, name, GameMode::Survival);
        assert_eq!((app.player.pos, app.player.yaw, app.player.pitch), pose);
        app.update(0.05);
        assert_eq!(app.survival.health, health, "salvar e reabrir não simula uma queda");
        assert_eq!(app.held_stack().unwrap().count, stack.count - 1);
        assert_eq!(std::fs::read(&prepared.save_path).unwrap(), original_bytes);
        assert_eq!(app.world.get_block(ahead), TORCH);
        assert_eq!(app.world.get_light(ahead).1, light);
        dry(&app);
        println!("DEEP_CAVE_APP_OK seed=7 y=-38 moved={moved:.2} light={light} edited_blocks=1 health_preserved=1");
    }

    fn open_from_list(app: &mut App, root: &Path) {
        open_named_spring(app, root, "QA Nascente Subterranea");
        assert_eq!(app.world.seed,7);
        assert_eq!(app.player.pos,FOOT);
    }

    fn water_window(app: &App) -> Vec<(IVec3,BlockId)> {
        (MOUTH.y-16..=MOUTH.y+3).flat_map(|y|
            (MOUTH.z-12..=MOUTH.z+12).flat_map(move |z|
                (MOUTH.x-12..=MOUTH.x+12).filter_map(move |x| {
                    let p=IVec3::new(x,y,z);
                    assert!(app.world.is_resident(p),"janela sem chunk em {p:?}");
                    let b=app.world.get_block(p);
                    is_water(b).then_some((p,b))
                })
            )
        ).collect()
    }

    fn with_fall_in_view(app:&App, snapshot:&[(IVec3,BlockId)]) -> usize {
        let eye=app.player.eye();
        let aim=app.player.look_dir();
        snapshot.iter().filter(|(p,_)| {
            let point=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
            let ray=point-eye;
            ray.length()<10. && ray.normalized().dot(aim)>0.92
                && crate::fluid::water_flow_direction(&app.world,*p).y < -1e-6
                && raycast_solid(&app.world,eye,ray.normalized(),ray.length()).is_none()
        }).count()
    }

    #[test]
    #[ignore = "precisa do mundo temporário criado pelo preparador da dupla"]
    fn duas_nascentes_no_menu_salvam_na_segunda_vista_sem_alagar() {
        const FIRST: Vec3 = Vec3::new(17.5, 26., 115.5);
        const SECOND: Vec3 = Vec3::new(17.5, 27., 118.5);
        const SEED: u64 = 23;
        let root = std::path::PathBuf::from(
            std::env::var_os("TECHCRAFT_TEST_SPRING_PAIR_ROOT").unwrap());
        let worlds = root.join("mundos");
        let control = crate::shell::create_world_entry(
            &worlds, "QA controle intocado", 19, GameMode::Survival.name()).unwrap();
        crate::save::save_world(&World::new(19), &control.save_path).unwrap();
        let control_before = std::fs::read(&control.save_path).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        open_named_spring(&mut app, &root, "QA Duas Nascentes");
        assert_eq!(app.world.seed, SEED);
        assert_eq!(app.player.pos, FIRST);
        let save_path = app.current_world.as_ref().unwrap().save_path.clone();
        let old_bytes = std::fs::read(&save_path).unwrap();

        // Compara com a geração limpa para contar só a água dessas
        // duas bocas, não a água natural que já estava na caverna.
        let edited = crate::save::load_world(&save_path).unwrap().chunk_positions();
        assert_eq!(edited.len(), 4);
        let mut new_water = Vec::new();
        for pos in edited {
            use crate::chunk::{CHUNK_SIZE, WORLD_HEIGHT};
            let original = crate::generation::generate_chunk(SEED, pos);
            let current = app.world.chunk(pos).expect("chunk da nascente não carregado");
            let (ox, oz) = pos.origin();
            for y in 0..WORLD_HEIGHT {
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let b = current.get(x, y, z);
                        if is_water(b) && original.get(x, y, z) != b {
                            new_water.push((IVec3::new(ox + x, y, oz + z), b));
                        }
                    }
                }
            }
        }
        assert_eq!(new_water.len(), 71);
        let column = |z| new_water.iter().copied().filter(|(p, _)|
            p.x == 15 && p.z == z && p.y <= 37).collect::<Vec<_>>();
        let first = column(113);
        let second = column(116);
        assert!(with_fall_in_view(&app, &first) >= 3);
        let mut walked = None;
        for t in 0..80 {
            let delta = SECOND - app.player.pos;
            let wish = Vec3::new(delta.x, 0., delta.z);
            app.player.update(&app.world, wish * 4.,
                t >= 2 && wish.length() > 0.3, false, 0.05);
            assert!(!app.player.in_water && !app.player.head_in_water && !app.player.in_lava);
            if (app.player.pos - SECOND).length() < 0.15 && app.player.on_ground {
                walked = Some(t + 1);
                break;
            }
        }
        assert_eq!(walked, Some(23));
        let aim = Vec3::new(15.5, 33.5, 116.5) - app.player.eye();
        app.player.yaw = (-aim.x).atan2(-aim.z);
        app.player.pitch = aim.y.atan2(aim.x.hypot(aim.z));
        let visible = with_fall_in_view(&app, &second);
        assert!(visible >= 3, "sem visão da segunda boca: {visible}");
        let pose = (app.player.pos, app.player.yaw, app.player.pitch);
        let snapshot = |app: &App| -> std::collections::BTreeMap<_, _> {
            app.world.chunk_positions().into_iter().map(|pos| {
                (pos, app.world.chunk(pos).unwrap().blocks().to_vec())
            }).collect()
        };
        let initial = snapshot(&app);

        app.goto(ShellScreen::Paused);
        assert!(!app.activate(ButtonId::SaveAndTitle));
        assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
        assert_ne!(std::fs::read(&save_path).unwrap(), old_bytes);
        open_named_spring(&mut app, &root, "QA Duas Nascentes");
        assert_eq!((app.player.pos, app.player.yaw, app.player.pitch), pose);
        // As duas vistas ficam no mesmo chunk. Exija o mesmo conjunto
        // de vizinhos e o mesmo terreno, não só os IDs da água nova.
        let reopened = snapshot(&app);
        assert!(reopened.len() >= 9);
        assert!(reopened == initial, "o menu reabriu um terreno diferente");
        for _ in 0..1200 { app.fluids.tick(&mut app.world, 0.05); }
        assert!(snapshot(&app) == reopened, "a água alterou o terreno após reabrir");
        assert!(new_water.iter().all(|&(pos,id)| app.world.get_block(pos) == id));
        assert_eq!(with_fall_in_view(&app, &second), visible);
        assert_eq!(std::fs::read(&control.save_path).unwrap(), control_before);
        println!("SPRING_PAIR_MENU_OK seed={SEED} writes=71 walk_ticks=23 reopen_ticks=1200 visible={visible}");
    }

    #[test]
    #[ignore = "precisa de uma região temporária preparada pelo executável de QA"]
    fn nascente_regional_abre_salva_e_mantem_bocas_alternativas() {
        const SOURCES:[IVec3;2]=[IVec3::new(184,30,59),IVec3::new(217,29,61)];
        let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_REGION_WORLD").unwrap());
        let name="QA Nascente de Regiao";
        let mut app=App::build(AudioEngine::silent_for_test);
        open_named_spring(&mut app,&root,name);
        assert_eq!(app.world.seed,7);
        assert_eq!(app.player.pos,Vec3::new(186.5,31.,58.5));
        let snapshot=|app:&App|std::collections::BTreeMap::<_,_>::from_iter(
            app.world.chunk_positions().into_iter().map(|p|(p,app.world.chunk(p).unwrap().blocks().to_vec())));
        let check_water=|app:&App| {
            assert!(!is_water(app.world.get_block(app.player.eye().block_pos())));
            assert!(!is_water(app.world.get_block(app.player.pos.block_pos())));
            for pos in SOURCES {
                assert!(app.world.is_resident(pos));
                assert_eq!(app.world.get_block(pos),crate::block::WATER);
            }
            for pos in [IVec3::new(219,32,46),IVec3::new(222,33,46)] {
                assert!(app.world.is_resident(pos));
                assert!(!is_water(app.world.get_block(pos)));
            }
        };
        check_water(&app);
        // Mede apenas água introduzida pelo preparador, sem presumir
        // em que face a boca natural da caverna encontrou a saída.
        let save_path=app.current_world.as_ref().unwrap().save_path.clone();
        let edited=crate::save::load_world(&save_path).unwrap().chunk_positions();
        let mut first_fall=Vec::new();
        for pos in edited {
            let prior=crate::generation::generate_chunk(7,pos);
            let current=app.world.chunk(pos).unwrap();
            let (ox,oz)=pos.origin();
            for y in 0..crate::chunk::WORLD_HEIGHT {
                for z in 0..crate::chunk::CHUNK_SIZE {
                    for x in 0..crate::chunk::CHUNK_SIZE {
                        let id=current.get(x,y,z);
                        if is_water(id) && prior.get(x,y,z)!=id {
                            first_fall.push((IVec3::new(ox+x,y,oz+z),id));
                        }
                    }
                }
            }
        }
        assert_eq!(first_fall.len(),21);
        let visible=with_fall_in_view(&app,&first_fall);
        assert!(visible>=2,"a pose não mostra a queda: {visible}");
        let pose=(app.player.pos,app.player.yaw,app.player.pitch);
        let before=snapshot(&app);
        app.goto(ShellScreen::Paused);
        assert!(!app.activate(ButtonId::SaveAndTitle));
        assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_title);
        open_named_spring(&mut app,&root,name);
        assert_eq!((app.player.pos,app.player.yaw,app.player.pitch),pose);
        assert!(snapshot(&app)==before);
        for _ in 0..1200 { app.fluids.tick(&mut app.world,0.05); }
        assert!(snapshot(&app)==before);
        check_water(&app);
        assert_eq!(with_fall_in_view(&app,&first_fall),visible);
        println!("SPRING_REGION_APP_OK seed=7 sources=2 verified_chunks={} visible={visible} reopen_ticks=1200",before.len());
    }

    #[test]
    #[ignore = "precisa de uma região temporária com anel preparada pelo executável de QA"]
    fn nascente_regional_parametrizada_abre_e_reconstitui_o_mesmo_terreno() {
        let root = std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_REGION_WORLD").unwrap());
        let seed: u64 = std::env::var("TECHCRAFT_TEST_REGION_SEED").unwrap().parse().unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        let name = "QA Nascente de Regiao";
        open_named_spring(&mut app, &root, name);
        assert_eq!(app.world.seed, seed);
        let snapshot = |app: &App| std::collections::BTreeMap::<_, _>::from_iter(
            app.world.chunk_positions().into_iter().map(|p|
                (p, app.world.chunk(p).unwrap().blocks().to_vec())));
        let pose = (app.player.pos, app.player.yaw, app.player.pitch);
        let check_dry = |app: &App| {
            for pos in [app.player.pos.block_pos(), app.player.eye().block_pos()] {
                assert!(app.world.is_resident(pos)
                    && app.world.get_block(pos) == crate::block::AIR);
            }
        };
        check_dry(&app);
        let save_path = app.current_world.as_ref().unwrap().save_path.clone();
        let mut added = Vec::new();
        for pos in crate::save::load_world(&save_path).unwrap().chunk_positions() {
            let generated = crate::generation::generate_chunk(seed, pos);
            let resident = app.world.chunk(pos).unwrap();
            let (ox, oz) = pos.origin();
            for y in 0..crate::chunk::WORLD_HEIGHT {
                for z in 0..crate::chunk::CHUNK_SIZE {
                    for x in 0..crate::chunk::CHUNK_SIZE {
                        let id = resident.get(x, y, z);
                        if is_water(id) && generated.get(x, y, z) != id {
                            added.push((IVec3::new(ox + x, y, oz + z), id));
                        }
                    }
                }
            }
        }
        assert!(!added.is_empty());
        let visible = with_fall_in_view(&app, &added);
        assert!(visible >= 2, "a pose não mostra a queda: {visible}");
        let before = snapshot(&app);
        app.goto(ShellScreen::Paused);
        assert!(!app.activate(ButtonId::SaveAndTitle));
        assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
        open_named_spring(&mut app, &root, name);
        assert_eq!((app.player.pos, app.player.yaw, app.player.pitch), pose);
        assert!(snapshot(&app) == before);
        for _ in 0..1200 {
            assert!(app.fluids.tick(&mut app.world, 0.05).is_empty());
        }
        assert!(snapshot(&app) == before);
        check_dry(&app);
        assert_eq!(with_fall_in_view(&app, &added), visible);
        println!("SPRING_REGION_PARAM_APP_OK seed={seed} writes={} visible={visible} reopen_ticks=1200", added.len());
    }

    fn bucket_station(world: &World, source: IVec3, start: Vec3) -> Option<(Player, Option<IVec3>)> {
        use crate::block::{is_fluid, AIR};
        use crate::physics::aabb_collides;
        let target = Vec3::new(source.x as f32 + 0.5, source.y as f32 + 0.5, source.z as f32 + 0.5);
        let mut poses = Vec::new();
        for y in source.y - 6..=source.y + 4 {
            for dx in -18..=18 {
                for dz in -18..=18 {
                    let pos = Vec3::new(target.x + dx as f32 * 0.25, y as f32, target.z + dz as f32 * 0.25);
                    let mut player = Player::new(pos);
                    let aim = target - player.eye();
                    if aim.length() > crate::bucket::SOURCE_REACH || aim.length() < 0.4 {
                        continue;
                    }
                    let aabb = player.aabb();
                    let mut dry = true;
                    for bx in aabb.min.block_pos().x..=aabb.max.block_pos().x {
                        for by in aabb.min.block_pos().y..=aabb.max.block_pos().y {
                            for bz in aabb.min.block_pos().z..=aabb.max.block_pos().z {
                                let p = IVec3::new(bx,by,bz);
                                dry &= world.is_resident(p) && !is_fluid(world.get_block(p));
                            }
                        }
                    }
                    if !dry || aabb_collides(world,aabb) { continue; }
                    let step = pos.block_pos() + IVec3::new(0,-1,0);
                    let platform = if aabb_collides(world,Player::new(pos - Vec3::new(0.,0.06,0.)).aabb()) {
                        None
                    } else {
                        // Apenas na cópia de QA: os dois pontos altos são
                        // visíveis, mas não têm apoio natural de frente.
                        // Não coloque degrau encostado no escoamento.
                        if world.get_block(step) != AIR
                            || [(0,0,0), (1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)]
                                .into_iter().map(|(x,y,z)| step + IVec3::new(x,y,z))
                                .any(|p| !world.is_resident(p) || is_fluid(world.get_block(p)))
                        {
                            continue;
                        }
                        Some(step)
                    };
                    player.yaw = (-aim.x).atan2(-aim.z);
                    player.pitch = aim.y.atan2(aim.x.hypot(aim.z));
                    if crate::bucket::source_in_sight(world, player.eye(), player.look_dir())
                        .is_some_and(|hit| hit.pos == source)
                    {
                        poses.push((player,platform));
                    }
                }
            }
        }
        poses.into_iter().min_by(|a,b| a.1.is_some().cmp(&b.1.is_some())
            .then_with(|| (a.0.pos-start).length().total_cmp(&(b.0.pos-start).length())))
    }

    #[test]
    #[ignore = "precisa de uma cópia recém-preparada só para o teste destrutivo do balde"]
    fn duas_nascentes_balde_do_app_reabre_enquanto_drena() {
        use crate::{
            block::{AIR, STONE, WATER},
            chunk::{CHUNK_SIZE, WORLD_HEIGHT},
            item::{ItemStack, ITEM_BUCKET, ITEM_WATER_BUCKET},
        };
        const NAME: &str = "QA Duas Nascentes";
        const SEED: u64 = 23;
        let sources = [IVec3::new(14,37,113), IVec3::new(14,37,116)];
        let root = std::path::PathBuf::from(
            std::env::var_os("TECHCRAFT_TEST_SPRING_BUCKET_ROOT").expect("pasta descartável"));
        let worlds = root.join("mundos");
        let control = crate::shell::create_world_entry(&worlds, "QA controle intocado", 19, GameMode::Survival.name()).unwrap();
        crate::save::save_world(&World::new(19), &control.save_path).unwrap();
        let control_before = std::fs::read(&control.save_path).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        open_named_spring(&mut app, &root, NAME);
        assert_eq!(app.world.seed, SEED);
        assert!(sources.iter().all(|&p| app.world.get_block(p) == WATER));
        let path = app.current_world.as_ref().unwrap().save_path.clone();
        let mut proof_chunks = crate::save::load_world(&path).unwrap().chunk_positions();
        assert_eq!(proof_chunks.len(),4);
        let mut stations = Vec::new();
        let mut temporary_platforms = 0;
        for source in sources {
            let (player, platform) = bucket_station(&app.world, source, app.player.pos)
                .unwrap_or_else(|| panic!("sem posição de teste ao alcance de {source:?}"));
            if let Some(step) = platform {
                app.world.set_block(step, STONE);
                proof_chunks.push(crate::chunk::ChunkPos::from_world(step.x,step.z));
                temporary_platforms += 1;
            }
            assert!(crate::physics::aabb_collides(&app.world,
                Player::new(player.pos - Vec3::new(0.,0.06,0.)).aabb()));
            stations.push(player);
        }
        proof_chunks.sort_by_key(|p| (p.x,p.z));
        proof_chunks.dedup();
        let mut wet = std::collections::HashMap::new();
        let mut expected_chunks = Vec::new();
        for cp in proof_chunks {
            let original = crate::generation::generate_chunk(SEED, cp);
            let mut expected = app.world.chunk(cp).unwrap().clone();
            let (ox, oz) = cp.origin();
            for y in 0..WORLD_HEIGHT {
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let p = IVec3::new(ox+x,y,oz+z);
                        let old = expected.get(x,y,z);
                        if is_water(old) && original.get(x,y,z) != old {
                            wet.insert(p, old);
                            assert!(original.get(x,y,z) == AIR || sources.contains(&p));
                            expected.set(x,y,z,AIR);
                        }
                    }
                }
            }
            expected_chunks.push(expected);
        }
        assert_eq!(wet.len(), 71);
        app.survival.mode = GameMode::Survival;
        for slot in 0..2 {
            app.survival.inventory.slots[slot] = Some(ItemStack::new(&app.items, ITEM_BUCKET, 1));
        }
        let checked_tick = |app: &mut App| {
            let changed = app.fluids.tick(&mut app.world, 0.05);
            for p in &changed {
                assert!(wet.contains_key(p), "mudou uma célula fora da nascente: {p:?}");
            }
            !changed.is_empty()
        };
        let count_wet = |app:&App| wet.keys().filter(|&&p| is_water(app.world.get_block(p))).count();
        let mut dry_ticks = [0;2];
        let mut distances = [0.;2];
        for (i, (source,player)) in sources.into_iter().zip(stations).enumerate() {
            distances[i] = (Vec3::new(source.x as f32 + 0.5, source.y as f32 + 0.5, source.z as f32 + 0.5) - player.eye()).length();
            app.player = player;
            assert_eq!(app.bucket_aimed_source().map(|hit| hit.pos), Some(source));
            app.survival.inventory.selected = i;
            app.use_right(true);
            assert_eq!(app.world.get_block(source), AIR);
            assert_eq!(app.survival.inventory.count_item(ITEM_WATER_BUCKET), (i+1) as u32);

            for tick in 1..=20 {
                if checked_tick(&mut app) { dry_ticks[i] = tick; }
            }
            let wet_before_save = count_wet(&app);
            let pose = (app.player.pos, app.player.yaw, app.player.pitch);
            assert!(app.fluids.pending() > 0);
            app.goto(ShellScreen::Paused);
            assert!(!app.activate(ButtonId::SaveAndTitle));
            assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_message);
            open_spring_in_mode(&mut app,&root,NAME,GameMode::Survival);
            assert_eq!((app.player.pos, app.player.yaw, app.player.pitch),pose);
            assert_eq!(count_wet(&app), wet_before_save);
            assert_eq!(app.survival.inventory.count_item(ITEM_WATER_BUCKET), (i+1) as u32);
            for tick in 21..=1200 {
                if checked_tick(&mut app) { dry_ticks[i] = tick; }
            }
            assert_eq!(count_wet(&app), if i == 0 { 46 } else { 0 });
        }
        for chunk in &expected_chunks {
            let actual = app.world.chunk(chunk.pos).expect("chunk drenado ausente");
            assert!(actual.blocks() == chunk.blocks(), "mudou terreno em {:?}",chunk.pos);
        }
        assert_eq!(std::fs::read(&control.save_path).unwrap(), control_before);
        println!("SPRING_PAIR_BUCKET_APP_OK seed={SEED} sources=2 reopens=2 platforms={temporary_platforms} drain_ticks={},{} distances={:.2},{:.2}",
            dry_ticks[0], dry_ticks[1], distances[0], distances[1]);
    }

    #[test]
    #[ignore = "precisa do mundo temporário criado pelo preparador da nascente"]
    fn nascente_subterranea_abre_no_menu_salva_e_reabre_sem_alagar() {
        let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_SPRING_ROOT").unwrap());
        let worlds=root.join("mundos");
        let occupied=crate::shell::create_world_entry(&worlds,"QA controle intocado",19,GameMode::Survival.name()).unwrap();
        let control=World::new(19);
        crate::save::save_world(&control,&occupied.save_path).unwrap();
        let control_before=std::fs::read(&occupied.save_path).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        open_from_list(&mut app,&root);
        let initial=water_window(&app);
        assert!(with_fall_in_view(&app,&initial)>=3);
        let save_path=app.current_world.as_ref().unwrap().save_path.clone();
        let old_bytes=std::fs::read(&save_path).unwrap();
        // Uma leve virada confirma que o botão gravou, mesmo quando
        // o mundo já estava estável e os blocos são idênticos.
        app.player.yaw += 0.025;
        let saved_yaw=app.player.yaw;
        app.goto(ShellScreen::Paused);
        assert!(!app.activate(ButtonId::SaveAndTitle));
        assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_title);
        let saved=std::fs::read(&save_path).unwrap();
        assert!(saved!=old_bytes,"o teste deve atravessar o escritor real do menu");
        open_from_list(&mut app,&root);
        assert_eq!(app.player.yaw,saved_yaw);
        assert_eq!(water_window(&app),initial);
        for _ in 0..1200 { app.fluids.tick(&mut app.world,0.05); }
        assert_eq!(water_window(&app),initial);
        let in_view=with_fall_in_view(&app,&initial);
        assert!(in_view>=3);
        assert_eq!(std::fs::read(&occupied.save_path).unwrap(),control_before);
        println!("SPRING_MENU_REOPEN_OK seed=7 visible={in_view} water={} ticks=1200",initial.len());
    }
}

#[cfg(test)]
#[path = "station_room_test.rs"]
mod station_room_test;

#[cfg(test)]
pub(super) fn test_end_return_without_shortcut(scoped_qa: bool) {
        use crate::end_city::load_baked_catalog;
        use crate::end_city_scene::ship_progression::{
            verify_reachable_new_world_ship, walk_after_gateway, GatewayWalk,
        };
        use crate::endgame::EndGatewayPair;
        use crate::item_frame::FrameState;

        struct Tmp(PathBuf);
        impl Drop for Tmp {
            fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
        }

        let jar = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").unwrap());
        let catalog = load_baked_catalog(&jar).unwrap();
        let seed = 6;
        let (proof, _) = verify_reachable_new_world_ship(seed, &catalog).unwrap();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("tc-end-trilha-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let dir = Tmp(dir);
        let root = dir.0.join(if scoped_qa { NATIVE_CITY_QA_DIR } else { "mundos-novos" });
        let worlds = root.join(WORLDS_DIR);
        std::fs::create_dir_all(&worlds).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        let scope = scoped_qa.then_some(root.as_path());
        let name = if scoped_qa { "QA Travessia End" } else { "Novo mundo de sobrevivencia" };
        assert!(app.create_world_from_menu(&worlds, name, seed,
            GameMode::Survival, scope, Some(&jar), !scoped_qa).unwrap());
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
        if scoped_qa {
            app.load_save_in_preview_scope(&entry.save_path, scope).unwrap();
        } else {
            app.open_world(entry.clone());
            assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
        }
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
        app.mouse_left=false; // novo golpe explícito, não botão mantido
        assert!(app.attack_ship_frame(app.player.eye(), app.player.look_dir()));
        assert_eq!(app.world.item_frames()[0].state,FrameState::Removed);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_ITEM_FRAME).count(),1);
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_ELYTRA).count(), 1);
        assert!(app.save_game());
        if scoped_qa {
            app.load_save_in_preview_scope(&entry.save_path, scope).unwrap();
        } else {
            app.open_world(entry.clone());
            assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
        }
        assert_eq!(app.world.item_frames()[0].state, FrameState::Removed);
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
        if scoped_qa {
            app.load_save_in_preview_scope(&entry.save_path, scope).unwrap();
        } else {
            app.open_world(entry.clone());
            assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
        }
        assert_eq!(app.world.dimension, Dimension::Overworld);
        assert_eq!(app.survival.inventory.count_item(ITEM_ELYTRA), 1);
        let markers: Vec<_> = app.city_profile.as_ref().unwrap().plan().marker_chunks().collect();
        let end = app.inactive_mut(Dimension::Final);
        for chunk in markers {
            end.world.ensure_chunk(chunk);
        }
        end.world.ensure_chunk(ChunkPos::from_world(pair.outer.x, pair.outer.z));
        assert_eq!(end.world.item_frames().len(), 1);
        assert_eq!(end.world.item_frames()[0].state, FrameState::Removed);
        assert!(end.drops.iter().all(|drop| drop.stack.item != ITEM_ELYTRA));
        assert_eq!(end.world.get_block(pair.outer), crate::block::END_GATEWAY);
        assert!(end.endgame.boss_defeated && end.endgame.exit_portal_built);
        println!("END_APP_RETURN_AND_SAVE_OK seed={seed} collect_ticks={collect_ticks} return_ticks={return_ticks} elytra=1");
        if !scoped_qa { println!("END_ORDINARY_RETURN_OK seed={seed} reopens=3 pearls=2 elytra=1 walked={ticks}"); }
    }

#[cfg(test)]
#[test]
#[ignore = "precisa de TECHCRAFT_TEST_END_FIXTURE sintética"]
fn perola_e_retorno_no_mundo_normal_sem_qa() {
    test_end_return_without_shortcut(false);
}

#[cfg(all(test,feature="experimental-natural-springs"))]
mod natural_spring_menu_tests {
    use super::*;
    use std::time::{Duration,Instant,SystemTime,UNIX_EPOCH};

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) { let _=std::fs::remove_dir_all(&self.0); }
    }

    #[test]
    #[ignore="prova a chegada real do App com 25 chunks regionais previamente certificados"]
    fn provider_regional_chegada_app_preserva_fonte_e_save() {
        use crate::{chunk::{CHUNK_SIZE,WORLD_HEIGHT}, generation::generate_chunk,streaming::FrameBudget};
        let root=Scratch(std::env::temp_dir().join(format!("tc-provider-app-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let worlds=root.0.join("mundo-nascentes-piloto").join(WORLDS_DIR);
        std::fs::create_dir_all(&worlds).unwrap();
        let (prepared,ready,footprint)=crate::spring_pilot::qa_provider_app_fixture();
        let seed=prepared.seed();let spawn=prepared.spawn();
        let center=ChunkPos::from_world(spawn.0,spawn.2);let east=center.offset(5,0);
        assert_eq!(ready.len(),50);assert_eq!(footprint.len(),155);
        let natural:std::collections::HashMap<_,_>=ready.keys().map(|&p|(p,std::sync::Arc::new(generate_chunk(seed,p)))).collect();
        let mut control=App::build(AudioEngine::silent_for_test);
        let mut trial=App::build(AudioEngine::silent_for_test);
        // Um pedido por vez para comparar a mesma ordem real de prioridade
        // e a mesma cadência por chegada, sem depender do tempo de worker.
        for app in [&mut control,&mut trial] {
            app.config.radius=2;app.config.load_budget=1;
        }
        assert!(control.create_world_from_menu(&worlds,"Controle",seed,GameMode::Survival,None,None,false).unwrap());
        control.screen=ShellScreen::Playing;
        trial.publish_spring_world(&worlds,"Coorte",seed,GameMode::Survival,None,prepared);
        assert_eq!(trial.screen,ShellScreen::Playing);
        let control_entry=control.current_world.clone().unwrap();let entry=trial.current_world.clone().unwrap();
        let control_file=std::fs::read(&control_entry.save_path).unwrap();
        assert_eq!(control.player.pos,trial.player.pos);
        assert_eq!(control.world.chunk_count(),25);assert_eq!(trial.world.chunk_count(),25);
        let old_spawn=trial.player.pos;
        control.generation=crate::jobs::GenerationPool::with_qa_spring_ready(seed,natural);
        trial.generation=crate::jobs::GenerationPool::with_qa_spring_ready(seed,ready);
        for app in [&mut control,&mut trial] {
            let (ox,oz)=east.origin();app.player.pos.x=ox as f32+8.5;app.player.pos.z=oz as f32+8.5;
            app.player.vel=Vec3::ZERO;
        }
        let arrived=|app:&mut App| {
            app.plan_streaming();
            assert_eq!(app.generation.in_flight(),1);
            let start=Instant::now();
            loop {
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                if app.insert_ready(&mut budget)==1 {break;}
                assert!(start.elapsed()<Duration::from_secs(20),"timeout de chegada no App");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        let same_tick=|left:&mut App,right:&mut App| {
            let a=left.fluids.tick(&mut left.world,0.05);let b=right.fluids.tick(&mut right.world,0.05);
            assert!(!b.iter().any(|p|footprint.contains_key(p)),"a chegada mexeu na nascente preparada");
            let edits=|points:Vec<IVec3>,world:&World|{
                let mut v:Vec<_>=points.into_iter().map(|p|(p.x,p.y,p.z,world.get_block(p).0)).collect();
                v.sort_unstable();v
            };
            assert_eq!(edits(a,&left.world),edits(b,&right.world),"histórico de água mudou na chegada real");
            left.fluids.process_light(&mut left.world,Some(east));
            right.fluids.process_light(&mut right.world,Some(east));
        };
        for _ in 0..25 {
            arrived(&mut control);arrived(&mut trial);
            assert_eq!(control.streamer.active_positions(),trial.streamer.active_positions());
            for _ in 0..5 {same_tick(&mut control,&mut trial);}
        }
        for _ in 0..1200 {same_tick(&mut control,&mut trial);}
        assert!(control.fluids.spring_probe_quiescent()&&trial.fluids.spring_probe_quiescent());
        assert_eq!(control.fluids.light_backlog(),0);assert_eq!(trial.fluids.light_backlog(),0);
        for dz in -2..=2 {for dx in -2..=2 {
            let pos=east.offset(dx,dz);assert!(trial.streamer.is_active(pos));
            assert!(trial.mesh_queued.contains(&pos)&&control.mesh_queued.contains(&pos));
            let ca=control.world.chunk(pos).unwrap();let cb=trial.world.chunk(pos).unwrap();
            assert_eq!(ca.river_columns().unwrap_or(&[0;256]),cb.river_columns().unwrap_or(&[0;256]));
            assert_eq!(ca.aquifer_perimeter().unwrap_or(&[0;60]),cb.aquifer_perimeter().unwrap_or(&[0;60]));
            let (ox,oz)=pos.origin();let n=CHUNK_SIZE as usize;
            for (i,(&a,&b)) in ca.blocks().iter().zip(cb.blocks()).enumerate(){
                let p=IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32);
                assert_eq!(b,footprint.get(&p).copied().unwrap_or(a));
            }
            for y in 112..WORLD_HEIGHT {for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE {
                assert_eq!(ca.light(x,y,z),cb.light(x,y,z));
            }}}
        }}
        for (&p,&id) in &footprint {assert_eq!(trial.world.get_block(p),id);}
        let initial_edited:Vec<_>=trial.world.chunks().filter(|c|c.edited&&center.chebyshev(c.pos)<=2).map(|c|c.pos).collect();
        // Só conta os chunks que o piloto preparou originalmente: a
        // água natural pode ter editado outros slots na borda da rota.
        let initial_edited:Vec<_>=initial_edited.into_iter().filter(|pos|
            footprint.keys().any(|p|ChunkPos::from_world(p.x,p.z)==*pos)).collect();
        assert_eq!(initial_edited.len(),3);
        assert!(initial_edited.iter().all(|p|!trial.streamer.is_active(*p)));
        assert!(trial.save_game(),"{}",trial.error_message);drop(trial);
        let mut reopened=App::build(AudioEngine::silent_for_test);reopened.config.radius=2;
        reopened.open_world(entry.clone());assert_eq!(reopened.screen,ShellScreen::Playing,"{}",reopened.error_message);
        assert!(initial_edited.iter().all(|p|!reopened.streamer.is_active(*p)));
        for (&p,&id) in &footprint {assert_eq!(reopened.world.get_block(p),id);}
        reopened.player.pos=old_spawn;reopened.reset_streaming_around_player();
        assert!(initial_edited.iter().all(|p|reopened.streamer.is_active(*p)));
        for _ in 0..1200 {reopened.fluids.tick(&mut reopened.world,0.05);reopened.fluids.process_light(&mut reopened.world,Some(center));}
        for (&p,&id) in &footprint {assert_eq!(reopened.world.get_block(p),id);}
        assert!(reopened.save_game(),"{}",reopened.error_message);
        assert_eq!(std::fs::read(&control_entry.save_path).unwrap(),control_file);
        println!("SPRING_PROVIDER_APP_OK seed={seed} arrived=25 meshes_queued=25 writes={} ticks=1325 reopen=1 return=1 cold_initial=3 control_unchanged=1",footprint.len());
    }

    #[test]
    #[ignore="App QA provider real: coorte já certificada, espera e publicação assíncrona sem dry fallback"]
    fn provider_runtime_app_pending_wake_sem_fallback_e_reabre() {
        use crate::{chunk::{CHUNK_SIZE,WORLD_HEIGHT}, generation::generate_chunk,
            streaming::FrameBudget,spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE}};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        let root=Scratch(std::env::temp_dir().join(format!("tc-provider-runtime-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let worlds=root.0.join("mundo-nascentes-piloto").join(WORLDS_DIR);
        std::fs::create_dir_all(&worlds).unwrap();
        // Esta certificação custa segundos e ocorre FORA de qualquer frame,
        // antes de criar o canal leve. Nenhum worker do canal chama a prova.
        let start=Instant::now();
        let (prepared,ready,footprint)=crate::spring_pilot::qa_provider_app_fixture();
        let proof_ms=start.elapsed().as_secs_f64()*1000.;
        let seed=prepared.seed();let spawn=prepared.spawn();
        let center=ChunkPos::from_world(spawn.0,spawn.2);let east=center.offset(5,0);
        let first:HashMap<_,_>=ready.iter().filter(|(p,_)|center.chebyshev(**p)<=2)
            .map(|(&p,c)|(p,Arc::clone(c))).collect();
        assert_eq!(first.len(),25);assert_eq!(ready.len(),50);assert_eq!(footprint.len(),155);
        let natural:HashMap<_,_>=ready.keys().map(|&p|(p,Arc::new(generate_chunk(seed,p)))).collect();
        let mut control=App::build(AudioEngine::silent_for_test);
        let mut trial=App::build(AudioEngine::silent_for_test);
        for app in [&mut control,&mut trial]{app.config.radius=2;app.config.load_budget=1;}
        assert!(control.create_world_from_menu(&worlds,"Controle",seed,GameMode::Survival,None,None,false).unwrap());
        control.screen=ShellScreen::Playing;
        trial.publish_spring_world(&worlds,"Coorte",seed,GameMode::Survival,None,prepared);
        assert_eq!(trial.screen,ShellScreen::Playing);
        let control_entry=control.current_world.clone().unwrap();let entry=trial.current_world.clone().unwrap();
        let control_file=std::fs::read(&control_entry.save_path).unwrap();
        let old_spawn=trial.player.pos;assert_eq!(control.player.pos,old_spawn);
        let identity=Identity{world:42,seed,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let first=Snapshot::qa_certified(identity,0,first,HashSet::new());
        let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(first,trial.stream_epoch).unwrap();
        trial.generation=pool;
        control.generation=crate::jobs::GenerationPool::with_qa_spring_ready(seed,natural);
        for app in [&mut control,&mut trial]{
            let (ox,oz)=east.origin();app.player.pos.x=ox as f32+8.5;app.player.pos.z=oz as f32+8.5;
            app.player.vel=Vec3::ZERO;
        }
        let insert=|app:&mut App| {
            let mut budget=FrameBudget::new([app.generation.has_stream_work(),false,false],[3.5,0.4,1.3]);
            app.insert_ready(&mut budget)
        };
        let start=Instant::now();let mut pending=0;
        // O App realmente pede cada chunk ao canal; a região inicial
        // ainda não permite preencher o vizinho. Nenhuma malha seca.
        while pending<25{
            trial.plan_streaming();assert_eq!(trial.generation.in_flight(),1);
            loop{
                assert_eq!(insert(&mut trial),0);
                if trial.generation.in_flight()==0{break;}
                assert!(start.elapsed()<Duration::from_secs(20));
                std::thread::yield_now();
            }
            pending+=1;
        }
        assert_eq!(trial.streamer.pending_count(),25);
        let eastern=|app:&App|(-2..=2).flat_map(move|dz|(-2..=2).map(move|dx|east.offset(dx,dz)))
            .filter(|p|app.world.contains_chunk(*p)||app.streamer.is_active(*p)||app.mesh_queued.contains(p)).count();
        assert_eq!(eastern(&trial),0);
        // Sessenta e quatro frames com um worker completamente ocioso;
        // nenhuma reemissão/rebuild por Pending sem mudança de revisão.
        let mut costs=Vec::new();
        for _ in 0..64{
            let t=Instant::now();trial.plan_streaming();
            assert_eq!(trial.generation.in_flight(),0);
            assert_eq!(insert(&mut trial),0);
            costs.push(t.elapsed().as_secs_f64()*1000.);
        }
        costs.sort_by(|a,b|a.total_cmp(b));
        assert_eq!(eastern(&trial),0);
        // Uma identidade estrangeira não acorda as vinte e cinco posições.
        let wrong=Snapshot::qa_certified(Identity{world:43,..identity},1,ready.clone(),HashSet::new());
        assert!(publisher.try_publish(wrong));
        let wait_for_ack=|app:&mut App| {
            let start=Instant::now();
            while !app.generation.has_stream_work(){
                assert!(start.elapsed()<Duration::from_secs(10));std::thread::yield_now();
            }
            assert_eq!(app.generation.in_flight(),0);
            assert_eq!(insert(app),0);
        };
        wait_for_ack(&mut trial);trial.plan_streaming();assert_eq!(trial.generation.in_flight(),0);
        assert_eq!(eastern(&trial),0);
        let next=Snapshot::qa_certified(identity,1,ready,HashSet::new());
        assert!(publisher.try_publish(next));wait_for_ack(&mut trial);
        let arrived=|app:&mut App|{
            app.plan_streaming();assert_eq!(app.generation.in_flight(),1);
            let start=Instant::now();
            loop{
                if insert(app)==1{break;}
                assert!(start.elapsed()<Duration::from_secs(20));std::thread::yield_now();
            }
        };
        let same_tick=|left:&mut App,right:&mut App|{
            let a=left.fluids.tick(&mut left.world,0.05);let b=right.fluids.tick(&mut right.world,0.05);
            assert!(!b.iter().any(|p|footprint.contains_key(p)));
            let edits=|points:Vec<IVec3>,world:&World|{
                let mut v:Vec<_>=points.into_iter().map(|p|(p.x,p.y,p.z,world.get_block(p).0)).collect();v.sort_unstable();v
            };
            assert_eq!(edits(a,&left.world),edits(b,&right.world));
            left.fluids.process_light(&mut left.world,Some(east));right.fluids.process_light(&mut right.world,Some(east));
        };
        for _ in 0..25{
            arrived(&mut control);arrived(&mut trial);
            assert_eq!(control.streamer.active_positions(),trial.streamer.active_positions());
            for _ in 0..5{same_tick(&mut control,&mut trial);}
        }
        for _ in 0..1200{same_tick(&mut control,&mut trial);}
        assert!(control.fluids.spring_probe_quiescent()&&trial.fluids.spring_probe_quiescent());
        assert_eq!(control.fluids.light_backlog(),0);assert_eq!(trial.fluids.light_backlog(),0);
        assert_eq!(trial.generation.in_flight(),0);assert_eq!(trial.streamer.pending_count(),0);
        for dz in -2..=2{for dx in -2..=2{
            let pos=east.offset(dx,dz);
            assert!(trial.streamer.is_active(pos)&&trial.mesh_queued.contains(&pos));
            let ca=control.world.chunk(pos).unwrap();let cb=trial.world.chunk(pos).unwrap();
            assert_eq!(ca.river_columns().unwrap_or(&[0;256]),cb.river_columns().unwrap_or(&[0;256]));
            assert_eq!(ca.aquifer_perimeter().unwrap_or(&[0;60]),cb.aquifer_perimeter().unwrap_or(&[0;60]));
            let (ox,oz)=pos.origin();let n=CHUNK_SIZE as usize;
            for (i,(&a,&b)) in ca.blocks().iter().zip(cb.blocks()).enumerate(){
                let p=IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32);
                assert_eq!(b,footprint.get(&p).copied().unwrap_or(a));
            }
            for y in 112..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
                assert_eq!(ca.light(x,y,z),cb.light(x,y,z));
            }}}
        }}
        let save_pos=trial.player.pos;
        // Nem prime síncrono pode inventar chunks fora da coorte.
        let unknown=east.offset(100,0);let (ox,oz)=unknown.origin();
        trial.player.pos.x=ox as f32+8.5;trial.player.pos.z=oz as f32+8.5;
        let count=trial.world.chunk_count();trial.reset_streaming_around_player();
        assert_eq!(trial.world.chunk_count(),count);assert_eq!(trial.streamer.active_count(),0);
        trial.player.pos=save_pos;trial.reset_streaming_around_player();
        assert_eq!(trial.streamer.active_count(),25);
        for (&p,&id) in &footprint{assert_eq!(trial.world.get_block(p),id);}
        assert!(trial.save_game(),"{}",trial.error_message);
        // A mudança de save, mesmo seed, invalida identidade e canal.
        trial.open_world(control_entry.clone());
        assert_eq!(trial.screen,ShellScreen::Playing);assert!(!trial.generation.has_spring());
        assert_eq!(std::fs::read(&control_entry.save_path).unwrap(),control_file);
        // Reabertura do piloto conserva os chunks editados. Não liga
        // automaticamente o provider (não há binding persistido real).
        trial.open_world(entry.clone());assert_eq!(trial.screen,ShellScreen::Playing);
        assert!(!trial.generation.has_spring());
        for (&p,&id) in &footprint{assert_eq!(trial.world.get_block(p),id);}
        trial.player.pos=old_spawn;trial.reset_streaming_around_player();
        for _ in 0..1200{trial.fluids.tick(&mut trial.world,0.05);trial.fluids.process_light(&mut trial.world,Some(center));}
        for (&p,&id) in &footprint{assert_eq!(trial.world.get_block(p),id);}
        println!("SPRING_RUNTIME_APP_OK seed=0 pending=25 idle_frames=64 foreign=1 publications=1 arrived=25 meshes=25 writes=155 ticks=1325 prime_unknown=0 reopens=2 control_unchanged=1");
        println!("SPRING_RUNTIME_APP_CPU proof_off_frame_ms={proof_ms:.3} pending_idle_p50_ms={:.4} p95_ms={:.4} max_ms={:.4}",costs[32],costs[60],costs[63]);
    }

    #[test]
    #[ignore="QA: worker de prova sob demanda e associação descartável"]
    fn provider_background_app_real_pending_bounded() {
        use crate::{spring_runtime::{Identity,PROVIDER_RECIPE},spring_pilot::Producer,streaming::FrameBudget};
        let root=Scratch(std::env::temp_dir().join(format!("tc-provider-background-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let worlds=root.0.join("mundo-nascentes-piloto").join(WORLDS_DIR);
        std::fs::create_dir_all(&worlds).unwrap();
        let prepared=crate::spring_pilot::prepare_new_world(0).unwrap();
        let spawn=prepared.spawn();let center=ChunkPos::from_world(spawn.0,spawn.2);let east=center.offset(5,0);
        let removed:Vec<_>=prepared.written_blocks().iter().filter_map(|&(x,y,z,b,a)|
            (matches!(b,crate::block::STONE|crate::block::DEEPSLATE)&&a==crate::block::WATER)
            .then_some(IVec3::new(x,y,z))).collect();
        assert_eq!(removed.len(),2);
        let identity=Identity{world:42,seed:0,profile_epoch:7,recipe:PROVIDER_RECIPE};
        let (producer,snapshot)=Producer::new(identity,prepared.clone()).unwrap();
        assert!(Producer::new(Identity{world:43,..identity},prepared.clone()).is_none(),"limite global de um worker");
        assert!(Producer::new(Identity{seed:1,..identity},prepared.clone()).is_none());
        let mut trial=App::build(AudioEngine::silent_for_test);
        trial.config.radius=2;trial.config.load_budget=1;
        trial.publish_spring_world(&worlds,"Sob demanda",0,GameMode::Survival,None,prepared);
        assert_eq!(trial.screen,ShellScreen::Playing);
        let original_save=trial.current_world.clone().unwrap();
        let original_file=std::fs::read(&original_save.save_path).unwrap();
        for &p in &removed{trial.world.set_block(p,crate::block::AIR);trial.fluids.notify(p);}
        let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_demand(snapshot,trial.stream_epoch,producer.demand()).unwrap();
        trial.generation=pool;
        assert_eq!(producer.stats(),(0,0));
        let (ox,oz)=east.origin();trial.player.pos.x=ox as f32+8.5;trial.player.pos.z=oz as f32+8.5;
        let insert=|app:&mut App|{
            let mut budget=FrameBudget::new([app.generation.has_stream_work(),false,false],[3.5,0.4,1.3]);
            app.insert_ready(&mut budget)
        };
        let start=Instant::now();
        for _ in 0..25{
            trial.plan_streaming();assert_eq!(trial.generation.in_flight(),1);
            while trial.generation.in_flight()!=0{
                assert_eq!(insert(&mut trial),0);assert!(start.elapsed()<Duration::from_secs(30));
                std::thread::yield_now();
            }
        }
        assert_eq!(trial.streamer.pending_count(),25);
        assert_eq!(producer.stats(),(1,24));
        let eastern=|app:&App|(-2..=2).flat_map(move|dz|(-2..=2).map(move|dx|east.offset(dx,dz)))
            .filter(|p|app.streamer.is_active(*p)).count();
        assert_eq!(eastern(&trial),0);
        let mut costs=Vec::new();
        let produced=loop{
            let now=Instant::now();trial.plan_streaming();assert_eq!(insert(&mut trial),0);
            costs.push(now.elapsed().as_secs_f64()*1000.);
            assert_eq!(trial.streamer.pending_count(),25);
            assert!(producer.take(Identity{world:43,..identity}).is_none());
            if let Some(p)=producer.take(identity){break p;}
            assert!(start.elapsed()<Duration::from_secs(180));
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(produced.ready);
        assert!(produced.publish(&publisher));
        while !trial.generation.has_stream_work(){std::thread::yield_now();}
        assert_eq!(insert(&mut trial),0);
        // Uma posição editada enquanto a prova rodava não deve ser sobrescrita.
        let pos=east.offset(2,2);let (x,z)=pos.origin();
        let edited=IVec3::new(x+8,210,z+8);
        assert!(trial.world.insert_generated_chunk(crate::generation::generate_chunk(0,pos)));
        trial.world.set_block(edited,crate::block::GLOWSTONE);
        let start=Instant::now();
        let mut arrived=0;
        while eastern(&trial)<25{
            trial.plan_streaming();arrived+=insert(&mut trial);
            assert!(start.elapsed()<Duration::from_secs(30));std::thread::yield_now();
        }
        assert_eq!(arrived,24);
        assert_eq!(trial.world.get_block(edited),crate::block::GLOWSTONE);
        for _ in 0..1200{trial.fluids.tick(&mut trial.world,0.05);trial.fluids.process_light(&mut trial.world,Some(center));}
        for &p in &removed{assert!(!crate::block::is_water(trial.world.get_block(p)));}
        let raw=produced.pack(&trial.world).unwrap();
        assert!(produced.verifies(&raw,identity));
        let reopened=produced.reopen(&raw,identity).unwrap();
        assert_eq!(reopened.get_block(edited),crate::block::GLOWSTONE);
        for &p in &removed{assert!(!crate::block::is_water(reopened.get_block(p)));}
        assert!(!produced.verifies(&raw,Identity{world:43,..identity}));
        assert!(!produced.verifies(&raw,Identity{profile_epoch:8,..identity}));
        assert!(!produced.verifies(&raw,Identity{seed:1,..identity}));
        let mut corrupt=raw.clone();corrupt[30]^=1;assert!(!produced.verifies(&corrupt,identity));
        assert!(!produced.verifies(&raw[..raw.len()-1],identity));
        producer.cancel();assert!(!produced.publish(&publisher));assert!(producer.take(identity).is_none());
        assert_eq!(std::fs::read(&original_save.save_path).unwrap(),original_file);
        costs.sort_by(|a,b|a.total_cmp(b));
        println!("SPRING_BACKGROUND_APP_OK queue=1 workers=1 accepted=1 duplicate=24 pending=25 active=25 generated=24 resident=1 edit=1 removed=2 identity=3 corrupt=2 cancelled=1 source_unchanged=1");
        println!("SPRING_BACKGROUND_CPU_OK proof_ms={:.3} frames={} frame_p95_ms={:.4} frame_max_ms={:.4}",produced.proof_ms,costs.len(),costs[costs.len()*95/100],costs[costs.len()-1]);
    }

    #[test]
    fn provider_runtime_app_cancel_veto_and_same_position_ticket(){
        use crate::{chunk::Chunk,streaming::{FrameBudget,StreamConfig,ChunkStreamer},
            spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE}};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        // Controle sintético do transporte, não certificado de terreno.
        // Posiciona o App sobre uma World vazia descartável sem prime.
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(0);
        app.config.radius=1;app.config.load_budget=2;
        app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:2});
        app.screen=ShellScreen::Playing;
        let center=ChunkPos::new(8,8);let far=center.offset(20,0);
        let identity=Identity{world:1,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let mut initial=HashMap::new();initial.insert(center,Arc::new(Chunk::new(center)));
        let veto=center.offset(1,0);
        let snapshot=Snapshot::qa_certified(identity,0,initial,HashSet::from([veto]));
        let (pool,_publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(snapshot,app.stream_epoch).unwrap();
        app.generation=pool;
        let move_to=|app:&mut App,pos:ChunkPos|{let (x,z)=pos.origin();app.player.pos.x=x as f32+8.5;app.player.pos.z=z as f32+8.5;app.player.vel=Vec3::ZERO;};
        let drain=|app:&mut App| {
            let start=Instant::now();let mut inserted=0;
            while app.generation.in_flight()>0{
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                inserted+=app.insert_ready(&mut budget);
                assert!(start.elapsed()<Duration::from_secs(10));
                std::thread::yield_now();
            }
            inserted
        };
        move_to(&mut app,center);app.plan_streaming();assert_eq!(app.generation.in_flight(),2);
        move_to(&mut app,far);app.plan_streaming();assert_eq!(app.generation.in_flight(),2);
        move_to(&mut app,center);app.plan_streaming();assert_eq!(app.generation.in_flight(),2);
        // Ambos pedidos da primeira visita foram cancelados mesmo que
        // já estivessem na fila de resposta. Não reutiliza a autorização.
        assert_eq!(drain(&mut app),0);
        assert_eq!(app.world.chunk_count(),0);
        // Nova visita pede novamente; a mesma posição certificada agora entra.
        let mut inserted=0;let start=Instant::now();
        loop {
            app.plan_streaming();let in_flight=app.generation.in_flight();
            if in_flight==0{break;}
            inserted+=drain(&mut app);
            assert!(start.elapsed()<Duration::from_secs(10));
        }
        assert_eq!(inserted,1);assert_eq!(app.world.chunk_count(),1);
        assert!(app.world.contains_chunk(center));assert!(!app.world.contains_chunk(veto));
        assert_eq!(app.streamer.pending_count(),8);
        for _ in 0..32{app.plan_streaming();assert_eq!(app.generation.in_flight(),0);}
        println!("SPRING_RUNTIME_APP_STALE_OK cancelled=2 reissued=1 ready=1 veto=1 pending=7 idle_frames=32");
    }

    #[test]
    fn provider_pending_interaction_does_not_create_empty_edited_chunk(){
        use crate::{chunk::Chunk,streaming::{FrameBudget,StreamConfig,ChunkStreamer},
            spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE},item::{ITEM_STONE,ITEM_BED}};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        use crate::block::{AIR,STONE};
        let center=ChunkPos::new(0,0);let pending=center.offset(0,1);let veto=center.offset(0,-1);
        // Controle sintético da fronteira e do input real, não prova de
        // terreno. Mantém a geometria deliberadamente simples e fixa.
        let mut chunk=Chunk::new(center);
        for x in 0..16{for z in 0..16{chunk.set(x,80,z,STONE);}}
        for (x,z) in [(8,15),(8,0),(7,13),(9,9)]{chunk.set(x,82,z,STONE);}
        let initialize=|app:&mut App|{
            app.world=World::new(0);app.world.insert_chunk(chunk.clone());
            app.survival=SurvivalState::new();app.screen=ShellScreen::Playing;
            app.config.radius=1;app.config.load_budget=16;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:16});
        };
        let aim=|app:&mut App,pos:Vec3,yaw:f32,pitch:f32,expected:IVec3|{
            app.player=Player::new(pos);app.player.yaw=yaw;app.player.pitch=pitch;
            let hit=crate::raycast::raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap();
            assert_eq!(hit.place_pos(),expected,"mira real diferente: {hit:?}");
        };
        let use_item=|app:&mut App,item:crate::item::ItemId,count:u8|{
            let s=ItemStack::new(&app.items,item,count);
            app.survival.inventory.slots[0]=Some(s);
            app.use_right(true);
            s
        };
        let missing=IVec3::new(8,82,16);let rejected=IVec3::new(8,82,-1);
        // Reproduzir o comportamento legado sem perfil (intocado por QA).
        let mut legacy=App::build(AudioEngine::silent_for_test);initialize(&mut legacy);
        aim(&mut legacy,Vec3::new(8.5,81.,18.5),0.,0.,missing);
        use_item(&mut legacy,ITEM_STONE,3);
        assert_eq!(legacy.world.get_block(missing),STONE);
        assert_eq!(legacy.held_stack().unwrap().count,2);assert!(legacy.world.contains_chunk(pending));
        drop(legacy);

        let mut app=App::build(AudioEngine::silent_for_test);initialize(&mut app);
        let identity=Identity{world:41,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let ready=HashMap::from([(center,Arc::new(chunk))]);
        let snapshot=Snapshot::qa_certified(identity,0,ready.clone(),HashSet::from([veto]));
        let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(snapshot,app.stream_epoch).unwrap();
        app.generation=pool;app.player=Player::new(Vec3::new(8.5,81.,8.5));
        let drain=|app:&mut App|{
            let start=Instant::now();let mut inserted=0;
            while app.generation.has_stream_work(){
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                inserted+=app.insert_ready(&mut budget);
                assert!(start.elapsed()<Duration::from_secs(10));std::thread::yield_now();
            }
            inserted
        };
        app.plan_streaming();assert_eq!(drain(&mut app),0);assert_eq!(app.streamer.pending_count(),8);
        let before=app.world.chunk(center).unwrap().blocks().to_vec();
        let edited=app.world.chunk(center).unwrap().edited;
        for item in [ITEM_STONE,ITEM_BED,ITEM_WATER_BUCKET]{
            aim(&mut app,Vec3::new(8.5,81.,18.5),0.,0.,missing);
            let held=use_item(&mut app,item,1);
            assert_eq!(app.held_stack(),Some(held));assert!(!app.world.contains_chunk(pending));
        }
        aim(&mut app,Vec3::new(8.5,81.,-3.5),std::f32::consts::PI,0.,rejected);
        let held=use_item(&mut app,ITEM_STONE,2);
        assert_eq!(app.held_stack(),Some(held));assert!(!app.world.contains_chunk(veto));
        // Cama com pé residente e cabeça na região Pending.
        let foot=IVec3::new(10,81,15);
        aim(&mut app,Vec3::new(10.5,83.,13.5),std::f32::consts::PI,-1.15,foot);
        let held=use_item(&mut app,ITEM_BED,1);
        assert_eq!(app.held_stack(),Some(held));assert_eq!(app.world.get_block(foot),AIR);
        assert!(!app.world.contains_chunk(pending));
        assert_eq!(app.world.chunk_count(),1);assert_eq!(app.world.chunk(center).unwrap().blocks(),before);
        assert_eq!(app.world.chunk(center).unwrap().edited,edited);
        assert_eq!(app.streamer.pending_count(),8);assert!(app.drops.is_empty());

        // A mesma ação em uma célula residente ainda coloca/consome.
        let resident=IVec3::new(7,82,14);
        aim(&mut app,Vec3::new(7.5,81.,15.5),0.,0.,resident);
        use_item(&mut app,ITEM_STONE,3);
        assert_eq!(app.world.get_block(resident),STONE);assert_eq!(app.held_stack().unwrap().count,2);
        let water=IVec3::new(9,82,10);
        aim(&mut app,Vec3::new(9.5,81.,12.5),0.,0.,water);
        use_item(&mut app,ITEM_WATER_BUCKET,1);
        assert_eq!(app.world.get_block(water),crate::block::WATER);
        assert_eq!(app.held_stack().unwrap().item,ITEM_BUCKET);
        let bed=IVec3::new(10,81,13);
        aim(&mut app,Vec3::new(10.5,83.,11.5),std::f32::consts::PI,-1.15,bed);
        use_item(&mut app,ITEM_BED,1);
        assert!(crate::block::is_bed(app.world.get_block(bed)));
        assert!(crate::block::is_bed_head(app.world.get_block(bed+IVec3::new(0,0,1))));
        assert!(app.held_stack().is_none());

        let mut next=ready;next.insert(pending,Arc::new(Chunk::new(pending)));
        assert!(publisher.try_publish(Snapshot::qa_certified(identity,1,next,HashSet::from([veto]))));
        let start=Instant::now();while !app.generation.has_stream_work(){assert!(start.elapsed()<Duration::from_secs(5));std::thread::yield_now();}
        assert_eq!(drain(&mut app),0);
        app.player=Player::new(Vec3::new(8.5,81.,8.5));app.plan_streaming();
        assert_eq!(drain(&mut app),1);assert!(app.world.contains_chunk(pending));assert!(!app.world.contains_chunk(veto));
        aim(&mut app,Vec3::new(8.5,81.,18.5),0.,0.,missing);
        use_item(&mut app,ITEM_STONE,3);
        assert_eq!(app.world.get_block(missing),STONE);assert_eq!(app.held_stack().unwrap().count,2);
        println!("SPRING_PENDING_INTERACTION_OK legacy=1 pending_refused=4 veto_refused=1 no_chunk=1 no_consumption=1 resident=3 ready_after=1 drops=0");
    }

    #[test]
    fn provider_pending_tree_app_random_tick_after_ready(){
        use crate::{chunk::Chunk,streaming::{FrameBudget,StreamConfig,ChunkStreamer},
            spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE},farming::FarmRng};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        let pos=IVec3::new(15,81,8);let center=ChunkPos::from_world(pos.x,pos.z);let east=center.offset(1,0);
        let mut chunk=Chunk::new(center);
        chunk.set(15,80,8,crate::block::DIRT);chunk.set(15,81,8,crate::block::SAPLING);
        let make=|app:&mut App|{
            app.world=World::new(0);app.world.insert_chunk(chunk.clone());
            app.screen=ShellScreen::Playing;app.config.radius=1;app.config.load_budget=16;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:16});
            app.player=Player::new(Vec3::new(8.5,81.,8.5));app.farm_rng=FarmRng::new(146116);
        };
        let mut legacy=App::build(AudioEngine::silent_for_test);make(&mut legacy);
        let changed=legacy.farm_tick_at(pos,1);assert!(!changed.is_empty());assert!(legacy.world.contains_chunk(east));
        let mut qa=App::build(AudioEngine::silent_for_test);make(&mut qa);
        let identity=Identity{world:42,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let ready=HashMap::from([(center,Arc::new(chunk))]);
        let snapshot=Snapshot::qa_certified(identity,0,ready.clone(),HashSet::new());
        let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(snapshot,qa.stream_epoch).unwrap();
        qa.generation=pool;
        let drain=|app:&mut App|{
            let start=Instant::now();let mut inserted=0;
            while app.generation.has_stream_work(){
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                inserted+=app.insert_ready(&mut budget);
                assert!(start.elapsed()<Duration::from_secs(10));std::thread::yield_now();
            }
            inserted
        };
        qa.plan_streaming();assert_eq!(drain(&mut qa),0);assert_eq!(qa.streamer.pending_count(),8);
        let before=qa.world.chunk(center).unwrap().blocks().to_vec();let edited=qa.world.chunk(center).unwrap().edited;
        assert!(qa.farm_tick_at(pos,1).is_empty());assert_eq!(qa.world.chunk_count(),1);
        assert_eq!(qa.world.chunk(center).unwrap().blocks(),before);assert_eq!(qa.world.chunk(center).unwrap().edited,edited);
        assert_eq!(qa.world.get_block(pos),crate::block::SAPLING);assert!(!qa.world.contains_chunk(east));
        assert_eq!(qa.streamer.pending_count(),8);
        let mut next=ready;next.insert(east,Arc::new(Chunk::new(east)));
        assert!(publisher.try_publish(Snapshot::qa_certified(identity,1,next,HashSet::new())));
        let start=Instant::now();while !qa.generation.has_stream_work(){assert!(start.elapsed()<Duration::from_secs(5));std::thread::yield_now();}
        assert_eq!(drain(&mut qa),0);qa.plan_streaming();assert_eq!(drain(&mut qa),1);assert_eq!(qa.world.chunk_count(),2);
        // Repetir a mesma tentativa válida do RNG, não acelerar timer.
        qa.farm_rng=FarmRng::new(146116);
        let grew=qa.farm_tick_at(pos,1);assert_eq!(grew,changed);
        for cp in [center,east]{
            let a=legacy.world.chunk(cp).unwrap();let b=qa.world.chunk(cp).unwrap();
            assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
        }
        assert_eq!(qa.world.get_block(pos),crate::block::LOG);
        println!("SPRING_PENDING_TREE_APP_OK pending=1 created=0 partial=0 sapling=1 arrived=1 grown={} legacy=1 exact_buffers=1",grew.len());
    }

    #[test]
    fn provider_pending_unified_app_sequence(){
        use crate::{chunk::Chunk,streaming::{FrameBudget,StreamConfig,ChunkStreamer},
            spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE},farming::FarmRng,item::ITEM_STONE};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        use crate::block::{STONE,DIRT,SAPLING,AIR};
        let center=ChunkPos::new(0,0);let east=center.offset(1,0);
        let south=center.offset(0,1);let north=center.offset(0,-1);
        let floor=|p:ChunkPos|{let mut c=Chunk::new(p);for x in 0..16{for z in 0..16{c.set(x,80,z,STONE);}}c};
        let mut initial=floor(center);initial.set(15,80,8,DIRT);initial.set(15,81,8,SAPLING);
        initial.set(8,82,15,STONE);initial.set(8,82,0,STONE);
        let sapling=IVec3::new(15,81,8);
        let south_target=IVec3::new(8,82,16);let north_target=IVec3::new(8,82,-1);
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(0);app.world.insert_chunk(initial.clone());
        app.survival=SurvivalState::new();app.screen=ShellScreen::Playing;
        app.config.radius=1;app.config.load_budget=16;
        app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:16});
        let id=Identity{world:43,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let ready=HashMap::from([(center,Arc::new(initial.clone()))]);
        let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(Snapshot::qa_certified(id,0,ready.clone(),HashSet::new()),app.stream_epoch).unwrap();
        app.generation=pool;
        let drain=|app:&mut App|{
            let start=Instant::now();let mut inserted=0;
            while app.generation.has_stream_work(){
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                inserted+=app.insert_ready(&mut budget);assert!(start.elapsed()<Duration::from_secs(10));std::thread::yield_now();
            }
            inserted
        };
        let publish=|app:&mut App,snapshot|{
            assert!(publisher.try_publish(snapshot));
            let start=Instant::now();
            while !app.generation.has_stream_work(){assert!(start.elapsed()<Duration::from_secs(5));std::thread::yield_now();}
            assert_eq!(drain(app),0);
            app.player=Player::new(Vec3::new(8.5,81.,8.5));app.plan_streaming();drain(app)
        };
        let place=|app:&mut App,pos:Vec3,yaw:f32,target:IVec3|{
            app.player=Player::new(pos);app.player.yaw=yaw;
            assert_eq!(crate::raycast::raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap().place_pos(),target);
            let held=ItemStack::new(&app.items,ITEM_STONE,3);app.survival.inventory.slots[0]=Some(held);
            app.use_right(true);held
        };
        app.player=Player::new(Vec3::new(8.5,81.,8.5));app.plan_streaming();assert_eq!(drain(&mut app),0);
        assert_eq!(app.streamer.pending_count(),8);
        let held=place(&mut app,Vec3::new(8.5,81.,18.5),0.,south_target);
        assert_eq!(app.held_stack(),Some(held));
        app.farm_rng=FarmRng::new(146116);assert!(app.farm_tick_at(sapling,1).is_empty());
        let wish=Vec3::new(1.,0.,0.);app.player=Player::new(Vec3::new(15.5,81.,4.5));
        for _ in 0..10{app.update_player_movement(wish,false,false,0.05);}
        assert!(app.player.pos.x+crate::physics::PLAYER_HALF_WIDTH<16.001);assert_eq!(app.player.pos.y,81.);
        assert_eq!(app.world.chunk_count(),1);assert_eq!(app.world.chunk(center).unwrap().blocks(),initial.blocks());
        assert_eq!(app.world.chunk(center).unwrap().edited,initial.edited);
        // Veto terminal na região norte; Pending leste/sul permanecem distintos.
        assert_eq!(publish(&mut app,Snapshot::qa_certified(id,1,ready.clone(),HashSet::from([north]))),0);
        let held=place(&mut app,Vec3::new(8.5,81.,-3.5),std::f32::consts::PI,north_target);
        assert_eq!(app.held_stack(),Some(held));assert!(!app.world.contains_chunk(north));
        assert_eq!(app.world.chunk_count(),1);assert_eq!(app.world.chunk(center).unwrap().blocks(),initial.blocks());
        let saved_pose=Player::new(Vec3::new(15.5,81.,4.5));
        let mut next=ready;next.insert(east,Arc::new(floor(east)));next.insert(south,Arc::new(floor(south)));
        assert_eq!(publish(&mut app,Snapshot::qa_certified(id,2,next,HashSet::from([north]))),2);
        assert_eq!(app.world.chunk_count(),3);
        let mut reference=World::new(0);reference.insert_chunk(initial);
        reference.insert_chunk(floor(east));reference.insert_chunk(floor(south));
        let expected=crate::farming::random_tick(&mut reference,sapling,1,&mut FarmRng::new(146116));
        app.farm_rng=FarmRng::new(146116);assert_eq!(app.farm_tick_at(sapling,1),expected);assert_eq!(expected.len(),57);
        for cp in [center,east,south]{let a=app.world.chunk(cp).unwrap();let b=reference.chunk(cp).unwrap();assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());}
        app.player=saved_pose;let mut ref_pose=saved_pose;
        for _ in 0..10{ref_pose.update(&app.world,wish,false,false,0.05);app.update_player_movement(wish,false,false,0.05);assert_eq!(app.player.pos,ref_pose.pos);assert_eq!(app.player.vel,ref_pose.vel);assert_eq!(app.player.on_ground,ref_pose.on_ground);}
        assert!(app.player.pos.x>16.);
        assert_eq!(app.world.get_block(south_target),AIR);
        place(&mut app,Vec3::new(8.5,81.,18.5),0.,south_target);
        assert_eq!(app.world.get_block(south_target),STONE);assert_eq!(app.held_stack().unwrap().count,2);
        assert!(!app.world.contains_chunk(north));assert_eq!(app.world.chunk_count(),3);assert!(app.drops.is_empty());
        println!("SPRING_PENDING_UNIFIED_APP_OK revisions=3 pending=8 veto=1 ready=2 chunks=3 no_partial=1 no_consumption=2 walk_exact=10 grown=57 placed=1");
    }

    #[test]
    fn provider_pending_movement_app_resume_after_ready(){
        use crate::{chunk::Chunk,streaming::{FrameBudget,StreamConfig,ChunkStreamer},
            spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE}};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        let center=ChunkPos::new(0,0);let east=center.offset(1,0);
        let floor=|p:ChunkPos|{let mut c=Chunk::new(p);for x in 0..16{for z in 0..16{c.set(x,80,z,crate::block::STONE);}}c};
        let initial=floor(center);
        let make=|app:&mut App|{
            app.world=World::new(0);app.world.insert_chunk(initial.clone());
            app.screen=ShellScreen::Playing;app.config.radius=1;app.config.load_budget=16;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:16});
            app.player=Player::new(Vec3::new(15.5,81.,8.5));
        };
        let wish=Vec3::new(1.,0.,0.);
        let mut legacy=App::build(AudioEngine::silent_for_test);make(&mut legacy);
        for _ in 0..10{legacy.update_player_movement(wish,false,false,0.05);}
        assert!(legacy.player.pos.x>16.&&legacy.player.pos.y<81.);
        let mut qa=App::build(AudioEngine::silent_for_test);make(&mut qa);
        let id=Identity{world:42,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let ready=HashMap::from([(center,Arc::new(initial))]);
        let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(Snapshot::qa_certified(id,0,ready.clone(),HashSet::new()),qa.stream_epoch).unwrap();
        qa.generation=pool;
        let drain=|app:&mut App|{
            let start=Instant::now();let mut inserted=0;
            while app.generation.has_stream_work(){
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                inserted+=app.insert_ready(&mut budget);assert!(start.elapsed()<Duration::from_secs(10));std::thread::yield_now();
            }
            inserted
        };
        qa.plan_streaming();assert_eq!(drain(&mut qa),0);assert_eq!(qa.streamer.pending_count(),8);
        for _ in 0..10{qa.update_player_movement(wish,false,false,0.05);}
        assert!(qa.player.pos.x+crate::physics::PLAYER_HALF_WIDTH<16.001);assert_eq!(qa.player.pos.y,81.);assert!(qa.player.on_ground);
        assert_eq!(qa.world.chunk_count(),1);assert!(!qa.world.contains_chunk(east));assert_eq!(qa.streamer.pending_count(),8);
        let mut next=ready;next.insert(east,Arc::new(floor(east)));
        assert!(publisher.try_publish(Snapshot::qa_certified(id,1,next,HashSet::new())));
        let start=Instant::now();while !qa.generation.has_stream_work(){assert!(start.elapsed()<Duration::from_secs(5));std::thread::yield_now();}
        assert_eq!(drain(&mut qa),0);qa.plan_streaming();assert_eq!(drain(&mut qa),1);
        let mut reference=qa.player;
        for _ in 0..10{
            reference.update(&qa.world,wish,false,false,0.05);qa.update_player_movement(wish,false,false,0.05);
            assert_eq!(reference.pos,qa.player.pos);assert_eq!(reference.vel,qa.player.vel);assert_eq!(reference.on_ground,qa.player.on_ground);
        }
        assert!(qa.player.pos.x>16.);assert_eq!(qa.player.pos.y,81.);
        println!("SPRING_PENDING_MOVEMENT_APP_OK legacy=1 waiting_steps=10 no_chunk=1 ready=1 resumed_steps=10 exact=1");
    }

    #[test]
    fn provider_pending_vehicle_app_existing_guards(){
        use crate::{chunk::Chunk,streaming::{FrameBudget,StreamConfig,ChunkStreamer},
            spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE},horse::HorseRecord,item::ITEM_OAK_BOAT};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        use crate::block::{STONE,WATER,RAIL};
        let cp=ChunkPos::new(0,0);let east=cp.offset(1,0);let west=cp.offset(-1,0);
        let region=|p:ChunkPos|{let mut c=Chunk::new(p);for x in 0..16{for z in 0..16{
            c.set(x,80,z,STONE);if (3..=5).contains(&z){c.set(x,81,z,WATER);}
            if z==12{c.set(x,81,z,RAIL);}
        }}c};
        let first=region(cp);
        let yaw=-std::f32::consts::FRAC_PI_2;
        let drain=|app:&mut App|{
            let start=Instant::now();let mut inserted=0;
            while app.generation.has_stream_work(){
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                inserted+=app.insert_ready(&mut budget);assert!(start.elapsed()<Duration::from_secs(10));std::thread::yield_now();
            }inserted
        };
        for kind in 0..3{
            let init=|app:&mut App|{
                app.world=World::new(0);app.world.insert_chunk(first.clone());
                app.survival=SurvivalState::new();app.screen=ShellScreen::Playing;
                app.config.radius=1;app.config.load_budget=16;
                app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:16});
                app.player=Player::new(Vec3::new(8.5,81.,8.5));app.grabbed=true;
                app.keys.insert(KeyCode::KeyW);app.player.yaw=yaw;
            };
            let mut qa=App::build(AudioEngine::silent_for_test);init(&mut qa);
            let mut legacy=App::build(AudioEngine::silent_for_test);init(&mut legacy);
            let id=Identity{world:55+kind as u128,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
            let ready=HashMap::from([(cp,Arc::new(first.clone()))]);
            let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(Snapshot::qa_certified(id,0,ready.clone(),HashSet::from([west])),qa.stream_epoch).unwrap();
            qa.generation=pool;qa.plan_streaming();assert_eq!(drain(&mut qa),0);
            let mount=|app:&mut App,x:f32|{
                app.detach_vehicle();
                match kind{
                    0=>{
                        app.boats=crate::boat::BoatFleet::default();
                        let pos=Vec3::new(x,81.7,4.5);
                        let id=app.boats.place(&app.world,pos,app.player.yaw).unwrap();
                        assert!(app.boats.board(&app.world,id,pos));app.apply_vehicle_seat(app.boats.rider_position().unwrap());
                    }
                    1=>{
                        app.carts=crate::minecart::CartFleet::default();
                        let id=app.carts.place(&app.world,IVec3::new(x as i32,81,12),app.player.yaw).unwrap();
                        let pos=app.carts.carts()[0].record.pos;
                        assert!(app.carts.board(&app.world,id,pos));app.apply_vehicle_seat(app.carts.rider_position().unwrap());
                    }
                    _=>{
                        let pos=Vec3::new(x,81.,8.5);
                        assert!(app.horses.restore(&[HorseRecord{id:1,pos,yaw:app.player.yaw,temper:100,tamed:true,saddled:true,health:20.,armor:None}]));
                        assert!(app.horses.board(&app.world,1,pos));app.apply_vehicle_seat(app.horses.rider_position().unwrap());
                    }
                }
            };
            let tick=|app:&mut App| match kind{0=>app.update_boats(0.05),1=>app.update_carts(0.05),_=>app.update_horses(0.05)};
            let half=match kind{0=>crate::boat::HALF_WIDTH,1=>crate::minecart::HALF_WIDTH,_=>0.69};
            if kind==0{
                let stack=ItemStack::new(&qa.items,ITEM_OAK_BOAT,1);
                qa.survival.inventory.slots[0]=Some(stack);
                for x in [15.5,0.5]{qa.player=Player::new(Vec3::new(x,83.,4.5));qa.player.pitch=-std::f32::consts::FRAC_PI_2;
                    assert!(!qa.use_boat(qa.player.eye(),qa.player.look_dir()));
                    assert_eq!(qa.held_stack(),Some(stack));assert!(qa.boats.boats().is_empty());}
                qa.player.yaw=yaw;qa.survival.inventory.slots[0]=None;
            }
            for app in [&mut qa,&mut legacy]{app.player.yaw=yaw;mount(app,13.5);}
            for _ in 0..60{assert!(tick(&mut qa));assert!(tick(&mut legacy));
                assert_eq!(qa.player.pos,legacy.player.pos);assert!(qa.player.pos.x+half<=16.001);
            }
            assert!(qa.player.pos.x>14.5);assert_eq!(qa.world.chunk_count(),1);
            assert_eq!(qa.world.chunk(cp).unwrap().blocks(),first.blocks());
            let before=qa.player.pos;
            let mut next=ready;next.insert(east,Arc::new(region(east)));
            assert!(publisher.try_publish(Snapshot::qa_certified(id,1,next,HashSet::from([west]))));
            let start=Instant::now();while !qa.generation.has_stream_work(){assert!(start.elapsed()<Duration::from_secs(5));std::thread::yield_now();}
            assert_eq!(drain(&mut qa),0);qa.plan_streaming();assert_eq!(drain(&mut qa),1);
            legacy.world.insert_chunk(region(east));
            // A chegada mantém assento/pose e o estado interno do veículo.
            for _ in 0..20{assert!(tick(&mut qa));assert!(tick(&mut legacy));assert_eq!(qa.player.pos,legacy.player.pos);}
            assert!(qa.player.pos.x>16. && qa.player.pos.x>before.x);
            assert_eq!(qa.world.chunk_count(),2);assert!(!qa.world.contains_chunk(west));
            // Veto na direção oposta, com mesma física do controle.
            for app in [&mut qa,&mut legacy]{app.player.yaw=-yaw;mount(app,2.5);}
            for _ in 0..60{assert!(tick(&mut qa));assert!(tick(&mut legacy));assert_eq!(qa.player.pos,legacy.player.pos);assert!(qa.player.pos.x-half>=-0.001);}
            assert!(qa.player.pos.x<1.5);assert_eq!(qa.world.chunk_count(),2);
            assert!(!qa.world.contains_chunk(west));assert!(qa.drops.is_empty());
        }
        println!("SPRING_PENDING_VEHICLE_APP_OK vehicles=3 pending_steps=180 ready_steps=60 veto_steps=180 exact=420 placement_refused=2 no_consumption=2 no_chunk=1");
    }

    #[test]
    fn provider_pending_bonemeal_app_refuses_without_rng_or_consumption(){
        use crate::{chunk::Chunk,streaming::{FrameBudget,StreamConfig,ChunkStreamer},
            spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE},farming::{FarmRng,BoneMealResult},item::ITEM_BONE_MEAL};
        use std::{collections::{HashMap,HashSet},sync::Arc};
        use crate::block::{DIRT,SAPLING,STONE};
        let cp=ChunkPos::new(0,0);let east=cp.offset(1,0);let west=cp.offset(-1,0);
        let a=IVec3::new(15,81,8);let b=IVec3::new(0,81,8);
        let c=IVec3::new(8,81,8);
        let mut center=Chunk::new(cp);
        for p in [a,b,c]{center.set(p.x,80,p.z,DIRT);center.set(p.x,81,p.z,SAPLING);}
        center.set(8,82,8,STONE); // impedimento conhecido: ainda consome.
        let init=|app:&mut App|{
            app.world=World::new(0);app.world.insert_chunk(center.clone());
            app.survival=SurvivalState::new();app.screen=ShellScreen::Playing;
            app.config.radius=1;app.config.load_budget=16;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:16});
            app.player=Player::new(Vec3::new(8.5,81.,8.5));app.farm_rng=FarmRng::new(6);
            app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BONE_MEAL,3));
        };
        let click=|app:&mut App,p:IVec3|{
            app.player=Player::new(Vec3::new(p.x as f32+0.5,80.,p.z as f32+2.5));
            let hit=crate::raycast::raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap();
            assert_eq!(hit.block,p);app.use_right(true);
        };
        let mut legacy=App::build(AudioEngine::silent_for_test);init(&mut legacy);click(&mut legacy,a);
        assert_eq!(legacy.held_stack().unwrap().count,2);assert_eq!(legacy.world.get_block(a),SAPLING);
        assert_eq!(legacy.world.chunk_count(),1);drop(legacy);
        let mut app=App::build(AudioEngine::silent_for_test);init(&mut app);
        let id=Identity{world:44,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let ready=HashMap::from([(cp,Arc::new(center.clone()))]);
        let (pool,publisher)=crate::jobs::GenerationPool::with_qa_spring_runtime(Snapshot::qa_certified(id,0,ready.clone(),HashSet::from([west])),app.stream_epoch).unwrap();
        app.generation=pool;
        let drain=|app:&mut App|{
            let start=Instant::now();let mut inserted=0;
            while app.generation.has_stream_work(){
                let mut budget=FrameBudget::new([true,false,false],[3.5,0.4,1.3]);
                inserted+=app.insert_ready(&mut budget);
                assert!(start.elapsed()<Duration::from_secs(10));std::thread::yield_now();
            }
            inserted
        };
        app.plan_streaming();assert_eq!(drain(&mut app),0);
        for p in [a,b,a,b]{click(&mut app,p);assert_eq!(app.held_stack().unwrap().count,3);}
        assert_eq!(app.world.chunk_count(),1);assert_eq!(app.world.chunk(cp).unwrap().blocks(),center.blocks());assert_eq!(app.world.chunk(cp).unwrap().edited,center.edited);
        let mut next=ready;next.insert(east,Arc::new(Chunk::new(east)));
        assert!(publisher.try_publish(Snapshot::qa_certified(id,1,next,HashSet::from([west]))));
        let start=Instant::now();while !app.generation.has_stream_work(){assert!(start.elapsed()<Duration::from_secs(5));std::thread::yield_now();}
        assert_eq!(drain(&mut app),0);app.player=Player::new(Vec3::new(8.5,81.,8.5));app.plan_streaming();assert_eq!(drain(&mut app),1);
        let mut reference=World::new(0);reference.insert_chunk(center);reference.insert_chunk(Chunk::new(east));
        let mut rng=FarmRng::new(6);
        let BoneMealResult::Grew(edits)=crate::farming::apply_bone_meal(&mut reference,a,&mut rng) else {panic!("controle deve crescer");};
        click(&mut app,a);assert_eq!(app.held_stack().unwrap().count,2);
        assert_eq!(edits.len(),57);
        for p in [cp,east]{let x=app.world.chunk(p).unwrap();let y=reference.chunk(p).unwrap();
            assert_eq!(x.blocks(),y.blocks());assert_eq!(x.sky_light(),y.sky_light());assert_eq!(x.block_light(),y.block_light());}
        click(&mut app,b);assert_eq!(app.held_stack().unwrap().count,2);assert!(!app.world.contains_chunk(west));
        // O resultado residente obstruído mantém o débito normal.
        assert_eq!(crate::farming::apply_bone_meal(&mut reference,c,&mut rng),BoneMealResult::ConsumedNoGrowth);
        click(&mut app,c);assert_eq!(app.held_stack().unwrap().count,1);assert_eq!(app.world.get_block(c),SAPLING);
        assert_eq!(app.world.chunk_count(),2);assert!(app.drops.is_empty());
        println!("SPRING_PENDING_BONEMEAL_APP_OK legacy_consumes=1 deferred=5 no_rng=1 no_partial=1 ready=1 edits=57 obstructed_consumes=1 veto=1 chunks=2");
    }

    #[test]
    fn piloto_worker_pendente_ou_recusado_nao_publica_arquivo() {
        let root=Scratch(std::env::temp_dir().join(format!("tc-piloto-veto-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let worlds=root.0.join("mundo-nascentes-piloto").join(WORLDS_DIR);
        std::fs::create_dir_all(&worlds).unwrap();
        let previous=crate::shell::create_world_entry(&worlds,"Controle existente",99,GameMode::Survival.name()).unwrap();
        crate::save::save_world(&World::new(99),&previous.save_path).unwrap();
        let control=std::fs::read(&previous.save_path).unwrap();
        for disconnected in [false,true] {
            let (producer,result)=mpsc::channel();
            let mut app=App::build(AudioEngine::silent_for_test);
            app.start_loading("Preparando",PendingAction::CreateSpring {
                name:"Novo".into(),seed:7,mode:GameMode::Survival,result,worlds:worlds.clone(),ship:None,
            });
            for _ in 0..32 {app.shell_after_draw();}
            assert_eq!(app.screen,ShellScreen::Loading);
            assert!(app.current_world.is_none());
            assert_eq!(list_worlds(&worlds).len(),1);
            if !disconnected {
                assert!(producer.send(Err(crate::spring_pilot::SpringPilotError::NoContainedSpring)).is_ok());
            }
            drop(producer);
            for _ in 0..8 {app.shell_after_draw();}
            assert_eq!(app.screen,ShellScreen::Error);
            assert!(app.current_world.is_none());
            assert_eq!(list_worlds(&worlds).len(),1);
            assert_eq!(std::fs::read(&previous.save_path).unwrap(),control);
        }
        println!("SPRING_PILOT_FAIL_CLOSED_OK cases=2 pending_polls=64 new_worlds=0 control_unchanged=1");
    }

    #[test]
    fn piloto_no_menu_normal_reabre_com_chunks_frios_e_preserva_controle() {
        let root=Scratch(std::env::temp_dir().join(format!("tc-piloto-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let invalid=root.0.join("fora").join(WORLDS_DIR);
        let worlds=root.0.join("mundo-nascentes-piloto").join(WORLDS_DIR);
        std::fs::create_dir_all(&invalid).unwrap();
        std::fs::create_dir_all(&worlds).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        app.start_spring_creation(&invalid,"Não pode criar",0,GameMode::Survival,None);
        assert_eq!(app.screen,ShellScreen::Error);
        assert!(list_worlds(&invalid).is_empty());
        let previous=crate::shell::create_world_entry(&worlds,"Controle existente",99,GameMode::Survival.name()).unwrap();
        crate::save::save_world(&World::new(99),&previous.save_path).unwrap();
        let control=std::fs::read(&previous.save_path).unwrap();

        // Seed escolhida pela própria preparação do mundo, não por
        // cenário assinado, câmera teletransportada ou arquivo de QA.
        let mut admitted=None;
        for seed in 0..12 {
            app.start_spring_creation(&worlds,"Mundo de nascente natural",seed,GameMode::Survival,None);
            assert_eq!(app.screen,ShellScreen::Loading);
            assert_eq!(list_worlds(&worlds).len(),1,"publicou enquanto worker estava pendente");
            let begin=Instant::now();
            while app.screen==ShellScreen::Loading {
                app.shell_after_draw();
                assert!(begin.elapsed()<Duration::from_secs(180),"timeout worker");
                std::thread::sleep(Duration::from_millis(5));
            }
            if app.screen==ShellScreen::Playing {admitted=Some(seed);break;}
            assert_eq!(app.screen,ShellScreen::Error);
            assert_eq!(list_worlds(&worlds).len(),1);
            println!("SPRING_PILOT_MENU_REJECT seed={seed} motivo={}",app.error_message);
        }
        let seed=admitted.expect("nenhum spawn admitido na amostra");
        assert_eq!(app.survival.mode,GameMode::Survival);
        assert_eq!(app.world.dimension,Dimension::Overworld);
        assert_eq!(app.world.chunk_count(),25);
        let spawn=app.player.pos;
        let entry=app.current_world.clone().unwrap();
        assert_eq!(entry.name,"Mundo de nascente natural");
        assert!(app.city_profile.is_none());
        let saved=crate::save::load_game(&entry.save_path).unwrap();
        let expected:Vec<_>=saved.world.chunks().map(|c|(c.pos,c.blocks().to_vec())).collect();
        let mut writes=Vec::new();
        for (pos,blocks) in &expected {
            let natural=crate::generation::generate_chunk(seed,*pos);
            let (ox,oz)=pos.origin();
            for (i,(&before,&after)) in natural.blocks().iter().zip(blocks).enumerate() {
                if before==after {continue;}
                let n=crate::chunk::CHUNK_SIZE as usize;
                let p=IVec3::new(ox+(i%n) as i32,(i/(n*n)) as i32,oz+(i/n%n) as i32);
                assert!(crate::block::is_water(after));
                assert!(p.y<crate::generation::terrain_height(seed,p.x,p.z)-12);
                assert!(matches!(before,crate::block::AIR|crate::block::STONE|crate::block::DEEPSLATE));
                writes.push((p,after));
            }
        }
        assert!(writes.len()>2 && !expected.is_empty());
        let verify=|app:&App| {
            for (pos,blocks) in &expected { assert_eq!(app.world.chunk(*pos).unwrap().blocks(),blocks); }
            for &(p,id) in &writes {assert_eq!(app.world.get_block(p),id);}
        };
        verify(&app);

        // Novo App abre o mesmo save no menu comum, sem flag ou cena QA.
        let mut reopened=App::build(AudioEngine::silent_for_test);
        reopened.open_world(entry.clone());
        assert_eq!(reopened.screen,ShellScreen::Playing,"{}",reopened.error_message);
        assert_eq!(reopened.player.pos,spawn);
        let center=ChunkPos::from_world(spawn.x.floor() as i32,spawn.z.floor() as i32);
        for _ in 0..1200 {
            let _=reopened.fluids.tick(&mut reopened.world,0.05);
            reopened.fluids.process_light(&mut reopened.world,Some(center));
        }
        verify(&reopened);
        // Descarga real pelo planejador. Somente os chunks editados
        // persistem frios; não entram no conjunto ativo nem no mesh.
        let travel=(reopened.config.radius+4)*crate::chunk::CHUNK_SIZE;
        reopened.player.pos=spawn+Vec3::new(travel as f32,0.,0.);
        reopened.plan_streaming();
        assert!(expected.iter().all(|(p,_)|!reopened.streamer.is_active(*p)));
        verify(&reopened);
        assert!(reopened.save_game(),"{}",reopened.error_message);
        drop(reopened);

        let mut cold=App::build(AudioEngine::silent_for_test);
        cold.open_world(entry.clone());
        assert_eq!(cold.screen,ShellScreen::Playing,"{}",cold.error_message);
        assert!(expected.iter().all(|(p,_)|!cold.streamer.is_active(*p)));
        verify(&cold);
        let away=ChunkPos::from_world(cold.player.pos.x.floor() as i32,cold.player.pos.z.floor() as i32);
        for _ in 0..1200 {
            cold.fluids.tick(&mut cold.world,0.05);
            cold.fluids.process_light(&mut cold.world,Some(away));
        }
        verify(&cold);
        // Retorna pela mesma operação de prime usada nas viagens,
        // reconstruindo terreno natural sem reaplicar a proposta.
        cold.player.pos=spawn;
        cold.reset_streaming_around_player();
        assert!(expected.iter().all(|(p,_)|cold.streamer.is_active(*p)));
        for _ in 0..1200 {
            cold.fluids.tick(&mut cold.world,0.05);
            cold.fluids.process_light(&mut cold.world,Some(center));
        }
        verify(&cold);
        assert!(cold.save_game(),"{}",cold.error_message);
        assert_eq!(std::fs::read(&previous.save_path).unwrap(),control);
        assert_eq!(list_worlds(&worlds).len(),2);
        println!("SPRING_PILOT_APP_OK seed={seed} writes={} edited={} reopens=2 cold=1 control_unchanged=1",writes.len(),expected.len());
    }

    #[cfg(feature="experimental-natural-springs")]
    #[test]
    #[ignore="QA App staged arrival real provider, sem luz/mesh/colisão provisórios"]
    fn certified_arrival_app_pending_commit_cancel_and_resident(){certified_arrival_app_pending_commit_cancel_and_resident_mode(false);}
    #[cfg(feature="experimental-natural-springs")]
    #[test]
    #[ignore="QA App real com stamp exato e staged arrival"]
    fn certified_stamped_arrival_app_pending_commit_cancel_and_resident(){certified_arrival_app_pending_commit_cancel_and_resident_mode(true);}
    #[cfg(feature="experimental-natural-springs")]
    fn certified_arrival_app_pending_commit_cancel_and_resident_mode(stamped:bool){
        use crate::{spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE},streaming::FrameBudget,spring_arrival_txn_qa::same_raw};
        let root=Scratch(std::env::temp_dir().join(format!("tc-arrival-app-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let worlds=root.0.join("mundo-nascentes-piloto").join(WORLDS_DIR);
        std::fs::create_dir_all(&worlds).unwrap();
        let (prepared,ready,footprint)=crate::spring_pilot::qa_provider_app_fixture();
        let spawn=prepared.spawn();let center=ChunkPos::from_world(spawn.0,spawn.2);let east=center.offset(5,0);
        let identity=Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let expected=std::sync::Arc::clone(&ready[&east]);
        let snapshot=Snapshot::qa_certified(identity,0,ready,std::collections::HashSet::new());
        let mut trial=App::build(AudioEngine::silent_for_test);
        trial.config.radius=1;trial.config.load_budget=1;trial.config.insert_budget=1;
        trial.publish_spring_world(&worlds,"Chegada em duas fases",0,GameMode::Survival,None,prepared);
        assert_eq!(trial.screen,ShellScreen::Playing);let source=trial.current_world.clone().unwrap();let original=std::fs::read(&source.save_path).unwrap();
        let (pool,_)=crate::jobs::GenerationPool::with_qa_spring_runtime(snapshot,trial.stream_epoch).unwrap();
        trial.generation=pool;trial.qa_arrival=Some(QaArrivalState::new(identity,trial.stream_epoch));
        trial.qa_arrival.as_mut().unwrap().stamped=stamped;
        let locate=|app:&mut App,p:ChunkPos|{
            let (x,z)=p.origin();app.player.pos=Vec3::new(x as f32+8.5,210.,z as f32+8.5);app.player.vel=Vec3::new(0.,0.,0.);
        };
        let insert=|app:&mut App|{
            let eligible=app.generation.has_stream_work()||app.qa_arrival.as_ref().unwrap().lane.busy();
            let mut budget=FrameBudget::new([eligible,false,false],[3.5,0.4,1.3]);app.insert_ready(&mut budget)
        };
        let pending=|app:&mut App,p:ChunkPos|{
            assert!(!app.world.contains_chunk(p)&&!app.streamer.is_active(p)&&!app.mesh_queued.contains(&p));
            let (x,z)=p.origin();assert!(!app.spring_interaction_ready(IVec3::new(x+8,210,z+8)));
            let before=app.player.pos;app.update_player_movement(Vec3::new(1.,0.,0.),false,false,0.05);assert_eq!(app.player.pos,before);
        };
        let stage_for=|app:&mut App,p:ChunkPos|{
            locate(app,p);let start=Instant::now();
            loop{
                app.plan_streaming();insert(app);
                if app.qa_arrival.as_ref().unwrap().target==Some(p){break;}
                assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
            }
            pending(app,p);
        };
        locate(&mut trial,east);trial.plan_streaming();
        // Setup de comparação: S14 prova unload separadamente. Remove
        // qualquer luz antiga de vizinho descarregado antes da primeira chegada.
        let resident:Vec<_>=trial.world.chunks().map(|c|c.pos).collect();trial.world.relight_positions(&resident);
        stage_for(&mut trial,east);
        let start=Instant::now();let mut pending_frames=0;let mut arrived=0;
        while !trial.streamer.is_active(east){
            trial.plan_streaming();let count=insert(&mut trial);arrived+=count;
            if !trial.streamer.is_active(east){pending(&mut trial,east);pending_frames+=1;}
            assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
        }
        assert_eq!(arrived,1);assert!(pending_frames>=11);
        assert!(same_raw(trial.world.chunk(east).unwrap(),&expected));assert!(trial.mesh_queued.contains(&east));
        let (x,z)=east.origin();assert!(trial.spring_interaction_ready(IVec3::new(x+8,210,z+8)));
        for (&p,&id) in &footprint{if ChunkPos::from_world(p.x,p.z)==east{assert_eq!(trial.world.get_block(p),id);}}
        let sample=|w:&World|{
            let mut out:Vec<_>=w.chunks().map(|c|(c.pos,c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b).collect::<Vec<_>>())).collect();
            out.sort_by_key(|e|e.0);out
        };
        let before=sample(&trial.world);let resident:Vec<_>=trial.world.chunks().map(|c|c.pos).collect();trial.world.relight_positions(&resident);assert!(before==sample(&trial.world),"luz após callback difere");
        trial.player.flying=true;let before=trial.player.pos;trial.update_player_movement(Vec3::new(1.,0.,0.),false,false,0.05);assert_ne!(trial.player.pos,before);
        // Edicao residente externa durante stage vence; retry -> plan.loaded.
        let edit_chunk=east.offset(1,0);stage_for(&mut trial,edit_chunk);
        let (x,z)=edit_chunk.origin();let edit=IVec3::new(x+8,210,z+8);trial.world.set_block(edit,crate::block::GLOWSTONE);
        let start=Instant::now();while !trial.streamer.is_active(edit_chunk){
            trial.plan_streaming();insert(&mut trial);assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
        }
        assert_eq!(trial.world.get_block(edit),crate::block::GLOWSTONE);assert_eq!(trial.qa_arrival.as_ref().unwrap().stale,1);
        // Cancelamento durante worker + re-request de mesma posição.
        let cancelled=east.offset(0,1);stage_for(&mut trial,cancelled);
        for _ in 0..12{trial.plan_streaming();insert(&mut trial);}
        let serial=trial.qa_arrival.as_ref().unwrap().serial;
        locate(&mut trial,center.offset(-4,0));trial.plan_streaming();
        assert!(trial.qa_arrival.as_ref().unwrap().target.is_none());assert!(!trial.world.contains_chunk(cancelled));
        let start=Instant::now();while trial.qa_arrival.as_ref().unwrap().lane.busy(){
            insert(&mut trial);assert!(!trial.world.contains_chunk(cancelled));assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
        }
        locate(&mut trial,cancelled);let start=Instant::now();
        while !trial.streamer.is_active(cancelled){trial.plan_streaming();insert(&mut trial);assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));}
        assert!(trial.qa_arrival.as_ref().unwrap().serial>serial);
        assert_eq!(trial.world.get_block(edit),crate::block::GLOWSTONE);assert!(trial.world.contains_chunk(cancelled));
        assert_eq!(std::fs::read(&source.save_path).unwrap(),original);
        let q=trial.qa_arrival.as_mut().unwrap();q.costs.sort_by(f64::total_cmp);q.captures.sort_by(f64::total_cmp);q.commits.sort_by(f64::total_cmp);
        let p95=|v:&[f64]|v[(v.len()-1)*95/100];
        assert!(q.completed>=2&&q.cancelled==1&&q.stale==1);
        let success:Vec<_>=q.profiles.iter().filter(|p|p.success).collect();
        assert!(success.len()>=2);
        let max=|f:fn(&crate::spring_arrival_txn_qa::CommitProfile)->f64|success.iter().map(|p|f(p)).fold(0.,f64::max);
        println!("SPRING_APP_COMMIT_PROFILE_OK stamped={stamped} commits={} validate_max_ms={:.4} publish_max_ms={:.4} release_max_ms={:.4} stage_total_max_ms={:.4} callbacks_max_ms={:.4} full_commit_max_ms={:.4} halo_max={} bytes_max={}",
            success.len(),max(|p|p.validate_ms),max(|p|p.publish_ms),max(|p|p.release_ms),max(|p|p.total_ms),
            q.callbacks.iter().copied().fold(0.,f64::max),q.commits.iter().copied().fold(0.,f64::max),
            success.iter().map(|p|p.halo_resident).max().unwrap(),success.iter().map(|p|p.halo_bytes).max().unwrap());
        let full_max=q.costs.iter().copied().fold(0.,f64::max);
        println!("SPRING_STAMP_APP_BUDGET stamped={stamped} full_frame_max_ms={full_max:.4} full_commit_max_ms={:.4} accept={}",
            q.commits.iter().copied().fold(0.,f64::max),u8::from(full_max<=0.5));
        println!("SPRING_ARRIVAL_APP_OK pending_frames={pending_frames} no_mesh=1 no_collision=1 no_interaction=1 ready=1 light_exact=1 resident_wins=1 cancel=1 re_request=1 source_unchanged=1 frames={} frame_p95_ms={:.4} capture_p95_ms={:.4} commit_p95_ms={:.4} budget_ok={} test_only=1",q.costs.len(),p95(&q.costs),p95(&q.captures),p95(&q.commits),u8::from(p95(&q.costs).max(p95(&q.captures)).max(p95(&q.commits))<=0.5));
    }


    #[cfg(feature="experimental-natural-springs")]
    #[test]
    #[ignore="App real QA: chegada/saída estampadas, um worker, reentrada room0"]
    fn certified_stamp_app_arrival_departure_shared_reentry_room_zero(){
        use crate::{spring_runtime::{Identity,Snapshot,PROVIDER_RECIPE},streaming::{FrameBudget,ChunkStreamer,StreamConfig},
            spring_arrival_txn_qa::same_raw};
        let root=Scratch(std::env::temp_dir().join(format!("tc-departure-app-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let worlds=root.0.join("mundo-nascentes-piloto").join(WORLDS_DIR);std::fs::create_dir_all(&worlds).unwrap();
        let (prepared,ready,_)=crate::spring_pilot::qa_provider_app_fixture();let spawn=prepared.spawn();
        let center=ChunkPos::from_world(spawn.0,spawn.2);let identity=Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
        let mut trial=App::build(AudioEngine::silent_for_test);trial.config.radius=1;trial.config.load_budget=1;trial.config.insert_budget=1;
        trial.publish_spring_world(&worlds,"Saída e retorno atômicos",0,GameMode::Survival,None,prepared);
        assert_eq!(trial.screen,ShellScreen::Playing);let source=trial.current_world.clone().unwrap();let original=std::fs::read(&source.save_path).unwrap();
        let b=[center.offset(2,0),center.offset(1,0),center.offset(2,1),center.offset(2,-1)].into_iter()
            .find(|&p|trial.world.chunk(p).is_some_and(|c|!c.edited)&&trial.world.contains_chunk(p.offset(-1,0))).unwrap();
        let a=b.offset(-1,0);let expected=std::sync::Arc::clone(&ready[&b]);assert_eq!(expected.get(0,230,8),crate::block::AIR);
        let snapshot=Snapshot::qa_certified(identity,0,ready,std::collections::HashSet::new());
        let (pool,_)=crate::jobs::GenerationPool::with_qa_spring_runtime(snapshot,trial.stream_epoch).unwrap();trial.generation=pool;
        trial.streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:0,load_budget:1});
        trial.streamer.qa_hold_departures();assert_eq!(trial.streamer.prime_resident_only(&trial.world,a,0),vec![a]);
        assert_eq!(trial.streamer.prime_resident_only(&trial.world,b,0),vec![b]);
        trial.qa_arrival=Some(QaArrivalState::new(identity,trial.stream_epoch));
        {let q=trial.qa_arrival.as_mut().unwrap();q.stamped=true;q.departure_enabled=true;}
        let (bx,bz)=b.origin();let glow=IVec3::new(bx,230,bz+8);let watched=IVec3::new(bx-1,230,bz+8);
        let set_source=|app:&mut App|{
            assert!(!app.world.chunk(b).unwrap().edited);
            app.world.ensure_chunk(b).set(0,230,8,crate::block::GLOWSTONE);
            let all:Vec<_>=app.world.chunks().map(|c|c.pos).collect();app.world.relight_positions(&all);
            assert_eq!(app.world.get_light(watched).1,14);
        };
        set_source(&mut trial);
        let locate=|app:&mut App,p:ChunkPos|{let (x,z)=p.origin();app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);app.player.vel=Vec3::new(0.,0.,0.);};
        let insert=|app:&mut App|{
            let q=app.qa_arrival.as_ref().unwrap();assert!(!(q.lane.busy()&&q.departure_lane.busy()));
            let eligible=app.generation.has_stream_work()||q.busy()||app.streamer.qa_departure_pending().is_some();
            let mut budget=FrameBudget::new([eligible,false,false],[3.5,0.4,1.3]);app.insert_ready(&mut budget)
        };
        let step=|app:&mut App|{app.plan_streaming();insert(app)};
        let check_reference=|app:&App|{
            let mut reference=World::spring_probe_from_chunks(app.world.seed,app.world.chunks().cloned().collect());
            let all:Vec<_>=reference.chunks().map(|c|c.pos).collect();reference.relight_positions(&all);
            for live in app.world.chunks(){let c=reference.chunk(live.pos).unwrap();assert!(live.sky_light()==c.sky_light()&&live.block_light()==c.block_light());}
        };
        // A continua ativo, B fora do raio. B perde mesh mas conserva
        // residente e luz correta, sem ausência/collision inventada.
        let away=a.offset(-1,0);locate(&mut trial,away);let mesh_before=trial.mesh_version.get(&a).copied().unwrap_or(0);
        trial.plan_streaming();assert_eq!(trial.streamer.qa_departure_pending(),Some(b));
        assert!(trial.streamer.is_active(a)&&!trial.streamer.is_active(b)&&trial.world.contains_chunk(b));
        assert!(!trial.mesh_queued.contains(&b));assert_eq!(trial.world.get_light(watched).1,14);
        let start=Instant::now();let mut held_frames=0;
        while trial.world.contains_chunk(b){
            step(&mut trial);
            if trial.world.contains_chunk(b){
                assert!(!trial.streamer.is_active(b));assert_eq!(trial.world.get_light(watched).1,14);held_frames+=1;
            }
            assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
        }
        assert!(held_frames>=12);assert_eq!(trial.world.get_light(watched).1,0);assert!(!trial.spring_interaction_ready(glow));
        assert!(trial.mesh_version.get(&a).copied().unwrap_or(0)>mesh_before);
        assert_eq!(trial.qa_arrival.as_ref().unwrap().departures,1);check_reference(&trial);
        // Reentrada fria real: provider devolve o chunk certificado
        // original, sem o glow sintético não editado.
        locate(&mut trial,b);let start=Instant::now();let mut pending_frames=0;
        while !trial.streamer.is_active(b){
            step(&mut trial);
            if !trial.streamer.is_active(b){assert!(!trial.world.contains_chunk(b)&&!trial.mesh_queued.contains(&b));pending_frames+=1;}
            assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
        }
        assert!(pending_frames>=12);assert!(same_raw(trial.world.chunk(b).unwrap(),&expected));
        assert_eq!(trial.world.get_block(glow),crate::block::AIR);assert_eq!(trial.world.get_light(watched).1,0);check_reference(&trial);
        // Reentrada ANTES da remoção, enquanto worker ainda ocupa lane:
        // room=0 não impede plan.loaded/mesh do residente válido.
        set_source(&mut trial);locate(&mut trial,away);step(&mut trial);
        assert_eq!(trial.streamer.qa_departure_pending(),Some(b));
        for _ in 0..12{step(&mut trial);}
        assert!(trial.qa_arrival.as_ref().unwrap().departure_lane.busy());
        locate(&mut trial,b);trial.plan_streaming();
        assert!(trial.streamer.is_active(b)&&trial.world.contains_chunk(b)&&trial.mesh_queued.contains(&b));
        assert!(trial.qa_arrival.as_ref().unwrap().departure_target.is_none());assert_eq!(trial.world.get_light(watched).1,14);
        let start=Instant::now();while trial.qa_arrival.as_ref().unwrap().departure_lane.busy(){
            step(&mut trial);assert!(trial.world.contains_chunk(b));assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
        }
        assert_eq!(trial.qa_arrival.as_ref().unwrap().departure_cancelled,1);
        // Edição durante retenção é autoritativa e não removida.
        locate(&mut trial,away);step(&mut trial);assert_eq!(trial.streamer.qa_departure_pending(),Some(b));
        trial.world.set_block(glow,crate::block::STONE);trial.plan_streaming();
        let start=Instant::now();while trial.qa_arrival.as_ref().unwrap().departure_lane.busy(){
            step(&mut trial);assert!(trial.world.contains_chunk(b));assert!(start.elapsed()<Duration::from_secs(30));std::thread::sleep(Duration::from_micros(250));
        }
        assert!(trial.world.contains_chunk(b)&&trial.world.chunk(b).unwrap().edited);assert_eq!(trial.world.get_block(glow),crate::block::STONE);
        assert_eq!(trial.world.get_light(watched).1,0);assert_eq!(std::fs::read(&source.save_path).unwrap(),original);
        let q=trial.qa_arrival.as_ref().unwrap();assert_eq!(q.departures,1);assert_eq!(q.departure_cancelled,2);assert_eq!(q.departure_stale,0);assert!(q.completed>=1);
        let max=|v:&[f64]|v.iter().copied().fold(0.,f64::max);
        let (dep,commit,capture,worker,arr)=(max(&q.departure_costs),max(&q.departure_commits),max(&q.departure_captures),max(&q.departure_workers),max(&q.costs));
        println!("SPRING_SHARED_APP_ARRIVAL_DEPARTURE_OK held_frames={held_frames} pending_frames={pending_frames} worker=1 before_light=14 after_light=0 cold_ready=1 no_ghost=1 reentry_room0=1 edit_wins=1 cancel=2 source_unchanged=1 departure_frame_max_ms={dep:.4} departure_commit_max_ms={commit:.4} departure_capture_max_ms={capture:.4} departure_worker_max_ms={worker:.4} arrival_frame_max_ms={arr:.4} budget_ok={} test_only=1",u8::from(dep<=0.5&&commit<=0.5&&capture<=0.5&&arr<=0.5&&worker<=25000.));
    }

    #[test]
    #[ignore="App real: callbacks do tick de fluido e relight wall, seed7 cold/reopen/reverse"]
    fn canonical_fluid_tick_app_seed7_budget_and_backlog(){
        use crate::{fluid::FluidSystem,streaming::{ChunkStreamer,StreamConfig},world::World};
        let (a,b,initial,late,footprint,prime)=crate::spring_pilot::qa_issue152_app_inputs();
        let mut legacy=App::build(AudioEngine::silent_for_test);let mut trial=App::build(AudioEngine::silent_for_test);
        legacy.world=a;trial.world=b;
        for app in [&mut legacy,&mut trial]{
            app.screen=ShellScreen::Playing;
            app.survival.mode=GameMode::Survival;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:2,load_budget:1});
            app.fluids=FluidSystem::new();app.relight_legacy_mesh=false;
            let (x,z)=prime.origin();app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);
        }
        trial.fluids.qa_enable_canonical_light();
        for app in [&mut legacy,&mut trial]{for &p in &initial{
            assert_eq!(app.streamer.prime_resident_only(&app.world,p,0),vec![p]);
            app.fluids.notify_primed_chunk_border(&app.world,p);
            app.fluids.notify_reopened_chunk_interior(&app.world,p);
            app.queue_chunk_and_neighbors(p);
        }}
        let arrive=|app:&mut App,p:ChunkPos,c:&crate::chunk::Chunk|{
            if app.world.insert_generated_chunk(c.clone()){app.fluids.notify_chunk_border(&app.world,p);}
            else if app.fluids.notify_reopened_chunk_interior(&app.world,p){app.fluids.notify_primed_chunk_border(&app.world,p);}
            assert_eq!(app.streamer.prime_resident_only(&app.world,p,0),vec![p]);
            app.queue_chunk_and_neighbors(p);
        };
        let measure=|a:&mut App|{
            let frame=Instant::now();
            let changed=a.tick_fluid_app(0.05);
            let prior=a.fluids.light_backlog();
            let light=Instant::now();
            let relit=a.relight_fluid_app();
            let light_ms=light.elapsed().as_secs_f64()*1000.;
            let frame_ms=frame.elapsed().as_secs_f64()*1000.;
            for p in &relit{if a.streamer.is_active(*p){assert!(a.mesh_queued.contains(p));}}
            let history=changed.into_iter().map(|p|(p,a.world.get_block(p))).collect::<Vec<_>>();
            (history,prior,light_ms,frame_ms,relit.len())
        };
        let mut times=[Vec::new(),Vec::new()];let mut frame_times=[Vec::new(),Vec::new()];
        let mut peaks=[0;2];let mut over=[0;2];let mut notices=[0;2];let mut changes=0;let mut ticks=0;let mut settled=false;
        for tick in 0..late.len()*5+1200{
            if tick%5==0{if let Some((p,c))=late.get(tick/5){arrive(&mut legacy,*p,c);arrive(&mut trial,*p,c);}}
            let x=measure(&mut legacy);let y=measure(&mut trial);
            assert_eq!(x.0,y.0,"histórico real do tick {tick}");
            assert!(y.0.iter().all(|(p,_)|!footprint.contains_key(p)));
            changes+=x.0.len();ticks=tick+1;
            assert!(legacy.fluids.qa_same_fluid_pending(&trial.fluids,&legacy.world,&trial.world),"fila fluido tick {tick}");
            for (i,(prior,light,frame,n,after)) in [(x.1,x.2,x.3,x.4,legacy.fluids.light_backlog()),(y.1,y.2,y.3,y.4,trial.fluids.light_backlog())].into_iter().enumerate(){
                peaks[i]=peaks[i].max(prior).max(after);notices[i]+=n;frame_times[i].push(frame);
                if prior>0{times[i].push(light);over[i]+=usize::from(light>0.5);}
            }
            if tick>=late.len()*5&&legacy.fluids.spring_probe_quiescent()&&trial.fluids.spring_probe_quiescent()&&legacy.fluids.light_backlog()==0&&trial.fluids.light_backlog()==0{settled=true;break;}
        }
        assert!(settled,"backlog final: {:?} {:?}",legacy.fluids.light_backlog(),trial.fluids.light_backlog());
        assert!(legacy.fluids.spring_probe_same_pending(&trial.fluids,&legacy.world,&trial.world));
        assert!(changes>0&&notices[0]>0&&notices[1]>0);assert_eq!(trial.world.chunk_count(),169);
        assert_eq!(legacy.world.chunk_count(),trial.world.chunk_count());
        for (&p,&id) in &footprint{assert_eq!(trial.world.get_block(p),id);}
        let mut reference=World::spring_probe_from_chunks(trial.world.seed,trial.world.chunks().cloned().collect());
        let all:Vec<_>=reference.chunks().map(|c|c.pos).collect();reference.relight_positions(&all);
        let mut legacy_diff=0;
        for c in trial.world.chunks(){
            let a=legacy.world.chunk(c.pos).unwrap();let b=reference.chunk(c.pos).unwrap();
            assert_eq!(a.blocks(),c.blocks());assert_eq!(a.river_columns(),c.river_columns());assert_eq!(a.aquifer_perimeter(),c.aquifer_perimeter());
            assert_eq!(a.edited,c.edited);assert!(b.sky_light()==c.sky_light()&&b.block_light()==c.block_light(),"canonical mismatch {:?}",c.pos);
            legacy_diff+=usize::from(a.sky_light()!=c.sky_light()||a.block_light()!=c.block_light());
            assert!(trial.mesh_queued.contains(&c.pos)&&legacy.mesh_queued.contains(&c.pos));
        }
        let pct=|v:&mut Vec<f64>,p:usize|{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]};
        for i in 0..2{
            assert!(!times[i].is_empty());let p50=pct(&mut times[i],50);let p95=pct(&mut times[i],95);let max=pct(&mut times[i],100);let frame95=pct(&mut frame_times[i],95);let frame_max=pct(&mut frame_times[i],100);
            println!("SPRING_CANONICAL_APP_BUDGET canonical={} active={} budget_ms=0.5 p50_ms={p50:.4} p95_ms={p95:.4} max_ms={max:.4} over={} frame_p95_ms={frame95:.4} frame_max_ms={frame_max:.4} peak={} notices={} p95_budget_ok={}",i==1,times[i].len(),over[i],peaks[i],notices[i],u8::from(p95<=0.5));
        }
        println!("SPRING_CANONICAL_APP_TICK_OK seed=7 cold=1 reopen=1 reverse=1 chunks=169 writes={} ticks={ticks} changes={changes} history_exact=1 metadata_exact=1 pending_exact=1 canonical_full=169 legacy_diff_chunks={legacy_diff} final=0/0 meshes=169 test_only=1",footprint.len());
    }

    #[test]
    #[ignore="App QA canonical serial old vs intrinsic no-border, seed7"]
    fn canonical_intrinsic_no_border_app_seed7_exact(){
        use crate::{fluid::FluidSystem,streaming::{ChunkStreamer,StreamConfig},world::World};
        let (a,b,initial,late,footprint,prime)=crate::spring_pilot::qa_issue152_app_inputs();
        let mut legacy=App::build(AudioEngine::silent_for_test);let mut trial=App::build(AudioEngine::silent_for_test);
        legacy.world=a;trial.world=b;
        for app in [&mut legacy,&mut trial]{
            app.screen=ShellScreen::Playing;
            app.survival.mode=GameMode::Survival;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:2,load_budget:1});
            app.fluids=FluidSystem::new();app.relight_legacy_mesh=false;
            let (x,z)=prime.origin();app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);
        }
        legacy.fluids.qa_enable_canonical_light();trial.fluids.qa_enable_canonical_light_no_border();
        for app in [&mut legacy,&mut trial]{for &p in &initial{
            assert_eq!(app.streamer.prime_resident_only(&app.world,p,0),vec![p]);
            app.fluids.notify_primed_chunk_border(&app.world,p);
            app.fluids.notify_reopened_chunk_interior(&app.world,p);
            app.queue_chunk_and_neighbors(p);
        }}
        let arrive=|app:&mut App,p:ChunkPos,c:&crate::chunk::Chunk|{
            if app.world.insert_generated_chunk(c.clone()){app.fluids.notify_chunk_border(&app.world,p);}
            else if app.fluids.notify_reopened_chunk_interior(&app.world,p){app.fluids.notify_primed_chunk_border(&app.world,p);}
            assert_eq!(app.streamer.prime_resident_only(&app.world,p,0),vec![p]);
            app.queue_chunk_and_neighbors(p);
        };
        let measure=|a:&mut App|{
            let frame=Instant::now();
            let changed=a.tick_fluid_app(0.05);
            let prior=a.fluids.light_backlog();
            let light=Instant::now();
            let relit=a.relight_fluid_app();
            let light_ms=light.elapsed().as_secs_f64()*1000.;
            let frame_ms=frame.elapsed().as_secs_f64()*1000.;
            for p in &relit{if a.streamer.is_active(*p){assert!(a.mesh_queued.contains(p));}}
            let history=changed.into_iter().map(|p|(p,a.world.get_block(p))).collect::<Vec<_>>();
            (history,prior,light_ms,frame_ms,relit.len())
        };
        let mut times=[Vec::new(),Vec::new()];let mut frame_times=[Vec::new(),Vec::new()];
        let mut peaks=[0;2];let mut over=[0;2];let mut notices=[0;2];let mut totals=[0.;2];let mut backlog=[Vec::new(),Vec::new()];let mut settle=[None,None];let mut changes=0;let mut ticks=0;let mut settled=false;
        for tick in 0..late.len()*5+1200{
            if tick%5==0{if let Some((p,c))=late.get(tick/5){arrive(&mut legacy,*p,c);arrive(&mut trial,*p,c);}}
            let x=measure(&mut legacy);let y=measure(&mut trial);
            assert_eq!(x.0,y.0,"histórico real do tick {tick}");
            assert!(y.0.iter().all(|(p,_)|!footprint.contains_key(p)));
            changes+=x.0.len();ticks=tick+1;
            assert!(legacy.fluids.qa_same_fluid_pending(&trial.fluids,&legacy.world,&trial.world),"fila fluido tick {tick}");
            for (i,(prior,light,frame,n,after)) in [(x.1,x.2,x.3,x.4,legacy.fluids.light_backlog()),(y.1,y.2,y.3,y.4,trial.fluids.light_backlog())].into_iter().enumerate(){
                peaks[i]=peaks[i].max(prior).max(after);notices[i]+=n;frame_times[i].push(frame);totals[i]+=light;backlog[i].push(after as f64);
                if prior>0{times[i].push(light);over[i]+=usize::from(light>0.5);}
            }
            for (i,a) in [&legacy,&trial].into_iter().enumerate(){if tick>=late.len()*5&&a.fluids.spring_probe_quiescent()&&a.fluids.light_backlog()==0&&settle[i].is_none(){settle[i]=Some(tick+1);}}
            if tick>=late.len()*5&&legacy.fluids.spring_probe_quiescent()&&trial.fluids.spring_probe_quiescent()&&legacy.fluids.light_backlog()==0&&trial.fluids.light_backlog()==0{settled=true;break;}
        }
        assert!(settled,"backlog final: {:?} {:?}",legacy.fluids.light_backlog(),trial.fluids.light_backlog());
        assert!(legacy.fluids.spring_probe_same_pending(&trial.fluids,&legacy.world,&trial.world));
        assert!(changes>0&&notices[0]>0&&notices[1]>0);assert_eq!(trial.world.chunk_count(),169);
        assert_eq!(legacy.world.chunk_count(),trial.world.chunk_count());
        for (&p,&id) in &footprint{assert_eq!(trial.world.get_block(p),id);}
        let mut reference=World::spring_probe_from_chunks(trial.world.seed,trial.world.chunks().cloned().collect());
        let all:Vec<_>=reference.chunks().map(|c|c.pos).collect();reference.relight_positions(&all);
        let mut legacy_diff=0;
        for c in trial.world.chunks(){
            let a=legacy.world.chunk(c.pos).unwrap();let b=reference.chunk(c.pos).unwrap();
            assert_eq!(a.blocks(),c.blocks());assert_eq!(a.river_columns(),c.river_columns());assert_eq!(a.aquifer_perimeter(),c.aquifer_perimeter());
            assert_eq!(a.edited,c.edited);assert!(b.sky_light()==c.sky_light()&&b.block_light()==c.block_light(),"canonical mismatch {:?}",c.pos);
            legacy_diff+=usize::from(a.sky_light()!=c.sky_light()||a.block_light()!=c.block_light());
            assert!(trial.mesh_queued.contains(&c.pos)&&legacy.mesh_queued.contains(&c.pos));
        }
        let pct=|v:&mut Vec<f64>,p:usize|{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]};
        for i in 0..2{
            assert!(!times[i].is_empty());let p50=pct(&mut times[i],50);let p95=pct(&mut times[i],95);let max=pct(&mut times[i],100);let frame95=pct(&mut frame_times[i],95);let frame_max=pct(&mut frame_times[i],100);
            println!("SPRING_INTRINSIC_APP_BUDGET no_border={} active={} budget_ms=0.5 p50_ms={p50:.4} p95_ms={p95:.4} max_ms={max:.4} over={} frame_p95_ms={frame95:.4} frame_max_ms={frame_max:.4} peak={} notices={} backlog_p95={:.0} settle={:?} light_total_ms={:.3} units={} p95_budget_ok={}",i==1,times[i].len(),over[i],peaks[i],notices[i],pct(&mut backlog[i],95),settle[i],totals[i],if i==0{legacy.fluids.qa_relight_units()}else{trial.fluids.qa_relight_units()},u8::from(p95<=0.5));
        }
        assert_eq!(legacy_diff,0);
        println!("SPRING_INTRINSIC_APP_OK seed=7 cold=1 reopen=1 reverse=1 chunks=169 writes={} ticks={ticks} changes={changes} history_exact=1 metadata_exact=1 pending_exact=1 canonical_full=169 serial_diff_chunks={legacy_diff} final=0/0 meshes=169 test_only=1",footprint.len());
    }

    #[test]
    #[ignore="App QA canonical no-border wall vs predictive, seed7"]
    fn canonical_predictive_app_seed7_exact(){
        use crate::{fluid::FluidSystem,streaming::{ChunkStreamer,StreamConfig},world::World};
        let (a,b,initial,late,footprint,prime)=crate::spring_pilot::qa_issue152_app_inputs();
        let mut legacy=App::build(AudioEngine::silent_for_test);let mut trial=App::build(AudioEngine::silent_for_test);
        legacy.world=a;trial.world=b;
        for app in [&mut legacy,&mut trial]{
            app.screen=ShellScreen::Playing;
            app.survival.mode=GameMode::Survival;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:2,load_budget:1});
            app.fluids=FluidSystem::new();app.relight_legacy_mesh=false;
            let (x,z)=prime.origin();app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);
        }
        legacy.fluids.qa_enable_canonical_light_no_border();trial.fluids.qa_enable_canonical_light_predictive_no_border();
        for app in [&mut legacy,&mut trial]{for &p in &initial{
            assert_eq!(app.streamer.prime_resident_only(&app.world,p,0),vec![p]);
            app.fluids.notify_primed_chunk_border(&app.world,p);
            app.fluids.notify_reopened_chunk_interior(&app.world,p);
            app.queue_chunk_and_neighbors(p);
        }}
        let arrive=|app:&mut App,p:ChunkPos,c:&crate::chunk::Chunk|{
            if app.world.insert_generated_chunk(c.clone()){app.fluids.notify_chunk_border(&app.world,p);}
            else if app.fluids.notify_reopened_chunk_interior(&app.world,p){app.fluids.notify_primed_chunk_border(&app.world,p);}
            assert_eq!(app.streamer.prime_resident_only(&app.world,p,0),vec![p]);
            app.queue_chunk_and_neighbors(p);
        };
        let measure=|a:&mut App|{
            let frame=Instant::now();
            let changed=a.tick_fluid_app(0.05);
            let prior=a.fluids.light_backlog();
            let light=Instant::now();
            let relit=a.relight_fluid_app();
            let light_ms=light.elapsed().as_secs_f64()*1000.;
            let frame_ms=frame.elapsed().as_secs_f64()*1000.;
            for p in &relit{if a.streamer.is_active(*p){assert!(a.mesh_queued.contains(p));}}
            let history=changed.into_iter().map(|p|(p,a.world.get_block(p))).collect::<Vec<_>>();
            (history,prior,light_ms,frame_ms,relit.len())
        };
        let mut times=[Vec::new(),Vec::new()];let mut frame_times=[Vec::new(),Vec::new()];
        let mut peaks=[0;2];let mut over=[0;2];let mut notices=[0;2];let mut totals=[0.;2];let mut backlog=[Vec::new(),Vec::new()];let mut settle=[None,None];let mut changes=0;let mut ticks=0;let mut settled=false;
        for tick in 0..late.len()*5+1200{
            if tick%5==0{if let Some((p,c))=late.get(tick/5){arrive(&mut legacy,*p,c);arrive(&mut trial,*p,c);}}
            let x=measure(&mut legacy);let y=measure(&mut trial);
            assert_eq!(x.0,y.0,"histórico real do tick {tick}");
            assert!(y.0.iter().all(|(p,_)|!footprint.contains_key(p)));
            changes+=x.0.len();ticks=tick+1;
            assert!(legacy.fluids.qa_same_fluid_pending(&trial.fluids,&legacy.world,&trial.world),"fila fluido tick {tick}");
            for (i,(prior,light,frame,n,after)) in [(x.1,x.2,x.3,x.4,legacy.fluids.light_backlog()),(y.1,y.2,y.3,y.4,trial.fluids.light_backlog())].into_iter().enumerate(){
                peaks[i]=peaks[i].max(prior).max(after);notices[i]+=n;frame_times[i].push(frame);totals[i]+=light;backlog[i].push(after as f64);
                if prior>0{times[i].push(light);over[i]+=usize::from(light>0.5);}
            }
            for (i,a) in [&legacy,&trial].into_iter().enumerate(){if tick>=late.len()*5&&a.fluids.spring_probe_quiescent()&&a.fluids.light_backlog()==0&&settle[i].is_none(){settle[i]=Some(tick+1);}}
            if tick>=late.len()*5&&legacy.fluids.spring_probe_quiescent()&&trial.fluids.spring_probe_quiescent()&&legacy.fluids.light_backlog()==0&&trial.fluids.light_backlog()==0{settled=true;break;}
        }
        assert!(settled,"backlog final: {:?} {:?}",legacy.fluids.light_backlog(),trial.fluids.light_backlog());
        assert!(legacy.fluids.spring_probe_same_pending(&trial.fluids,&legacy.world,&trial.world));
        assert!(changes>0&&notices[0]>0&&notices[1]>0);assert_eq!(trial.world.chunk_count(),169);
        assert_eq!(legacy.world.chunk_count(),trial.world.chunk_count());
        for (&p,&id) in &footprint{assert_eq!(trial.world.get_block(p),id);}
        let mut reference=World::spring_probe_from_chunks(trial.world.seed,trial.world.chunks().cloned().collect());
        let all:Vec<_>=reference.chunks().map(|c|c.pos).collect();reference.relight_positions(&all);
        let mut legacy_diff=0;
        for c in trial.world.chunks(){
            let a=legacy.world.chunk(c.pos).unwrap();let b=reference.chunk(c.pos).unwrap();
            assert_eq!(a.blocks(),c.blocks());assert_eq!(a.river_columns(),c.river_columns());assert_eq!(a.aquifer_perimeter(),c.aquifer_perimeter());
            assert_eq!(a.edited,c.edited);assert!(b.sky_light()==c.sky_light()&&b.block_light()==c.block_light(),"canonical mismatch {:?}",c.pos);
            legacy_diff+=usize::from(a.sky_light()!=c.sky_light()||a.block_light()!=c.block_light());
            assert!(trial.mesh_queued.contains(&c.pos)&&legacy.mesh_queued.contains(&c.pos));
        }
        let pct=|v:&mut Vec<f64>,p:usize|{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]};
        let mut relight95=[0.;2];let mut backlog95=[0.;2];
        for i in 0..2{
            assert!(!times[i].is_empty());let p50=pct(&mut times[i],50);let p95=pct(&mut times[i],95);let max=pct(&mut times[i],100);let frame95=pct(&mut frame_times[i],95);let frame_max=pct(&mut frame_times[i],100);
            relight95[i]=p95;backlog95[i]=pct(&mut backlog[i],95);
            println!("SPRING_PREDICTIVE_APP_BUDGET predictive={} active={} budget_ms=0.5 p50_ms={p50:.4} p95_ms={p95:.4} max_ms={max:.4} over={} frame_p95_ms={frame95:.4} frame_max_ms={frame_max:.4} peak={} notices={} backlog_p95={:.0} settle={:?} light_total_ms={:.3} units={} p95_budget_ok={}",i==1,times[i].len(),over[i],peaks[i],notices[i],backlog95[i],settle[i],totals[i],if i==0{legacy.fluids.qa_relight_units()}else{trial.fluids.qa_relight_units()},u8::from(p95<=0.5));
        }
        let (units,stops,forced,under,max_unit)=trial.fluids.qa_predictive_metrics();
        let settle_lag=settle[1].unwrap().saturating_sub(settle[0].unwrap());
        let backlog_ok=backlog95[1]<=backlog95[0]*1.15+2. && peaks[1]as f64<=peaks[0]as f64*1.15+2.;
        let accept=relight95[1]<=0.5&&settle_lag<=30&&backlog_ok;
        println!("SPRING_PREDICTIVE_ADMISSION_OK units={units} stops={stops} forced_first={forced} underestimates={under} max_unit_ms={:.4} settle_lag={settle_lag} backlog_guard={} budget_ok={} accept={}",max_unit as f64/1e6,u8::from(backlog_ok),u8::from(relight95[1]<=0.5),u8::from(accept));
        assert!(stops>0&&units>0);
        assert_eq!(legacy_diff,0);
        println!("SPRING_PREDICTIVE_APP_OK seed=7 cold=1 reopen=1 reverse=1 chunks=169 writes={} ticks={ticks} changes={changes} history_exact=1 metadata_exact=1 pending_exact=1 canonical_full=169 serial_diff_chunks={legacy_diff} final=0/0 meshes=169 test_only=1",footprint.len());
    }

}
