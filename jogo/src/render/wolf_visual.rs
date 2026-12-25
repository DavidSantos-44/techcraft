//! Local axes: right, forward, up. Only the final transform uses game axes.
use super::{App, GpuVertex, Mob, Vec3};
use std::cell::RefCell;
const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;
pub(super) const PAGES: u32 = 10;

fn pixel(id: usize, x: i32, y: i32) -> [u8; 3] {
    let white = [244, 241, 230];
    let grey = [150, 153, 156];
    let dark = [81, 87, 96];
    let edge = x.min(31 - x);
    let tuft = (x / 3 * 7 + id as i32) % 5;
    let base = match id {
        0 | 3 | 6 | 8 | 17 | 19 => {
            if y < 6 + tuft {
                dark
            } else if y > (if id == 3 { 10 } else { 21 }) + tuft {
                white
            } else {
                grey
            }
        }
        1 | 7 | 14 => dark,
        5 => match (edge, y) {
            (5..=10, 12..=16) => {
                if edge == 8 || edge == 9 {
                    [36, 24, 16]
                } else {
                    [248, 170, 40]
                }
            }
            (4..=11, 11..=17) => [46, 39, 34],
            (_, _) if y > 17 + edge / 3 => white,
            (_, _) if y < 5 + edge / 2 => dark,
            _ => grey,
        },
        9..=11 => {
            if y > 24 {
                [201, 181, 151]
            } else {
                [249, 228, 193]
            }
        }
        12 => {
            if y < 6 {
                [49, 46, 44]
            } else {
                [23, 21, 23]
            }
        }
        13 => {
            if edge > 5 && y > 4 && y < 28 {
                [227, 144, 144]
            } else {
                dark
            }
        }
        15 | 16 => {
            if y < 3 || y > 28 {
                [186, 186, 186]
            } else {
                [255; 3]
            }
        }
        18 if (edge == 10 || edge == 11) && y > 15 => [159, 149, 140],
        21..=36 => {
            if edge >= 10 && (20..31).contains(&y) {
                [255, 191, 48]
            } else {
                crate::dye_palette::DyeColor::ALL[id - 21].art().rgb
            }
        }
        _ => white,
    };
    let noise = ((x / 2 * 13 + y / 2 * 23 + x / 4 * y / 3) % 13 - 6) as i16;
    base.map(|c| (c as i16 + noise).clamp(0, 255) as u8)
}
// 8x8 slots, repack only occupied 2x2 pages for the 64px array.
pub(super) fn append(data: &mut Vec<u8>) {
    let mut skin = vec![[0u8; 4]; 256 * 256];
    for id in 0..40 {
        for y in 0..32 {
            for x in 0..32 {
                let [r, g, b] = pixel(id, x as i32, y as i32);
                skin[(id / 8 * 32 + y) * 256 + id % 8 * 32 + x] = [r, g, b, 255];
            }
        }
    }
    for page in 0..PAGES as usize {
        for y in 0..64 {
            for x in 0..64 {
                let id = page * 4 + y / 32 * 2 + x / 32;
                data.extend_from_slice(&skin[(id / 8 * 32 + y % 32) * 256 + id % 8 * 32 + x % 32]);
            }
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Motion {
    last: f32,
    sit: f32,
    look: f32,
    nod: f32,
    wet: f32,
}
pub(super) struct Cache(RefCell<std::collections::HashMap<u64, Motion>>);
impl Default for Cache {
    fn default() -> Self {
        Self(RefCell::new(std::collections::HashMap::with_capacity(
            crate::wolf::CAP,
        )))
    }
}
impl Cache{
    pub(super) fn clear(&self){self.0.borrow_mut().clear();}
}
#[derive(PartialEq, Debug)]
enum Detail {
    Full,
    Stride,
    Still,
}
fn detail(d: f32) -> Detail {
    if d < 24. {
        Detail::Full
    } else if d <= 48. {
        Detail::Stride
    } else {
        Detail::Still
    }
}
impl Motion {
    fn step(&mut self, dt: f32, target: f32, look: f32, nod: f32, wet: bool) {
        self.sit += (target - self.sit).clamp(-dt * 2.5, dt * 2.5);
        let blend = 1. - (-9. * dt).exp();
        self.look += (look.clamp(-0.75, 0.75) - self.look) * blend;
        self.nod += (nod.clamp(-0.32, 0.38) - self.nod) * blend;
        self.wet = if wet {
            1.
        } else {
            (self.wet - dt * 0.35).max(0.)
        };
    }
    fn ease(self) -> f32 {
        self.sit * self.sit * (3. - 2. * self.sit)
    }
}

#[derive(Clone, Copy)]
struct Basis(Vec3, Vec3, Vec3);
impl Basis {
    fn angles(p: f32, r: f32, h: f32) -> Self {
        let (a, b) = p.sin_cos();
        let (c, d) = r.sin_cos();
        let (e, f) = h.sin_cos();
        Self(
            V(d * f, d * e, -c),
            V(a * c * f - b * e, a * c * e + b * f, a * d),
            V(b * c * f + a * e, b * c * e - a * f, b * d),
        )
    }
    fn apply(self, q: Vec3) -> Vec3 {
        self.0 * q.x + self.1 * q.y + self.2 * q.z
    }
    fn child(self, k: Self) -> Self {
        Self(self.apply(k.0), self.apply(k.1), self.apply(k.2))
    }
}
struct Piece {
    center: Vec3,
    size: Vec3,
    axes: Basis,
    skin: [usize; 6],
}
fn piece(center: Vec3, size: Vec3, axes: Basis, skin: [usize; 6]) -> Piece {
    Piece {
        center,
        size,
        axes,
        skin,
    }
}
fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}
fn pose(m: Motion, time: f32, stride: f32, angry: bool, full: bool, kick: f32) -> [Piece; 18] {
    let s = m.ease();
    let live = if full { 1. } else { 0. };
    let walk = stride * (1. - s);
    let roll = walk * 0.055 * live;
    let bob = walk.abs() * 0.035 * live;
    let breath = (time * 2.6).sin() * 0.012 * live;
    let trunk = Basis::angles(34f32.to_radians() * s, roll, 0.);
    let chest = Basis::angles(28f32.to_radians() * s, roll, 0.);
    let head = Basis::angles(m.nod * (1. - s), -roll * 0.6, m.look);
    let joint = mix(
        V(0., 0.70, 1.02 + bob * 0.4 - kick * 0.03),
        V(0., 0.36, 1.08),
        s,
    );
    let skull = |offset| joint + head.apply(offset);
    let alert = if angry { 1. } else { 0. };
    let wag = ((time * 1.7).sin() * 0.14 * live + walk * 0.28) * (1. - s);
    let tail = Basis::angles(
        (38. + alert * 22.) * std::f32::consts::PI / 180. * (1. - s),
        0.,
        wag + 48f32.to_radians() * s,
    );
    let root = mix(V(0., -0.54, 1.02), V(0., -0.52, 0.19), s);
    let tip = root + mix(tail.apply(V(0., -0.38, 0.)), V(0.28, -0.22, 0.02), s);
    let end = tail.child(Basis::angles(0., 0., 50f32.to_radians() * s + wag * 0.45));
    std::array::from_fn(|i| match i {
        0 => piece(
            mix(V(0., -0.08, 0.84 + bob), V(0., -0.14, 0.50), s) + V(0., 0., 0.006 * s),
            V(0.60, 0.95, 0.58),
            trunk,
            [1, 2, 0, 0, 0, 0],
        ),
        1 => piece(
            mix(V(0., 0.36, 0.86 + bob), V(0., 0.14, 0.76), s),
            V(0.66, 0.44, 0.68) * (1. + breath),
            chest,
            [1, 2, 4, 3, 3, 3],
        ),
        2 => piece(
            skull(V(0., -0.06, -0.02)),
            V(0.50, 0.20, 0.50),
            head,
            [15, 15, 21, 15, 15, 15],
        ),
        3 => piece(
            skull(V(0., 0.24, 0.12)),
            V(0.52, 0.48, 0.50),
            head,
            [7, 2, 5, 8, 6, 6],
        ),
        4 => piece(
            skull(V(0., 0.60, -0.04)),
            V(0.28, 0.36, 0.24),
            head,
            [11, 9, 9, 10, 10, 10],
        ),
        5 => piece(skull(V(0., 0.80, 0.01)), V(0.13, 0.08, 0.10), head, [12; 6]),
        6 | 7 => {
            let side = if i == 6 { -1. } else { 1. };
            let flick = ((time + side * 1.4).rem_euclid(5.7) * 10.)
                .min(std::f32::consts::PI)
                .sin()
                * live;
            let axes = head.child(Basis::angles(
                alert * 1.12 + flick * 0.32,
                side * 14f32.to_radians(),
                0.,
            ));
            piece(
                skull(V(side * 0.17, 0.14, 0.35)) + axes.2 * 0.10,
                V(0.17, 0.09, 0.23),
                axes,
                [14, 14, 13, 14, 14, 14],
            )
        }
        8..=15 => {
            let side = if i % 2 == 0 { -1. } else { 1. };
            let rear = i % 4 >= 2;
            let fold = if rear { s } else { 0. };
            let mut hip = mix(
                V(side * 0.20, if rear { -0.44 } else { 0.40 }, 0.63),
                V(side * 0.34, -0.40, 0.30),
                fold,
            );
            let swing = walk * side * if rear { -1. } else { 1. };
            // Lower the stance diagonal so its soles stay planted.
            let lift = 0.46 * (1. - swing.cos());
            let support = if swing < 0. { lift } else { 0. };
            hip.z -= support;
            let leg = Basis::angles(
                swing + 72f32.to_radians() * fold,
                -side * 8f32.to_radians() * fold,
                0.,
            );
            // Preserve contact when reversing a stride midway through folding.
            hip.z = hip
                .z
                .max(0.46 * leg.2.z + 0.105 * leg.0.z.abs() + 0.115 * leg.1.z.abs());
            if i < 12 {
                piece(hip - leg.2 * 0.23, V(0.21, 0.23, 0.46), leg, [17; 6])
            } else {
                let foot = Basis::angles(0., 0., -side * 12f32.to_radians() * fold);
                let ankle = mix(hip - leg.2 * 0.46, V(side * 0.33, 0.04, 0.17), fold);
                piece(
                    V(ankle.x, ankle.y + 0.045, 0.085 + lift - support),
                    V(0.23, 0.32, 0.17),
                    foot,
                    [18, 2, 18, 2, 2, 2],
                )
            }
        }
        16 => piece(
            root + tail.apply(V(0., -0.19109, 0.04778) * (1. - s) + V(0., -0.20, -0.085) * s),
            V(0.21, 0.44, 0.21),
            tail,
            [19; 6],
        ),
        _ => piece(
            tip - end.1 * 0.17 - V(0., 0., 0.12 * s),
            V(0.18, 0.38, 0.18),
            end,
            [20; 6],
        ),
    })
}

impl App {
    pub(super) fn draw_wolf(
        &self,
        out: &mut Vec<GpuVertex>,
        mob: &Mob,
        light: [f32; 2],
        tint: [f32; 3],
        now: f32,
    ) {
        let delta = self.player.eye() - mob.pos;
        let distance = delta.length();
        let level = detail(distance);
        let full = level == Detail::Full;
        let target = mob.wolf_sitting() as u8 as f32;
        let (sn, cs) = mob.yaw.sin_cos();
        let orient = |q: Vec3| V(q.x * cs - q.y * sn, q.z, -q.x * sn - q.y * cs);
        let mut motion = Motion {
            last: now,
            sit: target,
            ..Default::default()
        };
        let mut time = 0.;
        let mut stride = 0.;
        let mut kick = 0.;
        if level != Detail::Still {
            let mut cache = self.wolf_motion.0.borrow_mut();
            if cache.len() >= crate::wolf::CAP && !cache.contains_key(&mob.id) {
                cache.clear();
            }
            let entry = cache.entry(mob.id).or_insert(motion);
            let dt = (now - entry.last).max(0.);
            entry.last = now;
            let (look, nod) = if full && distance < 10. {
                let forward = -delta.x * sn - delta.z * cs;
                if forward > 0. {
                    (
                        (-delta.x * cs + delta.z * sn).atan2(forward),
                        (delta.y - 1.14).atan2(delta.x.hypot(delta.z)),
                    )
                } else {
                    (0., 0.)
                }
            } else {
                (0., 0.)
            };
            let wet = full && crate::block::is_water(self.world.get_block(mob.pos.block_pos()));
            entry.step(dt, target, look, nod, wet);
            motion = *entry;
            if full {
                time = now + (mob.id % 509) as f32 * 0.37;
                kick = (mob.hurt_timer / 0.35).clamp(0., 1.);
            } else {
                motion.nod = 0.;
                motion.look = 0.;
            }
            stride = (mob.walk_phase * 1.8).sin() * (mob.vel.x.hypot(mob.vel.z) * 0.18).min(0.72);
        }
        let scale = mob.visual_scale();
        let base = mob.pos + orient(V(0., -kick * 0.09, 0.));
        let start = self.gfx.as_ref().and_then(|g|g.wolf_atlas_start).unwrap_or(0);
        let animated;
        let pieces = if level == Detail::Still {
            // Reuse the three possible static rigs across all distant wolves.
            static REST: std::sync::LazyLock<[[Piece; 18]; 3]> = std::sync::LazyLock::new(|| {
                std::array::from_fn(|i| {
                    pose(
                        Motion {
                            sit: if i == 1 { 1. } else { 0. },
                            ..Default::default()
                        },
                        0.,
                        0.,
                        i == 2,
                        false,
                        0.,
                    )
                })
            });
            &REST[if mob.wolf_angered() {
                2
            } else {
                target as usize
            }]
        } else {
            animated = pose(motion, time, stride, mob.wolf_angered(), full, kick);
            &animated
        };
        for (i, p) in pieces.iter().enumerate() {
            if i == 2 && !mob.wolf_tamed() {
                continue;
            }
            let center = base + orient(p.center) * scale;
            let a = orient(p.axes.0);
            let b = orient(p.axes.1);
            let c = orient(p.axes.2);
            let x = a * (p.size.x * scale * 0.5);
            let y = b * (p.size.y * scale * 0.5);
            let z = c * (p.size.z * scale * 0.5);
            // normal, offset, horizontal and vertical half-edges (CCW).
            let faces = [
                (c, z, x * -1., y, 1.),
                (c * -1., z * -1., x, y, 0.55),
                (b, y, x, z, 0.88),
                (b * -1., y * -1., x * -1., z, 0.8),
                (a * -1., x * -1., y, z, 0.74),
                (a, x, y * -1., z, 0.74),
            ];
            for (face, (n, d, u, v, shade)) in faces.into_iter().enumerate() {
                let id = match p.skin[face] {
                    21 => 21 + mob.wolf_collar() as usize,
                    id => id,
                };
                let tile = start + (id / 4) as u32;
                let uv = |h: f32, k: f32| {
                    [
                        ((id % 2) as f32 * 32. + 0.5 + 31. * h) / 64.,
                        ((id / 2 % 2) as f32 * 32. + 0.5 + 31. * k) / 64.,
                    ]
                };
                let dye = if id == 15 {
                    mob.wolf_collar().rgb()
                } else {
                    [1.; 3]
                };
                let color = |j: usize| tint[j] * shade * dye[j] * (1. - 0.28 * motion.wet);
                let origin = center + d;
                let vertex = |q: Vec3, uv| GpuVertex {
                    position: [q.x, q.y, q.z],
                    normal: [n.x, n.y, n.z],
                    color: [color(0), color(1), color(2), 1.],
                    uv,
                    tile,
                    light,
                };
                let quad = [
                    vertex(origin - u - v, uv(0., 1.)),
                    vertex(origin - u + v, uv(0., 0.)),
                    vertex(origin + u + v, uv(1., 0.)),
                    vertex(origin + u - v, uv(1., 1.)),
                ];
                out.extend_from_slice(&[quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn floor(p: &Piece) -> f32 {
        p.center.z
            - 0.5
                * (p.axes.0.z.abs() * p.size.x
                    + p.axes.1.z.abs() * p.size.y
                    + p.axes.2.z.abs() * p.size.z)
    }
    #[test]
    fn pivots_and_ground() {
        let neutral = pose(Motion::default(), 0., 0., false, true, 0.);
        assert!((neutral[16].center - V(0., -0.72, 0.94)).length() < 0.001);
        assert!((neutral[3].center - V(0., 0.94, 1.14)).length() < 0.0001);
        let mut m = Motion::default();
        for k in 0..=100 {
            m.sit = k as f32 / 100.;
            for stride in [-0.72, 0., 0.72] {
                for angry in [false, true] {
                    let parts = pose(m, 0., stride, angry, true, 0.);
                    for (i, p) in parts.iter().enumerate() {
                        assert!(floor(p) > -0.0001, "part {i} step {k} min {}", floor(p));
                    }
                }
            }
        }
        let p = pose(m, 0., 0., false, true, 0.);
        assert_eq!(p.len() * 12, 216);
        assert!((p[3].center - V(0., 0.60, 1.20)).length() < 0.0001);
        assert!((p[10].center + p[10].axes.2 * 0.23 - V(-0.34, -0.40, 0.30)).length() < 0.0001);
        for i in [0, 12, 13, 14, 15, 16, 17] {
            assert!(floor(&p[i]).abs() < 0.001);
        }
    }
    #[test]
    fn reverse_and_lod() {
        let mut m = Motion::default();
        m.step(0.1, 1., 10., 10., true);
        assert_eq!(m.ease(), 0.15625);
        assert!(m.look > 0. && m.look < 0.75);
        m.step(0.05, 0., 0., 0., false);
        assert!(m.ease() > 0. && m.ease() < 0.15625 && m.wet < 1.);
        for (d, l) in [
            (23.99, Detail::Full),
            (24., Detail::Stride),
            (48., Detail::Stride),
            (48.01, Detail::Still),
        ] {
            assert_eq!(detail(d), l);
        }
    }
    #[test]
    fn pages_and_save() {
        let mut bytes = Vec::new();
        append(&mut bytes);
        assert_eq!(bytes.len(), PAGES as usize * 64 * 64 * 4);
        let app = App::build(super::super::AudioEngine::silent_for_test);
        let mut mob = Mob::new(crate::mobs::MobKind::Wolf, app.player.eye(), 9);
        mob.wolf_attempt_tame();
        mob.wolf_attempt_tame();
        let before = mob.wolf_record().unwrap();
        let mut vertices = Vec::with_capacity(648);
        // Headless legacy comparisons deliberately keep their prior route;
        // exercise the approved new mesh directly without an adapter.
        app.draw_wolf(&mut vertices,&mob,[1.;2],[1.;3],0.);
        assert_eq!(vertices.len(), 648);
        for tri in vertices.chunks_exact(3) {
            let point = |v: [f32; 3]| V(v[0], v[1], v[2]);
            let a = point(tri[0].position);
            assert!(
                (point(tri[1].position) - a)
                    .cross(point(tri[2].position) - a)
                    .dot(point(tri[0].normal))
                    > 0.
            );
            assert!(tri[0].tile < PAGES);
        }
        assert_eq!(mob.wolf_record(), Some(before));
        mob.pos = app.player.eye() + V(0., 0., -49.);
        vertices.clear();
        app.draw_wolf(&mut vertices, &mob, [1.; 2], [1.; 3], 1.);
        let frozen = vertices.clone();
        mob.walk_phase += 1.;
        mob.vel.x = 2.;
        vertices.clear();
        app.draw_wolf(&mut vertices, &mob, [1.; 2], [1.; 3], 2.);
        assert!(vertices
            .iter()
            .zip(&frozen)
            .all(|(a, b)| a.position == b.position));
    }
}
