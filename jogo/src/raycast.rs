//! Raycast voxel (algoritmo DDA de Amanatides & Woo): anda de célula em
//! célula até acertar um bloco. É o que decide onde quebrar/colocar.

use crate::block::BlockId;
use crate::math::{IVec3, Vec3};
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// Bloco acertado.
    pub block: IVec3,
    /// Normal da face acertada (onde um bloco novo seria colocado).
    pub normal: IVec3,
    pub id: BlockId,
    pub distance: f32,
}

impl RayHit {
    pub fn place_pos(&self) -> IVec3 {
        self.block + self.normal
    }
}

/// Atira um raio a partir de `origin` na direção `dir` (não precisa estar
/// normalizada). Ignora ar, água e lava; tocha (não sólida) é mirável,
/// para poder quebrar/recuperar. Retorna `None` se passar de `max_dist`.
pub fn raycast(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
    raycast_blocks(world, origin, dir, max_dist, false)
}

/// Seleção de bloco pelo jogador (uso/colocação/mineração).
/// O alçapão fino só ocupa sua folha, sem alterar os raios legados.
pub fn raycast_selection(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
    raycast_blocks(world, origin, dir, max_dist, true)
}

fn raycast_blocks(world: &World, origin: Vec3, dir: Vec3, max_dist: f32, trapdoor: bool) -> Option<RayHit> {
    let mut shape_normal = None;
    let mut hit = trace(world, origin, dir, max_dist, |cell, id, dir, entry, exit| {
        #[cfg(any(all(test,feature="qa-composter-shape"),feature="qa-composter-runtime"))]
        if id==crate::block::COMPOSTER {
            if let Some(level)=world.qa_composter.as_ref().and_then(|r|r.analog(world,cell)){
                let (distance,face)=crate::composter_shape::selection_ray(cell,level,origin,dir,max_dist)?;
                if distance<entry-1e-5||distance>exit+1e-5{return None;}
                shape_normal=Some(face);return Some(distance);
            }
        }
        #[cfg(feature="qa-composter-common-shape")]
        if id==crate::block::COMPOSTER {
            if let Some(state)=world.common_composter_state(cell){
                let (distance,face)=crate::composter_shape::selection_ray(cell,state.level(),origin,dir,max_dist)?;
                if distance<entry-1e-5||distance>exit+1e-5{return None;}
                shape_normal=Some(face);return Some(distance);
            }
        }
        // As caixas de lajes e alçapões cabem na pilha.
        let shape = if let Some(s)=crate::cocoa::State::from_id(id){
            let (a,b)=s.bounds();let off=Vec3::new(cell.x as f32,cell.y as f32,cell.z as f32);
            Some(crate::math::Aabb{min:off+Vec3::new(a[0],a[1],a[2]),max:off+Vec3::new(b[0],b[1],b[2])})
        }else if let Some(sign)=crate::sign::SignPose::from_id(id){
            let (a,b)=sign.selection();let off=Vec3::new(cell.x as f32,cell.y as f32,cell.z as f32);
            Some(crate::math::Aabb{min:off+Vec3::new(a[0],a[1],a[2]),max:off+Vec3::new(b[0],b[1],b[2])})
        }else if let Some(half @ 0..=1) = crate::block::slab_half(id) {
            let mut shape = crate::math::Aabb::block(cell);
            if half == 0 { shape.max.y -= 0.5; }
            else { shape.min.y += 0.5; }
            Some(shape)
        } else if let Some((a,b))=crate::block::chain_bounds(id){
            let off=Vec3::new(cell.x as f32,cell.y as f32,cell.z as f32);
            Some(crate::math::Aabb{min:off+Vec3::new(a[0],a[1],a[2]),max:off+Vec3::new(b[0],b[1],b[2])})
        } else if trapdoor {
            crate::block::trapdoor_bounds(id).map(|(a,b)| {
                let off = Vec3::new(cell.x as f32,cell.y as f32,cell.z as f32);
                crate::math::Aabb { min: off + Vec3::new(a[0],a[1],a[2]), max: off + Vec3::new(b[0],b[1],b[2]) }
            })
        } else { None };
        #[cfg(feature="qa-camaras")]
        let shape = shape.or_else(|| crate::camara_desafio::folha(id).map(|(a,b)| {
            let off = Vec3::new(cell.x as f32,cell.y as f32,cell.z as f32);
            crate::math::Aabb { min: off+Vec3::new(a[0],a[1],a[2]), max: off+Vec3::new(b[0],b[1],b[2]) }
        }));
        #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
        let shape=shape.or_else(||crate::stonecutter_station_qa::shape_at(id,cell));
        #[cfg(feature="qa-stonecutter-native")]
        let shape=shape.or_else(||crate::stonecutter_native::shape_at(id,cell));
        if let Some(box_shape) = shape {
            let distance = crate::endgame::ray_hit_aabb(box_shape,origin,dir,max_dist)
                .filter(|d| *d >= entry - 1e-5 && *d <= exit + 1e-5)?;
            // A face real pode estar dentro da célula (topo/face de
            // baixo em y+0,5), diferente da borda cruzada pelo DDA.
            let o = [origin.x,origin.y,origin.z];
            let d = [dir.x,dir.y,dir.z];
            let lo = [box_shape.min.x,box_shape.min.y,box_shape.min.z];
            let hi = [box_shape.max.x,box_shape.max.y,box_shape.max.z];
            let mut best = 0.0;
            for axis in 0..3 {
                let approach = d[axis].abs();
                if approach <= best || approach < 1e-8 { continue; }
                let plane = if d[axis] > 0.0 { lo[axis] } else { hi[axis] };
                if ((plane - o[axis]) * (1.0 / d[axis]) - distance).abs() <= 1e-5 {
                    let sign=if d[axis] > 0.0 { -1 } else { 1 };
                    shape_normal=Some(match axis {
                        0=>IVec3::new(sign,0,0), 1=>IVec3::new(0,sign,0), _=>IVec3::new(0,0,sign)
                    });
                    best=approach;
                }
            }
            return Some(distance);
        }
        #[cfg(feature="qa-vine-native")]
        if let Some(v)=crate::vine_native::Vine::from_block(id){
            let (d,side)=crate::vine_native::ray_selection(v,cell,origin,dir,max_dist)?;
            if d<entry-1e-5||d>exit+1e-5{return None;}
            let off=side.offset();shape_normal=Some(IVec3::new(-off.x,-off.y,-off.z));
            return Some(d);
        }
        if let Some(facing)=crate::block::ladder_facing(id) {
            let (a,b)=crate::block::ladder_bounds(facing);
            let off=Vec3::new(cell.x as f32,cell.y as f32,cell.z as f32);
            let bounds=crate::math::Aabb{min:off+Vec3::new(a[0],a[1],a[2]),max:off+Vec3::new(b[0],b[1],b[2])};
            return crate::endgame::ray_hit_aabb(bounds,origin,dir,max_dist)
                .filter(|&d| d>=entry-1e-5 && d<=exit+1e-5);
        }
        (!id.is_air()
            && id != crate::block::WATER
            && id != crate::block::LAVA
            && !crate::block::is_portal(id)
            && !crate::block::is_final_portal(id)).then_some(entry)
    })?;
    hit.normal=shape_normal.unwrap_or(hit.normal);
    Some(hit)
}

