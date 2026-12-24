//! DVXL36/37: perfil opt-in. O DVXL interior continua no formato antigo,
//! identificadores são ligados ao portador correto somente após conferir
//! checksum, mundo, posição, slots e unicidade. Não ligado ao menu comum.
use std::collections::{BTreeMap,HashMap};

use super::{crc32,game_from_bytes,write_slot,Reader,SaveError,SaveGame,shulker_box_archive};
use crate::{
    block::{is_chest,SHULKER_BOX_QA},
    chunk::CHUNK_SIZE,
    item::{ItemRegistry,ItemStack,ITEM_SHULKER_BOX},
    math::IVec3,
    shulker_box::{BoxAnchor,BoxId,BoxOwner,ShulkerBoxes,MAX_BOXES},
    storage::ChestState,
    world::World,
};

pub const VERSION: u32 = 36;
const CAP_INNER: usize = 256 * 1024 * 1024;
const CAP_BOX_BYTES: usize = MAX_BOXES * (18 + 27 * 265) + 16;
const CAP_PROFILE_36: usize = CAP_INNER+CAP_BOX_BYTES+MAX_BOXES*20+24;
const HOPPER_VERSION: u32 = 37;
const CAP_HOPPER_ROWS: usize = 8192;
pub const MACHINE_VERSION:u32=105;
const CAP_PROFILE_37: usize = CAP_PROFILE_36 + CAP_HOPPER_ROWS*(13+4*265) + 20;
const CAP_PROFILE: usize = CAP_PROFILE_37 + MAX_BOXES*(20+265)+16;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct MachineCarrier {dim:u8,pos:IVec3,slot:u8,block:crate::block::BlockId,stack:ItemStack}
impl MachineCarrier { fn key(&self)->(u8,i32,i32,i32,u8){(self.dim,self.pos.x,self.pos.y,self.pos.z,self.slot)} }
pub(crate) fn collect_machine_carriers<'a>(worlds:impl IntoIterator<Item=&'a World>,items:&ItemRegistry)->Result<Vec<MachineCarrier>,SaveError>{
    let mut rows=Vec::new();
    for w in worlds { for (&pos,inv) in &w.dispensers.inventories {
        for (slot,stack) in inv.slots.iter().enumerate() {
            let Some(stack)=*stack else{continue;};
            if stack.item!=ITEM_SHULKER_BOX && stack.shulker_box.is_none(){continue;}
            if !valid_machine_stack(stack,items)||!w.is_resident(pos)||crate::dispenser::state(w.get_block(pos)).is_none(){return Err(corrupt());}
            rows.push(MachineCarrier{dim:w.dimension.id(),pos,slot:slot as u8,block:w.get_block(pos),stack});
        }
    }}
    rows.sort_unstable_by_key(MachineCarrier::key);
    if rows.len()>MAX_BOXES||rows.windows(2).any(|x|x[0].key()>=x[1].key()){return Err(corrupt());}Ok(rows)
}
fn valid_machine_stack(stack:ItemStack,items:&ItemRegistry)->bool{
    stack.item==ITEM_SHULKER_BOX&&stack.shulker_box.is_some()&&stack.count==1&&stack.durability.is_none()
        &&stack.enchants.is_empty()&&crate::item::persistable_stack(stack,items)
}
fn apply_machines(model:&mut SaveGame,rows:&[MachineCarrier],items:&ItemRegistry,claims:&mut Vec<(BoxId,BoxOwner)>)->Result<(),SaveError>{
    if rows.len()>MAX_BOXES||rows.windows(2).any(|x|x[0].key()>=x[1].key()){return Err(corrupt());}
    // No raw box may leak through the projected DPT1, even on legacy signed profiles.
    let worlds=std::iter::once(&model.world).chain(model.others.iter().map(|d|&d.world));
    if worlds.flat_map(|w|w.dispensers.inventories.values()).flat_map(|i|i.slots.iter().flatten()).any(|s|s.item==ITEM_SHULKER_BOX||s.shulker_box.is_some()){return Err(corrupt());}
    for row in rows {
        if !valid_machine_stack(row.stack,items){return Err(corrupt());}
        let w=if model.dimension.id()==row.dim {&mut model.world}else{&mut model.others.iter_mut().find(|d|d.dimension.id()==row.dim).ok_or_else(corrupt)?.world};
        if !w.is_resident(row.pos)||w.get_block(row.pos)!=row.block||crate::dispenser::state(row.block).is_none(){return Err(corrupt());}
        let slot=w.dispensers.inventories.get_mut(&row.pos).and_then(|inv|inv.slots.get_mut(row.slot as usize)).ok_or_else(corrupt)?;
        if slot.is_some(){return Err(corrupt());}*slot=Some(row.stack);
        claims.push((row.stack.shulker_box.ok_or_else(corrupt)?,BoxOwner::Packed));
    }Ok(())
}

/// Quatro slots adicionais; o primeiro continua no nó legado.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct HopperExtension {
    pub dimension: u8,
    pub pos: IVec3,
    pub tail: [Option<ItemStack>;4],
}

impl HopperExtension {
    fn key(&self) -> (u8,i32,i32,i32) { (self.dimension,self.pos.x,self.pos.y,self.pos.z) }
}

pub fn collect_hopper_extensions<'a>(
    worlds:impl IntoIterator<Item=(&'a World,&'a crate::tech::TechState)>,
) -> Result<Vec<HopperExtension>,SaveError> {
    let mut rows=Vec::new();
    for (world,tech) in worlds {
        for (&pos,node) in &tech.kinetic.nodes {
            let Some(&tail)=node.hopper_extra_qa.as_deref() else { continue; };
            if world.get_block(pos)!=crate::block::HOPPER || rows.len()>=CAP_HOPPER_ROWS||tail.iter().flatten().any(|&s|!crate::shulker_box::optional_contents_supported(s)) {
                return Err(corrupt());
            }
            rows.push(HopperExtension {dimension:world.dimension.id(),pos,tail});
        }
    }
    rows.sort_unstable_by_key(HopperExtension::key);
    Ok(rows)
}

