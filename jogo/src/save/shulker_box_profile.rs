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
const CAP_PROFILE: usize = CAP_PROFILE_36 + CAP_HOPPER_ROWS*(13+4*265) + 20;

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
            if world.get_block(pos)!=crate::block::HOPPER || rows.len()>=CAP_HOPPER_ROWS||tail.iter().flatten().any(|s|s.fish_bucket_health.is_some()||s.item==crate::item::ITEM_SALMON_BUCKET||s.item==crate::item::ITEM_PUFFERFISH_BUCKET||s.item==crate::item::ITEM_TROPICAL_FISH_BUCKET) {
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

fn bind_game(game: &mut SaveGame, boxes: &ShulkerBoxes, bindings: &[Binding], items:&ItemRegistry)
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
    let claims = bind_game(&mut model,boxes,bindings,items)?;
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

pub fn open(bytes:&[u8], items:&ItemRegistry) -> Result<(SaveGame,ShulkerBoxes),SaveError> {
    if super::save_version_of(bytes)!=Some(HOPPER_VERSION) { return open_36(bytes,items); }
    if bytes.len()<20 || bytes.len()>CAP_PROFILE {return Err(corrupt());}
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
    if r.at!=payload.len() { return Err(corrupt()); }
    bind_game(&mut model,&boxes,&bindings,items)?;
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
        use std::io::{Read,Write};
        if !is_qa_save(path,&self.root) || path.canonicalize()?!=self.path
            || game_from_bytes(inner)?.base_seed!=self.base_seed
        { return Err(corrupt()); }
        let bytes = seal_with_hoppers(inner,&self.boxes,bindings,hoppers,items)?;
        if !matches!(super::save_version_of(&bytes),Some(VERSION | HOPPER_VERSION)) { return Err(corrupt()); }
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
