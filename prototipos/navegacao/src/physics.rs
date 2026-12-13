//! Controlador cinemático no mundo vivo. A rota não concede exceções à colisão.
use crate::world::{Aabb, Block, Profile, Vec3, World};

pub const HZ: u32 = 60;
pub const DT: f32 = 1.0 / HZ as f32;
pub const GRAVITY: f32 = 22.0;
const EPS: f32 = 1e-5;
const GROUND_PROBE: f32 = 0.012;
const MAX_FALL_SPEED: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Walk,
    Step,
    Jump,
    Drop,
    Wade,
    Swim,
}

#[derive(Clone, Copy)]
struct Hit {
    t: f32,
    axis: usize,
    top: f32,
}

fn axes(p: Vec3) -> [f32; 3] {
    [p.x, p.y, p.z]
}
fn vec_of(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}
fn span(feet: Vec3, end: Vec3, p: Profile) -> ([i32; 3], [i32; 3]) {
    let h = p.width * 0.5;
    (
        [
            (feet.x.min(end.x) - h).floor() as i32,
            // Cerca pode ultrapassar a altura da célula em meia unidade.
            feet.y.min(end.y).floor() as i32 - 1,
            (feet.z.min(end.z) - h).floor() as i32,
        ],
        [
            (feet.x.max(end.x) + h).floor() as i32,
            (feet.y.max(end.y) + p.height).floor() as i32,
            (feet.z.max(end.z) + h).floor() as i32,
        ],
    )
}
fn overlaps_at(feet: Vec3, p: Profile, b: Aabb) -> bool {
    let h = p.width * 0.5;
    feet.x + h > b.min.x + EPS
        && feet.x - h < b.max.x - EPS
        && feet.y + p.height > b.min.y + EPS
        && feet.y < b.max.y - EPS
        && feet.z + h > b.min.z + EPS
        && feet.z - h < b.max.z - EPS
}

pub fn body_clear(world: &World, feet: Vec3, p: Profile) -> bool {
    let (lo, hi) = span(feet, feet, p);
    for z in lo[2]..=hi[2] {
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                if world
                    .shapes(x, y, z)
                    .into_iter()
                    .flatten()
                    .any(|s| overlaps_at(feet, p, s))
                {
                    return false;
                }
            }
        }
    }
    true
}

// Sweep da caixa pela soma de Minkowski: raio dos pés contra obstáculo expandido.
fn ray_shape(feet: Vec3, d: Vec3, p: Profile, b: Aabb) -> Option<Hit> {
    let h = p.width * 0.5;
    let lo = [b.min.x - h, b.min.y - p.height, b.min.z - h];
    let hi = [b.max.x + h, b.max.y, b.max.z + h];
    let s = axes(feet);
    let d = axes(d);
    let (mut enter, mut exit, mut axis) = (f32::NEG_INFINITY, f32::INFINITY, 0);
    for i in 0..3 {
        if d[i].abs() <= EPS {
            // Contato tangencial não é colisão.
            if s[i] <= lo[i] + EPS || s[i] >= hi[i] - EPS {
                return None;
            }
            continue;
        }
        let x = (lo[i] - s[i]) / d[i];
        let y = (hi[i] - s[i]) / d[i];
        let (first, last) = (x.min(y), x.max(y));
        if first > enter {
            enter = first;
            axis = i;
        }
        exit = exit.min(last);
    }
    if (-EPS..1.0 - EPS).contains(&enter) && exit > enter.max(0.0) + EPS {
        Some(Hit {
            t: enter.max(0.0),
            axis,
            top: b.max.y,
        })
    } else {
        None
    }
}

fn first_hit(world: &World, feet: Vec3, d: Vec3, p: Profile) -> Option<Hit> {
    if d.x.abs() <= EPS && d.y.abs() <= EPS && d.z.abs() <= EPS {
        return None;
    }
    let (lo, hi) = span(feet, feet + d, p);
    let mut best: Option<Hit> = None;
    for z in lo[2]..=hi[2] {
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for b in world.shapes(x, y, z).into_iter().flatten() {
                    if let Some(h) = ray_shape(feet, d, p, b) {
                        if match best {
                            None => true,
                            Some(old) => {
                                h.t < old.t || (h.t == old.t && h.axis == 1 && old.axis != 1)
                            }
                        } {
                            best = Some(h);
                        }
                    }
                }
            }
        }
    }
    best
}

pub fn supported(world: &World, feet: Vec3, p: Profile) -> bool {
    first_hit(world, feet, Vec3::new(0.0, -GROUND_PROBE, 0.0), p).is_some_and(|hit| hit.axis == 1)
}

// Non-sliding clearance probe used by geometry and steering.
pub fn swept_clear(world: &World, from: Vec3, to: Vec3, p: Profile) -> bool {
    body_clear(world, from, p)
        && body_clear(world, to, p)
        && first_hit(world, from, to - from, p).is_none()
}

