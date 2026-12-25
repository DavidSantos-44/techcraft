//! Format of a world's immutable generation plan. It stores only native
//! block IDs, markers, placements and banner descriptors, never a JAR, pixels or Java templates.
//! Nothing reads this format automatically in legacy worlds.

use super::{
    BlockId, ChunkPos, EndCityWorkerPlan, IVec3, PreparedWrite, SentryPlacement, CHUNK_SIZE,
};
use crate::endgame::outer_islands;
use crate::item_frame::{FrameState, ItemFrame, MAX_LEGACY_FRAMES as MAX_FRAMES};
use crate::ship_treasure::MAX_SHIP_TREASURES;
use crate::texpack::crc32;
use std::collections::{BTreeMap, BTreeSet};

const ECP1: [u8; 4] = *b"ECP1";
const ECP2: [u8; 4] = *b"ECP2";
const ECP3: [u8; 4] = *b"ECP3";
const ECP4: [u8; 4] = *b"ECP4";
const ECP5: [u8; 4] = *b"ECP5";
const EAP1: [u8; 4] = *b"EAP1"; // explicit QA-only outer archipelago profile
mod banners;
const MAX_PLAN_BYTES: usize = 2 * 1024 * 1024;
const MAX_CHUNKS: usize = 256;
const MAX_CHUNK_EDGE: i32 = 30_000_000 / CHUNK_SIZE;
const MAX_WRITES: usize = (CHUNK_SIZE * CHUNK_SIZE * super::WORLD_HEIGHT) as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CityPlanError {
    Size,
    UnsupportedVersion,
    Checksum,
    WrongSeed,
    InvalidRecord,
}

type Result<T> = std::result::Result<T, CityPlanError>;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (front, rest) = self.0.split_at_checked(N).ok_or(CityPlanError::Size)?;
        self.0 = rest;
        front.try_into().map_err(|_| CityPlanError::Size)
    }
}

fn valid_chunk(at: ChunkPos) -> bool {
    (-MAX_CHUNK_EDGE..=MAX_CHUNK_EDGE).contains(&at.x)
        && (-MAX_CHUNK_EDGE..=MAX_CHUNK_EDGE).contains(&at.z)
}

impl EndCityWorkerPlan {
    /// Encode the resolved plan, not a recipe to re-run when the JAR or
    /// generator changes. Collected frames belong in the game save only.
    pub fn to_persisted_bytes(&self) -> Result<Vec<u8>> {
        #[cfg(any(all(test,feature="qa-end-outer-archipelago"),feature="qa-end-java-runtime"))]
        if self.archipelago_qa{return Err(CityPlanError::UnsupportedVersion);}
        self.encode_profile(false)
    }

    #[cfg(all(test,feature="qa-end-city-region-catalog"))]
    pub(crate) fn to_archipelago_bytes(&self)->Result<Vec<u8>>{
        if !self.archipelago_qa || !self.ship_rewards_only || self.java_terrain.is_some(){return Err(CityPlanError::UnsupportedVersion);}
        self.encode_profile(true)
    }

    #[cfg(all(test,feature="qa-end-city-region-catalog"))]
    pub(crate) fn from_archipelago_bytes(bytes:&[u8],seed:u64)->Result<Self>{
        let plan=Self::decode_profile(bytes,seed,true)?;
        if plan.to_archipelago_bytes()?.as_slice()!=bytes{return Err(CityPlanError::InvalidRecord);}
        Ok(plan)
    }

