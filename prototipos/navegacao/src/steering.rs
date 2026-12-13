//! Intentos locais; a decisão é revista a 20–30 Hz e aplicada aos ticks físicos.
use crate::physics::{swept_clear, Body, HZ as PHYSICS_HZ};
use crate::world::{Vec3, World};

pub const HZ: u32 = 20;
pub const MAX_NEIGHBORS: usize = 8;
const POS_TOL: f32 = 0.15;
const Y_TOL: f32 = 0.22;
const PROBE: f32 = 0.34;
const EPS: f32 = 1e-5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    None,
    Retune,
    Repath,
    LocalSearch,
    WaitConfined,
}

#[derive(Clone, Copy, Debug)]
pub struct Intent {
    pub wish: Vec3,
    pub jump: bool,
    pub swim_exit: bool,
    pub waiting: bool,
}
impl Intent {
    pub fn wait(swim_exit: bool) -> Self {
        Self {
            wish: Vec3::new(0.0, 0.0, 0.0),
            jump: false,
            swim_exit,
            waiting: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Steering {
    waypoint: usize,
    avoid_side: i8,
    last: Vec3,
    stalled_ticks: u32,
}

impl Default for Steering {
    fn default() -> Self {
        Self {
            waypoint: 0,
            avoid_side: 0,
            last: Vec3::new(0.0, 0.0, 0.0),
            stalled_ticks: 0,
        }
    }
}

fn dot_xz(x: Vec3, y: Vec3) -> f32 {
    x.x * y.x + x.z * y.z
}

impl Steering {
    pub fn waypoint(&self) -> usize {
        self.waypoint
    }
    pub fn stalled_ticks(&self) -> u32 {
        self.stalled_ticks
    }
    pub fn reset_route(&mut self) {
        self.waypoint = 0;
        // Manter memória de desvio entre pequenas revisões de caminho.
    }

    /// Intento de agente com caminho; neighbors é a shortlist já ordenada do
    /// spatial hash, sem incluir o próprio agente, posições em pés.
    pub fn intent(
        &mut self,
        world: &World,
        body: &Body,
        waypoints: &[Vec3],
        neighbors: &[Vec3],
        swim_exit: bool,
    ) -> Intent {
        self.intent_impl(world, body, waypoints, neighbors, swim_exit, false)
    }

    /// Para gargalos cuja ocupação por agentes é resolvida fora do steering.
    pub fn intent_with_reservation(
        &mut self,
        world: &World,
        body: &Body,
        waypoints: &[Vec3],
        neighbors: &[Vec3],
        swim_exit: bool,
        reserved: bool,
    ) -> Intent {
        if !reserved {
            return Intent::wait(swim_exit);
        }
        self.intent_impl(world, body, waypoints, neighbors, swim_exit, true)
    }

    fn intent_impl(
        &mut self,
        world: &World,
        body: &Body,
        waypoints: &[Vec3],
        neighbors: &[Vec3],
        swim_exit: bool,
        reserved: bool,
    ) -> Intent {
        while self.waypoint < waypoints.len() {
            let d = waypoints[self.waypoint] - body.pos;
            if d.horizontal_length() <= POS_TOL && d.y.abs() <= Y_TOL {
                self.waypoint += 1;
            } else {
                break;
            }
        }
        let Some(target) = waypoints.get(self.waypoint).copied() else {
            return Intent::wait(swim_exit);
        };
        let delta = target - body.pos;
        let dist = delta.horizontal_length();
        if dist <= EPS {
            return Intent::wait(swim_exit);
        }
        let p = body.profile;
        let heading = Vec3::new(delta.x / dist, 0.0, delta.z / dist);
        let look = PROBE.min(dist);
        let rising = delta.y > Y_TOL;
        let jump = rising && delta.y > p.step + EPS && delta.y <= p.jump + Y_TOL;
        let rising_probe = if jump {
            delta.y.min(0.40)
        } else if rising && delta.y <= p.step + Y_TOL {
            delta.y.min(p.step)
        } else {
            0.0
        };

        // cos/sin precomputados, ordem estável quando custos empatam.
        const DIRECTIONS: [(i8, f32, f32); 7] = [
            (0, 1.0, 0.0),
            (1, 0.906_307_8, 0.422_618_27),
            (-1, 0.906_307_8, -0.422_618_27),
            (1, 0.573_576_45, 0.819_152_06),
            (-1, 0.573_576_45, -0.819_152_06),
            (1, 0.0, 1.0),
            (-1, 0.0, -1.0),
        ];
        let mut best: Option<(f32, i8, Vec3)> = None;
        for (side, c, s) in DIRECTIONS {
            if reserved && side != 0 {
                break;
            }
            let candidate = Vec3::new(
                heading.x * c - heading.z * s,
                0.0,
                heading.x * s + heading.z * c,
            );
            let end = body.pos + candidate * look;
            let legal = swept_clear(world, body.pos, end, p)
                || (rising_probe > EPS && {
                    let raised = body.pos + Vec3::new(0.0, rising_probe, 0.0);
                    swept_clear(world, body.pos, raised, p)
                        && swept_clear(world, raised, raised + candidate * look, p)
                })
                || (jump && side == 0 && (body.grounded || body.velocity.y > EPS));
            if !legal {
                continue;
            }
            let depth = world.water_depth(end);
            if depth > p.wade && !(p.swim && swim_exit) {
                continue;
            }
            let mut gap_penalty = 0.0;
            for &neighbor in neighbors.iter().take(MAX_NEIGHBORS) {
                if (neighbor.y - body.pos.y).abs() >= p.height {
                    continue;
                }
                let predict = (neighbor - end).horizontal_length();
                let now = (neighbor - body.pos).horizontal_length();
                // Não prender agente já sobreposto: priorizar aumento da separação.
                let clearance = p.width * 1.05;
                if !reserved && predict < clearance && predict + EPS < now {
                    gap_penalty += ((clearance - predict) / clearance) * 2.4;
                }
            }
            let steer_gain = dot_xz(heading, candidate);
            let turn = 0.15 * (1.0 - dot_xz(candidate, self.last).max(0.0));
            let change_side = if side != 0 && self.avoid_side != 0 && side != self.avoid_side {
                0.17
            } else {
                0.0
            };
            let score = steer_gain - turn - gap_penalty - change_side;
            // Esperar vale zero quando não há avanço seguro.
            if score > 0.03 && best.is_none_or(|b| score > b.0 + EPS) {
                best = Some((score, side, candidate));
                // O custo máximo é limitado; caso fácil evita sondar direções secundárias.
                if side == 0
                    && gap_penalty == 0.0
                    && (self.last.horizontal_length() < EPS || dot_xz(self.last, heading) >= 0.94)
                {
                    break;
                }
            }
        }
        let Some((_, side, selected)) = best else {
            return Intent {
                jump: jump && body.grounded,
                ..Intent::wait(swim_exit)
            };
        };
        self.last = selected;
        if side != 0 {
            self.avoid_side = side;
        }
        let speed = p.speed.min(dist * HZ as f32);
        Intent {
            wish: selected * speed,
            jump: jump && side == 0,
            swim_exit,
            waiting: false,
        }
    }

    /// Observe avanço em direção ao corredor/meta, não distância absoluta
    /// (oscilar não é progresso). Uma fila reservada é espera intencional.
    pub fn observe(&mut self, moved: f32, intentional_wait: bool) -> Recovery {
        if moved > 1e-3 {
            self.stalled_ticks = 0;
            return Recovery::None;
        }
        if intentional_wait {
            return Recovery::None;
        }
        self.stalled_ticks = self.stalled_ticks.saturating_add(1);
        if self.stalled_ticks == PHYSICS_HZ / 2 {
            self.avoid_side = -self.avoid_side;
            Recovery::Retune
        } else if self.stalled_ticks == PHYSICS_HZ * 3 / 2 {
            Recovery::Repath
        } else if self.stalled_ticks == PHYSICS_HZ * 3 {
            Recovery::LocalSearch
        } else if self.stalled_ticks >= PHYSICS_HZ * 8 {
            Recovery::WaitConfined
        } else {
            Recovery::None
        }
    }
}