fn sliding(world: &World, mut pos: Vec3, mut d: Vec3, p: Profile) -> (Vec3, bool) {
    let mut blocked = false;
    for _ in 0..3 {
        if d.x.abs() <= EPS && d.y.abs() <= EPS && d.z.abs() <= EPS {
            break;
        }
        if let Some(hit) = first_hit(world, pos, d, p) {
            blocked = true;
            pos = pos + d * hit.t;
            let mut tail = axes(d * (1.0 - hit.t));
            tail[hit.axis] = 0.0;
            d = vec_of(tail);
        } else {
            let end = pos + d;
            // Margens de ponto flutuante não autorizam penetração.
            if body_clear(world, end, p) {
                pos = end;
            } else {
                blocked = true;
            }
            break;
        }
    }
    (pos, blocked)
}

fn water_surface(world: &World, pos: Vec3) -> Option<f32> {
    let x = pos.x.floor() as i32;
    let z = pos.z.floor() as i32;
    let mut y = pos.y.floor() as i32;
    if world.block(x, y, z) != Block::Water {
        y -= 1;
        if world.block(x, y, z) != Block::Water {
            return None;
        }
    }
    while y < 255 && world.block(x, y + 1, z) == Block::Water {
        y += 1;
    }
    Some((y + 1) as f32)
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    /// Centro do corpo em X/Z e altura dos pés em Y.
    pub pos: Vec3,
    pub profile: Profile,
    pub grounded: bool,
    pub velocity: Vec3,
}
#[derive(Clone, Copy, Debug)]
pub struct Tick {
    pub delta: Vec3,
    pub hit_horizontal: bool,
    pub hit_vertical: bool,
    pub embedded: bool,
    pub water_depth: u8,
}

impl Body {
    pub fn new(pos: Vec3, profile: Profile) -> Self {
        Self {
            pos,
            profile,
            grounded: false,
            velocity: Vec3::new(0.0, 0.0, 0.0),
        }
    }

    /// wish = velocidade em blocos/s; Y ignorado. swim_exit = margem verificável
    /// no corredor. A saída deve ser invalidada quando o corredor muda.
    pub fn tick(&mut self, world: &World, wish: Vec3, jump: bool, swim_exit: bool) -> Tick {
        let p = self.profile;
        let start = self.pos;
        let old_depth = world.water_depth(start);
        if !body_clear(world, start, p) {
            self.grounded = false;
            self.velocity = Vec3::new(0.0, 0.0, 0.0);
            return Tick {
                delta: self.velocity,
                hit_horizontal: true,
                hit_vertical: true,
                embedded: true,
                water_depth: old_depth,
            };
        }

        self.grounded = supported(world, start, p);
        let deep = old_depth > p.wade;
        let can_swim = p.swim && swim_exit;
        let surface = if deep && can_swim {
            water_surface(world, start)
        } else {
            None
        };
        let near_surface = surface.is_some_and(|h| (h - start.y).abs() <= 0.07);
        let trigger =
            jump && p.jump > 0.0 && (self.grounded || (near_surface && self.velocity.y <= 0.0));
        if trigger {
            // Meio passo de aceleração: altura discreta não passa do teto do perfil.
            self.velocity.y = (2.0 * GRAVITY * p.jump).sqrt() - GRAVITY * DT * 0.5;
        } else if let Some(h) = surface {
            // Nadar não permite cruzar teto ou criar apoio no ar fora da água.
            if self.velocity.y <= 0.0 || h - start.y > 0.07 {
                self.velocity.y = ((h - start.y) / DT).clamp(-1.7, 1.7);
            } else {
                self.velocity.y = (self.velocity.y - GRAVITY * DT).max(-MAX_FALL_SPEED);
            }
        } else if self.grounded {
            self.velocity.y = 0.0;
        } else {
            self.velocity.y = (self.velocity.y - GRAVITY * DT).max(-MAX_FALL_SPEED);
        }

        let vy = self.velocity.y * DT;
        let (pos, hit_vertical) = sliding(world, start, Vec3::new(0.0, vy, 0.0), p);
        self.pos = pos;
        if hit_vertical {
            self.velocity.y = 0.0;
        }
        let di = wish.horizontal_length();
        let mut speed = p.speed.max(0.0).min(di);
        if old_depth > 0 {
            speed /= p.water_cost.max(1.0);
        }
        if deep && can_swim {
            speed *= 0.82;
        }
        let mut d = if di > EPS {
            Vec3::new(wish.x, 0.0, wish.z) * (DT * speed / di)
        } else {
            Vec3::new(0.0, 0.0, 0.0)
        };
        let new_depth = world.water_depth(self.pos + d);
        let unsafe_water =
            !can_swim && new_depth > p.wade && (old_depth <= p.wade || new_depth >= old_depth);
        if unsafe_water {
            // Pode sair de água imprópria para profundidade menor, nunca avançar.
            d = Vec3::new(0.0, 0.0, 0.0);
        }
        let pre_horizontal = self.pos;
        let near_ground =
            !trigger && (supported(world, pre_horizontal, p) || (deep && near_surface));
        let wall = near_ground
            .then(|| first_hit(world, pre_horizontal, d, p))
            .flatten();
        let (mut end, mut hit_horizontal) = sliding(world, pre_horizontal, d, p);
        if let Some(h) = wall {
            let step = h.top - pre_horizontal.y;
            if h.axis != 1 && step > EPS && step <= p.step + EPS {
                let lifted = pre_horizontal + Vec3::new(0.0, step, 0.0);
                if swept_clear(world, pre_horizontal, lifted, p) {
                    let (raised, did_hit) = sliding(world, lifted, d, p);
                    // Sem alçar o corpo se não houve avanço ou apoio (ou superfície líquida autorizada).
                    if (raised - pre_horizontal).horizontal_length()
                        > (end - pre_horizontal).horizontal_length() + EPS
                        && (supported(world, raised, p)
                            || (can_swim && world.water_depth(raised) > p.wade))
                    {
                        end = raised;
                        hit_horizontal = did_hit;
                    }
                }
            }
        }
        self.pos = end;
        let delta = end - start;
        self.velocity.x = delta.x / DT;
        self.velocity.z = delta.z / DT;
        self.grounded = self.velocity.y <= EPS && supported(world, end, p);
        Tick {
            delta,
            hit_horizontal: hit_horizontal || unsafe_water,
            hit_vertical,
            embedded: false,
            water_depth: world.water_depth(end),
        }
    }
}

