//! Interação compartilhada: baia de crescimento e corte pelo jogador.
use crate::{block::{BlockId, PUMPKIN, CARVED_PUMPKIN_FIRST, JACK_O_LANTERN_FIRST},
    item::{ItemRegistry, ItemStack, ITEM_PUMPKIN_SEEDS, ITEM_SHEARS}, math::{IVec3,Vec3},
    survival::{damage_held_tool, SurvivalState}, world::World};

pub fn block_for_face(lit:bool, facing:u8)->BlockId {
    let base=if lit {JACK_O_LANTERN_FIRST}else{CARVED_PUMPKIN_FIRST};
    BlockId(base.0+u16::from(facing%4))
}
pub fn face(id:BlockId)->Option<(bool,u8)> {
    for (base,lit) in [(CARVED_PUMPKIN_FIRST,false),(JACK_O_LANTERN_FIRST,true)] {
        if (base.0..base.0+4).contains(&id.0) {return Some((lit,(id.0-base.0) as u8));}
    }
    None
}
pub fn placement_face(look: Vec3)->u8 {crate::block::facing_from_look(look)^1}

/// Face da malha para o bloco orientado; tiling lateral não muda.
pub fn front_tile(id:BlockId,axis:usize,sign:i32)->Option<u16>{
    let (lit,facing)=face(id)?;
    let (x,z)=crate::block::facing_offset(facing);
    if (axis==0&&sign==x)||(axis==2&&sign==z){
        Some(if lit {crate::texture::TILE_JACK_FACE}else{crate::texture::TILE_CARVED_PUMPKIN_FACE})
    } else {None}
}

/// Custa um uso de tesoura em Sobrevivência, usando o desgaste e o
/// encantamento existentes. Um segundo corte no mesmo bloco é inerte.
pub fn carve(world:&mut World, pos:IVec3, normal:IVec3, look:Vec3,
    player:&mut SurvivalState, items:&ItemRegistry)->Option<ItemStack>{
    let held=player.inventory.held()?;
    if held.item!=ITEM_SHEARS || held.count!=1 || held.durability.unwrap_or(0)==0
        || world.get_block(pos)!=PUMPKIN { return None; }
    let facing=match (normal.x,normal.z) {
        (1,0)=>2,(-1,0)=>3,(0,1)=>1,(0,-1)=>0,
        _=>placement_face(look),
    };
    // Mesmo bloqueio de iluminação; a casca invalida a malha.
    world.set_block_quiet(pos,block_for_face(false,facing));
    damage_held_tool(player,items);
    Some(ItemStack::new(items,ITEM_PUMPKIN_SEEDS,4))
}
