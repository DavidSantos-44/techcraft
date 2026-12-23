//! Inventário físico de baú, 27 slots por bloco. A vista lógica pode
//! reunir dois baús, sem alterar a persistência dos slots.

use crate::item::{add_to_slots, click_stack_slot, ItemRegistry, ItemStack};

pub const CHEST_SLOTS: usize = 27;

#[derive(Clone, Debug, PartialEq)]
pub struct ChestState {
    pub slots: [Option<ItemStack>; CHEST_SLOTS],
}

impl Default for ChestState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChestState {
    pub fn new() -> Self {
        Self { slots: [None; CHEST_SLOTS] }
    }

    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|s| s.is_none())
    }

    /// Adiciona fundindo com pilhas iguais; devolve o que não coube.
    pub fn add(&mut self, stack: ItemStack, registry: &ItemRegistry) -> Option<ItemStack> {
        add_to_slots(&mut self.slots, stack, registry)
    }

    /// Clique num slot do baú com a pilha do cursor (mesma lógica do
    /// inventário). Devolve a nova pilha do cursor.
    pub fn click_slot(
        &mut self,
        slot: usize,
        cursor: Option<ItemStack>,
        right_button: bool,
        registry: &ItemRegistry,
    ) -> Option<ItemStack> {
        if slot >= CHEST_SLOTS {
            return cursor;
        }
        click_stack_slot(&mut self.slots[slot], cursor, right_button, registry)
    }

    /// Tudo que está dentro (quebrar o baú dropa o conteúdo).
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        self.slots.iter_mut().filter_map(|s| s.take()).collect()
    }
}

/// Shift-clique: move a pilha inteira de um conjunto de slots para o
/// outro (inventário ↔ baú). O que não couber fica onde estava —
/// nunca some item. Devolve true se moveu alguma coisa.
pub fn shift_transfer(
    from: &mut [Option<ItemStack>],
    from_slot: usize,
    to: &mut [Option<ItemStack>],
    registry: &ItemRegistry,
) -> bool {
    let Some(stack) = from.get(from_slot).copied().flatten() else {
        return false;
    };
    let leftover = add_to_slots(to, stack, registry);
    match leftover {
        None => {
            from[from_slot] = None;
            true
        }
        Some(left) if left.count < stack.count => {
            from[from_slot] = Some(left);
            true
        }
        Some(_) => false,
    }
}

/// Metades persistem separadas. Um adaptador pode representar estes
/// estados no voxel existente, sem gravar um inventário de 54 itens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestHalf { Single, Left, Right }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestFacing { North, East, South, West }

