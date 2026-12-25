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
        let valid=crate::item::persistable_stack(record.stack,registry);
        #[cfg(feature="qa-extended-enchant-drop-save")]
        let valid=valid||crate::save::extended_mending_ground_valid(record.stack,registry);
        if !valid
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
    update_xp_orbs_inner(orbs,world,player_pos,dt,|amount|amount)
}
#[cfg(feature="qa-mending-kernel")]
pub(crate) fn update_xp_orbs_per_pickup(
    orbs:&mut Vec<XpOrb>,world:&World,player_pos:Vec3,dt:f32,
    collect:impl FnMut(u32)->u32,
)->u32{
    update_xp_orbs_inner(orbs,world,player_pos,dt,collect)
}
fn update_xp_orbs_inner(
    orbs:&mut Vec<XpOrb>,world:&World,player_pos:Vec3,dt:f32,
    mut collect:impl FnMut(u32)->u32,
)->u32{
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
            collected += collect(orb.amount);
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


#[cfg(all(test,feature="qa-mending-kernel"))]
#[test]
fn mending_kernel_per_orb_callback_preserves_approved_pickup_physics(){
    let world=World::new(73);let p=Vec3::new(5.5,150.,8.5);let center=p+Vec3::new(0.,0.9,0.);
    let mut delay=XpOrb::new(17,center);delay.pickup_delay=5.;
    let source=vec![XpOrb::new(1,center),XpOrb::new(7,center),delay,XpOrb::new(37,center+Vec3::new(10.,0.,0.))];
    let mut legacy=source.clone();let mut changed=source.clone();let mut seen=Vec::new();
    assert_eq!(update_xp_orbs(&mut legacy,&world,p,0.05),8);
    assert_eq!(update_xp_orbs_per_pickup(&mut changed,&world,p,0.05,|n|{seen.push(n);n}),8);
    assert_eq!(seen,[1,7]);assert_eq!(legacy.len(),changed.len());
    for (a,b) in legacy.iter().zip(&changed){assert_eq!((a.amount,a.pos,a.vel,a.age,a.pickup_delay),(b.amount,b.pos,b.vel,b.age,b.pickup_delay));}
    let mut consume=source;
    assert_eq!(update_xp_orbs_per_pickup(&mut consume,&world,p,0.05,|n|n.saturating_sub(1)),6);
    assert_eq!(consume.len(),2);
    println!("MENDING_KERNEL_ORB_CALLBACK_OK invocation_order=1,7 delay_untouched=1 old_physics_exact=1 remaining_xp=6");
}
