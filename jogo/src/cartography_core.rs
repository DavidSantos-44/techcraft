//! Isolated cartography data carrier for ordinary maps. Mapping/decoration,
//! Java coordinate snapping, palette, inventory integration and DVXL are not
//! enabled here. No block/item IDs or Java assets are introduced.
use crate::dimension::Dimension;
use std::num::NonZeroU8;

pub const SIDE: usize = 128;
pub const PIXELS: usize = SIDE * SIDE;
pub const MAX_SCALE: u8 = 4;
// Deliberate QA storage bound, not a Minecraft limit.
const LIMIT: usize = 512;
const HEADER: &[u8; 4] = b"MPC1";
const ROW_SIZE: usize = 4 + 4 + 4 + 1 + 1 + 1 + 8 + PIXELS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapId(u32);
impl MapId { pub fn value(self) -> u32 { self.0 } }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapSpec {
    pub center_x: i32,
    pub center_z: i32,
    pub dimension: Dimension,
    pub scale: u8,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MapState {
    spec: MapSpec,
    locked: bool,
    revision: u64,
    colors: Box<[u8]>,
}
impl MapState {
    pub fn spec(&self) -> MapSpec { self.spec }
    pub fn locked(&self) -> bool { self.locked }
    pub fn colors(&self) -> &[u8] { &self.colors }
    pub fn color(&self, x: usize, z: usize) -> Option<u8> {
        if x >= SIDE || z >= SIDE { return None; }
        Some(self.colors[z * SIDE + x])
    }
    // Scale contract only: no guessed grid-center rules or zoom map creation.
    pub fn next_scale(&self) -> Option<u8> {
        (!self.locked && self.spec.scale < MAX_SCALE).then(||self.spec.scale + 1)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error { InvalidScale, Missing, OutOfBounds, WrongDimension, Locked, Capacity, Stale, UnsupportedZoom, InvalidEncoding, Checksum }
#[derive(Default, Clone, Debug, Eq, PartialEq)]
pub struct MapStore { rows: Vec<MapState> }
impl MapStore {
    pub fn len(&self) -> usize { self.rows.len() }
    pub fn is_empty(&self) -> bool { self.rows.is_empty() }
    fn next_id(&self) -> Result<MapId, Error> {
        if self.rows.len() >= LIMIT { return Err(Error::Capacity); }
        Ok(MapId(self.rows.len() as u32))
    }
    /// The center is already resolved by the caller. This does not claim
    /// the Java world-coordinate snapping algorithm.
    pub fn create(&mut self, spec: MapSpec) -> Result<MapId, Error> {
        if spec.scale > MAX_SCALE { return Err(Error::InvalidScale); }
        let id = self.next_id()?;
        self.rows.push(MapState { spec, locked: false, revision: 0, colors: vec![0; PIXELS].into_boxed_slice() });
        Ok(id)
    }
    pub fn get(&self, id: MapId) -> Option<&MapState> { self.rows.get(id.0 as usize) }
    /// A decoded numeric item identity is usable only if its state exists.
    pub fn id_from_value(&self, raw: u32) -> Option<MapId> {
        self.get(MapId(raw)).map(|_|MapId(raw))
    }
    /// Input is one pre-resolved map color byte, not an arbitrary block
    /// texture, height sample, or invented Minecraft palette.
    pub fn update_color(&mut self, id: MapId, dimension: Dimension, x: usize, z: usize, color: u8) -> Result<bool, Error> {
        let state = self.rows.get_mut(id.0 as usize).ok_or(Error::Missing)?;
        if state.spec.dimension != dimension { return Err(Error::WrongDimension); }
        if state.locked { return Err(Error::Locked); }
        if x >= SIDE || z >= SIDE { return Err(Error::OutOfBounds); }
        let index = z * SIDE + x;
        if state.colors[index] == color { return Ok(false); }
        let revision = state.revision.checked_add(1).ok_or(Error::Capacity)?;
        state.colors[index] = color;
        state.revision = revision;
        Ok(true)
    }
    /// Canonical standalone QA format. It is NOT integrated with DVXL or
    /// a Java NBT representation. No filesystem writes here.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.rows.len() * ROW_SIZE + 4);
        out.extend(HEADER);
        out.extend((self.rows.len() as u32).to_le_bytes());
        for (index, row) in self.rows.iter().enumerate() {
            out.extend((index as u32).to_le_bytes());
            out.extend(row.spec.center_x.to_le_bytes());
            out.extend(row.spec.center_z.to_le_bytes());
            out.push(row.spec.dimension.id());
            out.push(row.spec.scale);
            out.push(u8::from(row.locked));
            out.extend(row.revision.to_le_bytes());
            out.extend(row.colors.iter().copied());
        }
        out.extend(crc32(&out).to_le_bytes());
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < 12 || &bytes[..4] != HEADER { return Err(Error::InvalidEncoding); }
        let n = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        if n > LIMIT || bytes.len() != 8 + n * ROW_SIZE + 4 { return Err(Error::InvalidEncoding); }
        let end = bytes.len() - 4;
        if crc32(&bytes[..end]) != u32::from_le_bytes(bytes[end..].try_into().unwrap()) { return Err(Error::Checksum); }
        let mut rows = Vec::with_capacity(n);
        for (i, row) in bytes[8..end].chunks_exact(ROW_SIZE).enumerate() {
            let id = u32::from_le_bytes(row[..4].try_into().unwrap());
            if id as usize != i || row[13] > MAX_SCALE || row[14] > 1 { return Err(Error::InvalidEncoding); }
            let spec = MapSpec {
                center_x: i32::from_le_bytes(row[4..8].try_into().unwrap()),
                center_z: i32::from_le_bytes(row[8..12].try_into().unwrap()),
                dimension: Dimension::from_id(row[12]).ok_or(Error::InvalidEncoding)?,
                scale: row[13],
            };
            rows.push(MapState { spec, locked: row[14] == 1, revision: u64::from_le_bytes(row[15..23].try_into().unwrap()), colors: row[23..].to_vec().into_boxed_slice() });
        }
        Ok(Self { rows })
    }
}
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data { crc ^= u32::from(b); for _ in 0..8 { crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 }; } }
    !crc
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapStack { pub id: MapId, pub count: NonZeroU8 }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Material { EmptyMap, GlassPane, Paper }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MaterialStack { pub kind: Material, pub count: NonZeroU8 }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation { Clone, Lock }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Preview { pub operation: Operation, pub result: MapStack, input: MapStack, material: MaterialStack, revision: u64 }
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub struct CartographySlots { pub input: Option<MapStack>, pub material: Option<MaterialStack> }
fn spend_map(stack: MapStack) -> Option<MapStack> {
    Some(MapStack { count: NonZeroU8::new(stack.count.get() - 1)?, ..stack })
}
fn spend_material(stack: MaterialStack) -> Option<MaterialStack> {
    Some(MaterialStack { count: NonZeroU8::new(stack.count.get() - 1)?, ..stack })
}
impl CartographySlots {
    /// No map allocation or input debit on preview. Ordinary maps only;
    /// explorer maps and zoom grid snapping are explicitly not implemented.
    pub fn preview(&self, store: &MapStore) -> Result<Preview, Error> {
        let input = self.input.ok_or(Error::Missing)?;
        let material = self.material.ok_or(Error::Missing)?;
        let state = store.get(input.id).ok_or(Error::Missing)?;
        let (operation, result) = match material.kind {
            Material::EmptyMap => (Operation::Clone, MapStack { id: input.id, count: NonZeroU8::new(2).unwrap() }),
            Material::GlassPane => {
                if state.locked { return Err(Error::Locked); }
                (Operation::Lock, MapStack { id: store.next_id()?, count: NonZeroU8::new(1).unwrap() })
            }
            Material::Paper => return Err(if state.locked { Error::Locked } else if state.spec.scale == MAX_SCALE { Error::InvalidScale } else { Error::UnsupportedZoom }),
        };
        Ok(Preview { operation, result, input, material, revision: state.revision })
    }
    /// Reserve the actual receiving slot before any allocation or debit. The
    /// adapter will supply its validated stack capacity; no assumed registry IDs.
    pub fn take(&mut self, store: &mut MapStore, expected: Preview, destination: &mut Option<MapStack>, max_stack: NonZeroU8) -> Result<(), Error> {
        let observed = self.preview(store)?;
        if observed != expected { return Err(Error::Stale); }
        let combined = match *destination {
            Some(old) if old.id == expected.result.id && expected.operation == Operation::Clone => old.count.get().checked_add(expected.result.count.get()).ok_or(Error::Capacity)?,
            Some(_) => return Err(Error::Capacity),
            None => expected.result.count.get(),
        };
        if combined > max_stack.get() { return Err(Error::Capacity); }
        if expected.operation == Operation::Lock {
            // Snapshot is independent of the explored map; the original remains
            // unlocked and an older map copy continues sharing that original ID.
            let mut row = store.get(expected.input.id).ok_or(Error::Missing)?.clone();
            row.locked = true;
            store.rows.push(row);
        }
        self.input = spend_map(expected.input);
        self.material = spend_material(expected.material);
        *destination = Some(MapStack { id: expected.result.id, count: NonZeroU8::new(combined).unwrap() });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn nz(value: u8) -> NonZeroU8 { NonZeroU8::new(value).unwrap() }
    fn spec(d: Dimension, scale: u8) -> MapSpec { MapSpec { center_x: -1024, center_z: 768, dimension: d, scale } }
    fn slots(id: MapId, kind: Material, maps: u8, materials: u8) -> CartographySlots {
        CartographySlots { input: Some(MapStack { id, count: nz(maps) }), material: Some(MaterialStack { kind, count: nz(materials) }) }
    }
    #[test]
    fn cartography_shared_clones_and_locked_snapshot() {
        let mut store = MapStore::default();
        let id = store.create(spec(Dimension::Overworld, 0)).unwrap();
        assert_eq!(id.value(), 0);
        assert_eq!(store.get(id).unwrap().colors().len(), PIXELS);
        assert!(store.update_color(id, Dimension::Overworld, 127, 127, 241).unwrap());
        assert!(!store.update_color(id, Dimension::Overworld, 127, 127, 241).unwrap());
        let mut s = slots(id, Material::EmptyMap, 2, 2);
        let before = store.encode(); let input = s;
        let preview = s.preview(&store).unwrap();
        assert_eq!(preview.result, MapStack { id, count: nz(2) }); assert_eq!(store.encode(), before); assert_eq!(s, input);
        let mut out = None;
        s.take(&mut store, preview, &mut out, nz(64)).unwrap();
        assert_eq!(out.unwrap().count, nz(2)); assert_eq!(store.len(), 1); assert_eq!(s.input.unwrap().count, nz(1));
        let mut lock = slots(id, Material::GlassPane, 1, 1); let p = lock.preview(&store).unwrap();
        assert_eq!(p.result.id.value(), 1); assert_eq!(store.len(), 1);
        let mut locked = None; lock.take(&mut store, p, &mut locked, nz(64)).unwrap();
        assert!(lock.input.is_none() && lock.material.is_none());
        let lid = locked.unwrap().id; assert!(store.get(lid).unwrap().locked()); assert!(!store.get(id).unwrap().locked());
        assert!(store.update_color(out.unwrap().id, Dimension::Overworld, 127, 127, 3).unwrap());
        assert_eq!(store.get(lid).unwrap().color(127,127), Some(241));
        assert_eq!(store.get(id).unwrap().color(127,127), Some(3));
        assert_eq!(store.update_color(lid, Dimension::Overworld, 127,127,0), Err(Error::Locked));
        let reopened = MapStore::decode(&store.encode()).unwrap(); assert_eq!(reopened, store); assert_eq!(reopened.encode(), store.encode());
        assert_eq!(reopened.id_from_value(lid.value()),Some(lid));assert_eq!(reopened.id_from_value(5),None);
        assert_eq!(slots(lid,Material::GlassPane,1,1).preview(&store),Err(Error::Locked));
        assert_eq!(slots(lid,Material::EmptyMap,1,1).preview(&store).unwrap().result.id,lid);
        println!("CARTOGRAPHY_SHARED_ID_OK pixels={} clone=2 original_preserved=1 lock_snapshot=1 reopened=1", PIXELS);
    }
    #[test]
    fn cartography_stale_full_and_wrong_dimension_are_atomic() {
        let mut store = MapStore::default();let id=store.create(spec(Dimension::Infernal,2)).unwrap();
        let mut slots = slots(id,Material::GlassPane,2,2); let preview=slots.preview(&store).unwrap();
        store.update_color(id,Dimension::Infernal,0,0,19).unwrap();
        let before=store.encode();let old=slots;let mut out=None;
        assert_eq!(slots.take(&mut store,preview,&mut out,nz(64)),Err(Error::Stale));
        assert_eq!(slots,old);assert_eq!(store.encode(),before);assert!(out.is_none());
        let p=slots.preview(&store).unwrap();out=Some(MapStack{id,count:nz(1)});
        assert_eq!(slots.take(&mut store,p,&mut out,nz(64)),Err(Error::Capacity));
        assert_eq!(slots,old);assert_eq!(store.encode(),before);assert_eq!(out.unwrap().count,nz(1));
        assert_eq!(store.update_color(id,Dimension::Final,0,0,20),Err(Error::WrongDimension));
        assert_eq!(store.update_color(id,Dimension::Infernal,128,0,20),Err(Error::OutOfBounds));
        assert_eq!(store.encode(),before);
        slots.material=Some(MaterialStack{kind:Material::EmptyMap,count:nz(1)});let p=slots.preview(&store).unwrap();
        out=Some(MapStack{id,count:nz(63)});let before_slots=slots;
        assert_eq!(slots.take(&mut store,p,&mut out,nz(64)),Err(Error::Capacity));assert_eq!(slots,before_slots);assert_eq!(out.unwrap().count,nz(63));
        out=Some(MapStack{id,count:nz(62)});slots.take(&mut store,p,&mut out,nz(64)).unwrap();assert_eq!(out.unwrap().count,nz(64));assert_eq!(store.encode(),before);
        println!("CARTOGRAPHY_ATOMIC_OK stale=1 full=2 dimension=1 bounds=1 exact_commit=1");
    }
    #[test]
    fn cartography_allocation_lease_and_qa_capacity() {
        let mut store=MapStore::default();let id=store.create(spec(Dimension::Overworld,0)).unwrap();
        let mut table=slots(id,Material::GlassPane,1,1);let stale=table.preview(&store).unwrap();
        let another=store.create(spec(Dimension::Final,1)).unwrap();assert_eq!(stale.result.id,another);
        let before=table;let mut output=None;assert_eq!(table.take(&mut store,stale,&mut output,nz(64)),Err(Error::Stale));
        assert_eq!(table,before);assert_eq!(store.len(),2);assert!(output.is_none());
        while store.len()<LIMIT {store.create(spec(Dimension::Overworld,0)).unwrap();}
        assert_eq!(store.create(spec(Dimension::Overworld,0)),Err(Error::Capacity));
        assert_eq!(table.preview(&store),Err(Error::Capacity));assert_eq!(table,before);
        table.material=Some(MaterialStack{kind:Material::EmptyMap,count:nz(1)});
        let clone=table.preview(&store).unwrap();table.take(&mut store,clone,&mut output,nz(64)).unwrap();
        assert_eq!(output.unwrap(),MapStack{id,count:nz(2)});assert_eq!(store.len(),LIMIT);
        // Illegal row counts fail before any row allocation or CRC walk.
        let mut impossible=MapStore::default().encode();impossible[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(MapStore::decode(&impossible),Err(Error::InvalidEncoding));
        println!("CARTOGRAPHY_CAPACITY_OK allocation_lease=1 full_store=1 clone_without_allocation=1 oversized_decode_refused=1");
    }
    #[test]
    fn cartography_canonical_codec_and_scale_bounds() {
        let mut store=MapStore::default();
        for d in [Dimension::Overworld,Dimension::Infernal,Dimension::Final] { for scale in 0..=MAX_SCALE { let id=store.create(spec(d,scale)).unwrap();let row=store.get(id).unwrap();assert_eq!(row.next_scale(),(scale<4).then(||scale+1));assert_eq!(slots(id,Material::Paper,1,1).preview(&store),Err(if scale<MAX_SCALE{Error::UnsupportedZoom}else{Error::InvalidScale})); } }
        let encoded=store.encode();assert_eq!(store.create(spec(Dimension::Final,5)),Err(Error::InvalidScale));assert_eq!(store.encode(),encoded);
        let with_crc=|mut body:Vec<u8>|{let end=body.len()-4;let crc=crc32(&body[..end]);body[end..].copy_from_slice(&crc.to_le_bytes());body};
        for (offset,value) in [(8,1),(20,3),(21,5),(22,2)] {let mut bytes=encoded.clone();bytes[offset]=value;assert_eq!(MapStore::decode(&with_crc(bytes)),Err(Error::InvalidEncoding));}
        let mut corrupt=encoded.clone();corrupt[31]^=1;assert_eq!(MapStore::decode(&corrupt),Err(Error::Checksum));
        assert_eq!(MapStore::decode(&encoded[..encoded.len()-1]),Err(Error::InvalidEncoding));
        let mut trailing=encoded.clone();trailing.push(0);assert_eq!(MapStore::decode(&trailing),Err(Error::InvalidEncoding));
        assert_eq!(MapStore::decode(&encoded).unwrap().encode(),encoded);assert_eq!(MapStore::decode(&MapStore::default().encode()).unwrap(),MapStore::default());
        println!("CARTOGRAPHY_CODEC_OK dimensions=3 scales=5 malformed=7 canonical=1 zoom_deferred=1");
    }
}