fn apply_hoppers(model:&mut SaveGame,rows:&[HopperExtension],items:&ItemRegistry) -> Result<(),SaveError> {
    if rows.len()>CAP_HOPPER_ROWS || rows.windows(2).any(|pair|pair[0].key()>=pair[1].key()) {
        return Err(corrupt());
    }
    for entry in rows {
        if entry.tail.iter().all(Option::is_none)
            || entry.tail.iter().flatten().any(|&stack|!crate::shulker_box::valid_optional_contents(stack,items)) {
            return Err(corrupt());
        }
        let (world,tech)=if model.dimension.id()==entry.dimension {
            (&model.world,&mut model.tech)
        } else {
            let other=model.others.iter_mut().find(|s|s.dimension.id()==entry.dimension).ok_or_else(corrupt)?;
            (&other.world,&mut other.tech)
        };
        if !world.is_resident(entry.pos) || world.get_block(entry.pos)!=crate::block::HOPPER {
            return Err(corrupt());
        }
        let node=tech.kinetic.nodes.get_mut(&entry.pos).ok_or_else(corrupt)?;
        if node.hopper_extra_qa.is_some() { return Err(corrupt()); }
        node.hopper_extra_qa=Some(Box::new(entry.tail));
    }
    Ok(())
}


#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Carrier {
    Inventory(u16),
    Offhand,
    Ground { dim: u8, row: u16 },
    Chest { dim: u8, x: i32, y: i32, z: i32, slot: u16 },
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Binding { pub carrier: Carrier, pub box_id: BoxId }

fn corrupt() -> SaveError { SaveError::CorruptChunk }

impl Binding {
    /// Chamada nos slots vivos antes de produzir a projeção binária.
    pub fn from_slot(carrier: Carrier, slot: Option<ItemStack>) -> Result<Option<Self>,SaveError> {
        let Some(stack) = slot else { return Ok(None); };
        match (stack.item==ITEM_SHULKER_BOX,stack.shulker_box) {
            (true,Some(box_id)) if stack.count==1 && stack.durability.is_none() && stack.enchants.is_empty() =>
                Ok(Some(Self {carrier,box_id})),
            (false,None) => Ok(None),
            _ => Err(corrupt()),
        }
    }
}

fn bind_slot(
    slot: &mut Option<ItemStack>, at: Carrier, pending: &mut BTreeMap<Carrier,BoxId>,
    claims: &mut Vec<(BoxId,BoxOwner)>,
) -> Result<(),SaveError> {
    match (slot,pending.remove(&at)) {
        (Some(stack),Some(id)) if stack.item == ITEM_SHULKER_BOX && stack.count == 1
            && stack.shulker_box.is_none() && stack.durability.is_none() && stack.enchants.is_empty() =>
        {
            stack.shulker_box = Some(id);
            claims.push((id,BoxOwner::Packed));
            Ok(())
        }
        (Some(stack),None) if stack.item != ITEM_SHULKER_BOX => Ok(()),
        (None,None) => Ok(()),
        _ => Err(corrupt()),
    }
}

fn bind_dimension(
    world: &mut World, chests: &mut HashMap<IVec3,ChestState>, boxes: &ShulkerBoxes,
    pending: &mut BTreeMap<Carrier,BoxId>, claims: &mut Vec<(BoxId,BoxOwner)>, items: &ItemRegistry,
) -> Result<(),SaveError> {
    let dimension = world.dimension;
    let dim = dimension.id();
    for (&p,chest) in chests {
        if chest.slots.iter().flatten().any(|s|s.item==ITEM_SHULKER_BOX) && !(is_chest(world.get_block(p))||crate::barrel::is_barrel(world.get_block(p))) {
            return Err(corrupt());
        }
        for (i,slot) in chest.slots.iter_mut().enumerate() {
            bind_slot(slot,Carrier::Chest {dim,x:p.x,y:p.y,z:p.z,slot:i as u16},pending,claims)?;
        }
    }
    let mut drops = world.take_drop_records();
    for (i,drop) in drops.iter_mut().enumerate() {
        let mut slot = Some(drop.stack);
        bind_slot(&mut slot,Carrier::Ground {dim,row:i as u16},pending,claims)?;
        drop.stack = slot.ok_or_else(corrupt)?;
    }
    world.set_drop_records(&drops,items).map_err(|_|corrupt())?;
    let width = CHUNK_SIZE as usize;
    for chunk in world.chunks() {
        for (idx,&block) in chunk.blocks().iter().enumerate() {
            if block != SHULKER_BOX_QA { continue; }
            let x = chunk.pos.x.checked_mul(CHUNK_SIZE).and_then(|x|x.checked_add((idx%width) as i32));
            let z = chunk.pos.z.checked_mul(CHUNK_SIZE).and_then(|z|z.checked_add((idx/width%width) as i32));
            let pos = IVec3::new(x.ok_or_else(corrupt)?,(idx/(width*width)) as i32,z.ok_or_else(corrupt)?);
            let anchor = BoxAnchor {dimension,pos};
            claims.push((boxes.at(anchor).ok_or_else(corrupt)?,BoxOwner::Placed(anchor)));
        }
    }
    Ok(())
}

fn forbid(slots: impl IntoIterator<Item=Option<ItemStack>>) -> Result<(),SaveError> {
    if slots.into_iter().flatten().any(|s|s.item==ITEM_SHULKER_BOX) { Err(corrupt()) } else { Ok(()) }
}

