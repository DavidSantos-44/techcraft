//! Bacalhau do oceano e a transação do balde. Referência de espécies:
//! https://www.minecraft.net/en-us/article/minecraft-snapshot-18w08a
use crate::{
    biome::{biome_at, climate_at, Biome},
    block::{fluid_height, is_water},
    chunk::ChunkPos,
    dimension::Dimension,
    fluid::{pour_bucket, PourOutcome},
    item::{Inventory, ItemName, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_COD_BUCKET, ITEM_WATER_BUCKET},
    survival::GameMode,
    math::{IVec3, Vec3},
    vehicle,
    world::World,
};
use std::collections::HashSet;
pub const ARCHIVE_CAP: usize = 4096;
const LIVE_CAP: usize = 512;
const NATURAL: u32 = 0x8000_0000;
const HALF: f32 = 0.19;
const HEIGHT: f32 = 0.24;
const DT: f32 = 0.1;

/// Saúde persistida pelo componente de balde. Ausência no item legado
/// representa balde de catálogo (peixe saudável por padrão).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketFishHealth(std::num::NonZeroU8);
impl BucketFishHealth {
    pub fn new(health:u8)->Option<Self>{if (1..=3).contains(&health){Some(Self(std::num::NonZeroU8::new(health)?))}else{None}}
    pub fn get(self)->u8{self.0.get()}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodRecord {
    pub id: u32,
    pub pos: Vec3,
    pub yaw: f32,
    pub health: u8,
    pub name: Option<ItemName>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodCapture {
    pub id:u32,
    pub overflow:Option<ItemStack>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodRelease {
    pub id: u32,
    pub changed: Option<IVec3>,
    pub evaporated:bool,
}
#[derive(Clone, Copy)]
struct Cod {
    record: CodRecord,
    home: Option<ChunkPos>,
    heading: u64,
    dry_steps: u16,
}
#[derive(Default)]
pub struct CodFleet {
    fish: Vec<Cod>,
    removed: HashSet<u32>,
    last_released: u32,
    placed: usize,
    clock: f32,
    epoch: u64,
    cursor: usize,
}
fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
fn chunk_hash(seed: u64, chunk: ChunkPos) -> u64 {
    mix(seed ^ (u64::from(chunk.x as u32) << 32) ^ u64::from(chunk.z as u32))
}
/// Candidato de escola antes da validação da água residente.
pub fn spawn_site(seed: u64, chunk: ChunkPos) -> Option<Vec3> {
    let h = chunk_hash(seed, chunk);
    if h % 11 != 0 {
        return None;
    }
    let (x, z) = (chunk.x * 16 + 8, chunk.z * 16 + 8);
    if !matches!(biome_at(seed, x, z), Biome::Ocean | Biome::DeepOcean)
        || !(0.12..=0.82).contains(&climate_at(seed, x, z).temperature)
    {
        return None;
    }
    Some(Vec3::new(
        x as f32 + 0.5,
        crate::generation::SEA_LEVEL as f32 - 2.5 - ((h >> 15) % 5) as f32,
        z as f32 + 0.5,
    ))
}
pub fn validate_records(rows: &[CodRecord]) -> bool {
    let mut ids = HashSet::new();
    rows.len() <= ARCHIVE_CAP
        && rows.iter().filter(|r| r.health > 0).count() <= LIVE_CAP
        && rows.iter().all(|r| {
            r.id != 0
                && ids.insert(r.id)
                && r.health <= 3
                && !r.name.is_some_and(|n|n.is_empty()||r.health==0)
                && ((r.id & NATURAL == 0) == (r.health > 0))
                && vehicle::finite(r.pos)
                && r.pos.x.abs() <= 30_000_000.
                && r.pos.z.abs() <= 30_000_000.
                && (0.0..256.).contains(&r.pos.y)
                && r.yaw.is_finite()
        })
}
pub fn submerged(world: &World, p: Vec3) -> bool {
    if !vehicle::finite(p) {
        return false;
    }
    let axis = [-HALF, HALF];
    axis.into_iter().all(|dx| {
        axis.into_iter().all(|dz| {
            [0., HEIGHT].into_iter().all(|dy| {
                let at = p + Vec3::new(dx, dy, dz);
                let b = at.block_pos();
                if !world.is_resident(b) {
                    return false;
                }
                let id = world.get_block(b);
                if !is_water(id) {
                    return false;
                }
                let above = IVec3::new(b.x, b.y + 1, b.z);
                is_water(world.get_block(above))
                    || at.y - (b.y as f32) < fluid_height(id).unwrap_or(0.)
            })
        })
    })
}
impl CodFleet {
    pub fn records(&self) -> impl Iterator<Item = &CodRecord> {
        self.fish.iter().map(|f| &f.record)
    }
    pub fn archive(&self) -> Vec<CodRecord> {
        let mut rows: Vec<_> = self
            .fish
            .iter()
            .filter(|f| f.home.is_none())
            .map(|f| f.record)
            .collect();
        rows.extend(self.removed.iter().map(|&id| CodRecord {
            id,
            pos: Vec3::ZERO,
            yaw: 0.,
            health: 0,
            name: None,
        }));
        rows.sort_unstable_by_key(|r| r.id);
        rows
    }
    pub fn restore(&mut self, rows: &[CodRecord]) -> bool {
        if !validate_records(rows) {
            return false;
        }
        self.fish.clear();
        self.removed.clear();
        self.last_released = 0;
        self.placed = 0;
        self.clock = 0.;
        self.epoch = 0;
        self.cursor = 0;
        for &r in rows {
            if r.health == 0 {
                self.removed.insert(r.id);
            } else {
                self.last_released = self.last_released.max(r.id);
                self.fish.push(Cod {
                    record: r,
                    home: None,
                    heading: mix(u64::from(r.id)),
                    dry_steps: 0,
                });
                self.placed += 1;
            }
        }
        true
    }
    pub fn spawn_chunk(&mut self, world: &World, chunk: ChunkPos) -> usize {
        if world.dimension != Dimension::Overworld || self.fish.len() >= LIVE_CAP {
            return 0;
        }
        let Some(site) = spawn_site(world.seed, chunk) else {
            return 0;
        };
        let h = chunk_hash(world.seed, chunk);
        let (x, y, z) = (site.x, site.y, site.z);
        let mut count = 0;
        for n in 0..(3 + (h >> 10) % 4) {
            let id = (mix(h ^ 0x2141 ^ n) as u32) | NATURAL;
            if self.fish.len() >= LIVE_CAP
                || self.removed.contains(&id)
                || self.fish.iter().any(|f| f.record.id == id)
            {
                continue;
            }
            let p = Vec3::new(x + (n % 3) as f32, y, z + (n / 3) as f32);
            if submerged(world, p) {
                self.fish.push(Cod {
                    record: CodRecord {
                        id,
                        pos: p,
                        yaw: 0.,
                        health: 3,
                        name: None,
                    },
                    home: Some(chunk),
                    heading: h,
                    dry_steps: 0,
                });
                count += 1;
            }
        }
        count
    }
    pub fn unload_chunk(&mut self, c: ChunkPos) {
        self.fish.retain(|f| f.home != Some(c));
    }
    pub fn target(&self, w: &World, eye: Vec3, dir: Vec3, reach: f32) -> Option<u32> {
        vehicle::target(
            w,
            eye,
            dir,
            reach,
            self.fish
                .iter()
                .filter(|f| {
                    (f.record.pos - eye).length() <= reach + 1. && f.record.health>0
                })
                .map(|f| {
                    (
                        f.record.id,
                        f.record.pos,
                        vehicle::body(f.record.pos, HALF, HEIGHT),
                    )
                }),
        )
    }
    pub fn capture_selected(
        &mut self,
        w: &World,
        inventory: &mut Inventory,
        reg: &ItemRegistry,
        eye: Vec3,
        dir: Vec3,
    ) -> Option<u32> {
        self.capture_selected_mode(w,inventory,reg,eye,dir,GameMode::Survival).map(|r|r.id)
    }
    /// 1.21.1 Bucketable calls createFilledResult(..., false).
    /// Infinite materials keep their source bucket and add (or drop)
    /// the output even if a matching bucket already exists.
    pub fn capture_selected_mode(
        &mut self,w:&World,inventory:&mut Inventory,reg:&ItemRegistry,
        eye:Vec3,dir:Vec3,mode:GameMode,
    )->Option<CodCapture>{
        let slot=inventory.selected;
        let held=inventory.slots.get(slot).copied().flatten()?;
        if held.item!=ITEM_WATER_BUCKET||held.count!=1||!crate::item::persistable_stack(held,reg)
            ||held.hive_payload.is_some()||held.shulker_box.is_some()||held.fish_bucket_health.is_some()
            ||held.durability.is_some()||!held.enchants.is_empty(){return None;}
        let id=self.target(w,eye,dir,4.5)?;
        let i=self.fish.iter().position(|f|f.record.id==id)?;
        if id&NATURAL!=0&&self.removed.len()+self.placed>=ARCHIVE_CAP{return None;}
        let record=self.fish[i].record;
        let mut filled=ItemStack::new(reg,ITEM_COD_BUCKET,1);
        filled.fish_bucket_health=Some(BucketFishHealth::new(record.health)?);
        filled.name=record.name;
        self.remove_at(i);
        let overflow=if mode.is_creative(){inventory.add(filled,reg)}else{inventory.slots[slot]=Some(filled);None};
        Some(CodCapture{id,overflow})
    }
    fn remove_at(&mut self, i: usize) -> CodRecord {
        let r = self.fish.swap_remove(i).record;
        if r.id & NATURAL == 0 {
            self.placed -= 1;
        } else if self.removed.len() + self.placed < ARCHIVE_CAP {
            self.removed.insert(r.id);
        }
        r
    }
    pub fn hurt(&mut self, id: u32, damage: u8) -> Option<CodRecord> {
        let i = self.fish.iter().position(|f| f.record.id == id)?;
        let r = &mut self.fish[i].record;
        r.health = r.health.saturating_sub(damage);
        (r.health == 0).then(|| self.remove_at(i))
    }
    pub fn release_selected(
        &mut self,
        w: &mut World,
        inventory: &mut Inventory,
        reg: &ItemRegistry,
        b: IVec3,
    ) -> Option<CodRelease> {
        self.release_selected_mode(w,inventory,reg,b,GameMode::Survival)
    }
    pub fn release_selected_mode(&mut self,w:&mut World,inventory:&mut Inventory,reg:&ItemRegistry,b:IVec3,mode:GameMode)->Option<CodRelease>{
        let slot = inventory.selected;
        let held=inventory.slots.get(slot).copied().flatten()?;
        if held.item!=ITEM_COD_BUCKET||held.count!=1||!crate::item::persistable_stack(held,reg)
            ||held.shulker_box.is_some()||held.hive_payload.is_some()||held.durability.is_some()||!held.enchants.is_empty()
            || !w.is_resident(b)
            || self.removed.len() + self.placed >= ARCHIVE_CAP
            || self.fish.len() >= LIVE_CAP
        {
            return None;
        }
        let next = self
            .last_released
            .checked_add(1)
            .filter(|id| *id < NATURAL)?;
        let p = Vec3::new(b.x as f32 + 0.5, b.y as f32 + 0.3, b.z as f32 + 0.5);
        let before = w.get_block(b);
        let already = submerged(w, p);
        let (changed,evaporated)=if already {(None,false)}else{
            if !(before.is_air()||is_water(before)){return None;}
            match pour_bucket(w,b,ITEM_WATER_BUCKET)?{
                PourOutcome::Placed=>(Some(b),false),
                PourOutcome::Evaporated=>(None,true),
            }
        };
        // A successful ultra-warm pour still spawns the bucket entity.
        // Do not create water or change the approved fluid solver.
        debug_assert!(evaporated||submerged(w,p));
        self.last_released = next;
        self.placed += 1;
        self.fish.push(Cod {
            record: CodRecord {
                id: next,
                pos: p,
                yaw: 0.,
                health: held.fish_bucket_health.map_or(3,BucketFishHealth::get),
                name: held.name,
            },
            home: None,
            heading: mix(u64::from(next)),
            dry_steps: 0,
        });
        if !mode.is_creative(){inventory.slots[slot] = Some(ItemStack::new(reg, ITEM_BUCKET, 1));}
        Some(CodRelease {
            id: next,
            changed,evaporated,
        })
    }
    /// 10 Hz, no máximo oito peixes/frame; nenhuma consulta de mundo vazia.
    /// Retorna mortes por sufocamento para a casca soltar bacalhau cru.
    pub fn tick(&mut self, w: &World, near: Vec3, dt: f32) -> Vec<CodRecord> {
        let mut deaths = Vec::new();
        if self.fish.is_empty() || !vehicle::finite(near) || !dt.is_finite() || dt <= 0. {
            return deaths;
        }
        self.clock += dt.min(DT);
        if self.clock < DT {
            return deaths;
        }
        self.clock -= DT;
        self.epoch = self.epoch.wrapping_add(1);
        for _ in 0..self.fish.len().min(8) {
            if self.fish.is_empty() {
                break;
            }
            let i = self.cursor % self.fish.len();
            let f = &mut self.fish[i];
            self.cursor = i + 1;
            if (f.record.pos - near).length() > 32. || !w.is_resident(f.record.pos.block_pos()) {
                continue;
            }
            if !submerged(w, f.record.pos) {
                f.dry_steps = f.dry_steps.saturating_add(1);
                if f.dry_steps >= 50 && (f.dry_steps - 50) % 10 == 0 {
                    f.record.health -= 1;
                    if f.record.health == 0 {
                        deaths.push(self.remove_at(i));
                        self.cursor = i;
                    }
                }
                continue;
            }
            f.dry_steps = 0;
            let a = (mix(f.heading ^ (self.epoch / 24)) % 32) as f32 * std::f32::consts::TAU / 32.;
            for (n, y) in [
                (0, 0.),
                (1, 0.025),
                (-1, -0.025),
                (2, 0.),
                (-2, 0.),
                (4, 0.),
                (-4, 0.),
                (8, 0.),
            ] {
                let heading = a + n as f32 * std::f32::consts::FRAC_PI_4;
                let (sin, cos) = heading.sin_cos();
                let q = f.record.pos + Vec3::new(-sin * 0.09, y, -cos * 0.09);
                if f.home
                    .is_some_and(|c| ChunkPos::from_world(q.block_pos().x, q.block_pos().z) != c)
                {
                    continue;
                }
                if submerged(w, q) {
                    f.record.pos = q;
                    f.record.yaw = heading.rem_euclid(std::f32::consts::TAU);
                    break;
                }
            }
        }
        deaths
    }
}
