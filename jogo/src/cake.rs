//! Fatias do bolo são estados do bloco, persistidos junto ao chunk.
use crate::block::{cake_bites, cake_block, AIR, CAKE};
use crate::chunk::WORLD_HEIGHT;
use crate::math::IVec3;
use crate::survival::{SurvivalState, MAX_HUNGER};
use crate::world::World;

pub const SLICES: u8 = 7;
pub const HUNGER_PER_SLICE: f32 = 2.0;
pub const SATURATION_PER_SLICE: f32 = 0.4;

pub fn place(world: &mut World, pos: IVec3) -> bool {
    if !(1..WORLD_HEIGHT).contains(&pos.y)
        || !world.is_resident(pos)
        || !world.get_block(pos).is_air()
        || !world.is_solid(IVec3::new(pos.x, pos.y - 1, pos.z))
    {
        return false;
    }
    world.set_block(pos, CAKE);
    true
}

/// One accepted interaction creates one bite. The world itself is authoritative;
/// a stale targeting result cannot supply old cake state or overwrite a block.
pub fn eat(world: &mut World, player: &mut SurvivalState, pos: IVec3) -> bool {
    let current=world.get_block(pos);
    let Some(bites)=cake_bites(current) else{return false;};
    consume_slice(world,player,pos,current,bites)
}

pub(crate) fn consume_slice(world:&mut World,player:&mut SurvivalState,pos:IVec3,current:crate::block::BlockId,bites:u8)->bool{
    if world.get_block(pos)!=current||bites>=SLICES{return false;}
    if player.mode.is_creative()
        || !player.health.is_finite()
        || player.health <= 0.0
        || !player.hunger.is_finite()
        || !player.saturation.is_finite()
        || player.hunger >= MAX_HUNGER
    {
        return false;
    }
    let next = cake_block(bites + 1).unwrap_or(AIR);
    let src = world.registry.get(current);
    let dst = world.registry.get(next);
    if (src.opaque, src.light_attenuation, src.emission)
        == (dst.opaque, dst.light_attenuation, dst.emission)
    {
        world.set_block_quiet(pos, next);
    } else {
        world.set_block(pos, next);
    }
    player.hunger = (player.hunger + HUNGER_PER_SLICE).min(MAX_HUNGER);
    player.saturation = (player.saturation + SATURATION_PER_SLICE).min(player.hunger);
    true
}