fn bind_game(game: &mut SaveGame, boxes: &ShulkerBoxes, bindings: &[Binding], machines:&[MachineCarrier], items:&ItemRegistry)
    -> Result<Vec<(BoxId,BoxOwner)>,SaveError>
{
    if bindings.len() > MAX_BOXES { return Err(corrupt()); }
    let mut pending = BTreeMap::new();
    for binding in bindings {
        if pending.insert(binding.carrier,binding.box_id).is_some() { return Err(corrupt()); }
    }
    let mut got = Vec::new();
    if let Some(player) = game.player.as_mut() {
        for (i,slot) in player.survival.inventory.slots.iter_mut().enumerate() {
            bind_slot(slot,Carrier::Inventory(i as u16),&mut pending,&mut got)?;
        }
        bind_slot(player.survival.offhand_slot_mut(),Carrier::Offhand,&mut pending,&mut got)?;
        forbid(player.survival.armor)?;
    }
    macro_rules! bind_one {
        ($dim:expr) => {{
            let d = $dim;
            forbid(d.furnaces.values().flat_map(|f|[f.input,f.fuel,f.output]))?;
            forbid(d.enchanting.values().flat_map(|s|[s.item,s.lapis]))?;
            forbid(d.anvils.values().flat_map(|s|[s.left,s.right]))?;
            forbid(d.brewing.values().flat_map(|s|[s.ingredient,s.fuel,s.bottles[0],s.bottles[1],s.bottles[2]]))?;
            bind_dimension(&mut d.world,&mut d.chests,boxes,&mut pending,&mut got,items)?;
        }};
    }
    bind_one!(&mut *game);
    for other in &mut game.others { bind_one!(other); }
    apply_machines(game,machines,items,&mut got)?;
    if !pending.is_empty() || !boxes.validate_claims(got.iter().copied()) { return Err(corrupt()); }
    Ok(got)
}

fn write_binding(out:&mut Vec<u8>, b:Binding) {
    out.extend_from_slice(&b.box_id.get().to_le_bytes());
    match b.carrier {
        Carrier::Inventory(slot) => {
            out.push(0);
            out.extend_from_slice(&slot.to_le_bytes());
        }
        Carrier::Offhand => out.push(1),
        Carrier::Ground {dim,row} => {
            out.extend_from_slice(&[2,dim]);
            out.extend_from_slice(&row.to_le_bytes());
        }
        Carrier::Chest {dim,x,y,z,slot} => {
            out.extend_from_slice(&[3,dim]);
            for p in [x,y,z] { out.extend_from_slice(&p.to_le_bytes()); }
            out.extend_from_slice(&slot.to_le_bytes());
        }
    }
}

fn read_binding(r:&mut Reader<'_>) -> Result<Binding,SaveError> {
    let box_id = BoxId::new(r.u32()?).ok_or_else(corrupt)?;
    let carrier = match r.u8()? {
        0 => Carrier::Inventory(r.u16()?),
        1 => Carrier::Offhand,
        2 => Carrier::Ground {dim:r.u8()?,row:r.u16()?},
        3 => Carrier::Chest {dim:r.u8()?,x:r.i32()?,y:r.i32()?,z:r.i32()?,slot:r.u16()?},
        _ => return Err(corrupt()),
    };
    Ok(Binding {carrier,box_id})
}

