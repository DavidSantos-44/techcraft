//! 27 slots e um único proprietário entre caixa colocada e caixa empacotada.
//! O portador no jogo (ItemStack, drop etc.) deve fornecer suas referências
//! para validação antes de persistir. Ainda não registrado na casca.
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::{
    chunk::WORLD_HEIGHT,
    dimension::Dimension,
    item::{persistable_stack, ItemId, ItemRegistry, ItemStack},
    math::IVec3,
    storage::ChestState,
};

/// ID reservado para a interface futura; nenhuma caixa aparece no
/// inventário antes de todos os portadores suportarem o componente.
pub const SHULKER_BOX_ITEM: ItemId = crate::item::ITEM_SHULKER_BOX;
pub const MAX_BOXES: usize = 8192;
pub type BoxId = std::num::NonZeroU32;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct BoxAnchor {
    pub dimension: Dimension,
    pub pos: IVec3,
}

impl BoxAnchor {
    pub(crate) fn valid(self) -> bool {
        (0..WORLD_HEIGHT).contains(&self.pos.y)
            && self.pos.x.abs_diff(0) <= 30_000_000
            && self.pos.z.abs_diff(0) <= 30_000_000
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum BoxOwner { Placed(BoxAnchor), Packed }

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum BoxError { Invalid, Occupied, WrongOwner, Capacity }

#[derive(Debug)]
pub(crate) struct BoxRecord {
    pub owner: BoxOwner,
    pub chest: ChestState,
}

#[derive(Debug)]
pub struct ShulkerBoxes {
    pub(crate) next: u32,
    pub(crate) records: BTreeMap<BoxId,BoxRecord>,
    placed: HashMap<BoxAnchor,BoxId>,
}

impl Default for ShulkerBoxes {
    fn default() -> Self {
        Self { next: 1, records: BTreeMap::new(), placed: HashMap::new() }
    }
}

impl ShulkerBoxes {
    pub fn owner(&self, id: BoxId) -> Option<BoxOwner> {
        self.records.get(&id).map(|row| row.owner)
    }

    pub fn at(&self, anchor: BoxAnchor) -> Option<BoxId> { self.placed.get(&anchor).copied() }
    #[cfg(feature="experimental-shulker-lid")]
    pub(crate) fn placed_count(&self)->usize{self.placed.len()}
    #[cfg(feature="experimental-shulker-lid")]
    pub(crate) fn placed_anchors(&self)->impl Iterator<Item=BoxAnchor>+'_ {self.placed.keys().copied()}


    pub fn create_packed(&mut self) -> Result<BoxId,BoxError> {
        if self.records.len() >= MAX_BOXES { return Err(BoxError::Capacity); }
        let id = BoxId::new(self.next).ok_or(BoxError::Capacity)?;
        self.next = self.next.checked_add(1).ok_or(BoxError::Capacity)?;
        self.records.insert(id,BoxRecord {owner:BoxOwner::Packed,chest:ChestState::new()});
        Ok(id)
    }

    pub fn place(&mut self, id: BoxId, anchor: BoxAnchor) -> Result<(),BoxError> {
        if !anchor.valid() { return Err(BoxError::Invalid); }
        if self.placed.contains_key(&anchor) { return Err(BoxError::Occupied); }
        let row = self.records.get_mut(&id).ok_or(BoxError::WrongOwner)?;
        if row.owner != BoxOwner::Packed { return Err(BoxError::WrongOwner); }
        row.owner = BoxOwner::Placed(anchor);
        self.placed.insert(anchor,id);
        Ok(())
    }

    pub fn pack(&mut self, anchor: BoxAnchor) -> Result<BoxId,BoxError> {
        let id = self.placed.remove(&anchor).ok_or(BoxError::WrongOwner)?;
        self.records.get_mut(&id).expect("índice validado").owner = BoxOwner::Packed;
        Ok(id)
    }

    /// Núcleo da receita vertical casco/baú/casco. A casca só pode
    /// retirar o resultado quando o cursor/inventário puder recebê-lo.
    pub fn craft_packed(&mut self, inputs: &mut [Option<ItemStack>;3], items: &ItemRegistry)
        -> Result<ItemStack,BoxError>
    {
        use crate::item::{ITEM_CHEST,ITEM_SHULKER_SHELL};
        if inputs.iter().zip([ITEM_SHULKER_SHELL,ITEM_CHEST,ITEM_SHULKER_SHELL])
            .any(|(slot,id)| !slot.is_some_and(|s|s.item==id && valid_contents(s,items)))
        { return Err(BoxError::Invalid); }
        let id = self.create_packed()?;
        for slot in inputs {
            let mut stack = slot.take().expect("receita conferida");
            stack.count -= 1;
            if stack.count>0 { *slot=Some(stack); }
        }
        Ok(Self::carrier(id,items))
    }

    fn carrier(id: BoxId, items: &ItemRegistry) -> ItemStack {
        ItemStack {shulker_box:Some(id),..ItemStack::new(items,SHULKER_BOX_ITEM,1)}
    }

    /// Variante sem interface, para o perfil QA. Checa o voxel antes
    /// de consumir o item; não cria nem ativa um chunk para colocação.
    pub fn place_from_slot(&mut self, world: &mut crate::world::World, pos: IVec3,
        slot: &mut Option<ItemStack>, items: &ItemRegistry) -> Result<BoxId,BoxError>
    {
        self.place_from_slot_facing(world,pos,crate::shulker_pose::UP,slot,items)
    }

    /// QA test/fixture carrier, not yet wired to player or dispenser
    /// placement. The old public entry keeps UP and its original bytes.
    pub(crate) fn place_from_slot_facing(&mut self,world:&mut crate::world::World,pos:IVec3,facing:u8,
        slot:&mut Option<ItemStack>,items:&ItemRegistry)->Result<BoxId,BoxError>{
        let block=crate::shulker_pose::block(facing).ok_or(BoxError::Invalid)?;
        let stack = slot.ok_or(BoxError::Invalid)?;
        let id = stack.shulker_box.ok_or(BoxError::Invalid)?;
        // O perfil ainda não representa nome no bloco de destino.
        if stack.item!=SHULKER_BOX_ITEM || stack.name.is_some() || !persistable_stack(stack,items) {
            return Err(BoxError::Invalid);
        }
        if !world.is_resident(pos) || world.get_block(pos)!=crate::block::AIR { return Err(BoxError::Occupied); }
        self.place(id,BoxAnchor {dimension:world.dimension,pos})?;
        world.set_block(pos,block);
        *slot = None;
        Ok(id)
    }

    /// Retira a caixa inteira. O chamador deve conservar o drop ou mover
    /// a pilha para um slot, nunca descartar seus 27 itens silenciosamente.
    pub fn break_into_drop(&mut self, world: &mut crate::world::World, pos: IVec3, items: &ItemRegistry)
        -> Result<crate::drops::DroppedItem,BoxError>
    {
        if !crate::shulker_pose::is_box(world.get_block(pos)) { return Err(BoxError::WrongOwner); }
        let id = self.pack(BoxAnchor {dimension:world.dimension,pos})?;
        world.set_block(pos,crate::block::AIR);
        Ok(crate::drops::DroppedItem::from_block(Self::carrier(id,items),pos))
    }

    pub(crate) fn discard_packed(&mut self,id:BoxId) -> bool {
        self.owner(id)==Some(BoxOwner::Packed) && self.records.remove(&id).is_some()
    }

    pub fn contents(&self, id: BoxId) -> Option<&ChestState> {
        self.records.get(&id).map(|row| &row.chest)
    }

    /// Inserção comum para funil/shift-clique. Conserva a sobra e não
    /// permite caixas aninhadas, nem por rotas sem interface.
    pub fn insert(&mut self, anchor: BoxAnchor, stack: ItemStack, items: &ItemRegistry) -> Option<ItemStack> {
        let Some(id) = self.at(anchor) else { return Some(stack); };
        if !valid_optional_contents(stack,items) { return Some(stack); }
        self.records.get_mut(&id).expect("índice validado").chest.add(stack,items)
    }

    pub fn click(&mut self, anchor: BoxAnchor, slot: usize, cursor: Option<ItemStack>, right: bool,
        items: &ItemRegistry) -> Option<ItemStack>
    {
        let Some(id) = self.at(anchor) else { return cursor; };
        if cursor.is_some_and(|s| !valid_optional_contents(s,items)) { return cursor; }
        self.records.get_mut(&id).expect("índice validado").chest.click_slot(slot,cursor,right,items)
    }

    pub(crate) fn placed_chest_mut(&mut self, anchor: BoxAnchor) -> Option<&mut ChestState> {
        let id = self.at(anchor)?;
        Some(&mut self.records.get_mut(&id)?.chest)
    }

    pub fn extract_one(&mut self, anchor: BoxAnchor, slot: usize) -> Option<ItemStack> {
        let id = self.at(anchor)?;
        let at = self.records.get_mut(&id)?.chest.slots.get_mut(slot)?;
        let stack = (*at)?;
        *at = if stack.count == 1 { None } else { Some(ItemStack {count:stack.count-1,..stack}) };
        Some(ItemStack {count:1,..stack})
    }

    /// Inventário, itens no chão, baús etc. fazem uma reivindicação por
    /// referência. Mais ou menos que uma implica save inconsistente.
    /// Blocos colocados também são conferidos contra os voxels persistidos.
    pub fn validate_claims(&self, claims: impl IntoIterator<Item=(BoxId,BoxOwner)>) -> bool {
        let mut seen = HashSet::new();
        for (id,owner) in claims {
            if !seen.insert(id) || self.owner(id) != Some(owner) { return false; }
        }
        seen.len() == self.records.len()
    }

    pub(crate) fn restore(next: u32, records: BTreeMap<BoxId,BoxRecord>, items: &ItemRegistry) -> Result<Self,BoxError> {
        if next == 0 || records.len() > MAX_BOXES { return Err(BoxError::Invalid); }
        let mut placed = HashMap::new();
        for (&id,row) in &records {
            if id.get() >= next || row.chest.slots.iter().flatten().any(|&s| !valid_optional_contents(s,items)) {
                return Err(BoxError::Invalid);
            }
            if let BoxOwner::Placed(anchor) = row.owner {
                if !anchor.valid() || placed.insert(anchor,id).is_some() { return Err(BoxError::Invalid); }
            }
        }
        Ok(Self {next,records,placed})
    }
}

pub(crate) fn valid_contents(stack: ItemStack, items: &ItemRegistry) -> bool {
    stack.item != SHULKER_BOX_ITEM && stack.shulker_box.is_none() && persistable_stack(stack,items)
}

/// V36/V37 optional profiles have no V94 fish envelope of their own.
/// Reject the new payload at every entry instead of silently downgrading.
pub(crate) fn valid_optional_contents(stack:ItemStack,items:&ItemRegistry)->bool{
    stack.fish_bucket_health.is_none()&&stack.item!=crate::item::ITEM_SALMON_BUCKET&&valid_contents(stack,items)
}
