//! Bacalhau do oceano e a transação do balde. Referência de espécies:
//! https://www.minecraft.net/en-us/article/minecraft-snapshot-18w08a
use crate::{
    biome::{biome_at, climate_at, Biome},
    block::{fluid_height, is_water},
    chunk::ChunkPos,
    dimension::Dimension,
    fluid::{pour_bucket, PourOutcome},
    item::{Inventory, ItemName, ItemRegistry, ItemStack, ItemId, ITEM_BUCKET, ITEM_COD_BUCKET, ITEM_WATER_BUCKET, ITEM_SALMON_BUCKET, ITEM_PUFFERFISH_BUCKET, ITEM_TROPICAL_FISH_BUCKET, ITEM_TROPICAL_FISH, ITEM_COD, ITEM_SALMON, ITEM_PUFFERFISH},
    survival::GameMode,
    math::{Aabb,IVec3, Vec3},
    pufferfish::{PuffState,PuffClock,StingCooldown},
    vehicle,
    world::World,
};
use std::collections::{HashSet,HashMap};
mod school;
pub use school::SchoolMetrics;
/// Only the disposable school scene, selected by T, may opt in.
/// Signatures are separate from all normal DVXL data and other QA profiles.
pub const SCHOOL_QA_SLUG:&str="qa-cardume-de-peixes";
pub const SCHOOL_QA_ROOT_MARKER:&str="qa-cardume-root.txt";
pub const SCHOOL_QA_WORLD_MARKER:&str="qa-cardume-world.txt";
const SCHOOL_ROOT_MAGIC:&[u8]=b"TECHCRAFT QA SCHOOL ROOT 1\n";
const SCHOOL_WORLD_MAGIC:&[u8]=b"TECHCRAFT QA SCHOOL WORLD 1\n";
fn school_qa_path(root:&std::path::Path,path:&std::path::Path)->Option<(std::path::PathBuf,std::path::PathBuf)>{
    let root=root.canonicalize().ok()?;let path=path.canonicalize().ok()?;
    let dir=root.join("mundos").join(SCHOOL_QA_SLUG);
    if path!=dir.join(crate::shell::WORLD_SAVE_FILE){return None;}
    Some((root,dir))
}
pub fn school_qa_sign_new(root:&std::path::Path,path:&std::path::Path)->std::io::Result<()>{
    use std::io::{ErrorKind,Write};
    let(root,dir)=school_qa_path(root,path).ok_or(ErrorKind::InvalidInput)?;
    let root_marker=root.join(SCHOOL_QA_ROOT_MARKER);let world_marker=dir.join(SCHOOL_QA_WORLD_MARKER);
    let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(&root_marker)?;out.write_all(SCHOOL_ROOT_MAGIC)?;
    let result=(||{let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(world_marker)?;out.write_all(SCHOOL_WORLD_MAGIC)})();
    if result.is_err(){let _=std::fs::remove_file(root_marker);}result
}
pub fn school_qa_is_save(root:&std::path::Path,path:&std::path::Path)->bool{
    let Some((root,dir))=school_qa_path(root,path)else{return false;};
    let marker=|p:std::path::PathBuf,magic:&[u8]|std::fs::symlink_metadata(&p).is_ok_and(|m|m.file_type().is_file()&&m.len()==magic.len()as u64)
        &&std::fs::read(p).ok().as_deref()==Some(magic);
    marker(root.join(SCHOOL_QA_ROOT_MARKER),SCHOOL_ROOT_MAGIC)&&marker(dir.join(SCHOOL_QA_WORLD_MARKER),SCHOOL_WORLD_MAGIC)
}

pub const ARCHIVE_CAP: usize = 4096;
const LIVE_CAP: usize = 512;
const NATURAL: u32 = 0x8000_0000;
const HALF: f32 = 0.19;
const HEIGHT: f32 = 0.24;
const DT: f32 = 0.1;
const FISH_UPDATE_BUDGET:usize=8;
const PUFF_DT:f32=0.05;