/// Trilha de recipiente: fluxo não é fonte e não tapa a fonte que
/// vem a seguir. O primeiro sólido/mirável ainda encerra o raio.
pub(crate) fn raycast_fluid_source(
    world: &World, origin: Vec3, dir: Vec3, max_dist: f32,
) -> Option<RayHit> {
    let hit = trace(world, origin, dir, max_dist, |cell, id, _, entry, _| {
        if !world.is_resident(cell) { return Some(entry); }
        if let Some((_, level, falling)) = crate::block::fluid_info(id) {
            return (level == 0 && !falling).then_some(entry);
        }
        (!id.is_air() && !crate::block::is_portal(id) && !crate::block::is_final_portal(id)).then_some(entry)
    })?;
    (world.is_resident(hit.block)
        && crate::block::fluid_info(hit.id).is_some_and(|(_, level, falling)| level == 0 && !falling))
        .then_some(hit)
}

/// Primeiro fluido atingido na altura real do seu bloco. A
/// casca do barco usa isto também para água corrente.
pub(crate) fn raycast_fluid_surface(
    world: &World, origin: Vec3, dir: Vec3, max_dist: f32,
) -> Option<RayHit> {
    trace(world, origin, dir, max_dist, |cell, id, dir, entry, exit| {
        if !world.is_resident(cell) { return Some(entry); }
        let h = crate::block::fluid_height(id)?;
        let mut shape = crate::math::Aabb::block(cell);
        shape.max.y = shape.min.y + h;
        crate::endgame::ray_hit_aabb(shape, origin, dir, max_dist)
            .filter(|distance| *distance >= entry - 1e-5 && *distance <= exit + 1e-5)
    })
}

