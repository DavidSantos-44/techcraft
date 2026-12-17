//! Entidade de parede gerada pelo navio. Não ocupa voxel, não colide com
//! movimento e mantém tombstone para não recriar loot após perda de apoio.

use crate::{
    block::{facing_offset, is_full_cube},
    chunk::WORLD_HEIGHT,
    endgame::ray_hit_aabb,
    math::{Aabb, IVec3, Vec3},
    world::World,
};

pub const MAX_FRAMES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameState {
    Elytra = 0,
    Empty = 1,
    Removed = 2,
}

impl FrameState {
    pub fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => Self::Elytra,
            1 => Self::Empty,
            2 => Self::Removed,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemFrame {
    pub at: IVec3,
    /// Frente da moldura, no eixo horizontal (ordem interna N,S,E,W).
    pub facing: u8,
    pub state: FrameState,
}

impl ItemFrame {
    pub fn from_ship_marker(at: IVec3, turn: usize) -> Self {
        Self {
            at,
            facing: [1, 3, 0, 2][turn % 4],
            state: FrameState::Elytra,
        }
    }

    pub fn valid(self) -> bool {
        self.facing < 4
            && (0..WORLD_HEIGHT).contains(&self.at.y)
            && (-30_000_000..=30_000_000).contains(&self.at.x)
            && (-30_000_000..=30_000_000).contains(&self.at.z)
    }
    pub fn support(self) -> IVec3 {
        let (dx, dz) = facing_offset(self.facing);
        self.at + IVec3::new(-dx, 0, -dz)
    }
    pub fn is_supported(self, world: &World) -> bool {
        if !world.is_resident(self.at)
            || !world.is_resident(self.support())
            || !world.get_block(self.at).is_air()
        {
            return false;
        }
        let id = world.get_block(self.support());
        world.registry.get(id).solid && is_full_cube(id)
    }
    pub fn normal(self) -> Vec3 {
        let (x, z) = facing_offset(self.facing);
        Vec3::new(x as f32, 0., z as f32)
    }
    pub fn center(self) -> Vec3 {
        Vec3::new(
            self.at.x as f32 + 0.5,
            self.at.y as f32 + 0.5,
            self.at.z as f32 + 0.5,
        ) - self.normal() * (0.5 - 1. / 32.)
    }
    pub fn bounds(self) -> Aabb {
        let center = self.center();
        let n = self.normal();
        let half = Vec3::new(
            if n.x == 0. { 0.25 } else { 1. / 32. },
            0.25,
            if n.z == 0. { 0.25 } else { 1. / 32. },
        );
        Aabb {
            min: center - half,
            max: center + half,
        }
    }
    pub fn hit(self, eye: Vec3, dir: Vec3, dist: f32) -> Option<f32> {
        if self.state == FrameState::Removed || dir.dot(self.normal()) >= 0. {
            return None;
        }
        ray_hit_aabb(self.bounds(), eye, dir, dist)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{AIR, PURPUR_BLOCK},
        chunk::ChunkPos,
        dimension::Dimension,
        save::{game_from_bytes, save_version_of, world_to_bytes, SAVE_VERSION_ITEM_FRAME},
    };

    fn setup(facing: usize) -> (World, ItemFrame) {
        let mut w = World::new_dimension(19, Dimension::Final);
        let f = ItemFrame::from_ship_marker(IVec3::new(14, 160, 14), facing);
        w.set_block_quiet(f.support(), PURPUR_BLOCK);
        assert!(w.register_ship_frame(f));
        (w, f)
    }

    #[test]
    fn moldura_e_entidade_gira_frente_e_tem_apoio_em_quatro_direcoes() {
        for turn in 0..4 {
            let (w, f) = setup(turn);
            assert_eq!(w.get_block(f.at), AIR);
            assert!(w.collision_boxes(f.at).is_empty());
            assert_eq!(w.get_block(f.support()), PURPUR_BLOCK);
            let n = f.normal();
            let p = f.center();
            assert_eq!(f.hit(p + n * 2., n * -1., 3.), Some(2. - 1. / 32.));
            assert!(f.hit(p - n * 2., n, 3.).is_none());
        }
    }