/// Uma frota, um orçamento de simulação; só os dados variam por espécie.
#[repr(u8)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum FishSpecies{#[default] Cod=0,Salmon=1,Pufferfish=2,Tropical=3}
impl FishSpecies{
    pub fn from_id(n:u8)->Option<Self>{match n{0=>Some(Self::Cod),1=>Some(Self::Salmon),2=>Some(Self::Pufferfish),3=>Some(Self::Tropical),_=>None}}
    pub fn from_bucket(item:ItemId)->Option<Self>{match item{ITEM_COD_BUCKET=>Some(Self::Cod),ITEM_SALMON_BUCKET=>Some(Self::Salmon),ITEM_PUFFERFISH_BUCKET=>Some(Self::Pufferfish),ITEM_TROPICAL_FISH_BUCKET=>Some(Self::Tropical),_=>None}}
    pub fn bucket(self)->ItemId{match self{Self::Cod=>ITEM_COD_BUCKET,Self::Salmon=>ITEM_SALMON_BUCKET,Self::Pufferfish=>ITEM_PUFFERFISH_BUCKET,Self::Tropical=>ITEM_TROPICAL_FISH_BUCKET}}
    pub fn loot(self)->ItemId{match self{Self::Cod=>ITEM_COD,Self::Salmon=>ITEM_SALMON,Self::Pufferfish=>ITEM_PUFFERFISH,Self::Tropical=>ITEM_TROPICAL_FISH}}
    pub fn body(self)->(f32,f32){self.body_for(PuffState::Small)}
    pub fn body_for(self,puff:PuffState)->(f32,f32){match self{Self::Cod=>(HALF,HEIGHT),Self::Salmon=>(0.35,0.4),Self::Pufferfish=>puff.body(),Self::Tropical=>(0.25,0.4)}}
}