/// Raio de projétil: ignora decoração sem colisão e não sai da região carregada.
pub(crate) fn raycast_pearl(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
    trace(world, origin, dir, max_dist, |_, id, _, entry, _| {
        (id == crate::block::END_GATEWAY || world.registry.get(id).solid).then_some(entry)
    })
}

/// QA swept block segment. Partial shapes use the canonical collision
/// boxes; an absent chunk is surfaced separately by the caller.
#[cfg(feature="qa-pearl-kinematics")]
pub(crate) fn raycast_pearl_kinematics_block(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
    trace(world, origin, dir, max_dist, |cell,id,dir,entry,exit| {
        if !world.is_resident(cell) || id==crate::block::END_GATEWAY {
            return Some(entry);
        }
        #[cfg(feature="qa-pearl-end-transit-native")] if id==crate::block::FINAL_PORTAL{return None;}
        world.collision_boxes(cell).into_iter()
            .filter_map(|shape|crate::endgame::ray_hit_aabb(shape,origin,dir,max_dist))
            .filter(|distance| *distance>=entry-1e-5&&*distance<=exit+1e-5)
            .min_by(f32::total_cmp)
    })
}

pub fn raycast_solid(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
    trace(world, origin, dir, max_dist, |cell, _, _, entry, _| {
        (!world.is_resident(cell) || world.is_solid(cell)).then_some(entry)
    })
}

/// O mesmo DDA na geometria de colisão: portas, cercas e lajes só
/// bloqueiam a parte ocupada. Chunk ausente termina a trajetória.
pub fn raycast_collision(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
    let mut surface_normal = None;
    let mut hit = trace(world, origin, dir, max_dist, |cell, _, dir, entry, exit| {
        if !world.is_resident(cell) {
            return Some(entry);
        }
        let (distance, shape) = world.collision_boxes(cell).into_iter()
            .filter_map(|shape| crate::endgame::ray_hit_aabb(shape, origin, dir, max_dist).map(|d| (d, shape)))
            .filter(|&(distance, _)| distance >= entry - 1e-5 && distance <= exit + 1e-5)
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let p = origin + dir * distance;
        surface_normal = [
            (dir.x, p.x - shape.min.x, IVec3::new(-1, 0, 0)),
            (-dir.x, p.x - shape.max.x, IVec3::new(1, 0, 0)),
            (dir.y, p.y - shape.min.y, IVec3::new(0, -1, 0)),
            (-dir.y, p.y - shape.max.y, IVec3::new(0, 1, 0)),
            (dir.z, p.z - shape.min.z, IVec3::new(0, 0, -1)),
            (-dir.z, p.z - shape.max.z, IVec3::new(0, 0, 1)),
        ].into_iter().filter(|&(approach, error, _)| approach > 0.0 && error.abs() < 1e-4)
            .max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, _, normal)| normal);
        Some(distance)
    })?;
    hit.normal = surface_normal.unwrap_or(hit.normal);
    Some(hit)
}