impl ChestFacing {
    fn clockwise(self) -> Self {
        match self { Self::North=>Self::East, Self::East=>Self::South,
            Self::South=>Self::West, Self::West=>Self::North }
    }
    fn counterclockwise(self) -> Self { self.clockwise().clockwise().clockwise() }
    fn offset(self) -> crate::math::IVec3 {
        use crate::math::IVec3;
        match self { Self::North=>IVec3::new(0,0,-1), Self::East=>IVec3::new(1,0,0),
            Self::South=>IVec3::new(0,0,1), Self::West=>IVec3::new(-1,0,0) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestPose { pub facing: ChestFacing, pub half: ChestHalf }

pub const DOUBLE_CHEST_SLOTS: usize = CHEST_SLOTS * 2;

use crate::math::IVec3;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestView { first: IVec3, second: Option<IVec3> }

impl ChestView {
    /// None quer dizer que a célula aberta não é baú, está indisponível
    /// ou tem tampa bloqueada. Uma metade sem parceiro recíproco não
    /// pode puxar inventário de outro bloco, mesmo se este estiver perto.
    /// Se o parceiro estiver em chunk ausente, o adaptador pode adiar a
    /// abertura separadamente até os dois estarem carregados.
    pub fn resolve(
        opened: IVec3,
        pose: impl Fn(IVec3) -> Option<ChestPose>,
        lid_clear: impl Fn(IVec3) -> bool,
    ) -> Option<Self> {
        let Some(Opened { view, .. }) = resolve_pair(opened, &pose) else { return None };
        if !lid_clear(view.first) || view.second.is_some_and(|p| !lid_clear(p)) { return None; }
        Some(view)
    }

    pub fn len(self) -> usize { if self.second.is_some() { DOUBLE_CHEST_SLOTS } else { CHEST_SLOTS } }
    pub fn halves(self) -> (IVec3, Option<IVec3>) { (self.first, self.second) }

    pub fn locate(self, slot: usize) -> Option<(IVec3,usize)> {
        if slot<CHEST_SLOTS { Some((self.first,slot)) }
        else if slot<DOUBLE_CHEST_SLOTS { self.second.map(|p|(p,slot-CHEST_SLOTS)) }
        else { None }
    }

    /// Ordem canônica após abrir qualquer lado: Left antes de Right.
    pub fn slots(self, states: &HashMap<IVec3,ChestState>) -> impl Iterator<Item=Option<ItemStack>> + '_ {
        (0..self.len()).map(move |i| {
            let (p,slot) = self.locate(i).expect("índice interno");
            states.get(&p).and_then(|s| s.slots[slot])
        })
    }

    pub fn click(self, states: &mut HashMap<IVec3,ChestState>, slot: usize,
        cursor: Option<ItemStack>, right: bool, registry: &ItemRegistry) -> Option<ItemStack> {
        let Some((p,i))=self.locate(slot) else { return cursor };
        if cursor.is_none() && !states.contains_key(&p) { return None; }
        states.entry(p).or_default().click_slot(i,cursor,right,registry)
    }

    pub fn shift_to_inventory(self, states: &mut HashMap<IVec3,ChestState>, slot: usize,
        inv: &mut [Option<ItemStack>], r: &ItemRegistry) -> bool {
        let Some((p,i))=self.locate(slot) else { return false };
        let Some(state)=states.get_mut(&p) else { return false };
        shift_transfer(&mut state.slots,i,inv,r)
    }

    pub fn shift_from_inventory(self, states: &mut HashMap<IVec3,ChestState>,
        inv: &mut [Option<ItemStack>], slot:usize, r: &ItemRegistry) -> bool {
        let Some(stack)=inv.get(slot).copied().flatten() else { return false };
        // Um único add_to_slots vê os 54 slots: funde no segundo lado
        // antes de ocupar um vazio do primeiro. O snapshot só vive no
        // clique; nada muda no formato dos dois baús físicos.
        let mut joined=[None; DOUBLE_CHEST_SLOTS];
        let n=self.len();
        for (out,input) in joined[..n].iter_mut().zip(self.slots(states)) { *out=input; }
        let left=add_to_slots(&mut joined[..n],stack,r);
        if left==Some(stack) { return false; }
        for (pos,data) in std::iter::once(self.first).chain(self.second)
            .zip(joined[..n].chunks_exact(CHEST_SLOTS)) {
            if states.contains_key(&pos)||data.iter().any(Option::is_some) {
                states.entry(pos).or_default().slots.copy_from_slice(data);
            }
        }
        inv[slot]=left;
        true
    }
}

struct Opened { view: ChestView, own: ChestPose }
fn resolve_pair(pos:IVec3, pose:&impl Fn(IVec3)->Option<ChestPose>) -> Option<Opened> {
    let own=pose(pos)?;
    let (along,other_half)=match own.half {
        ChestHalf::Left => (own.facing.clockwise(),ChestHalf::Right),
        ChestHalf::Right => (own.facing.counterclockwise(),ChestHalf::Left),
        ChestHalf::Single => return Some(Opened{view:ChestView{first:pos,second:None},own}),
    };
    let partner=pos+along.offset();
    let view=if pose(partner)==Some(ChestPose{facing:own.facing,half:other_half}) {
        if own.half==ChestHalf::Left { ChestView{first:pos,second:Some(partner)} }
        else { ChestView{first:partner,second:Some(pos)} }
    } else { ChestView{first:pos,second:None} };
    Some(Opened{view,own})
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestJoin { pub placed: ChestPose, pub neighbor: Option<(IVec3,ChestPose)> }

/// Plano puro para colocação de um baú normal. `eligible` respeita a
/// estratégia do adaptador (controle de agachar/alvo, mesmo tipo).
/// Não aceita parceiro já ligado, frontal, vertical ou de outra face.
pub fn plan_chest_placement(
    pos: IVec3, facing: ChestFacing, pose: impl Fn(IVec3)->Option<ChestPose>,
    eligible: impl Fn(IVec3)->bool,
) -> ChestJoin {
    for (direction, placed_half, neighbor_half) in [
        (facing.clockwise(),ChestHalf::Left,ChestHalf::Right),
        (facing.counterclockwise(),ChestHalf::Right,ChestHalf::Left)] {
        let p=pos+direction.offset();
        if eligible(p) && pose(p)==Some(ChestPose{facing,half:ChestHalf::Single}) {
            return ChestJoin{placed:ChestPose{facing,half:placed_half},
                neighbor:Some((p,ChestPose{facing,half:neighbor_half}))};
        }
    }
    ChestJoin{placed:ChestPose{facing,half:ChestHalf::Single},neighbor:None}
}

/// Ao quebrar um lado, devolve só a nova pose do sobrevivente para
/// o adaptador. O drop continua usando o ChestState da célula quebrada.
pub fn break_chest_survivor(pos: IVec3, pose: impl Fn(IVec3)->Option<ChestPose>)
    -> Option<(IVec3,ChestPose)> {
    let Opened{view,own}=resolve_pair(pos,&pose)?;
    let other=if pos==view.first {view.second?} else {view.first};
    Some((other,ChestPose{facing:own.facing,half:ChestHalf::Single}))
}

impl ChestFacing {
    pub fn from_look(dir: crate::math::Vec3) -> Self {
        match crate::block::facing_from_look(dir) {
            0=>Self::South, 1=>Self::North, 2=>Self::West, _=>Self::East,
        }
    }
    pub fn model_yaw(self) -> f32 {
        use std::f32::consts::{FRAC_PI_2, PI};
        match self { Self::North=>0., Self::East=>-FRAC_PI_2, Self::South=>PI, Self::West=>FRAC_PI_2 }
    }
}

/// O inventário não depende da orientação. ID 566 continua virado ao norte.
pub fn ender_chest_block(face: ChestFacing) -> crate::block::BlockId {
    use crate::block::{BlockId, ENDER_CHEST};
    BlockId(ENDER_CHEST.0 + match face {
        ChestFacing::North => 0, ChestFacing::South => 1,
        ChestFacing::East => 2, ChestFacing::West => 3,
    })
}

pub fn ender_chest_facing(id: crate::block::BlockId) -> Option<ChestFacing> {
    match id.0.checked_sub(crate::block::ENDER_CHEST.0)? {
        0 => Some(ChestFacing::North), 1 => Some(ChestFacing::South),
        2 => Some(ChestFacing::East), 3 => Some(ChestFacing::West),
        _ => None,
    }
}

/// Direção da costura da metade; o centro da caixa continua no voxel.
pub fn chest_mate_offset(pose: ChestPose) -> Option<IVec3> {
    match pose.half {
        ChestHalf::Single => None,
        ChestHalf::Left => Some(pose.facing.clockwise().offset()),
        ChestHalf::Right => Some(pose.facing.counterclockwise().offset()),
    }
}

pub fn chest_block(pose:ChestPose)->crate::block::BlockId {
    use crate::block::{BlockId, CHEST_STATE_FIRST};
    let d=match pose.facing {ChestFacing::North=>0,ChestFacing::East=>1,ChestFacing::South=>2,ChestFacing::West=>3};
    let half=match pose.half {ChestHalf::Single=>0,ChestHalf::Left=>1,ChestHalf::Right=>2};
    BlockId(CHEST_STATE_FIRST.0+4*half+d)
}

pub fn chest_pose(id:crate::block::BlockId)->Option<ChestPose> {
    use crate::block::{CHEST,CHEST_STATE_FIRST};
    if id==CHEST {return Some(ChestPose{facing:ChestFacing::North,half:ChestHalf::Single});}
    let n=id.0.checked_sub(CHEST_STATE_FIRST.0)?;
    Some(ChestPose {
        half:match n/4 {0=>ChestHalf::Single,1=>ChestHalf::Left,2=>ChestHalf::Right,_=>return None},
        facing:match n%4 {0=>ChestFacing::North,1=>ChestFacing::East,2=>ChestFacing::South,_=>ChestFacing::West},
    })
}

pub fn world_chest_view(world:&crate::world::World, pos:IVec3)->Option<ChestView> {
    if world.is_resident(pos)&&crate::barrel::is_barrel(world.get_block(pos)){return Some(ChestView{first:pos,second:None});}
    let pose=|p|chest_pose(world.get_block(p));
    let own=pose(pos)?;
    let prior=match own.half {ChestHalf::Single=>None,
        ChestHalf::Left=>Some(pos+own.facing.clockwise().offset()),
        ChestHalf::Right=>Some(pos+own.facing.counterclockwise().offset())};
    if prior.is_some_and(|p|!world.is_resident(p)) {return None;}
    ChestView::resolve(pos,pose,|p| {
        let above=world.get_block(p+IVec3::new(0,1,0));
        !world.registry.get(above).opaque || !crate::block::is_full_cube(above)
    })
}

/// Transferência automática não requer abrir a tampa.
pub(crate) fn automation_chest_view(world:&crate::world::World,pos:IVec3)->Option<ChestView>{
    if world.is_resident(pos)&&crate::barrel::is_barrel(world.get_block(pos)){return Some(ChestView{first:pos,second:None});}
    let Opened{view,own}=resolve_pair(pos,&|p|chest_pose(world.get_block(p)))?;
    if chest_mate_offset(own).is_some_and(|d|!world.is_resident(pos+d)){return None;}
    Some(view)
}

/// Redstone lê o recipiente, não tenta abrir sua tampa. Uma metade sem
/// vizinho residente não pode ser medida como se fosse um baú simples.
pub fn chest_analog_signal(world: &crate::world::World, pos: IVec3,
    states: &HashMap<IVec3, ChestState>, items: &ItemRegistry) -> u8
{
    if world.is_resident(pos)&&crate::barrel::is_barrel(world.get_block(pos)){
        let weight=states.get(&pos).into_iter().flat_map(|s|s.slots.iter().copied().flatten()).map(|s|crate::item::analog_stack_weight(s,items)).sum();
        return crate::item::inventory_analog_signal(weight,CHEST_SLOTS as u32);
    }
    let pose = |p| chest_pose(world.get_block(p));
    let Some(Opened { view, own }) = resolve_pair(pos, &pose) else { return 0 };
    if chest_mate_offset(own).is_some_and(|d| !world.is_resident(pos + d)) { return 0; }
    let weight = std::iter::once(view.first).chain(view.second)
        .filter_map(|p| states.get(&p))
        .flat_map(|s| s.slots.iter().copied().flatten())
        .map(|s| crate::item::analog_stack_weight(s, items))
        .sum();
    crate::item::inventory_analog_signal(weight, view.len() as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestJoinMode { Auto, Isolated, Against(IVec3) }

/// Retorna o bloco colocado e a célula parceira que precisa de remesh.
/// A casca valida colisão com jogador antes; nada muda se destino inválido.
pub fn place_chest(world:&mut crate::world::World, pos:IVec3,
    mut facing:ChestFacing, mode:ChestJoinMode)->Option<(crate::block::BlockId,Option<IVec3>)> {
    if !world.is_resident(pos) {return None;}
    let current=world.get_block(pos);
    if !current.is_air() && !crate::block::is_fluid(current) {return None;}
    if let ChestJoinMode::Against(other)=mode {
        if let Some(neighbor)=chest_pose(world.get_block(other)) {
            let side=IVec3::new(other.x-pos.x,other.y-pos.y,other.z-pos.z);
            if side==neighbor.facing.clockwise().offset() || side==neighbor.facing.counterclockwise().offset() {
                facing=neighbor.facing;
            }
        }
    }
    let plan=plan_chest_placement(pos,facing,|p|chest_pose(world.get_block(p)),
        |p| match mode {ChestJoinMode::Auto=>true,ChestJoinMode::Isolated=>false,ChestJoinMode::Against(target)=>p==target});
    let id=chest_block(plan.placed);
    world.set_block(pos,id);
    let other=plan.neighbor.map(|(p,state)| {world.set_block_quiet(p,chest_block(state));p});
    Some((id,other))
}

pub fn detach_chest(world:&mut crate::world::World,pos:IVec3)->Option<IVec3> {
    let (other,state)=break_chest_survivor(pos,|p|chest_pose(world.get_block(p)))?;
    world.set_block_quiet(other,chest_block(state));
    Some(other)
}
