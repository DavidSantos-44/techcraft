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
    build_settings_screen, build_title_screen, build_worlds_screen_paged, confirm_delete_buttons,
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
    let roots=java_roots();
    // Preferência global pela referência lógica, depois a outra versão
    // local autorizada. Nenhuma pasta de modpack/versão arbitrária.
    ["1.21.1","1.21.8"].into_iter().find_map(|v|roots.iter().filter(|r|r.is_absolute())
        .map(|r|r.join("versions").join(v).join(format!("{v}.jar"))).find(|p|p.is_file()))
}

fn prepare_end_ship(seed: u64, jar: &Path) -> Option<VerifiedShipPlan> {
    crate::end_city::load_baked_catalog(jar)
        .and_then(|catalog| crate::end_city_scene::ship_progression::verify_reachable_new_world_ship(seed, &catalog))
        .map(|(proof, _distance)| proof)
        .inspect_err(|e| eprintln!("End nativo: preparação recusada ({e})"))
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
        #[cfg(feature="qa-general77-stage")]
        if feedback77_root(worlds){feedback77_order(&mut self.worlds);}
        #[cfg(feature="qa-general80-equine-combined")]
        if general80_package_root(worlds){general80_package_order(&mut self.worlds);}
        #[cfg(feature="qa-general81-ordinary-composite")]
        if general81_package_root(worlds){general81_package_order(&mut self.worlds);}
        #[cfg(all(feature="qa-general82-package",feature="qa-general81-ordinary-composite"))]
        if general82_package_root(worlds){general82_package_order(&mut self.worlds);}
        #[cfg(all(feature="qa-general82-package",feature="qa-bat-native"))]
        if crate::launch_root::authenticated_bat_root().is_some_and(|root|worlds.canonicalize().is_ok_and(|p|root.join(WORLDS_DIR).canonicalize().ok()==Some(p))){
            // The exact T scope requires both rooms. Put the requested Bat first
            // independently of archive extraction timestamps; never hide control.
            self.worlds.sort_by_key(|e|if e.slug=="qa-morcego-nativo"{0}else if e.slug=="qa-endermite-nativo"{1}else{2});
        }
        #[cfg(feature="qa-end-java-runtime")]
        if crate::launch_root::authenticated_java_end_scope().is_some(){self.worlds.retain(|e|crate::end_city_scene::session_java_qa::scope::matches(&e.save_path));}

        #[cfg(feature="qa-recovery-compass-runtime")]
        if crate::recovery_qa::active(){self.worlds.retain(|entry|crate::recovery_qa::matches(&entry.save_path));}
        else{self.worlds.retain(|entry|!entry.dir.join("qa-recovery-world.txt").exists());}
        #[cfg(not(feature="qa-recovery-compass-runtime"))]
        self.worlds.retain(|entry|!entry.dir.join("qa-recovery-world.txt").exists());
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
        self.streamer.set_radius(self.effective_stream_radius());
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
        build_worlds_screen_paged(aspect,&rows,selected_row,hover_row,buttons,selected,hover,confirm_text.as_deref(),self.worlds_scroll,self.worlds.len())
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
        if self.in_title_background(){self.reset_boundary_visual_scene();}
        else{self.visual_scene_dirty=true;}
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
                // O contrato explícito de N não pode desaparecer por
                // engano de build. Sem feature, recusa em vez de legado.
                let require_ship = std::env::var(REQUIRE_SHIP_ENV).as_deref() == Ok("1");
                if require_ship && !experimental_new_world {
                    self.show_error("NAVIO NÃO PREPARADO",
                        "Este executável não ativou o navio nativo de mundos novos. Nenhum mundo foi criado. Use o lançador em Mundo Novo.".into(),ShellScreen::Create);
                    return;
                }
                #[cfg(feature="qa-end-normal-world")]
                if !require_ship&&super::java_end_runtime::normal_reference().is_some(){
                    // Ordinary new worlds use the approved procedural
                    // catalog rather than the older single-ship worker.
                    self.prepare_spring_or_publish(worlds,&name,seed,mode,None);return;
                }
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
                        Err(err) => eprintln!("End nativo: worker não iniciou ({err})"),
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
                        "Não foi confirmado um navio com o catálogo local nesta seed. Nenhum mundo foi criado. Tente outra seed ou confira o catálogo Java local (1.21.1/1.21.8).".into(),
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
        #[cfg(feature="qa-horse-spawn-native")]
        let native_horses=ship.is_none()&&super::horse_life_app::ordinary_path(&entry.save_path);
        #[cfg(not(feature="qa-horse-spawn-native"))]
        let native_horses=false;
        self.new_game_with_initial(seed,mode,spawn,Some(chunks),native_horses);
        self.current_world=Some(entry);
        #[cfg(feature="qa-native-clock-new-world")]
        if ship.is_none(){self.maybe_begin_native_clock_new_world();}
        #[cfg(feature="qa-end-normal-world")]
        if ship.is_none(){self.maybe_begin_ordinary_end();}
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
        #[cfg(feature="qa-end-java-runtime")]
        if crate::launch_root::authenticated_java_end_scope().is_some(){return Err("Use somente a sala End procedural preparada pelo lançador.".into());}
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if crate::chiseled_bookshelf_runtime::active(){return Err("A bancada Estante QA não cria outros mundos".into());}
        #[cfg(feature="qa-stonecutter-runtime")]
        if crate::stonecutter_station_qa::runtime_active(){return Err("A bancada Cortador QA não cria outros mundos".into());}
        let proof = end_ship_jar(worlds, qa_root, local_jar, experimental_new_world, Vec::new)
            .and_then(|jar| prepare_end_ship(seed, &jar));
        self.create_world_with_proof(worlds, name, seed, mode, proof)
    }

    pub(super) fn create_world_with_proof(
        &mut self, worlds: &Path, name: &str, seed: u64, mode: GameMode,
        proof: Option<VerifiedShipPlan>,
    ) -> Result<bool, String> {
        #[cfg(feature="qa-end-java-runtime")]
        if crate::launch_root::authenticated_java_end_scope().is_some(){return Err("Use somente a sala End procedural preparada pelo lançador.".into());}
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if crate::chiseled_bookshelf_runtime::active(){return Err("A bancada Estante QA não cria outros mundos".into());}
        #[cfg(feature="qa-stonecutter-runtime")]
        if crate::stonecutter_station_qa::runtime_active(){return Err("A bancada Cortador QA não cria outros mundos".into());}
        let spawn = crate::generation::find_dry_spawn(seed)
            .ok_or("SEM PONTO SEGURO NESTA SEED. TENTE OUTRA SEED.")?;
        let entry = crate::shell::create_world_entry(worlds, name, seed, mode.name())
            .map_err(|e| format!("ERRO DE ARQUIVO: {e}"))?;
        #[cfg(feature="qa-horse-spawn-native")]
        let native_horses=proof.is_none()&&super::horse_life_app::ordinary_path(&entry.save_path);
        #[cfg(not(feature="qa-horse-spawn-native"))]
        let native_horses=false;
        self.new_game_with_initial(seed,mode,spawn,None,native_horses);
        #[cfg(feature="qa-husk-fresh-evidence")]
        self.begin_fresh_husk(&entry);
        #[cfg(feature="qa-regional-clock-prototype")]
        self.begin_regional_clock(&entry)?;
        self.current_world = Some(entry);
        #[cfg(feature="qa-native-clock-new-world")]
        if proof.is_none(){self.maybe_begin_native_clock_new_world();}
        #[cfg(feature="qa-end-normal-world")]
        if proof.is_none(){self.maybe_begin_ordinary_end();}
        Ok(self.save_game_with_new_city(proof))
    }

    #[cfg(all(test,feature="qa-omen-app"))]
    pub(super) fn omen_test_open_world(&mut self,entry:WorldEntry){self.open_world(entry);}
    pub(super) fn open_world(&mut self, entry: WorldEntry) {
        #[cfg(feature="qa-end-java-runtime")]
        if crate::launch_root::authenticated_java_end_scope().is_some()&&!crate::end_city_scene::session_java_qa::scope::matches(&entry.save_path){
            self.show_error("MUNDO NÃO AUTORIZADO","Use apenas a sala End procedural deste pacote.".into(),ShellScreen::Worlds);return;
        }

        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if crate::chiseled_bookshelf_runtime::active()&&!self.shelf_test_root.as_ref().is_some_and(|r|crate::chiseled_bookshelf_app_carrier::matches(r,&entry.save_path)){self.show_error("MUNDO NÃO AUTORIZADO","Use somente Estante QA neste processo.".into(),ShellScreen::Worlds);return;}
        #[cfg(feature="qa-stonecutter-runtime")]
        if crate::stonecutter_station_qa::runtime_active()&&!crate::stonecutter_station_qa::matches(&entry.save_path){self.show_error("MUNDO NÃO AUTORIZADO","Use apenas Cortador QA neste processo.".into(),ShellScreen::Worlds);return;}
        #[cfg(feature="qa-player-snowball-runtime")]
        if self.snowball_root.is_some()&&entry.slug=="qa-bola-de-neve" && !self.snowball_root.as_ref().is_some_and(|r|
            super::snowball_qa_app::Trial::room_path(r,&entry.save_path)&&entry.save_path.exists()){
            self.show_error("MUNDO FORA DA BANCADA","Neve QA requer a sala assinada.".into(),ShellScreen::Worlds);return;
        }
        if entry.save_path.exists() {
            match self.load_save_from(&entry.save_path.clone()) {
                Ok(()) => {
                    let mut entry = entry;
                    entry.seed = Some(self.base_seed);
                    entry.mode = Some(self.survival.mode.name().to_string());
                    let _ = write_world_meta(&entry);
                    #[cfg(feature="visual-wolf-astra")]
                    self.wolf_motion.clear();
                    #[cfg(feature="visual-enderman-astra")]
                    super::umbra::scene(self,&entry);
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
                    #[cfg(feature="qa-end-panorama")]
                    if crate::launch_root::authenticated_java_end_scope().is_some()&&self.java_end_active()&&self.survival.mode.is_creative(){
                        if self.player.pos.x.hypot(self.player.pos.z)<768.&&!self.java_city_panorama_active(){
                            self.show_error("PANORAMA DO END","A cidade nativa não pôde ser enquadrada. Seu save ficou intacto.".into(),ShellScreen::Worlds);return;
                        }
                        self.player.flying=true;
                        crate::diag::info("G50 END VISTA DIRETA: mundo externo, criativo e camera ativa");
                    }
                    self.set_grab(true);
                    #[cfg(feature="qa-general79-composite")]
                    if self.screen==ShellScreen::Playing
                        && feedback77_root(Path::new(WORLDS_DIR))
                        && self.spawn_egg_active() && self.ocelot_natural_active()
                        && self.native_clock.is_some()
                    {
                        // Normal row commit only; no paths or personal data.
                        crate::diag::info("GENERAL79_NORMAL_EGG_WORLD_OPEN_OK");
                    }
                    #[cfg(feature="qa-general80-equine-combined")]
                    if self.screen==ShellScreen::Playing && general80_package_root(Path::new(WORLDS_DIR))
                        && self.equine_egg_active() && self.native_clock.is_some()
                    {
                        crate::diag::info("GENERAL80_NORMAL_EQUINE_WORLD_OPEN_OK");
                    }
                    #[cfg(feature="qa-general81-ordinary-composite")]
                    if self.screen==ShellScreen::Playing && general81_package_root(Path::new(WORLDS_DIR))
                        && self.current_world.as_ref().is_some_and(|e|e.name==GENERAL81_PRIORITY[0]&&e.seed==Some(207))
                        && self.ordinary_native_horse_shift_scope(901) && !self.spawn_egg_active() && !self.equine_egg_active()
                    {
                        // Diagnostic only after normal row commit, no loader or capability.
                        crate::diag::info("GENERAL81_NORMAL_HORSE_WORLD_OPEN_OK");
                    }
                    #[cfg(all(feature="qa-general82-package",feature="qa-general81-ordinary-composite"))]
                    if self.screen==ShellScreen::Playing&&general82_package_root(Path::new(WORLDS_DIR)){
                        if let Some(e)=self.current_world.as_ref().filter(|e|GENERAL82_PRIORITY.contains(&e.name.as_str())){
                            crate::diag::info(&format!("GENERAL82_NORMAL_VISIBLE_ROW_OK slug={}",e.slug));
                            if std::env::var_os("TECHCRAFT_BREJO").is_none(){crate::diag::info("GENERAL82_NORMAL_GALLERY_OFF_OK");}
                        }
                    }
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
            #[cfg(feature="qa-horse-spawn-native")]
            let native_horses=super::horse_life_app::ordinary_path(&entry.save_path);
            #[cfg(not(feature="qa-horse-spawn-native"))]
            let native_horses=false;
            self.new_game_with_initial(seed,mode,spawn,None,native_horses);
            self.current_world = Some(entry);
            #[cfg(feature="qa-native-clock-new-world")]
            {self.maybe_begin_native_clock_new_world();}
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
        self.new_game_with_initial(seed,mode,spawn,None,false);
    }

    fn new_game_with_initial(&mut self, seed:u64, mode:GameMode,
        (spawn_x,spawn_y,spawn_z):(i32,i32,i32), initial:Option<Vec<crate::chunk::Chunk>>, _native_horses:bool) {
        self.reset_boundary_visual_scene();
        #[cfg(feature="qa-pearl-ordinary-runtime")] {self.native_pearl=Default::default();}
        #[cfg(feature="qa-creeper-tick-app")] {self.creeper_tick_probe=None;}
        #[cfg(feature="qa-feather-runtime-room")]
        {self.feather_room_active=false;self.feather_room_runtime=Default::default();}
        self.magic_qa=None;
        #[cfg(feature="qa-pearl-runtime")]
        {self.pearl_test=None;}
        #[cfg(feature="qa-player-snowball-runtime")]
        {self.snowball_trial=None;}
        #[cfg(feature="qa-regional-clock-prototype")]
        {self.regional_clock_session=None;}
        #[cfg(feature="qa-golem-creation-app")]
        {self.golem_creation_session=None;}
        #[cfg(feature="qa-bat-native")]
        {self.bat_session=None;self.mobs.retain(|m|m.kind!=MobKind::Bat);}
        #[cfg(feature="qa-endermite-native")]
        {self.endermite_session=None;self.mobs.retain(|m|m.kind!=MobKind::Endermite);}
        #[cfg(feature="qa-husk-fresh-evidence")]
        {self.husk_fresh_trial=None;}
        self.phantom_timing = None;
        self.phantom_qa = None;
        self.phantom_clock_trial = None;
        self.attack_cooldown = 0.0;
        self.eating = crate::eating::EatingUse::default();
        self.furnace_clock.reset();
        self.boats = crate::boat::BoatFleet::default();
        self.carts = crate::minecart::CartFleet::default();
        self.horses = crate::horse::HorseFleet::new(seed);
        #[cfg(feature="qa-horse-spawn-native")]
        self.horses.set_native_spawn(_native_horses);
        self.campfires = crate::campfire::Campfires::default();
        self.campfire_view.clear();
        self.cod = crate::cod::CodFleet::default();
        self.base_seed = seed;
        self.replace_city_profile(None);
        #[cfg(feature="qa-end-java-runtime")]
        {self.java_end_runtime=None;}
        self.shulker_session=None;
        self.shulker_box_open=None;
        self.hopper_qa_open=None;
        #[cfg(feature="qa-omen-app")]
        { self.omen_app=None; }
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
        #[cfg(feature="qa-native-world-clock")] {self.native_clock=None;}
        #[cfg(feature="qa-slime-scheduler-native")] {self.slime_scheduler=None;}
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
            if !self.snowball_scope_active(){self.horses.spawn_chunk(&self.world, pos);}
            self.campfire_view.load(&self.world,pos);
            if !self.snowball_scope_active(){self.cod.spawn_chunk(&self.world,pos);}
            self.queue_mesh(pos);
        }
    }

    pub(super) fn create_world(&mut self) {
        #[cfg(feature="qa-recovery-compass-runtime")]
        if crate::recovery_qa::active(){self.show_error("CRIAÇÃO BLOQUEADA","A bancada Bússola R usa somente o mundo preparado.".into(),ShellScreen::Worlds);return;}
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if crate::chiseled_bookshelf_runtime::active(){self.show_error("CRIAÇÃO BLOQUEADA","Use somente Estante QA neste processo.".into(),ShellScreen::Worlds);return;}
        #[cfg(feature="qa-stonecutter-runtime")]
        if crate::stonecutter_station_qa::runtime_active(){self.show_error("CRIAÇÃO BLOQUEADA","A bancada Cortador QA usa apenas o mundo preparado.".into(),ShellScreen::Worlds);return;}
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
        #[cfg(feature="qa-golem-creation-app")]
        {self.golem_creation_session=None;}
        #[cfg(feature="qa-bat-native")]
        {self.bat_session=None;self.mobs.retain(|m|m.kind!=MobKind::Bat);}
        #[cfg(feature="qa-endermite-native")]
        {self.endermite_session=None;self.mobs.retain(|m|m.kind!=MobKind::Endermite);}
        #[cfg(feature="qa-omen-app")]
        { self.omen_app=None;self.world.camaras.saved_omen=None;for d in &mut self.inactive{d.world.camaras.saved_omen=None;} }
        #[cfg(feature="qa-player-snowball-runtime")]
        {self.snowball_trial=None;}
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
        #[cfg(feature="qa-pearl-ordinary-runtime")] self.ordinary_pearl_owner_dead();
        #[cfg(feature="qa-llama-player-lead")] self.release_all_paid_llama_leads();
        #[cfg(feature="qa-pearl-runtime")]
        self.pearl_qa_owner_dead();
        #[cfg(feature="qa-omen-app")]
        if let Some(q)=self.omen_app.as_mut(){q.omen.clear();}
        self.nausea_camera = Default::default();
        self.detach_vehicle();
        self.player.on_ladder = false;
        self.drink = None;
        println!("Você morreu.");
        let death_pos = self.player.pos;
        #[cfg(feature="qa-recovery-compass-runtime")]
        let recovery_active=crate::recovery_qa::active();
        #[cfg(not(feature="qa-recovery-compass-runtime"))]
        let recovery_active=false;
        #[cfg(feature="qa-recovery-death-native")]
        let ordinary_death=self.current_world.as_ref().is_some_and(|e|!e.slug.starts_with("qa-")&&java_end_runtime::ordinary_path(&e.save_path)
            &&std::fs::read_dir(&e.dir).is_ok_and(|mut d|d.all(|e|e.is_ok_and(|e|!e.file_name().to_string_lossy().starts_with("qa-")))));
        #[cfg(not(feature="qa-recovery-death-native"))]
        let ordinary_death=false;
        #[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native"))]
        if recovery_active||ordinary_death||cfg!(all(test,feature="qa-recovery-compass-death")){
            if let Some(death)=crate::compass::LastDeath::capture(self.world.dimension,death_pos){self.survival.last_death=Some(death);}
        }
        #[cfg(not(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native")))]
        let _=(recovery_active,ordinary_death);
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
                #[cfg(feature="qa-recovery-compass-runtime")]
                if crate::recovery_qa::active(){return false;}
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
        assert_eq!(end_ship_jar(&worlds,None,None,true,roots),Some(override_path.clone()));
        std::fs::remove_file(&override_path).unwrap();
        let other=release(&first,"1.22.0");std::fs::create_dir_all(other.parent().unwrap()).unwrap();std::fs::write(other,[]).unwrap();
        assert!(end_ship_jar(&worlds,None,None,true,roots).is_none());
        println!("END_LOCAL_DISCOVERY_OK opt_in=1 reference=1 no_other_version=1 isolated=1 explicit=1");
        println!("END_LOCAL_DISCOVERY_1218_OK fallback=1 other_refused=1");
    }

    // Este teste muda cwd/env do processo propositalmente para percorrer
    // PendingAction::Create (e não injetar CreateShip/VerifiedShipPlan).
    // Execute isolado, com --test-threads=1 e fixture sintética autorizada.
    #[test]
    #[ignore = "processo isolado + TECHCRAFT_TEST_END_FIXTURE"]
    fn end_normal_menu_strict_catalog_real_create() {
        struct Scope { cwd:PathBuf, env:Vec<(&'static str,Option<std::ffi::OsString>)> }
        impl Scope {
            fn new()->Self{
                let keys=[NATIVE_CITY_QA_ROOT_ENV,"TECHCRAFT_JAVA_REF",EXPERIMENTAL_SHIP_ENV,REQUIRE_SHIP_ENV,"TECHCRAFT_NASCENTES_NOVO_MUNDO","MINECRAFT_HOME","HOME","APPDATA"];
                Self{cwd:std::env::current_dir().unwrap(),env:keys.into_iter().map(|k|(k,std::env::var_os(k))).collect()}
            }
        }
        impl Drop for Scope {fn drop(&mut self){std::env::set_current_dir(&self.cwd).unwrap();for (k,v) in &self.env{if let Some(v)=v{std::env::set_var(k,v)}else{std::env::remove_var(k)}}}}
        fn pump(app:&mut App){
            let until=std::time::Instant::now()+std::time::Duration::from_secs(60);
            while app.screen==ShellScreen::Loading && std::time::Instant::now()<until{app.shell_after_draw();std::thread::sleep(std::time::Duration::from_millis(2));}
        }
        let fixture=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_FIXTURE").unwrap()).canonicalize().unwrap();
        let dir=Scratch::new();let root=dir.0.join("mundo-livre");let worlds=root.join(WORLDS_DIR);
        let jar=dir.0.join("minecraft/versions/1.21.8/1.21.8.jar");std::fs::create_dir_all(jar.parent().unwrap()).unwrap();std::fs::copy(fixture,&jar).unwrap();
        let bad=dir.0.join("incompleto.jar");std::fs::write(&bad,b"nao e ZIP").unwrap();
        let control=crate::shell::create_world_entry(&worlds,"Legado anterior",7,GameMode::Survival.name()).unwrap();
        crate::save::save_world(&World::new(7),&control.save_path).unwrap();let old=std::fs::read(&control.save_path).unwrap();
        let _scope=Scope::new();std::env::set_current_dir(&root).unwrap();
        std::env::remove_var(NATIVE_CITY_QA_ROOT_ENV);std::env::remove_var("TECHCRAFT_NASCENTES_NOVO_MUNDO");
        std::env::set_var(EXPERIMENTAL_SHIP_ENV,"1");std::env::set_var(REQUIRE_SHIP_ENV,"1");std::env::set_var("MINECRAFT_HOME",dir.0.join("minecraft"));std::env::set_var("HOME",dir.0.join("empty-home"));std::env::set_var("APPDATA",dir.0.join("empty-appdata"));
        // Override explícito inválido não permite escolher o 1.21.8 válido
        // por trás; mesmo que o arquivo exista, nenhum novo save.
        std::env::set_var("TECHCRAFT_JAVA_REF",&bad);
        let mut app=App::build(AudioEngine::silent_for_test);
        app.start_loading("Criar",PendingAction::Create{name:"Recusado".into(),seed:81,mode:GameMode::Survival});pump(&mut app);
        assert_eq!(app.screen,ShellScreen::Error);assert!(app.error_message.contains("Nenhum mundo foi criado"));
        assert!(app.current_world.is_none());assert_eq!(list_worlds(&worlds).len(),1);assert_eq!(std::fs::read(&control.save_path).unwrap(),old);
        if !cfg!(feature="experimental-end-new-world"){
            // Build incorreto: até com um JAR válido, strict não cai no legado.
            std::env::set_var("TECHCRAFT_JAVA_REF",&jar);
            app.start_loading("Criar",PendingAction::Create{name:"Sem feature".into(),seed:81,mode:GameMode::Survival});pump(&mut app);
            assert_eq!(app.screen,ShellScreen::Error);assert_eq!(list_worlds(&worlds).len(),1);
            println!("END_STRICT_NO_FEATURE_OK refused=2 new=0 legacy_unchanged=1");return;
        }
        // Caminho normal sem override: somente instalação local 1.21.8.
        // Não instalar 1.21.1 no controle; a prova exata usa o worker real.
        std::env::remove_var("TECHCRAFT_JAVA_REF");
        app.start_loading("Criar",PendingAction::Create{name:"Nativo 1218".into(),seed:81,mode:GameMode::Survival});pump(&mut app);
        assert_eq!(app.screen,ShellScreen::Playing,"{}",app.error_message);
        assert_eq!(list_worlds(&worlds).len(),2);
        let entry=app.current_world.as_ref().unwrap().clone();let (profile,_)=crate::save::end_city_profile::CityProfile::open_native(&entry.dir).unwrap();
        assert!(profile.plan().ship_rewards_only());let plan_bytes=profile.plan().to_persisted_bytes().unwrap();
        // O plano ECP5 é autossuficiente depois da criação.
        std::fs::remove_file(jar).unwrap();let mut reopened=App::build(AudioEngine::silent_for_test);reopened.open_world(entry.clone());
        assert_eq!(reopened.screen,ShellScreen::Playing,"{}",reopened.error_message);
        assert_eq!(reopened.city_profile.as_ref().unwrap().plan().to_persisted_bytes().unwrap(),plan_bytes);
        reopened.travel_through_final_portal();assert_eq!(reopened.world.dimension,Dimension::Final);
        let chunks:Vec<_>=profile.plan().marker_chunks().collect();for &cp in &chunks{reopened.world.ensure_chunk(cp);}
        assert_eq!(reopened.world.item_frames().len(),1);assert_eq!(reopened.world.ship_treasures().len(),2);
        let frame=reopened.world.item_frames()[0];assert!(reopened.attack_ship_frame(frame.center()+frame.normal()*0.8,frame.normal()*-1.));
        assert_eq!(reopened.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).count(),1);assert!(reopened.save_game(),"{}",reopened.error_message);
        let mut final_app=App::build(AudioEngine::silent_for_test);final_app.open_world(entry);assert_eq!(final_app.screen,ShellScreen::Playing);
        for cp in chunks{final_app.world.ensure_chunk(cp);}
        assert_eq!(final_app.world.item_frames()[0].state,crate::item_frame::FrameState::Empty);
        assert_eq!(final_app.drops.iter().filter(|d|d.stack.item==ITEM_ELYTRA).count(),1);
        assert_eq!(std::fs::read(&control.save_path).unwrap(),old);assert!(crate::save::load_game(&control.save_path).is_ok());
        println!("END_STRICT_N_MENU_OK seed=81 discovered1218=1 invalid_override_refused=1 reopens=2 frame=1 elytra=1 chests=2 legacy_unchanged=1");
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
}

#[cfg(all(test,feature="qa-golem-repair"))]
#[path="golem_repair_menu_test.rs"]
mod golem_repair_menu_test;


#[cfg(all(test,feature="qa-golem-creation-app"))]
#[path="golem_creation_menu_test.rs"]
mod golem_creation_menu_test;
#[cfg(all(test,feature="qa-recovery-compass-death"))]
mod recovery_compass_g37_app_test{
    use super::*;
    use crate::{compass::{LastDeath,recovery_frame},item::ITEM_COMPASS};
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    #[test]
    fn g37_recovery_compass_real_death_and_disk(){
        let temp=Temp(std::env::temp_dir().join(format!("techcraft-recovery-g37-{}",std::process::id())));
        let entry=crate::shell::create_world_entry(&temp.0,"QA Recovery",7,GameMode::Survival.name()).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(7);app.base_seed=7;app.inactive.clear();
        app.current_world=Some(entry.clone());
        app.spawn=Vec3::new(0.5,150.,0.5);app.world_spawn=app.spawn;
        app.screen=ShellScreen::Playing;app.survival.mode=GameMode::Survival;
        let north=Vec3::new(0.,0.,-1.);
        assert_eq!(app.survival.last_death,None);
        assert_eq!(recovery_frame(None,Dimension::Overworld,Vec3::ZERO,north),None);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_COMPASS,1));
        app.player=Player::new(Vec3::new(10.25,150.75,0.75));
        app.on_player_death();
        assert_eq!(app.screen,ShellScreen::Death);
        let first=LastDeath::new(Dimension::Overworld,IVec3::new(10,150,0));
        assert_eq!(app.survival.last_death,first);
        assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_COMPASS).count(),1);
        assert_eq!(recovery_frame(first,Dimension::Overworld,Vec3::new(0.5,150.,0.5),north),Some(8));
        app.screen=ShellScreen::Playing;
        app.swap_to_dimension(Dimension::Infernal);
        assert_eq!(app.world.dimension,Dimension::Infernal);
        assert_eq!(app.survival.last_death,first);
        assert_eq!(recovery_frame(first,app.world.dimension,Vec3::ZERO,north),None);
        app.player=Player::new(Vec3::new(-20.25,150.5,0.75));
        app.on_player_death();
        let second=LastDeath::new(Dimension::Infernal,IVec3::new(-21,150,0));
        assert_eq!(app.survival.last_death,second);
        assert_ne!(first,second);
        assert_eq!(recovery_frame(second,Dimension::Infernal,Vec3::new(0.5,150.,0.5),north),Some(24));
        assert_eq!(recovery_frame(second,Dimension::Final,Vec3::ZERO,north),None);
        app.respawn_player();
        assert_eq!(app.world.dimension,Dimension::Overworld);
        assert_eq!(app.survival.last_death,second);
        assert_eq!(recovery_frame(second,app.world.dimension,app.player.pos,north),None);
        assert!(app.save_game());
        let bytes=std::fs::read(&entry.save_path).unwrap();
        let read=crate::save::game_from_bytes(&bytes).unwrap();
        assert_eq!(read.player.unwrap().survival.last_death,second);
        let mut reopened=App::build(AudioEngine::silent_for_test);
        reopened.current_world=Some(entry.clone());
        reopened.load_save_from(&entry.save_path).unwrap();
        assert_eq!(reopened.survival.last_death,second);
        assert_eq!(reopened.world.dimension,Dimension::Overworld);
        reopened.swap_to_dimension(Dimension::Infernal);
        assert_eq!(reopened.survival.last_death,second);
        assert_eq!(recovery_frame(reopened.survival.last_death,reopened.world.dimension,Vec3::new(0.5,150.,0.5),north),Some(24));
        assert!(reopened.save_game());
        reopened.load_save_from(&entry.save_path).unwrap();
        assert_eq!(reopened.world.dimension,Dimension::Infernal);
        assert_eq!(reopened.survival.last_death,second);
        if let Some(path)=std::env::var_os("TECHCRAFT_RECOVERY_QA_OUT"){std::fs::write(path,&bytes).unwrap();}
        println!("RECOVERY_APP_QA_OK deaths=2 same_dim=2 wrong_or_absent=4 native_reopens=2 compass_drop=1");
    }
}