/// Experimental VISUAL material subset for the separately signed Trial
/// detector room. Only official 1.21.1 shapes proved in the diagnostic:
/// AIR/GLASS empty; STONE/yellow wool/MATRIZ full. Any unknown material,
/// absent chunk, inside hit, boundary or zero-length tie refuses.
#[cfg(feature="qa-omen-visual14")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum TrialVisualHit { Matrix, Obstructed, Unknown }
#[cfg(feature="qa-omen-visual14")]
pub(crate) fn trial_visual_known_ray(w:&World,eye:Vec3,target:IVec3)->(TrialVisualHit,u16){
    use crate::{block::{AIR,GLASS,STONE},camara_desafio::MATRIZ,dye_palette::DyeColor};
    if !crate::vehicle::finite(eye)||!w.is_resident(target)||w.get_block(target)!=MATRIZ
        ||[eye.x,eye.y,eye.z].into_iter().any(|v|(v-v.round()).abs()<1e-4){
        return (TrialVisualHit::Unknown,0);
    }
    let center=Vec3::new(target.x as f32+0.5,target.y as f32+0.5,target.z as f32+0.5);
    let d=center-eye;let reach=d.length();
    // Defensive bound only; integer strict-14 admission happens before
    // this query, and the player's eye offset stays within that bound.
    if !reach.is_finite()||reach<0.01||reach>20.0{return (TrialVisualHit::Unknown,0);}
    let mut unknown=false;let mut visited=0u16;
    let hit=trace(w,eye,d,reach,|cell,id,_,entry,exit|{
        visited=visited.saturating_add(1);
        if !w.is_resident(cell)||exit-entry<1e-4{
            unknown=true;return Some(entry);
        }
        if matches!(id,AIR|GLASS){return None;}
        if (matches!(id,STONE|MATRIZ)||id==DyeColor::Yellow.block())&&entry>1e-4{return Some(entry);}
        unknown=true;Some(entry)
    });
    if unknown{return (TrialVisualHit::Unknown,visited);}
    let result=match hit{
        Some(h)if h.block==target=>TrialVisualHit::Matrix,
        Some(_)=>TrialVisualHit::Obstructed,
        None=>TrialVisualHit::Unknown,
    };
    (result,visited)
}

#[cfg(all(test,feature="qa-omen-visual14"))]
#[test]
fn trial_visual14_actual_query_unknown_corner_partial_and_unloaded(){
    use crate::{block::{AIR,STONE_SLAB_BOTTOM},camara_desafio::MATRIZ,chunk::{Chunk,ChunkPos}};
    let mut w=World::new(1);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let p=IVec3::new(3,100,3);w.set_block_quiet(p,MATRIZ);
    assert_eq!(trial_visual_known_ray(&w,Vec3::new(1.5,100.5,1.5),p).0,TrialVisualHit::Unknown);
    assert_eq!(trial_visual_known_ray(&w,Vec3::new(1.0,100.5,1.5),p).0,TrialVisualHit::Unknown);
    let q=IVec3::new(17,100,20);w.insert_chunk(Chunk::new(ChunkPos::new(1,1)));w.set_block_quiet(q,MATRIZ);
    let eye=Vec3::new(14.5,100.5,14.6);
    assert_eq!(trial_visual_known_ray(&w,eye,q).0,TrialVisualHit::Unknown);
    w.insert_chunk(Chunk::new(ChunkPos::new(0,1)));
    assert_eq!(trial_visual_known_ray(&w,eye,q).0,TrialVisualHit::Matrix);
    w.set_block_quiet(IVec3::new(15,100,16),STONE_SLAB_BOTTOM);
    assert_eq!(trial_visual_known_ray(&w,eye,q).0,TrialVisualHit::Unknown);
    w.set_block_quiet(IVec3::new(15,100,16),AIR);
    assert_eq!(trial_visual_known_ray(&w,eye,q).0,TrialVisualHit::Matrix);
    println!("TRIAL_VISUAL14_RAY_FAIL_CLOSED_OK corner=1 boundary=1 unloaded=1 partial=1 resident_clear=2");
}