/// Saúde persistida pelo componente de balde. Ausência no item legado
/// representa balde de catálogo (peixe saudável por padrão).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketFishHealth(std::num::NonZeroU16);
impl BucketFishHealth {
    // Internal value is the typed on-disk discriminator. NonZeroU16
    // preserves the compact 2-byte Option niche; no per-stack heap cost.
    pub fn new(health:u8)->Option<Self>{
        if !(1..=3).contains(&health){return None;}
        Some(Self(std::num::NonZeroU16::new(0xF100|u16::from(health))?))
    }
    pub fn get(self)->u8{
        let raw=self.0.get();
        if raw&0xFF00==0xF100{(raw&0xFF)as u8}else{((raw-0x8000)%3+1)as u8}
    }
    pub fn tropical(health:u8,variant:crate::tropical_fish::TropicalVariant)->Option<Self>{
        if !(1..=3).contains(&health){return None;}
        Some(Self(std::num::NonZeroU16::new(0x8000|(variant.index()*3+u16::from(health-1)))?))
    }
    pub fn variant(self)->Option<crate::tropical_fish::TropicalVariant>{
        let raw=self.0.get();
        if (0x8000..=0xA3FF).contains(&raw){crate::tropical_fish::TropicalVariant::from_index((raw-0x8000)/3)}else{None}
    }
    pub fn compatible(self,item:ItemId)->bool{FishSpecies::from_bucket(item).is_some()&&(item==ITEM_TROPICAL_FISH_BUCKET)==self.variant().is_some()}
    pub(crate) fn encode(self)->u16{self.0.get()}
    pub(crate) fn decode(raw:u16,item:ItemId)->Option<Self>{
        if item==ITEM_TROPICAL_FISH_BUCKET{
            if !(0x8000..=0xA3FF).contains(&raw){return None;}
            let payload=raw-0x8000;
            Self::tropical((payload%3+1)as u8,crate::tropical_fish::TropicalVariant::from_index(payload/3)?)
        }else if raw&0xFF00==0xF100{Self::new((raw&0xFF)as u8)}else{None}
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodRecord {
    pub species:FishSpecies,
    pub puff:PuffState,
    pub tropical:Option<crate::tropical_fish::TropicalVariant>,
    pub id: u32,
    pub pos: Vec3,
    pub yaw: f32,
    pub health: u8,
    pub name: Option<ItemName>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodCapture {
    pub id:u32,
    pub item:ItemId,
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
    puff_clock:PuffClock,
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
    puffer_count:usize,
    puff_clock:f32,
    puff_cursor:usize,
    player_sting:StingCooldown,
    mob_stings:HashMap<u64,StingCooldown>,
    school:Option<Box<school::SchoolRuntime>>,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct PufferSting{pub target:Option<u64>,pub damage:f32,pub poison_ticks:u32,pub source:Vec3}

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
                && (r.id&NATURAL==0||r.species==FishSpecies::Cod)
                && (r.species==FishSpecies::Pufferfish||r.puff==PuffState::Small)
                && ((r.species==FishSpecies::Tropical)==r.tropical.is_some())
                && vehicle::finite(r.pos)
                && r.pos.x.abs() <= 30_000_000.
                && r.pos.z.abs() <= 30_000_000.
                && (0.0..256.).contains(&r.pos.y)
                && r.yaw.is_finite()
        })
}
pub fn submerged(world:&World,p:Vec3)->bool{submerged_species(world,p,FishSpecies::Cod)}
pub fn submerged_species(world:&World,p:Vec3,species:FishSpecies)->bool{submerged_state(world,p,species,PuffState::Small)}
pub fn submerged_state(world:&World,p:Vec3,species:FishSpecies,puff:PuffState)->bool{
    let (half,height)=species.body_for(puff);
    if !vehicle::finite(p) {
        return false;
    }
    let axis = [-half, half];
    axis.into_iter().all(|dx| {
        axis.into_iter().all(|dz| {
            [0., height].into_iter().all(|dy| {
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
fn fish_wet(world:&World,p:Vec3,species:FishSpecies,puff:PuffState)->bool{
    if species==FishSpecies::Pufferfish{
        let (half,height)=puff.body();
        return crate::fluid::water_contact(world,vehicle::body(p,half,height),false).0;
    }
    submerged_state(world,p,species,puff)
}
fn fish_can_move(world:&World,p:Vec3,species:FishSpecies,puff:PuffState)->bool{
    if species==FishSpecies::Pufferfish{
        let (half,height)=puff.body();let body=vehicle::body(p,half,height);
        return crate::fluid::water_contact(world,body,false).0&&!vehicle::blocked(world,body,true);
    }
    submerged_state(world,p,species,puff)
}
impl CodFleet {
    /// Explicit QA opt-in only; all ordinary worlds keep the prior fleet.
    /// The flag is runtime state, never written into any save.
    pub fn set_schooling_qa(&mut self,enabled:bool){
        if enabled&&self.school.is_none(){let mut state=Box::<school::SchoolRuntime>::default();state.sync(&self.fish,self.epoch);self.school=Some(state);}
        else if !enabled{self.school=None;}
    }
    pub fn school_leader_qa(&self,id:u32)->Option<u32>{self.school.as_ref()?.leader(id)}
    pub fn school_size_qa(&self,id:u32)->Option<u8>{self.school.as_ref()?.size(id)}
    pub fn school_target_qa(&self,id:u32)->Option<Vec3>{self.school.as_ref()?.target(id)}
    pub fn school_metrics_qa(&self)->Option<SchoolMetrics>{Some(self.school.as_ref()?.metrics)}
    fn sync_school(&mut self){if let Some(s)=&mut self.school{s.sync(&self.fish,self.epoch);}}
    pub fn records(&self) -> impl Iterator<Item = &CodRecord> {
        self.fish.iter().map(|f| &f.record)
    }
    // The renderer reuses wetness from the simulation, not a second
    // world query per fish per frame.
    pub fn render_records(&self)->impl Iterator<Item=(&CodRecord,bool)>{
        self.fish.iter().map(|f|(&f.record,f.dry_steps==0))
    }
    pub fn archive(&self) -> Vec<CodRecord> {
        let mut rows: Vec<_> = self
            .fish
            .iter()
            .filter(|f| f.home.is_none())
            .map(|f| f.record)
            .collect();
        rows.extend(self.removed.iter().map(|&id| CodRecord {
            species:FishSpecies::Cod,
            puff:PuffState::Small,
            tropical:None,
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
        self.puffer_count=0;self.puff_clock=0.;self.puff_cursor=0;self.player_sting=StingCooldown::default();self.mob_stings.clear();
        for &r in rows {
            if r.health == 0 {
                self.removed.insert(r.id);
            } else {
                self.last_released = self.last_released.max(r.id);
                self.puffer_count+=usize::from(r.species==FishSpecies::Pufferfish);
                self.fish.push(Cod {
                    record: r,
                    home: None,
                    heading: mix(u64::from(r.id)),
                    dry_steps: 0,
                    puff_clock:PuffClock::default(),
                });
                self.placed += 1;
            }
        }
        if let Some(s)=&mut self.school{s.reset(&self.fish,self.epoch);}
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
                        species:FishSpecies::Cod,
                        puff:PuffState::Small,
                        tropical:None,
                        id,
                        pos: p,
                        yaw: 0.,
                        health: 3,
                        name: None,
                    },
                    home: Some(chunk),
                    heading: h,
                    dry_steps: 0,
                    puff_clock:PuffClock::default(),
                });
                count += 1;
            }
        }
        if count>0{self.sync_school();}
        count
    }
    pub fn unload_chunk(&mut self, c: ChunkPos) {
        let before=self.fish.len();self.fish.retain(|f| f.home != Some(c));
        if before!=self.fish.len(){self.sync_school();}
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
                        {let (half,height)=f.record.species.body_for(f.record.puff);vehicle::body(f.record.pos,half,height)},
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
        let mut filled=ItemStack::new(reg,record.species.bucket(),1);
        filled.fish_bucket_health=Some(match record.tropical{Some(v)=>BucketFishHealth::tropical(record.health,v)?,None=>BucketFishHealth::new(record.health)?});
        filled.name=record.name;
        self.remove_at(i);
        let overflow=if mode.is_creative(){inventory.add(filled,reg)}else{inventory.slots[slot]=Some(filled);None};
        Some(CodCapture{id,item:filled.item,overflow})
    }
    fn remove_at(&mut self, i: usize) -> CodRecord {
        let r = self.fish.swap_remove(i).record;
        if r.species==FishSpecies::Pufferfish{self.puffer_count-=1;}
        if r.id & NATURAL == 0 {
            self.placed -= 1;
        } else if self.removed.len() + self.placed < ARCHIVE_CAP {
            self.removed.insert(r.id);
        }
        self.sync_school();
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
        let species=FishSpecies::from_bucket(held.item)?;
        if held.count!=1||!crate::item::persistable_stack(held,reg)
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
        let tropical=if species==FishSpecies::Tropical{
            Some(held.fish_bucket_health.and_then(BucketFishHealth::variant).unwrap_or_else(||{
                let mut rng=mix(w.seed as u64^u64::from(next)^0x741f_c2a0);
                crate::tropical_fish::untagged(|n|{
                    let n=u64::from(n);let limit=u64::MAX-u64::MAX%n;
                    loop{rng=mix(rng);if rng<limit{break (rng%n)as u32;}}
                })
            }))
        }else{None};
        let p = Vec3::new(b.x as f32 + 0.5, b.y as f32 + 0.3, b.z as f32 + 0.5);
        let before = w.get_block(b);
        let already = submerged_species(w,p,species);
        let (changed,evaporated)=if already {(None,false)}else{
            if !(before.is_air()||is_water(before)){return None;}
            match pour_bucket(w,b,ITEM_WATER_BUCKET)?{
                PourOutcome::Placed=>(Some(b),false),
                PourOutcome::Evaporated=>(None,true),
            }
        };
        // A successful ultra-warm pour still spawns the bucket entity.
        // Do not create water or change the approved fluid solver.
        debug_assert!(evaporated||submerged_species(w,p,species));
        self.last_released = next;
        self.placed += 1;
        self.puffer_count+=usize::from(species==FishSpecies::Pufferfish);
        self.fish.push(Cod {
            record: CodRecord {
                species,
                puff:PuffState::Small,
                tropical,
                id: next,
                pos: p,
                yaw: 0.,
                health: held.fish_bucket_health.map_or(3,BucketFishHealth::get),
                name: held.name,
            },
            home: None,
            heading: mix(u64::from(next)),
            dry_steps: 0,
                    puff_clock:PuffClock::default(),
        });
        self.sync_school();
        if !mode.is_creative(){inventory.slots[slot] = Some(ItemStack::new(reg, ITEM_BUCKET, 1));}
        Some(CodRelease {
            id: next,
            changed,evaporated,
        })
    }
    /// Reação 20 Hz somente quando há baiacu/cooldown ativo; conserva o
    /// teto de oito peixes por passo da frota. Sem segundo spawn/movimento.
    /// Em sobrecarga, usa a mesma justiça round-robin da frota.
    pub fn puff_tick(&mut self,w:&World,near:Vec3,dt:f32,player:Option<Aabb>,mobs:&[crate::mobs::Mob],difficulty:crate::shell::Difficulty)->Vec<PufferSting>{
        use crate::pufferfish::{inflate,mob_scary,player_damage};
        let mut hits=Vec::new();
        if !dt.is_finite()||dt<=0.||!vehicle::finite(near){return hits;}
        if self.puffer_count==0&&self.player_sting.expired()&&self.mob_stings.is_empty(){return hits;}
        self.puff_clock+=dt.min(0.1);
        while self.puff_clock+1e-6>=PUFF_DT{
            self.puff_clock=(self.puff_clock-PUFF_DT).max(0.);
            self.player_sting.tick();self.mob_stings.retain(|_,gate|{gate.tick();!gate.expired()});
            let len=self.fish.len();if len==0||self.puffer_count==0{continue;}
            let mut done=0;
            for _ in 0..len{
                let i=self.puff_cursor%len;self.puff_cursor=(i+1)%len;
                let fish=&mut self.fish[i];let r=&mut fish.record;
                if r.species!=FishSpecies::Pufferfish||(r.pos-near).length()>32.||!w.is_resident(r.pos.block_pos()){continue;}
                let (half,height)=r.puff.body();let before=vehicle::body(r.pos,half,height);
                let scare=inflate(before,Vec3::new(2.,2.,2.));
                let relevant=|m:&crate::mobs::Mob|m.health>0.&&m.eco_id.is_none()&&mob_scary(m.kind);
                let threatened=player.is_some_and(|p|scare.intersects(p))
                    ||mobs.iter().any(|m|relevant(m)&&scare.intersects(m.aabb()));
                fish.puff_clock.tick(&mut r.puff,threatened);
                if let Some((raw,poison_ticks))=r.puff.sting(){
                    let (half,height)=r.puff.body();let body=vehicle::body(r.pos,half,height);
                    // Player.aiStep calls playerTouch within an expanded
                    // box (standing/unmounted); mob touch uses fish AABB+0.3.
                    if player.is_some_and(|p|inflate(p,Vec3::new(1.,0.5,1.)).intersects(body)){
                        if let Some(damage)=self.player_sting.accept(player_damage(raw,difficulty)){
                            hits.push(PufferSting{target:None,damage,poison_ticks,source:r.pos});
                        }
                    }
                    let mob_touch=inflate(body,Vec3::new(0.3,0.3,0.3));
                    for m in mobs.iter().filter(|m|relevant(m)&&mob_touch.intersects(m.aabb())){
                        if let Some(damage)=self.mob_stings.entry(m.id).or_default().accept(raw){
                            hits.push(PufferSting{target:Some(m.id),damage,poison_ticks,source:r.pos});
                        }
                    }
                }
                done+=1;if done>=FISH_UPDATE_BUDGET{break;}
            }
        }
        hits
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
        for _ in 0..self.fish.len().min(FISH_UPDATE_BUDGET) {
            if self.fish.is_empty() {
                break;
            }
            let i = self.cursor % self.fish.len();
            self.cursor = i + 1;
            let r=self.fish[i].record;
            if (r.pos-near).length()>32.||!w.is_resident(r.pos.block_pos()){continue;}
            let school_target=if let Some(s)=&mut self.school{s.update(&self.fish,i,w,self.epoch)}else{None};
            let f = &mut self.fish[i];
            if !fish_wet(w,f.record.pos,f.record.species,f.record.puff) {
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
            if let Some(target)=school_target{
                // Same step budget as the old swimmer. A collision or dry
                // destination refuses the step. Water-bound Java A* is not
                // claimed; no instant move, wall bypass or teleport.
                let delta=target-f.record.pos;
                let len=delta.length();
                if len>1e-5{
                    let step=delta*(0.09_f32.min(len)/len);
                    let q=f.record.pos+step;
                    if !f.home.is_some_and(|c|ChunkPos::from_world(q.block_pos().x,q.block_pos().z)!=c)
                        &&fish_can_move(w,q,f.record.species,f.record.puff){
                        f.record.pos=q;
                        if step.x.abs()+step.z.abs()>1e-5{f.record.yaw=(-step.x).atan2(-step.z).rem_euclid(std::f32::consts::TAU);}
                    }
                }
                continue;
            }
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
                if fish_can_move(w,q,f.record.species,f.record.puff) {
                    f.record.pos = q;
                    f.record.yaw = heading.rem_euclid(std::f32::consts::TAU);
                    break;
                }
            }
        }
        deaths
    }
}