/// Recebe a projeção legada recém-serializada e referências recolhidas
/// pelo chamador. Uma referência com slot/voxel divergente falha antes
/// de produzir qualquer byte de envelope.
pub fn seal(inner:&[u8], boxes:&ShulkerBoxes, bindings:&[Binding], items:&ItemRegistry)
    -> Result<Vec<u8>,SaveError>
{
    if inner.len() > CAP_INNER { return Err(corrupt()); }
    let mut model = game_from_bytes(inner)?;
    super::validate_shulker_astra_scope(&model)?;
    let claims = bind_game(&mut model,boxes,bindings,&[],items)?;
    super::validate_hive_bundle_game(&model,Some(boxes))?;
    let payload = shulker_box_archive::encode(boxes,claims)?;
    if payload.is_empty() { return Ok(inner.to_vec()); }
    let mut ordered = bindings.to_vec();
    ordered.sort_unstable_by_key(|entry|entry.carrier);
    let mut bytes = Vec::with_capacity(20+inner.len()+payload.len()+20*ordered.len());
    bytes.extend_from_slice(b"DVXL");
    bytes.extend_from_slice(&VERSION.to_le_bytes());
    bytes.extend_from_slice(&(inner.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(ordered.len() as u32).to_le_bytes());
    for entry in ordered { write_binding(&mut bytes,entry); }
    bytes.extend_from_slice(&payload);
    bytes.extend_from_slice(inner);
    bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
    Ok(bytes)
}

pub fn seal_with_hoppers(inner:&[u8],boxes:&ShulkerBoxes,bindings:&[Binding],
    rows:&[HopperExtension],items:&ItemRegistry) -> Result<Vec<u8>,SaveError> {
    let old=seal(inner,boxes,bindings,items)?;
    if rows.is_empty() {return Ok(old);}
    let (mut model,opened)=open_36(&old,items)?;
    apply_hoppers(&mut model,rows,items)?;
    super::validate_hive_bundle_game(&model,Some(&opened))?;
    let mut out=b"DVXL".to_vec();
    out.extend_from_slice(&HOPPER_VERSION.to_le_bytes());
    out.extend_from_slice(&(old.len() as u32).to_le_bytes());
    out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    for row in rows {
        out.push(row.dimension);
        for n in [row.pos.x,row.pos.y,row.pos.z] {out.extend_from_slice(&n.to_le_bytes());}
        for s in row.tail {write_slot(&mut out,s);}
    }
    out.extend_from_slice(&old);
    out.extend_from_slice(&crc32(&out).to_le_bytes());
    Ok(out)
}

pub(crate) fn seal_with_machines(inner:&[u8],boxes:&ShulkerBoxes,bindings:&[Binding],hoppers:&[HopperExtension],machines:&[MachineCarrier],items:&ItemRegistry)->Result<Vec<u8>,SaveError>{
    if machines.is_empty(){return seal_with_hoppers(inner,boxes,bindings,hoppers,items);}
    if inner.len()>CAP_INNER||bindings.len()+machines.len()>MAX_BOXES{return Err(corrupt());}
    let mut model=game_from_bytes(inner)?;
    super::validate_shulker_astra_scope(&model)?;
    let claims=bind_game(&mut model,boxes,bindings,machines,items)?;
    apply_hoppers(&mut model,hoppers,items)?;
    super::validate_hive_bundle_game(&model,Some(boxes))?;
    let archive=shulker_box_archive::encode(boxes,claims)?;
    let mut out=b"DVXL".to_vec();
    for n in [MACHINE_VERSION,inner.len()as u32,archive.len()as u32,bindings.len()as u32,hoppers.len()as u32,machines.len()as u32]{out.extend_from_slice(&n.to_le_bytes());}
    let mut ordered=bindings.to_vec();ordered.sort_unstable_by_key(|b|b.carrier);
    for b in ordered{write_binding(&mut out,b);}
    for row in hoppers{out.push(row.dimension);for n in [row.pos.x,row.pos.y,row.pos.z]{out.extend_from_slice(&n.to_le_bytes());}for slot in row.tail{write_slot(&mut out,slot);}}
    for row in machines{
        out.push(row.dim);for n in [row.pos.x,row.pos.y,row.pos.z]{out.extend_from_slice(&n.to_le_bytes());}
        out.push(row.slot);out.extend_from_slice(&row.block.0.to_le_bytes());out.extend_from_slice(&row.stack.shulker_box.unwrap().get().to_le_bytes());write_slot(&mut out,Some(row.stack));
    }
    out.extend_from_slice(&archive);out.extend_from_slice(inner);out.extend_from_slice(&crc32(&out).to_le_bytes());Ok(out)
}
fn open_105(bytes:&[u8],items:&ItemRegistry)->Result<(SaveGame,ShulkerBoxes),SaveError>{
    if bytes.len()<32||bytes.len()>CAP_PROFILE{return Err(corrupt());}
    let (payload,crc)=bytes.split_at(bytes.len()-4);
    if crc32(payload)!=u32::from_le_bytes(crc.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let mut r=Reader{data:payload,at:8};let inner_len=r.u32()?as usize;let box_len=r.u32()?as usize;
    let n=r.u32()?as usize;let h=r.u32()?as usize;let m=r.u32()?as usize;
    if inner_len>CAP_INNER||box_len==0||box_len>CAP_BOX_BYTES||n>MAX_BOXES||m==0||m>MAX_BOXES-n||h>CAP_HOPPER_ROWS{return Err(corrupt());}
    let mut bindings=Vec::with_capacity(n);for _ in 0..n{let b=read_binding(&mut r)?;if bindings.last().is_some_and(|last:&Binding|last.carrier>=b.carrier){return Err(corrupt());}bindings.push(b);}
    let mut hoppers=Vec::with_capacity(h);
    let mut canonical=Vec::with_capacity(265);
    for _ in 0..h{
        let dimension=r.u8()?;let pos=r.ivec3(0)?;let mut tail=[None;4];
        for slot in &mut tail{let start=r.at;*slot=r.slot(5)?;canonical.clear();write_slot(&mut canonical,*slot);if r.data[start..r.at]!=canonical{return Err(corrupt());}}
        hoppers.push(HopperExtension{dimension,pos,tail});
    }
    let mut machines=Vec::with_capacity(m);
    for _ in 0..m{
        let dim=r.u8()?;let pos=r.ivec3(0)?;let slot=r.u8()?;let block=crate::block::BlockId(r.u16()?);let id=BoxId::new(r.u32()?).ok_or_else(corrupt)?;
        let start=r.at;let mut stack=r.slot(70)?.ok_or_else(corrupt)?;canonical.clear();write_slot(&mut canonical,Some(stack));if r.data[start..r.at]!=canonical{return Err(corrupt());}
        stack.shulker_box=Some(id);machines.push(MachineCarrier{dim,pos,slot,block,stack});
    }
    let boxes=shulker_box_archive::decode_unbound(r.take(box_len)?,items)?;
    let mut model=game_from_bytes(r.take(inner_len)?)?;
    super::validate_shulker_astra_scope(&model)?;
    if r.at!=payload.len(){return Err(corrupt());}
    bind_game(&mut model,&boxes,&bindings,&machines,items)?;apply_hoppers(&mut model,&hoppers,items)?;
    super::validate_hive_bundle_game(&model,Some(&boxes))?;Ok((model,boxes))
}
pub fn open(bytes:&[u8], items:&ItemRegistry) -> Result<(SaveGame,ShulkerBoxes),SaveError> {
    if super::save_version_of(bytes)==Some(MACHINE_VERSION){return open_105(bytes,items);}
    if super::save_version_of(bytes)!=Some(HOPPER_VERSION) { return open_36(bytes,items); }
    if bytes.len()<20 || bytes.len()>CAP_PROFILE_37 {return Err(corrupt());}
    let (payload,crc)=bytes.split_at(bytes.len()-4);
    if crc32(payload)!=u32::from_le_bytes(crc.try_into().unwrap()) {return Err(SaveError::ChecksumMismatch);}
    let mut r=Reader{data:payload,at:8};
    let nested_len=r.u32()? as usize;
    let count=r.u32()? as usize;
    if nested_len>CAP_PROFILE_36 || !(1..=CAP_HOPPER_ROWS).contains(&count) {return Err(corrupt());}
    let mut rows=Vec::with_capacity(count);
    let mut canonical=Vec::with_capacity(265);
    for _ in 0..count {
        let dimension=r.u8()?;
        let pos=r.ivec3(0)?;
        let mut tail=[None;4];
        for slot in &mut tail {
            let start=r.at;
            *slot=r.slot(5)?;
            canonical.clear();
            write_slot(&mut canonical,*slot);
            if r.data[start..r.at]!=canonical {return Err(corrupt());}
        }
        rows.push(HopperExtension{dimension,pos,tail});
    }
    let (mut model,boxes)=open_36(r.take(nested_len)?,items)?;
    if r.at!=payload.len() {return Err(corrupt());}
    apply_hoppers(&mut model,&rows,items)?;
    super::validate_hive_bundle_game(&model,Some(&boxes))?;
    Ok((model,boxes))
}

fn open_36(bytes:&[u8], items:&ItemRegistry) -> Result<(SaveGame,ShulkerBoxes),SaveError> {
    if bytes.len()<24 || bytes.len()>CAP_PROFILE_36 { return Err(corrupt()); }
    let (payload,tag) = bytes.split_at(bytes.len()-4);
    if crc32(payload)!=u32::from_le_bytes(tag.try_into().unwrap()) { return Err(SaveError::ChecksumMismatch); }
    let mut r = Reader {data:payload,at:0};
    if r.take(4)?!=b"DVXL" { return Err(SaveError::BadMagic); }
    let version = r.u32()?;
    if version!=VERSION { return Err(SaveError::UnsupportedVersion(version)); }
    let inner_len = r.u32()? as usize;
    let box_len = r.u32()? as usize;
    let count = r.u32()? as usize;
    if inner_len>CAP_INNER || box_len==0 || box_len>CAP_BOX_BYTES || count>MAX_BOXES { return Err(corrupt()); }
    let mut bindings = Vec::with_capacity(count);
    for _ in 0..count {
        let b = read_binding(&mut r)?;
        if bindings.last().is_some_and(|last: &Binding|last.carrier>=b.carrier) { return Err(corrupt()); }
        bindings.push(b);
    }
    let boxes = shulker_box_archive::decode_unbound(r.take(box_len)?,items)?;
    let mut model = game_from_bytes(r.take(inner_len)?)?;
    super::validate_shulker_astra_scope(&model)?;
    if r.at!=payload.len() { return Err(corrupt()); }
    bind_game(&mut model,&boxes,&bindings,&[],items)?;
    super::validate_hive_bundle_game(&model,Some(&boxes))?;
    Ok((model,boxes))
}

pub const QA_ROOT_ENV: &str = "TECHCRAFT_QA_SHULKER_ROOT";
pub const QA_SLUG: &str = "qa-caixa-shulker";
const TEMP_FILE: &str = "mundo.dvxl.shulker.tmp";

/// Não abre um save homônimo fora do subdiretório descartável, nem
/// atravessa um link do diretório/arquivo para outro save.
pub fn is_qa_save(path: &std::path::Path, root: &std::path::Path) -> bool {
    let Some(expected)=root.canonicalize().ok().map(|root|
        root.join("mundos").join(QA_SLUG).join(crate::shell::WORLD_SAVE_FILE)) else { return false; };
    path.canonicalize().is_ok_and(|p| p==expected)
}

#[derive(Debug)]
pub struct QaSession {
    root: std::path::PathBuf,
    path: std::path::PathBuf,
    last_crc: u32,
    base_seed: u64,
    pub boxes: ShulkerBoxes,
}

impl QaSession {
    pub fn open(root: &std::path::Path, path: &std::path::Path, items: &ItemRegistry)
        -> Result<(Self,SaveGame),SaveError>
    {
        use std::io::Read;
        if !is_qa_save(path,root) { return Err(corrupt()); }
        let root = root.canonicalize()?;
        let path = path.canonicalize()?;
        let limit = CAP_PROFILE;
        let mut bytes = Vec::new();
        std::fs::File::open(&path)?.take(limit as u64+1).read_to_end(&mut bytes)?;
        let (game,boxes) = open(&bytes,items)?;
        let last_crc = crc32(&bytes[..bytes.len()-4]);
        Ok((Self {root,path,last_crc,base_seed:game.base_seed,boxes},game))
    }

    /// Monta as referências dos portadores antes de qualquer escrita.
    /// O snapshot base mantém seus bytes canônicos; o perfil nunca
    /// salva em caminho de mundo comum.
    pub fn write(&mut self, path:&std::path::Path, inner:&[u8], bindings:&[Binding],
        hoppers:&[HopperExtension],items:&ItemRegistry)
        -> Result<(),SaveError>
    {
        self.write_with_machines(path,inner,bindings,hoppers,&[],items)
    }
    pub(crate) fn write_with_machines(&mut self,path:&std::path::Path,inner:&[u8],bindings:&[Binding],hoppers:&[HopperExtension],machines:&[MachineCarrier],items:&ItemRegistry)->Result<(),SaveError>{
        use std::io::{Read,Write};
        if !is_qa_save(path,&self.root) || path.canonicalize()?!=self.path
            || game_from_bytes(inner)?.base_seed!=self.base_seed
        { return Err(corrupt()); }
        let bytes=seal_with_machines(inner,&self.boxes,bindings,hoppers,machines,items)?;
        if !matches!(super::save_version_of(&bytes),Some(VERSION | HOPPER_VERSION | MACHINE_VERSION)) { return Err(corrupt()); }
        let parent = self.path.parent().ok_or_else(corrupt)?;
        let temp = parent.join(TEMP_FILE);
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let result = (|| {
            let limit = CAP_PROFILE;
            let mut old = Vec::new();
            std::fs::File::open(&self.path)?.take(limit as u64+1).read_to_end(&mut old)?;
            if old.len()<24 || old.len()>limit || crc32(&old[..old.len()-4])!=self.last_crc
                || old[old.len()-4..] != self.last_crc.to_le_bytes()
            { return Err(corrupt()); }
            file.write_all(&bytes)?;
            file.sync_all()?;
            Ok(())
        })();
        drop(file);
        let result = result.and_then(|()| std::fs::rename(&temp,&self.path).map_err(Into::into));
        if result.is_err() { let _ = std::fs::remove_file(&temp); }
        result?;
        self.last_crc = u32::from_le_bytes(bytes[bytes.len()-4..].try_into().unwrap());
        Ok(())
    }
}

pub fn collect_bindings<'a>(
    player:&super::PlayerSave,
    worlds:impl IntoIterator<Item=(&'a World,&'a HashMap<IVec3,ChestState>)>,
) -> Result<Vec<Binding>,SaveError> {
    let mut out = Vec::new();
    for (i,slot) in player.survival.inventory.slots.iter().enumerate() {
        out.extend(Binding::from_slot(Carrier::Inventory(i as u16),*slot)?);
    }
    out.extend(Binding::from_slot(Carrier::Offhand,player.survival.offhand())?);
    for (world,chests) in worlds {
        let dim = world.dimension.id();
        for (i,drop) in world.drop_records().iter().enumerate() {
            out.extend(Binding::from_slot(Carrier::Ground {dim,row:i as u16},Some(drop.stack))?);
        }
        for (p,chest) in chests {
            for (i,slot) in chest.slots.iter().enumerate() {
                out.extend(Binding::from_slot(Carrier::Chest {dim,x:p.x,y:p.y,z:p.z,slot:i as u16},*slot)?);
            }
        }
    }
    if out.len()>MAX_BOXES { return Err(corrupt()); }
    Ok(out)
}

#[cfg(test)]
mod machine_carrier_tests{
    use super::*;
    use crate::{dispenser::{self,Kind,State},item::{ITEM_DIAMOND,ItemName},math::Vec3,survival::SurvivalState};
    #[test]
    fn shulker105_codec_canonical_unique_and_legacy(){
        let items=ItemRegistry::new();let mut world=World::new(117);
        let p=IVec3::new(4,150,5);let q=p+IVec3::new(1,0,0);
        let block=dispenser::block(State{kind:Kind::Dropper,facing:0,triggered:false});
        for pos in [p,q]{world.set_block_quiet(pos,block);}
        let keep=Some(ItemStack::new(&items,ITEM_DIAMOND,9));world.dispensers.inventories.get_mut(&q).unwrap().slots[0]=keep;
        let feet=Vec3::new(4.5,151.,5.5);let player=super::super::PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
        let inner=super::super::game_to_bytes(&world,Some(&player),&HashMap::new());
        let mut boxes=ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
        let mut packed=ItemStack::new(&items,ITEM_SHULKER_BOX,1);packed.shulker_box=Some(id);packed.name=ItemName::new("Baú original");
        let row=MachineCarrier{dim:world.dimension.id(),pos:p,slot:0,block,stack:packed};
        let content=Some(ItemStack::new(&items,ITEM_DIAMOND,23));boxes.records.get_mut(&id).unwrap().chest.slots[26]=content;
        let bytes=seal_with_machines(&inner,&boxes,&[],&[],&[row],&items).unwrap();
        assert_eq!(super::super::save_version_of(&bytes),Some(MACHINE_VERSION));
        let (model,archived)=open(&bytes,&items).unwrap();
        assert_eq!(model.world.dispensers.inventories[&p].slots[0],Some(packed));
        assert_eq!(model.world.dispensers.inventories[&q].slots[0],keep);
        assert_eq!(archived.contents(id).unwrap().slots[26],content);
        assert_eq!(seal_with_machines(&inner,&archived,&[],&[],&[row],&items).unwrap(),bytes);
        for broken in [
            MachineCarrier{slot:9,..row},MachineCarrier{pos:q,..row},MachineCarrier{dim:99,..row},
            MachineCarrier{block:dispenser::block(State{kind:Kind::Dispenser,facing:0,triggered:false}),..row},
            MachineCarrier{stack:ItemStack{shulker_box:None,..packed},..row},
            MachineCarrier{stack:ItemStack{count:2,..packed},..row},
            MachineCarrier{pos:p+IVec3::new(0,1,0),..row},
        ]{assert!(seal_with_machines(&inner,&boxes,&[],&[],&[broken],&items).is_err());}
        assert!(seal_with_machines(&inner,&boxes,&[],&[],&[row,row],&items).is_err());
        assert!(seal_with_machines(&inner,&boxes,&[],&[],&[row,MachineCarrier{slot:1,..row}],&items).is_err());
        // Re-check malformed decoded row despite a valid CRC.
        for offset in [28usize,41,42,44,48,50]{
            let mut corrupt_bytes=bytes.clone();corrupt_bytes[offset]^=0x80;
            let end=corrupt_bytes.len()-4;let crc=crc32(&corrupt_bytes[..end]);corrupt_bytes[end..].copy_from_slice(&crc.to_le_bytes());
            assert!(open(&corrupt_bytes,&items).is_err(),"offset {offset}");
        }
        let mut player=player;player.survival.inventory.slots[0]=Some(packed);
        let legacy_inner=super::super::game_to_bytes(&world,Some(&player),&HashMap::new());
        let old=[Binding{carrier:Carrier::Inventory(0),box_id:id}];
        assert!(seal_with_machines(&legacy_inner,&boxes,&old,&[],&[row],&items).is_err());
        let legacy=seal(&legacy_inner,&boxes,&old,&items).unwrap();
        assert_eq!(seal_with_machines(&legacy_inner,&boxes,&old,&[],&[],&items).unwrap(),legacy);
        assert_eq!(super::super::save_version_of(&legacy),Some(36));
        println!("SHULKER_MACHINE_V105_CORE_OK canonical=1 malformed=13 duplicate=3 legacy_exact=1 preserve_slot=1");
    }
}

#[cfg(all(test,feature="qa-omen-app"))]
#[test]
fn shulker_actual_seal_and_forged_reader_reject_itemless_omen_capsules(){
    use super::{PlayerSave,SaveExtras,game_to_bytes_shulker_projection,save_version_of};
    use crate::{omen_qa::{Phase,SavedOmen,APP_SEED,APP_MARK},math::Vec3,survival::SurvivalState,weather::Weather};
    let items=ItemRegistry::new();let mut w=World::new(APP_SEED);w.set_block_quiet(APP_MARK,crate::block::GOLD_BLOCK);
    let mut boxes=ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
    let mut packed=ItemStack::new(&items,ITEM_SHULKER_BOX,1);packed.shulker_box=Some(id);
    let mut s=SurvivalState::new();s.inventory.slots[0]=Some(packed);
    let feet=Vec3::new(4.5,151.,4.5);let player=PlayerSave::new(feet,0.,0.,feet,s);
    let bindings=[Binding{carrier:Carrier::Inventory(0),box_id:id}];
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode=|w:&World|game_to_bytes_shulker_projection(APP_SEED,w,&player,&ex,&[],&Weather::new(APP_SEED),None,&Default::default()).unwrap();
    let plain=encode(&w);let signed=seal(&plain,&boxes,&bindings,&items).unwrap();assert_eq!(save_version_of(&signed),Some(VERSION));
    let (got,restored)=open(&signed,&items).unwrap();assert_eq!(got.player.unwrap().survival.inventory.slots[0],Some(packed));assert_eq!(seal(&plain,&restored,&bindings,&items).unwrap(),signed);
    let start=signed.len()-4-plain.len();assert_eq!(&signed[start..signed.len()-4],plain);
    let center=crate::village::village_center(APP_SEED,(0,0)).unwrap();
    let origin=Vec3::new(center.x as f32+0.5,center.y as f32+1.,center.z as f32+0.5);
    for record in [
        SavedOmen{phase:Phase::None,captain_claimed:true,remainder:0},
        SavedOmen{phase:Phase::Bad{level:1,ticks:120000},captain_claimed:false,remainder:0},
        SavedOmen{phase:Phase::Trial{level:1,ticks:17999},captain_claimed:false,remainder:500000007},
        SavedOmen{phase:Phase::Raid{level:1,ticks:0,origin,center},captain_claimed:true,remainder:0},
    ]{
        w.camaras.saved_omen=Some(record);let inner=encode(&w);
        assert_eq!(game_from_bytes(&inner).unwrap().world.camaras.saved_omen,Some(record));
        assert!(matches!(seal(&inner,&boxes,&bindings,&items),Err(SaveError::CorruptChunk)));
        // Same canonical SHK carrier and archive, replaced inner with valid
        // OMN1/2 bytes and recomputed outer CRC/length; reject before bind.
        let mut forged=signed[..start].to_vec();forged[8..12].copy_from_slice(&(inner.len()as u32).to_le_bytes());
        forged.extend_from_slice(&inner);forged.extend_from_slice(&crc32(&forged).to_le_bytes());
        assert!(matches!(open(&forged,&items),Err(SaveError::CorruptChunk)));
    }
    w.camaras.saved_omen=None;assert_eq!(encode(&w),plain);assert_eq!(seal(&plain,&boxes,&bindings,&items).unwrap(),signed);
    println!("OMN_SHK_ACTUAL_OK packed1=1 legacy_exact=1 seal_refused4=1 forged_crc_reader_refused4=1");
}

#[cfg(all(test,feature="qa-camaras",feature="qa-cidade-ancestral"))]
#[test]
fn shulker_projection_astra_scope_and_hidden_payload_negative(){
    use super::{PlayerSave,SaveExtras,game_to_bytes_shulker_projection,save_version_of,game_to_bytes_extras};
    use crate::{block::HOPPER,dimension::Dimension,enchant::Enchantment,item::{ITEM_DIAMOND,ITEM_DIAMOND_LEGGINGS},
        math::Vec3,survival::SurvivalState,tech::TechState,weather::Weather};
    let items=ItemRegistry::new();let mut world=World::new(1135);
    let hp=IVec3::new(4,150,4);
    world.set_block_quiet(hp,HOPPER);
    let mp=IVec3::new(5,150,4);
    let machine=crate::dispenser::block(crate::dispenser::State{kind:crate::dispenser::Kind::Dropper,facing:0,triggered:false});
    world.set_block_quiet(mp,machine);
    let mut tech=TechState::default();tech.ensure_kinetic(hp);
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
        tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let no_tech=SaveExtras{tech:None,village:None,..extras};
    let other_worlds:Vec<_>=Dimension::ALL.into_iter().filter(|&d|d!=world.dimension).map(|d|World::new_dimension(world.seed,d)).collect();
    let others:Vec<_>=other_worlds.iter().map(|w|(w,&no_tech)).collect();
    let feet=Vec3::new(4.5,151.,4.5);let mut player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
    let mut boxes=ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
    let mut packed=ItemStack::new(&items,ITEM_SHULKER_BOX,1);packed.shulker_box=Some(id);
    player.survival.inventory.slots[0]=Some(packed);
    let ordinary=game_to_bytes_extras(&world,Some(&player),&extras);
    assert_eq!(save_version_of(&ordinary),Some(u32::from_le_bytes(*b"CTS1")));
    let encode=|w:&World,p:&PlayerSave|game_to_bytes_shulker_projection(w.seed,w,p,&extras,&others,&Weather::new(w.seed),None,&Default::default()).unwrap();
    let inner=encode(&world,&player);
    assert_eq!(save_version_of(&inner),Some(70));
    let bindings=[Binding{carrier:Carrier::Inventory(0),box_id:id}];
    let stone=ItemStack::new(&items,ITEM_DIAMOND,1);
    boxes.records.get_mut(&id).unwrap().chest.slots[0]=Some(stone);
    let signed36=seal(&inner,&boxes,&bindings,&items).unwrap();
    assert_eq!(save_version_of(&signed36),Some(36));
    let (g,restored)=open(&signed36,&items).unwrap();
    assert_eq!(g.player.unwrap().survival.inventory.slots[0],Some(packed));
    assert_eq!(seal(&inner,&restored,&bindings,&items).unwrap(),signed36);
    // Conservative wrappers already written before the fix remain readable.
    let conservative=seal(&ordinary,&boxes,&bindings,&items).unwrap();
    assert!(open(&conservative,&items).is_ok());
    let tail=HopperExtension{dimension:world.dimension.id(),pos:hp,tail:[Some(stone),None,None,None]};
    let signed37=seal_with_hoppers(&inner,&boxes,&bindings,&[tail.clone()],&items).unwrap();
    assert_eq!(save_version_of(&signed37),Some(37));
    let (g,restored)=open(&signed37,&items).unwrap();
    assert_eq!(g.tech.kinetic.nodes[&hp].hopper_extra_qa.as_ref().unwrap()[0],Some(stone));
    assert_eq!(seal_with_hoppers(&inner,&restored,&bindings,&[tail.clone()],&items).unwrap(),signed37);
    let mut leg=ItemStack::new(&items,ITEM_DIAMOND_LEGGINGS,1);
    leg.enchants.set(Enchantment::PassoVelado,1);
    let mut mace=ItemStack::new(&items,crate::camara_desafio::MACA,1);
    mace.enchants.set(Enchantment::Densidade,1);
    let denied=[ItemStack::new(&items,crate::cidade_ancestral::FRAGMENTO,1),
        ItemStack::new(&items,crate::camara_desafio::CHAVE,1),leg,mace];
    let mut good_slot=Vec::new();write_slot(&mut good_slot,Some(stone));
    for bad in denied {
        assert!(items.get(bad.item).is_some());
        assert!(!crate::shulker_box::optional_contents_supported(bad));
        let mut bad_slot=Vec::new();write_slot(&mut bad_slot,Some(bad));assert_eq!(good_slot.len(),bad_slot.len());
        // Writer and malicious valid-CRC reader both fail; a raw ordinary
        // slot cannot hide recognized QA content inside the nested SBX1.
        boxes.records.get_mut(&id).unwrap().chest.slots[0]=Some(bad);
        assert!(matches!(seal(&inner,&boxes,&bindings,&items),Err(SaveError::CorruptChunk)));
        boxes.records.get_mut(&id).unwrap().chest.slots[0]=Some(stone);
        let mut crafted=signed36.clone();
        let archive_start=20+7; // one Inventory binding
        let archive_len=u32::from_le_bytes(crafted[12..16].try_into().unwrap())as usize;
        let first_slot=archive_start+12+5; // SBX1 header + packed record ID/owner
        assert_eq!(&crafted[first_slot..first_slot+good_slot.len()],good_slot);
        crafted[first_slot..first_slot+bad_slot.len()].copy_from_slice(&bad_slot);
        let archive_crc=archive_start+archive_len-4;
        let crc=crc32(&crafted[archive_start..archive_crc]);crafted[archive_crc..archive_crc+4].copy_from_slice(&crc.to_le_bytes());
        let end=crafted.len()-4;let crc=crc32(&crafted[..end]);crafted[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(matches!(open(&crafted,&items),Err(SaveError::CorruptChunk)));
        let mut bad_tail=tail.clone();bad_tail.tail[0]=Some(bad);
        assert!(matches!(seal_with_hoppers(&inner,&boxes,&bindings,&[bad_tail],&items),Err(SaveError::CorruptChunk)));
        let mut crafted=signed37.clone();
        let first_slot=16+13; // V37 header + hopper dimension/pos
        assert_eq!(&crafted[first_slot..first_slot+good_slot.len()],good_slot);
        crafted[first_slot..first_slot+bad_slot.len()].copy_from_slice(&bad_slot);
        let end=crafted.len()-4;let crc=crc32(&crafted[..end]);crafted[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(matches!(open(&crafted,&items),Err(SaveError::CorruptChunk)));
        // Real, visible QA content still selects an actual profile; SHK
        // cannot take it under a signed shulker-only root.
        player.survival.inventory.slots[1]=Some(bad);
        let scoped=encode(&world,&player);
        assert_ne!(save_version_of(&scoped),Some(70));
        assert!(matches!(seal(&scoped,&boxes,&bindings,&items),Err(SaveError::CorruptChunk)));
        player.survival.inventory.slots[1]=None;
    }
    // Canonical QA item IDs may be represented in ALG1. They must not
    // sneak through a shulker-only root even when not present in slots.
    for item in [crate::cidade_ancestral::FRAGMENTO,crate::camara_desafio::CHAVE]{
        let stack=ItemStack::new(&items,item,1);
        assert!(crate::farm_save::compact_carrier_capacity(stack).is_some());
        let mut fox=crate::mobs::Mob::new(crate::mobs::MobKind::Fox,feet,5102);
        for carry in [false,true]{
            let mut allay=crate::mobs::Mob::new(crate::mobs::MobKind::Allay,feet,5101);
            allay.restore_allay((!carry).then_some(stack),carry.then_some(stack));allay.farm_kept=true;
            let rows=crate::farm_save::snapshot(&[allay],0);
            world.set_farm_records(&rows).unwrap();
            let scoped=encode(&world,&player);
            assert!(matches!(seal(&scoped,&boxes,&bindings,&items),Err(SaveError::CorruptChunk)));
        }
        fox.make_fox_trusting();fox.set_fox_held(Some(stack));
        world.set_farm_records(&crate::farm_save::snapshot(&[fox],0)).unwrap();
        let scoped=encode(&world,&player);
        assert!(matches!(seal(&scoped,&boxes,&bindings,&items),Err(SaveError::CorruptChunk)));
    }
    world.set_farm_records(&[]).unwrap();
    player.survival.inventory.slots[0]=None;
    world.dispensers.inventories.get_mut(&mp).unwrap().slots[0]=Some(packed);
    let projected=encode(&world,&player);
    assert_eq!(save_version_of(&projected),Some(70));
    let rows=collect_machine_carriers([&world],&items).unwrap();
    let signed105=seal_with_machines(&projected,&boxes,&[],&[tail.clone()],&rows,&items).unwrap();
    assert_eq!(save_version_of(&signed105),Some(105));
    let (g,restored)=open(&signed105,&items).unwrap();
    let rows=collect_machine_carriers([&g.world],&items).unwrap();
    assert_eq!(seal_with_machines(&projected,&restored,&[],&[tail],&rows,&items).unwrap(),signed105);
    println!("SHULKER_ASTRA_SCOPE_OK exact=36,37,105 conservative=1 hidden_ids=2 hidden_enchants=2 writer=8 malicious_crc=8 actual_claims=4 compact_claims=6");
}