    #[test]
    fn moldura_tira_elitro_uma_vez_e_vazia_reabre_inclusive_porta_v29() {
        let (mut w, f) = setup(0);
        let powered = crate::block::door_block_with_power(false, false, 0, true);
        w.set_block_quiet(IVec3::new(2, 162, 1), powered);
        let bytes = world_to_bytes(&w);
        assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_ITEM_FRAME));
        w = game_from_bytes(&bytes).unwrap().world;
        assert_eq!(w.item_frames(), &[f]);
        assert!(w.take_frame_elytra(f.at));
        assert!(!w.register_ship_frame(f));
        assert!(!w.take_frame_elytra(f.at));
        let bytes = world_to_bytes(&w);
        let mut reopened = game_from_bytes(&bytes).unwrap().world;
        assert_eq!(reopened.item_frames()[0].state, FrameState::Empty);
        assert!(!reopened.register_ship_frame(f));
        assert!(!reopened.take_frame_elytra(f.at));
        assert_eq!(reopened.get_block(IVec3::new(2, 162, 1)), powered);
        let at = bytes.windows(4).position(|tag| tag == b"FRM1").unwrap();
        // Bate versão com seção truncada/ausente e recalcula CRC para
        // exercitar o leitor, não só a proteção por checksum.
        let mut absent = bytes[..at].to_vec();
        let crc = crate::texpack::crc32(&absent);
        absent.extend_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&absent).is_err());
    }

    #[test]
    fn moldura_requer_apoio_residente_e_nao_recria_ao_quebrar() {
        let (mut w, f) = setup(0);
        let c = ChunkPos::from_world(f.at.x, f.at.z);
        let unloaded = w.remove_chunk(c).unwrap();
        assert!(w.update_frames_at_edit(f.support()).is_empty());
        assert_eq!(w.item_frames()[0].state, FrameState::Elytra);
        w.insert_chunk(unloaded);
        w.set_block_quiet(f.support(), AIR);
        assert_eq!(w.update_frames_at_edit(f.support()), vec![f]);
        assert!(w.update_frames_at_edit(f.support()).is_empty());
        let mut reopened = game_from_bytes(&world_to_bytes(&w)).unwrap().world;
        reopened.set_block_quiet(f.support(), PURPUR_BLOCK);
        assert_eq!(reopened.item_frames()[0].state, FrameState::Removed);
        assert!(!reopened.register_ship_frame(f));
    }
}

#[cfg(test)]
mod dimension_roundtrip {
    use super::*;
    use crate::save::{game_from_bytes, game_to_bytes_dimensions, SaveExtras};

    #[test]
    fn registro_tambem_reabre_quando_o_end_esta_inativo() {
        let principal = World::new(139);
        let mut end = World::new_dimension(139, crate::dimension::Dimension::Final);
        let f = ItemFrame::from_ship_marker(IVec3::new(7, 163, -19), 3);
        end.set_block_quiet(f.support(), crate::block::PURPUR_BLOCK);
        assert!(end.register_ship_frame(f));
        assert!(end.take_frame_elytra(f.at));
        let extras = SaveExtras {
            furnaces: &Default::default(),
            chests: &Default::default(),
            button_timers: &Default::default(),
            enchanting: &Default::default(),
            anvils: &Default::default(),
            tech: None,
            village: None,
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };
        let save = game_to_bytes_dimensions(139, &principal, None, &extras, &[(&end, &extras)]);
        let loaded = game_from_bytes(&save).unwrap();
        assert!(loaded.world.item_frames().is_empty());
        let restored = &loaded.others[0].world;
        assert_eq!(restored.dimension, crate::dimension::Dimension::Final);
        assert_eq!(
            restored.item_frames(),
            &[ItemFrame {
                state: FrameState::Empty,
                ..f
            }]
        );
    }
}