/// Colocação sobre trilho: testa a lâmina real, inclusive os 1/16
/// da rampa acima do voxel baixo. Não troca a mira geral de blocos.
pub fn raycast_rail(world: &World, origin: Vec3, dir: Vec3, reach: f32) -> Option<RayHit> {
    use crate::block::{facing_offset, is_rail, rail_shape_at, RailShape, RAIL_BASE_HEIGHT};
    if !crate::vehicle::finite(origin) || !crate::vehicle::finite(dir) || !reach.is_finite() || reach <= 0.0 {
        return None;
    }
    let reach = reach.min(6.0);
    let obstruction = raycast_collision(world, origin, dir, reach).map_or(reach + 1e-5, |wall| wall.distance);
    let mut chosen = None;
    let mut hit = trace(world, origin, dir, reach, |cell, _, dir, entry, exit| {
        if entry >= obstruction { return None; }
        let mut nearest = None;
        for y in [cell.y, cell.y - 1] {
            let base = IVec3::new(cell.x, y, cell.z);
            if !is_rail(world.get_block(base)) { continue; }
            let shape = rail_shape_at(|[x,y,z]| world.get_block(IVec3::new(x,y,z)), [base.x,base.y,base.z]);
            if y != cell.y && !matches!(shape, RailShape::Ascending(_)) { continue; }
            let lx = origin.x - base.x as f32;
            let lz = origin.z - base.z as f32;
            let (sx, sz) = match shape {
                RailShape::Ascending(high) => facing_offset(high),
                _ => (0, 0),
            };
            let denom = dir.y - sx as f32 * dir.x - sz as f32 * dir.z;
            if denom.abs() < 1e-7 { continue; }
            let d = (base.y as f32 + RAIL_BASE_HEIGHT + shape.rise_at(lx,lz) - origin.y) / denom;
            if d >= entry - 1e-6 && d <= exit + 1e-6 && d >= 0.0 && d < obstruction
                && nearest.is_none_or(|(old,_)| d < old)
            {
                nearest = Some((d,base));
            }
        }
        if let Some((distance, base)) = nearest {
            chosen = Some(base);
            Some(distance)
        } else { None }
    })?;
    hit.block = chosen?;
    hit.id = world.get_block(hit.block);
    hit.normal = IVec3::new(0,1,0);
    Some(hit)
}

fn trace(
    world: &World, origin: Vec3, dir: Vec3, max_dist: f32,
    mut hit_distance: impl FnMut(IVec3, BlockId, Vec3, f32, f32) -> Option<f32>,
) -> Option<RayHit> {
    let dir = dir.normalized();
    if dir == Vec3::ZERO {
        return None;
    }
    let mut cell = origin.block_pos();
    let step = IVec3::new(
        if dir.x > 0.0 { 1 } else { -1 },
        if dir.y > 0.0 { 1 } else { -1 },
        if dir.z > 0.0 { 1 } else { -1 },
    );
    let delta = Vec3::new(
        if dir.x != 0.0 { (1.0 / dir.x).abs() } else { f32::INFINITY },
        if dir.y != 0.0 { (1.0 / dir.y).abs() } else { f32::INFINITY },
        if dir.z != 0.0 { (1.0 / dir.z).abs() } else { f32::INFINITY },
    );
    let frac = Vec3::new(
        origin.x - cell.x as f32,
        origin.y - cell.y as f32,
        origin.z - cell.z as f32,
    );
    let mut t_max = Vec3::new(
        if dir.x == 0.0 { f32::INFINITY } else if dir.x > 0.0 { (1.0 - frac.x) * delta.x } else { frac.x * delta.x },
        if dir.y == 0.0 { f32::INFINITY } else if dir.y > 0.0 { (1.0 - frac.y) * delta.y } else { frac.y * delta.y },
        if dir.z == 0.0 { f32::INFINITY } else if dir.z > 0.0 { (1.0 - frac.z) * delta.z } else { frac.z * delta.z },
    );

    let mut normal = IVec3::new(0, 0, 0);
    let mut t = 0.0f32;
    loop {
        let id = world.get_block(cell);
        let exit = t_max.x.min(t_max.y).min(t_max.z).min(max_dist);
        if let Some(distance) = hit_distance(cell, id, dir, t, exit) {
            return Some(RayHit { block: cell, normal, id, distance });
        }
        if t_max.x < t_max.y && t_max.x < t_max.z {
            cell.x += step.x;
            t = t_max.x;
            t_max.x += delta.x;
            normal = IVec3::new(-step.x, 0, 0);
        } else if t_max.y < t_max.z {
            cell.y += step.y;
            t = t_max.y;
            t_max.y += delta.y;
            normal = IVec3::new(0, -step.y, 0);
        } else {
            cell.z += step.z;
            t = t_max.z;
            t_max.z += delta.z;
            normal = IVec3::new(0, 0, -step.z);
        }
        if t > max_dist {
            return None;
        }
    }
}

/// Selected player interaction: deny unknown cells before the first known
/// collision. Unlike ordinary visual targeting, never spawn beyond a hole
/// in residency.
#[cfg(feature="qa-spawn-egg-farm")]
pub(crate) fn spawn_egg_unknown_distance(w:&World,origin:Vec3,dir:Vec3,max:f32)->Option<f32>{
    trace(w,origin,dir,max,|p,_,_,enter,_|(!w.is_resident(p)).then_some(enter)).map(|h|h.distance)
}
