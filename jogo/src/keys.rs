//! Mapeamento das teclas modificadoras (lógica pura, sem winit).
//!
//! Convenção pedida pelo David (2026-12-12), igual à do Minecraft:
//!
//! - **Shift** (esquerdo ou direito) = **correr**;
//! - **Control** (esquerdo ou direito) = **agachar** — no chão anda
//!   devagar, voando/nadando desce — e é também o **modificador de
//!   mundo**: Control+botão direito força colocar bloco encostado em
//!   bloco interativo/aldeão e define filtro de conduíte/interface,
//!   tira célula vazia do drive etc. (sem Control, o clique abre o
//!   comércio/tela normalmente);
//! - **Shift-clique** nas telas (inventário, baú, máquina, terminal,
//!   CPU, suporte de poções) e **Shift+Q** (largar a pilha) continuam
//!   Shift: é convenção de interface, não de movimento.
//!
//! A casca de renderização traduz os `KeyCode` do winit para
//! [`ModKey`] e chama estas funções; o mapeamento fica travado por
//! teste sem precisar de janela.

/// Uma tecla modificadora física (lado importa só para aceitar os
/// dois lados de cada uma).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModKey {
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
}

impl ModKey {
    fn is_shift(self) -> bool {
        matches!(self, ModKey::ShiftLeft | ModKey::ShiftRight)
    }

    fn is_control(self) -> bool {
        matches!(self, ModKey::ControlLeft | ModKey::ControlRight)
    }
}

/// Shift apertado (qualquer lado): correr.
pub fn sprint_pressed(keys: impl IntoIterator<Item = ModKey>) -> bool {
    keys.into_iter().any(|key| key.is_shift())
}

/// Control apertado (qualquer lado): agachar/descer voando e
/// modificador de mundo (forçar colocar bloco, filtro etc.).
pub fn sneak_pressed(keys: impl IntoIterator<Item = ModKey>) -> bool {
    keys.into_iter().any(|key| key.is_control())
}

/// Shift apertado (qualquer lado) como convenção de interface:
/// shift-clique nas telas move a pilha inteira / crafta / deposita.
pub fn ui_shift_pressed(keys: impl IntoIterator<Item = ModKey>) -> bool {
    keys.into_iter().any(|key| key.is_shift())
}

/// Shift apertado (qualquer lado) com Q: larga a pilha inteira.
pub fn drop_stack_pressed(keys: impl IntoIterator<Item = ModKey>) -> bool {
    keys.into_iter().any(|key| key.is_shift())
}

/// Janela do toque duplo de espaço que alterna o voo criativo,
/// estilo vanilla (~300-400 ms): generosa o bastante para o segundo
/// toque depois do pulo, curta o bastante para dois pulos separados
/// não ligarem o voo sem querer.
pub const DOUBLE_TAP_WINDOW_SECS: f32 = 0.35;

/// Detector de toque duplo (lógica pura, relógio injetado em
/// segundos): a casca chama [`DoubleTap::press`] a cada aperto novo
/// da tecla (borda de subida, sem repetição do SO) e alterna o voo
/// quando devolve `true`. Depois de disparar, o par recomeça do
/// zero — um terceiro toque rápido não desliga o voo que acabou de
/// ligar; são precisos dois toques novos para desligar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DoubleTap {
    last_press: Option<f32>,
}

impl DoubleTap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra um aperto em `now_secs`. Devolve `true` só quando é
    /// o segundo toque dentro de [`DOUBLE_TAP_WINDOW_SECS`] do
    /// primeiro. Relógio andando para trás (troca de mundo/relógio)
    /// conta como par novo, nunca como toque duplo.
    pub fn press(&mut self, now_secs: f32) -> bool {
        let double = match self.last_press {
            Some(last) => {
                let gap = now_secs - last;
                (0.0..=DOUBLE_TAP_WINDOW_SECS).contains(&gap)
            }
            None => false,
        };
        self.last_press = if double { None } else { Some(now_secs) };
        double
    }

    /// Esquece o toque pendente (abriu tela, trocou de modo/mundo):
    /// o próximo aperto é sempre o primeiro de um par novo.
    pub fn reset(&mut self) {
        self.last_press = None;
    }
}

/// O ponteiro deve estar capturado (travado/escondido, olhar em
/// volta com o mouse) neste estado? Só jogando e sem nenhuma tela
/// de jogo aberta (inventário, baú, fornalha, comércio, painéis).
/// Menu principal, pausa, morte e configurações ficam com o mouse
/// livre; ao voltar ao jogo sem tela aberta, recaptura sozinho —
/// fechar o inventário não pode deixar o mouse solto esperando
/// clique (bug do David, 2026-12-12).
pub fn should_capture_pointer(playing: bool, ui_open: bool) -> bool {
    playing && !ui_open
}