#[cfg(all(test,feature="qa-recovery-compass-runtime"))]
mod recovery_compass_playable_test {
    use super::*;
    use crate::{recovery_qa as qa,item::{ITEM_COMPASS,ItemId}};
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    // Project-generated 16x16 RGBA fixtures, deliberately distinct
    // per frame. No Java artwork or visual-parity claim.
    fn fixture_color(frame:u8)->[u8;4]{[frame*7,40,200,255]}
    fn fixture_png(color:[u8;4])->Vec<u8>{
        fn chunk(out:&mut Vec<u8>,kind:&[u8;4],data:&[u8]){
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let start=out.len();out.extend_from_slice(kind);out.extend_from_slice(data);
            let mut crc=!0u32;
            for &b in &out[start..]{crc^=u32::from(b);for _ in 0..8{crc=(crc>>1)^(0xedb88320&0u32.wrapping_sub(crc&1));}}
            out.extend_from_slice(&(!crc).to_be_bytes());
        }
        let mut raw=Vec::new();
        for _ in 0..16{raw.push(0);for _ in 0..16{raw.extend_from_slice(&color);}}
        let n=raw.len() as u16;
        let mut data=vec![0x78,0x01,0x01];data.extend_from_slice(&n.to_le_bytes());data.extend_from_slice(&(!n).to_le_bytes());
        data.extend_from_slice(&raw);
        let (mut a,mut b)=(1u32,0u32);for &v in &raw{a=(a+u32::from(v))%65521;b=(b+a)%65521;}
        data.extend_from_slice(&((b<<16)|a).to_be_bytes());
        let mut out=b"\x89PNG\r\n\x1a\n".to_vec();
        chunk(&mut out,b"IHDR",&[0,0,0,16,0,0,0,16,8,6,0,0,0]);
        chunk(&mut out,b"IDAT",&data);chunk(&mut out,b"IEND",&[]);out
    }
    #[test]
    fn g37_recovery_playable_app(){
        assert!(!qa::active());
        let registry=ItemRegistry::new();
        let base_ids=registry.ids().collect::<Vec<_>>();
        assert!([qa::COMPASS,qa::ECHO].into_iter().all(|id|registry.get(id).is_none()));
        for id in [4100,4101]{assert_eq!(crate::block::BlockRegistry::new().get(BlockId(id)),crate::block::BlockRegistry::new().get(crate::block::AIR));}
        let atlas=crate::texture::generate_atlas();
        let base_layers=crate::texture::atlas_layers();
        let temp=Temp(std::env::temp_dir().join(format!("techcraft-recovery-playable-{}",std::process::id())));
        let worlds=temp.0.join("mundos");
        let entry=crate::shell::create_world_entry(&worlds,qa::SLUG,7,GameMode::Survival.name()).unwrap();
        assert_eq!(entry.slug,qa::SLUG);
        std::fs::write(temp.0.join("qa-recovery-root.txt"),qa::ROOT_MARKER).unwrap();
        std::fs::write(entry.dir.join("qa-recovery-world.txt"),qa::WORLD_MARKER).unwrap();
        let other=crate::shell::create_world_entry(&worlds,"Controle",8,GameMode::Survival.name()).unwrap();
        let sentinel=b"ordinary untouched";
        std::fs::write(&other.save_path,sentinel).unwrap();
        let assets=temp.0.join("local-fixture");
        let dir=assets.join("assets/minecraft/textures/item");
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..31u8{std::fs::write(dir.join(format!("recovery_compass_{i:02}.png")),fixture_png(fixture_color(i))).unwrap();}
        std::fs::write(dir.join("echo_shard.png"),fixture_png([19,200,120,255])).unwrap();
        assert!(qa::Scope::enter(&temp.0,&assets).is_err());assert!(!qa::active());
        std::fs::write(dir.join("recovery_compass_31.png"),fixture_png(fixture_color(31))).unwrap();
        let base_pack=crate::texpack::load_from_path(&assets).unwrap();
        let base_sprites=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(&base_pack));
        let base_total=base_sprites.total_camadas();
        drop(base_sprites);drop(base_pack);
        let qa_save;
        {
            let scope=qa::Scope::enter(&temp.0,&assets).unwrap();
            assert!(qa::active()&&qa::matches(&entry.save_path)&&!qa::matches(&other.save_path));
            let mut active_atlas=crate::texture::generate_atlas();
            assert_eq!(&active_atlas[..atlas.len()],atlas.as_slice());
            assert_eq!(crate::texture::atlas_layers(),base_layers+5);
            crate::texpack::apply_pack_to_atlas(&scope.pack,&mut active_atlas);
            for frame in 0..32u8{
                let (tile,x,y)=qa::frame_cell(frame);
                let page=scope.pack.tile(tile).unwrap();
                let color=fixture_color((frame+16)%32);
                for dy in 0..16{for dx in 0..16{assert_eq!(page.pixel(x+dx,y+dy),color);}}
                assert_eq!(page.pixel(x-1,y-1),color);
                assert_eq!(page.pixel(x+16,y+16),color);
                let uv=qa::frame_uv(frame,[0.5,0.5]);
                assert_eq!(page.pixel((uv[0]*64.).floor()as u32,(uv[1]*64.).floor()as u32),color);
            }
            let full_sprites=crate::viewmodel::SpriteAtlas::com_pacote(&active_atlas,Some(&scope.pack));
            let delta=full_sprites.total_camadas()-base_total;
            assert_eq!(delta,9);
            assert!(full_sprites.total_camadas()<=2048,"synthetic R full atlas exceeded 2048: {}",full_sprites.total_camadas());
            println!("RECOVERY_LOCAL_ATLAS_SYNTHETIC base={base_total} candidate={}",full_sprites.total_camadas());
            drop(full_sprites);
            let bytes=(crate::texture::TILE_SIZE*crate::texture::TILE_SIZE*4)as usize;
            for layer in qa::compass_tile(0)..=qa::echo_tile(){
                let from=usize::from(layer)*bytes;
                assert!(active_atlas[from..from+bytes].chunks_exact(4).any(|p|p[3]!=0));
            }
            let mut app=App::build(AudioEngine::silent_for_test);
            let ids=app.items.ids().collect::<Vec<_>>();
            assert_eq!(&ids[..base_ids.len()],base_ids.as_slice());
            assert_eq!(ids.len(),base_ids.len()+2);
            assert_eq!(ids.iter().copied().collect::<std::collections::HashSet<_>>().len(),ids.len());
            assert_eq!(app.recipes.iter().filter(|r|r.output==qa::COMPASS).count(),1);
            app.world=World::new(7);app.base_seed=7;app.inactive.clear();
            app.current_world=Some(entry.clone());
            app.spawn=Vec3::new(0.5,150.,0.5);app.world_spawn=app.spawn;
            app.player=Player::new(app.spawn);app.screen=ShellScreen::Playing;
            app.survival.mode=GameMode::Creative;app.open_ui(2,2);
            app.switch_creative_tab(crate::hud::CreativeTab::Search,false);
            app.creative_search=qa::COMPASS_NAME.into();
            let rect=creative_layout(app.aspect()).catalog[0];
            app.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);
            app.creative_click(true);
            assert_eq!(app.cursor_stack.unwrap().item,qa::COMPASS);
            assert!(app.slot_view(app.cursor_stack).tile<32);
            let spin=(0..80).map(|t|{app.compass_time=t as f64/20.;app.slot_view(app.cursor_stack).tile}).collect::<std::collections::HashSet<_>>();
            assert!(spin.len()>8); // same client frame path as the actual icon
            app.cursor_stack=None; // creative discard during fixture setup
            app.creative_search=qa::ECHO_NAME.into();app.creative_click(false);
            assert_eq!(app.cursor_stack.unwrap().item,qa::ECHO);
            assert_eq!(app.cursor_stack.unwrap().count,64);
            app.close_ui();
            app.survival.mode=GameMode::Survival;
            assert!(app.survival.inventory.remove_plain_item(qa::ECHO,8));
            let normal=ItemStack::new(&app.items,ITEM_COMPASS,1);
            app.open_ui(3,3);
            for i in 0..9{app.craft_grid.cells[i]=Some(ItemStack::new(&app.items,qa::ECHO,1));}
            assert!(app.craft_grid.preview(&app.recipes,&app.items).is_none());
            app.craft_grid.cells[4]=Some(normal);
            assert_eq!(app.craft_grid.preview(&app.recipes,&app.items).unwrap().item,qa::COMPASS);
            let layout=app.personal_inventory_base_layout();
            let rect=layout.output;app.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);
            app.personal_inventory_click(&layout,true);
            assert!(app.craft_grid.cells.iter().all(Option::is_none));
            assert_eq!(app.survival.inventory.count_item(qa::COMPASS),1);
            assert_eq!(app.survival.inventory.count_item(qa::ECHO),56);
            app.close_ui();
            // Absence of death remains structured and saves crafted items.
            assert!(app.save_game(), "{}",app.error_message);
            let before_death=std::fs::read(&entry.save_path).unwrap();
            app.load_save_from(&entry.save_path).unwrap();
            assert!(app.survival.last_death.is_none());
            assert_eq!(app.survival.inventory.count_item(qa::COMPASS),1);
            assert_eq!(app.survival.inventory.count_item(qa::ECHO),56);
            assert!(app.load_save_from(&other.save_path).is_err());
            assert_eq!(std::fs::read(&other.save_path).unwrap(),sentinel);
            assert_eq!(std::fs::read(&entry.save_path).unwrap(),before_death);
            app.player=Player::new(Vec3::new(10.25,150.,0.5));app.on_player_death();
            assert_eq!(app.drops.iter().filter(|d|d.stack.item==qa::COMPASS).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
            let icon=Some(ItemStack::new(&app.items,qa::COMPASS,1));
            app.player=Player::new(Vec3::new(0.5,150.,0.5));
            let view=app.slot_view(icon);
            assert_eq!(view.tile,8);
            assert!(std::ptr::eq(crate::hud::compass_inventory_sprite(view,&scope.pack).unwrap(),
                scope.pack.recovery_compass_sprite(8).unwrap()));
            let usual=app.slot_view(Some(normal));assert_eq!(usual.name,None);
            app.screen=ShellScreen::Playing;
            app.swap_to_dimension(Dimension::Infernal);
            let spin_view=app.slot_view(icon);
            assert!(spin_view.tile<32);
            assert!(std::ptr::eq(crate::hud::compass_inventory_sprite(spin_view,&scope.pack).unwrap(),
                scope.pack.recovery_compass_sprite(spin_view.tile as u8).unwrap()));
            let frames=(0..160).map(|t|{app.compass_time=t as f64/20.;app.slot_view(icon).tile}).collect::<std::collections::HashSet<_>>();
            assert!(frames.len()>12);
            app.swap_to_dimension(Dimension::Overworld);
            assert!(app.save_game(), "{}",app.error_message);
            qa_save=std::fs::read(&entry.save_path).unwrap();
            app.load_save_from(&entry.save_path).unwrap();
            assert_eq!(app.drops.iter().filter(|d|d.stack.item==qa::COMPASS).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
            assert!(app.survival.last_death.is_some());
        }
        assert!(!qa::active());
        assert!(crate::save::game_from_bytes(&qa_save).is_err());
        let registry=ItemRegistry::new();assert!(registry.get(ItemId(4100)).is_none()&&registry.get(ItemId(4101)).is_none());
        let mut state=SurvivalState::new();state.inventory.slots[0]=Some(ItemStack::new(&registry,qa::COMPASS,1));
        let pos=Vec3::new(0.5,150.,0.5);
        let p=crate::save::PlayerSave::new(pos,0.,0.,pos,state);
        let raw=crate::save::game_to_bytes(&World::new(7),Some(&p),&HashMap::new());
        assert!(crate::save::game_from_bytes(&raw).is_err());
        assert_eq!(crate::texture::generate_atlas(),atlas);
        println!("RECOVERY_PLAYABLE_APP_OK creative=2 craft=1 echo_used=8 frames=32 atlas_append=5 sprite_total_extra=9 packed_cells=32 reopens=2 ordinary_refused=2 outside_unchanged=1 valid_bearing=1 wrong_target_deferred=1");
    }
}

