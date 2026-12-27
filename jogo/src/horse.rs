//! Montaria terrestre: núcleo independente da apresentação.
use crate::{
    biome::{biome_at, Biome},
    block::GRASS,
    chunk::ChunkPos,
    dimension::Dimension,
    math::{IVec3, Vec3},
    vehicle,
    world::World,
};
use std::collections::HashSet;
use crate::item::{self, ItemId, ItemRegistry, ItemStack};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HorseArmor { Leather = 1, Iron = 2, Gold = 3, Diamond = 4 }

impl HorseArmor {
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code { 1 => Self::Leather, 2 => Self::Iron, 3 => Self::Gold, 4 => Self::Diamond, _ => return None })
    }

    pub fn item(self) -> ItemId {
        match self {
            Self::Leather => item::ITEM_LEATHER_HORSE_ARMOR,
            Self::Iron => item::ITEM_IRON_HORSE_ARMOR,
            Self::Gold => item::ITEM_GOLDEN_HORSE_ARMOR,
            Self::Diamond => item::ITEM_DIAMOND_HORSE_ARMOR,
        }
    }

    pub fn from_item(item: ItemId) -> Option<Self> {
        (1..=4).filter_map(Self::from_code).find(|armor| armor.item() == item)
    }

    pub fn protection(self) -> f32 {
        match self { Self::Leather => 3., Self::Iron => 5., Self::Gold => 7., Self::Diamond => 11. }
    }

    pub fn damage_after(self, impact: f32) -> f32 {
        let points = self.protection();
        let toughness = if self == Self::Diamond { 2. } else { 0. };
        let effective = (points - impact / (2. + toughness / 4.)).clamp(points / 5., 20.);
        impact * (1. - effective / 25.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorseEquipmentSlot {
    Saddle,
    Armor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorseDeath {
    pub pos: Vec3,
    pub saddle: bool,
    pub armor: Option<HorseArmor>,
}

pub const CAP: usize = 1024;
pub type HorseId = u32;
const HALF: f32 = 0.69;
const HEIGHT: f32 = 1.60;
const SEAT: f32 = 1.52;
const GRAVITY: f32 = 22.;
const STEP: f32 = 0.0125;
#[cfg(feature="qa-horse-birth-native")]
mod native_birth;
#[cfg(feature="qa-horse-birth-native")]
pub(crate) use native_birth::Birth;
#[cfg(feature="qa-horse-spawn-native")]
mod native_spawn;
#[cfg(feature="qa-horse-spawn-native")]
pub(crate) use native_spawn::qa_generated_spawn_candidate;
#[cfg(feature="qa-horse-motion-native")]
mod native_motion;
#[cfg(feature="qa-horse-approach-native")]
mod native_approach;
#[cfg(feature="qa-skeleton-egg-core")] mod skeleton_egg;
#[cfg(feature="qa-skeleton-trap-core")] mod skeleton_trap;
#[cfg(feature="qa-skeleton-trap-core")] pub(crate) use skeleton_trap::{TrapClock,TrapTick,PlayerObservation,TrapReceipt,RiderLink};
#[cfg(feature="qa-skeleton-trap-profile")] pub(crate) use skeleton_trap::{TrapArchive,ArmedRecord,TrapRiderRecord,TrapMotionRecord};
#[cfg(feature="qa-skeleton-trap-equipment")] pub(crate) mod skeleton_equipment;
#[cfg(feature="qa-skeleton-trap-damage")] pub(crate) mod skeleton_damage;
#[cfg(feature="qa-skeleton-trap-arrows")] pub(crate) mod skeleton_arrow;
#[cfg(feature="qa-skeleton-trap-player-bow")] pub(crate) mod player_gear_arrow;
#[cfg(feature="qa-skeleton-trap-embedded-arrow")] pub(crate) mod embedded_arrow;
#[cfg(feature="qa-skeleton-trap-weather")] pub(crate) mod skeleton_weather;


#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorseRecord {
    pub id: HorseId,
    pub pos: Vec3,
    pub yaw: f32,
    pub temper: u8,
    pub tamed: bool,
    pub saddled: bool,
    pub health: f32,
    pub armor: Option<HorseArmor>,
}

pub fn validate_records(rows: &[HorseRecord]) -> bool {
    let mut ids = HashSet::new();
    rows.len() <= CAP
        && rows.iter().all(|r| {
            r.id != 0
                && ids.insert(r.id)
                && vehicle::finite(r.pos)
                && r.pos.x.abs() <= 30_000_000.
                && r.pos.z.abs() <= 30_000_000.
                && (0.0..256.).contains(&r.pos.y)
                && r.yaw.is_finite()
                && (0. ..=30.).contains(&r.health)
                && (r.armor.is_none() || (r.tamed && r.health > 0.))
                && r.temper <= 100
                && (!r.saddled || r.tamed)
        })
}

#[derive(Default)]
pub struct HorseFleet {
    #[cfg(feature="qa-skeleton-trap-links")] trap_mounts:std::collections::BTreeMap<HorseId,u64>,
    #[cfg(feature="qa-skeleton-trap-profile")] trap_motion:std::collections::BTreeMap<HorseId,[f64;3]>,
    #[cfg(feature="qa-skeleton-trap-damage")] trap_damage:std::collections::BTreeMap<HorseId,skeleton_damage::DamageWindow>,
    rows: Vec<HorseRecord>,
    #[cfg(feature="qa-equine-cargo-app")] equine_stage:bool,
    #[cfg(feature="qa-equine-cargo-fleet")] equine_variants:std::collections::BTreeMap<HorseId,crate::equine_cargo::Variant>,
    ridden: Option<HorseId>,
    timer: f32,
    jump_charge: f32,
    jump_was_held: bool,
    vy: f32,
    seed: u64,
    phase: f32,
    stride: f32,
    #[cfg(feature="qa-horse-life-native")] native_life:Option<crate::horse_breeding::Archive>,
    // AI goal progress is transient (the reference does not archive it).
    #[cfg(feature="qa-horse-birth-native")] strong_pairs:std::collections::BTreeMap<(HorseId,HorseId),u8>,
    #[cfg(feature="qa-horse-approach-native")] approaches:std::collections::BTreeMap<(HorseId,HorseId),native_approach::Approach>,
    #[cfg(feature="qa-horse-spawn-native")] native_spawn_enabled:bool,
    #[cfg(feature="qa-horse-motion-native")] native_ride:native_motion::Ride,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RidingInput {
    pub forward: f32,
    pub side: f32,
    pub yaw: f32,
    pub jump: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RidingEvent {
    None,
    Tamed,
    Bucked(Vec3),
}

fn mix(mut n: u64) -> u64 {
    n ^= n >> 30;
    n = n.wrapping_mul(0xbf58476d1ce4e5b9);
    n ^= n >> 27;
    n = n.wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
#[derive(Clone,Copy,Debug,PartialEq)]
struct RideGeometry{half:f32,height:f32,seat:f32}
const LEGACY_GEOMETRY:RideGeometry=RideGeometry{half:HALF,height:HEIGHT,seat:SEAT};
const NATIVE_GEOMETRY:RideGeometry=RideGeometry{half:1.396484375_f32*0.5,height:1.6,seat:SEAT};
impl RideGeometry{
    fn seat_at(self,pos:Vec3)->Vec3{pos+Vec3::new(0.,self.seat,0.)}
    fn blocked(self,w:&World,p:Vec3)->bool{vehicle::blocked(w,vehicle::body(p,self.half,self.height),true)||vehicle::blocked(w,vehicle::player_box(self.seat_at(p)),true)}
    fn grounded(self,w:&World,p:Vec3)->bool{w.is_resident(p.block_pos())&&vehicle::blocked(w,vehicle::body(p-Vec3::new(0.,0.03,0.),self.half,self.height),false)}
    fn exit(self,w:&World,p:Vec3)->Option<Vec3>{let s=self.seat;vehicle::dismount(w,self.seat_at(p),&[-s,0.5-s,1.-s,-0.5-s,-1.-s],|_|false)}
}
fn seat(pos: Vec3) -> Vec3 {
    LEGACY_GEOMETRY.seat_at(pos)
}
fn blocked(world: &World, p: Vec3) -> bool {
    vehicle::blocked(world, vehicle::body(p, HALF, HEIGHT), true)
        || vehicle::blocked(world, vehicle::player_box(seat(p)), true)
}
fn grounded(world: &World, p: Vec3) -> bool {
    world.is_resident(p.block_pos())
        && vehicle::blocked(
            world,
            vehicle::body(p - Vec3::new(0., 0.03, 0.), HALF, HEIGHT),
            false,
        )
}
fn exit(world: &World, p: Vec3) -> Option<Vec3> {
    vehicle::dismount(
        world,
        seat(p),
        &[-SEAT, 0.5 - SEAT, 1. - SEAT, -0.5 - SEAT, -1. - SEAT],
        |_| false,
    )
}

/// Candidato puro e barato; a residência e apoio são conferidos na chegada.
pub fn spawn_site(seed: u64, chunk: ChunkPos) -> Option<(i32, i32)> {
    let h = mix(seed ^ (chunk.x as u32 as u64) << 32 ^ chunk.z as u32 as u64);
    if h % 18 != 0 {
        return None;
    }
    let x = chunk.x * 16 + 5 + ((h >> 8) % 6) as i32;
    let z = chunk.z * 16 + 5 + ((h >> 16) % 6) as i32;
    matches!(biome_at(seed, x, z), Biome::Plains | Biome::Savanna).then_some((x, z))
}

impl HorseFleet {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }
    pub fn records(&self) -> &[HorseRecord] {
        &self.rows
    }
    pub fn ridden(&self) -> Option<HorseId> {
        self.ridden
    }
    fn ride_geometry(&self,id:HorseId,native:bool)->RideGeometry{
        #[cfg(feature="qa-equine-native-riding")]
        if let Some(v)=self.equine_variants.get(&id){
            use crate::equine_cargo::Species;
            let s=v.species();
            let seat=match s{Species::Donkey=>1.1125_f32,Species::Mule=>1.2125_f32,Species::Skeleton|Species::Zombie=>1.31875_f32};
            return RideGeometry{half:s.width()*0.5,height:s.height(),seat}
        }
        let _=id;if native{NATIVE_GEOMETRY}else{LEGACY_GEOMETRY}
    }
    pub fn rider_position(&self) -> Option<Vec3> {
        let id = self.ridden?;
        self.rows
            .iter()
            .find(|h| h.id == id && h.health > 0.)
            .map(|h| self.ride_geometry(id,false).seat_at(h.pos))
    }
    pub fn restore(&mut self, rows: &[HorseRecord]) -> bool {
        #[cfg(feature="qa-skeleton-trap-links")] if !self.trap_mounts.is_empty(){return false;}
        #[cfg(feature="qa-skeleton-trap-profile")] if !self.trap_motion.is_empty(){return false;}
        #[cfg(feature="qa-skeleton-trap-damage")] if !self.trap_damage.is_empty(){return false;}
        #[cfg(feature="qa-equine-cargo-fleet")] if !self.equine_variants.is_empty(){return false;}
        if !validate_records(rows) {
            return false;
        }
        self.rows = rows.to_vec();
        #[cfg(feature="qa-equine-cargo-app")] {self.equine_stage=false;}
        #[cfg(feature="qa-horse-life-native")] {self.native_life=None;}
        #[cfg(feature="qa-horse-birth-native")] self.strong_pairs.clear();
        #[cfg(feature="qa-horse-approach-native")] self.approaches.clear();
        self.detach();
        true
    }
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn native_archive(&self)->Option<crate::horse_breeding::Archive>{self.native_life.clone()}
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn restore_native(&mut self,archive:Option<crate::horse_breeding::Archive>)->bool{
        if archive.as_ref().is_some_and(|s|!s.valid(&self.rows)){return false;}
        #[cfg(feature="qa-equine-cargo-fleet")] if self.equine_variants.iter().any(|(id,_)|self.rows.iter().any(|b|b.id==*id&&b.health>0.)&&!archive.as_ref().is_some_and(|s|s.records.iter().any(|r|r.id==*id))){return false;}
        self.native_life=archive;
        #[cfg(feature="qa-horse-birth-native")] self.strong_pairs.clear();
        #[cfg(feature="qa-horse-approach-native")] self.approaches.clear();
        true
    }
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn native_record(&self,id:HorseId)->Option<&crate::horse_breeding::Record>{
        let s=self.native_life.as_ref()?;let i=s.records.binary_search_by_key(&id,|r|r.id).ok()?;s.records.get(i)
    }
    fn juvenile_native(&self,id:HorseId)->bool{
        #[cfg(feature="qa-horse-life-native")] {self.native_record(id).is_some_and(|r|r.life.age<0)}
        #[cfg(not(feature="qa-horse-life-native"))] {let _=id;false}
    }
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn feed_native(&mut self,id:HorseId,food:crate::horse_breeding::Food,commit:impl FnOnce()->bool)->bool{
        use crate::horse_breeding::{self as n,Body};
        let Some(i)=self.rows.iter().position(|h|h.id==id&&h.health>0.)else{return false;};
        let Some(s)=self.native_life.as_mut()else{return false;};
        let Ok(k)=s.records.binary_search_by_key(&id,|r|r.id)else{return false;};
        let h=self.rows[i];let record=s.records[k];
        let body=Body{health:h.health,max_health:record.attributes.health as f32,temper:h.temper,max_temper:100,tamed:h.tamed,passenger:false,vehicle:self.ridden==Some(id)};
        let Some(fed)=n::feed(body,record.life,food)else{return false;};
        if !commit(){return false;}
        self.rows[i].health=fed.body.health;self.rows[i].temper=fed.body.temper;s.records[k].life=fed.life;true
    }
    #[cfg(feature="qa-horse-life-native")]
    fn native_ticks_due(&mut self,dt:f32)->u8{
        let Some(s)=self.native_life.as_mut()else{return 0;};
        if !dt.is_finite()||dt<=0.{return 0;}
        s.phase+=f64::from(dt.min(0.1));let mut due=0;
        while s.phase+1e-8>=0.05{s.phase=(s.phase-0.05).max(0.);due+=1;}
        due
    }
    #[cfg(feature="qa-horse-life-native")]
    fn tick_native_life(&mut self,active:&mut impl FnMut(Vec3)->bool){
        let Some(s)=self.native_life.as_mut()else{return;};
        for h in &self.rows{
            if h.health<=0.{continue;}
            if let Ok(i)=s.records.binary_search_by_key(&h.id,|r|r.id){
                if active(h.pos){s.records[i].life.tick();}
            }
        }
    }
    #[cfg(feature="qa-horse-life-native")]
    pub(crate) fn advance_native_life(&mut self,dt:f32,mut active:impl FnMut(Vec3)->bool){
        for _ in 0..self.native_ticks_due(dt){self.tick_native_life(&mut active);}
    }
    pub fn visual_stride(&self, id: HorseId) -> (f32, f32) {
        if self.ridden == Some(id) {
            (self.phase, self.stride)
        } else {
            (0., 0.)
        }
    }
    /// Só o golpe letal entrega os equipamentos. Guarda o registro
    /// morto para o streaming não gerar outro cavalo no mesmo local.
    pub fn hurt(&mut self, id: HorseId, damage: f32, ignore_armor: bool) -> Option<HorseDeath> {
        if !damage.is_finite() || damage <= 0. { return None; }
        let horse = self.rows.iter_mut().find(|h| h.id == id && h.health > 0.)?;
        #[cfg(feature="qa-skeleton-trap-damage")]
        let selected_damage=if let Some(window)=self.trap_damage.get_mut(&id){Some(window.hit(damage,false)?.amount)}else{None};
        let actual = match horse.armor {
            Some(armor) if !ignore_armor => armor.damage_after(damage),
            _ => damage.ceil(), // mantém o dano do cavalo sem armadura da versão anterior
        };
        #[cfg(feature="qa-skeleton-trap-damage")] let actual=selected_damage.unwrap_or(actual);
        horse.health = (horse.health - actual).max(0.);
        if horse.health > 0. { return None; }
        let death = HorseDeath {
            pos: horse.pos,
            saddle: std::mem::take(&mut horse.saddled),
            armor: horse.armor.take(),
        };
        if self.ridden == Some(id) { self.detach(); }
        #[cfg(feature="qa-skeleton-trap-damage")] self.trap_damage.remove(&id);
        #[cfg(feature="qa-horse-life-native")]
        if let Some(s)=self.native_life.as_mut(){s.records.retain(|r|r.id!=id);if s.records.is_empty(){self.native_life=None;}}
        Some(death)
    }

    pub fn equip_armor(&mut self, id: HorseId, armor: HorseArmor) -> bool {
        #[cfg(feature="qa-equine-cargo-fleet")] if self.equine_variants.contains_key(&id){return false;}
        if self.juvenile_native(id){return false;}
        let Some(horse) = self.rows.iter_mut()
            .find(|h| h.id == id && h.health > 0. && h.tamed && h.armor.is_none()) else {
            return false;
        };
        horse.armor = Some(armor);
        true
    }
    /// Move um item entre o cursor e um slot do cavalo. Não altera
    /// um slot incompatível, um cavalo selvagem/morto ou uma pilha
    /// cujos metadados o registro atual não pode preservar.
    pub fn exchange_equipment(
        &mut self,
        id: HorseId,
        slot: HorseEquipmentSlot,
        cursor: &mut Option<ItemStack>,
        items: &ItemRegistry,
    ) -> bool {
        #[cfg(feature="qa-equine-cargo-fleet")] if slot==HorseEquipmentSlot::Armor&&self.equine_variants.contains_key(&id){return false;}
        if self.juvenile_native(id){return false;}
        let Some(horse) = self.rows.iter_mut()
            .find(|horse| horse.id == id && horse.tamed && horse.health > 0.)
        else {
            return false;
        };
        if let Some(stack) = *cursor {
            let compatible = match slot {
                HorseEquipmentSlot::Saddle => stack.item == item::ITEM_SADDLE,
                HorseEquipmentSlot::Armor => HorseArmor::from_item(stack.item).is_some(),
            };
            if !compatible || stack != ItemStack::new(items, stack.item, 1) {
                return false;
            }
        }
        let incoming = cursor.map(|stack| stack.item);
        let previous = match slot {
            HorseEquipmentSlot::Saddle => horse.saddled.then_some(item::ITEM_SADDLE),
            HorseEquipmentSlot::Armor => horse.armor.map(HorseArmor::item),
        };
        if incoming == previous {
            return false;
        }
        match slot {
            HorseEquipmentSlot::Saddle => horse.saddled = incoming.is_some(),
            HorseEquipmentSlot::Armor => horse.armor = incoming.and_then(HorseArmor::from_item),
        }
        *cursor = previous.map(|id| ItemStack::new(items, id, 1));
        true
    }

    pub fn detach(&mut self) {
        self.ridden = None;
        self.phase = 0.;
        self.stride = 0.;
        self.timer = 0.;
        self.jump_charge = 0.;
        self.jump_was_held = false;
        self.vy = 0.;
        #[cfg(feature="qa-horse-motion-native")] {self.native_ride=Default::default();}
    }
    /// Chamar só ao carregar um chunk, não a cada quadro.
    pub fn spawn_chunk(&mut self, world: &World, chunk: ChunkPos) -> usize {
        #[cfg(feature="qa-equine-cargo-app")] if self.equine_stage{return 0;}
        #[cfg(feature="qa-horse-spawn-native")]
        if self.native_spawn_enabled{return self.spawn_chunk_native(world,chunk);}
        if world.dimension != Dimension::Overworld {
            return 0;
        }
        let Some((x, z)) = spawn_site(world.seed, chunk) else {
            return 0;
        };
        let h = mix(world.seed ^ (chunk.x as u32 as u64) << 32 ^ chunk.z as u32 as u64);
        let mut added = 0;
        for i in 0..2 {
            let id = (mix(h ^ (i as u64 + 1)) as u32).max(1);
            if self.rows.len() == CAP || self.rows.iter().any(|r| r.id == id) {
                continue;
            }
            let x = x + 3 * i;
            let y = crate::generation::terrain_height(world.seed, x, z) + 1;
            let p = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
            if world.get_block(IVec3::new(x, y - 1, z)) == GRASS && !blocked(world, p) {
                self.rows.push(HorseRecord {
                    id,
                    pos: p,
                    yaw: 0.,
                    temper: 0,
                    tamed: false,
                    saddled: false,
                    health: 15. + (mix(u64::from(id) ^ 0x41) % 16) as f32,
                    armor: None,
                });
                added += 1;
            }
        }
        added
    }
    #[cfg(feature="qa-horse-body-native")]
    pub(crate) fn native_visual(&self,id:HorseId)->Option<(f32,u8,u8)>{
        let r=self.native_record(id)?;
        Some((if r.life.age<0{0.5}else{1.},r.phenotype.color,r.phenotype.markings))
    }
    pub(crate) fn body_for(&self,h:&HorseRecord)->crate::math::Aabb{
        #[cfg(feature="qa-equine-cargo-controls")]
        if let Some(v)=self.equine_variants.get(&h.id){let scale=if self.juvenile_native(h.id){0.5}else{1.};return vehicle::body(h.pos,v.species().width()*0.5*scale,v.species().height()*scale);}
        #[cfg(feature="qa-horse-body-native")]
        if let Some((scale,_,_))=self.native_visual(h.id){
            // EntityType.HORSE dimensions: 1.396484375f × 1.6f;
            // Horse.BABY_DIMENSIONS is the same base scaled by 0.5f.
            return vehicle::body(h.pos,1.396484375_f32*0.5*scale,1.6_f32*scale);
        }
        vehicle::body(h.pos,HALF,HEIGHT)
    }
    pub fn target(&self, world: &World, eye: Vec3, dir: Vec3, reach: f32) -> Option<HorseId> {
        vehicle::target(
            world,
            eye,
            dir,
            reach,
            self.rows
                .iter()
                .filter(|h| h.health > 0.)
                .map(|h| (h.id, h.pos, self.body_for(h))),
        )
    }
    /// Chamador filtra mão vazia e interações de outras montarias.
    pub fn board(&mut self, world: &World, id: HorseId, player: Vec3) -> bool {
        #[cfg(feature="qa-skeleton-trap-links")] if self.trap_mounts.contains_key(&id){return false;}
        if self.juvenile_native(id){return false;}
        if self.ridden.is_some() {
            return false;
        }
        let Some(h) = self.rows.iter().find(|h| h.id == id && h.health > 0.) else {
            return false;
        };
        #[cfg(feature="qa-equine-native-riding")]
        if !h.tamed&&self.equine_variants.get(&id).is_some_and(|v|matches!(v.species(),crate::equine_cargo::Species::Skeleton|crate::equine_cargo::Species::Zombie)){return false}
        if !vehicle::can_board(world, self.ride_geometry(id,false).seat_at(h.pos), player, 4.) {
            return false;
        }
        self.ridden = Some(id);
        true
    }
    /// Teste conservador de ocupação por corpo vivo para uma máquina
    /// cujo slot/elegibilidade do cavalo ainda não está representado.
    pub(crate) fn has_live_body_intersection(&self,area:crate::math::Aabb)->bool{
        self.rows.iter().any(|h|h.health>0.&&self.body_for(h).intersects(area))
    }
    /// Usa a caixa de interação existente e seleciona apenas um slot
    /// de equipamento vazio. O chamador resolve (ou recusa) ambiguidades.
    pub(crate) fn equipment_candidates(&self, area: crate::math::Aabb, slot:HorseEquipmentSlot) -> impl Iterator<Item=HorseRecord> + '_ {
        self.rows.iter().copied().filter(move |h|h.health>0.&&h.tamed&&!self.juvenile_native(h.id)
            &&(match slot{HorseEquipmentSlot::Saddle=>!h.saddled,HorseEquipmentSlot::Armor=>{let ok=h.armor.is_none();#[cfg(feature="qa-equine-cargo-controls")] let ok=ok&&!self.equine_variants.contains_key(&h.id);ok}})
            &&self.body_for(h).intersects(area))
    }
    /// Retorna true uma vez: chamador só então consome a sela.
    pub fn equip_saddle(&mut self, id: HorseId) -> bool {
        if self.juvenile_native(id){return false;}
        let Some(h) = self.rows.iter_mut().find(|h| h.id == id && h.health > 0.) else {
            return false;
        };
        if !h.tamed || h.saddled {
            return false;
        }
        h.saddled = true;
        true
    }
    pub fn disembark(&mut self, world: &World) -> Option<Vec3> {
        let id = self.ridden?;
        let p = self.rows.iter().find(|h| h.id == id)?.pos;
        let dest = self.ride_geometry(id,false).exit(world,p)?;
        self.detach();
        Some(dest)
    }
    pub fn tick(&mut self, world: &World, input: RidingInput, dt: f32) -> RidingEvent {
        if !dt.is_finite() || dt <= 0. {
            return RidingEvent::None;
        }
        let Some(id) = self.ridden else {
            return RidingEvent::None;
        };
        let Some(i) = self.rows.iter().position(|h| h.id == id) else {
            return RidingEvent::None;
        };
        let dt = dt.min(0.1);
        let geometry=self.ride_geometry(id,false);
        #[cfg(feature="qa-horse-motion-native")]
        let native=self.native_record(id).copied();
        let h = &mut self.rows[i];
        let start = h.pos;
        if !h.tamed {
            self.timer += dt;
            if self.timer >= 2.5 {
                self.timer = 0.;
                let roll = mix(self.seed ^ u64::from(id) ^ u64::from(h.temper) * 31) % 100;
                if roll < u64::from(h.temper) {
                    h.tamed = true;
                    return RidingEvent::Tamed;
                }
                if let Some(p) = geometry.exit(world,h.pos) {
                    h.temper = h.temper.saturating_add(5).min(100);
                    self.detach();
                    return RidingEvent::Bucked(p);
                }
            }
        }
        let controlled = h.tamed && h.saddled;
        if controlled && input.yaw.is_finite() {
            h.yaw = input.yaw.rem_euclid(std::f32::consts::TAU);
        }
        #[cfg(feature="qa-horse-motion-native")]
        if controlled {
            if let Some(record)=native{
                if !crate::block::is_fluid(world.get_block(h.pos.block_pos())) {
                    return self.tick_native_ride(world,i,input,dt,record.attributes);
                }
                // Fluid travel is a separate future reference contract.
                self.native_ride=Default::default();
            }
        }
        let (sin, cos) = h.yaw.sin_cos();
        let axis = |v: f32| if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
        let f = axis(input.forward);
        let s = axis(input.side);
        let wish = if controlled {
            Vec3::new(-sin * f + cos * s, 0., -cos * f - sin * s)
                * (f * f + s * s).sqrt().max(1.).recip()
        } else {
            Vec3::ZERO
        };
        let speed = 4.8 + (mix(u64::from(id)) % 950) as f32 / 100.;
        if geometry.grounded(world,h.pos) && controlled {
            if input.jump {
                self.jump_charge = (self.jump_charge + dt).min(0.5);
            } else if self.jump_was_held {
                let jump_height = 1.2 + (mix(u64::from(id) ^ 0x41) % 325) as f32 / 100.;
                let power = 0.4 + 0.6 * (self.jump_charge / 0.5);
                self.vy = (2. * GRAVITY * jump_height).sqrt() * power;
                self.jump_charge = 0.;
            }
        } else {
            self.jump_charge = 0.;
        }
        self.jump_was_held = input.jump;
        let steps = (dt / STEP).ceil() as u32;
        let step = dt / steps as f32;
        for _ in 0..steps {
            self.vy = (self.vy - GRAVITY * step).max(-32.);
            let vert = h.pos + Vec3::new(0., self.vy * step, 0.);
            if geometry.blocked(world, vert) {
                // Encontre o contato sem deixar o animal pairando
                // uma fração de bloco acima do chão após a descida.
                if (vert.y - h.pos.y).abs() > 0.015 {
                    let (mut lo, mut hi) = (0., 1.);
                    for _ in 0..6 {
                        let m = (lo + hi) * 0.5;
                        if geometry.blocked(world, h.pos + (vert - h.pos) * m) {
                            hi = m;
                        } else {
                            lo = m;
                        }
                    }
                    h.pos = h.pos + (vert - h.pos) * lo;
                }
                self.vy = 0.;
            } else {
                h.pos = vert;
            }
            for delta in [Vec3::new(wish.x, 0., 0.), Vec3::new(0., 0., wish.z)] {
                let delta = delta * (speed * step);
                let p = h.pos + delta;
                if !geometry.blocked(world, p) {
                    h.pos = p;
                } else if geometry.grounded(world,h.pos) {
                    let raised = h.pos + Vec3::new(0., 1., 0.);
                    if !geometry.blocked(world, h.pos + Vec3::new(0., 0.5, 0.))
                        && !geometry.blocked(world, raised)
                        && !geometry.blocked(world, raised + delta)
                    {
                        h.pos = raised + delta;
                    }
                }
            }
        }
        let moved = h.pos - start;
        let planar = Vec3::new(moved.x, 0., moved.z).length();
        self.phase = (self.phase + planar * 3.4).rem_euclid(std::f32::consts::TAU);
        self.stride = (planar / (speed * dt)).clamp(0., 1.);
        RidingEvent::None
    }
}

#[cfg(feature="qa-equine-cargo-fleet")]
impl HorseFleet{
    /// Selected scope only; species belongs to an existing native body and life
    /// record. Legacy IDs cannot guess age/species or claim a second body.
    pub(crate) fn bind_equine(&mut self,id:HorseId,species:crate::equine_cargo::Species)->Result<(),crate::equine_cargo::Rejected>{
        use crate::equine_cargo::{Rejected,Variant};
        if self.equine_variants.contains_key(&id)||self.native_record(id).is_none(){return Err(Rejected::WrongBody);}
        let b=self.rows.iter().find(|r|r.id==id).ok_or(Rejected::WrongBody)?;
        let v=Variant::bind(b,species)?;self.equine_variants.insert(id,v);Ok(())
    }
    pub(crate) fn equine(&self,id:HorseId)->Option<&crate::equine_cargo::Variant>{self.equine_variants.get(&id)}
    pub(crate) fn attach_equine_chest(&mut self,id:HorseId,held:&mut Option<ItemStack>,creative:bool,r:&ItemRegistry)->Result<(),crate::equine_cargo::Rejected>{
        use crate::equine_cargo::Rejected;
        let adult=self.native_record(id).is_some_and(|r|r.life.age>=0);
        let b=self.rows.iter().find(|b|b.id==id).ok_or(Rejected::WrongBody)?;
        self.equine_variants.get_mut(&id).ok_or(Rejected::Unsupported)?.attach(b,adult,held,creative,r)
    }
    pub(crate) fn click_equine_cargo(&mut self,id:HorseId,index:usize,cursor:&mut Option<ItemStack>,right:bool,r:&ItemRegistry)->Result<(),crate::equine_cargo::Rejected>{
        use crate::equine_cargo::Rejected;
        let adult=self.native_record(id).is_some_and(|r|r.life.age>=0);
        let b=self.rows.iter().find(|b|b.id==id).ok_or(Rejected::WrongBody)?;
        self.equine_variants.get_mut(&id).ok_or(Rejected::Unsupported)?.click(b,adult,index,cursor,right,r)
    }
    pub(crate) fn collect_equine_dead_cargo(&mut self,id:HorseId,r:&ItemRegistry)->Result<Vec<ItemStack>,crate::equine_cargo::Rejected>{
        use crate::equine_cargo::Rejected;
        let b=self.rows.iter().find(|b|b.id==id).ok_or(Rejected::WrongBody)?;
        self.equine_variants.get_mut(&id).ok_or(Rejected::Unsupported)?.collect_dead_cargo(b,r)
    }
}
#[cfg(all(test,feature="qa-equine-cargo-fleet"))]
#[test]
fn equine_fleet_selected_existing_native_body_cargo_death_and_legacy(){
    use crate::{equine_cargo::{Rejected,Species},horse_breeding::{Archive,Attributes,Life,Phenotype,Record}};
    let row=|id|HorseRecord{id,pos:Vec3::new(id as f32,70.,0.),yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    let rows=[row(1),row(2),row(3),row(4)];
    let mut f=HorseFleet::new(77);assert!(f.restore(&rows));
    assert_eq!(f.bind_equine(1,Species::Donkey),Err(Rejected::WrongBody)); // no native record yet
    let rec=|id,life|Record{id,life,phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.5,movement_speed:0.17499999701976776}};
    assert!(f.restore_native(Some(Archive{records:vec![rec(1,Life::default()),rec(2,Life::baby()),rec(3,Life::default()),rec(4,Life::default())],phase:0.})));
    for (id,sp) in [(1,Species::Donkey),(2,Species::Mule),(3,Species::Skeleton)]{assert_eq!(f.bind_equine(id,sp),Ok(()));}
    assert_eq!(f.bind_equine(1,Species::Mule),Err(Rejected::WrongBody));
    assert_eq!(f.records(),&rows);assert!(!f.restore(&rows));assert!(!f.restore_native(None));
    let r=ItemRegistry::new();let mut held=Some(ItemStack::new(&r,item::ITEM_CHEST,2));
    assert_eq!(f.attach_equine_chest(1,&mut held,false,&r),Ok(()));assert_eq!(held.unwrap().count,1);
    assert_eq!(f.attach_equine_chest(2,&mut held,false,&r),Err(Rejected::Young));assert_eq!(held.unwrap().count,1);
    assert_eq!(f.attach_equine_chest(3,&mut held,false,&r),Err(Rejected::Unsupported));
    assert_eq!(f.equine(1).unwrap().inventory_slots(),16);assert_eq!(f.equine(2).unwrap().inventory_slots(),1);
    let mut cursor=Some(ItemStack::new(&r,item::ITEM_DIAMOND,13));
    assert_eq!(f.click_equine_cargo(1,14,&mut cursor,false,&r),Ok(()));assert!(cursor.is_none());
    assert_eq!(f.equine(1).unwrap().slots().unwrap()[14].unwrap().count,13);
    let mut armor=Some(ItemStack::new(&r,item::ITEM_IRON_HORSE_ARMOR,1));let before=armor;
    assert!(!f.exchange_equipment(1,HorseEquipmentSlot::Armor,&mut armor,&r));assert_eq!(armor,before);
    assert!(!f.equip_armor(1,HorseArmor::Iron));
    assert!(f.exchange_equipment(4,HorseEquipmentSlot::Armor,&mut armor,&r));assert!(armor.is_none());
    let mut saddle=Some(ItemStack::new(&r,item::ITEM_SADDLE,1));assert!(f.exchange_equipment(1,HorseEquipmentSlot::Saddle,&mut saddle,&r));
    let death=f.hurt(1,100.,true).unwrap();assert!(death.saddle&&death.armor.is_none());
    let cargo=f.collect_equine_dead_cargo(1,&r).unwrap();
    assert_eq!(cargo,vec![ItemStack::new(&r,item::ITEM_CHEST,1),ItemStack::new(&r,item::ITEM_DIAMOND,13)]);
    assert_eq!(f.collect_equine_dead_cargo(1,&r),Err(Rejected::Collected));
    assert_eq!(f.records().len(),4);assert_eq!(f.records()[0].health,0.);assert!(f.native_record(1).is_none());
    println!("EQUINE_FLEET_CARGO_OK same_native_id=1 exact_debit=1 actual_death=1 no_armor=1 legacy_armor=1 juvenile_refused=1 no_duplicate=1");
}

#[cfg(feature="qa-equine-cargo-profile")]
impl HorseFleet{
    pub(crate) fn equine_archive(&self,reg:&ItemRegistry)->Result<Vec<crate::equine_cargo::Record>,crate::equine_cargo::Rejected>{
        use crate::equine_cargo::{self,Rejected};
        let mut rows=Vec::new();
        for (id,v) in &self.equine_variants {
            let b=self.rows.iter().find(|b|b.id==*id).ok_or(Rejected::WrongBody)?;
            if let Some(r)=v.archive(b)?{rows.push(r)}
        }
        if !equine_cargo::valid_archive(&rows,&self.rows,self.native_life.as_ref(),reg){return Err(Rejected::InvalidStack)}
        Ok(rows)
    }
    pub(crate) fn restore_equine_archive(&mut self,rows:&[crate::equine_cargo::Record],reg:&ItemRegistry)->bool{
        use crate::equine_cargo::{self,Variant};
        if !self.equine_variants.is_empty()||!equine_cargo::valid_archive(rows,&self.rows,self.native_life.as_ref(),reg){return false}
        let mut next=std::collections::BTreeMap::new();
        for row in rows{
            let Some(b)=self.rows.iter().find(|b|b.id==row.id)else{return false};
            let Ok(v)=Variant::restore_record(row,b)else{return false};
            next.insert(row.id,v);
        }
        self.equine_variants=next;true
    }
}

#[cfg(feature="qa-equine-cargo-controls")]
impl HorseFleet{
    pub(crate) fn shift_equine_in(&mut self,id:HorseId,source:&mut Option<ItemStack>,r:&ItemRegistry)->Result<u8,crate::equine_cargo::Rejected>{
        use crate::equine_cargo::Rejected;
        let adult=self.native_record(id).is_some_and(|r|r.life.age>=0);
        let b=self.rows.iter().find(|b|b.id==id).ok_or(Rejected::WrongBody)?;
        self.equine_variants.get_mut(&id).ok_or(Rejected::Unsupported)?.shift_in(b,adult,source,r)
    }
    pub(crate) fn shift_equine_out(&mut self,id:HorseId,index:usize,player:&mut item::Inventory,r:&ItemRegistry)->Result<u8,crate::equine_cargo::Rejected>{
        use crate::equine_cargo::Rejected;
        let adult=self.native_record(id).is_some_and(|r|r.life.age>=0);
        let b=self.rows.iter().find(|b|b.id==id).ok_or(Rejected::WrongBody)?;
        self.equine_variants.get_mut(&id).ok_or(Rejected::Unsupported)?.shift_out(b,adult,index,player,r)
    }
    pub(crate) fn drop_equine_slot(&mut self,id:HorseId,index:usize,all:bool,r:&ItemRegistry)->Result<Option<ItemStack>,crate::equine_cargo::Rejected>{
        use crate::equine_cargo::Rejected;
        let adult=self.native_record(id).is_some_and(|r|r.life.age>=0);
        let b=self.rows.iter().find(|b|b.id==id).ok_or(Rejected::WrongBody)?;
        self.equine_variants.get_mut(&id).ok_or(Rejected::Unsupported)?.take_drop(b,adult,index,all,r)
    }
}
#[cfg(all(test,feature="qa-equine-cargo-controls"))]
#[test]
fn equine_controls_native_shift_partial_reverse_drop_and_body(){
    use crate::{equine_cargo::Species,horse_breeding::{Archive,Attributes,Life,Phenotype,Record}};
    let r=ItemRegistry::new();let mut f=HorseFleet::new(77);
    let b=|id,x|HorseRecord{id,pos:Vec3::new(x,80.,8.5),yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    let rows=[b(1,6.5),b(2,9.5),b(3,12.5)];
    assert!(f.restore(&rows));let rec=|id,life|Record{id,life,phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.5,movement_speed:0.175}};
    assert!(f.restore_native(Some(Archive{records:vec![rec(1,Life::default()),rec(2,Life::baby()),rec(3,Life::default())],phase:0.})));
    f.bind_equine(1,Species::Donkey).unwrap();f.bind_equine(2,Species::Mule).unwrap();
    let mut hand=Some(ItemStack::new(&r,item::ITEM_CHEST,1));f.attach_equine_chest(1,&mut hand,false,&r).unwrap();
    let mut cursor=Some(ItemStack::new(&r,item::ITEM_DIAMOND,63));f.click_equine_cargo(1,0,&mut cursor,false,&r).unwrap();
    let mut src=Some(ItemStack::new(&r,item::ITEM_DIAMOND,5));assert_eq!(f.shift_equine_in(1,&mut src,&r),Ok(5));assert!(src.is_none());
    assert_eq!(f.equine(1).unwrap().slots().unwrap()[0].unwrap().count,64);
    assert_eq!(f.equine(1).unwrap().slots().unwrap()[1].unwrap().count,4);
    let mut player=item::Inventory::new();player.slots.fill(Some(ItemStack::new(&r,item::ITEM_STONE,64)));
    assert_eq!(f.shift_equine_out(1,0,&mut player,&r),Ok(0));assert_eq!(f.equine(1).unwrap().slots().unwrap()[0].unwrap().count,64);
    player.slots[8]=Some(ItemStack::new(&r,item::ITEM_DIAMOND,63));assert_eq!(f.shift_equine_out(1,0,&mut player,&r),Ok(1));
    assert_eq!(player.slots[8].unwrap().count,64);assert_eq!(f.equine(1).unwrap().slots().unwrap()[0].unwrap().count,63);
    player.slots[7]=None;player.slots[35]=None;assert_eq!(f.shift_equine_out(1,0,&mut player,&r),Ok(63));
    assert_eq!(player.slots[7],Some(ItemStack::new(&r,item::ITEM_DIAMOND,63)));assert!(player.slots[35].is_none());
    assert_eq!(f.drop_equine_slot(1,1,false,&r),Ok(Some(ItemStack::new(&r,item::ITEM_DIAMOND,1))));
    assert_eq!(f.drop_equine_slot(1,1,true,&r),Ok(Some(ItemStack::new(&r,item::ITEM_DIAMOND,3))));
    let w=World::new(77);let _=w;
    let a=f.body_for(&rows[0]);let baby=f.body_for(&rows[1]);let normal=f.body_for(&rows[2]);
    assert!((a.max.y-a.min.y-1.5).abs()<1e-5);
    assert!((baby.max.y-baby.min.y-0.8).abs()<1e-5);
    assert!(normal.max.y-normal.min.y>1.5);
    assert_eq!(f.equipment_candidates(a,HorseEquipmentSlot::Armor).count(),0);
    assert_eq!(f.equipment_candidates(normal,HorseEquipmentSlot::Armor).count(),1);
    println!("EQUINE_CONTROLS_OK native_shift=1 partial=1 reverse_order=1 no_loss=1 drop_one_all=1 donkey_adult_height=1 mule_baby_height=1 armor_dispenser_refused=1 ordinary_same=1");
}

#[cfg(feature="qa-equine-cargo-app")]
impl HorseFleet{
    pub(crate) fn set_equine_stage_active(&mut self,on:bool){self.equine_stage=on;}
    pub(crate) fn equine_stage_active(&self)->bool{self.equine_stage}
    pub(crate) fn has_equine_variants(&self)->bool{!self.equine_variants.is_empty()}
}
#[cfg(feature="qa-equine-birth-native")]
impl HorseFleet{
    /// None: rejected mating. Some(None): ordinary horse child.
    /// Some(Some(kind)): distinct native variant; no coat lottery.
    pub(crate) fn equine_child_kind(&self,a:HorseId,b:HorseId)->Option<Option<crate::equine_cargo::Species>>{
        use crate::equine_cargo::Species;
        if a==b||a==0||b==0{return None;}
        let x=self.equine_variants.get(&a).map(|v|v.species());
        let y=self.equine_variants.get(&b).map(|v|v.species());
        match (x,y){
            (None,None)=>Some(None),
            (Some(Species::Donkey),Some(Species::Donkey))=>Some(Some(Species::Donkey)),
            (Some(Species::Donkey),None)|(None,Some(Species::Donkey))=>Some(Some(Species::Mule)),
            _=>None,
        }
    }
}
#[cfg(feature="qa-donkey-natural-site")]
impl HorseFleet{
    pub(crate) fn admit_selected_donkey(&mut self,id:HorseId,pos:Vec3,life:crate::horse_breeding::Record)->bool{
        use crate::equine_cargo::{Species,Variant};
        if id==0||life.id!=id||self.rows.len()>=CAP||self.rows.iter().any(|b|b.id==id)||!vehicle::finite(pos){return false}
        let b=HorseRecord{id,pos,yaw:0.,temper:0,tamed:false,saddled:false,health:life.attributes.health as f32,armor:None};
        if !validate_records(&[b]){return false}
        let candidate=crate::horse_breeding::Archive{records:vec![life],phase:0.};
        if !candidate.valid(&[b]){return false}
        let Ok(v)=Variant::bind(&b,Species::Donkey)else{return false};
        if self.rows.try_reserve(1).is_err(){return false}
        let s=self.native_life.get_or_insert_with(||crate::horse_breeding::Archive{records:Vec::new(),phase:0.});
        if s.records.try_reserve(1).is_err(){if s.records.is_empty(){self.native_life=None;}return false}
        let Ok(index)=s.records.binary_search_by_key(&id,|r|r.id).map_or_else(Ok,|_|Err(()))else{return false};
        self.rows.push(b);s.records.insert(index,life);self.equine_variants.insert(id,v);true
    }
}

#[cfg(all(test,feature="qa-equine-native-riding"))]
#[test]
fn equine_native_riding_attachment_and_clearance_real_fleet(){
    use crate::{equine_cargo::Species,horse_breeding::{Archive,Attributes,Life,Phenotype,Record}};
    let mut w=World::new(7);
    for x in 5..=12{for z in 1..=30{
        w.set_block_quiet(IVec3::new(x,210,z),crate::block::STONE);
        for y in 211..=218{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        w.set_block_quiet(IVec3::new(x,214,z),crate::block::STONE);
    }}
    let make=|kind:Option<Species>,tamed:bool,saddled:bool|{
        let mut f=HorseFleet::new(7);let b=HorseRecord{id:1,pos:Vec3::new(8.5,211.,22.5),yaw:0.,temper:100,tamed,saddled,health:15.,armor:None};
        assert!(f.restore(&[b]));assert!(f.restore_native(Some(Archive{records:vec![Record{id:1,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.5,movement_speed:0.17499999701976776}}],phase:0.})));
        if let Some(k)=kind{f.bind_equine(1,k).unwrap();}f
    };
    let player=Vec3::new(8.5,211.,24.5);
    let mut d=make(Some(Species::Donkey),true,true);
    assert_eq!(d.ride_geometry(1,true).seat,1.1125);assert_eq!(d.ride_geometry(1,true).height,1.5);
    assert!(d.board(&w,1,player));assert!((d.rider_position().unwrap().y-(211.+1.1125)).abs()<1e-5);
    for _ in 0..20{d.tick(&w,RidingInput{forward:1.,..Default::default()},0.05);}
    assert!(d.records()[0].pos.z<19.);assert_eq!(d.records()[0].pos.y,211.);
    assert!(!d.ride_geometry(1,true).blocked(&w,d.records()[0].pos));
    let mut h=make(None,true,true);assert_eq!(h.ride_geometry(1,true).seat,SEAT);assert!(!h.board(&w,1,player));
    let mule=make(Some(Species::Mule),true,true);assert_eq!(mule.ride_geometry(1,true).seat,1.2125);
    for sp in [Species::Skeleton,Species::Zombie]{
        let mut f=make(Some(sp),false,false);assert_eq!(f.ride_geometry(1,true).seat,1.31875);assert!(!f.board(&w,1,player));
        let mut f=make(Some(sp),true,true);
        for x in 5..=12{for z in 1..=30{w.set_block_quiet(IVec3::new(x,214,z),crate::block::AIR);}}
        assert!(f.board(&w,1,player));assert!((f.rider_position().unwrap().y-(211.+1.31875)).abs()<1e-5);
        assert!(f.disembark(&w).is_some());assert!(f.ridden().is_none());
    }
    println!("EQUINE_RIDING_GEOMETRY_OK donkey_source_seat=1 mule_seat=1 undead_seat=1 low_ceiling_actual=1 native_motion=1 ordinary_rider_unchanged=1 wild_undead_refused=1");
}
