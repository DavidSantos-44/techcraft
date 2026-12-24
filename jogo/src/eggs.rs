//! Sorteio por impacto de ovo, separado da física de voo e do render.
//! Mojang: https://www.minecraft.net/de-de/article/taking-inventory--egg
/// O primeiro sorteio é 1/8; o ramo raro usa bits distintos, de modo
/// que uma única quebra dá 0, 1 ou 4 pintinhos (nunca 2 ou 3).
pub fn hatch_count(roll: u64) -> u8 {
    if roll & 7 != 0 { 0 }
    else if (roll >> 3) & 31 == 0 { 4 }
    else { 1 }
}

/// Mistura estável, sem alocação. A casca deve fornecer nonce diferente
/// por ovo, inclusive para lançamentos repetidos no mesmo voxel.
pub fn hatch_roll(seed: u64, nonce: u64) -> u64 {
    let mut mixed = seed ^ nonce.wrapping_mul(0x9e3779b97f4a7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d049bb133111eb);
    mixed ^ (mixed >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ramos_exatos_sem_disfarcar_quatro_em_um() {
        let mut bins = [0;5];
        for roll in 0..256 { bins[hatch_count(roll) as usize] +=1; }
        assert_eq!(bins, [224,31,0,0,1]);
    }
    #[test]
    fn sorteio_repetivel_nao_depende_da_posicao_do_impacto() {
        let a: Vec<_> = (1..100).map(|n|hatch_roll(42,n)).collect();
        assert_eq!(a,(1..100).map(|n|hatch_roll(42,n)).collect::<Vec<_>>());
        let b = a.iter().copied().collect::<std::collections::HashSet<_>>();
        assert_eq!(a.len(),b.len());
    }
}

use crate::{breeding::{AnimalAge,GROW_TICKS},endgame::ray_hit_aabb,math::{IVec3,Vec3},mobs::{Mob,MobKind},world::World};

pub fn struck_mob(mobs:&[Mob], world:&World, from:Vec3, to:Vec3) -> Option<usize> {
    let delta = to-from;
    let dist = delta.length();
    if dist <= f32::EPSILON { return None; }
    let dir = delta * dist.recip();
    let wall = crate::raycast::raycast(world,from,dir,dist).map_or(dist,|h|h.distance);
    mobs.iter().enumerate().filter(|(_,m)|m.health>0.0 && world.is_resident(m.pos.block_pos()))
        .filter_map(|(i,m)|ray_hit_aabb(m.aabb(),from,dir,wall).filter(|&d|d<wall).map(|d|(i,d)))
        .min_by(|a,b|a.1.total_cmp(&b.1)).map(|(i,_)|i)
}

/// Resolve apenas no impacto. A cria precisa caber e o destino tem de estar
/// residente; se não há espaço junto ao impacto não entra em rocha.
pub fn hatch(mobs:&mut Vec<Mob>, world:&World, impact:Vec3, roll:u64, now:u64) -> usize {
    let n=usize::from(hatch_count(roll));
    if n==0 || !world.is_resident(impact.block_pos()) { return 0; }
    let spare=crate::farm_save::CAP.saturating_sub(mobs.iter().filter(|m|m.farm_kept).count());
    if spare==0 { return 0; }
    let base=impact.block_pos();
    let mut id=(1<<63)|1|hatch_roll(roll,now);
    let start = mobs.len();
    for _ in 0..n.min(spare) {
        while mobs.iter().any(|m|m.id==id) { id=id.wrapping_add(2)|(1<<63); }
        let mut chick=Mob::new(MobKind::Chicken,impact,id);
        chick.id=id;
        chick.farm_kept=true;
        chick.breeding=AnimalAge::Juvenile{until:now.saturating_add(GROW_TICKS)};
        let placement = [(0,0,0),(0,1,0),(1,0,0),(-1,0,0),(0,0,1),(0,0,-1)]
            .into_iter().any(|(dx,dy,dz)|{
                let at=base+IVec3::new(dx,dy,dz);
                if !world.is_resident(at) || crate::block::is_water(world.get_block(at)) || world.get_block(at) == crate::block::LAVA { return false; }
                chick.pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
                let bb=chick.aabb();
                let min=bb.min.block_pos(); let max=bb.max.block_pos();
                (min.x..=max.x).all(|x|(min.y..=max.y).all(|y|(min.z..=max.z).all(|z|{
                    let cell=IVec3::new(x,y,z);
                    world.is_resident(cell) && !world.collision_boxes(cell).into_iter().any(|b|b.intersects(bb))
                })))
            });
        if !placement { break; }
        mobs.push(chick);
    }
    mobs.len()-start
}