/// Fresh native room, no private item IDs or client assets are distributed.
#[cfg(feature="qa-recovery-compass-runtime")]
pub fn recovery_room_prepare(root:&std::path::Path)->Result<(),String>{
    use crate::recovery_qa as qa;
    use std::fs;
    if !root.is_absolute()||root.symlink_metadata().is_ok()
        ||root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir))
        ||root.parent().is_none_or(|p|!p.symlink_metadata().is_ok_and(|m|{
            #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
            m.is_dir()&&!m.file_type().is_symlink()
        })){return Err("Fresh absolute R stage required".into());}
    if qa::active(){return Err("Stage must be created without private registry".into());}
    fs::create_dir(root).map_err(|e|e.to_string())?;
    let result=(||->Result<(),String>{
        let worlds=root.join("mundos");
        let entry=crate::shell::create_world_entry(&worlds,qa::SLUG,qa::SEED,GameMode::Creative.name()).map_err(|e|e.to_string())?;
        if entry.slug!=qa::SLUG{return Err("R scene slug mismatch".into());}
        let mut w=World::new(qa::SEED);
        w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        for x in 0..16{for z in 0..16{for y in 149..=156{
            let b=if y==149||x==0||x==15||z==0||z==15{crate::block::STONE}
                else if y==156{if (x+z)%4==0{crate::block::GLOWSTONE}else{crate::block::STONE}}
                else{crate::block::AIR};
            w.set_block_quiet(IVec3::new(x,y,z),b);
        }}}
        w.set_block_quiet(qa::TABLE,crate::block::CRAFTING_TABLE);
        // One controlled lava square on the far side of the room for an
        // optional survival death; the ordinary spawn is safely separate.
        for x in 11..=13{for z in 11..=13{
            let p=IVec3::new(x,150,z);
            w.set_block_quiet(p,if x==12&&z==12{crate::block::LAVA}else{crate::block::STONE});
        }}
        let pos=Vec3::new(3.5,150.,11.5);
        let items=ItemRegistry::new();assert!(items.get(qa::COMPASS).is_none()&&items.get(qa::ECHO).is_none());
        let mut st=SurvivalState::new();st.mode=GameMode::Creative;
        st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_COMPASS,1));
        let bytes=save::game_to_bytes(&w,Some(&save::PlayerSave::new(pos,0.,0.,pos,st)),&HashMap::new());
        let g=save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
        if g.base_seed!=qa::SEED||g.world.get_block(qa::TABLE)!=crate::block::CRAFTING_TABLE{return Err("R native stage mismatch".into());}
        fs::write(&entry.save_path,bytes).map_err(|e|e.to_string())?;
        fs::write(root.join("qa-recovery-root.txt"),qa::ROOT_MARKER).map_err(|e|e.to_string())?;
        fs::write(entry.dir.join("qa-recovery-world.txt"),qa::WORLD_MARKER).map_err(|e|e.to_string())?;
        fs::write(root.join("atualizador.txt"),b"off\n").map_err(|e|e.to_string())?;
        fs::write(entry.dir.join("LEIA-TESTE.txt"),b"Bussola R QA: obtenha fragmentos de eco no criativo (sala de prova, nao e loot). G muda para sobrevivencia. Bancada: coloque a bussola comum ao centro e oito fragmentos ao redor. Guarde a bussola, salve e reabra. Sem morte precedente ou em outra dimensao o icone fica estatico (sem giro vanilla certificado); apos morrer, aponte para a ultima morte. A lava isolada ao fundo permite teste de morte; reabra e confira drops.\n").map_err(|e|e.to_string())?;
        println!("RECOVERY_SCENE_READY legacy=1 room=1 private_items=0");
        Ok(())
    })();if result.is_err(){let _=fs::remove_dir_all(root);}result
}