    fn encode_profile(&self,archipelago:bool)->Result<Vec<u8>>{
        if self.writes.len() > MAX_CHUNKS {
            return Err(CityPlanError::Size);
        }
        let mut frames = BTreeMap::new();
        for frame in self.frame_dependencies.values().flatten() {
            let p = frame.at;
            if !frame.valid() || frame.state != FrameState::Elytra {
                return Err(CityPlanError::InvalidRecord);
            }
            if frames
                .insert((p.x, p.y, p.z), frame.facing)
                .is_some_and(|old| old != frame.facing)
            {
                return Err(CityPlanError::InvalidRecord);
            }
        }
        let mut treasures = BTreeSet::new();
        if !self.treasure_markers.is_empty() {
            let legacy = outer_islands(self.seed);
            for (&owner, markers) in &self.treasure_markers {
                for &p in markers {
                    if ChunkPos::from_world(p.x, p.z) != owner
                        || !self.valid_treasure_marker(p, &legacy)
                        || !treasures.insert((p.x, p.y, p.z))
                    {
                        return Err(CityPlanError::InvalidRecord);
                    }
                }
            }
        }
        if treasures.len() > MAX_SHIP_TREASURES {
            return Err(CityPlanError::Size);
        }
        let mut sentries = BTreeMap::new();
        for (&owner, entries) in &self.sentry_dependencies {
            for &placement in entries {
                let (pos, support) = placement.cells().ok_or(CityPlanError::InvalidRecord)?;
                if ChunkPos::from_world(pos.x, pos.z) != owner
                    && ChunkPos::from_world(support.x, support.z) != owner
                {
                    return Err(CityPlanError::InvalidRecord);
                }
                let p = placement.marker;
                if sentries
                    .insert((p.x, p.y, p.z), placement)
                    .is_some_and(|old| old != placement)
                {
                    return Err(CityPlanError::InvalidRecord);
                }
            }
        }
        if sentries.len() > crate::shulker::CAP {
            return Err(CityPlanError::Size);
        }
        let mut banner_trailer = banners::encode(&self.banners)?;
        let version = if archipelago {
            #[cfg(all(test,feature="qa-end-city-region-catalog"))]
            if !self.valid_archipelago_rewards() {return Err(CityPlanError::InvalidRecord);}
            if banner_trailer.is_empty(){banner_trailer=vec![0,0];}
            EAP1
        } else if self.ship_rewards_only {
            if !self.has_supported_ship_rewards() { return Err(CityPlanError::InvalidRecord); }
            if banner_trailer.is_empty() { banner_trailer = vec![0,0]; }
            ECP5
        } else if !banner_trailer.is_empty() {
            ECP4
        } else if !sentries.is_empty() {
            ECP3
        } else if !treasures.is_empty() {
            ECP2
        } else {
            ECP1
        };
        let trailer_size = if version == ECP1 {
            0
        } else {
            2 + treasures.len() * 10
        } + if matches!(version, ECP3 | ECP4 | ECP5 | EAP1) {
            2 + sentries.len() * 12
        } else {
            0
        };
        let size = 20
            + self
                .writes
                .values()
                .map(|cells| 12 + cells.len() * 4)
                .sum::<usize>()
            + frames.len() * 11
            + trailer_size + banner_trailer.len();
        if size > MAX_PLAN_BYTES || frames.len() > MAX_FRAMES {
            return Err(CityPlanError::Size);
        }
        let mut out = Vec::with_capacity(size);
        out.extend(version);
        out.extend(self.seed.to_le_bytes());
        out.extend((self.writes.len() as u16).to_le_bytes());
        out.extend((frames.len() as u16).to_le_bytes());
        let block_count = crate::chunk::class_table().len();
        for (&at, cells) in &self.writes {
            if !valid_chunk(at) || cells.is_empty() || cells.len() > MAX_WRITES {
                return Err(CityPlanError::InvalidRecord);
            }
            out.extend(at.x.to_le_bytes());
            out.extend(at.z.to_le_bytes());
            out.extend((cells.len() as u32).to_le_bytes());
            let mut last = None;
            for &((y, z, x), id) in cells {
                if !(0..super::WORLD_HEIGHT).contains(&y)
                    || !(0..CHUNK_SIZE).contains(&x)
                    || !(0..CHUNK_SIZE).contains(&z)
                    || usize::from(id.0) >= block_count
                {
                    return Err(CityPlanError::InvalidRecord);
                }
                let index = ((y * CHUNK_SIZE + z) * CHUNK_SIZE + x) as u16;
                if last.is_some_and(|p| p >= index) {
                    return Err(CityPlanError::InvalidRecord);
                }
                last = Some(index);
                out.extend(index.to_le_bytes());
                out.extend(id.0.to_le_bytes());
            }
        }
        for ((x, y, z), facing) in frames {
            out.extend(x.to_le_bytes());
            out.extend((y as u16).to_le_bytes());
            out.extend(z.to_le_bytes());
            out.push(facing);
        }
        if version != ECP1 {
            out.extend((treasures.len() as u16).to_le_bytes());
            for (x, y, z) in treasures {
                out.extend(x.to_le_bytes());
                out.extend((y as u16).to_le_bytes());
                out.extend(z.to_le_bytes());
            }
        }
        if matches!(version, ECP3 | ECP4 | ECP5 | EAP1) {
            out.extend((sentries.len() as u16).to_le_bytes());
            let mut occupied = BTreeSet::new();
            for ((x, y, z), placement) in sentries {
                let (p, _) = placement.cells().ok_or(CityPlanError::InvalidRecord)?;
                if !occupied.insert((p.x, p.y, p.z)) {
                    return Err(CityPlanError::InvalidRecord);
                }
                out.extend(x.to_le_bytes());
                out.extend((y as u16).to_le_bytes());
                out.extend(z.to_le_bytes());
                out.push(placement.dy as u8);
                out.push(placement.side);
            }
        }
        out.extend(banner_trailer);
        out.extend(crc32(&out).to_le_bytes());
        Ok(out)
    }

