//! Local anchors and model-space locations from the supplied Wither v1 sheet.
use super::N;
pub(super) const PARTS: [Part; N] = [
    Part {
        parent: 0,
        anchor: false,
        rest: [0.0, 0.0, 2.47],
        attack: [0.0, 0.0, 2.55],
        angles: [3.0, 0.0, 0.0],
        strike: [9.0, 0.0, -4.0],
    }, // tronco
    Part {
        parent: 0,
        anchor: false,
        rest: [0.0, 0.02, 2.43],
        attack: [0.0, 0.05, 2.5],
        angles: [0.0, 0.0, 0.0],
        strike: [0.0, 0.0, 18.0],
    }, // nucleo
    Part {
        parent: 0,
        anchor: true,
        rest: [0.0, -0.28, -0.62],
        attack: [0.0, -0.28, -0.62],
        angles: [2.0, 0.0, 4.0],
        strike: [5.0, 0.0, 9.0],
    }, // espinha_1
    Part {
        parent: 2,
        anchor: true,
        rest: [0.0, -0.02, -0.8],
        attack: [0.0, -0.02, -0.8],
        angles: [3.0, 0.0, 7.0],
        strike: [6.0, 0.0, 14.0],
    }, // espinha_2
    Part {
        parent: 0,
        anchor: false,
        rest: [0.0, 0.0, 2.47],
        attack: [0.0, 0.0, 2.55],
        angles: [3.0, 0.0, 0.0],
        strike: [9.0, 0.0, -16.0],
    }, // aura
    Part {
        parent: 0,
        anchor: false,
        rest: [0.0, 0.04, 3.75],
        attack: [0.0, 0.1, 3.79],
        angles: [-5.0, 0.0, 0.0],
        strike: [-19.0, 0.0, 0.0],
    }, // cabeca_central
    Part {
        parent: 5,
        anchor: true,
        rest: [0.0, -0.18, -0.38],
        attack: [0.0, -0.18, -0.38],
        angles: [-24.0, 0.0, 0.0],
        strike: [-40.0, 0.0, 0.0],
    }, // mandibula_central
    Part {
        parent: 0,
        anchor: false,
        rest: [-1.04, 0.0, 3.49],
        attack: [-1.06, 0.04, 3.51],
        angles: [-4.0, -7.0, 11.0],
        strike: [-14.0, -10.0, 30.0],
    }, // cabeca_esq
    Part {
        parent: 7,
        anchor: true,
        rest: [0.0, -0.144, -0.304],
        attack: [0.0, -0.144, -0.304],
        angles: [-18.0, 0.0, 0.0],
        strike: [-42.0, 0.0, 0.0],
    }, // mandibula_esq
    Part {
        parent: 0,
        anchor: false,
        rest: [1.04, 0.0, 3.49],
        attack: [1.06, 0.04, 3.51],
        angles: [-4.0, 7.0, -11.0],
        strike: [-14.0, 10.0, -30.0],
    }, // cabeca_dir
    Part {
        parent: 9,
        anchor: true,
        rest: [0.0, -0.144, -0.304],
        attack: [0.0, -0.144, -0.304],
        angles: [-18.0, 0.0, 0.0],
        strike: [-42.0, 0.0, 0.0],
    }, // mandibula_dir
];
pub(super) struct Part {
    pub parent: usize,
    pub anchor: bool,
    pub rest: [f32; 3],
    pub attack: [f32; 3],
    pub angles: [f32; 3],
    pub strike: [f32; 3],
}