#[cfg(feature="qa-recovery-compass-runtime")]
pub fn recovery_process_proof()->Result<(),String>{
    use crate::{recovery_qa as qa,item::ITEM_COMPASS};
    use std::fs;
    let (root,_)=crate::launch_root::authenticated_recovery_scope().ok_or("Recovery exact R required")?;
    let marker=root.join("qa-recovery-process-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())
        ||fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT RECOVERY DISPOSABLE PROCESS PROOF 1\n"){
        return Err("Dedicated disposable R process proof marker required".into());
    }
    let path=root.join("mundos").join(qa::SLUG).join("mundo.dvxl");
    let original=fs::read(&path).map_err(|e|e.to_string())?;
    if original.windows(4).any(|b|b==b"RCP1"){return Err("Fresh initial R fixture required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("recovery-probe-audio.cfg"))));
    let pack=crate::texpack::global().ok_or("R local pack missing")?;
    let mut atlas=crate::texture::generate_atlas();
    crate::texpack::apply_pack_to_atlas(pack,&mut atlas);
    let sprites=crate::viewmodel::SpriteAtlas::com_pacote(&atlas,Some(pack));
    let layers=sprites.total_camadas();
    if layers>2048{return Err(format!("R actual synthetic full atlas needs {layers} layers; no truncation"));}
    drop(sprites);drop(atlas);
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();assert_eq!(a.worlds.len(),1);
        let e=a.worlds.iter().find(|e|e.slug==qa::SLUG).cloned().ok_or("Missing R scene")?;
        a.start_loading("Abrir Bússola R",PendingAction::Open(e));for _ in 0..5{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.base_seed!=qa::SEED{return Err(a.error_message.clone());}Ok(())
    };
    reopen(&mut a)?;assert_eq!(a.survival.mode,GameMode::Creative);assert!(a.survival.last_death.is_none());
    assert_eq!(a.survival.inventory.count_item(ITEM_COMPASS),1);assert_eq!(a.survival.inventory.count_item(qa::ECHO),0);
    // Actual Creative catalog hits in this disposable scene only.
    a.open_ui(2,2);a.switch_creative_tab(crate::hud::CreativeTab::Search,false);
    a.creative_search=qa::COMPASS_NAME.into();
    let rect=creative_layout(a.aspect()).catalog[0];a.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);
    a.creative_click(true);assert_eq!(a.cursor_stack.unwrap().item,qa::COMPASS);assert!(a.slot_view(a.cursor_stack).tile<32);
    a.cursor_stack=None; // deliberate creative setup, not recipe output
    a.creative_search=qa::ECHO_NAME.into();a.creative_click(false);assert_eq!(a.cursor_stack.unwrap().count,64);assert_eq!(a.cursor_stack.unwrap().item,qa::ECHO);
    a.close_ui();a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
    // Actual station opening and all 9 ingredient slots use ordinary clicks.
    a.survival.inventory.selected=8;a.grabbed=true;
    let p=qa::TABLE;let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
    assert!(a.ui_open);assert_eq!(a.craft_grid.width,3);
    let layout=a.personal_inventory_base_layout();
    let click=|a:&mut App,r:crate::hud::Rect,right:bool|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(right);};
    let echo=a.survival.inventory.slots.iter().position(|v|v.is_some_and(|v|v.item==qa::ECHO)).unwrap();
    let compass=a.survival.inventory.slots.iter().position(|v|v.is_some_and(|v|v.item==ITEM_COMPASS)).unwrap();
    click(&mut a,layout.inventory[echo],false);
    for i in [0,1,2,3,5,6,7,8]{click(&mut a,layout.craft[i],true);}
    click(&mut a,layout.inventory[echo],false);
    assert!(a.craft_grid.preview(&a.recipes,&a.items).is_none());
    click(&mut a,layout.inventory[compass],false);click(&mut a,layout.craft[4],false);
    assert_eq!(a.craft_grid.preview(&a.recipes,&a.items).unwrap().item,qa::COMPASS);
    click(&mut a,layout.output,false);assert!(a.cursor_stack.is_some_and(|s|s.item==qa::COMPASS&&s.count==1));
    click(&mut a,layout.inventory[compass],false);a.close_ui();
    assert_eq!(a.survival.inventory.count_item(qa::ECHO),56);assert_eq!(a.survival.inventory.count_item(qa::COMPASS),1);
    assert_eq!(a.survival.inventory.count_item(ITEM_COMPASS),0);
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);reopen(&mut a)?;
    assert_eq!(a.survival.inventory.count_item(qa::COMPASS),1);assert_eq!(a.survival.inventory.count_item(qa::ECHO),56);assert!(a.survival.last_death.is_none());
    let before=fs::read(&path).map_err(|e|e.to_string())?;
    assert!(before.windows(4).any(|b|b==b"RCP1"));
    a.create_world();assert_eq!(a.screen,ShellScreen::Error);a.screen=ShellScreen::Playing;
    assert!(a.load_save_from(&root.join("foreign/mundo.dvxl")).is_err());assert_eq!(fs::read(&path).unwrap(),before);
    // Native death/drop + respawn, not a fabricated death record.
    a.player=Player::new(Vec3::new(10.25,150.,11.5));a.on_player_death();assert_eq!(a.screen,ShellScreen::Death);
    let death=crate::compass::LastDeath::new(Dimension::Overworld,IVec3::new(10,150,11));
    assert_eq!(a.survival.last_death,death);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==qa::COMPASS).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    a.respawn_player();
    let icon=Some(ItemStack::new(&a.items,qa::COMPASS,1));a.player.yaw=0.;a.player.pos=Vec3::new(3.5,150.,11.5);
    assert_eq!(a.slot_view(icon).tile,8);
    // Actual UI uses bounded random spin only when the target is unavailable.
    a.swap_to_dimension(Dimension::Infernal);
    let spins=(0..160).map(|t|{a.compass_time=t as f64/20.;a.slot_view(icon).tile}).collect::<std::collections::HashSet<_>>();
    assert!(spins.len()>12&&spins.iter().all(|&f|f<32));assert_eq!(a.survival.last_death,death);
    a.swap_to_dimension(Dimension::Overworld);
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);reopen(&mut a)?;
    assert_eq!(a.survival.last_death,death);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==qa::COMPASS).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    assert!(a.save_game());
    println!("RECOVERY_R_PROCESS_OK creative=2 craft_clicks=9 recipe=1 echo_used=8 layers={layers} native_reopens=2 death=1 drop=1 same_dim=1 wrong_dim_spin=1 outside_refused=1 create_refused=1");
    Ok(())
}

/// Fresh, disposable R chest containing only the echo marginal of the local
/// catalogue. No city generator or normal loot table is changed.
#[cfg(feature="qa-recovery-compass-runtime")]
pub fn recovery_echo_room_prepare(root:&Path,local:&Path)->Result<(),String>{
    use crate::recovery_qa as qa;
    let meta=local.symlink_metadata().map_err(|e|e.to_string())?;
    if !local.is_absolute()||!meta.is_file()||meta.file_type().is_symlink(){return Err("Real absolute local JAR required".into());}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("Redirected local JAR".into());}}
    let local=local.canonicalize().map_err(|e|e.to_string())?;
    let cat=crate::vanilla_data::recovery_echo_catalog_from_local(&local)?;
    // Missing or invalid catalogue leaves no destination, not even a
    // partially populated chest. Existing destinations are never touched.
    recovery_room_prepare(root)?;
    let result=qa::with_echo_stage_binding(root,&local,||{
        let room=root.join("mundos").join(qa::SLUG);
        let path=room.join("mundo.dvxl");
        let mut game=save::game_from_bytes(&std::fs::read(&path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        if game.base_seed!=qa::SEED||!game.chests.is_empty(){return Err("Unexpected initial R room".into());}
        let p=game.player.as_mut().ok_or("Missing player")?;
        p.survival.mode=GameMode::Survival;
        game.world.set_block_quiet(qa::ECHO_CHEST,crate::block::CHEST);
        let items=ItemRegistry::new();let count=cat.count(qa::echo_seed());
        if items.get(qa::ECHO).is_none(){return Err("R private item not registered".into());}
        let mut chest=ChestState::new();let mut left=count;
        while left>0{
            let n=left.min(u32::from(items.max_stack(qa::ECHO)))as u8;
            if n==0||chest.add(ItemStack::new(&items,qa::ECHO,n),&items).is_some(){return Err("Echo chest overflow".into());}left-=u32::from(n);
        }
        game.chests.insert(qa::ECHO_CHEST,chest);
        let extras=save::SaveExtras{furnaces:&game.furnaces,chests:&game.chests,button_timers:&game.button_timers,enchanting:&game.enchanting,
            anvils:&game.anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let bytes=save::game_to_bytes_extras(&game.world,game.player.as_ref(),&extras);
        let loaded=save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
        if loaded.chests!=game.chests||loaded.player.as_ref().unwrap().survival.inventory.count_item(qa::ECHO)!=0{return Err("Echo native roundtrip mismatch".into());}
        std::fs::write(&path,bytes).map_err(|e|e.to_string())?;
        std::fs::write(root.join(qa::ECHO_MARKER),qa::echo_marker(&cat)).map_err(|e|e.to_string())?;
        std::fs::write(room.join("LEIA-TESTE.txt"),b"R: teste isolado somente da quantidade marginal de fragmentos de eco retirada da tabela local da Cidade Ancestral. Os outros resultados permanecem no denominador, mas nao foram colocados no bau; isto nao representa um bau completo do Minecraft nem a geracao da cidade. Abra o bau, recolha os fragmentos (pode haver zero), salve e reabra. Nao ha reposicao. O JAR precisa conservar a mesma tabela local.\n").map_err(|e|e.to_string())?;
        println!("RECOVERY_ECHO_STAGE_OK count={count} chest=1 local_digest={} marginal_only=1",cat.digest());
        Ok(())
    });
    if result.is_err(){let _=std::fs::remove_dir_all(root);}
    result
}
#[cfg(feature="qa-recovery-compass-runtime")]
pub fn recovery_echo_process_proof()->Result<(),String>{
    use crate::recovery_qa as qa;
    let (root,local)=crate::launch_root::authenticated_recovery_scope().ok_or("Exact R scope required")?;
    let marker=root.join("qa-recovery-echo-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())||std::fs::read(marker).ok().as_deref()!=Some(b"TECHCRAFT R ECHO DISPOSABLE PROOF 1\n"){return Err("Dedicated echo disposable proof required".into());}
    let cat=qa::echo_catalog_for_stage(root,local)?.ok_or("Echo stage absent")?;
    let count=cat.count(qa::echo_seed());
    let path=root.join("mundos").join(qa::SLUG).join("mundo.dvxl");
    let initial=std::fs::read(&path).map_err(|e|e.to_string())?;
    let game=save::game_from_bytes(&initial).map_err(|e|e.to_string())?;
    if game.base_seed!=qa::SEED||game.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival||p.survival.inventory.count_item(qa::ECHO)!=0)
        ||game.chests.get(&qa::ECHO_CHEST).is_none_or(|c|c.slots.iter().flatten().any(|s|s.item!=qa::ECHO)||c.slots.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>()!=count){return Err("Not a fresh echo stage".into());}
    // Bound the sample to the native inventory capacity in this diagnostic.
    if count>35*64{return Err("Echo transfer would exceed inventory".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("echo-probe-audio.cfg"))));
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let e=a.worlds.iter().find(|e|e.slug==qa::SLUG).cloned().ok_or("Missing R stage")?;
        a.start_loading("Abrir R eco",PendingAction::Open(e));for _ in 0..5{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.base_seed!=qa::SEED{return Err(a.error_message.clone());}Ok(())
    };
    let open=|a:&mut App|{
        a.survival.inventory.selected=8;a.grabbed=true;
        let p=qa::ECHO_CHEST;let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.use_right(true);
        assert!(a.ui_open&&a.chest_open==Some(p));
    };
    reopen(&mut a)?;open(&mut a);
    let(layout,_)=a.chest_layout_for(false);
    let click=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(false);};
    let mut clicks=0;
    for i in 0..crate::storage::CHEST_SLOTS{
        if a.chests[&qa::ECHO_CHEST].slots[i].is_none(){continue;}
        click(&mut a,layout.chest[i]);assert!(a.cursor_stack.is_some_and(|s|s.item==qa::ECHO));
        let slot=a.survival.inventory.slots.iter().position(|s|s.is_none()).ok_or("No empty inventory slot")?;
        click(&mut a,layout.inventory[slot]);assert!(a.cursor_stack.is_none());clicks+=2;
    }
    a.close_ui();assert_eq!(a.survival.inventory.count_item(qa::ECHO),count);assert!(a.chests[&qa::ECHO_CHEST].is_empty());
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);reopen(&mut a)?;
    open(&mut a);assert!(a.chests[&qa::ECHO_CHEST].is_empty());assert_eq!(a.survival.inventory.count_item(qa::ECHO),count);
    a.close_ui();a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);reopen(&mut a)?;
    assert_eq!(a.survival.inventory.count_item(qa::ECHO),count);assert!(a.chests[&qa::ECHO_CHEST].is_empty());
    println!("RECOVERY_ECHO_REAL_CHEST_OK count={count} clicks={clicks} native_reopens=2 chest_empty=1 no_reroll=1 marginal_only=1");
    Ok(())
}

/// Ordinary-world death target proof runs in the actual standalone
/// executable, without activating the private R room or its item IDs.
#[cfg(feature="qa-recovery-death-native")]
pub fn recovery_native_death_process_proof()->Result<(),String>{
    use crate::{compass::{LastDeath,recovery_frame},item::ITEM_COMPASS};
    use std::fs;
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-recovery-native-death-process.txt");
    let expected=b"TECHCRAFT NATIVE DEATH TARGET DISPOSABLE PROCESS 1\n";
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)||fs::read(marker).ok().as_deref()!=Some(expected){return Err("Disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-recovery-death-audio.cfg"))));
    if !app.create_world_with_proof(&worlds,"Ordinary death target",197,GameMode::Survival,None)?{return Err(app.error_message.clone());}
    let entry=app.current_world.clone().ok_or("New world absent")?;
    let initial=fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    assert!(!initial.windows(4).any(|b|b==b"RCD1"));assert!(app.survival.last_death.is_none());
    let north=Vec3::new(0.,0.,-1.);
    app.eco=None;app.eco_texto=None;app.screen=ShellScreen::Playing;
    let p=Vec3::new(10.25,150.75,0.75);
    app.world.ensure_chunk(ChunkPos::from_world(10,0));
    app.player.pos=p;app.survival.health=0.;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_COMPASS,1));
    app.on_player_death();assert_eq!(app.screen,ShellScreen::Death);
    let first=LastDeath::new(Dimension::Overworld,IVec3::new(10,150,0));
    assert_eq!(app.survival.last_death,first);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_COMPASS).count(),1);
    assert_eq!(recovery_frame(first,Dimension::Overworld,Vec3::new(0.5,150.,0.5),north),Some(8));
    app.respawn_player();assert_eq!(app.survival.last_death,first);
    assert!(app.save_game());
    let first_bytes=fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(first_bytes.windows(4).filter(|b|*b==b"RCD1").count(),1);
    let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-recovery-death-audio.cfg"))));
    cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;cold.screen=ShellScreen::Playing;
    assert_eq!(cold.survival.last_death,first);assert_eq!(fs::read(&entry.save_path).map_err(|e|e.to_string())?,first_bytes);
    cold.swap_to_dimension(Dimension::Infernal);assert_eq!(cold.world.dimension,Dimension::Infernal);
    assert_eq!(recovery_frame(first,Dimension::Infernal,Vec3::ZERO,north),None);
    cold.world.ensure_chunk(ChunkPos::from_world(-21,0));
    cold.player.pos=Vec3::new(-20.25,150.5,0.75);cold.survival.health=0.;cold.on_player_death();
    let second=LastDeath::new(Dimension::Infernal,IVec3::new(-21,150,0));
    assert_eq!(cold.survival.last_death,second);assert_ne!(first,second);
    assert_eq!(recovery_frame(second,Dimension::Infernal,Vec3::new(0.5,150.,0.5),north),Some(24));
    cold.respawn_player();assert_eq!(cold.world.dimension,Dimension::Overworld);assert_eq!(cold.survival.last_death,second);
    assert_eq!(recovery_frame(second,Dimension::Overworld,Vec3::ZERO,north),None);assert!(cold.save_game());
    let raw=fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(raw.windows(4).filter(|b|*b==b"RCD1").count(),1);assert_eq!(save::game_from_bytes(&raw).map_err(|e|format!("{e:?}"))?.player.unwrap().survival.last_death,second);
    cold.load_save_from(&entry.save_path)?;assert_eq!(cold.survival.last_death,second);
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_DEATH_BEFORE"){fs::write(path,initial).map_err(|e|e.to_string())?;}
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_DEATH_AFTER"){fs::write(path,raw).map_err(|e|e.to_string())?;}
    println!("RECOVERY_NATIVE_DEATH_ACTUAL_OK deaths=2 respawn=2 dimension=2 reopen=2 signed_coordinate=1 compass_drop=1 no_death_legacy=1");
    Ok(())
}

