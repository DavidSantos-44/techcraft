//! Construção: cama (2 blocos, dormir, spawn), porta de madeira
//! (2 de altura, abre/fecha), laje e escada (forma e colocação).
//!
//! Lógica pura sobre o `World`: quem lê o mouse/teclado e desenha é a
//! casca em `render`. Estados moram nas variantes de bloco (ver
//! `block.rs`), então tudo persiste no chunk/save sem mapa extra.

use crate::block::{
    bed_block, bed_facing, door_info, facing_offset, gate_info,
    is_bed, is_bed_head, slab_block, slab_info, stairs_block, stairs_info, trapdoor_info,
    BlockId, AIR, LANTERN, LANTERN_HANGING, WATER,
};
use crate::math::{IVec3, Vec3};
use crate::sky::DayCycle;
use crate::world::World;

fn replaceable(world: &World, pos: IVec3) -> bool {
    let id = world.get_block(pos);
    id.is_air() || id == WATER
}

fn supported(world: &World, pos: IVec3) -> bool {
    world.is_solid(IVec3::new(pos.x, pos.y - 1, pos.z))
}

// ---- cama ----

/// Coloca a cama com o pé em `foot` e a cabeça na direção `facing`.
/// Exige as duas células livres e com apoio embaixo.
pub fn place_bed(world: &mut World, foot: IVec3, facing: u8) -> bool {
    let (dx, dz) = facing_offset(facing);
    let head = IVec3::new(foot.x + dx, foot.y, foot.z + dz);
    if !replaceable(world, foot) || !replaceable(world, head) {
        return false;
    }
    if !supported(world, foot) || !supported(world, head) {
        return false;
    }
    world.set_block(foot, bed_block(false, facing));
    world.set_block(head, bed_block(true, facing));
    true
}

/// A outra metade da cama nesta posição, se o bloco for cama e a outra
/// metade ainda estiver lá.
pub fn bed_other_half(world: &World, pos: IVec3) -> Option<IVec3> {
    let id = world.get_block(pos);
    if !is_bed(id) {
        return None;
    }
    let (dx, dz) = facing_offset(bed_facing(id));
    let other = if is_bed_head(id) {
        IVec3::new(pos.x - dx, pos.y, pos.z - dz)
    } else {
        IVec3::new(pos.x + dx, pos.y, pos.z + dz)
    };
    if is_bed(world.get_block(other)) {
        Some(other)
    } else {
        None
    }
}

/// Posição de spawn ao dormir nesta cama: centro do pé, em cima dela.
pub fn bed_spawn(world: &World, pos: IVec3) -> Option<Vec3> {
    let id = world.get_block(pos);
    if !is_bed(id) {
        return None;
    }
    let foot = if is_bed_head(id) {
        bed_other_half(world, pos).unwrap_or(pos)
    } else {
        pos
    };
    Some(Vec3::new(foot.x as f32 + 0.5, foot.y as f32 + 0.6, foot.z as f32 + 0.5))
}

