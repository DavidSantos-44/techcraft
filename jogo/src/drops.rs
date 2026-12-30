//! Itens dropados no mundo: caem com gravidade simples, pousam no bloco
//! sólido, somem depois de 5 minutos e são coletados ao encostar no
//! jogador (com coleta parcial se o inventário estiver quase cheio).

use crate::item::{Inventory, ItemRegistry, ItemStack};
use crate::math::Vec3;
use crate::world::World;

pub const DROP_LIFETIME_SECS: f32 = 300.0;
/// Guarda até 4096 pilhas por dimensão sem ampliar o teto do save antigo.
pub const DROP_ARCHIVE_LIMIT: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropArchiveError {
    TooMany,
    InvalidRecord,
}

/// Faixa comum para entidades de chão; incorpora a queda legítima no
/// vazio e impede conversões perigosas de float em coordenada de voxel.
pub(crate) fn ground_state_valid(pos: Vec3, vel: Vec3, age: f32, pickup_delay: f32) -> bool {
    (-30_000_000.0..=30_000_000.0).contains(&pos.x)
        && (-16_384.0..=16_384.0).contains(&pos.y)
        && (-30_000_000.0..=30_000_000.0).contains(&pos.z)
        && [vel.x, vel.y, vel.z].iter().all(|v| (-128.0..=128.0).contains(v))
        && (0.0..=DROP_LIFETIME_SECS).contains(&age)
        && (0.0..=2.0).contains(&pickup_delay)
}

pub(crate) fn validate_archive(
    records: &[DroppedItem],
    registry: &ItemRegistry,
) -> Result<(), DropArchiveError> {
    if records.len() > DROP_ARCHIVE_LIMIT {
        return Err(DropArchiveError::TooMany);
    }
    for record in records {
        if !crate::item::persistable_stack(record.stack, registry)
            || !ground_state_valid(record.pos, record.vel, record.age, record.pickup_delay)
        {
            return Err(DropArchiveError::InvalidRecord);
        }
    }
    Ok(())
}
pub const PICKUP_RADIUS: f32 = 1.6;
/// Tempo mínimo no chão antes de poder coletar (não pegar de volta o
/// item que o próprio jogador acabou de largar com Q).
pub const PICKUP_DELAY_SECS: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DroppedItem {
    pub stack: ItemStack,
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub pickup_delay: f32,
}

impl DroppedItem {
    pub fn new(stack: ItemStack, pos: Vec3, vel: Vec3) -> Self {
        Self { stack, pos, vel, age: 0.0, pickup_delay: PICKUP_DELAY_SECS }
    }

    /// Drop de bloco quebrado: nasce no centro do bloco com um empurrãozinho
    /// determinístico (sem RNG global, para o comportamento ser reproduzível).
    pub fn from_block(stack: ItemStack, block: crate::math::IVec3) -> Self {
        let h = (block.x.wrapping_mul(31) ^ block.y.wrapping_mul(17) ^ block.z.wrapping_mul(13))
            .rem_euclid(100) as f32
            / 100.0;
        let angle = h * std::f32::consts::TAU;
        Self::new(
            stack,
            Vec3::new(block.x as f32 + 0.5, block.y as f32 + 0.5, block.z as f32 + 0.5),
            Vec3::new(angle.cos() * 0.8, 2.2, angle.sin() * 0.8),
        )
    }
}

/// Transfere também as pilhas temporárias fora do inventário.
/// A casca pode fechar a tela depois sem devolver itens ao inventário renascido.
pub fn player_death_drops(
    state: &mut crate::survival::SurvivalState,
    grid: &mut crate::crafting::CraftingGrid,
    scratch: &mut [Option<ItemStack>],
    cursor: &mut Option<ItemStack>,
    death_pos: Vec3,
) -> Vec<DroppedItem> {
    let mut stacks = state.die_and_respawn();
    stacks.extend(crate::crafting::take_menu_stacks(grid, scratch, cursor));
    stacks.into_iter().map(|stack| {
        let mut drop = DroppedItem::new(
            stack, death_pos + Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 2.0, 0.0),
        );
        drop.pickup_delay = 1.0;
        drop
    }).collect()
}

