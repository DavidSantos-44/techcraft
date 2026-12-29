use super::*;
use crate::mobs::{Mob, MobKind};
// Reserved high bits in HOR1/HOR2 flags. Zero still means an ordinary horse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Night {
    Bone = 32,
    Rot = 33,
    Trap = 34,
    Guard = 35,
}
impl Night {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Rot => "Cavalo-zumbi",
            Self::Bone | Self::Trap | Self::Guard => "Cavalo-esqueleto",
        }
    }
    pub fn decode(n: u8) -> Option<Self> {
        Some(match n {
            32 => Self::Bone,
            33 => Self::Rot,
            34 => Self::Trap,
            35 => Self::Guard,
            _ => return None,
        })
    }
    pub fn valid(self, tack: u8, hp: f32, armor: bool) -> bool {
        !armor
            && hp > 0.
            && match self {
                Self::Trap => tack == 0,
                Self::Guard => tack == 3,
                _ => true,
            }
    }
}
const PREFIX: u64 = 0x5649474900000000;
pub(crate) fn mounted(id: u64) -> bool {
    id >> 32 == PREFIX >> 32
}
impl HorseFleet {
    pub(crate) fn windup(&self, id: u32) -> f32 {
        if self.ridden == Some(id) {
            #[cfg(feature = "qa-horse-motion-native")]
            if self.native_ride.charge > 0 {
                return self.native_ride.charge as f32 * 0.1;
            }
            (self.jump_charge * 2.).clamp(0., 1.)
        } else {
            0.
        }
    }
    pub(crate) fn guarded(&self, id: u32) -> bool {
        matches!(self.night.get(&id), Some(Night::Guard | Night::Trap))
    }
    pub(crate) fn night_spawn(&mut self, kind: Night, p: Vec3, saddled: bool) -> Option<u32> {
        if self.rows.len() >= CAP {
            return None;
        }
        let mut id = (mix(self.seed ^ self.rows.len() as u64) as u32).max(1);
        while self.rows.iter().any(|r| r.id == id) {
            id = id.wrapping_add(1).max(1);
        }
        self.rows.push(HorseRecord {
            id,
            pos: p,
            yaw: 0.,
            temper: 100,
            tamed: kind != Night::Trap,
            saddled,
            health: 15.,
            armor: None,
        });
        self.night.insert(id, kind);
        Some(id)
    }
    pub(crate) fn storm_steed(&mut self, w: &World, at: Vec3) {
        if w.dimension != Dimension::Overworld {
            return;
        }
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        let p = Vec3::new(
            x as f32 + 0.5,
            w.surface_height(x, z) as f32 + 1.,
            z as f32 + 0.5,
        );
        if p.y < 252.
            && grounded(w, p)
            && !blocked(w, p)
            && self.rows.iter().all(|h| (p - h.pos).length() > 4.)
        {
            self.night_spawn(Night::Trap, p, false);
        }
    }
    pub(crate) fn rider_dead(&mut self, id: u64) {
        if mounted(id) {
            if let Some(k) = self.night.get_mut(&(id as u32)) {
                if *k == Night::Guard {
                    *k = Night::Bone;
                }
            }
        }
    }
    pub(crate) fn riders(&mut self, w: &World, mobs: &mut Vec<Mob>, player: Vec3) -> Option<Vec3> {
        if self.night.is_empty() {
            return None;
        }
        let mut flash = None;
        if let Some(h) = self.rows.iter_mut().find(|h| {
            (h.pos - player).length() < 10. && self.night.get(&h.id) == Some(&Night::Trap)
        }) {
            let p = h.pos;
            h.tamed = true;
            h.saddled = true;
            self.night.insert(h.id, Night::Guard);
            flash = Some(p);
            let mut added = 0;
            for (dx, dz) in [
                (3., 0.),
                (-3., 0.),
                (0., 3.),
                (0., -3.),
                (3., 3.),
                (-3., -3.),
            ] {
                let q = p + Vec3::new(dx, 0., dz);
                if (q - player).length() < 1.6
                    || self.rows.iter().any(|r| (q - r.pos).length() < 1.6)
                {
                    continue;
                }
                if grounded(w, q)
                    && !blocked(w, q)
                    && self.night_spawn(Night::Guard, q, true).is_some()
                {
                    added += 1;
                    if added == 3 {
                        break;
                    }
                }
            }
        }
        for h in &self.rows {
            if self.night.get(&h.id) != Some(&Night::Guard)
                || (player - h.pos).length() > 64.
                || !w.is_resident(h.pos.block_pos())
            {
                continue;
            }
            let id = PREFIX | u64::from(h.id);
            let p = h.pos + Vec3::new(0., 0.64, 0.);
            if let Some(m) = mobs.iter_mut().find(|m| m.id == id) {
                m.pos = p;
                m.vel = Vec3::ZERO;
            } else {
                let mut m = Mob::new(MobKind::Skeleton, p, id);
                m.id = id;
                mobs.push(m);
            }
        }
        flash
    }
}
