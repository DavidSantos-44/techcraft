//! Wool harvest uses the player's real held tool and regrows only after
//! an actual world edit requested by the existing sheep grazing decision.
use crate::block::{BlockId, AIR, DIRT, GRASS, TALL_GRASS};
use crate::item::{ItemRegistry, ItemStack, ITEM_SHEARS, ITEM_WOOL};
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind, MobState};
use crate::survival::{damage_held_tool, SurvivalState};
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shearing {
    pub wool: ItemStack,
    pub tool_broke: bool,
}

/// Invoke after the player interaction ray chose the sheep. The item and
/// durability are checked before marking the sheep, and Creative never wears it.
pub fn shear_held(
    mob: &mut Mob,
    player: &mut SurvivalState,
    registry: &ItemRegistry,
) -> Option<Shearing> {
    let held = player.inventory.held()?;
    if held.item != ITEM_SHEARS || held.count != 1 || held.durability.unwrap_or(0) == 0 {
        return None;
    }
    let count = mob.take_wool()?;
    let tool_broke = damage_held_tool(player, registry);
    Some(Shearing {
        wool: ItemStack::new(registry, ITEM_WOOL, count),
        tool_broke,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrazeRequest {
    mob_id: u64,
    pos: IVec3,
    from: BlockId,
    to: BlockId,
}

/// Candidate only at a real AI graze decision. Reject non-resident voxels,
/// swimming and grazing through a gap. The runtime commits after AI.
pub(crate) fn graze_request(mob: &Mob, world: &World) -> Option<GrazeRequest> {
    if !mob.is_sheared()
        || mob.kind != MobKind::Sheep
        || mob.eco_id.is_some()
        || mob.is_juvenile()
        || mob.state != MobState::Graze
        || !mob.health.is_finite()
        || mob.health <= 0.0
        || !mob.pos.x.is_finite()
        || !mob.pos.y.is_finite()
        || !mob.pos.z.is_finite()
    {
        return None;
    }
    let feet = (mob.pos + Vec3::new(0.0, 0.025, 0.0)).block_pos();
    if (mob.pos.y - feet.y as f32).abs() > 0.025
        || !(1..crate::chunk::WORLD_HEIGHT).contains(&feet.y)
        || !world.is_resident(feet)
    {
        return None;
    }
    let floor = feet + IVec3::new(0, -1, 0);
    let (pos, from, to) = match world.get_block(feet) {
        TALL_GRASS
            if world
                .collision_top(floor)
                .is_some_and(|y| y >= feet.y as f32) =>
        {
            (feet, TALL_GRASS, AIR)
        }
        AIR if world.get_block(floor) == GRASS => (floor, GRASS, DIRT),
        _ => return None,
    };
    Some(GrazeRequest {
        mob_id: mob.id,
        pos,
        from,
        to,
    })
}

/// Apply a queued request atomically; already eaten/replaced turf, displaced
/// sheep, and stale requests leave the sheep shorn. Return cell for remeshing.
pub fn apply_graze(mobs: &mut [Mob], world: &mut World, request: GrazeRequest) -> Option<IVec3> {
    let mob = mobs.iter_mut().find(|m| m.id == request.mob_id)?;
    if graze_request(mob, world)? != request {
        return None;
    }
    let from = world.registry.get(request.from);
    let to = world.registry.get(request.to);
    if (from.opaque, from.light_attenuation, from.emission)
        == (to.opaque, to.light_attenuation, to.emission)
    {
        world.set_block_quiet(request.pos, request.to);
    } else {
        world.set_block(request.pos, request.to);
    }
    mob.restore_sheared(false);
    Some(request.pos)
}
