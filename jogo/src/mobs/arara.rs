use super::*;
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Bird {
    pub flight: f32,
    pub dance: f32,
    pub bank: f32,
    pub shoulder: bool,
    pub look: f32,
    release: f32,
    note: f32,
}
pub(crate) fn step(
    m: &mut Mob,
    w: &World,
    seat: Option<(Vec3, f32)>,
    music: bool,
    dt: f32,
) -> bool {
    let b = &mut m.ave;
    b.release = (b.release - dt).max(0.);
    let phase = (m.age + (m.id % 13) as f32) % 14.;
    let target =
        seat.filter(|(p, _)| b.shoulder || (b.release == 0. && (m.pos - *p).length() < 1.95));
    let mut air = false;
    if let Some((p, yaw)) = target {
        b.shoulder = true;
        m.pos = p;
        m.vel = Vec3::ZERO;
        let delta = m.yaw - yaw + b.look;
        b.look = delta.sin().atan2(delta.cos()).clamp(-0.7, 0.7) * (-7. * dt).exp();
        m.yaw = yaw;
    } else {
        if b.shoulder {
            b.release = 3.;
            b.shoulder = false;
        }
        let launch = b.release > 2.3;
        let flying = launch || (!music && phase < 3.);
        let walking = phase > 9. && !music;
        let turn = if flying {
            0.9 * (m.age * 1.4).sin()
        } else if walking {
            0.23
        } else {
            0.
        };
        m.yaw += turn * dt;
        b.bank = turn * 0.33;
        let speed = if flying {
            2.2
        } else if walking {
            0.65
        } else {
            0.
        };
        let dy = if launch {
            1.6
        } else if flying {
            if phase < 1. {
                1.8
            } else {
                0.15 * (phase * 5.).cos()
            }
        } else {
            (m.vel.y - 12. * dt).max(-2.3)
        };
        let v = Vec3::new(-m.yaw.sin() * speed, dy, -m.yaw.cos() * speed);
        let (p, v, ground, hit) = move_aabb(w, m.pos, v, 0.28, 1.88, dt, 0.3);
        m.walk_phase += (p - m.pos).length() * 22.;
        m.pos = p;
        m.vel = v;
        air = !ground;
        if hit {
            m.yaw += 2.;
        }
    }
    let smooth = |x: f32, yes: bool| (x + if yes { dt * 5. } else { -dt * 5. }).clamp(0., 1.);
    b.flight = smooth(b.flight, air);
    let dancing = music && !air && !b.shoulder;
    b.dance = smooth(b.dance, dancing);
    b.note -= dt;
    if dancing && b.note <= 0. {
        b.note = 0.45;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn music_and_release() {
        let mut w = World::new(72);
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0, 0)));
        w.set_block(IVec3::new(5, 69, 5), GRASS);
        let origin = Vec3::new(5.5, 70., 5.5);
        let mut m = Mob::new(MobKind::Arara, origin, 5);
        assert_eq!(m.def().name, "papagaio");
        assert!(step(&mut m, &w, None, true, 0.05));
        assert!(m.ave.dance > 0.);
        assert!(!step(&mut m, &w, None, true, 0.05));
        let seat = Some((origin + Vec3::new(0.4, 1.39, 0.), 0.5));
        step(&mut m, &w, seat, false, 0.05);
        assert!(m.ave.shoulder);
        step(&mut m, &w, None, false, 0.05);
        assert!(!m.ave.shoulder && m.vel.y > 0. && m.ave.flight > 0.);
        step(&mut m, &w, seat, false, 0.05);
        assert!(!m.ave.shoulder);
    }
}

// Separate random stream keeps the other passive species' rolls unchanged.
pub(super) struct Flock {
    delay: f32,
    seed: u64,
}
impl Flock {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            delay: 4.,
            seed: seed ^ 0xa577,
        }
    }
    pub(super) fn spawn(&mut self, dt: f32, w: &World, mobs: &[Mob], player: Vec3) -> Option<Mob> {
        self.delay -= dt;
        if self.delay > 0. {
            return None;
        }
        self.delay = 8.;
        if mobs.iter().filter(|m| m.kind == MobKind::Arara).count() >= 5 {
            return None;
        }
        for _ in 0..6 {
            self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let angle = (self.seed >> 48) as f32 * (std::f32::consts::TAU / 65536.);
            let x = (player.x + angle.sin() * 19.).floor() as i32;
            let z = (player.z + angle.cos() * 19.).floor() as i32;
            if crate::biome::biome_at(w.seed, x, z) != crate::biome::Biome::Jungle {
                continue;
            }
            let y = w.surface_height(x, z);
            let id = w.get_block(IVec3::new(x, y, z));
            if (id == GRASS || crate::block::is_leaves(id))
                && (1..=2).all(|i| w.get_block(IVec3::new(x, y + i, z)) == crate::block::AIR)
            {
                return Some(Mob::new(
                    MobKind::Arara,
                    Vec3::new(x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5),
                    self.seed,
                ));
            }
        }
        None
    }
}