/// Faz um rollout limitado da mesma física para transições não planas.
/// Não roda em busca por nó: o construtor do grafo chama ao materializar arestas.
fn slope_executable(world: &World, from: Vec3, to: Vec3, p: Profile, motion: Motion) -> bool {
    let mut actor = Body::new(from, p);
    let mut launched = false;
    // Perfis lentos podem ainda concluir a célula; teto protege custo/operação.
    let max_ticks = ((to - from).horizontal_length() * 95.0 / p.speed.max(0.5) + 50.0)
        .ceil()
        .clamp(48.0, 180.0) as u32;
    for _ in 0..max_ticks {
        let d = to - actor.pos;
        if d.horizontal_length() < 0.050 && d.y.abs() < 0.045 {
            return true;
        }
        let h = d.horizontal_length().min(p.speed * DT);
        let move_vec = if h > EPS {
            Vec3::new(d.x, 0.0, d.z) * (h / d.horizontal_length() / DT)
        } else {
            Vec3::new(0.0, 0.0, 0.0)
        };
        let jump =
            !launched && (motion == Motion::Jump || (motion == Motion::Swim && d.y > p.step + EPS));
        let tick = actor.tick(world, move_vec, jump, motion == Motion::Swim);
        launched |= jump;
        if tick.embedded || actor.pos.y < from.y.min(to.y) - 0.2 {
            return false;
        }
        if tick.delta.length() < EPS && !jump {
            return false;
        }
    }
    false
}

pub fn edge_motion(world: &World, from: Vec3, to: Vec3, p: Profile) -> Option<Motion> {
    let d = to - from;
    if d.horizontal_length() <= EPS || !body_clear(world, from, p) || !body_clear(world, to, p) {
        return None;
    }
    let old_depth = world.water_depth(from);
    let new_depth = world.water_depth(to);
    let deep = old_depth.max(new_depth) > p.wade;
    if deep && !p.swim {
        return None;
    }
    let stable = |v: Vec3, depth| {
        supported(world, v, p)
            || (depth > p.wade && water_surface(world, v).is_some_and(|y| (y - v.y).abs() < 0.06))
    };
    if !stable(from, old_depth) || !stable(to, new_depth) {
        return None;
    }
    if d.y > p.jump.max(p.step) + EPS || -d.y > p.drop + EPS {
        return None;
    }
    let motion = if deep {
        // Evita representar afundamento voluntário como natação de superfície.
        for (point, depth) in [(from, old_depth), (to, new_depth)] {
            if depth > p.wade
                && !water_surface(world, point).is_some_and(|y| (y - point.y).abs() < 0.06)
            {
                return None;
            }
        }
        Motion::Swim
    } else if d.y > p.step + EPS {
        Motion::Jump
    } else if d.y > EPS {
        Motion::Step
    } else if d.y < -EPS {
        Motion::Drop
    } else if old_depth.max(new_depth) > 0 {
        Motion::Wade
    } else {
        Motion::Walk
    };
    if d.y.abs() <= EPS {
        if !swept_clear(world, from, to, p) {
            return None;
        }
        if !deep {
            // A diagonal só é larga se o corredor inteiro foi varrido. Ao menos
            // o meio da aresta exige apoio, para não planejar voo entre quinas.
            let middle = from + d * 0.5;
            if !supported(world, middle, p) || world.water_depth(middle) > p.wade {
                return None;
            }
        }
    } else if !slope_executable(world, from, to, p, motion) {
        return None;
    }
    Some(motion)
}
