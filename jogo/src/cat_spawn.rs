//! Política da tentativa de gatos do Java 1.21.1, sem ativação no jogo.
//! A futura integração fornece consultas ao mundo; não carrega chunks,
//! não usa a altura da superfície e não confunde camas com lares ocupados.
use crate::math::IVec3;

pub const ATTEMPT_INTERVAL: u32 = 1200;
const LOADED_MARGIN: i32 = 10;
const VILLAGE_SECTION_DISTANCE: u8 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CatSpawnClock {
    remaining: u32,
}

impl CatSpawnClock {
    /// O primeiro tick elegível tenta. Pausar os passivos ou o gamerule
    /// congela a contagem; uma tentativa sem jogador também reinicia o prazo.
    pub fn tick(&mut self, spawn_passives: bool, do_mob_spawning: bool) -> bool {
        if !spawn_passives || !do_mob_spawning {
            return false;
        }
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining != 0 {
            return false;
        }
        self.remaining = ATTEMPT_INTERVAL;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatSite {
    Village,
    SwampHut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatCandidate {
    pub pos: IVec3,
    pub site: CatSite,
}

pub trait CatSpawnView {
    fn loaded_square(&self, pos: IVec3, horizontal_radius: i32) -> bool;
    fn on_ground_placement(&self, pos: IVec3) -> bool;
    fn close_to_village(&self, pos: IVec3, section_distance: u8) -> bool;
    fn occupied_homes(&self, pos: IVec3, distance: u32) -> usize;
    /// Contagem pela caixa do bloco expandida pelas margens, não raio esférico.
    fn cats_in_box(&self, pos: IVec3, horizontal: u32, vertical: u32) -> usize;
    fn inside_cat_hut_piece(&self, pos: IVec3) -> bool;
}

pub trait CatSpawnDraw {
    /// Valor uniforme em 0..24; verdadeiro para o sinal negativo.
    fn next_magnitude_index(&mut self) -> u8;
    fn next_negative(&mut self) -> bool;
}

pub fn candidate(
    player: Option<IVec3>,
    draw: &mut impl CatSpawnDraw,
    view: &impl CatSpawnView,
) -> Option<CatCandidate> {
    let player = player?;
    fn offset(draw: &mut impl CatSpawnDraw) -> Option<i32> {
        let i = draw.next_magnitude_index();
        let negative = draw.next_negative();
        if i >= 24 {
            return None;
        }
        let d = 8 + i32::from(i);
        Some(if negative { -d } else { d })
    }
    let dx = offset(draw)?;
    let dz = offset(draw)?;
    let pos = IVec3::new(player.x.checked_add(dx)?, player.y, player.z.checked_add(dz)?);
    if !view.loaded_square(pos, LOADED_MARGIN) || !view.on_ground_placement(pos) {
        return None;
    }
    let site = if view.close_to_village(pos, VILLAGE_SECTION_DISTANCE) {
        // A vila tem precedência: não tenta cabana se a cota da vila falhou.
        (view.occupied_homes(pos, 48) >= 5 && view.cats_in_box(pos, 48, 8) < 5)
            .then_some(CatSite::Village)?
    } else {
        (view.inside_cat_hut_piece(pos) && view.cats_in_box(pos, 16, 8) == 0)
            .then_some(CatSite::SwampHut)?
    };
    Some(CatCandidate { pos, site })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Draw {
        sent: Vec<u8>,
    }
    impl CatSpawnDraw for Draw {
        fn next_magnitude_index(&mut self) -> u8 {
            let out = if self.sent.is_empty() { 0 } else { 23 };
            self.sent.push(0);
            out
        }
        fn next_negative(&mut self) -> bool {
            self.sent.push(1);
            self.sent.len() == 4
        }
    }
    struct Scene {
        loaded: bool,
        ground: bool,
        village: bool,
        hut: bool,
        homes: usize,
        cats: usize,
        calls: RefCell<Vec<(&'static str, u32, u32)>>,
    }
    impl Default for Scene {
        fn default() -> Self {
            Self { loaded: true, ground: true, village: true, hut: false,
                homes: 5, cats: 4, calls: RefCell::default() }
        }
    }
    impl CatSpawnView for Scene {
        fn loaded_square(&self, _: IVec3, radius: i32) -> bool {
            self.calls.borrow_mut().push(("loaded", radius as u32, 0));
            self.loaded
        }
        fn on_ground_placement(&self, _: IVec3) -> bool {
            self.calls.borrow_mut().push(("ground", 0, 0));
            self.ground
        }
        fn close_to_village(&self, _: IVec3, sections: u8) -> bool {
            self.calls.borrow_mut().push(("village", sections.into(), 0));
            self.village
        }
        fn occupied_homes(&self, _: IVec3, distance: u32) -> usize {
            self.calls.borrow_mut().push(("homes", distance, 0));
            self.homes
        }
        fn cats_in_box(&self, _: IVec3, horizontal: u32, vertical: u32) -> usize {
            self.calls.borrow_mut().push(("cats", horizontal, vertical));
            self.cats
        }
        fn inside_cat_hut_piece(&self, _: IVec3) -> bool {
            self.calls.borrow_mut().push(("hut", 0, 0));
            self.hut
        }
    }

    const PLAYER: IVec3 = IVec3::new(100, 70, -200);

    #[test]
    fn cat_spawn_clock_tenta_primeiro_e_cada_1200_ticks_elegiveis() {
        let mut clock = CatSpawnClock::default();
        assert!(!clock.tick(false, true));
        assert!(!clock.tick(true, false));
        assert!(clock.tick(true, true));
        for _ in 1..ATTEMPT_INTERVAL {
            assert!(!clock.tick(true, true));
            assert!(!clock.tick(false, false));
        }
        assert!(clock.tick(true, true));
    }

    #[test]
    fn cat_spawn_vila_consulta_area_e_raios_exatos_sem_mudar_y() {
        let mut draw = Draw::default();
        let scene = Scene::default();
        assert_eq!(candidate(Some(PLAYER), &mut draw, &scene), Some(CatCandidate {
            pos: IVec3::new(108, 70, -231), site: CatSite::Village,
        }));
        assert_eq!(draw.sent, [0, 1, 0, 1]);
        assert_eq!(*scene.calls.borrow(), [
            ("loaded", 10, 0), ("ground", 0, 0), ("village", 2, 0),
            ("homes", 48, 0), ("cats", 48, 8),
        ]);
    }

    #[test]
    fn cat_spawn_vila_no_limite_nao_cai_no_caminho_de_cabana() {
        for (homes, cats) in [(4, 0), (5, 5)] {
            let scene = Scene { homes, cats, hut: true, ..Scene::default() };
            assert_eq!(candidate(Some(PLAYER), &mut Draw::default(), &scene), None);
            assert!(!scene.calls.borrow().iter().any(|(q, _, _)| *q == "hut"));
        }
    }

    #[test]
    fn cat_spawn_cabana_exige_peca_e_zero_gatos() {
        for (hut, cats, expected) in [(false, 0, false), (true, 0, true), (true, 1, false)] {
            let scene = Scene { village: false, hut, cats, ..Scene::default() };
            let got = candidate(Some(PLAYER), &mut Draw::default(), &scene);
            assert_eq!(got.map(|c| c.site), expected.then_some(CatSite::SwampHut));
            assert_eq!(scene.calls.borrow().contains(&("cats", 16, 8)), hut);
        }
    }

    #[test]
    fn cat_spawn_nao_consulta_cota_sem_area_ou_piso() {
        let mut draw = Draw::default();
        let scene = Scene::default();
        assert_eq!(candidate(None, &mut draw, &scene), None);
        assert!(draw.sent.is_empty());
        assert!(scene.calls.borrow().is_empty());
        for (loaded, ground, expected_calls) in [(false, true, 1), (true, false, 2)] {
            let scene = Scene { loaded, ground, ..Scene::default() };
            assert_eq!(candidate(Some(PLAYER), &mut Draw::default(), &scene), None);
            assert_eq!(scene.calls.borrow().len(), expected_calls);
        }
    }
}
