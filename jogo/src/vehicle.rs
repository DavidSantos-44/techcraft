//! Colisão, mira e assento compartilhados por veículos do jogador.
use crate::{
    block::is_lava,
    math::{Aabb, IVec3, Vec3},
    physics::{EYE_HEIGHT, PLAYER_HALF_WIDTH, PLAYER_HEIGHT},
    world::World,
};
pub(crate) fn finite(p: Vec3) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}

pub(crate) fn player_box(pos: Vec3) -> Aabb {
    body(pos, PLAYER_HALF_WIDTH, PLAYER_HEIGHT)
}

pub(crate) fn body(pos: Vec3, half: f32, height: f32) -> Aabb {
    Aabb {
        min: pos - Vec3::new(half, 0., half),
        max: pos + Vec3::new(half, height, half),
    }
}

pub(crate) fn blocked(world: &World, bounds: Aabb, lava: bool) -> bool {
    blocked_except_rail_support(world, bounds, lava, None)
}

pub(crate) fn blocked_except_rail_support(
    world: &World,
    bounds: Aabb,
    lava: bool,
    support: Option<IVec3>,
) -> bool {
    blocked_inner(world,bounds,lava,support,false)
}

#[cfg(feature="qa-lily-pad")]
pub(crate) fn blocked_boat_hull(world:&World,bounds:Aabb)->bool {
    blocked_inner(world,bounds,true,None,true)
}

fn blocked_inner(world:&World,bounds:Aabb,lava:bool,support:Option<IVec3>,ignore_lily:bool)->bool {
    #[cfg(not(feature="qa-lily-pad"))]
    let _=ignore_lily;
    let min = bounds.min.block_pos();
    let max = (bounds.max - Vec3::new(1e-5, 1e-5, 1e-5)).block_pos();
    for z in min.z..=max.z {
        for x in min.x..=max.x {
            for y in min.y..=max.y {
                let pos = IVec3::new(x, y, z);
                if !world.is_resident(pos)
                    || (lava && is_lava(world.get_block(pos)))
                    || world.collision_boxes(pos).into_iter().any(|b| {
                        #[cfg(feature="qa-lily-pad")]
                        if ignore_lily&&world.get_block(pos)==crate::block::LILY_PAD{
                            let base=Vec3::new(pos.x as f32,pos.y as f32,pos.z as f32);
                            let [x0,y0,z0]=crate::lily_pad::MIN;let [x1,y1,z1]=crate::lily_pad::MAX;
                            if b.min==base+Vec3::new(x0,y0,z0)&&b.max==base+Vec3::new(x1,y1,z1){return false;}
                        }
                        b.intersects(bounds)
                            && !support
                                .map(Aabb::block)
                                .is_some_and(|s| s.min == b.min && s.max == b.max)
                    })
                {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn target(
    world: &World,
    eye: Vec3,
    dir: Vec3,
    reach: f32,
    entities: impl Iterator<Item = (u32, Vec3, Aabb)>,
) -> Option<u32> {
    if !finite(eye) || !finite(dir) || !reach.is_finite() || reach <= 0.0 || dir.length() < 1e-5 {
        return None;
    }
    let dir = dir.normalized();
    let reach = reach.min(6.0);
    let wall =
        crate::raycast::raycast_collision(world, eye, dir, reach).map_or(reach, |hit| hit.distance);
    entities
        .filter(|(_, pos, _)| world.is_resident(pos.block_pos()))
        .filter_map(|(id, _, aabb)| {
            crate::endgame::ray_hit_aabb(aabb, eye, dir, wall)
                .filter(|distance| *distance < wall)
                .map(|distance| (distance, id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| id)
}

pub(crate) fn can_board(world: &World, seat: Vec3, player: Vec3, reach: f32) -> bool {
    if !finite(player) || (player - seat).length() > reach || blocked(world, player_box(seat), true)
    {
        return false;
    }
    let from = player + Vec3::new(0., EYE_HEIGHT, 0.);
    let delta = seat - from;
    let dist = delta.length();
    dist <= 1e-5
        || !crate::raycast::raycast_collision(world, from, delta.normalized(), dist)
            .is_some_and(|hit| hit.distance < dist - 1e-4)
}

/// Procura chão a um passo e, opcionalmente, um tipo de líquido.
pub(crate) fn dismount(
    world: &World,
    center: Vec3,
    offsets: &[f32],
    allow_water: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    dismount_toward(
        world,
        center,
        offsets,
        [(1.2, 0.), (-1.2, 0.), (0., 1.2), (0., -1.2)],
        allow_water,
    )
}

pub(crate) fn dismount_toward<const N: usize>(
    world: &World,
    center: Vec3,
    offsets: &[f32],
    directions: [(f32, f32); N],
    allow_water: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let mut water = None;
    for &dy in offsets {
        for (dx, dz) in directions {
            let test = center + Vec3::new(dx, dy, dz);
            let aabb = player_box(test);
            let path_from = center + Vec3::new(0., dy.max(0.), 0.);
            let path_to = Vec3::new(test.x, path_from.y, test.z);
            if blocked(world, aabb, true)
                || (1..=4).any(|i| {
                    blocked(
                        world,
                        player_box(center + (path_from - center) * (i as f32 / 4.)),
                        true,
                    )
                })
                || (1..=4).any(|i| {
                    blocked(
                        world,
                        player_box(path_from + (path_to - path_from) * (i as f32 / 4.)),
                        true,
                    )
                })
            {
                continue;
            }
            let foot = Aabb {
                min: aabb.min + Vec3::new(0., -0.20, 0.),
                max: Vec3::new(aabb.max.x, aabb.min.y, aabb.max.z),
            };
            if blocked(world, foot, false) {
                return Some(test);
            }
            if water.is_none() && allow_water(test) {
                water = Some(test);
            }
        }
    }
    water
}
