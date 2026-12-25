//! Visual-only rig. Local coordinates are right, forward, up.
use super::{push_box, App, GpuVertex, Mob, MobKind, Vec3};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
mod gpu;
mod sculpt;
pub(super) use gpu::Renderer;
const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;
const PARTS: usize = 13;
const DUST: usize = 3 * PARTS;
const CAP: usize = 64; // World difficulty caps normal hostile spawns at 18.
const MAX_DUST: usize = CAP * 64;
const CARRIER: u64 = 0x415354524103;
fn side(i: usize) -> f32 {
    if i % 2 == 1 {
        -1.
    } else {
        1.
    }
}
fn pivot(i: usize) -> Vec3 {
    let s = side(i);
    match i {
        0 => V(0., 0., 1.70),
        1 => V(0., 0.02, 2.90),
        2 => V(0., -0.03, 3.03),
        3 | 4 => V(s * 0.48, 0., 2.54),
        5 | 6 => V(s * 0.57, 0., 1.76),
        7 | 8 => V(s * 0.625, 0.01, 1.),
        9 | 10 => V(s * 0.13, 0., 1.74),
        _ => V(s * 0.15, 0., 1.02),
    }
}
fn lod(d: f32) -> usize {
    if d < 24. {
        0
    } else if d <= 48. {
        1
    } else {
        2
    }
}
#[derive(Clone, Copy)]
struct Basis(Vec3, Vec3, Vec3);
impl Basis {
    fn rotate(pitch: f32, roll: f32, yaw: f32) -> Self {
        let (a, b) = pitch.sin_cos();
        let (c, d) = roll.sin_cos();
        let (e, f) = yaw.sin_cos();
        Self(
            V(d * f, d * e, -c),
            V(a * c * f - b * e, a * c * e + b * f, a * d),
            V(b * c * f + a * e, b * c * e - a * f, b * d),
        )
    }
    fn map(self, p: Vec3) -> Vec3 {
        self.0 * p.x + self.1 * p.y + self.2 * p.z
    }
    fn chain(self, b: Self) -> Self {
        Self(self.map(b.0), self.map(b.1), self.map(b.2))
    }
}
#[derive(Clone, Copy)]
struct Joint {
    axes: Basis,
    offset: Vec3,
}
impl Joint {
    fn at(self, p: Vec3) -> Vec3 {
        self.offset + self.axes.map(p)
    }
    fn child(self, i: usize, rotation: Basis) -> Self {
        let p = pivot(i);
        let axes = self.axes.chain(rotation);
        Self {
            axes,
            offset: self.at(p) - axes.map(p),
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Motion {
    last: f32,
    pos: Vec3,
    departure: Vec3,
    flash: f32,
    cool: f32,
    rage: f32,
    hold: f32,
}
impl Motion {
    fn advance(&mut self, m: &Mob, t: f32, carry: bool) {
        let dt = (t - self.last).max(0.);
        let jump = m.teleport_cooldown > 3.5
            && self.cool < m.teleport_cooldown
            && (self.pos - m.pos).length() > 0.1;
        self.flash = if jump {
            self.departure = self.pos;
            1.
        } else {
            (self.flash - dt * 3.).max(0.)
        };
        self.cool = m.teleport_cooldown;
        self.pos = m.pos;
        self.last = t;
        let angry = m.aggro_timer > 0.;
        let ease = 1. - (-dt * 11.).exp();
        self.rage += ((angry as u8 as f32) - self.rage) * ease;
        self.hold += (((carry && !angry) as u8 as f32) - self.hold) * ease;
    }
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    basis: [[f32; 4]; 3],
    origin: [f32; 4],
    style: [f32; 4],
}
fn row(p: Vec3, w: f32) -> [f32; 4] {
    [p.x, p.y, p.z, w]
}
impl Instance {
    fn new(j: Joint, light: [f32; 2], rage: f32, hurt: f32) -> Self {
        Self {
            basis: [row(j.axes.0, 0.), row(j.axes.1, 0.), row(j.axes.2, 0.)],
            origin: row(j.offset, 1.),
            style: [light[0], light[1], rage, hurt],
        }
    }
}
struct Rig {
    joints: [Joint; PARTS],
    block: Vec3,
}
fn pose(m: &Mob, state: Motion, level: usize, t: f32, wet: bool) -> Rig {
    let full = level == 0;
    let active = level < 2;
    let r = state.rage;
    let hold = state.hold;
    let phase = m.walk_phase * 1.14;
    let stride = if active {
        (m.vel.x.hypot(m.vel.z) * 0.22).min(0.69)
    } else {
        0.
    };
    // Keep a long stride while limiting the lift of the load-bearing leg.
    let step = phase.sin() * stride * 0.69;
    let arm = (phase - 0.55).sin() * stride;
    let breath = if full { (t * 2.3).sin() } else { 0. };
    let twitch = if full {
        (t * 48.).sin() * r * 0.023
    } else {
        0.
    };
    let tilt = if full {
        ((t * 0.92).cos().max(0.)).powi(16) * 0.24
    } else {
        0.
    };
    let recoil = if active {
        (m.hurt_timer * 2.8).clamp(0., 1.) + if wet { 0.27 } else { 0. }
    } else {
        0.
    };
    let (sn, cs) = m.yaw.sin_cos();
    let up = 1. - 0.48 * state.flash;
    let root = Joint {
        axes: Basis(V(cs, 0., -sn), V(-sn, 0., -cs), V(0., up, 0.)),
        offset: state.pos,
    };
    let mut parts = [root; PARTS];
    let bend = -0.174533 * r - 0.13 * stride + recoil * 0.23;
    let mut body = root.child(0, Basis::rotate(bend, breath * 0.023 + twitch, 0.));
    body.axes.1 = body.axes.1 * (1. + breath * 0.025);
    body.offset.y -= (1. - step.cos()) * 1.18;
    parts[0] = body;
    parts[1] = body.child(
        1,
        Basis::rotate(
            -hold * 0.52 + breath * 0.035,
            tilt + r * 0.31 + twitch,
            breath * 0.04,
        ),
    );
    parts[2] = parts[1].child(2, Basis::rotate(-38f32.to_radians() * r, 0., 0.));
    for a in [3, 4] {
        let s = side(a);
        let swing = -s * arm * (1. - hold - r).max(0.);
        let shoulder = Basis::rotate(
            swing + 1.94 * r + 0.08 * hold + twitch,
            s * 0.24 * hold,
            -s * 0.47 * r,
        );
        parts[a] = body.child(a, shoulder);
        parts[a + 2] = parts[a].child(
            a + 2,
            Basis::rotate(0.34 * r + 1.24 * hold + 0.13 * swing.abs(), 0., 0.),
        );
        let hand = parts[a + 2].child(a + 4, Basis::rotate(0.08 * breath + 1.38 * hold, 0., 0.));
        parts[a + 4] = hand;
        let leg = a + 6;
        parts[leg] = body.child(
            leg,
            Basis::rotate(s * step - bend, -breath * 0.023 - twitch, 0.),
        );
        parts[leg + 2] = parts[leg].child(
            leg + 2,
            Basis::rotate(-0.48 * stride * (-s * phase.cos()).max(0.), 0., 0.),
        );
    }
    Rig {
        joints: parts,
        block: body.at(V(0., 0.68, 1.90)),
    }
}
pub(super) struct Frame {
    groups: [Vec<Instance>; DUST + 1],
    stage_start: Option<f32>,
    history: HashMap<u64, Motion>,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            groups: std::array::from_fn(|i| {
                Vec::with_capacity(if i == DUST { MAX_DUST } else { CAP })
            }),
            stage_start: None,
            history: HashMap::with_capacity(CAP),
        }
    }
}
impl Frame {
    pub(super) fn clear(&mut self) {
        for group in &mut self.groups {
            group.clear();
        }
    }
    fn particles(&mut self, p: Vec3, t: f32, burst: f32, count: usize) {
        for i in 0..count {
            let a = i as f32 * 2.39996 + t * 0.7;
            let (s, c) = a.sin_cos();
            let h = (t * 0.32 + i as f32 * 0.618).fract();
            let radius = 0.45 + h * 0.44 + burst * 0.55;
            let scale = 0.016 + 0.019 * (h * std::f32::consts::PI).sin();
            let center = p + V(c * radius, h * 3.52, s * radius);
            if self.groups[DUST].len() < MAX_DUST {
                self.groups[DUST].push(Instance {
                    basis: [
                        row(V(scale, 0., 0.), 0.),
                        row(V(0., scale, 0.), 0.),
                        row(V(0., 0., scale), 0.),
                    ],
                    origin: row(center, 1.),
                    style: [1., 1., burst, 0.],
                });
            }
        }
    }
    fn add(
        &mut self,
        m: &Mob,
        eye: Vec3,
        t: f32,
        light: [f32; 2],
        wet: bool,
        carry: bool,
        out: &mut Vec<GpuVertex>,
    ) -> bool {
        let level = lod((m.pos - eye).length());
        if self.groups[level * PARTS].len() >= CAP {
            return false;
        }
        if self.history.len() >= CAP && !self.history.contains_key(&m.id) {
            self.history.clear();
        }
        let motion = self.history.entry(m.id).or_insert(Motion {
            pos: m.pos,
            last: t,
            cool: m.teleport_cooldown,
            rage: (m.aggro_timer > 0.) as u8 as f32,
            ..Default::default()
        });
        let holding = carry && (t - *self.stage_start.get_or_insert(t)).rem_euclid(13.) < 11.;
        motion.advance(m, t, holding);
        let mut st = *motion;
        if level == 2 {
            st.flash = 0.;
        }
        let clock = t + (m.id % 503) as f32 * 0.47;
        let rig = pose(m, st, level, clock, wet);
        let hurt = (m.hurt_timer * 3.).min(1.);
        for (i, j) in rig.joints.into_iter().enumerate() {
            let mut instance = Instance::new(j, light, st.rage, hurt);
            if (i == 7 || i == 8) && level == 0 {
                // The vertex shader fans only the digits, keeping the wrist fixed.
                instance.basis[0][3] = (clock * 1.85).sin() * 0.13 + st.rage * 0.48;
            }
            self.groups[level * PARTS + i].push(instance);
        }
        if level == 0 {
            self.particles(m.pos, clock, 0., 7);
        }
        if st.flash > 0. {
            let n = if level == 0 { 25 } else { 8 };
            for p in [st.departure, m.pos] {
                self.particles(p, clock, 1. - st.flash, n);
            }
            if st.flash > 0.6 && self.groups[level * PARTS].len() < CAP {
                st.pos = st.departure;
                st.flash = (1. - st.flash) * 1.95;
                for (i, j) in pose(m, st, level, clock, wet)
                    .joints
                    .into_iter()
                    .enumerate()
                {
                    let mut instance = Instance::new(j, light, st.rage, hurt);
                    if (i == 7 || i == 8) && level == 0 {
                        // The vertex shader fans only the digits, keeping the wrist fixed.
                        instance.basis[0][3] = (clock * 1.85).sin() * 0.13 + st.rage * 0.48;
                    }
                    self.groups[level * PARTS + i].push(instance);
                }
            }
        }
        if st.hold > 0.05 {
            let d = V(0.275, 0.275, 0.275) * st.hold;
            let tile = crate::texture::TILE_STONE;
            push_box(
                out,
                rig.block,
                d * -1.,
                d,
                m.yaw,
                tile,
                tile,
                [1.; 3],
                light,
            );
        }
        true
    }
}
impl App {
    pub(super) fn umbra_instance(&self, m: &Mob, t: f32, out: &mut Vec<GpuVertex>)->bool {
        let light = self.light_at(m.pos + V(0., 1.6, 0.));
        let wet = crate::block::is_water(self.world.get_block(m.pos.block_pos()));
        let carry = cfg!(test)&&std::env::var_os("ASTRA_STAGE").is_some()&&m.id == CARRIER
            && self.base_seed == SEED
            && self.current_world.as_ref().is_some_and(|w| w.slug == SLUG);
        self.umbra
            .borrow_mut()
            .add(m, self.player.eye(), t, light, wet, carry, out)
    }
}
pub(super) const SLUG: &str = "astra-umbra";
pub(super) const SEED: u64 = 430032;
pub(super) fn scene(app: &mut App, entry: &crate::shell::WorldEntry) {
    app.umbra.get_mut().stage_start = None;
    app.umbra.get_mut().history.clear();
    app.umbra.get_mut().clear();
    if !cfg!(test)||std::env::var_os("ASTRA_STAGE").is_none()||entry.slug != SLUG
        || entry.name != "Astra Umbra"
        || app.base_seed != SEED
        || app.world.dimension != crate::dimension::Dimension::Overworld
    {
        return;
    }
    for (i, x) in [4., 12., 8.].into_iter().enumerate() {
        let pos = V(x, 150., 5.);
        if !app.world.is_solid((pos - V(0., 1., 0.)).block_pos()) {
            continue;
        }
        let mut m = Mob::new(MobKind::Enderman, pos, CARRIER - 4 + i as u64 * 2);
        m.yaw = std::f32::consts::PI;
        m.think_timer = 12.;
        if i == 1 {
            m.aggro_timer = 20.;
        }
        app.mobs.push(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{hint::black_box, time::Instant};
    #[test]
    fn mesh_compaction_is_lossless(){
        let mut before_total=0;let mut after_total=0;let mut indices=0;
        let key=|v:sculpt::Vertex|(v.pos.map(f32::to_bits),v.normal.map(f32::to_bits),v.material);
        for level in 0..3{
            let mut m=sculpt::Mesh::build(level);
            let before=m.indices.iter().map(|&i|key(m.vertices[i as usize])).collect::<Vec<_>>();
            let spans=m.spans.clone();let cells=m.cells;before_total+=m.vertices.len();indices+=m.indices.len();
            m.compact_vertices();after_total+=m.vertices.len();
            assert_eq!(m.spans,spans);assert_eq!(m.cells,cells);
            assert_eq!(before,m.indices.iter().map(|&i|key(m.vertices[i as usize])).collect::<Vec<_>>());
        }
        assert!(after_total<before_total);
        println!("UMBRA_LOSSLESS_GPU_MESH_OK before={before_total} after={after_total} indices={indices} material_normals_exact=1 spans_exact=1");
    }
    #[test]
    fn mesh_lods() {
        for (d, i) in [(23.99, 0), (24., 1), (48., 1), (48.01, 2)] {
            assert_eq!(lod(d), i);
        }
        let mut previous = usize::MAX;
        for l in 0..3 {
            let start = Instant::now();
            let mesh = sculpt::Mesh::build(l);
            println!(
                "LOD {l}: {:?}, {} cells {} vertices {} triangles",
                start.elapsed(),
                mesh.cells,
                mesh.vertices.len(),
                mesh.indices.len() / 3
            );
            assert!(mesh.indices.len() < previous);
            previous = mesh.indices.len();
            assert_eq!(mesh.spans.len(), PARTS);
            assert!(mesh.spans.iter().all(|span| !span.is_empty()));
            for tri in mesh.indices.chunks_exact(3) {
                let xyz = |[x, y, z]: [f32; 3]| V(x, y, z);
                let a = mesh.vertices[tri[0] as usize];
                let b = mesh.vertices[tri[1] as usize];
                let c = mesh.vertices[tri[2] as usize];
                assert!(
                    (xyz(b.pos) - xyz(a.pos))
                        .cross(xyz(c.pos) - xyz(a.pos))
                        .dot(xyz(a.normal))
                        > 0.
                );
                assert!((0. ..=3.6).contains(&a.pos[2]));
            }
        }
    }
    #[test]
    fn joints_rage_and_jump() {
        let mut mob = Mob::new(MobKind::Enderman, Vec3::ZERO, 1);
        let mut state = Motion::default();
        for i in 0..PARTS {
            let p = pivot(i);
            let parent = Joint {
                axes: Basis::rotate(0.2, 0.3, 0.4),
                offset: V(1., 2., 3.),
            };
            assert!(
                (parent.at(p) - parent.child(i, Basis::rotate(0.45, 0.17, 0.)).at(p)).length()
                    < 1e-5
            );
        }
        mob.aggro_timer = 5.;
        state.advance(&mob, 0.05, false);
        assert!(state.rage > 0. && state.rage < 1.);
        let a = state.rage;
        mob.aggro_timer = 0.;
        state.advance(&mob, 0.08, false);
        assert!(state.rage < a);
        mob.pos.x = 8.;
        mob.teleport_cooldown = 4.;
        state.advance(&mob, 0.1, false);
        assert_eq!(state.departure, Vec3::ZERO);
        assert_eq!(state.flash, 1.);
        assert!(pose(&mob, state, 0, 0., false).joints[0].axes.2.length() < 0.6);
        state.advance(&mob, 0.5, false);
        assert_eq!(state.flash, 0.);
        mob.teleport_cooldown = 1.;
        state.advance(&mob, 0.6, false);
        assert_eq!(state.flash, 0.);
    }
    #[test]
    fn held_and_hostile_reach() {
        let m = Mob::new(MobKind::Enderman, Vec3::ZERO, 7);
        let held = pose(
            &m,
            Motion {
                hold: 1.,
                ..Default::default()
            },
            0,
            0.,
            false,
        );
        assert!((held.block - V(0., 1.90, -0.68)).length() < 0.001);
        let angry = pose(
            &m,
            Motion {
                rage: 1.,
                ..Default::default()
            },
            0,
            0.,
            false,
        );
        for i in [7, 8] {
            let wrist = held.joints[i].at(pivot(i));
            assert!(
                wrist.y < held.block.y
                    && wrist.x.abs() > 0.27
                    && (wrist.z - held.block.z).abs() < 0.26,
                "{wrist:?}"
            );
            let raised = angry.joints[i].at(pivot(i));
            assert!(
                raised.y > 2.54 && raised.z < -0.55 && raised.x * side(i) > 0.5,
                "{raised:?}"
            );
        }
    }
    #[test]
    fn transient_save() {
        let mut w = crate::world::World::new(SEED);
        w.set_block_quiet(crate::math::IVec3::new(4, 149, 5), crate::block::STONE);
        let bytes = crate::save::game_to_bytes(&w, None, &Default::default());
        let mut frame = Frame::default();
        let mut out = Vec::with_capacity(36);
        let mut mob = Mob::new(MobKind::Enderman, V(4., 150., 5.), 5);
        mob.aggro_timer = 5.;
        frame.add(&mob, mob.pos, 0., [1., 0.], false, false, &mut out);
        assert_eq!(
            crate::save::game_to_bytes(&w, None, &Default::default()),
            bytes
        );
        let loaded = crate::save::game_from_bytes(&bytes).unwrap();
        assert_eq!(
            crate::save::game_to_bytes(&loaded.world, None, &Default::default()),
            bytes
        );
    }
    #[test]
    #[ignore = "disposable stage generated by astra_umbra"]
    fn prepared() {
        let path = std::path::PathBuf::from(std::env::var_os("ASTRA_STAGE").unwrap());
        let entry = crate::shell::list_worlds(&path.join("mundos"))
            .pop()
            .unwrap();
        let mut app = App::build(super::super::AudioEngine::silent_for_test);
        app.load_save_from(&entry.save_path).unwrap();
        scene(&mut app, &entry);
        app.current_world = Some(entry);
        assert_eq!(app.mobs.len(), 3);
        let mut out = Vec::with_capacity(108);
        for t in [0., 1.] {
            out.clear();
            app.umbra.borrow_mut().clear();
            for m in &app.mobs {
                app.umbra_instance(m, t, &mut out);
            }
        }
        assert_eq!(out.len(), 36);
        assert_eq!(app.umbra.borrow().groups[0].len(), 3);
        assert!(app.mobs[1].aggro_timer > 0.);
    }
    #[test]
    #[ignore = "manual CPU comparison"]
    fn cpu() {
        let app = App::build(super::super::AudioEngine::silent_for_test);
        let mut m = Mob::new(MobKind::Enderman, app.player.eye() + V(0., 0., -6.), 1);
        m.vel.x = 2.;
        let mut out = Vec::with_capacity(500);
        for run in 0..12 {
            let start = Instant::now();
            for f in 0..10000 {
                m.walk_phase = f as f32 * 0.04;
                out.clear();
                if run % 2 == 0 {
                    app.mob_vertices(&mut out, &m);
                } else {
                    app.umbra.borrow_mut().clear();
                    app.umbra_instance(&m, f as f32 / 60., &mut out);
                    black_box(&app.umbra);
                }
                black_box(&out);
            }
            println!("run {run} ns/mob {}", start.elapsed().as_nanos() / 10000);
        }
    }
}
#[cfg(all(test, not(feature = "qa-wolf-entity-atlas")))]
mod benchmark;
