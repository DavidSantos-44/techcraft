//! Uma arena de QA explicitamente selecionada, nunca gerada no jogo normal.
use crate::{
    block::{BEDROCK, DIAMOND_BLOCK, GOLD_BLOCK, OBSIDIAN},
    dimension::Dimension,
    math::{IVec3, Vec3},
    world::World,
};
use std::path::Path;

pub const ROOT_ENV: &str = "TECHCRAFT_QA_CAT_ROOT";
pub const SLUG: &str = "qa-gato";
pub const NAME: &str = "QA Gato";
pub const SEED: u64 = 0x71_c47_001;
pub const FLOOR_Y: i32 = 208;
pub const CAT: IVec3 = IVec3::new(8, FLOOR_Y + 1, 8);
pub const FEET: Vec3 = Vec3::new(8.5, FLOOR_Y as f32 + 1., 11.5);
const SIGNATURE: IVec3 = IVec3::new(4, FLOOR_Y - 3, 4);
const STATE: IVec3 = IVec3::new(5, FLOOR_Y - 3, 4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Wild,
    Sitting,
    Standing,
}

pub fn scoped(path: &Path, root: &Path) -> bool {
    crate::phantom_arena::scoped_path(path, root, SLUG, || std::env::current_dir().ok())
}

fn right_world(world: &World) -> bool {
    world.dimension == Dimension::Overworld
        && world.seed == Dimension::Overworld.seed_for(SEED)
        && world.is_resident(SIGNATURE)
}

pub fn pose(world: &World) -> Option<Pose> {
    if !right_world(world) || world.get_block(SIGNATURE) != OBSIDIAN {
        return None;
    }
    match world.get_block(STATE) {
        BEDROCK => Some(Pose::Wild),
        GOLD_BLOCK => Some(Pose::Sitting),
        DIAMOND_BLOCK => Some(Pose::Standing),
        _ => None,
    }
}

pub fn stamp(world: &mut World) -> bool {
    if !right_world(world)
        || !world.get_block(SIGNATURE).is_air()
        || !world.get_block(STATE).is_air()
    {
        return false;
    }
    world.set_block_quiet(SIGNATURE, OBSIDIAN);
    world.set_block_quiet(STATE, BEDROCK);
    true
}

#[cfg(feature = "render")]
pub(crate) fn preserve_pose(world: &mut World, value: Pose) -> IVec3 {
    debug_assert!(pose(world).is_some());
    world.set_block(
        STATE,
        match value {
            Pose::Wild => BEDROCK,
            Pose::Sitting => GOLD_BLOCK,
            Pose::Standing => DIAMOND_BLOCK,
        },
    );
    STATE
}