#[cfg(feature="qa-recovery-native-items")]
pub fn recovery_native_items_process_proof()->Result<(),String>{
    use crate::{recovery_native as n,compass::LastDeath,item::ITEM_COMPASS};
    use std::fs;
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-recovery-native-items-process.txt");let expected=b"TECHCRAFT NATIVE RECOVERY ITEMS DISPOSABLE PROCESS 1\n";
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)||fs::read(marker).ok().as_deref()!=Some(expected){return Err("Disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-recovery-items-audio.cfg"))));
    if !a.create_world_with_proof(&worlds,"Ordinary recovery items",199,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("New world absent")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;
    a.world.ensure_chunk(ChunkPos::from_world(10,0));a.player.pos=Vec3::new(10.25,150.75,0.75);
    a.survival.health=0.;a.on_player_death();a.respawn_player();
    let death=LastDeath::new(Dimension::Overworld,IVec3::new(10,150,0));assert_eq!(a.survival.last_death,death);
    // Material acquisition is represented separately in the local table.
    // This disposable fixture supplies exactly eight genuine echo shards
    // and a compass; no pseudo disc fragments and no free output.
    a.open_ui(3,3);for i in 0..9{a.craft_grid.cells[i]=Some(ItemStack::new(&a.items,if i==4{ITEM_COMPASS}else{n::ECHO},1));}
    let (x0,y0,x1,y1)=inventory_layout(16./9.,3,3).output;a.mouse_ndc=((x0+x1)/2.,(y0+y1)/2.);
    a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.keys.clear();a.close_ui();
    assert_eq!(a.survival.inventory.count_item(n::COMPASS),1);assert!(a.craft_grid.cells.iter().all(Option::is_none));assert_eq!(a.survival.inventory.count_item(n::ECHO),0);
    let index=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==n::COMPASS)).unwrap();assert!(index<9);
    a.survival.inventory.selected=index;a.player.pos=Vec3::new(0.5,150.,0.5);a.player.yaw=0.;
    let slot=a.slot_view(a.held_stack());assert_eq!(slot.tile,8);assert_eq!(slot.name,Some(n::COMPASS_NAME));
    let(held,_)=a.viewmodel_vertices(16./9.,0.);assert!(held.iter().any(|v|v.tile==u32::from(n::compass_tile(8))));
    let mut off=Vec::new();a.push_secondary_viewmodel(&mut off,a.held_stack().unwrap(),[1.,1.]);assert!(off.iter().all(|v|v.tile==u32::from(n::compass_tile(8)))&&!off.is_empty());
    a.player.yaw=std::f32::consts::FRAC_PI_2;
    let reversed=a.slot_view(a.held_stack());assert_ne!(reversed.tile,8);a.player.yaw=0.;
    assert!(a.save_game());let raw=fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-recovery-items-audio.cfg"))));
    cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;cold.screen=ShellScreen::Playing;
    assert_eq!(cold.survival.last_death,death);assert_eq!(cold.survival.inventory.count_item(n::COMPASS),1);assert_eq!(cold.slot_view(cold.held_stack()).tile,8);
    cold.swap_to_dimension(Dimension::Infernal);
    assert_eq!(crate::compass::recovery_frame(death,cold.world.dimension,cold.player.pos,Vec3::new(0.,0.,-1.)),None);
    cold.survival.inventory.selected=index;cold.drop_selected(false);assert_eq!(cold.survival.inventory.count_item(n::COMPASS),0);
    assert!(cold.drops.iter().any(|d|d.stack.item==n::COMPASS));assert!(cold.save_game());
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_RECOVERY_ITEM_WITNESS"){fs::write(path,fs::read(&entry.save_path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;}
    println!("RECOVERY_NATIVE_ITEMS_ACTUAL_OK recipe=8+1 output=1 death_target=1 held=1 offhand=1 frame_turn=1 reopen=1 wrong_dim=1 native_drop=1");
    Ok(())
}

#[cfg(feature="qa-recovery-native-items")]
pub fn recovery_native_city_loot_process_proof()->Result<(),String>{
    use crate::{recovery_native as n,cidade_ancestral::ruinas,structures::activate_structures};
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-recovery-native-city-process.txt");let expected=b"TECHCRAFT NATIVE CITY ECHO DISPOSABLE PROCESS 1\n";
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)||std::fs::read(marker).ok().as_deref()!=Some(expected){return Err("Disposable proof marker required".into());}
    let worlds=root.join("mundos");if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-city-echo-audio.cfg"))));
    if !a.create_world_with_proof(&worlds,"Ordinary echo loot",7,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("New world absent")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;
    let c=ruinas::centro(7,0,0);
    for p in ruinas::baus(c){a.world.ensure_chunk(ChunkPos::from_world(p.x,p.z));assert!(a.world.cidade_qa_em(p));assert!(crate::block::is_chest(a.world.get_block(p)));}
    let data=crate::vanilla_data::global().ok_or("Authored local data missing")?;
    assert!(data.native_echo_catalog.is_some());assert!(data.chest_loot(crate::vanilla_loot::ChestLootKind::AncientCity).is_some());
    let n1=activate_structures(7,&a.world,&mut a.chests,&mut a.structures,&a.items,c.x as f32,c.z as f32);
    assert_eq!(n1,4);
    for p in ruinas::baus(c){let chest=&a.chests[&p];assert_eq!(chest.slots.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>(),2);
        assert!(chest.slots.iter().flatten().all(|s|s.item==n::ECHO));}
    // Ordinary generated chest delivery is one-shot, and its native
    // inventory survives cold save/open without re-rolling the table.
    assert_eq!(activate_structures(7,&a.world,&mut a.chests,&mut a.structures,&a.items,c.x as f32,c.z as f32),0);
    assert!(a.save_game());let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-city-echo-audio.cfg"))));
    cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    for p in ruinas::baus(c){cold.world.ensure_chunk(ChunkPos::from_world(p.x,p.z));assert!(cold.structures.delivered.contains(&p));
        assert_eq!(cold.chests[&p].slots.iter().flatten().filter(|s|s.item==n::ECHO).map(|s|u32::from(s.count)).sum::<u32>(),2);}
    assert_eq!(activate_structures(7,&cold.world,&mut cold.chests,&mut cold.structures,&cold.items,c.x as f32,c.z as f32),0);
    println!("RECOVERY_NATIVE_CITY_LOCAL_OK ordinary=1 actual_city=1 chests=4 echo=8 reopen=1 no_reroll=1 authored_loot=1");
    Ok(())
}