    #[cfg(all(test,feature="qa-end-city-region-catalog"))]
    fn valid_archipelago_rewards(&self)->bool{
        use crate::block::{is_chest,is_full_cube};
        if !self.archipelago_qa||!self.ship_rewards_only{return false;}
        let outside=|p:ChunkPos|{
            let (x,z)=p.origin();
            let near=|n:i32| if n>0{i64::from(n)}else if n+CHUNK_SIZE-1<0{i64::from(n+CHUNK_SIZE-1)}else{0};
            let (dx,dz)=(near(x),near(z));dx*dx+dz*dz>=1_000_000
        };
        if self.writes.keys().any(|&p|!valid_chunk(p)||!outside(p)){return false;}
        let mut chunks=BTreeMap::new();
        let mut block=|p:IVec3|{
            let at=ChunkPos::from_world(p.x,p.z);
            if !valid_chunk(at)||!outside(at){return crate::block::AIR;}
            chunks.entry(at).or_insert_with(||self.new_chunk(at)).get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE))
        };
        let registry=crate::block::BlockRegistry::new();
        let mut frames=BTreeSet::new();
        for f in self.frame_dependencies.values().flatten(){
            if frames.insert((f.at.x,f.at.y,f.at.z,f.facing)){
                let support=block(f.support());
                if !outside(ChunkPos::from_world(f.at.x,f.at.z))||!block(f.at).is_air()||support.is_air()||!registry.get(support).solid||!is_full_cube(support){return false;}
            }
        }
        if self.treasure_markers.values().flatten().any(|&p|!outside(ChunkPos::from_world(p.x,p.z))||!block(p).is_air()||!is_chest(block(p+IVec3::new(0,-1,0)))){return false;}
        true
    }

    /// The caller supplies the End's derived seed. Errors are explicit:
    /// an existing plan must not be silently dropped or rebuilt.
    pub fn from_persisted_bytes(bytes: &[u8], expected_seed: u64) -> Result<Self> {
        Self::decode_profile(bytes,expected_seed,false)
    }

    fn decode_profile(bytes:&[u8],expected_seed:u64,archipelago:bool)->Result<Self>{
        if !(20..=MAX_PLAN_BYTES).contains(&bytes.len()) {
            return Err(CityPlanError::Size);
        }
        let (body, trailer) = bytes.split_at(bytes.len() - 4);
        let mut r = Reader(body);
        let version = match r.take::<4>()? {
            magic @ (ECP1 | ECP2 | ECP3 | ECP4 | ECP5) if !archipelago => magic,
            EAP1 if archipelago => EAP1,
            _ => return Err(CityPlanError::UnsupportedVersion),
        };
        if Reader(trailer).take::<4>()? != crc32(body).to_le_bytes() {
            return Err(CityPlanError::Checksum);
        }
        let seed = u64::from_le_bytes(r.take()?);
        if seed != expected_seed {
            return Err(CityPlanError::WrongSeed);
        }
        let chunks = usize::from(u16::from_le_bytes(r.take()?));
        let frames = usize::from(u16::from_le_bytes(r.take()?));
        if chunks > MAX_CHUNKS || frames > MAX_FRAMES {
            return Err(CityPlanError::Size);
        }
        let mut writes = BTreeMap::<ChunkPos, Box<[PreparedWrite]>>::new();
        let mut last_chunk = None;
        let block_count = crate::chunk::class_table().len();
        for _ in 0..chunks {
            let at = ChunkPos::new(i32::from_le_bytes(r.take()?), i32::from_le_bytes(r.take()?));
            if !valid_chunk(at) || last_chunk.is_some_and(|p| p >= at) {
                return Err(CityPlanError::InvalidRecord);
            }
            last_chunk = Some(at);
            let count = u32::from_le_bytes(r.take()?) as usize;
            if count == 0 || count > MAX_WRITES || count > r.0.len() / 4 {
                return Err(CityPlanError::InvalidRecord);
            }
            let mut cells = Vec::with_capacity(count);
            let mut last = None;
            for _ in 0..count {
                let index = u16::from_le_bytes(r.take()?);
                let id = u16::from_le_bytes(r.take()?);
                if last.is_some_and(|p| p >= index) || usize::from(id) >= block_count {
                    return Err(CityPlanError::InvalidRecord);
                }
                last = Some(index);
                let n = i32::from(index);
                cells.push((
                    (
                        n / CHUNK_SIZE / CHUNK_SIZE,
                        (n / CHUNK_SIZE) % CHUNK_SIZE,
                        n % CHUNK_SIZE,
                    ),
                    BlockId(id),
                ));
            }
            writes.insert(at, cells.into_boxed_slice());
        }
        let mut frame_dependencies = BTreeMap::<_, Vec<_>>::new();
        let mut last_frame = None;
        for _ in 0..frames {
            let at = IVec3::new(
                i32::from_le_bytes(r.take()?),
                i32::from(u16::from_le_bytes(r.take()?)),
                i32::from_le_bytes(r.take()?),
            );
            let key = (at.x, at.y, at.z);
            let frame = ItemFrame::legacy(at,r.take::<1>()?[0],FrameState::Elytra);
            if !frame.valid() || last_frame.is_some_and(|p| p >= key) {
                return Err(CityPlanError::InvalidRecord);
            }
            last_frame = Some(key);
            let owner = ChunkPos::from_world(at.x, at.z);
            frame_dependencies.entry(owner).or_default().push(frame);
            let support = frame.support();
            let required = ChunkPos::from_world(support.x, support.z);
            if required != owner {
                frame_dependencies.entry(required).or_default().push(frame);
            }
        }
        let mut plan = Self {
            #[cfg(any(all(test,feature="qa-end-outer-archipelago"),feature="qa-end-java-runtime"))]
            archipelago_qa:version==EAP1,
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            java_terrain:None,
            seed,
            ship_rewards_only: matches!(version,ECP5|EAP1),
            writes,
            frame_dependencies,
            treasure_markers: BTreeMap::new(),
            sentry_dependencies: BTreeMap::new(),
            banners: BTreeMap::new(),
        };
        if version != ECP1 {
            let count = usize::from(u16::from_le_bytes(r.take()?));
            if count > MAX_SHIP_TREASURES || (version == ECP2 && count == 0) {
                return Err(CityPlanError::Size);
            }
            let legacy = outer_islands(seed);
            let mut last = None;
            for _ in 0..count {
                let p = IVec3::new(
                    i32::from_le_bytes(r.take()?),
                    i32::from(u16::from_le_bytes(r.take()?)),
                    i32::from_le_bytes(r.take()?),
                );
                let key = (p.x, p.y, p.z);
                if last.is_some_and(|old| old >= key) || !plan.valid_treasure_marker(p, &legacy) {
                    return Err(CityPlanError::InvalidRecord);
                }
                last = Some(key);
                plan.treasure_markers
                    .entry(ChunkPos::from_world(p.x, p.z))
                    .or_default()
                    .push(p);
            }
        }
        if matches!(version, ECP3 | ECP4 | ECP5 | EAP1) {
            let count = usize::from(u16::from_le_bytes(r.take()?));
            if count > crate::shulker::CAP || (version == ECP3 && count == 0) {
                return Err(CityPlanError::Size);
            }
            let mut last = None;
            let mut occupied = BTreeSet::new();
            for _ in 0..count {
                let marker = IVec3::new(
                    i32::from_le_bytes(r.take()?),
                    i32::from(u16::from_le_bytes(r.take()?)),
                    i32::from_le_bytes(r.take()?),
                );
                let key = (marker.x, marker.y, marker.z);
                let place = SentryPlacement {
                    marker,
                    dy: r.take::<1>()?[0] as i8,
                    side: r.take::<1>()?[0],
                };
                let (p, _) = place.cells().ok_or(CityPlanError::InvalidRecord)?;
                if last.is_some_and(|old| old >= key) || !occupied.insert((p.x, p.y, p.z)) {
                    return Err(CityPlanError::InvalidRecord);
                }
                last = Some(key);
                plan.index_sentry(place);
            }
        }
        if matches!(version,ECP4|ECP5|EAP1) {
            plan.banners = banners::decode(&mut r, matches!(version,ECP5|EAP1))?;
        }
        #[cfg(all(test,feature="qa-end-city-region-catalog"))]
        if archipelago&&!plan.valid_archipelago_rewards(){return Err(CityPlanError::InvalidRecord);}
        if !archipelago&&plan.ship_rewards_only && !plan.has_supported_ship_rewards() {
            return Err(CityPlanError::InvalidRecord);
        }
        if !r.0.is_empty() {
            return Err(CityPlanError::InvalidRecord);
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{AIR, PURPUR_BLOCK};

    fn plan() -> EndCityWorkerPlan {
        let frame = ItemFrame::from_ship_marker(IVec3::new(0, 200, -1), 3);
        let owner = ChunkPos::from_world(frame.at.x, frame.at.z);
        let support = ChunkPos::from_world(frame.support().x, frame.support().z);
        assert_ne!(owner, support);
        let writes = BTreeMap::from([
            (
                support,
                vec![
                    ((0, 0, 0), AIR),
                    ((200, 15, 15), PURPUR_BLOCK),
                    ((255, 15, 15), AIR),
                ]
                .into_boxed_slice(),
            ),
            (owner, vec![((200, 15, 0), AIR)].into_boxed_slice()),
        ]);
        EndCityWorkerPlan {
            #[cfg(any(all(test,feature="qa-end-outer-archipelago"),feature="qa-end-java-runtime"))]
            archipelago_qa:false,
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            java_terrain:None,
            seed: 42,
            ship_rewards_only: false,
            writes,
            frame_dependencies: BTreeMap::from([(owner, vec![frame]), (support, vec![frame])]),
            treasure_markers: BTreeMap::new(),
            sentry_dependencies: BTreeMap::new(),
            banners: BTreeMap::new(),
        }
    }

    #[test]
    fn reabre_plano_sem_catalogo_e_preserva_as_fronteiras() {
        let original = plan();
        let bytes = original.to_persisted_bytes().unwrap();
        assert_eq!(&bytes[..4], b"ECP1");
        let restored = EndCityWorkerPlan::from_persisted_bytes(&bytes, 42).unwrap();
        assert_eq!(restored.to_persisted_bytes().unwrap(), bytes);
        assert_eq!(restored.writes, original.writes);
        assert_eq!(restored.frame_dependencies, original.frame_dependencies);
        for &at in restored.writes.keys() {
            assert_eq!(
                restored.new_chunk(at).blocks(),
                original.new_chunk(at).blocks()
            );
        }
        let at = ChunkPos::new(100, 100);
        assert_eq!(
            restored.new_chunk(at).blocks(),
            super::super::generate_final_chunk(42, at).blocks()
        );
    }

    #[test]
    fn rejeita_seed_trocada_corrupcao_e_formato_futuro() {
        let bytes = plan().to_persisted_bytes().unwrap();
        let check = |bytes: &[u8], seed| EndCityWorkerPlan::from_persisted_bytes(bytes, seed).err();
        assert_eq!(check(&bytes, 43), Some(CityPlanError::WrongSeed));
        assert_eq!(
            check(&bytes[..bytes.len() - 1], 42),
            Some(CityPlanError::Checksum)
        );
        let mut future = bytes.clone();
        future[3] = b'9';
        assert_eq!(check(&future, 42), Some(CityPlanError::UnsupportedVersion));
        assert_eq!(
            check(&vec![0; MAX_PLAN_BYTES + 1], 42),
            Some(CityPlanError::Size)
        );
        // Header chunk count, first write count, first block ID, duplicate second index.
        for (offset, replacement) in [
            (12, [255, 255]),
            (24, [255, 255]),
            (30, [255, 255]),
            (32, [0, 0]),
        ] {
            let mut corrupt = bytes[..bytes.len() - 4].to_vec();
            corrupt[offset..offset + 2].copy_from_slice(&replacement);
            corrupt.extend(crc32(&corrupt).to_le_bytes());
            assert!(check(&corrupt, 42).is_some());
        }
    }
}
