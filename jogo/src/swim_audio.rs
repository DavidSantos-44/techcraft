//! Gatilhos locais de áudio: não escrevem no jogador, fluidos ou saves.
use crate::{audio::Sound, math::{IVec3, Vec3}, meshing::water_surface_covers, world::World};

const CONTACT_DELAY: f32 = 0.09;
const MARGIN: f32 = 0.025;
const STROKE_DISTANCE: f32 = 1.67;

#[derive(Default)]
struct Contact {
    wet: Option<bool>,
    changed_for: f32,
}
impl Contact {
    fn advance(&mut self, world: &World, pos: Vec3, dt: f32) -> Option<bool> {
        let sample = |p: Vec3| water_surface_covers(|[x,y,z]| world.get_block(IVec3::new(x,y,z)), p);
        let Some(previous) = self.wet else {
            self.wet = Some(sample(pos));
            return None;
        };
        let threshold = if previous { -MARGIN } else { MARGIN };
        if sample(pos + Vec3::new(0.0,threshold,0.0)) == previous {
            self.changed_for = 0.0;
            return None;
        }
        self.changed_for += dt;
        if self.changed_for < CONTACT_DELAY {
            return None;
        }
        self.changed_for = 0.0;
        self.wet = Some(!previous);
        Some(!previous)
    }
}

#[derive(Default)]
pub struct SwimAudio {
    body: Contact,
    ears: Contact,
    distance: f32,
}
impl SwimAudio {
    pub fn reset(&mut self) { *self = Self::default(); }

    /// Primeira amostra depois de reset é silenciosa. Distância vem
    /// da física concluída, não da velocidade desejada.
    pub fn advance(&mut self, world: &World, feet: Vec3, eye: Vec3, moved: Vec3,
                   paddling: bool, dt: f32) -> [Option<Sound>;2] {
        let traveled = moved.length();
        if !dt.is_finite() || dt <= 0.0 || !traveled.is_finite() {
            return [None; 2];
        }
        if traveled > 1.75 {
            self.reset();
        }
        let dt = dt.min(0.05);
        let body = feet + Vec3::new(0.0,0.4,0.0);
        let entry = self.body.advance(world, body, dt);
        let ear_change = self.ears.advance(world, eye, dt).map(|wet| if wet {
            Sound::UnderwaterEnter
        } else {
            Sound::UnderwaterExit
        });
        if self.body.wet != Some(true) || entry.is_some() {
            self.distance = 0.0;
        }
        let movement = if entry == Some(true) {
            Some(Sound::WaterSplash)
        } else if paddling && self.body.wet == Some(true) && traveled <= 1.75
            && self.body.changed_for == 0.0 {
            self.distance += traveled;
            if self.distance >= STROKE_DISTANCE {
                self.distance -= STROKE_DISTANCE;
                Some(Sound::SwimStroke)
            } else { None }
        } else { None };
        [movement, ear_change]
    }
}