#[cfg(feature="qa-general77-stage")]
const FEEDBACK77_NAMES:[&str;10]=[
    "Ovos de geração - animais","Papagaio - domar e seguir","Jaguatirica - confianca e fuga",
    "Cavalo esqueleto - tempestade natural","Cavalo esqueleto - armadilha e cavaleiros","Slimes naturais",
    "Papagaio - geracao natural","Papagaio - poleiros e festa","Jaguatiricas - filhote e crescimento","Jaguatirica - geracao natural"
];
#[cfg(feature="qa-general77-stage")]
fn feedback77_root(worlds:&Path)->bool{
    let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    if !worlds.canonicalize().is_ok_and(|p|root.join(WORLDS_DIR).canonicalize().ok()==Some(p)){return false}
    let p=root.join("feedback77-bancada.cfg");let Ok(m)=p.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    m.file_type().is_file()&&std::fs::read(p).ok().as_deref()==Some(b"TECHCRAFT FEEDBACK 77 PENDING 1\n")
}
#[cfg(feature="qa-general77-stage")]
fn feedback77_order(worlds:&mut [WorldEntry]){
    // Stable order of only the intended preview rooms. Never delete,
    // hide or reorder an ordinary personal world list.
    worlds.sort_by_key(|e|FEEDBACK77_NAMES.iter().position(|&name|name==e.name).unwrap_or(usize::MAX));
}
#[cfg(all(test,feature="qa-general77-stage"))]
#[test]
fn feedback_worlds_priority_first_page_and_ordinary_kept(){
    let mut rows:Vec<_>=FEEDBACK77_NAMES.iter().rev().map(|&n|WorldEntry{name:n.into(),slug:crate::shell::sanitize_world_name(n),dir:PathBuf::new(),save_path:PathBuf::new(),seed:None,mode:None,size_bytes:0,modified_unix:None}).collect();
    rows.push(WorldEntry{name:"Pessoal".into(),slug:"pessoal".into(),dir:PathBuf::new(),save_path:PathBuf::new(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    feedback77_order(&mut rows);
    assert_eq!(rows[..10].iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),FEEDBACK77_NAMES);
    assert_eq!(rows[10].name,"Pessoal");assert_eq!(rows.len(),11);
    println!("FEEDBACK_WORLD_ORDER_OK pending10=10 priority_first6=6 no_hidden_personal=1");
}

#[cfg(all(test,feature="qa-general79-composite"))]
#[test]
fn general79_exact_package_visible_worlds_and_normal_row_open(){
    if std::env::var("G79_MENU_AUDIT_FIXTURE").as_deref()!=Ok("1"){return;}
    // The libtest runner is copied beside the actual extracted package
    // solely to obtain the unchanged normal launch-root identity. No
    // proof flags, no special room opener, no synthetic WorldEntries.
    let binding=crate::launch_root::select_process().expect("normal launch binding");
    assert_eq!(binding.mode(),"normal");
    assert_eq!(binding.root().canonicalize().unwrap(),std::env::current_dir().unwrap().canonicalize().unwrap());
    assert!(binding.root().join("versao-geral79.json").is_file());
    crate::launch_root::install_process_binding(&binding).unwrap();
    assert!(feedback77_root(Path::new(WORLDS_DIR)));
    let expected=[
        "Ovos de geração - animais","Papagaio - domar e seguir","Jaguatirica - confianca e fuga",
        "Cavalo esqueleto - tempestade natural","Cavalo esqueleto - armadilha e cavaleiros","Slimes naturais",
        "Papagaio - geracao natural","Papagaio - poleiros e festa","Jaguatiricas - filhote e crescimento","Jaguatirica - geracao natural"
    ];
    let disk=crate::shell::list_worlds(Path::new(WORLDS_DIR));assert_eq!(disk.len(),10);
    let before:Vec<_>=disk.iter().map(|e|(e.save_path.clone(),crate::updater::sha256_hex(&std::fs::read(&e.save_path).unwrap()))).collect();
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();
    assert_eq!(a.screen,ShellScreen::Title);assert_eq!(a.worlds.len(),10);assert!(a.current_world.is_none());
    assert_eq!(a.worlds.iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),expected);
    assert!(a.buttons_for(16./9.).iter().any(|b|b.id==ButtonId::Play&&b.enabled));
    assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Worlds);
    assert_eq!(a.worlds_scroll,0);assert_eq!(a.world_selected,0);
    assert_eq!(a.worlds.iter().skip(a.worlds_scroll).take(WORLD_ROWS_VISIBLE).map(|e|e.name.as_str()).collect::<Vec<_>>(),expected[..6]);
    assert_eq!(crate::shell::worlds_page_label(a.worlds_scroll,6,a.worlds.len()),"1-6 DE 10 - RODA/SETAS - ENTER ABRE");
    let first=a.shell_hud(16./9.);assert!(!first.is_empty());
    println!("G79_MENU_EXACT_FIRST_PAGE_OK total=10 visible=6 names={}",expected[..6].join(" | "));
    for _ in 0..9{a.shell_wheel(1);}
    assert_eq!(a.world_selected,9);assert_eq!(a.worlds_scroll,4);
    assert_eq!(a.worlds.iter().skip(a.worlds_scroll).take(WORLD_ROWS_VISIBLE).map(|e|e.name.as_str()).collect::<Vec<_>>(),expected[4..]);
    assert_eq!(crate::shell::worlds_page_label(a.worlds_scroll,6,a.worlds.len()),"5-10 DE 10 - RODA/SETAS - ENTER ABRE");
    let last=a.shell_hud(16./9.);assert!(!last.is_empty());
    println!("G79_MENU_EXACT_SCROLL_OK selected=9 last={} total=10",a.worlds[a.world_selected].name);
    for _ in 0..9{a.shell_wheel(-1);}
    assert_eq!(a.world_selected,0);assert_eq!(a.worlds_scroll,0);
    a.mouse_ndc=world_row_rects(16./9.)[0].center();assert!(!a.shell_click());
    assert_eq!(a.screen,ShellScreen::Loading);
    let pending=&a.loading.as_ref().expect("row activation pending").pending;
    assert!(matches!(pending,PendingAction::Open(e) if e.slug=="ovos-de-geracao-animais"&&e.name==expected[0]));
    for _ in 0..5{a.shell_after_draw();}
    for (p,sha) in &before{assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*sha,"save changed during open {:?}",p);}
    println!("G79_MENU_EXACT_OPEN_STATE screen={:?} error={} save_bytes_unchanged=10",a.screen,a.error_message);
    assert_eq!(a.screen,ShellScreen::Playing,"normal egg row rejected: {}",a.error_message);
    assert_eq!(a.current_world.as_ref().map(|e|e.slug.as_str()),Some("ovos-de-geracao-animais"));
    assert!(a.spawn_egg_active());assert_eq!(a.world.egg_spawner_clocks.len(),2);
    assert!(a.survival.inventory.slots[13].is_some_and(|s|s.item==crate::spawn_egg::PARROT));
    assert!(a.survival.inventory.slots[14].is_some_and(|s|s.item==crate::spawn_egg::OCELOT));
    assert!(a.survival.inventory.slots[15].is_some_and(|s|s.item==crate::spawn_egg::CREEPER));
    println!("G79_MENU_EXACT_NORMAL_ROW_OPEN_OK exact_title_and_slug=1 actual_handlers=1 pending_frame=5 native_two_cages=1 three_egg_stocks=3 save_bytes_unchanged=10");
    assert!(a.ocelot_natural_active());
    // Return to title retaining the actual old current entry, then open
    // a different visible row using the same button/click/pending path.
    a.goto(ShellScreen::Title);assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Worlds);
    a.mouse_ndc=world_row_rects(16./9.)[1].center();assert!(!a.shell_click());assert_eq!(a.world_selected,1);
    assert!(!a.shell_click());for _ in 0..5{a.shell_after_draw();}
    assert_eq!(a.screen,ShellScreen::Playing,"normal parrot row rejected: {}",a.error_message);
    let prior=a.current_world.as_ref().unwrap().save_path.clone();let prior_seed=a.base_seed;
    assert_eq!(a.current_world.as_ref().unwrap().name,expected[1]);assert!(!a.spawn_egg_active());
    a.goto(ShellScreen::Title);assert!(!a.shell_key(KeyCode::Enter));a.shell_wheel(-1);
    assert_eq!(a.world_selected,0);
    let path=a.worlds[0].save_path.clone();let marker=path.parent().unwrap().join("spawn-egg-cena.cfg");
    let held=marker.with_extension("audit-hold");assert!(!held.exists());
    struct RestoreMarker(PathBuf,PathBuf);
    impl Drop for RestoreMarker{fn drop(&mut self){std::fs::rename(&self.1,&self.0).expect("restore disposable scene marker");}}
    std::fs::rename(&marker,&held).unwrap();let restore=RestoreMarker(marker.clone(),held);
    a.mouse_ndc=world_row_rects(16./9.)[0].center();assert!(!a.shell_click());assert_eq!(a.screen,ShellScreen::Loading);
    for _ in 0..5{a.shell_after_draw();}
    assert_eq!(a.screen,ShellScreen::Error);assert_eq!(a.current_world.as_ref().unwrap().save_path,prior);assert_eq!(a.base_seed,prior_seed);
    assert!(a.spawn_egg_room.is_none());assert!(!a.spawn_egg_active());
    for (p,sha) in &before{assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*sha);}
    drop(restore);assert!(marker.is_file());
    assert!(!a.shell_key(KeyCode::Escape));assert_eq!(a.screen,ShellScreen::Worlds);
    a.mouse_ndc=world_row_rects(16./9.)[0].center();assert!(!a.shell_click());assert_eq!(a.screen,ShellScreen::Loading);
    for _ in 0..5{a.shell_after_draw();}
    assert_eq!(a.screen,ShellScreen::Playing,"ordinary retry after valid marker restoration rejected: {}",a.error_message);
    assert_eq!(a.current_world.as_ref().unwrap().save_path,path);assert!(a.spawn_egg_active());assert!(a.ocelot_natural_active());
    println!("G79_MENU_PENDING_RESTORE_OK prior_other_world=1 invalid_marker_refused=1 prior_entry_preserved=1 prior_seed_preserved=1 save_bytes_unchanged=10 restored_marker_retry=1");
    // Exercise the actual direct use after ordinary opening and cold
    // re-open it the same way in a fresh App. No proof loader sets the
    // current entry in advance; only open_world commits it.
    let seq=a.survival.use_counter;assert!(!a.survival.mode.is_creative());
    a.survival.inventory.slots.swap(5,14);a.survival.inventory.set_selected(5);
    let held_count=a.survival.inventory.held().unwrap().count;
    assert!(matches!(crate::spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),Ok(crate::spawn_egg_farm::Site::Block{..})));
    a.use_right(true);assert_eq!(a.survival.use_counter,seq+1);assert_eq!(a.survival.inventory.held().unwrap().count,held_count-1);
    let rows=crate::ocelot_record::snapshot(&a.mobs);assert_eq!(rows.len(),1);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    for (p,sha) in &before{if p!=&path{assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*sha,"unrelated save changed");}}
    let mut cold=Box::new(App::build(AudioEngine::silent_for_test));cold.init_shell();
    assert!(cold.current_world.is_none());assert!(!cold.shell_key(KeyCode::Enter));assert_eq!(cold.world_selected,0);
    cold.mouse_ndc=world_row_rects(16./9.)[0].center();assert!(!cold.shell_click());for _ in 0..5{cold.shell_after_draw();}
    assert_eq!(cold.screen,ShellScreen::Playing,"normal cold row rejected: {}",cold.error_message);
    assert_eq!(cold.current_world.as_ref().unwrap().save_path,path);assert!(cold.spawn_egg_active());assert!(cold.ocelot_natural_active());
    assert_eq!(crate::ocelot_record::snapshot(&cold.mobs),rows);assert_eq!(cold.survival.use_counter,seq+1);
    assert_eq!(cold.survival.inventory.held().unwrap().count,held_count-1);assert_eq!(cold.world.egg_spawner_clocks.len(),2);
    println!("G79_MENU_NORMAL_COLD_DIRECT_EGG_OK ordinary_initial_open=1 ordinary_retry=1 ordinary_cold_open=1 actual_direct_debit=1 exact_native_ocelot=1 no_duplicate=1 unrelated_saves_unchanged=9");
    drop(cold);
    // Independently cold-open every remaining delivered room using the
    // actual normal list and row handlers. No clocks are advanced: a
    // natural-spawn room proves the correct session, not a forced body.
    for n in 1..10{
        let mut route=Box::new(App::build(AudioEngine::silent_for_test));route.init_shell();
        assert!(route.current_world.is_none());assert!(!route.shell_key(KeyCode::Enter));assert_eq!(route.screen,ShellScreen::Worlds);
        assert_eq!(route.worlds.iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),expected);
        for _ in 0..n{route.shell_wheel(1);}
        assert_eq!(route.world_selected,n);let row=n-route.worlds_scroll;assert!(row<WORLD_ROWS_VISIBLE);
        let expected_seed=route.worlds[n].seed.expect("actual room meta seed");let slug=route.worlds[n].slug.clone();
        route.mouse_ndc=world_row_rects(16./9.)[row].center();assert!(!route.shell_click());
        assert_eq!(route.screen,ShellScreen::Loading);
        for _ in 0..5{route.shell_after_draw();}
        assert_eq!(route.screen,ShellScreen::Playing,"normal row {} rejected: {}",expected[n],route.error_message);
        assert_eq!(route.current_world.as_ref().unwrap().name,expected[n]);assert_eq!(route.current_world.as_ref().unwrap().slug,slug);assert_eq!(route.base_seed,expected_seed);
        match n{
            1=>{assert!(route.selected_parrot_scope());assert!(route.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            2=>{assert!(route.ocelot_session.is_some());assert!(route.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            3=>{assert!(route.skeleton_trap.is_some());assert!(route.skeleton_storm_active());}
            4=>{assert!(route.skeleton_trap.is_some());assert!(!route.skeleton_storm_active());}
            5=>assert!(route.feedback_slime_room),
            6=>assert!(route.parrot_natural_active()),
            7=>{assert!(route.parrot_wander_active());assert!(route.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            8=>{assert!(route.ocelot_breed_active());assert!(route.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            9=>assert!(route.ocelot_natural_active()),
            _=>unreachable!(),
        }
        println!("G79_MENU_EXACT_ROOM_OPEN_OK row={} name={} slug={} seed={} native_session=1",n+1,expected[n],slug,expected_seed);
    }
    for (p,sha) in &before{if p!=&path{assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*sha,"unrelated save changed");}}
    println!("G79_MENU_ALL_TEN_ORDINARY_OPEN_OK worlds=10 actual_visible_rows=10 native_session_each=1 natural_no_forced_birth=1 unrelated_saves_unchanged=9");
}

#[cfg(feature="qa-general80-equine-combined")]
const GENERAL80_NEW_NAMES:[&str;2]=["Ovos de geração - cavalo-esqueleto","Curral - crescimento dos filhotes"];
#[cfg(feature="qa-general80-equine-combined")]
fn general80_package_root(worlds:&Path)->bool{
    if !feedback77_root(worlds){return false}
    let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    let path=root.join("general80-pacote.cfg");
    let Ok(m)=path.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    m.file_type().is_file()&&std::fs::read(path).ok().as_deref()==Some(b"TECHCRAFT GENERAL80 FOCUS PACKAGE 1\n")
}
#[cfg(feature="qa-general80-equine-combined")]
fn general80_package_order(worlds:&mut [WorldEntry]){
    // Stable sort only: never hide, delete, or change personal world data.
    // R2 marker alone continues to select only its previous order.
    worlds.sort_by_key(|e|GENERAL80_NEW_NAMES.iter().position(|&n|n==e.name).unwrap_or(usize::MAX));
}
#[cfg(all(test,feature="qa-general80-equine-combined",feature="qa-common-juvenile-feed",feature="qa-mooshroom-egg-stew"))]
#[test]
fn general80_exact_package_ordinary_rows_and_native_cold(){
    if std::env::var("G80_MENU_AUDIT_FIXTURE").as_deref()!=Ok("1"){return;}
    mod livestock {use crate as jogo_voxel;include!("../../examples/qa_general80_livestock_stage.rs");}
    let binding=crate::launch_root::select_process().expect("normal launch binding");
    assert_eq!(binding.mode(),"normal");assert_eq!(binding.root().canonicalize().unwrap(),std::env::current_dir().unwrap().canonicalize().unwrap());
    assert!(binding.root().join("versao-geral80.json").is_file());
    crate::launch_root::install_process_binding(&binding).unwrap();
    assert!(general80_package_root(Path::new(WORLDS_DIR)));
    let expected:Vec<_>=GENERAL80_NEW_NAMES.into_iter().chain(FEEDBACK77_NAMES).collect();
    let disk=crate::shell::list_worlds(Path::new(WORLDS_DIR));assert_eq!(disk.len(),12);
    let before:Vec<_>=disk.iter().map(|e|(e.save_path.clone(),crate::updater::sha256_hex(&std::fs::read(&e.save_path).unwrap()))).collect();
    let check_untouched=|except:&[PathBuf]|for(p,h)in &before{if !except.contains(p){assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*h,"unrelated save changed");}};
    let open=|n:usize|{
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();
        assert_eq!(a.screen,ShellScreen::Title);assert!(a.current_world.is_none());
        assert_eq!(a.worlds.iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),expected);
        assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Worlds);
        assert_eq!(a.worlds_scroll,0);assert_eq!(a.world_selected,0);
        for _ in 0..n{a.shell_wheel(1);}
        assert_eq!(a.world_selected,n);let row=n-a.worlds_scroll;assert!(row<WORLD_ROWS_VISIBLE);
        let entry=a.worlds[n].clone();
        a.mouse_ndc=world_row_rects(16./9.)[row].center();assert!(!a.shell_click());
        assert_eq!(a.screen,ShellScreen::Loading);assert!(a.current_world.is_none());assert!(a.loading.is_some());
        for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"normal row {} rejected: {}",expected[n],a.error_message);
        let committed=a.current_world.as_ref().unwrap();assert_eq!(committed.name,entry.name);assert_eq!(committed.slug,entry.slug);assert_eq!(a.base_seed,entry.seed.unwrap());
        a
    };
    let mut menu=Box::new(App::build(AudioEngine::silent_for_test));menu.init_shell();assert!(!menu.shell_key(KeyCode::Enter));
    assert_eq!(menu.worlds.iter().take(6).map(|e|e.name.as_str()).collect::<Vec<_>>(),expected[..6]);
    assert_eq!(crate::shell::worlds_page_label(0,6,menu.worlds.len()),"1-6 DE 12 - RODA/SETAS - ENTER ABRE");assert!(!menu.shell_hud(16./9.).is_empty());
    for _ in 0..11{menu.shell_wheel(1);}
    assert_eq!((menu.world_selected,menu.worlds_scroll),(11,6));assert_eq!(menu.worlds[11].name,"Jaguatirica - geracao natural");
    assert_eq!(crate::shell::worlds_page_label(6,6,12),"7-12 DE 12 - RODA/SETAS - ENTER ABRE");assert!(!menu.shell_hud(16./9.).is_empty());drop(menu);
    println!("G80_MENU_EXACT_PAGE_OK total=12 first6=6 last_jaguatirica=1");
    for n in 0..12{
        let a=open(n);
        match n{
            0=>{assert!(a.equine_egg_active()&&!a.spawn_egg_active());assert!(a.horses.records().is_empty());assert_eq!(a.survival.inventory.held().unwrap().item,crate::spawn_egg::SKELETON_HORSE);}
            1=>{assert!(!a.equine_egg_active()&&!a.spawn_egg_active());assert_eq!(a.base_seed,livestock::SEED);assert_eq!(a.mobs.iter().filter(|m|m.farm_kept).count(),6);assert_eq!(a.mobs.iter().filter(|m|m.farm_kept&&m.is_juvenile()).count(),5);}
            2=>{assert!(a.spawn_egg_active()&&a.ocelot_natural_active());assert_eq!(a.world.egg_spawner_clocks.len(),2);assert!(!a.equine_egg_active());}
            3=>{assert!(a.selected_parrot_scope());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            4=>{assert!(a.ocelot_session.is_some());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            5=>{assert!(a.skeleton_trap.is_some());assert!(a.skeleton_storm_active());}
            6=>{assert!(a.skeleton_trap.is_some());assert!(!a.skeleton_storm_active());}
            7=>assert!(a.feedback_slime_room),
            8=>assert!(a.parrot_natural_active()),
            9=>{assert!(a.parrot_wander_active());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            10=>{assert!(a.ocelot_breed_active());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            11=>assert!(a.ocelot_natural_active()),_=>unreachable!(),
        }
        println!("G80_MENU_ROOM_OPEN_OK row={} name={} correct_seed_scope=1",n+1,expected[n]);
    }
    check_untouched(&[]);
    let mut horse=open(0);let horse_path=horse.current_world.as_ref().unwrap().save_path.clone();let seq=horse.survival.use_counter;
    assert!(!horse.survival.mode.is_creative());let count=horse.survival.inventory.held().unwrap().count;
    horse.use_right(true);assert_eq!(horse.survival.use_counter,seq+1);assert_eq!(horse.survival.inventory.held().unwrap().count,count-1);
    let bodies=horse.horses.records().to_vec();assert_eq!(bodies.len(),1);assert_eq!(horse.horses.equine(bodies[0].id).unwrap().species(),crate::equine_cargo::Species::Skeleton);
    assert!(horse.save_game(),"{}",horse.error_message);drop(horse);let horse=open(0);assert_eq!(horse.horses.records(),bodies);assert_eq!(horse.survival.use_counter,seq+1);assert_eq!(horse.survival.inventory.held().unwrap().count,count-1);drop(horse);
    check_untouched(&[horse_path.clone()]);
    println!("G80_MENU_EQUINE_COLD_OK actual_ground_click=1 survival_debit=1 cold_body=1 no_replay=1");
    let mut a=open(1);let livestock_path=a.current_world.as_ref().unwrap().save_path.clone();a.eco=None;
    let ix=|a:&App,id|a.mobs.iter().position(|m|m.id==id).unwrap();
    let aim=|a:&mut App,id|{let b=a.mobs[ix(a,id)];let p=b.pos;a.player=Player::new(Vec3::new(p.x,p.y,8.));let d=p+Vec3::new(0.,(b.aabb().max.y-b.aabb().min.y)*0.5,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let remaining=|a:&App,id|match crate::breeding::age(&a.mobs[ix(a,id)],a.farm_clock){crate::breeding::AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>panic!("juvenile expected")};
    for (id,slot) in [(livestock::SHEEP,0),(livestock::PIG,1),(livestock::CHICKEN,2),(livestock::COW,0),(livestock::RED,0)]{
        assert_eq!(remaining(&a,id),1200);aim(&mut a,id);a.survival.inventory.set_selected(slot);let count=a.held_stack().unwrap().count;a.use_right(true);assert_eq!(remaining(&a,id),1080);assert_eq!(a.held_stack().unwrap().count,count-1);
    }
    aim(&mut a,livestock::BROWN);a.survival.inventory.set_selected(3);a.use_right(true);
    let stew=a.mobs[ix(&a,livestock::BROWN)].mooshroom_stew.unwrap();assert_eq!(crate::vela_corda::stew_effect(stew).unwrap().0,crate::alchemy::EffectKind::Regeneration);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open(1);
    for id in [livestock::SHEEP,livestock::PIG,livestock::CHICKEN,livestock::COW,livestock::RED]{assert_eq!(remaining(&a,id),1080);}
    assert_eq!(a.mobs[ix(&a,livestock::BROWN)].mooshroom_stew,Some(stew));aim(&mut a,livestock::BROWN);a.survival.inventory.set_selected(4);a.use_right(true);assert_eq!(a.survival.inventory.count_item(stew),1);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_MUSHROOM_STEW),1);drop(a);
    check_untouched(&[horse_path,livestock_path]);
    println!("G80_MENU_LIVESTOCK_COLD_OK juvenile_actual_rays=5 cold_identity=5 stew_cold=1 actual_bowls=2");
    println!("G80_MENU_ALL_TWELVE_ORDINARY_OPEN_OK worlds=12 actual_rows=12 native_session_each=1 unrelated_saves_unchanged=10");
}


#[cfg(feature="qa-general81-ordinary-composite")]
const GENERAL81_PRIORITY:[&str;13]=[
    "Cavalos - sela e equipamentos","Ovos de geração - animais","Ovos de geração - cavalo-esqueleto","Curral - crescimento dos filhotes",
    "Papagaio - domar e seguir","Jaguatirica - confianca e fuga",
    "Cavalo esqueleto - tempestade natural","Cavalo esqueleto - armadilha e cavaleiros","Slimes naturais",
    "Papagaio - geracao natural","Papagaio - poleiros e festa","Jaguatiricas - filhote e crescimento","Jaguatirica - geracao natural"
];
#[cfg(feature="qa-general81-ordinary-composite")]
fn general81_package_root(worlds:&Path)->bool{
    let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    if !worlds.canonicalize().is_ok_and(|p|root.join(WORLDS_DIR).canonicalize().ok()==Some(p)){return false}
    let p=root.join("general81-pacote.cfg");let Ok(m)=p.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    m.file_type().is_file()&&std::fs::read(p).ok().as_deref()==Some(b"TECHCRAFT GENERAL81 FOCUS PACKAGE 1\n")
}
#[cfg(feature="qa-general81-ordinary-composite")]
fn general81_package_order(worlds:&mut[WorldEntry]){
    // Stable priority only on the explicit disposable package root.
    // No deletions, hidden entries, scope expansion or ordinary list changes.
    worlds.sort_by_key(|e|GENERAL81_PRIORITY.iter().position(|&n|n==e.name).unwrap_or(usize::MAX));
}
#[cfg(all(feature="qa-general82-package",feature="qa-general81-ordinary-composite"))]
const GENERAL82_PRIORITY:[&str;14]=[
    "Shulker - cor e concha","Papagaio - domar e seguir","Papagaio - poleiros e festa",
    "Cavalos - sela e equipamentos","Ovos de geração - animais","Ovos de geração - cavalo-esqueleto","Curral - crescimento dos filhotes",
    "Jaguatirica - confianca e fuga","Cavalo esqueleto - tempestade natural","Cavalo esqueleto - armadilha e cavaleiros",
    "Slimes naturais","Papagaio - geracao natural","Jaguatiricas - filhote e crescimento","Jaguatirica - geracao natural"
];
#[cfg(all(feature="qa-general82-package",feature="qa-general81-ordinary-composite"))]
pub(super) fn general82_package_root(worlds:&Path)->bool{
    let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    if !worlds.canonicalize().is_ok_and(|p|root.join(WORLDS_DIR).canonicalize().ok()==Some(p)){return false}
    let p=root.join("general82-pacote.cfg");let Ok(m)=p.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    m.file_type().is_file()&&std::fs::read(p).ok().as_deref()==Some(b"TECHCRAFT GENERAL82 FOCUS PACKAGE 1\n")
}
#[cfg(all(feature="qa-general82-package",feature="qa-general81-ordinary-composite"))]
fn general82_package_order(worlds:&mut[WorldEntry]){
    worlds.sort_by_key(|e|GENERAL82_PRIORITY.iter().position(|&n|n==e.name).unwrap_or(usize::MAX));
}
#[cfg(all(test,feature="qa-general81-ordinary-composite"))]
#[test]
fn g81_package_order_keeps_personal_and_legacy(){
    let mut rows:Vec<_>=GENERAL81_PRIORITY.iter().rev().map(|&n|WorldEntry{name:n.into(),slug:crate::shell::sanitize_world_name(n),dir:PathBuf::new(),save_path:PathBuf::new(),seed:None,mode:None,size_bytes:0,modified_unix:None}).collect();
    rows.push(WorldEntry{name:"Pessoal".into(),slug:"pessoal".into(),dir:PathBuf::new(),save_path:PathBuf::new(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    general81_package_order(&mut rows);
    assert_eq!(rows[..13].iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),GENERAL81_PRIORITY);
    assert_eq!(rows[13].name,"Pessoal");assert_eq!(rows.len(),14);
    println!("G81_PACKAGE_PRIORITY_OK priority=13 personal_kept=1");
}

#[cfg(all(test,feature="qa-general81-ordinary-composite"))]
#[test]
fn general81_exact_package_ordinary_rows_and_native_cold(){
    if std::env::var("G81_MENU_AUDIT_FIXTURE").as_deref()!=Ok("1"){return;}
    mod livestock {use crate as jogo_voxel;include!("../../examples/qa_general80_livestock_stage.rs");}
    let binding=crate::launch_root::select_process().expect("normal launch binding");
    assert_eq!(binding.mode(),"normal");assert_eq!(binding.root().canonicalize().unwrap(),std::env::current_dir().unwrap().canonicalize().unwrap());
    assert!(binding.root().join("versao-geral81.json").is_file());
    crate::launch_root::install_process_binding(&binding).unwrap();
    assert!(general81_package_root(Path::new(WORLDS_DIR)));
    let expected:Vec<_>=GENERAL81_PRIORITY.to_vec();
    let disk=crate::shell::list_worlds(Path::new(WORLDS_DIR));assert_eq!(disk.len(),13);
    let before:Vec<_>=disk.iter().map(|e|(e.save_path.clone(),crate::updater::sha256_hex(&std::fs::read(&e.save_path).unwrap()))).collect();
    let check_untouched=|except:&[PathBuf]|for(p,h)in &before{if !except.contains(p){assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*h,"unrelated save changed");}};
    let open=|n:usize|{
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();
        assert_eq!(a.screen,ShellScreen::Title);assert!(a.current_world.is_none());
        assert_eq!(a.worlds.iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),expected);
        assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Worlds);
        assert_eq!(a.worlds_scroll,0);assert_eq!(a.world_selected,0);
        for _ in 0..n{a.shell_wheel(1);}
        assert_eq!(a.world_selected,n);let row=n-a.worlds_scroll;assert!(row<WORLD_ROWS_VISIBLE);
        let entry=a.worlds[n].clone();
        a.mouse_ndc=world_row_rects(16./9.)[row].center();assert!(!a.shell_click());
        assert_eq!(a.screen,ShellScreen::Loading);assert!(a.current_world.is_none());assert!(a.loading.is_some());
        for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"normal row {} rejected: {}",expected[n],a.error_message);
        let committed=a.current_world.as_ref().unwrap();assert_eq!(committed.name,entry.name);assert_eq!(committed.slug,entry.slug);assert_eq!(a.base_seed,entry.seed.unwrap());
        a
    };
    let mut menu=Box::new(App::build(AudioEngine::silent_for_test));menu.init_shell();assert!(!menu.shell_key(KeyCode::Enter));
    assert_eq!(menu.worlds.iter().take(6).map(|e|e.name.as_str()).collect::<Vec<_>>(),expected[..6]);
    assert_eq!(crate::shell::worlds_page_label(0,6,menu.worlds.len()),"1-6 DE 13 - RODA/SETAS - ENTER ABRE");assert!(!menu.shell_hud(16./9.).is_empty());
    for _ in 0..12{menu.shell_wheel(1);}
    assert_eq!((menu.world_selected,menu.worlds_scroll),(12,7));assert_eq!(menu.worlds[12].name,"Jaguatirica - geracao natural");
    assert_eq!(crate::shell::worlds_page_label(7,6,13),"8-13 DE 13 - RODA/SETAS - ENTER ABRE");assert!(!menu.shell_hud(16./9.).is_empty());drop(menu);
    println!("G81_MENU_EXACT_PAGE_OK total=13 first6=6 last_jaguatirica=1");
    for n in 0..13{
        let a=open(n);
        match n{
            0=>{assert!(a.ordinary_armadillo_world());assert!(!a.equine_egg_active()&&!a.spawn_egg_active());assert_eq!(a.base_seed,207);assert!(a.horses.native_record(901).is_some()&&a.horses.native_record(903).is_some());assert!(a.ordinary_native_horse_shift_scope(901));}
            1=>{assert!(a.spawn_egg_active()&&a.ocelot_natural_active());assert_eq!(a.world.egg_spawner_clocks.len(),2);assert!(!a.equine_egg_active());
                for (slot,item) in [(16,crate::spawn_egg::PIG),(17,crate::spawn_egg::SHEEP),(18,crate::spawn_egg::CHICKEN),(19,crate::spawn_egg::COW),(20,crate::item::ITEM_CARROT),(21,crate::item::ITEM_WHEAT),(22,crate::item::ITEM_SEEDS),(23,crate::item::ITEM_WHEAT),(24,crate::item::ITEM_WHEAT)]{assert_eq!(a.survival.inventory.slots[slot].unwrap().item,item);}}
            2=>{assert!(a.equine_egg_active()&&!a.spawn_egg_active());assert!(a.horses.records().is_empty());assert_eq!(a.survival.inventory.held().unwrap().item,crate::spawn_egg::SKELETON_HORSE);}
            3=>{assert!(!a.equine_egg_active()&&!a.spawn_egg_active());assert_eq!(a.base_seed,livestock::SEED);assert_eq!(a.mobs.iter().filter(|m|m.farm_kept).count(),6);assert_eq!(a.mobs.iter().filter(|m|m.farm_kept&&m.is_juvenile()).count(),5);}
            4=>{assert!(a.selected_parrot_scope());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            5=>{assert!(a.ocelot_session.is_some());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            6=>{assert!(a.skeleton_trap.is_some());assert!(a.skeleton_storm_active());}
            7=>{assert!(a.skeleton_trap.is_some());assert!(!a.skeleton_storm_active());}
            8=>assert!(a.feedback_slime_room),
            9=>assert!(a.parrot_natural_active()),
            10=>{assert!(a.parrot_wander_active());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            11=>{assert!(a.ocelot_breed_active());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            12=>assert!(a.ocelot_natural_active()),_=>unreachable!(),
        }
        println!("G81_MENU_ROOM_OPEN_OK row={} name={} correct_seed_scope=1",n+1,expected[n]);
    }
    check_untouched(&[]);
    let mut horse=open(2);let horse_path=horse.current_world.as_ref().unwrap().save_path.clone();let seq=horse.survival.use_counter;
    assert!(!horse.survival.mode.is_creative());let count=horse.survival.inventory.held().unwrap().count;
    horse.use_right(true);assert_eq!(horse.survival.use_counter,seq+1);assert_eq!(horse.survival.inventory.held().unwrap().count,count-1);
    let bodies=horse.horses.records().to_vec();assert_eq!(bodies.len(),1);assert_eq!(horse.horses.equine(bodies[0].id).unwrap().species(),crate::equine_cargo::Species::Skeleton);
    assert!(horse.save_game(),"{}",horse.error_message);drop(horse);let horse=open(2);assert_eq!(horse.horses.records(),bodies);assert_eq!(horse.survival.use_counter,seq+1);assert_eq!(horse.survival.inventory.held().unwrap().count,count-1);drop(horse);
    check_untouched(&[horse_path.clone()]);
    println!("G81_MENU_EQUINE_COLD_OK actual_ground_click=1 survival_debit=1 cold_body=1 no_replay=1");
    let mut a=open(3);let livestock_path=a.current_world.as_ref().unwrap().save_path.clone();assert!(a.eco.is_none());
    let ix=|a:&App,id|a.mobs.iter().position(|m|m.id==id).unwrap();
    let aim=|a:&mut App,id|{let b=a.mobs[ix(a,id)];let p=b.pos;a.player=Player::new(Vec3::new(p.x,p.y,8.));let d=p+Vec3::new(0.,(b.aabb().max.y-b.aabb().min.y)*0.5,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let remaining=|a:&App,id|match crate::breeding::age(&a.mobs[ix(a,id)],a.farm_clock){crate::breeding::AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>panic!("juvenile expected")};
    for (id,slot) in [(livestock::SHEEP,0),(livestock::PIG,1),(livestock::CHICKEN,2),(livestock::COW,0),(livestock::RED,0)]{
        assert_eq!(remaining(&a,id),1200);aim(&mut a,id);a.survival.inventory.set_selected(slot);let count=a.held_stack().unwrap().count;a.use_right(true);assert_eq!(remaining(&a,id),1080);assert_eq!(a.held_stack().unwrap().count,count-1);
    }
    aim(&mut a,livestock::BROWN);a.survival.inventory.set_selected(3);a.use_right(true);
    let stew=a.mobs[ix(&a,livestock::BROWN)].mooshroom_stew.unwrap();assert_eq!(crate::vela_corda::stew_effect(stew).unwrap().0,crate::alchemy::EffectKind::Regeneration);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open(3);
    for id in [livestock::SHEEP,livestock::PIG,livestock::CHICKEN,livestock::COW,livestock::RED]{assert_eq!(remaining(&a,id),1080);}
    assert_eq!(a.mobs[ix(&a,livestock::BROWN)].mooshroom_stew,Some(stew));aim(&mut a,livestock::BROWN);a.survival.inventory.set_selected(4);a.use_right(true);assert_eq!(a.survival.inventory.count_item(stew),1);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_MUSHROOM_STEW),1);drop(a);
    check_untouched(&[horse_path,livestock_path]);
    println!("G81_MENU_LIVESTOCK_COLD_OK juvenile_actual_rays=5 cold_identity=5 stew_cold=1 actual_bowls=2");
    println!("G81_MENU_ALL_THIRTEEN_ORDINARY_OPEN_OK worlds=13 actual_rows=13 native_session_each=1 unrelated_saves_unchanged=11");
}

#[cfg(all(test,feature="qa-general82-package",feature="qa-general81-ordinary-composite",feature="visual-shulker-astra"))]
#[test]
fn general82_exact_package_ordinary_rows_and_native_cold(){
    if std::env::var("G82_MENU_AUDIT_FIXTURE").as_deref()!=Ok("1"){return;}
    mod livestock {use crate as jogo_voxel;include!("../../examples/qa_general80_livestock_stage.rs");}
    let binding=crate::launch_root::select_process().expect("normal launch binding");
    assert_eq!(binding.mode(),"normal");assert_eq!(binding.root().canonicalize().unwrap(),std::env::current_dir().unwrap().canonicalize().unwrap());
    assert!(binding.root().join("versao-geral82.json").is_file());
    crate::launch_root::install_process_binding(&binding).unwrap();
    assert!(general82_package_root(Path::new(WORLDS_DIR)));
    let manifest=crate::vanilla_data::parse_json(&std::fs::read(binding.root().join("versao-geral82.json")).unwrap()).unwrap();
    let slugs:Vec<_>=manifest.get("normal_worlds").unwrap().as_arr().unwrap().iter().map(|v|v.as_str().unwrap().to_owned()).collect();
    let expected:Vec<_>=GENERAL82_PRIORITY.iter().copied().filter(|&n|slugs.contains(&crate::shell::sanitize_world_name(n))).collect();
    assert_eq!(expected.iter().map(|&n|crate::shell::sanitize_world_name(n)).collect::<Vec<_>>(),slugs);
    assert!(expected.len()>=3&&expected[..3]==GENERAL82_PRIORITY[..3]);
    let disk=crate::shell::list_worlds(Path::new(WORLDS_DIR));assert_eq!(disk.len(),expected.len());
    let before:Vec<_>=disk.iter().map(|e|(e.save_path.clone(),crate::updater::sha256_hex(&std::fs::read(&e.save_path).unwrap()))).collect();
    let check_untouched=|except:&[PathBuf]|for(p,h)in &before{if !except.contains(p){assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*h,"unrelated save changed");}};
    let open=|n:usize|{
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();
        assert_eq!(a.screen,ShellScreen::Title);assert!(a.current_world.is_none());
        assert_eq!(a.worlds.iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),expected);
        assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Worlds);
        assert_eq!(a.worlds_scroll,0);assert_eq!(a.world_selected,0);
        for _ in 0..n{a.shell_wheel(1);}
        assert_eq!(a.world_selected,n);let row=n-a.worlds_scroll;assert!(row<WORLD_ROWS_VISIBLE);
        let entry=a.worlds[n].clone();
        a.mouse_ndc=world_row_rects(16./9.)[row].center();assert!(!a.shell_click());
        assert_eq!(a.screen,ShellScreen::Loading);assert!(a.current_world.is_none());assert!(a.loading.is_some());
        for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"normal row {} rejected: {}",expected[n],a.error_message);
        let committed=a.current_world.as_ref().unwrap();assert_eq!(committed.name,entry.name);assert_eq!(committed.slug,entry.slug);assert_eq!(a.base_seed,entry.seed.unwrap());
        a
    };
    let mut menu=Box::new(App::build(AudioEngine::silent_for_test));menu.init_shell();assert!(!menu.shell_key(KeyCode::Enter));
    let take=expected.len().min(WORLD_ROWS_VISIBLE);
    assert_eq!(menu.worlds.iter().take(take).map(|e|e.name.as_str()).collect::<Vec<_>>(),expected[..take]);
    assert!(!menu.shell_hud(16./9.).is_empty());
    for _ in 1..expected.len(){menu.shell_wheel(1);}
    let last=expected.len()-1;assert_eq!(menu.world_selected,last);
    assert!(last-menu.worlds_scroll<WORLD_ROWS_VISIBLE);assert_eq!(menu.worlds[last].name,expected[last]);drop(menu);
    println!("G82_MENU_EXACT_PAGE_OK total={} first={} last={}",expected.len(),take,expected[last]);
    for n in 0..expected.len(){
        let a=open(n);
        match expected[n]{
            "Shulker - cor e concha"=>{assert_eq!(a.world.dimension,Dimension::Final);assert_eq!(a.endgame.shulkers.guards.len(),1);assert_eq!(a.endgame.shulkers.guards[0].health,30.);assert_eq!(a.endgame.shulkers.guards[0].tint,10);assert!(a.endgame.shulkers.extensions().is_empty());assert_eq!(a.held_stack().unwrap().count,2);},
            "Cavalos - sela e equipamentos"=>{assert!(a.ordinary_armadillo_world());assert!(!a.equine_egg_active()&&!a.spawn_egg_active());assert_eq!(a.base_seed,207);assert!(a.horses.native_record(901).is_some()&&a.horses.native_record(903).is_some());assert!(a.ordinary_native_horse_shift_scope(901));}
            "Ovos de geração - animais"=>{assert!(a.spawn_egg_active()&&a.ocelot_natural_active());assert_eq!(a.world.egg_spawner_clocks.len(),2);assert!(!a.equine_egg_active());
                for (slot,item) in [(16,crate::spawn_egg::PIG),(17,crate::spawn_egg::SHEEP),(18,crate::spawn_egg::CHICKEN),(19,crate::spawn_egg::COW),(20,crate::item::ITEM_CARROT),(21,crate::item::ITEM_WHEAT),(22,crate::item::ITEM_SEEDS),(23,crate::item::ITEM_WHEAT),(24,crate::item::ITEM_WHEAT)]{assert_eq!(a.survival.inventory.slots[slot].unwrap().item,item);}}
            "Ovos de geração - cavalo-esqueleto"=>{assert!(a.equine_egg_active()&&!a.spawn_egg_active());assert!(a.horses.records().is_empty());assert_eq!(a.survival.inventory.held().unwrap().item,crate::spawn_egg::SKELETON_HORSE);}
            "Curral - crescimento dos filhotes"=>{assert!(!a.equine_egg_active()&&!a.spawn_egg_active());assert_eq!(a.base_seed,livestock::SEED);assert_eq!(a.mobs.iter().filter(|m|m.farm_kept).count(),6);assert_eq!(a.mobs.iter().filter(|m|m.farm_kept&&m.is_juvenile()).count(),5);}
            "Papagaio - domar e seguir"=>{assert!(a.selected_parrot_scope());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            "Jaguatirica - confianca e fuga"=>{assert!(a.ocelot_session.is_some());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            "Cavalo esqueleto - tempestade natural"=>{assert!(a.skeleton_trap.is_some());assert!(a.skeleton_storm_active());}
            "Cavalo esqueleto - armadilha e cavaleiros"=>{assert!(a.skeleton_trap.is_some());assert!(!a.skeleton_storm_active());}
            "Slimes naturais"=>assert!(a.feedback_slime_room),
            "Papagaio - geracao natural"=>assert!(a.parrot_natural_active()),
            "Papagaio - poleiros e festa"=>{assert!(a.parrot_wander_active());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Parrot));}
            "Jaguatiricas - filhote e crescimento"=>{assert!(a.ocelot_breed_active());assert!(a.mobs.iter().any(|m|m.kind==MobKind::Ocelot));}
            "Jaguatirica - geracao natural"=>assert!(a.ocelot_natural_active()),_=>unreachable!(),
        }
        println!("G82_MENU_ROOM_OPEN_OK row={} name={} correct_seed_scope=1",n+1,expected[n]);
    }

    check_untouched(&[]);
    // Initial Geodo fixture is untouched by staging. Replay actual ray/cold on this disposable extracted copy.
    let mut g=open(0);let path=g.current_world.as_ref().unwrap().save_path.clone();
    let marker=g.endgame.shulkers.guards[0].pos;let owner=g.endgame.shulkers.records().next().unwrap();
    let cyan=crate::dye_palette::DyeColor::Cyan;let red=crate::dye_palette::DyeColor::Red;
    g.use_right(true);assert_eq!(g.endgame.shulkers.guards[0].tint,cyan as u8);assert_eq!(g.held_stack().unwrap().count,1);
    g.use_right(true);assert_eq!(g.held_stack().unwrap().count,1);
    g.survival.inventory.set_selected(1);
    let wall=IVec3::new(8,160,7);let above=wall+IVec3::new(0,1,0);
    g.world.set_block_quiet(wall,crate::block::PURPUR_BLOCK);g.world.set_block_quiet(above,crate::block::PURPUR_BLOCK);
    g.use_right(true);assert_eq!(g.held_stack().unwrap().count,2);assert_eq!(g.endgame.shulkers.guards[0].tint,cyan as u8);
    g.world.set_block_quiet(wall,crate::block::AIR);g.world.set_block_quiet(above,crate::block::AIR);
    g.toggle_mode();assert!(g.survival.mode.is_creative());g.use_right(true);assert_eq!(g.held_stack().unwrap().count,2);assert_eq!(g.endgame.shulkers.guards[0].tint,red as u8);
    g.toggle_mode();assert!(!g.survival.mode.is_creative());
    let target=g.player.aabb();g.endgame.shulkers.advance(&g.world,Some(target),0.1);
    assert!(!g.endgame.shulkers.guards[0].is_closed());let eye=g.player.eye();let aim=(g.endgame.shulkers.guards[0].center()-eye).normalized();
    assert!(g.attack_shulker(eye,aim));assert_ne!(g.endgame.shulkers.guards[0].pos,marker);
    let row=g.endgame.shulkers.records().next().unwrap();assert_eq!((row.marker,row.dy,row.side),(owner.marker,owner.dy,owner.side));assert!(row.health<owner.health);
    let ext=g.endgame.shulkers.extensions();assert_eq!(ext.len(),1);
    g.set_grab(false);g.goto(ShellScreen::Paused);
    let buttons=crate::shell::pause_buttons(16./9.);let button=buttons.iter().find(|b|b.id==crate::shell::ButtonId::SaveAndTitle&&b.enabled).unwrap();
    g.mouse_ndc=button.rect.center();assert!(!g.shell_click());assert_eq!(g.screen,ShellScreen::Title,"{}",g.error_message);drop(g);
    let cold=open(0);assert_eq!(cold.endgame.shulkers.records().collect::<Vec<_>>(),[row]);assert_eq!(cold.endgame.shulkers.extensions(),ext);
    assert_eq!(cold.survival.inventory.slots[0].unwrap().count,1);assert_eq!(cold.survival.inventory.slots[1].unwrap().count,2);drop(cold);
    check_untouched(&[path.clone()]);
    println!("G82_EXTRACTED_GEODO_COLD_OK actual_menu=2 dye_once=1 same_obstruction_refused=2 creative_keeps=1 actual_relocation=1 native_owner_unchanged=1 SHK2=1");
    let mut changed=vec![path];
    if let Some(n)=expected.iter().position(|&n|n=="Ovos de geração - cavalo-esqueleto"){
    let mut horse=open(n);let horse_path=horse.current_world.as_ref().unwrap().save_path.clone();let seq=horse.survival.use_counter;
    assert!(!horse.survival.mode.is_creative());let count=horse.survival.inventory.held().unwrap().count;
    horse.use_right(true);assert_eq!(horse.survival.use_counter,seq+1);assert_eq!(horse.survival.inventory.held().unwrap().count,count-1);
    let bodies=horse.horses.records().to_vec();assert_eq!(bodies.len(),1);assert_eq!(horse.horses.equine(bodies[0].id).unwrap().species(),crate::equine_cargo::Species::Skeleton);
    assert!(horse.save_game(),"{}",horse.error_message);drop(horse);let horse=open(n);assert_eq!(horse.horses.records(),bodies);assert_eq!(horse.survival.use_counter,seq+1);assert_eq!(horse.survival.inventory.held().unwrap().count,count-1);drop(horse);
    changed.push(horse_path);check_untouched(&changed);
    println!("G82_MENU_EQUINE_COLD_OK actual_ground_click=1 survival_debit=1 cold_body=1 no_replay=1");

    }
    if let Some(n)=expected.iter().position(|&n|n=="Curral - crescimento dos filhotes"){
    let mut a=open(n);let livestock_path=a.current_world.as_ref().unwrap().save_path.clone();assert!(a.eco.is_none());
    let ix=|a:&App,id|a.mobs.iter().position(|m|m.id==id).unwrap();
    let aim=|a:&mut App,id|{let b=a.mobs[ix(a,id)];let p=b.pos;a.player=Player::new(Vec3::new(p.x,p.y,8.));let d=p+Vec3::new(0.,(b.aabb().max.y-b.aabb().min.y)*0.5,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let remaining=|a:&App,id|match crate::breeding::age(&a.mobs[ix(a,id)],a.farm_clock){crate::breeding::AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>panic!("juvenile expected")};
    for (id,slot) in [(livestock::SHEEP,0),(livestock::PIG,1),(livestock::CHICKEN,2),(livestock::COW,0),(livestock::RED,0)]{
        assert_eq!(remaining(&a,id),1200);aim(&mut a,id);a.survival.inventory.set_selected(slot);let count=a.held_stack().unwrap().count;a.use_right(true);assert_eq!(remaining(&a,id),1080);assert_eq!(a.held_stack().unwrap().count,count-1);
    }
    aim(&mut a,livestock::BROWN);a.survival.inventory.set_selected(3);a.use_right(true);
    let stew=a.mobs[ix(&a,livestock::BROWN)].mooshroom_stew.unwrap();assert_eq!(crate::vela_corda::stew_effect(stew).unwrap().0,crate::alchemy::EffectKind::Regeneration);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open(n);
    for id in [livestock::SHEEP,livestock::PIG,livestock::CHICKEN,livestock::COW,livestock::RED]{assert_eq!(remaining(&a,id),1080);}
    assert_eq!(a.mobs[ix(&a,livestock::BROWN)].mooshroom_stew,Some(stew));aim(&mut a,livestock::BROWN);a.survival.inventory.set_selected(4);a.use_right(true);assert_eq!(a.survival.inventory.count_item(stew),1);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_MUSHROOM_STEW),1);drop(a);
    changed.push(livestock_path);check_untouched(&changed);
    println!("G82_MENU_LIVESTOCK_COLD_OK juvenile_actual_rays=5 cold_identity=5 stew_cold=1 actual_bowls=2");

    }
    println!("G82_MENU_ALL_ORDINARY_OPEN_OK worlds={} exact_visible_rows=1 no_old_entries=1",expected.len());
}

#[cfg(all(test,feature="qa-general82-package",feature="qa-general81-ordinary-composite",feature="visual-shulker-astra"))]
#[test]
fn general82_extracted_three_egg_read_only() {
    let Ok(species)=std::env::var("G82_EGG_READ_SPECIES") else{return};
    let spent=match std::env::var("G82_EGG_READ_STATE").as_deref(){Ok("pristine")=>false,Ok("spent")=>true,_=>panic!("read state")};
    let (kind,egg,slot)=match species.as_str(){
        "parrot"=>(MobKind::Parrot,crate::spawn_egg::PARROT,13),
        "ocelot"=>(MobKind::Ocelot,crate::spawn_egg::OCELOT,14),
        "creeper"=>(MobKind::Creeper,crate::spawn_egg::CREEPER,15),
        _=>panic!("read species"),
    };
    let binding=crate::launch_root::select_process().expect("normal launch binding");
    assert_eq!(binding.mode(),"normal");
    let root=binding.root().canonicalize().unwrap();
    assert_eq!(root,std::env::current_dir().unwrap().canonicalize().unwrap());
    assert!(root.join("versao-geral82.json").is_file());
    crate::launch_root::install_process_binding(&binding).unwrap();
    assert!(general82_package_root(Path::new(WORLDS_DIR)));
    let disk=crate::shell::list_worlds(Path::new(WORLDS_DIR));
    let before:Vec<_>=disk.iter().map(|e|(e.save_path.clone(),std::fs::read(&e.save_path).unwrap())).collect();
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();
    assert_eq!(a.screen,ShellScreen::Title);assert!(!a.shell_key(KeyCode::Enter));
    assert_eq!(a.screen,ShellScreen::Worlds);
    assert_eq!(a.worlds.len(),14);assert_eq!(a.worlds[4].slug,"ovos-de-geracao-animais");
    for _ in 0..4 {a.shell_wheel(1);}
    assert_eq!(a.world_selected,4);assert_eq!(a.worlds_scroll,0);
    a.mouse_ndc=world_row_rects(16./9.)[4].center();assert!(!a.shell_click());
    assert_eq!(a.screen,ShellScreen::Loading);for _ in 0..5 {a.shell_after_draw();}
    assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
    assert!(a.spawn_egg_active()&&a.ocelot_natural_active()&&!a.equine_egg_active());
    assert_eq!(a.current_world.as_ref().unwrap().slug,"ovos-de-geracao-animais");
    assert_eq!(a.world.egg_spawner_clocks.len(),2);
    assert!(!a.survival.mode.is_creative());
    assert_eq!(a.survival.use_counter,u64::from(spent));
    assert_eq!(a.survival.inventory.count_item(egg),if spent{4}else{5});
    for (s,e) in [(13,crate::spawn_egg::PARROT),(14,crate::spawn_egg::OCELOT),(15,crate::spawn_egg::CREEPER)] {
        if s!=slot {assert_eq!(a.survival.inventory.slots[s].unwrap().item,e);assert_eq!(a.survival.inventory.slots[s].unwrap().count,5);}
    }
    if spent {
        assert!(a.survival.inventory.slots[slot].is_none());
        let h=a.survival.inventory.slots[5].unwrap();assert_eq!(h.item,egg);assert_eq!(h.count,4);
        let id=0x0000_6800_0000_0001u64+(1<<1);
        let bodies:Vec<_>=a.mobs.iter().filter(|m|m.id==id).collect();assert_eq!(bodies.len(),1);
        let b=bodies[0];assert_eq!(b.kind,kind);assert!(b.health>0.);assert!(!b.farm_kept&&!b.is_juvenile());
        assert!(crate::save::spawn_egg_profile::parrot_id(b.id,1));
        let birds=crate::parrot_archive::snapshot(&a.mobs);let cats=crate::ocelot_record::snapshot(&a.mobs);
        let creepers=crate::creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap();
        assert_eq!(birds.len(),usize::from(kind==MobKind::Parrot));
        assert_eq!(cats.len(),usize::from(kind==MobKind::Ocelot));
        assert_eq!(creepers.iter().filter(|r|r.egg).count(),usize::from(kind==MobKind::Creeper));
        let identity=match kind {
            MobKind::Parrot=>{let r=birds[0];assert_eq!(r.body.id,id);assert!(!r.tamed&&!r.sitting);format!("parrot:{:?}",r.variant)},
            MobKind::Ocelot=>{let r=cats[0];assert_eq!(r.body.id,id);assert!(!r.trusting);format!("ocelot:{}",r.trusting)},
            MobKind::Creeper=>{let r=creepers.iter().find(|r|r.egg).unwrap();assert_eq!(r.body.id,id);assert!(!r.charged&&!crate::creeper_native_archive::confirmed(b));format!("creeper:{:?}",r.traits)},
            _=>unreachable!(),
        };
        let mut mesh=Vec::new();a.mob_vertices(&mut mesh,b);assert!(!mesh.is_empty());
        println!("G82_PHYSICAL_EGG_READER_BODY_OK species={} id={} stock=4 vertices={} identity={}",species,id,mesh.len(),identity);
    } else {
        assert_eq!(a.survival.inventory.slots[slot].unwrap().item,egg);
        assert!(a.survival.inventory.slots[5].is_none());
        assert!(!a.mobs.iter().any(|m|m.kind==kind));
        println!("G82_PHYSICAL_EGG_READER_PRISTINE_OK species={} stock=5 counter=0",species);
    }
    drop(a);
    for (p,bytes) in before {assert_eq!(std::fs::read(p).unwrap(),bytes);}
    println!("G82_PHYSICAL_EGG_READ_ONLY_OK");
}