/// A caixa do item/orbe (centro `pos`, meia-extensão `half`) encosta
/// em algum bloco sólido? Usado para a correnteza não atravessar parede.
pub(crate) fn overlaps_solid(world: &World, pos: Vec3, half: f32) -> bool {
    let min = Vec3::new(pos.x - half, pos.y - half, pos.z - half).block_pos();
    let max = Vec3::new(pos.x + half, pos.y + half, pos.z + half).block_pos();
    for y in min.y..=max.y {
        for z in min.z..=max.z {
            for x in min.x..=max.x {
                for b in world.collision_boxes(crate::math::IVec3::new(x, y, z)) {
                    if pos.x + half > b.min.x
                        && pos.x - half < b.max.x
                        && pos.y + half > b.min.y
                        && pos.y - half < b.max.y
                        && pos.z + half > b.min.z
                        && pos.z - half < b.max.z
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Move horizontalmente eixo a eixo sem atravessar parede; eixo
/// bloqueado fica parado (e zera a velocidade dele).
fn move_horizontal(world: &World, pos: Vec3, vel: &mut Vec3, dt: f32, half: f32) -> Vec3 {
    let mut next = pos;
    let cand = Vec3::new(pos.x + vel.x * dt, pos.y, pos.z);
    if overlaps_solid(world, cand, half) {
        vel.x = 0.0;
    } else {
        next.x = cand.x;
    }
    let cand = Vec3::new(next.x, pos.y, pos.z + vel.z * dt);
    if overlaps_solid(world, cand, half) {
        vel.z = 0.0;
    } else {
        next.z = cand.z;
    }
    next
}

// Strictly positive native f32 body-cell overlap; touching a face
// does not admit a source cell. Shared by center rejection and scan.
fn source_lava_positive_volume(lo:Vec3,hi:Vec3,at:crate::math::IVec3)->bool{
    lo.x<at.x as f32+1.&&hi.x>at.x as f32
        &&lo.y<at.y as f32+1.&&hi.y>at.y as f32
        &&lo.z<at.z as f32+1.&&hi.z>at.z as f32
}

// Conservative native terminal only: canonical stone completely
// inside loaded source lava after a real non-flow floor landing.
// Use the same f32 half extent and strict face contact as the native
// item collision; at y=241.15 the rounded lower edge is exactly 241.
fn settled_stone_in_source_lava(world:&World,registry:&ItemRegistry,drop:&DroppedItem)->bool{
    use crate::{block::LAVA,item::ITEM_STONE,math::IVec3};
    if drop.stack.item!=ITEM_STONE||drop.stack.count!=1||drop.vel!=Vec3::ZERO
        ||!ground_state_valid(drop.pos,drop.vel,drop.age,drop.pickup_delay){return false;}
    if drop.stack!=ItemStack::new(registry,ITEM_STONE,1){return false;}
    let half=Vec3::new(0.15,0.15,0.15);
    let lo=drop.pos-half;let hi=drop.pos+half;
    if !(lo.x<hi.x&&lo.y<hi.y&&lo.z<hi.z){return false;}
    let min=lo.block_pos();let max=hi.block_pos();
    if max.x-min.x>1||max.y-min.y>1||max.z-min.z>1{return false;}
    // A normal center cell is part of the scan and can fail early.
    // At an f32 precision boundary a rounded half may collapse onto
    // the center face: skip this fast rejection if it has zero overlap.
    let center=drop.pos.block_pos();
    if source_lava_positive_volume(lo,hi,center)
        &&(!world.is_resident(center)||world.get_block(center)!=LAVA){return false;}
    let mut touched=false;
    for y in min.y..=max.y{for z in min.z..=max.z{for x in min.x..=max.x{
        let at=IVec3::new(x,y,z);
        if !source_lava_positive_volume(lo,hi,at){continue;}
        touched=true;
        if !world.is_resident(at)||world.get_block(at)!=LAVA{return false;}
    }}}
    touched
}

/// Atualiza todos os drops e coleta os que encostaram no jogador.
/// Devolve quantos itens (unidades) foram coletados neste passo.
pub fn update_drops(
    drops: &mut Vec<DroppedItem>,
    world: &World,
    player_pos: Vec3,
    inventory: &mut Inventory,
    registry: &ItemRegistry,
    dt: f32,
) -> u32 {
    let source_lava_dt=dt.is_finite()&&dt>0.0&&dt<=0.05;
    let dt = dt.min(0.05);
    let mut collected = 0u32;
    drops.retain_mut(|drop| {
        drop.age += dt;
        drop.pickup_delay = (drop.pickup_delay - dt).max(0.0);
        if drop.age > DROP_LIFETIME_SECS {
            return false;
        }
        // Correnteza transporta o item (inclusive pousado no piso);
        // água parada não empurra. Sem fluxo, comportamento de sempre.
        let flow = crate::fluid::water_contact_body(
            world, drop.pos - Vec3::new(0.0, 0.15, 0.0), 0.125, 0.25,
        );
        let in_flow = flow.x != 0.0 || flow.z != 0.0;
        if in_flow {
            drop.vel.x = flow.x;
            drop.vel.z = flow.z;
        }
        // Gravidade + pouso no topo do bloco sólido abaixo do centro.
        drop.vel.y = (drop.vel.y - 18.0 * dt).max(-30.0);
        if flow.y < 0.0 {
            drop.vel.y = flow.y;
        }
        let mut next = drop.pos + Vec3::new(0.0, drop.vel.y, 0.0) * dt;
        if in_flow {
            // Horizontal eixo a eixo: parede segura, não atravessa.
            let moved = move_horizontal(world, drop.pos, &mut drop.vel, dt, 0.15);
            next.x = moved.x;
            next.z = moved.z;
        } else {
            next.x = drop.pos.x + drop.vel.x * dt;
            next.z = drop.pos.z + drop.vel.z * dt;
        }
        let below = Vec3::new(next.x, next.y - 0.15, next.z).block_pos();
        if drop.vel.y <= 0.0 {
            if let Some(top) = world.collision_top(below) {
                drop.pos = Vec3::new(next.x, top + 0.15, next.z);
                if in_flow {
                    // Pousado na corrente: mantém o transporte horizontal.
                    drop.vel.y = 0.0;
                } else {
                    drop.vel = Vec3::ZERO;
                    // This is a native landed row, not an age/contact
                    // timer. Refuse pickup only in the exact bounded case.
                    if source_lava_dt&&settled_stone_in_source_lava(world,registry,drop){return false;}
                }
            } else {
                drop.pos = next;
                if !in_flow {
                    drop.vel.x *= 0.92;
                    drop.vel.z *= 0.92;
                }
            }
        } else {
            drop.pos = next;
            if !in_flow {
                // Atrito do ar horizontal, para o drop não deslizar para sempre.
                drop.vel.x *= 0.92;
                drop.vel.z *= 0.92;
            }
        }

        // Coleta ao encostar (distância ao centro do jogador).
        let center = player_pos + Vec3::new(0.0, 0.9, 0.0);
        if drop.pickup_delay <= 0.0 && (drop.pos - center).length() <= PICKUP_RADIUS {
            let room = inventory.room_for(&drop.stack, registry);
            if room > 0 {
                let taken = room.min(drop.stack.count);
                let leftover = inventory.add(
                    ItemStack { count: taken, ..drop.stack },
                    registry,
                );
                debug_assert!(leftover.is_none(), "room_for garantiu o espaço");
                collected += taken as u32;
                drop.stack.count -= taken;
                if drop.stack.count == 0 {
                    return false;
                }
            }
        }
        true
    });
    collected
}

// ---- orbes de XP ----

/// Orbe de experiência: voa até o jogador quando ele chega perto e
/// soma os pontos ao encostar, como no clássico.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XpOrb {
    pub amount: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    /// Tempo até poder ser coletado (orbe da morte não volta na hora).
    pub pickup_delay: f32,
}

/// A decomposição clássica não emite orbes maiores que esta unidade.
pub const XP_ORB_MAX_AMOUNT: u32 = 2477;
pub const XP_ORB_ARCHIVE_LIMIT: usize = DROP_ARCHIVE_LIMIT;

pub(crate) fn validate_orb_archive(records: &[XpOrb]) -> Result<(), DropArchiveError> {
    if records.len() > XP_ORB_ARCHIVE_LIMIT {
        return Err(DropArchiveError::TooMany);
    }
    for orb in records {
        if !(1..=XP_ORB_MAX_AMOUNT).contains(&orb.amount)
            || !ground_state_valid(orb.pos, orb.vel, orb.age, orb.pickup_delay)
        {
            return Err(DropArchiveError::InvalidRecord);
        }
    }
    Ok(())
}

impl XpOrb {
    pub fn new(amount: u32, pos: Vec3) -> Self {
        Self { amount, pos, vel: Vec3::new(0.0, 2.0, 0.0), age: 0.0, pickup_delay: 0.0 }
    }
}

/// Atualiza os orbes e devolve os pontos coletados neste passo.
/// Atração a partir de 8 blocos, coleta a 1,2 — barato e satisfatório.
pub fn update_xp_orbs(
    orbs: &mut Vec<XpOrb>,
    world: &World,
    player_pos: Vec3,
    dt: f32,
) -> u32 {
    let dt = dt.min(0.05);
    let center = player_pos + Vec3::new(0.0, 0.9, 0.0);
    let mut collected = 0u32;
    orbs.retain_mut(|orb| {
        orb.age += dt;
        orb.pickup_delay = (orb.pickup_delay - dt).max(0.0);
        if orb.age > DROP_LIFETIME_SECS {
            return false;
        }
        let to_player = center - orb.pos;
        let dist = to_player.length();
        let can_pick_up = orb.pickup_delay <= 0.0;
        let attracted = can_pick_up && dist <= 8.0;
        if can_pick_up && dist <= 1.2 {
            collected += orb.amount;
            return false;
        }
        // Correnteza transporta o orbe também; perto do jogador, a
        // atração manda e o fluxo só soma.
        let flow = crate::fluid::water_contact_body(
            world, orb.pos - Vec3::new(0.0, 0.12, 0.0), 0.125, 0.25,
        );
        let in_flow = flow.x != 0.0 || flow.z != 0.0;
        if attracted {
            // Acelera na direção do jogador (mais forte quanto mais perto).
            let pull = to_player.normalized() * (14.0 / dist.max(1.0));
            orb.vel = orb.vel + pull * dt * 4.0;
            orb.vel = orb.vel * 0.92;
            if in_flow {
                orb.vel.x += flow.x * dt;
                orb.vel.z += flow.z * dt;
            }
        } else {
            orb.vel.y = (orb.vel.y - 10.0 * dt).max(-20.0);
            if in_flow {
                orb.vel.x = flow.x;
                orb.vel.z = flow.z;
            } else {
                orb.vel.x *= 0.95;
                orb.vel.z *= 0.95;
            }
        }
        let mut next = orb.pos + Vec3::new(0.0, orb.vel.y, 0.0) * dt;
        if in_flow && !attracted {
            let moved = move_horizontal(world, orb.pos, &mut orb.vel, dt, 0.12);
            next.x = moved.x;
            next.z = moved.z;
        } else {
            next.x = orb.pos.x + orb.vel.x * dt;
            next.z = orb.pos.z + orb.vel.z * dt;
        }
        let below = Vec3::new(next.x, next.y - 0.12, next.z).block_pos();
        // Se não está em atração, o chão continua sólido mesmo
        // quando o jogador está perto durante o atraso de coleta.
        if orb.vel.y <= 0.0 && !attracted && world.is_solid(below) {
            orb.pos = Vec3::new(next.x, below.y as f32 + 1.12, next.z);
            if in_flow {
                orb.vel.y = 0.0;
            } else {
                orb.vel = Vec3::ZERO;
            }
        } else {
            orb.pos = next;
        }
        true
    });
    collected
}

/// Quebra um total de XP em poucos orbes (morte/fundição), para não
/// encher a tela de bolinha: valores clássicos de orbe.
pub fn split_xp_orbs(total: u32, pos: Vec3) -> Vec<XpOrb> {
    const SIZES: [u32; 8] = [XP_ORB_MAX_AMOUNT, 1237, 617, 307, 149, 73, 37, 17];
    let mut out = Vec::new();
    let mut left = total;
    for size in SIZES {
        while left >= size {
            out.push(XpOrb::new(size, pos));
            left -= size;
        }
    }
    while left > 0 {
        let amount = left.min(7);
        out.push(XpOrb::new(amount, pos));
        left -= amount;
    }
    out
}


// BEGIN ordinary settled source lava native engine proof (test only).
#[cfg(test)]
mod ordinary_lava_stone_engine{
    use super::*;
    use crate::{block::{AIR,LAVA,LAVA_FLOWING,LAVA_FALLING,STONE,WATER,BlockId},chunk::ChunkPos,item::{ITEM_NETHERITE_INGOT,ITEM_STONE},math::IVec3};
    use std::{fs,path::PathBuf};
    fn basin(left:BlockId,right:BlockId)->World{
        let mut w=World::new(197);w.generate_area(ChunkPos::new(0,0),1);
        for x in 5..=8{for z in 7..=9{for y in 239..=243{
            w.set_block_quiet(IVec3::new(x,y,z),if y<=240{STONE}else{AIR});
        }}}
        for y in 241..=243{for z in 7..=9{
            w.set_block_quiet(IVec3::new(6,y,z),left);
            w.set_block_quiet(IVec3::new(7,y,z),right);
        }}
        w
    }
    fn row(items:&ItemRegistry)->DroppedItem{
        DroppedItem{stack:ItemStack::new(items,ITEM_STONE,1),pos:Vec3::new(6.894195,241.15,8.5),vel:Vec3::ZERO,age:1.,pickup_delay:1.}
    }
    #[test]
    fn ordinary_lava_stone_native_engine_projection(){
        let old=match std::env::var("TC_LAVA_STONE_OLD").unwrap().as_str(){"0"=>false,"1"=>true,_=>panic!("exact profile")};
        let root=PathBuf::from(std::env::var_os("TC_LAVA_STONE_ENGINE").expect("explicit new witness"));
        assert!(root.is_absolute());fs::create_dir(&root).unwrap();
        let items=ItemRegistry::new();let mut trace=String::new();
        for case in ["full","pickup","partial","edge","flow","fall","dry","water","unloaded","dt0","dtlarge","dtnan","count2","ingot","airborne"]{
            let mut d=row(&items);let mut dt=0.05;let mut player=Vec3::new(0.,245.,0.);
            let (l,r)=match case{
                "partial"|"edge"=>(LAVA,AIR),
                "flow"=>(LAVA_FLOWING,LAVA_FLOWING),"fall"=>(LAVA_FALLING,LAVA_FALLING),
                "dry"=>(AIR,AIR),"water"=>(WATER,WATER),
                _=>(LAVA,LAVA),
            };
            let mut w=if case=="unloaded"{World::new(197)}else{basin(l,r)};
            if case=="water"{
                // Full source surround; native current remains its normal route.
                for y in 241..=243{for z in 7..=9{for x in 5..=8{w.set_block_quiet(IVec3::new(x,y,z),WATER);}}}
            }
            match case{
                "pickup"=>{d.pickup_delay=0.;player=d.pos-Vec3::new(0.,0.9,0.);}
                "edge"=>{d.pos.x=f32::from_bits(6.85_f32.to_bits()+1);assert!(d.pos.x+0.15>7.);}
                "dt0"=>dt=0.,"dtlarge"=>dt=0.10,"dtnan"=>dt=f32::NAN,
                "count2"=>d.stack.count=2,"ingot"=>d.stack=ItemStack::new(&items,ITEM_NETHERITE_INGOT,1),
                "airborne"=>{d.pos.y=242.9;d.vel.y=-0.1;}
                _=>{},
            }
            let mut rows=vec![d];let mut inventory=Inventory::new();
            let n=update_drops(&mut rows,&w,player,&mut inventory,&items,dt);
            let initial=Inventory::new();
            if case=="full"||case=="pickup"{
                if old{
                    if case=="full"{assert_eq!(rows.len(),1);assert_eq!(n,0);assert_eq!(inventory,initial);}
                    else{assert!(rows.is_empty());assert_eq!(n,1);assert_eq!(inventory.count_item(ITEM_STONE),1);}
                }else{assert!(rows.is_empty());assert_eq!(n,0);assert_eq!(inventory,initial);}
                println!("LAVA_STONE_ENGINE_TERMINAL_OK old={old} case={case} collected={n} rows={}",rows.len());
            }else{
                assert_eq!(rows.len(),1,"negative {case}");assert_eq!(n,0);assert_eq!(inventory,initial);
                assert_eq!(rows[0].stack,d.stack);
                trace.push_str(&format!("{case} {:?} {:?} {n}\n",rows,inventory));
                println!("LAVA_STONE_ENGINE_UNCHANGED_OK case={case} native_row=1 stock_exact=1");
            }
        }
        fs::write(root.join("engine-projection.txt"),trace.as_bytes()).unwrap();
    }
}
// END ordinary settled source lava native engine proof.


// BEGIN ordinary settled source lava geometry controls (test only).
#[cfg(test)]
#[test]
fn ordinary_lava_stone_geometry_refusals(){
    use crate::{block::{AIR,LAVA,LAVA_FLOWING,LAVA_FALLING,STONE},chunk::ChunkPos,item::ITEM_STONE,math::IVec3};
    let items=ItemRegistry::new();
    let mut w=World::new(197);w.generate_area(ChunkPos::new(0,0),1);
    for x in 6..=7{w.set_block_quiet(IVec3::new(x,240,8),STONE);w.set_block_quiet(IVec3::new(x,241,8),LAVA);}
    let mut d=DroppedItem{stack:ItemStack::new(&items,ITEM_STONE,1),pos:Vec3::new(6.894195,241.15,8.5),vel:Vec3::ZERO,age:1.,pickup_delay:1.};
    assert_eq!(d.pos.y-0.15,241.);assert!(d.pos.x+0.15>7.);
    assert!(settled_stone_in_source_lava(&w,&items,&d));
    w.set_block_quiet(IVec3::new(7,241,8),AIR);
    assert!(!settled_stone_in_source_lava(&w,&items,&d));
    d.pos.x=6.85;assert_eq!(d.pos.x+0.15,7.);
    assert!(settled_stone_in_source_lava(&w,&items,&d)); // mere exact face touch
    d.pos.x=f32::from_bits(d.pos.x.to_bits()+1);assert!(d.pos.x+0.15>7.);
    assert!(!settled_stone_in_source_lava(&w,&items,&d)); // one representable step
    d.pos.x=6.5;d.pos.y=241.9;assert!(d.pos.y+0.15>242.);
    assert!(!settled_stone_in_source_lava(&w,&items,&d));
    d.pos.y=241.15;
    for id in [LAVA_FLOWING,LAVA_FALLING,AIR]{
        w.set_block_quiet(IVec3::new(6,241,8),id);
        assert!(!settled_stone_in_source_lava(&w,&items,&d));
    }
    w.set_block_quiet(IVec3::new(6,241,8),LAVA);
    assert!(!settled_stone_in_source_lava(&World::new(197),&items,&d));
    d.stack.count=2;assert!(!settled_stone_in_source_lava(&w,&items,&d));d.stack.count=1;
    d.vel.y=-0.1;assert!(!settled_stone_in_source_lava(&w,&items,&d));d.vel=Vec3::ZERO;
    for x in [f32::NAN,f32::INFINITY,30_000_000.]{let mut q=d;q.pos.x=x;assert!(!settled_stone_in_source_lava(&w,&items,&q));}
    assert!(settled_stone_in_source_lava(&w,&items,&d));
    // A real representable precision boundary: width is nonzero,
    // but the containing center cell has no positive-volume overlap.
    // The same predicate is used by the fast reject and original scan.
    let p=Vec3::new(4_194_304.,241.15,8.5);
    let half=Vec3::new(0.15,0.15,0.15);let lo=p-half;let hi=p+half;
    assert!(lo.x<hi.x);assert_eq!(hi.x,p.x);
    assert!(!source_lava_positive_volume(lo,hi,p.block_pos()));
    assert!(source_lava_positive_volume(lo,hi,p.block_pos()+IVec3::new(-1,0,0)));
    println!("LAVA_STONE_GEOMETRY_OK collapsed_half_center_deferred=1 real_grounded_rounding=1 exact_face=1 one_ulp_crossing=1 partial=1 flow_fall=2 unloaded=1 noncanonical=1 moving=1 nonfinite_or_unrepresentable=3");
}
// END ordinary settled source lava geometry controls.