/// Há uma cama perto deste ponto? (respawn confere se ela ainda existe)
pub fn bed_exists_near(world: &World, point: Vec3) -> bool {
    let center = point.block_pos();
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                if is_bed(world.get_block(IVec3::new(center.x + dx, center.y + dy, center.z + dz)))
                {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepResult {
    Slept,
    /// Ainda é dia: "só dá para dormir à noite".
    Daytime,
    /// Monstro hostil perto demais.
    MonstersNearby,
}

/// Raio clássico de monstro que impede dormir.
pub const SLEEP_MONSTER_RADIUS: f32 = 8.0;
/// Hora de acordar (manhã, logo depois do nascer do sol).
pub const WAKE_TIME: f32 = 0.02;

/// Tenta dormir: só à noite e sem monstro hostil por perto. Dormir pula
/// direto para a manhã (sem animação nesta fase) — quem define o spawn
/// é a casca, com `bed_spawn`.
pub fn try_sleep(day: &mut DayCycle, hostile_near: bool) -> SleepResult {
    if day.is_day() {
        return SleepResult::Daytime;
    }
    if hostile_near {
        return SleepResult::MonstersNearby;
    }
    day.day_index=day.day_index.saturating_add(1);
    day.time_of_day = WAKE_TIME;
    SleepResult::Slept
}

/// Sono e registro de ponto são resultados distintos. No Overworld,
/// uma cama segura também pode registrar o ponto de dia, sem mexer no relógio.
pub fn use_bed_for_sleep(
    world: &World, bed: IVec3, day: &mut DayCycle, hostile_near: bool,
) -> Option<(SleepResult, Option<Vec3>)> {
    if world.dimension != crate::dimension::Dimension::Overworld || !is_bed(world.get_block(bed)) {
        return None;
    }
    let outcome = try_sleep(day, hostile_near);
    let spawn = match outcome {
        SleepResult::Slept => bed_spawn(world, bed),
        SleepResult::Daytime if !hostile_near => {
            let spawn = bed_spawn(world, bed)?;
            // Não cria pelo clique diurno um ponto em cama incompleta
            // ou dentro de um teto. A casca antiga não busca posição lateral.
            let other = bed_other_half(world, bed);
            let paired = other.is_some_and(|other| {
                let a = world.get_block(bed);
                let b = world.get_block(other);
                bed_facing(a) == bed_facing(b) && is_bed_head(a) != is_bed_head(b)
            });
            let body = crate::physics::Player::new(spawn).aabb();
            let center = spawn.block_pos();
            let clear = (center.y..=body.max.y.floor() as i32).all(|y| {
                !world.collision_boxes(IVec3::new(center.x,y,center.z))
                    .iter().any(|&shape| body.intersects(shape))
            });
            (paired && clear).then_some(spawn)
        }
        _ => None,
    };
    Some((outcome, spawn))
}

/// O spawn legado grava a cama pelo centro do pé e Y bloco+0,6.
/// Não infere pelo conteúdo do chunk: a cama original pode já ter sumido.
pub fn registered_bed_foot(spawn: Vec3) -> Option<IVec3> {
    if ![spawn.x,spawn.y,spawn.z].into_iter().all(f32::is_finite) {
        return None;
    }
    let cell = spawn.block_pos();
    if !(0..crate::chunk::WORLD_HEIGHT).contains(&cell.y) {
        return None;
    }
    let marker = Vec3::new(cell.x as f32+0.5,cell.y as f32+0.6,cell.z as f32+0.5);
    (marker == spawn).then_some(cell)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BedRespawnProbe {
    NotBed,
    /// Não residente não significa removida. A sonda não gera chunk.
    Unknown,
    Missing,
    Obstructed,
    Ready(Vec3),
}

fn respawn_body_clear(world:&World, p:Vec3)->bool {
    let body=crate::physics::Player::new(p).aabb();
    let pos=p.block_pos();
    let end=body.max.y.floor() as i32;
    if end >= crate::chunk::WORLD_HEIGHT || !world.is_resident(pos) {return false;}
    (pos.y..=end).all(|y| {
        let cell=IVec3::new(pos.x,y,pos.z);
        !crate::block::is_fluid(world.get_block(cell))
            && !world.collision_boxes(cell).iter().any(|&shape| body.intersects(shape))
    })
}

/// Valida apenas o pé registrado e sua outra metade. Não procura
/// camas substitutas nem faz I/O. A posição alternativa, se possível,
/// continua ao redor da cama válida e em piso residente.
pub fn probe_bed_respawn(world:&World, spawn:Vec3)->BedRespawnProbe {
    let Some(foot)=registered_bed_foot(spawn) else {return BedRespawnProbe::NotBed;};
    if !world.is_resident(foot) {return BedRespawnProbe::Unknown;}
    let id=world.get_block(foot);
    if !is_bed(id) || is_bed_head(id) {return BedRespawnProbe::Missing;}
    let facing=bed_facing(id);
    let (dx,dz)=facing_offset(facing);
    let head=IVec3::new(foot.x+dx,foot.y,foot.z+dz);
    if !world.is_resident(head) {return BedRespawnProbe::Unknown;}
    if world.get_block(head)!=bed_block(true,facing) {return BedRespawnProbe::Missing;}
    if respawn_body_clear(world,spawn) {return BedRespawnProbe::Ready(spawn);}
    let mut pending_neighbors = false;
    for origin in [foot,head] {
        for (x,z) in [(-dz,dx),(dz,-dx),(-dx,-dz),(dx,dz),(-dx-dz,-dz+dx),(-dx+dz,-dz-dx),(dx-dz,dz+dx),(dx+dz,dz-dx)] {
            let spot=IVec3::new(origin.x+x,origin.y,origin.z+z);
            if spot==foot || spot==head {continue;}
            if !world.is_resident(spot) {pending_neighbors = true; continue;}
            let floor=IVec3::new(spot.x,spot.y-1,spot.z);
            let support=world.get_block(floor);
            // Não vira outra cama ou um bloco perigoso na coluna.
            if !crate::block::is_full_cube(support) || !world.is_solid(floor)
                || matches!(support,crate::block::CACTUS) {continue;}
            let landing=Vec3::new(spot.x as f32+0.5,spot.y as f32,spot.z as f32+0.5);
            if respawn_body_clear(world,landing) {return BedRespawnProbe::Ready(landing);}
        }
    }
    if pending_neighbors {BedRespawnProbe::Unknown} else {BedRespawnProbe::Obstructed}
}

// ---- porta ----

/// Coloca a porta com a metade de baixo em `lower` (2 de altura).
/// Exige as duas células livres e apoio embaixo.
pub fn place_door(world: &mut World, lower: IVec3, facing: u8) -> bool {
    place_door_like(world, lower, facing, crate::block::DOOR_LOWER_CLOSED)
}

/// Porta da espécie do modelo (carvalho ou pálida).
pub fn place_door_like(world: &mut World, lower: IVec3, facing: u8, template: BlockId) -> bool {
    let upper = IVec3::new(lower.x, lower.y + 1, lower.z);
    if !replaceable(world, lower) || !replaceable(world, upper) {
        return false;
    }
    if !full_floor_face_supported(world, lower + IVec3::new(0, -1, 0)) {
        return false;
    }
    let powered = crate::redstone::power_at(world, lower) > 0 || crate::redstone::power_at(world, upper) > 0;
    use crate::block::door_block_like;
    world.set_block(lower, door_block_like(template, false, powered, facing, powered));
    world.set_block(upper, door_block_like(template, true, powered, facing, powered));
    true
}

/// Editar o piso de uma porta faz cair o par uma vez. Um vizinho
/// vertical incompatível não é parte desta porta e não será removido.
pub struct DoorSupportLoss {
    pub lower: IVec3,
    pub upper: Option<IVec3>,
    pub template: BlockId,
}

pub fn prune_door_at_support(world: &mut World, floor: IVec3) -> Option<DoorSupportLoss> {
    let lower = floor + IVec3::new(0, 1, 0);
    let (false, open, facing) = door_info(world.get_block(lower))? else { return None };
    if full_floor_face_supported(world, floor) { return None; }
    let upper = lower + IVec3::new(0, 1, 0);
    let matching = door_info(world.get_block(upper)) == Some((true, open, facing));
    let template = world.get_block(lower);
    world.set_block(lower, AIR);
    if matching { world.set_block(upper, AIR); }
    Some(DoorSupportLoss { lower, upper: matching.then_some(upper), template })
}

/// A outra metade da porta nesta posição.
pub fn door_other_half(world: &World, pos: IVec3) -> Option<IVec3> {
    let (upper, _, _) = door_info(world.get_block(pos))?;
    let other = IVec3::new(pos.x, pos.y + if upper { -1 } else { 1 }, pos.z);
    if door_info(world.get_block(other)).is_some() {
        Some(other)
    } else {
        None
    }
}

/// Abre/fecha a porta (as duas metades juntas). Devolve o novo estado
/// (true = aberta), ou None se não há porta aí.
pub fn toggle_door(world: &mut World, pos: IVec3) -> Option<bool> {
    let id = world.get_block(pos);
    if crate::endgame::fortaleza::ferro(id){return None;}
    let (upper, open, facing) = door_info(id)?;
    let powered = crate::block::door_powered(id);
    use crate::block::door_block_like;
    let lower = if upper {
        IVec3::new(pos.x, pos.y - 1, pos.z)
    } else {
        pos
    };
    let upper_pos = IVec3::new(lower.x, lower.y + 1, lower.z);
    world.set_block(lower, door_block_like(id, false, !open, facing, powered));
    if door_info(world.get_block(upper_pos)).is_some() {
        world.set_block(upper_pos, door_block_like(id, true, !open, facing, powered));
    }
    Some(!open)
}

// ---- laje e escada ----

/// Qual laje colocar ao clicar: mirando o topo de um bloco vai a de
/// baixo; mirando a parte de baixo de um bloco vai a de cima; na lateral,
/// a metade do bloco onde o raio bateu decide. `hit_normal_y` é a normal
/// da face acertada e `hit_frac_y` a altura fracionária do impacto.
pub fn slab_placement(hit_normal_y: i32, hit_frac_y: f32) -> u8 {
    if hit_normal_y > 0 {
        0 // clicou no topo: laje embaixo da célula nova
    } else if hit_normal_y < 0 {
        1 // clicou embaixo: laje em cima
    } else if hit_frac_y >= 0.5 {
        1
    } else {
        0
    }
}

/// Clicar com laje numa laje simples do mesmo material, pelo lado que
/// completa o bloco, funde em laje dupla. Devolve a posição fundida.
pub fn try_merge_slab(
    world: &mut World,
    hit_pos: IVec3,
    stone: bool,
    hit_normal_y: i32,
    hit_frac_y: f32,
) -> bool {
    let Some((hit_stone, position)) = slab_info(world.get_block(hit_pos)) else {
        return false;
    };
    if hit_stone != stone || position == 2 {
        return false;
    }
    let completes = (position == 0 && (hit_normal_y > 0 || (hit_normal_y == 0 && hit_frac_y >= 0.5)))
        || (position == 1 && (hit_normal_y < 0 || (hit_normal_y == 0 && hit_frac_y < 0.5)));
    if !completes {
        return false;
    }
    world.set_block(hit_pos, slab_block(stone, 2));
    true
}

/// Coloca laje/escada já resolvidas na célula (a casca decide a variante).
pub fn place_shaped(world: &mut World, pos: IVec3, block: BlockId) -> bool {
    if !replaceable(world, pos) {
        return false;
    }
    world.set_block(pos, block);
    true
}

pub fn stairs_placement(stone: bool, facing: u8) -> BlockId {
    stairs_block(stone, facing)
}

// ---- portão, alçapão, lanterna, trilho (v12) ----

/// Abre/fecha o portão de cerca. Devolve o novo estado
/// (true = aberto), ou None se não há portão aí.
pub fn toggle_gate(world: &mut World, pos: IVec3) -> Option<bool> {
    let id = world.get_block(pos);
    let (open, facing) = gate_info(id)?;
    world.set_block(pos, crate::block::gate_block_like(id, !open, facing));
    Some(!open)
}

/// Abre/fecha o alçapão (metade e dobradiça ficam). Devolve o novo
/// estado (true = aberto), ou None se não há alçapão aí.
pub fn toggle_trapdoor(world: &mut World, pos: IVec3) -> Option<bool> {
    let id = world.get_block(pos);
    let (top, open, facing) = trapdoor_info(id)?;
    world.set_block(pos, crate::block::trapdoor_block_like(id, top, !open, facing));
    Some(!open)
}

/// Variante do alçapão ao colocar: clicando no topo de um bloco vai
/// a metade de baixo com a dobradiça longe do jogador; clicando
/// embaixo vai a metade de cima; na lateral, a metade segue a
/// altura do clique e a dobradiça encosta no bloco clicado.
/// `hit_normal` é a normal da face, `hit_frac_y` a altura
/// fracionária do impacto e `look_facing` a direção do olhar.
pub fn trapdoor_placement(
    hit_normal: IVec3,
    hit_frac_y: f32,
    look_facing: u8,
) -> BlockId {
    trapdoor_placement_like(hit_normal, hit_frac_y, look_facing, crate::block::TRAPDOOR_BOTTOM_CLOSED)
}

pub fn trapdoor_placement_like(
    hit_normal: IVec3,
    hit_frac_y: f32,
    look_facing: u8,
    template: BlockId,
) -> BlockId {
    let trapdoor_block = |top: bool, open: bool, facing: u8| {
        crate::block::trapdoor_block_like(template, top, open, facing)
    };
    if hit_normal.y > 0 {
        trapdoor_block(false, false, look_facing ^ 1)
    } else if hit_normal.y < 0 {
        trapdoor_block(true, false, look_facing ^ 1)
    } else {
        // Dobradiça no bloco clicado: direção oposta à normal.
        let hinge = match (hit_normal.x, hit_normal.z) {
            (0, 1) => 0,
            (0, -1) => 1,
            (1, 0) => 3,
            _ => 2,
        };
        trapdoor_block(hit_frac_y >= 0.5, false, hinge)
    }
}

/// Lanterna ao colocar: clicando na parte de baixo de um bloco ela
/// pendura; em qualquer outra face fica em pé.
pub fn lantern_placement(hit_normal_y: i32) -> BlockId {
    if hit_normal_y < 0 {
        LANTERN_HANGING
    } else {
        LANTERN
    }
}

/// A lanterna nesta posição está apoiada? Em pé pede sólido (ou
/// cerca/muro, o poste clássico) embaixo; pendurada pede sólido
/// em cima.
pub fn lantern_supported(world: &World, pos: IVec3) -> bool {
    let id = world.get_block(pos);
    if id == LANTERN || id == crate::bastiao::SOUL_LANTERN {
        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
        world.is_solid(below)
    } else if id == LANTERN_HANGING || id == crate::bastiao::SOUL_LANTERN_HANGING {
        let above = IVec3::new(pos.x, pos.y + 1, pos.z);
        world.is_solid(above)
    } else {
        true
    }
}

/// Lanterna de alma ao colocar: mesma regra da lanterna comum.
pub fn soul_lantern_placement(hit_normal_y: i32) -> BlockId {
    if hit_normal_y < 0 {
        crate::bastiao::SOUL_LANTERN_HANGING
    } else {
        crate::bastiao::SOUL_LANTERN
    }
}

/// Bloco que precisa de apoio embaixo e cai se perder (fio, tochas,
/// alavanca, botão, planta). Porta/cama tratam a outra metade à parte.
pub fn ladder_supported(world:&World,pos:IVec3)->bool {
    let Some(facing)=crate::block::ladder_facing(world.get_block(pos)) else {return false;};
    let (dx,dz)=crate::block::facing_offset(facing);
    solid_ladder_back(world,IVec3::new(pos.x-dx,pos.y,pos.z-dz),facing)
}

fn solid_ladder_back(world:&World,support:IVec3,face:u8)->bool {
    let id=world.get_block(support);
    // Num degrau reto, as duas meias-caixas cobrem juntas a face alta
    // inteira. A face baixa e as laterais não têm a mesma sustentação.
    world.is_resident(support) && world.registry.get(id).solid
        && (crate::block::is_full_cube(id) || stairs_info(id).is_some_and(|(_,high)|high==face))
}

pub fn place_ladder(world:&mut World,support:IVec3,normal:IVec3)->Option<IVec3> {
    let facing=match (normal.x,normal.y,normal.z) {
        (0,0,-1)=>0,
        (0,0,1)=>1,
        (1,0,0)=>2,
        (-1,0,0)=>3,
        _=>return None,
    };
    let target=support+normal;
    if !solid_ladder_back(world,support,facing)||!world.is_resident(target)||!world.get_block(target).is_air() {
        return None;
    }
    world.set_block(target,crate::block::ladder_block(facing)?);
    Some(target)
}

/// Chamador emite um único item por posição removida. Não recursa
/// verticalmente: cada peça tem apoio próprio.
pub fn prune_ladders_at_support(world:&mut World,edited:IVec3)->Vec<IVec3>{
    if crate::block::is_full_cube(world.get_block(edited)) && world.is_solid(edited) {
        return Vec::new();
    }
    let mut removed=Vec::new();
    for facing in 0..4 {
        let (dx,dz)=crate::block::facing_offset(facing);
        let target=IVec3::new(edited.x+dx,edited.y,edited.z+dz);
        if crate::block::ladder_facing(world.get_block(target))==Some(facing)
            && !solid_ladder_back(world,edited,facing)
        {
            world.set_block(target,AIR);
            removed.push(target);
        }
    }
    removed
}

pub fn repeater_floor_supported(world: &World, below: IVec3) -> bool {
    full_floor_face_supported(world, below)
}

fn full_floor_face_supported(world: &World, below: IVec3) -> bool {
    let id = world.get_block(below);
    world.is_solid(below) && (crate::block::is_full_cube(id)
        || crate::block::shape_boxes(id).into_iter().any(|(min,max)| {
            min[0] == 0.0 && min[2] == 0.0 && max == [1.0;3]
        }))
}

pub fn needs_floor_support(id: BlockId) -> bool {
    crate::block::cake_bites(id).is_some()
        || crate::block::is_wire(id)
        || crate::block::repeater_state(id).is_some()
        || crate::block::comparator_state(id).is_some()
        || id == crate::block::TORCH
        || id == crate::block::REDSTONE_TORCH_ON
        || id == crate::block::REDSTONE_TORCH_OFF
        || id == crate::block::LEVER_OFF
        || id == crate::block::LEVER_ON
        || id == crate::block::BUTTON_OFF
        || id == crate::block::BUTTON_ON
        || id == crate::jardim_palido::BUTTON_OFF
        || id == crate::jardim_palido::BUTTON_ON
        || id == crate::block::PRESSURE_PLATE
        || crate::block::is_stone_plate(id)
        || matches!(id, crate::jardim_palido::PLATE_OFF | crate::jardim_palido::PLATE_ON)
        || id == crate::jardim_palido::MOSS_CARPET
        || crate::block::is_rail(id)
        || id == LANTERN
        || id == crate::bastiao::SOUL_LANTERN
        || crate::vela_corda::is_candle(id)
        || crate::vela_corda::is_cake_candle(id)
        || crate::tartaruga::is_egg(id)
}

/// Remove o bloco e devolve o que ele era (limpeza de metade órfã).
pub fn clear_block(world: &mut World, pos: IVec3) -> BlockId {
    let old = world.get_block(pos);
    if !old.is_air() {
        world.set_block(pos, AIR);
    }
    old
}
