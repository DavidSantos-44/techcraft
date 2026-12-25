//! Montagem explícita para QA. Não é chamada pelo gerador do jogo e não
//! escreve em mundos existentes. Os moldes continuam vindo do JAR local.

use std::collections::BTreeMap;

use crate::block::{BlockId, VOID_STONE};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::end_city::{BakedPiece, BannerDescriptor};
use crate::endgame::{outer_islands, EndGatewayPair};
use crate::generation::{final_island_column, generate_final_chunk, generate_final_chunk_without_legacy_rewards};
use crate::math::IVec3;
use crate::shulker::SentryPlacement;

mod persistence;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
pub(crate) mod region_native_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
pub(crate) mod region_cache_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
pub(crate) mod session_java_qa;
#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
mod java_terrain_native_qa;
mod walk;
pub mod ship_progression;
pub use persistence::CityPlanError;

pub(crate) type Catalog = BTreeMap<String, [BakedPiece; 4]>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foundation {
    pub origin: IVec3,
    /// Uma coluna só é adicionada quando precisa chegar ao piso da peça.
    fills: Vec<(IVec3, i32)>,
}

/// Procura solo real para a base sem ocupar o baú provisório nem a
/// chegada/retorno do gateway. Não força apoio através do vazio.
pub fn find_foundation(seed: u64, island: usize, dims: [i32; 2]) -> Option<Foundation> {
    let [sx, sz] = dims;
    if !(1..=16).contains(&sx) || !(1..=16).contains(&sz) { return None; }
    let (cx,cz,top,radius)=*outer_islands(seed).get(island)?;
    let gateway=EndGatewayPair::for_seed(seed);
    let margin=radius+3;
    let (x0,z0)=(cx-margin,cz-margin);
    let span=2*margin+1;
    if sx>span || sz>span { return None; }
    // Todas as origens candidatas sobrepõem as mesmas colunas. Calcula
    // terreno uma vez e só aloca os preenchimentos da origem vencedora.
    let mut heights=Vec::with_capacity((span*span) as usize);
    for z in z0..z0+span {
        for x in x0..x0+span {
            heights.push(final_island_column(seed,x,z,cx,cz,top,radius).map(|(y,_)|y));
        }
    }
    let height=|x,z| heights[((z-z0)*span+x-x0) as usize];
    let mut best=None;
    for z in z0..=z0+span-sz {
        'candidate: for x in x0..=x0+span-sx {
            let near=|nx,nz,pad| (x-pad..x+sx+pad).contains(&nx) && (z-pad..z+sz+pad).contains(&nz);
            if near(cx,cz,2) || near(gateway.outer.x,gateway.outer.z,3)
                || near(gateway.outer_landing.x,gateway.outer_landing.z,4)
            {
                continue;
            }
            let mut min=i32::MAX;
            let mut max=i32::MIN;
            let mut sum=0i64;
            for dz in 0..sz {
                for dx in 0..sx {
                    let Some(y)=height(x+dx,z+dz) else { continue 'candidate; };
                    min=min.min(y);
                    max=max.max(y);
                    if max-min>2 { continue 'candidate; }
                    sum+=i64::from(y);
                }
            }
            let score=(i64::from(sx*sz)*i64::from(max)-sum,
                (x+sx/2-cx).pow(2)+(z+sz/2-cz).pow(2),z,x);
            if best.as_ref().is_none_or(|(old,_)|score<*old) {
                best=Some((score,IVec3::new(x,max+1,z)));
            }
        }
    }
    let (_,origin)=best?;
    let mut fills=Vec::new();
    for dz in 0..sz {
        for dx in 0..sx {
            let (x,z)=(origin.x+dx,origin.z+dz);
            let Some(y)=height(x,z) else { return None; };
            if y+1<origin.y {
                fills.push((IVec3::new(x,y+1,z),origin.y));
            }
        }
    }
    Some(Foundation { origin,fills })
}

#[cfg(test)]
mod foundation_regression {
    use super::*;

    #[test]
    fn fundacao_em_grade_preserva_origem_e_preenchimentos_inteiros() {
        for seed in [0,1,42,20261218,u64::MAX] {
            for island in 0..8 {
                for dims in [[1,1],[4,7],[10,10],[11,5],[16,16]] {
                    assert_eq!(find_foundation(seed,island,dims),find_foundation_reference(seed,island,dims),
                        "seed {seed}, ilha {island}, dimensões {dims:?}");
                }
            }
        }
        assert!(find_foundation(0,8,[10,10]).is_none());
        assert!(find_foundation(0,0,[0,10]).is_none());
    }

    #[test]
    #[ignore = "medição de CPU, não depende do renderizador"]
    fn mede_fundacao_em_grade_sem_alterar_pegada() {
        let sample=|fast| {
            let start=std::time::Instant::now();
            for seed in 17..=48 {
                for island in 0..8 {
                    let r=if fast { find_foundation(seed,island,[10,10]) }
                        else { find_foundation_reference(seed,island,[10,10]) };
                    std::hint::black_box(r);
                }
            }
            start.elapsed().as_secs_f64()*1000.
        };
        let mut old=Vec::new();
        let mut new=Vec::new();
        for i in 0..7 {
            if i%2==0 { old.push(sample(false)); new.push(sample(true)); }
            else { new.push(sample(true)); old.push(sample(false)); }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("256 fundações, mediana de 7 amostras sem GPU: origem {:.3} ms, grade {:.3} ms",old[3],new[3]);
    }
}

#[cfg(test)]
fn find_foundation_reference(seed: u64, island: usize, dims: [i32; 2]) -> Option<Foundation> {
    let [sx, sz] = dims;
    if !(1..=16).contains(&sx) || !(1..=16).contains(&sz) {
        return None;
    }
    let (cx, cz, top, radius) = *outer_islands(seed).get(island)?;
    let gateway = EndGatewayPair::for_seed(seed);
    let margin = radius + 3;
    let mut best = None;
    for z in cz - margin..=cz + margin - sz + 1 {
        for x in cx - margin..=cx + margin - sx + 1 {
            let near = |nx: i32, nz: i32, pad: i32| {
                (x - pad..x + sx + pad).contains(&nx) && (z - pad..z + sz + pad).contains(&nz)
            };
            if near(cx, cz, 2)
                || near(gateway.outer.x, gateway.outer.z, 3)
                || near(gateway.outer_landing.x, gateway.outer_landing.z, 4)
            {
                continue;
            }
            let Some(foot) = probe(seed, (cx, cz, top, radius), x, z, dims) else {
                continue;
            };
            let score = (
                foot.fills
                    .iter()
                    .map(|(p, h)| i64::from(*h) - i64::from(p.y))
                    .sum::<i64>(),
                (x + sx / 2 - cx).pow(2) + (z + sz / 2 - cz).pow(2),
                z,
                x,
            );
            if best.as_ref().is_none_or(|(old, _)| score < *old) {
                best = Some((score, foot));
            }
        }
    }
    best.map(|(_, f)| f)
}

#[cfg(test)]
fn probe(
    seed: u64,
    island: (i32, i32, i32, i32),
    x: i32,
    z: i32,
    [sx, sz]: [i32; 2],
) -> Option<Foundation> {
    let (cx, cz, top, radius) = island;
    let mut heights = Vec::with_capacity((sx * sz) as usize);
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    for dz in 0..sz {
        for dx in 0..sx {
            let wx = x + dx;
            let wz = z + dz;
            let (y, _) = final_island_column(seed, wx, wz, cx, cz, top, radius)?;
            min = min.min(y);
            max = max.max(y);
            if max - min > 2 {
                return None;
            }
            heights.push(IVec3::new(wx, y + 1, wz));
        }
    }
    let origin = IVec3::new(x, max + 1, z);
    Some(Foundation {
        origin,
        fills: heights
            .into_iter()
            .filter(|p| p.y < origin.y)
            .map(|p| (p, origin.y))
            .collect(),
    })
}

#[derive(Clone, Copy)]
struct Instance<'a> {
    piece: &'a BakedPiece,
    turn: usize,
    ship: bool,
    origin: IVec3,
    /// Sobreposição só apaga células vazias se essa peça encerra um piso.
    carve: bool,
}

pub struct QaCity<'a> {
    seed: u64,
    ship_rewards_only: bool,
    foundation: Foundation,
    pieces: Vec<Instance<'a>>,
    /// Edições pequenas e explícitas da bancada (ex.: escada de acesso).
    qa_blocks: Vec<(IVec3, BlockId)>,
    pub entrance: Option<IVec3>,
}


#[derive(Default)]
struct ChunkWork<'a> {
    fills: Vec<(IVec3, i32)>,
    pieces: Vec<Instance<'a>>,
    fixtures: Vec<(IVec3, BlockId)>,
    markers: Vec<(IVec3, &'a str)>,
}

/// Recorte imutável, montado uma vez antes de gerar chunks. Não guarda
/// capítulos do mundo, não lê o JAR no worker e não altera chunks salvos.
pub struct CityChunkIndex<'a> {
    seed: u64,
    ship_rewards_only: bool,
    work: BTreeMap<ChunkPos, ChunkWork<'a>>,
    frame_dependencies: BTreeMap<ChunkPos, Vec<crate::item_frame::ItemFrame>>,
    treasure_markers: BTreeMap<ChunkPos, Vec<IVec3>>,
}

type LocalCell = (i32, i32, i32);
type PreparedWrite = (LocalCell, BlockId);
type BannerKey = (i32, i32, i32);
const MAX_PLAN_BANNERS: usize = 256;

/// Plano possuído, sem referências ao catálogo ou à cena. Pode ser
/// entregue por Arc a um worker de geração depois de preparado.
pub struct EndCityWorkerPlan {
    #[cfg(any(all(test,feature="qa-end-outer-archipelago"),feature="qa-end-java-runtime"))]
    archipelago_qa:bool,
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    java_terrain:Option<std::sync::Arc<java_terrain_native_qa::JavaTerrain>>,
    seed: u64,
    ship_rewards_only: bool,
    writes: BTreeMap<ChunkPos, Box<[PreparedWrite]>>,
    frame_dependencies: BTreeMap<ChunkPos, Vec<crate::item_frame::ItemFrame>>,
    treasure_markers: BTreeMap<ChunkPos, Vec<IVec3>>,
    sentry_dependencies: BTreeMap<ChunkPos, Vec<SentryPlacement>>,
    banners: BTreeMap<BannerKey, BannerDescriptor>,
}

impl EndCityWorkerPlan {
    #[cfg(any(all(test,feature="qa-end-outer-archipelago"),feature="qa-end-java-runtime"))]
    pub(crate) fn archipelago_qa(seed:u64)->Self{
        Self{archipelago_qa:true,#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]java_terrain:None,seed,ship_rewards_only:true,writes:BTreeMap::new(),
            frame_dependencies:BTreeMap::new(),treasure_markers:BTreeMap::new(),
            sentry_dependencies:BTreeMap::new(),banners:BTreeMap::new()}
    }

    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn java_terrain_qa(base:u64)->Self{
        let profile=std::sync::Arc::new(java_terrain_native_qa::JavaTerrain::new(base));
        let mut plan=Self::archipelago_qa(profile.derived_seed());
        plan.java_terrain=Some(profile);plan
    }

    /// Bounded immutable multi-region proof. Distinct plans cannot
    /// overwrite each other's chunks/markers. Old ECP codecs refuse
    /// this QA carrier; no normal runtime or save changes.
    #[cfg(all(test,feature="qa-end-city-region-catalog"))]
    fn combine_archipelago_qa(seed:u64,plans:Vec<Self>)->Option<Self>{
        if plans.is_empty()||plans.len()>8{return None;}
        let mut out=Self::archipelago_qa(seed);
        for p in plans{
            if !p.archipelago_qa||p.seed!=seed||!p.ship_rewards_only||p.java_terrain.is_some(){return None;}
            macro_rules! append_unique {
                ($field:ident)=>{for (k,v) in p.$field{if out.$field.insert(k,v).is_some(){return None;}}};
            }
            append_unique!(writes);
            append_unique!(frame_dependencies);
            append_unique!(treasure_markers);
            append_unique!(sentry_dependencies);
            append_unique!(banners);
        }
        if out.writes.len()>256||out.banners.len()>MAX_PLAN_BANNERS||
            out.frame_dependencies.values().map(Vec::len).sum::<usize>()>crate::item_frame::MAX_LEGACY_FRAMES||
            out.treasure_markers.values().map(Vec::len).sum::<usize>()>crate::ship_treasure::MAX_SHIP_TREASURES||
            out.sentry_dependencies.values().map(Vec::len).sum::<usize>()>crate::shulker::CAP{return None;}
        Some(out)
    }

    pub fn banners(&self) -> impl Iterator<Item = (IVec3, &BannerDescriptor)> + '_ {
        self.banners.iter().map(|(&(x,y,z),v)| (IVec3::new(x,y,z),v))
    }

    /// Only explicitly created, verified ship-first plans disable the placeholders.
    pub fn ship_rewards_only(&self) -> bool { self.ship_rewards_only }

    fn has_supported_ship_rewards(&self) -> bool {
        use crate::block::{is_chest, is_full_cube};
        if self.treasure_markers.values().map(Vec::len).sum::<usize>() != 2 { return false; }
        let frames: std::collections::BTreeSet<_> = self.frame_dependencies.values().flatten()
            .map(|frame| (frame.at.x, frame.at.y, frame.at.z, frame.facing)).collect();
        if frames.len() != 1 { return false; }
        let (x,y,z,facing) = *frames.iter().next().unwrap();
        let frame = crate::item_frame::ItemFrame::legacy(IVec3::new(x,y,z),facing,crate::item_frame::FrameState::Elytra);
        let block = |p: IVec3| {
            let at = ChunkPos::from_world(p.x,p.z);
            let (x,z) = (p.x.rem_euclid(CHUNK_SIZE),p.z.rem_euclid(CHUNK_SIZE));
            self.new_chunk(at).get(x,p.y,z)
        };
        block(frame.at).is_air() && is_full_cube(block(frame.support()))
            && self.treasure_markers.values().flatten().all(|&p| is_chest(block(p + IVec3::new(0,-1,0))))
    }

    pub(crate) fn matches_seed(&self,seed:u64) -> bool { self.seed == seed }
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn java_legacy_markers_fit(&self,world:&crate::world::World)->bool{
        let mut frames=world.item_frames().iter().map(|f|(f.at.x,f.at.y,f.at.z)).collect::<std::collections::BTreeSet<_>>();
        frames.extend(self.frame_dependencies.values().flatten().map(|f|(f.at.x,f.at.y,f.at.z)));
        let mut treasures=world.ship_treasures().iter().map(|r|(r.at.x,r.at.y,r.at.z)).collect::<std::collections::BTreeSet<_>>();
        treasures.extend(self.treasure_markers.values().flatten().map(|p|(p.x,p.y-1,p.z)));
        frames.len()<=crate::item_frame::MAX_LEGACY_FRAMES&&treasures.len()<=crate::ship_treasure::MAX_SHIP_TREASURES
    }


    pub(crate) fn generate_for(profile: Option<&Self>, dimension: crate::dimension::Dimension, seed: u64, at: ChunkPos) -> Chunk {
        match profile {
            Some(plan) if dimension == crate::dimension::Dimension::Final && plan.matches_seed(seed) => plan.new_chunk(at),
            _ => crate::generation::generate_chunk_for(dimension, seed, at),
        }
    }

    #[cfg(feature="qa-end-panorama")]
    pub(crate) fn java_scenic_bounds(&self)->Option<(IVec3,IVec3,usize)>{
        let mut lo=IVec3::new(i32::MAX,i32::MAX,i32::MAX);let mut hi=IVec3::new(i32::MIN,i32::MIN,i32::MIN);let mut count=0;
        for (&cp,rows) in &self.writes{
            let(ox,oz)=cp.origin();
            for &((y,z,x),id) in rows.iter(){
                // Ignore air/carving and natural terrain fill; measure
                // actual structure cells only, including ship and bridge.
                if id.is_air()||id==VOID_STONE{continue;}
                let p=IVec3::new(ox+x,y,oz+z);
                lo=IVec3::new(lo.x.min(p.x),lo.y.min(p.y),lo.z.min(p.z));
                hi=IVec3::new(hi.x.max(p.x),hi.y.max(p.y),hi.z.max(p.z));count+=1;
            }
        }
        (count>0).then_some((lo,hi,count))
    }

    #[cfg(feature="qa-end-panorama")]
    pub(crate) fn java_scenic_chunks(&self)->Vec<ChunkPos>{
        self.writes.iter().filter_map(|(&cp,rows)|rows.iter().any(|&(_,id)|!id.is_air()&&id!=VOID_STONE).then_some(cp)).collect()
    }

    #[cfg(feature="qa-end-java-runtime")]
    pub(crate) fn java_frame_probe(&self)->Option<crate::item_frame::ItemFrame>{self.frame_dependencies.values().flatten().next().copied()}
    pub(crate) fn marker_chunks(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.frame_dependencies.keys().chain(self.treasure_markers.keys()).copied()
    }

    pub(crate) fn has_markers_near(&self, at: ChunkPos) -> bool {
        self.frame_dependencies.contains_key(&at) || self.treasure_markers.contains_key(&at)
    }

    pub(crate) fn install_markers_on_arrival(&self, at: ChunkPos, world: &mut crate::world::World) {
        self.install_frames_on_arrival(at, world);
        if world.dimension == crate::dimension::Dimension::Final
            && self.matches_seed(world.seed) && world.chunk(at).is_some()
        {
            for &marker in self.treasure_markers.get(&at).into_iter().flatten() {
                world.register_ship_treasure(marker);
            }
        }
    }

    fn index_sentry(&mut self, placement: SentryPlacement) {
        if let Some((pos, support)) = placement.cells() {
            let at=ChunkPos::from_world(pos.x,pos.z);
            let anchor=ChunkPos::from_world(support.x,support.z);
            self.sentry_dependencies.entry(at).or_default().push(placement);
            if anchor!=at {
                self.sentry_dependencies.entry(anchor).or_default().push(placement);
            }
        }
    }

    pub(crate) fn sentry_chunks(&self) -> impl Iterator<Item=ChunkPos> + '_ {
        self.sentry_dependencies.keys().copied()
    }

    /// Chamado no jogo ao instalar um chunk ou reabrir um save opt-in.
    /// Não procura um novo apoio: o mesmo marcador sempre usa o plano.
    pub fn install_sentries_on_arrival(&self, at: ChunkPos, world: &crate::world::World,
        end: &mut crate::endgame::EndgameState) -> usize {
        if world.dimension != crate::dimension::Dimension::Final || !self.matches_seed(world.seed)
            || world.chunk(at).is_none() { return 0; }
        self.sentry_dependencies.get(&at).into_iter().flatten()
            .filter(|&&placement|end.shulkers.register_planned(world,placement)).count()
    }

    fn valid_treasure_marker(&self, marker: IVec3, legacy: &[(i32,i32,i32,i32)]) -> bool {
        use crate::ship_treasure::ShipTreasure;
        let at=IVec3::new(marker.x,marker.y.saturating_sub(1),marker.z);
        if !(1..WORLD_HEIGHT).contains(&marker.y) || !(ShipTreasure { at,resolved:false }).valid()
            || legacy.iter().any(|&(x,z,top,_)| at.x==x && at.z==z && (top-2..=top+5).contains(&at.y))
        {
            return false;
        }
        let chunk=ChunkPos::from_world(at.x,at.z);
        let key=(at.y,at.z.rem_euclid(CHUNK_SIZE),at.x.rem_euclid(CHUNK_SIZE));
        self.writes.get(&chunk).is_some_and(|cells| cells.binary_search_by_key(&key,|&(p,_)|p)
            .is_ok_and(|i| crate::block::is_chest(cells[i].1)))
    }

    /// Aceita apenas chunks novos, ainda não instalados no mundo.
    pub fn new_chunk(&self, at: ChunkPos) -> Chunk {
        #[cfg(any(all(test,feature="qa-end-outer-archipelago"),feature="qa-end-java-runtime"))]
        if self.archipelago_qa {
            #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
            let java=self.java_terrain.as_ref().and_then(|profile|profile.generate(at));
            #[cfg(not(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime")))]
            let java:Option<Chunk>=None;
            let mut chunk=java.unwrap_or_else(||{
                // Java profile never substitutes the old approximate archipelago.
                #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
                if self.java_terrain.is_some(){return Chunk::new(at);}
                #[cfg(test)]
                {crate::end_outer_archipelago_qa::generate(self.seed,at).unwrap_or_else(||Chunk::new(at))}
                #[cfg(not(test))]
                {Chunk::new(at)} // only Java runtime profiles can reach this branch
            });
            if let Some(writes)=self.writes.get(&at){
                for &((y,z,x),id) in writes.iter(){chunk.set(x,y,z,id);}
            }
            return chunk;
        }
        let mut chunk = base_chunk(self.seed, at, self.ship_rewards_only);
        let Some(writes) = self.writes.get(&at) else { return chunk; };
        let legacy = legacy_columns(self.seed, &chunk);
        for &((y,z,x),id) in writes.iter() {
            chunk.set(x,y,z,id);
        }
        restore_legacy_columns(&mut chunk, legacy);
        chunk
    }
    pub fn writes_in(&self, at: ChunkPos) -> usize {
        self.writes.get(&at).map_or(0, |edits| edits.len())
    }

    pub fn install_frames_on_arrival(&self, at: ChunkPos, world: &mut crate::world::World) -> usize {
        register_frames_at(self.seed, at, world, self.frame_dependencies.get(&at).map(Vec::as_slice))
    }
}

impl CityChunkIndex<'_> {
    pub fn worker_plan(&self) -> EndCityWorkerPlan {self.worker_plan_inner(false,None)}
    #[cfg(all(test,feature="qa-end-city-region-catalog"))]
    fn archipelago_worker_plan(&self)->EndCityWorkerPlan{self.worker_plan_inner(true,None)}
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    fn java_worker_plan(&self,base:u64)->EndCityWorkerPlan{self.worker_plan_inner(true,Some(base))}
    fn worker_plan_inner(&self,archipelago:bool,java_base:Option<u64>)->EndCityWorkerPlan {
        let _=(archipelago,java_base);
        let legacy_islands=outer_islands(self.seed);
        let legacy:&[(i32,i32,i32,i32)]=if java_base.is_some(){&[]}else{&legacy_islands};
        let mut writes = BTreeMap::new();
        let mut banners = BTreeMap::new();
        for (&at, work) in &self.work {
            let (ox,oz)=at.origin();
            let key=|p: IVec3| (p.y,p.z-oz,p.x-ox);
            // Última edição vence. Cada célula aparece apenas uma vez
            // no plano final, mesmo quando várias peças se sobrepõem.
            let mut cells=BTreeMap::new();
            let mut pending_banners=BTreeMap::new();
            for &(p,top) in &work.fills {
                let (_,z,x)=key(p);
                for y in p.y..top { cells.insert((y,z,x), VOID_STONE); }
            }
            for piece in &work.pieces {
                piece.piece.visit_chunk_cells(at,piece.origin,piece.carve,|x,y,z,id| {
                    cells.insert((y,z,x),id);
                    pending_banners.remove(&(y,z,x));
                });
                if piece.carve {
                    for (offset,_) in &piece.piece.markers {
                        let p=piece.origin+*offset;
                        if ChunkPos::from_world(p.x,p.z)==at {
                            cells.insert(key(p),crate::block::AIR);
                            pending_banners.remove(&key(p));
                        }
                    }
                }
                for (offset, banner) in &piece.piece.banners {
                    let p=piece.origin+*offset;
                    if ChunkPos::from_world(p.x,p.z)==at {
                        pending_banners.insert(key(p),banner);
                    }
                }
            }
            for &(p,id) in &work.fixtures {
                cells.insert(key(p),id);
                pending_banners.remove(&key(p));
            }
            for ((y,z,x), banner) in pending_banners {
                let (x,z)=(ox+x,oz+z);
                if banners.len() == MAX_PLAN_BANNERS { break; }
                if !legacy.iter().any(|&(cx,cz,top,_)| x==cx && z==cz && (top-2..=top+5).contains(&y)) {
                    banners.insert((x,y,z),banner.clone());
                }
            }
            if !cells.is_empty() {
                writes.insert(at,cells.into_iter().collect());
            }
        }
        let mut plan=EndCityWorkerPlan { #[cfg(any(all(test,feature="qa-end-outer-archipelago"),feature="qa-end-java-runtime"))] archipelago_qa:archipelago,#[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]java_terrain:java_base.map(|base|std::sync::Arc::new(java_terrain_native_qa::JavaTerrain::new(base))),seed:self.seed,ship_rewards_only:self.ship_rewards_only,writes,frame_dependencies:self.frame_dependencies.clone(),
            treasure_markers:BTreeMap::new(),sentry_dependencies:BTreeMap::new(),banners };

        // The older ECP profile is ship-only. For archipelago QA,
        // native city towers also have real chest markers.
        #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
        let all_treasures=if archipelago{Some(self.work.iter().filter_map(|(&at,w)|{
            let markers=w.markers.iter().filter_map(|&(p,name)|(name=="Chest").then_some(p)).collect::<Vec<_>>();
            (!markers.is_empty()).then_some((at,markers))
        }).collect::<BTreeMap<_,_>>())}else{None};
        #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
        let treasure_source=all_treasures.as_ref().unwrap_or(&self.treasure_markers);
        #[cfg(not(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime")))]
        let treasure_source=&self.treasure_markers;
        for (&at, markers) in treasure_source {
            let mut valid=markers.iter().copied().filter(|&marker| plan.valid_treasure_marker(marker,legacy))
                .collect::<Vec<_>>();
            valid.sort_unstable_by_key(|p|(p.x,p.y,p.z));
            valid.dedup();
            if !valid.is_empty() { plan.treasure_markers.insert(at,valid); }
        }
        let markers=self.work.values().flat_map(|work|work.markers.iter())
            .filter(|&&(_,name)|name=="Sentry").map(|&(p,_)|(p.x,p.y,p.z))
            .collect::<std::collections::BTreeSet<_>>();
        if !markers.is_empty() {
            // Um cache por preparação, nunca por frame/worker de streaming.
            // Consulta o terreno final mesmo se o apoio for de outro chunk.
            let registry=crate::block::BlockRegistry::new();
            let mut chunks=BTreeMap::new();
            let mut used=BTreeMap::new();
            for (x,y,z) in markers {
                if java_base.is_none()&&used.len()>=crate::shulker::CAP { break; }
                let marker=IVec3::new(x,y,z);
                let chosen=SentryPlacement::resolve(marker,&registry,|p| {
                    let at=ChunkPos::from_world(p.x,p.z);
                    let chunk=chunks.entry(at).or_insert_with(||plan.new_chunk(at));
                    chunk.get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE))
                });
                if let Some(place)=chosen {
                    if let Some((p,_))=place.cells() {
                        used.entry((p.x,p.y,p.z)).or_insert(place);
                    }
                }
            }
            for place in used.into_values() { plan.index_sentry(place); }
        }
        plan
    }

    pub fn chunk(&self, at: ChunkPos) -> Chunk {
        let chunk = base_chunk(self.seed, at, self.ship_rewards_only);
        let Some(work) = self.work.get(&at) else { return chunk; };
        stamp_scene(self.seed, chunk, &work.fills, &work.pieces, &work.fixtures)
    }

    /// Chamado somente depois de inserir um chunk da geração da cidade.
    /// Se moldura e apoio caem em chunks distintos, o segundo chunk
    /// tenta registrar de novo, sem duplicar nem repor élitros retirados.
    pub fn install_frames_on_arrival(&self, at: ChunkPos, world: &mut crate::world::World) -> usize {
        register_frames_at(self.seed, at, world, self.frame_dependencies.get(&at).map(Vec::as_slice))
    }

    pub fn markers_in(&self, at: ChunkPos) -> &[(IVec3, &str)] {
        self.work.get(&at).map_or(&[], |work| work.markers.as_slice())
    }
}

fn register_frames_at(
    seed:u64, at:ChunkPos, world:&mut crate::world::World,
    frames:Option<&[crate::item_frame::ItemFrame]>,
) -> usize {
    if world.dimension != crate::dimension::Dimension::Final
        || world.seed != seed || world.chunk(at).is_none()
    {
        return 0;
    }
    frames.into_iter().flatten().filter(|&&frame|world.register_ship_frame(frame)).count()
}

impl<'a> QaCity<'a> {
    pub fn new(seed: u64, foundation: Foundation) -> Self {
        Self {
            seed,
            ship_rewards_only:false,
            foundation,
            pieces: Vec::new(),
            qa_blocks: Vec::new(),
            entrance: None,
        }
    }

    /// Apenas antes de preparar um cenário novo; nunca migra um save.
    pub fn use_ship_rewards_only(&mut self) {
        self.ship_rewards_only = true;
    }

    /// Usa peças pré-compiladas. Conjunto e ordem fixos para cada QA.
    pub fn add(
        &mut self,
        catalog: &'a Catalog,
        name: &str,
        turn: usize,
        origin: IVec3,
        carve: bool,
    ) -> bool {
        let Some(piece) = catalog.get(name).and_then(|p| p.get(turn)) else {
            return false;
        };
        let [sx, sy, sz] = piece.dimensions();
        if origin.y < 0
            || origin.x.checked_add(sx - 1).is_none()
            || origin.z.checked_add(sz - 1).is_none()
            || origin
                .y
                .checked_add(sy)
                .is_none_or(|y| y > WORLD_HEIGHT)
        {
            return false;
        }
        self.pieces.push(Instance {
            piece,
            turn,
            ship: name == "ship",
            origin,
            carve,
        });
        true
    }

    /// Só para caminhos de QA. O navio original pode ficar separado pela borda.
    pub fn add_fixture_block(&mut self, pos: IVec3, block: BlockId) {
        if (0..WORLD_HEIGHT).contains(&pos.y) {
            self.qa_blocks.push((pos, block));
        }
    }

    /// Depois de inserir os chunks de QA, instancia a entidade de parede
    /// do navio. Não refaz moldura cujo estado já está no mundo.
    pub fn install_ship_frames(&self, world: &mut crate::world::World) -> usize {
        let mut n = 0;
        for i in &self.pieces {
            for (pos, name) in &i.piece.markers {
                if name == "Elytra"
                    && world.register_ship_frame(crate::item_frame::ItemFrame::from_ship_marker(
                        i.origin + *pos,
                        i.turn,
                    ))
                {
                    n += 1;
                }
            }
        }
        n
    }

    pub fn install_ship_treasures(&self, world: &mut crate::world::World) -> usize {
        let mut n = 0;
        for i in self.pieces.iter().filter(|i| i.ship) {
            for (pos, name) in &i.piece.markers {
                if name == "Chest" && world.register_ship_treasure(i.origin + *pos) {
                    n += 1;
                }
            }
        }
        n
    }

    pub fn install_shulker_sentries(
        &self,
        world: &crate::world::World,
    ) -> crate::shulker::Sentries {
        let mut sentries = crate::shulker::Sentries::default();
        self.register_shulker_sentries(world, &mut sentries);
        sentries
    }

    /// Recarregar um cenário não revive marcas resolvidas.
    pub fn register_shulker_sentries(
        &self,
        world: &crate::world::World,
        sentries: &mut crate::shulker::Sentries,
    ) {
        for (at, name) in self.markers() {
            if name == "Sentry" {
                sentries.register(world, at);
            }
        }
    }

    pub fn markers(&self) -> Vec<(IVec3, &str)> {
        self.pieces
            .iter()
            .flat_map(|instance| {
                instance
                    .piece
                    .markers
                    .iter()
                    .map(|(pos, name)| (instance.origin + *pos, name.as_str()))
            })
            .collect()
    }

    pub fn chunk_index(&self) -> CityChunkIndex<'a> {
        let mut work = BTreeMap::<_, ChunkWork<'a>>::new();
        let mut frame_dependencies = BTreeMap::<_, Vec<_>>::new();
        let mut treasure_markers = BTreeMap::<_, Vec<_>>::new();
        let owner = |p: IVec3| ChunkPos::from_world(p.x, p.z);
        for &fill in &self.foundation.fills {
            work.entry(owner(fill.0)).or_default().fills.push(fill);
        }
        for &piece in &self.pieces {
            let [sx, _, sz] = piece.piece.dimensions();
            let first = owner(piece.origin);
            let last = owner(piece.origin + IVec3::new(sx - 1, 0, sz - 1));
            for z in first.z..=last.z {
                for x in first.x..=last.x {
                    work.entry(ChunkPos::new(x,z)).or_default().pieces.push(piece);
                }
            }
            for (offset, name) in &piece.piece.markers {
                let p = piece.origin + *offset;
                let at = owner(p);
                work.entry(at).or_default().markers.push((p, name.as_str()));
                if piece.ship && name == "Chest" {
                    treasure_markers.entry(at).or_default().push(p);
                }
                if name == "Elytra" {
                    let frame = crate::item_frame::ItemFrame::from_ship_marker(p, piece.turn);
                    if frame.valid() {
                        frame_dependencies.entry(at).or_default().push(frame);
                        let requires = owner(frame.support());
                        if at != requires {
                            frame_dependencies.entry(requires).or_default().push(frame);
                        }
                    }
                }
            }
        }
        for &fixture in &self.qa_blocks {
            work.entry(owner(fixture.0)).or_default().fixtures.push(fixture);
        }
        CityChunkIndex { seed: self.seed, ship_rewards_only:self.ship_rewards_only, work, frame_dependencies, treasure_markers }
    }

    pub fn chunk(&self, at: ChunkPos) -> Chunk {
        stamp_scene(self.seed, base_chunk(self.seed, at, self.ship_rewards_only),
            &self.foundation.fills, &self.pieces, &self.qa_blocks)
    }
}

fn base_chunk(seed:u64, at:ChunkPos, ship_rewards_only:bool) -> Chunk {
    if ship_rewards_only { generate_final_chunk_without_legacy_rewards(seed,at) }
    else { generate_final_chunk(seed,at) }
}

fn stamp_scene(
    seed: u64,
    mut chunk: Chunk,
    fills: &[(IVec3, i32)],
    pieces: &[Instance<'_>],
    fixtures: &[(IVec3, BlockId)],
) -> Chunk {
    let (ox, oz) = chunk.pos.origin();
    let local = |wx, wz| {
        let (x, z) = (i64::from(wx) - i64::from(ox), i64::from(wz) - i64::from(oz));
        (0..i64::from(CHUNK_SIZE))
            .contains(&x)
            .then_some(())
            .filter(|_| (0..i64::from(CHUNK_SIZE)).contains(&z))
            .map(|_| (x as i32, z as i32))
    };
    let legacy = legacy_columns(seed, &chunk);
    for &(p, top) in fills {
        if let Some((x, z)) = local(p.x, p.z) {
            for y in p.y..top {
                chunk.set(x, y, z, VOID_STONE);
            }
        }
    }
    for instance in pieces {
        instance
            .piece
            .stamp_chunk(&mut chunk, instance.origin, instance.carve);
        if instance.carve {
            // O marcador não vira bloco; limpa somente a célula da
            // bancada que será reservada para a entidade/decorador.
            for (offset, _) in &instance.piece.markers {
                let at = instance.origin + *offset;
                if let Some((x, z)) = local(at.x, at.z) {
                    chunk.set(x, at.y, z, crate::block::AIR);
                }
            }
        }
    }
    for &(p, id) in fixtures {
        if let Some((x, z)) = local(p.x, p.z) {
            chunk.set(x, p.y, z, id);
        }
    }
    restore_legacy_columns(&mut chunk, legacy);
    chunk
}

type LegacyColumn = (i32, i32, [(i32, BlockId); 8]);

fn legacy_columns(seed:u64, chunk:&Chunk) -> Vec<LegacyColumn> {
    let (ox,oz)=chunk.pos.origin();
    outer_islands(seed)
        .into_iter()
        .filter_map(|(cx, cz, top, _)| {
            let x = i64::from(cx)-i64::from(ox);
            let z = i64::from(cz)-i64::from(oz);
            if !(0..i64::from(CHUNK_SIZE)).contains(&x)
                || !(0..i64::from(CHUNK_SIZE)).contains(&z) { return None; }
            let (x,z)=(x as i32,z as i32);
            (chunk.get(x, top + 3, z) == crate::block::CHEST).then(|| {
                let column = std::array::from_fn(|i| {
                    let y=top-2+i as i32;
                    (y,chunk.get(x,y,z))
                });
                (x, z, column)
            })
        })
        .collect()
}

fn restore_legacy_columns(chunk:&mut Chunk, legacy:Vec<LegacyColumn>) {
    for (x,z,column) in legacy {
        for (y,id) in column { chunk.set(x,y,z,id); }
    }
}

/// Monta um recorte fixo com as peças reais da instalação. A ponte
/// alcança a popa neste cenário de ensaio; não é geração vanilla em série.
pub fn qa_layout(seed: u64, catalog: &Catalog) -> Result<QaCity<'_>, String> {
    let (foundation, turn) = outer_islands(seed)
        .into_iter()
        .enumerate()
        .find_map(|(i, (cx, cz, _, _))| {
            let foot = find_foundation(seed, i, [10, 10])?;
            let turn = dock_facing(&foot, cx, cz);
            Some((foot, turn))
        })
        .ok_or("nenhuma ilha tem base inteiramente sustentada")?;
    qa_layout_at(seed, catalog, foundation, turn)
}

fn dock_facing(foot: &Foundation, cx: i32, cz: i32) -> usize {
    let dx = foot.origin.x + 5 - cx;
    let dz = foot.origin.z + 5 - cz;
    if dx.abs() > dz.abs() {
        if dx > 0 { 3 } else { 1 }
    } else if dz >= 0 { 0 } else { 2 }
}

/// Modo de ensaio explícito: as oito ilhas atuais são ranqueadas pela
/// seed. Nenhum catálogo, sorteio ou nova alocação entra no streaming:
/// a escolha vira o mesmo plano resolvido que já usamos nos saves QA.
pub fn seeded_qa_layout(seed: u64, catalog: &Catalog) -> Result<QaCity<'_>, String> {
    prepare_seeded_qa_layout(seed, catalog, Ok)
}

/// Testa cada ilha válida uma vez. Retorna a preparação vencedora
/// diretamente ao chamador, sem gerar aquela ilha de novo.
pub fn prepare_seeded_qa_layout<'a, T>(
    seed: u64, catalog: &'a Catalog, mut prepare: impl FnMut(QaCity<'a>) -> Result<T, String>,
) -> Result<T, String> {
    let islands = outer_islands(seed);
    let gateway = EndGatewayPair::for_seed(seed);
    let mut order = std::array::from_fn::<_, 8, _>(|i| i);
    order.sort_unstable_by_key(|&index| {
        let mix = seed ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mix = (mix ^ (mix >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mix = (mix ^ (mix >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (mix ^ (mix >> 31), index)
    });
    let mut failures = 0;
    let mut last_error = None;
    for island in order {
        let Some(foundation) = find_foundation(seed, island, [10, 10]) else { continue; };
        let (cx, cz, _, _) = islands[island];
        // Testa no máximo um cais orientado para fora por ilha. Não
        // tenta encaixar uma ponte para dentro da rocha.
        let turn = dock_facing(&foundation, cx, cz);
        let scene = qa_layout_at(seed, catalog, foundation, turn)?;
        if clears_seeded_qa_reservations(&scene, &islands, gateway) {
            match prepare(scene) {
                Ok(ready) => return Ok(ready),
                Err(error) => { failures += 1; last_error = Some(error); }
            }
        }
    }
    match last_error {
        Some(error) => Err(format!("nenhum dos {failures} cenários passou na validação; último: {error}")),
        None => Err("nenhuma das oito ilhas pode receber cidade sem ocupar baús ou passagens".into()),
    }
}

fn clears_seeded_qa_reservations(
    scene: &QaCity<'_>, islands: &[(i32, i32, i32, i32); 8], gateway: EndGatewayPair,
) -> bool {
    let reserved = |origin: IVec3, [dx, dy, dz]: [i32; 3]| {
        let overlaps = |min: IVec3, max: IVec3| {
            origin.x <= max.x && origin.x + dx > min.x
                && origin.y <= max.y && origin.y + dy > min.y
                && origin.z <= max.z && origin.z + dz > min.z
        };
        islands.iter().any(|&(x, z, y, _)| {
            overlaps(IVec3::new(x-1, y-2, z-1), IVec3::new(x+1, y+5, z+1))
        }) || [gateway.inner, gateway.outer, gateway.inner_landing, gateway.outer_landing]
            .into_iter().any(|p| {
                overlaps(p + IVec3::new(-3, -4, -3), p + IVec3::new(3, 4, 3))
            })
    };
    scene.pieces.iter().all(|p| !reserved(p.origin, p.piece.dimensions()))
        && scene.foundation.fills.iter().all(|&(p, y)| !reserved(p, [1, y-p.y, 1]))
        && scene.qa_blocks.iter().all(|&(p, _)| !reserved(p, [1, 1, 1]))
}

fn qa_layout_at<'a>(
    seed: u64, catalog: &'a Catalog, foundation: Foundation, turn: usize,
) -> Result<QaCity<'a>, String> {
    let root = foundation.origin;
    let rot = |mut x: i32, mut z: i32| {
        for _ in 0..turn {
            (x, z) = (9 - z, x);
        }
        (x, z)
    };
    let mut scene = QaCity::new(seed, foundation);
    let (x, z) = rot(4, 6);
    scene.entrance = Some(root + IVec3::new(x, 1, z));
    // Origem global do canto mínimo depois de girar toda a montagem.
    for (piece, local, initial_turn, carve) in [
        ("base_floor", [0, 0, 0], 0, true),
        ("base_roof", [-1, 4, -1], 0, true),
        ("tower_base", [1, 1, 0], 0, true),
        ("tower_top", [0, 8, -1], 0, true),
        ("bridge_piece", [2, -1, 10], 0, true),
        ("bridge_piece", [2, -1, 14], 0, true),
        ("bridge_piece", [2, -1, 18], 0, true),
        ("bridge_piece", [2, -1, 22], 0, true),
        ("bridge_piece", [2, -1, 26], 0, true),
        ("bridge_piece", [2, -1, 30], 0, true),
        ("ship", [-2, -9, 34], 2, true),
    ] {
        let size = catalog
            .get(piece)
            .and_then(|variants| variants.get(initial_turn))
            .ok_or_else(|| format!("peça {piece} ausente"))?
            .dimensions();
        let [x, y, z] = local;
        let (a, b) = rot(x, z);
        let (c, d) = rot(x + size[0] - 1, z + size[2] - 1);
        let origin = root + IVec3::new(a.min(c), y, b.min(d));
        if !scene.add(catalog, piece, (initial_turn + turn) % 4, origin, carve) {
            return Err(format!("peça {piece} fora do mundo QA"));
        }
    }
    for x in [4, 5] {
        let (x, z) = rot(x, 9);
        scene.add_fixture_block(root + IVec3::new(x, 0, z), crate::block::PURPUR_BLOCK);
    }
    Ok(scene)
}

impl QaCity<'_> {
    pub fn foundation(&self) -> &Foundation {
        &self.foundation
    }

    /// Enumera a caixa mínima em chunks, inclui a margem de navegação
    /// para a borda do porto. Nunca gera o resto do End inteiro.
    pub fn chunks(&self) -> Vec<Chunk> {
        self.chunks_from_index(&self.chunk_index())
    }

    /// A validação recebe a mesma geometria que o plano de streaming.
    pub fn prepared_geometry(&self) -> (EndCityWorkerPlan, Vec<Chunk>) {
        let index = self.chunk_index();
        (index.worker_plan(), self.chunks_from_index(&index))
    }

    fn chunks_from_index(&self, index: &CityChunkIndex<'_>) -> Vec<Chunk> {
        let origin = self.foundation.origin;
        let mut x0 = origin.x;
        let mut z0 = origin.z;
        let mut x1 = origin.x + 9;
        let mut z1 = origin.z + 9;
        for instance in &self.pieces {
            let [sx, _, sz] = instance.piece.dimensions();
            x0 = x0.min(instance.origin.x);
            z0 = z0.min(instance.origin.z);
            x1 = x1.max(instance.origin.x + sx - 1);
            z1 = z1.max(instance.origin.z + sz - 1);
        }
        let min = ChunkPos::from_world(x0.saturating_sub(2), z0.saturating_sub(2));
        let max = ChunkPos::from_world(x1.saturating_add(2), z1.saturating_add(2));
        let mut rows = Vec::new();
        for cz in min.z..=max.z {
            for cx in min.x..=max.x {
                rows.push(index.chunk(ChunkPos::new(cx, cz)));
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rua_do_end_escolhe_solo_em_varias_seeds_sem_usar_portal_e_bau() {
        for seed in 0..32 {
            let p = EndGatewayPair::for_seed(seed);
            let mut accepted = 0;
            for (i, (x, z, top, radius)) in outer_islands(seed).into_iter().enumerate() {
                let Some(f) = find_foundation(seed, i, [10, 10]) else {
                    continue;
                };
                assert_eq!(f, find_foundation(seed, i, [10, 10]).unwrap());
                accepted += 1;
                for dz in 0..10 {
                    for dx in 0..10 {
                        let wx = f.origin.x + dx;
                        let wz = f.origin.z + dz;
                        assert!((wx, wz) != (x, z) && (wx, wz) != (p.outer.x, p.outer.z));
                        let y = final_island_column(seed, wx, wz, x, z, top, radius)
                            .unwrap()
                            .0;
                        assert!((1..=3).contains(&(f.origin.y - y)));
                    }
                }
            }
            assert!(accepted > 0, "seed {seed}: sem local");
        }
    }

    #[test]
    fn estandartes_cruzam_costura_e_reabrem_perfil_sem_catalogo() {
        use crate::end_city::BannerOrientation;
        use crate::vanilla_structure::{BannerLayer,BannerLayers,Template,TemplateCell,TemplateState};
        use crate::dimension::Dimension;
        let base_seed=42;
        let seed=Dimension::Final.seed_for(base_seed);
        let states=[
            ("minecraft:magenta_wall_banner","facing","north"),
            ("minecraft:blue_banner","rotation","14"),
        ];
        let layered=BannerLayers::Layers(Box::new([BannerLayer::Modern {
            pattern:"minecraft:stripe_top".into(),color:"white".into(),
        }]));
        let template=Template {
            size:[1,1,2],
            palette:states.into_iter().map(|(name,k,v)|TemplateState {
                name:name.into(),properties:BTreeMap::from([(k.into(),v.into())]),
            }).collect(),
            cells:vec![TemplateCell {pos:[0,0,0],state:0,marker:None},
                TemplateCell {pos:[0,0,1],state:1,marker:None}],
            entities:vec![],
            banners:BTreeMap::from([([0,0,0],layered.clone()),([0,0,1],BannerLayers::Missing)]),
        };
        let turned=template.rotated_clockwise();
        let catalog=BTreeMap::from([("banners".into(),std::array::from_fn(|_|BakedPiece::compile(&turned).unwrap()))]);
        let anchor=IVec3::new(-1,200,-17);
        let mut scene=QaCity::new(seed,Foundation {origin:anchor,fills:vec![]});
        assert!(scene.add(&catalog,"banners",0,anchor,true));
        let first=scene.chunk_index().worker_plan();
        let banners=first.banners().collect::<Vec<_>>();
        assert_eq!(banners.len(),2);
        assert_eq!(banners[0].0,anchor);
        assert_eq!(banners[0].1.orientation,BannerOrientation::Standing(2));
        assert_eq!(banners[0].1.layers,BannerLayers::Missing);
        assert_eq!(banners[1].0,anchor+IVec3::new(1,0,0));
        assert_eq!(banners[1].1.orientation,BannerOrientation::East);
        assert_eq!(banners[1].1.layers,layered);
        let bytes=first.to_persisted_bytes().unwrap();
        assert_eq!(&bytes[..4],b"ECP4");
        let base=std::env::temp_dir().join(format!("techcraft-banner-plan-{}",std::process::id()));
        let save=crate::save::world_to_bytes(&crate::world::World::new_dimension(base_seed,Dimension::Overworld));
        let profile=crate::save::end_city_profile::CityProfile::create_new(&base,&save,first).unwrap();
        drop(profile);
        let (profile,_)=crate::save::end_city_profile::CityProfile::open(&base).unwrap();
        assert_eq!(profile.plan().to_persisted_bytes().unwrap(),bytes);
        for at in [ChunkPos::new(-1,-2),ChunkPos::new(0,-2)] {
            assert_eq!(profile.plan().new_chunk(at).blocks(),scene.chunk(at).blocks());
        }
        std::fs::remove_dir_all(base).unwrap();
        scene.add_fixture_block(anchor+IVec3::new(1,0,0),crate::block::STONE);
        let overlaid=scene.chunk_index().worker_plan();
        assert_eq!(overlaid.banners().map(|(p,_)|p).collect::<Vec<_>>(),vec![anchor]);
    }

    #[test]
    fn indice_preserva_ordem_de_sobreposicao_em_chunk_negativo() {
        use crate::block::{AIR, PURPUR_BLOCK, STONE};
        use crate::vanilla_structure::{Template, TemplateCell, TemplateState};
        let bake = |name: &str| std::array::from_fn(|_| {
            BakedPiece::compile(&Template {
                size: [2,1,1],
                palette: vec![TemplateState { name: name.into(), properties: Default::default() }],
                cells: vec![TemplateCell { pos:[0,0,0], state:0, marker:None },
                    TemplateCell { pos:[1,0,0], state:0, marker:None }],
                banners: std::collections::BTreeMap::new(),
                entities: vec![],
            }).unwrap()
        });
        let catalog = BTreeMap::from([
            ("floor".to_owned(), bake("minecraft:purpur_block")),
            ("clear".to_owned(), bake("minecraft:air")),
        ]);
        let anchor = IVec3::new(-1,200,-17);
        let mut qa = QaCity::new(12, Foundation { origin:anchor, fills:vec![] });
        assert!(qa.add(&catalog, "floor", 0, anchor, true));
        assert!(qa.add(&catalog, "clear", 0, anchor, false));
        assert!(qa.add(&catalog, "clear", 0, anchor, true));
        assert!(qa.add(&catalog, "floor", 0, anchor + IVec3::new(0,0,1), true));
        assert!(qa.add(&catalog, "clear", 0, anchor + IVec3::new(0,0,1), false));
        let fixture = anchor + IVec3::new(1,0,0);
        qa.add_fixture_block(fixture, STONE);
        assert!(!qa.add(&catalog,"floor",0,IVec3::new(i32::MAX,200,0),true));
        let index = qa.chunk_index();
        assert_eq!(index.work.len(),4); // cruza duas fronteiras, inclusive −1 → 0
        let prepared=std::sync::Arc::new(index.worker_plan());
        let prepared_on_worker=std::sync::Arc::clone(&prepared);
        let worker_chunk=std::thread::spawn(move || {
            prepared_on_worker.new_chunk(ChunkPos::from_world(anchor.x,anchor.z))
        }).join().unwrap();
        assert_eq!(worker_chunk.blocks(), qa.chunk(worker_chunk.pos).blocks());
        for p in [anchor, fixture, anchor + IVec3::new(0,0,1), fixture + IVec3::new(0,0,1)] {
            let owner = ChunkPos::from_world(p.x,p.z);
            assert_eq!(index.chunk(owner).blocks(), qa.chunk(owner).blocks());
            assert_eq!(prepared.new_chunk(owner).blocks(), qa.chunk(owner).blocks());
            assert_eq!(prepared.writes_in(owner),1);
        }
        for (p, expected) in [(anchor,AIR),(fixture,STONE),(anchor + IVec3::new(0,0,1),PURPUR_BLOCK)] {
            let c = index.chunk(ChunkPos::from_world(p.x,p.z));
            assert_eq!(c.get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE)),expected);
        }
    }

    #[test]
    fn pool_qa_aplica_so_ao_end_da_seed_certa_e_pool_normal_nao_aplica() {
        use crate::dimension::Dimension;
        use crate::jobs::GenerationPool;
        use std::sync::Arc;
        use std::time::{Duration, Instant};
        let seed=48;
        let p=IVec3::new(-1,200,-17);
        let at=ChunkPos::from_world(p.x,p.z);
        let mut scene=QaCity::new(seed,Foundation { origin:p,fills:vec![] });
        scene.add_fixture_block(p,crate::block::PURPUR_BLOCK);
        let mut base=GenerationPool::new(1);
        let mut qa=GenerationPool::with_end_city_preview(2,Arc::new(scene.chunk_index().worker_plan()));
        let result=|pool:&mut GenerationPool| {
            let deadline=Instant::now()+Duration::from_secs(5);
            loop {
                if let Some(r)=pool.try_recv() { return r; }
                assert!(Instant::now()<deadline,"worker não devolveu o chunk");
                std::thread::yield_now();
            }
        };
        base.submit_dimension(Dimension::Final,seed,at);
        let (d,id,chunk)=result(&mut base);
        assert_eq!((d,id),(Dimension::Final,seed));
        assert_eq!(chunk.blocks(),generate_final_chunk(seed,at).blocks());
        for (dim,id,enabled) in [(Dimension::Final,seed,true),(Dimension::Final,seed+1,false),
            (Dimension::Infernal,seed,false),(Dimension::Overworld,seed,false)]
        {
            qa.submit_dimension(dim,id,at);
            let (out_dim,out_seed,c)=result(&mut qa);
            assert_eq!((out_dim,out_seed),(dim,id));
            if enabled {
                assert_eq!(c.get(15,200,15),crate::block::PURPUR_BLOCK);
                assert_eq!(c.blocks(),scene.chunk(at).blocks());
            } else {
                assert_eq!(c.blocks(),crate::generation::generate_chunk_for(dim,id,at).blocks());
            }
        }
        assert_eq!(qa.in_flight(),0);
    }

    #[test]
    fn acesso_sincrono_e_streaming_misturam_ordens_sem_repor_elitros_ou_bloco_editado() {
        use crate::block::{AIR, PURPUR_BLOCK, STONE};
        use crate::dimension::Dimension;
        use crate::item_frame::{FrameState, ItemFrame};
        use crate::jobs::GenerationPool;
        use crate::world::World;
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        let base_seed=24;
        let seed=Dimension::Final.seed_for(base_seed);
        let marker=IVec3::new(0,200,-1);
        let frame=ItemFrame::from_ship_marker(marker,3);
        let support=frame.support();
        let owner=ChunkPos::from_world(marker.x,marker.z);
        let dependency=ChunkPos::from_world(support.x,support.z);
        assert_ne!(owner,dependency);
        let mut scene=QaCity::new(seed, Foundation { origin:marker, fills:vec![] });
        scene.add_fixture_block(marker,AIR);
        scene.add_fixture_block(support,PURPUR_BLOCK);
        let mut plan=scene.chunk_index().worker_plan();
        plan.frame_dependencies.insert(owner,vec![frame]);
        plan.frame_dependencies.insert(dependency,vec![frame]);
        let plan=Arc::new(plan);
        let mut pool=GenerationPool::with_end_city_preview(2,Arc::clone(&plan));
        let mut load_async=|at| {
            pool.submit_dimension(Dimension::Final,seed,at);
            let deadline=Instant::now()+Duration::from_secs(5);
            loop {
                if let Some((dim,result_seed,chunk))=pool.try_recv() {
                    assert_eq!((dim,result_seed,chunk.pos),(Dimension::Final,seed,at));
                    return chunk;
                }
                assert!(Instant::now()<deadline,"worker não devolveu o chunk");
                std::thread::yield_now();
            }
        };

        for (sync,background) in [(owner,dependency),(dependency,owner)] {
            let mut world=World::new_dimension(base_seed,Dimension::Final);
            assert!(world.bind_end_city_plan(Arc::clone(&plan)));
            let chunk=world.ensure_chunk(sync);
            assert_eq!(chunk.blocks(),plan.new_chunk(sync).blocks());
            assert!(world.item_frames().is_empty());
            assert!(world.insert_generated_chunk(load_async(background)));
            assert_eq!(world.item_frames(),&[frame]);
            assert_eq!(world.get_block(support),PURPUR_BLOCK);
            assert!(world.take_frame_elytra(marker));

            let edit=marker+IVec3::new(1,0,0);
            world.set_block_quiet(edit,STONE);
            for at in [owner,dependency] {
                assert!(!world.insert_generated_chunk(load_async(at)));
            }
            assert_eq!(world.get_block(edit),STONE);
            assert_eq!(world.item_frames()[0].state,FrameState::Empty);
        }

        let mut legacy=World::new_dimension(base_seed,Dimension::Final);
        legacy.ensure_chunk(owner);
        assert!(!legacy.bind_end_city_plan(Arc::clone(&plan)));
        assert_eq!(legacy.ensure_chunk(dependency).blocks(),generate_final_chunk(seed,dependency).blocks());
        let mut overworld=World::new(base_seed);
        assert!(!overworld.bind_end_city_plan(Arc::clone(&plan)));
        let mut other=World::new_dimension(base_seed+1,Dimension::Final);
        assert!(!other.bind_end_city_plan(Arc::clone(&plan)));
    }

    #[test]
    fn sentinela_usa_apoio_planejado_na_fronteira_e_nao_revive_apos_reabrir() {
        use crate::block::{AIR, PURPUR_BLOCK};
        use crate::dimension::Dimension;
        use crate::endgame::EndgameState;
        use crate::save::{game_from_bytes, game_to_bytes_dimensions, SaveExtras, SAVE_VERSION_SHULKER};
        use crate::vanilla_structure::{Template, TemplateCell, TemplateState};
        use crate::world::World;
        use std::{collections::HashMap, sync::Arc};

        let base_seed=19;
        let seed=Dimension::Final.seed_for(base_seed);
        let marker=IVec3::new(0,200,-1);
        let left=marker+IVec3::new(-1,0,0);
        let right=marker+IVec3::new(1,0,0);
        let chunk=|p:IVec3|ChunkPos::from_world(p.x,p.z);
        let (owner,anchor)=(chunk(marker),chunk(left));
        assert_ne!(owner,anchor);
        assert_eq!(owner,chunk(right));
        let template=Template {
            size:[1,1,1],
            palette:vec![TemplateState {name:"minecraft:structure_block".into(),
                properties:[("mode".into(),"data".into())].into()}],
            cells:vec![TemplateCell {pos:[0,0,0],state:0,marker:Some("Sentry".into())}],
            banners: std::collections::BTreeMap::new(),
            entities:vec![],
        };
        let catalog=BTreeMap::from([("tower".into(),std::array::from_fn(|_|BakedPiece::compile(&template).unwrap()))]);
        let mut city=QaCity::new(seed,Foundation {origin:marker,fills:vec![]});
        assert!(city.add(&catalog,"tower",0,marker,true));
        city.add_fixture_block(left,PURPUR_BLOCK);
        city.add_fixture_block(right,PURPUR_BLOCK);
        for d in [IVec3::new(0,1,0),IVec3::new(0,-1,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)] {
            city.add_fixture_block(marker+d,AIR);
        }
        let bytes=city.chunk_index().worker_plan().to_persisted_bytes().unwrap();
        assert_eq!(&bytes[..4],b"ECP3");
        let plan=Arc::new(EndCityWorkerPlan::from_persisted_bytes(&bytes,seed).unwrap());
        assert_eq!(plan.to_persisted_bytes().unwrap(),bytes);
        assert_eq!(plan.sentry_dependencies[&owner][0].cells(),Some((marker,left)));
        for order in [[owner,anchor],[anchor,owner]] {
            let mut world=World::new_dimension(base_seed,Dimension::Final);
            let mut end=EndgameState::default();
            assert!(world.bind_end_city_plan(Arc::clone(&plan)));
            world.ensure_chunk(order[0]);
            assert_eq!(plan.install_sentries_on_arrival(order[0],&world,&mut end),0);
            world.ensure_chunk(order[1]);
            assert_eq!(plan.install_sentries_on_arrival(order[1],&world,&mut end),1);
            assert_eq!(end.shulkers.guards[0].pos+end.shulkers.guards[0].attached,left);
            end.shulkers.guards[0].health=0.;
            let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
            let extras=SaveExtras { furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
                tech:None,village:None,endgame:Some(&end),structures:None,brewing:None,wither:None,beacons:None };
            let bytes=game_to_bytes_dimensions(base_seed,&world,None,&extras,&[]);
            let mut game=game_from_bytes(&bytes).unwrap();
            assert_eq!(game.versao,SAVE_VERSION_SHULKER);
            assert!(game.world.bind_end_city_plan(Arc::clone(&plan)));
            for at in order {
                game.world.ensure_chunk(at);
                assert_eq!(plan.install_sentries_on_arrival(at,&game.world,&mut game.endgame),0);
            }
            assert_eq!(game.endgame.shulkers.guards.len(),1);
            assert_eq!(game.endgame.shulkers.guards[0].health,0.);
        }
        let mut edited=World::new_dimension(base_seed,Dimension::Final);
        assert!(edited.bind_end_city_plan(Arc::clone(&plan)));
        edited.ensure_chunk(owner);
        edited.ensure_chunk(anchor);
        edited.set_block_quiet(left,AIR);
        assert_eq!(plan.install_sentries_on_arrival(owner,&edited,&mut EndgameState::default()),0);
    }

    #[test]
    fn tesouro_do_navio_registra_na_chegada_sem_tocar_bau_legado_e_nao_reaparece() {
        use crate::dimension::Dimension;
        use crate::item::{ItemRegistry, ItemStack, ITEM_DIAMOND, ITEM_STICK};
        use crate::save::{game_from_bytes, game_to_bytes_dimensions, SaveExtras, SAVE_VERSION_SHIP_TREASURE};
        use crate::ship_treasure::{open_ship_treasure, Outcome};
        use crate::storage::ChestState;
        use crate::vanilla_structure::{Template, TemplateCell, TemplateState};
        use crate::world::World;
        use std::{collections::HashMap, sync::Arc};
        let base_seed=18;
        let mut world=World::new_dimension(base_seed,Dimension::Final);
        let seed=world.seed;
        let (lx,lz,top,_)=outer_islands(seed)[0];
        let legacy=IVec3::new(lx,top+3,lz);
        let template=Template {
            size:[1,2,1],
            palette:vec![
                TemplateState {name:"minecraft:chest".into(),properties:[("type".into(),"single".into()),("facing".into(),"north".into())].into()},
                TemplateState {name:"minecraft:structure_block".into(),properties:[("mode".into(),"data".into())].into()},
            ],
            cells:vec![
                TemplateCell {pos:[0,0,0],state:0,marker:None},
                TemplateCell {pos:[0,1,0],state:1,marker:Some("Chest".into())},
            ],
            banners: std::collections::BTreeMap::new(),
            entities:vec![],
        };
        let bake=||std::array::from_fn(|_|BakedPiece::compile(&template).unwrap());
        let catalog=BTreeMap::from([("ship".into(),bake()),("tower".into(),bake())]);
        let first=IVec3::new(-1,200,-17);
        let second=IVec3::new(0,200,-17);
        let tower=IVec3::new(1,200,-17);
        let mut city=QaCity::new(seed,Foundation {origin:first,fills:vec![]});
        for at in [first,second,legacy] { assert!(city.add(&catalog,"ship",0,at,true)); }
        assert!(city.add(&catalog,"tower",0,tower,true));
        let plan=city.chunk_index().worker_plan();
        assert_eq!(plan.treasure_markers.values().map(Vec::len).sum::<usize>(),2);
        let bytes=plan.to_persisted_bytes().unwrap();
        assert_eq!(&bytes[..4],b"ECP2");
        let restored=Arc::new(EndCityWorkerPlan::from_persisted_bytes(&bytes,seed).unwrap());
        assert_eq!(restored.to_persisted_bytes().unwrap(),bytes);
        assert!(world.bind_end_city_plan(Arc::clone(&restored)));
        let owner=|p:IVec3| ChunkPos::from_world(p.x,p.z);
        world.ensure_chunk(owner(legacy));
        assert_eq!(world.get_block(legacy),crate::block::CHEST);
        assert!(world.ship_treasures().is_empty());
        // A ordem de chegada é inversa à ordem canônica do registro.
        world.ensure_chunk(owner(second));
        world.ensure_chunk(owner(first));
        assert_eq!(world.ship_treasures().iter().map(|v|v.at).collect::<Vec<_>>(),[first,second]);
        let items=ItemRegistry::new();
        let mut chests=HashMap::new();
        assert_eq!(open_ship_treasure(&mut world,&mut chests,first,&items,|_|{
            Some(vec![ItemStack::new(&items,ITEM_DIAMOND,3)])
        }),Outcome::Filled(1));
        let mut custom=ChestState::new();
        let stick=ItemStack::new(&items,ITEM_STICK,5);
        custom.slots[2]=Some(stick);
        chests.insert(second,custom);
        assert_eq!(open_ship_treasure(&mut world,&mut chests,second,&items,|_|panic!("baú do jogador não sorteia")),Outcome::AlreadyResolved);
        world.remove_chunk(owner(first));
        let (f,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=SaveExtras { furnaces:&f,chests:&chests,button_timers:&t,enchanting:&e,anvils:&a,
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None };
        let saved=game_to_bytes_dimensions(base_seed,&world,None,&extras,&[]);
        let mut game=game_from_bytes(&saved).unwrap();
        assert_eq!(game.versao,SAVE_VERSION_SHIP_TREASURE);
        assert!(game.world.bind_end_city_plan(restored));
        for at in [first,second] {
            game.world.ensure_chunk(owner(at));
            assert_eq!(open_ship_treasure(&mut game.world,&mut game.chests,at,&items,|_|panic!("saque não reaparece")),Outcome::AlreadyResolved);
        }
        assert_eq!(game.chests.get(&second).unwrap().slots[2],Some(stick));
        assert_eq!(game.chests.get(&first).unwrap().slots.iter().flatten().copied().collect::<Vec<_>>(),[ItemStack::new(&items,ITEM_DIAMOND,3)]);
        assert!(game.world.ship_treasures().iter().all(|v|v.resolved));
    }

    #[test]
    fn bau_ender_nova_cidade_preserva_plano_anterior_e_nao_registra_saque() {
        use crate::block::{is_chest, is_ender_chest, AIR};
        use crate::dimension::Dimension;
        use crate::storage::{ender_chest_facing, ChestFacing};
        use crate::vanilla_structure::{Template, TemplateCell, TemplateState};
        let mut world = crate::world::World::new_dimension(93, Dimension::Final);
        let seed = world.seed;
        let at = IVec3::new(-17, 200, -17);
        let personal = at + IVec3::new(1, 0, 0);
        let template_state = |name: &str, props: &[(&str, &str)]| TemplateState {
            name: format!("minecraft:{name}"),
            properties: props.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect(),
        };
        let mut template = Template {
            size:[2,2,1],
            palette:vec![
                template_state("chest",&[("type","single"),("facing","north")]),
                template_state("ender_chest",&[("facing","west"),("waterlogged","false")]),
                template_state("structure_block",&[("mode","data")]),
            ],
            cells:vec![
                TemplateCell {pos:[0,0,0],state:0,marker:None},
                TemplateCell {pos:[0,1,0],state:2,marker:Some("Chest".into())},
                TemplateCell {pos:[1,1,0],state:2,marker:Some("Chest".into())},
            ],
            banners: std::collections::BTreeMap::new(),
            entities:vec![],
        };
        let build = |t: &Template| {
            let catalog = BTreeMap::from([("ship".into(),std::array::from_fn(|_| BakedPiece::compile(t).unwrap()))]);
            let mut city = QaCity::new(seed,Foundation {origin:at,fills:vec![]});
            assert!(city.add(&catalog,"ship",0,at,true));
            city.chunk_index().worker_plan()
        };
        let before = build(&template);
        let old_bytes = before.to_persisted_bytes().unwrap();
        template.cells.push(TemplateCell {pos:[1,0,0],state:1,marker:None});
        let after = build(&template);
        assert_eq!(before.treasure_markers,after.treasure_markers);
        assert_eq!(after.treasure_markers.values().flatten().copied().collect::<Vec<_>>(),
            [at+IVec3::new(0,1,0)]);
        let old = EndCityWorkerPlan::from_persisted_bytes(&old_bytes,seed).unwrap();
        assert_eq!(old.to_persisted_bytes().unwrap(),old_bytes);
        assert!(old.writes.values().flat_map(|writes| writes.iter()).all(|(_,id)| !is_ender_chest(*id)));
        let after_bytes = after.to_persisted_bytes().unwrap();
        let after = EndCityWorkerPlan::from_persisted_bytes(&after_bytes,seed).unwrap();
        assert_eq!(after.to_persisted_bytes().unwrap(),after_bytes);
        for chunk in after.writes.keys().copied() {
            world.insert_chunk(after.new_chunk(chunk));
            after.install_markers_on_arrival(chunk,&mut world);
        }
        assert!(is_chest(world.get_block(at)));
        assert_eq!(ender_chest_facing(world.get_block(personal)),Some(ChestFacing::West));
        assert!(!is_chest(world.get_block(personal)));
        assert_eq!(world.ship_treasures().iter().map(|v| v.at).collect::<Vec<_>>(),[at]);
        let old_chunk = old.new_chunk(ChunkPos::from_world(personal.x,personal.z));
        assert_eq!(old_chunk.get(personal.x.rem_euclid(16),personal.y,personal.z.rem_euclid(16)), AIR);
    }

    #[test]
    fn plano_do_worker_preserva_a_coluna_do_bau_legado() {
        let seed=2;
        let (x,z,top,_)=outer_islands(seed)[0];
        let p=IVec3::new(x,top+3,z);
        let at=ChunkPos::from_world(x,z);
        let base=generate_final_chunk(seed,at);
        let (lx,lz)=(x.rem_euclid(CHUNK_SIZE),z.rem_euclid(CHUNK_SIZE));
        assert_eq!(base.get(lx,p.y,lz),crate::block::CHEST);
        let mut qa=QaCity::new(seed,Foundation { origin:p,fills:vec![] });
        for y in top-2..=top+5 {
            qa.add_fixture_block(IVec3::new(x,y,z),crate::block::AIR);
        }
        let plan=qa.chunk_index().worker_plan();
        assert_eq!(plan.writes_in(at),8);
        let after=plan.new_chunk(at);
        assert_eq!(after.blocks(),base.blocks());
    }

    #[test]
    fn chegada_em_qualquer_ordem_resolve_moldura_entre_dois_chunks_sem_repor_elitros() {
        use crate::block::PURPUR_BLOCK;
        use crate::dimension::Dimension;
        use crate::item_frame::{FrameState, ItemFrame};
        use crate::vanilla_structure::{Template, TemplateCell, TemplateState};
        let make_piece = || BakedPiece::compile(&Template {
            size:[1,1,1],
            palette:vec![TemplateState {
                name:"minecraft:structure_block".into(),
                properties:[("mode".into(),"data".into())].into(),
            }],
            cells:vec![TemplateCell { pos:[0,0,0], state:0, marker:Some("Elytra".into()) }],
            banners: std::collections::BTreeMap::new(),
            entities:vec![],
        }).unwrap();
        let catalog=BTreeMap::from([("ship".to_owned(),std::array::from_fn(|_|make_piece()))]);
        let marker=IVec3::new(0,200,-1);
        let frame=ItemFrame::from_ship_marker(marker,3);
        let owner=|p:IVec3| ChunkPos::from_world(p.x,p.z);
        let at=owner(marker);
        let support=owner(frame.support());
        assert_ne!(at,support);
        for order in [[at,support],[support,at]] {
            let mut world=crate::world::World::new_dimension(24,Dimension::Final);
            let mut qa=QaCity::new(world.seed,Foundation { origin:marker,fills:vec![] });
            assert!(qa.add(&catalog,"ship",3,marker,true));
            qa.add_fixture_block(frame.support(),PURPUR_BLOCK);
            let plan=qa.chunk_index().worker_plan();
            let bytes=plan.to_persisted_bytes().unwrap();
            let plan=EndCityWorkerPlan::from_persisted_bytes(&bytes,world.seed).unwrap();
            assert_eq!(plan.install_frames_on_arrival(order[0],&mut world),0);
            let insert=|world: &mut crate::world::World, at| {
                let mut chunk=plan.new_chunk(at);
                chunk.edited=true;
                world.insert_chunk(chunk);
            };
            insert(&mut world,order[0]);
            assert_eq!(plan.install_frames_on_arrival(order[0],&mut world),0);
            insert(&mut world,order[1]);
            assert_eq!(plan.install_frames_on_arrival(order[1],&mut world),1);
            assert_eq!(world.item_frames(),&[frame]);
            assert!(world.take_frame_elytra(marker));
            // Reabrir o save não permite que o plano imutável reponha o item.
            let save=crate::save::world_to_bytes(&world);
            let mut world=crate::save::game_from_bytes(&save).unwrap().world;
            for chunk in order {
                assert_eq!(plan.install_frames_on_arrival(chunk,&mut world),0);
            }
            assert_eq!(world.item_frames()[0].state,FrameState::Empty);
        }
    }

    pub(crate) fn sample_catalog() -> Catalog {
        use crate::vanilla_structure::{Template, TemplateCell, TemplateState};
        let dummy = |name: &str, size: [i32; 3]| {
            let mut t = Template {
                size,
                palette: vec![TemplateState {
                    name: if name == "ship" {
                        "minecraft:structure_block"
                    } else {
                        "minecraft:purpur_block"
                    }
                    .into(),
                    properties: if name == "ship" {
                        [("mode".into(), "data".into())].into()
                    } else {
                        Default::default()
                    },
                }],
                cells: vec![TemplateCell {
                    pos: [1, 1, 1],
                    state: 0,
                    marker: (name == "ship").then(|| "Elytra".into()),
                }],
                banners: std::collections::BTreeMap::new(),
                entities: vec![],
            };
            std::array::from_fn(|_| {
                let out = BakedPiece::compile(&t).unwrap();
                t = t.rotated_clockwise();
                out
            })
        };
        [
            ("base_floor", [10, 4, 10]),
            ("base_roof", [12, 2, 12]),
            ("tower_base", [7, 7, 7]),
            ("tower_top", [9, 5, 9]),
            ("bridge_piece", [5, 6, 4]),
            ("ship", [13, 24, 29]),
        ]
        .into_iter()
        .map(|(n, s)| (n.to_owned(), dummy(n, s)))
        .collect()
    }

    #[test]
    fn seed_valida_proxima_ilha_uma_vez_sem_reprocessar_vencedora() {
        let catalog = sample_catalog();
        let seed = 13;
        let mut attempted = Vec::new();
        let all = prepare_seeded_qa_layout(seed, &catalog, |scene| -> Result<(),String> {
            attempted.push(scene.foundation.origin);
            Err("caminho sem saída".into())
        }).unwrap_err();
        assert!((2..=8).contains(&attempted.len()));
        assert!(all.contains("caminho sem saída"));
        assert_eq!(attempted.iter().map(|p|(p.x,p.z)).collect::<std::collections::BTreeSet<_>>().len(),attempted.len());
        for _ in 0..2 {
            let mut count = 0;
            let chosen = prepare_seeded_qa_layout(seed, &catalog, |scene| {
                assert_eq!(scene.foundation.origin, attempted[count]);
                count += 1;
                if count == 1 { Err("primeira rota bloqueada".into()) }
                else { Ok((scene.foundation.origin, scene.chunk_index().worker_plan().to_persisted_bytes().unwrap())) }
            }).unwrap();
            assert_eq!(count,2);
            assert_eq!(chosen.0,attempted[1]);
            assert!(!chosen.1.is_empty());
        }
    }

    #[test]
    fn mundo_qa_remonta_partes_sem_sujar_outros_chunks() {
        let catalog = sample_catalog();
        let mut islands_used = std::collections::BTreeSet::new();
        let mut ready = 0;
        for seed in 0..32 {
            let first = seeded_qa_layout(seed, &catalog);
            let second = seeded_qa_layout(seed, &catalog);
            match (first, second) {
                (Ok(a), Ok(b)) => {
                    ready += 1;
                    let islands = outer_islands(seed);
                    assert!(clears_seeded_qa_reservations(&a, &islands, EndGatewayPair::for_seed(seed)));
                    let selected = (0..8).find(|&i| {
                        find_foundation(seed,i,[10,10]).as_ref() == Some(a.foundation())
                    }).unwrap();
                    islands_used.insert(selected);
                    assert_eq!(a.entrance, b.entrance);
                    let plan = a.chunk_index().worker_plan();
                    let bytes = plan.to_persisted_bytes().unwrap();
                    assert_eq!(b.chunk_index().worker_plan().to_persisted_bytes().unwrap(), bytes);
                    let restored = EndCityWorkerPlan::from_persisted_bytes(&bytes, seed).unwrap();
                    let chunks = a.chunks();
                    assert!(chunks.len() < 40);
                    for c in chunks.iter().rev() {
                        assert_eq!(c.blocks(), restored.new_chunk(c.pos).blocks());
                    }
                    let isolated = ChunkPos::new(-10_000,10_000);
                    assert_eq!(restored.writes_in(isolated), 0);
                    assert_eq!(restored.new_chunk(isolated).blocks(), generate_final_chunk(seed,isolated).blocks());
                }
                (Err(a), Err(b)) => assert_eq!(a,b),
                _ => panic!("escolha inconstante para {seed}"),
            }
        }
        assert!(ready >= 24, "{ready}/32 seeds têm fundação livre");
        assert!(islands_used.len() >= 5, "ilhas consideradas: {islands_used:?}");
        eprintln!("Fundação: {ready}/32 seeds, {} ilhas escolhidas", islands_used.len());
        assert!(seeded_qa_layout(91, &BTreeMap::new()).is_err());
        let seed = 91;
        let islands = outer_islands(seed);
        let gateway = EndGatewayPair::for_seed(seed);
        let (x,z,y,_) = islands[0];
        for reserved in [IVec3::new(x,y+3,z), gateway.outer, gateway.outer_landing] {
            let mut forged = QaCity::new(seed, Foundation {origin:reserved,fills:vec![]});
            forged.add_fixture_block(reserved, crate::block::PURPUR_BLOCK);
            assert!(!clears_seeded_qa_reservations(&forged, &islands, gateway));
        }
        for seed in [5, 91, 200, 1002] {
            let qa = qa_layout(seed, &catalog).unwrap();
            let index = qa.chunk_index();
            let plan = index.worker_plan();
            let chunks = qa.chunks();
            assert!(chunks.len() < 40);
            for c in chunks.iter().rev() {
                assert_eq!(c.blocks(), qa.chunk(c.pos).blocks());
                assert_eq!(c.blocks(), plan.new_chunk(c.pos).blocks());
            }
            let empty = ChunkPos::new(-10_000, 10_000);
            assert_eq!(
                qa.chunk(empty).blocks(),
                generate_final_chunk(seed, empty).blocks()
            );
            let [(pos, name)] = qa.markers().try_into().unwrap();
            assert_eq!(name, "Elytra");
            let owner = ChunkPos::from_world(pos.x, pos.z);
            assert_eq!(index.markers_in(owner), &[(pos, "Elytra")]);
            for c in &chunks {
                if c.pos != owner { assert!(index.markers_in(c.pos).is_empty()); }
            }
            assert!(index.markers_in(empty).is_empty());
            assert!(!index.work.contains_key(&empty));
            assert_eq!(index.chunk(empty).blocks(), qa.chunk(empty).blocks());
            let held = qa.chunk(ChunkPos::from_world(pos.x, pos.z));
            assert_eq!(
                held.get(
                    pos.x.rem_euclid(CHUNK_SIZE),
                    pos.y,
                    pos.z.rem_euclid(CHUNK_SIZE)
                ),
                crate::block::AIR
            );
        }
    }
}

#[cfg(all(test,feature="qa-end-city-region-catalog"))]
mod archipelago_city_cohort_qa{
    use super::*;
    use crate::{block::{PURPUR_BLOCK,CHEST},dimension::Dimension,item_frame::ItemFrame,
        vanilla_structure::{Template,TemplateCell,TemplateState},world::World, jobs::GenerationPool};
    use std::{sync::Arc,time::{Instant,Duration}};
    #[test]
    fn end_city_archipelago_multi_region_native_owners(){
        let base=42;let mut world=World::new_dimension(base,Dimension::Final);let seed=world.seed;
        let locate=|origin:(i32,i32)| {
            (origin.0..origin.0+8).flat_map(|x|(origin.1..origin.1+8).map(move|z|(x,z)))
                .filter_map(|(x,z)|crate::end_outer_archipelago_qa::island(seed,x,z))
                .find_map(|i|crate::end_city_region_qa::foundation(seed,ChunkPos::from_world(i.x,i.z),[10,10])).unwrap()
        };
        let footprints=[locate((20,20)),locate((-60,-60))];
        let markers=||BakedPiece::compile(&Template{
            size:[3,1,1],palette:vec![TemplateState{name:"minecraft:structure_block".into(),properties:[("mode".into(),"data".into())].into()}],
            cells:[(0,"Elytra"),(1,"Chest"),(2,"Chest")].into_iter().map(|(x,n)|TemplateCell{pos:[x,0,0],state:0,marker:Some(n.into())}).collect(),
            banners:BTreeMap::new(),entities:vec![]
        }).unwrap();
        let floor=||BakedPiece::compile(&Template{
            size:[10,1,10],palette:vec![TemplateState{name:"minecraft:purpur_block".into(),properties:Default::default()}],
            cells:(0..10).flat_map(|z|(0..10).map(move|x|TemplateCell{pos:[x,0,z],state:0,marker:None})).collect(),
            banners:BTreeMap::new(),entities:vec![]
        }).unwrap();
        let catalog=BTreeMap::from([("ship".to_owned(),std::array::from_fn(|_|markers())),("base_floor".to_owned(),std::array::from_fn(|_|floor()))]);
        let build=|f:&crate::end_city_region_qa::Footprint|{
            let mut scene=QaCity::new(seed,Foundation{origin:f.at,fills:f.fills.clone()});scene.use_ship_rewards_only();
            assert!(scene.add(&catalog,"base_floor",0,f.at,true));
            let marker=f.at+IVec3::new(4,3,4);
            assert!(scene.add(&catalog,"ship",0,marker,true));
            let frame=ItemFrame::from_ship_marker(marker,0);
            scene.add_fixture_block(frame.support(),PURPUR_BLOCK);
            for x in [1,2]{scene.add_fixture_block(marker+IVec3::new(x,-1,0),CHEST);}
            (scene.chunk_index().archipelago_worker_plan(),frame)
        };
        let (a,fa)=build(&footprints[0]);let (b,fb)=build(&footprints[1]);
        assert_ne!(fa.at,fb.at);
        assert!(EndCityWorkerPlan::combine_archipelago_qa(seed,vec![build(&footprints[0]).0,build(&footprints[0]).0]).is_none());
        let original=EndCityWorkerPlan::combine_archipelago_qa(seed,vec![a,b]).unwrap();
        assert!(original.to_persisted_bytes().is_err());
        let bytes=original.to_archipelago_bytes().unwrap();
        assert_eq!(&bytes[..4],b"EAP1");
        // A CRC-correct archive cannot substitute air for the supporting block.
        let support=fa.support();
        let owner=ChunkPos::from_world(support.x,support.z);
        let idx=((support.y*CHUNK_SIZE+support.z.rem_euclid(CHUNK_SIZE))*CHUNK_SIZE+support.x.rem_euclid(CHUNK_SIZE))as u16;
        let mut broken=bytes.clone();let mut cursor=16;let mut patched=false;
        for _ in 0..u16::from_le_bytes(bytes[12..14].try_into().unwrap()){
            let x=i32::from_le_bytes(bytes[cursor..cursor+4].try_into().unwrap());
            let z=i32::from_le_bytes(bytes[cursor+4..cursor+8].try_into().unwrap());
            let n=u32::from_le_bytes(bytes[cursor+8..cursor+12].try_into().unwrap())as usize;
            cursor+=12;
            for _ in 0..n{
                if (x,z)==(owner.x,owner.z)&&u16::from_le_bytes(bytes[cursor..cursor+2].try_into().unwrap())==idx{
                    broken[cursor+2..cursor+4].copy_from_slice(&crate::block::AIR.0.to_le_bytes());patched=true;
                }
                cursor+=4;
            }
        }
        assert!(patched);
        let n=broken.len()-4;let crc=crate::texpack::crc32(&broken[..n]);broken[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(EndCityWorkerPlan::from_archipelago_bytes(&broken,seed).is_err());
        assert!(EndCityWorkerPlan::from_persisted_bytes(&bytes,seed).is_err());
        assert!(EndCityWorkerPlan::from_archipelago_bytes(&bytes,seed.wrapping_add(1)).is_err());
        let mut corrupted=bytes.clone();corrupted[20]^=1;
        assert!(EndCityWorkerPlan::from_archipelago_bytes(&corrupted,seed).is_err());
        let plan=Arc::new(EndCityWorkerPlan::from_archipelago_bytes(&bytes,seed).unwrap());
        assert_eq!(plan.to_archipelago_bytes().unwrap(),bytes);
        let reordered=EndCityWorkerPlan::combine_archipelago_qa(seed,vec![build(&footprints[1]).0,build(&footprints[0]).0]).unwrap();
        assert_eq!(reordered.to_archipelago_bytes().unwrap(),bytes);
        assert!(EndCityWorkerPlan::from_archipelago_bytes(&reordered.to_archipelago_bytes().unwrap()[..bytes.len()-1],seed).is_err());
        let empty=EndCityWorkerPlan::archipelago_qa(seed);
        let mut forged=empty.to_archipelago_bytes().unwrap();
        // Change the type tag and recompute the CRC: the dedicated decoder must still reject it.
        forged[..4].copy_from_slice(b"ECP5");let n=forged.len()-4;
        let crc=crate::texpack::crc32(&forged[..n]);forged[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(EndCityWorkerPlan::from_archipelago_bytes(&forged,seed).is_err());
        assert!(world.bind_end_city_plan(Arc::clone(&plan)));
        let mut positions=plan.writes.keys().copied().chain(plan.marker_chunks()).collect::<Vec<_>>();
        positions.sort_unstable();positions.dedup();
        let mut pool=GenerationPool::with_end_city_preview(3,Arc::clone(&plan));
        for p in positions.iter().rev(){pool.submit_dimension(Dimension::Final,seed,*p);}
        let until=Instant::now()+Duration::from_secs(15);
        for _ in &positions{
            let (dim,s,c)=loop{if let Some(v)=pool.try_recv(){break v;}assert!(Instant::now()<until);std::thread::yield_now();};
            assert_eq!((dim,s),(Dimension::Final,seed));
            assert_eq!(c.blocks(),plan.new_chunk(c.pos).blocks());
            assert!(world.insert_generated_chunk(c));
        }
        assert_eq!(world.item_frames().len(),2);assert_eq!(world.ship_treasures().len(),4);
        for (f,foot) in [(fa,&footprints[0]),(fb,&footprints[1])]{
            assert!(f.is_supported(&world));assert_eq!(world.get_block(foot.at),PURPUR_BLOCK);
            assert!(world.take_frame_elytra(f.at));assert!(!world.take_frame_elytra(f.at));
            let q=ChunkPos::from_world(f.at.x,f.at.z);assert!(!world.insert_generated_chunk(plan.new_chunk(q)));
        }
        assert!(world.item_frames().iter().all(|f|f.state==crate::item_frame::FrameState::Empty));
        println!("END_CITY_ARCHIPELAGO_MULTI_OK regions=2 native_frames=2 treasures=4 floor_support=2 duplicate_owner_refused=1 take_once=2 worker_order=1 old_codec_refused=1 synthetic=1");
        // The immutable QA profile and native gameplay archive are deliberately separate.
        // This exercises explicit rebind, not a normal-world file format or menu.
        use crate::save::{game_to_bytes_dimensions,game_from_bytes,SaveExtras};
        use std::collections::HashMap;
        let edit=footprints[0].at+IVec3::new(1,1,1);
        world.set_block(edit,crate::block::STONE);
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let saved=game_to_bytes_dimensions(base,&world,None,&extras,&[]);
        let mut reopened=game_from_bytes(&saved).unwrap();
        let restored=Arc::new(EndCityWorkerPlan::from_archipelago_bytes(&bytes,seed).unwrap());
        assert!(reopened.world.bind_end_city_plan(restored));
        for p in &positions{reopened.world.ensure_chunk(*p);}
        assert_eq!(reopened.world.get_block(edit),crate::block::STONE);
        assert_eq!(reopened.world.item_frames().len(),2);
        assert_eq!(reopened.world.ship_treasures().len(),4);
        for at in [fa.at,fb.at]{assert!(!reopened.world.take_frame_elytra(at));}
        assert!(reopened.world.item_frames().iter().all(|f|f.state==crate::item_frame::FrameState::Empty));
        println!("END_CITY_ARCHIPELAGO_EAP1_OK regions=2 canonical_order=1 old_reader_refused=1 wrong_seed=1 crc=1 truncated=1 retag_refused=1 unsupported_frame_refused=1 native_reopen=1 edit_preserved=1 collected_preserved=2 bytes={}",bytes.len());
        use crate::save::end_city_profile::archipelago_qa::Session;
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("techcraft-eaw-{}-{stamp}",std::process::id()));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&root).unwrap();let _cleanup=Cleanup(root.clone());
        let dir=root.join("disposable");
        let mut session=Session::create(&dir,&saved,&plan).unwrap();
        let path=session.path();let first=std::fs::read(&path).unwrap();
        assert!(game_from_bytes(&first).is_err());
        assert!(Session::create(&dir,&saved,&plan).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),first);
        let (mut stale,mut opened)=Session::open(&dir).unwrap();
        assert_eq!(stale.plan().to_archipelago_bytes().unwrap(),bytes);
        for p in &positions{opened.world.ensure_chunk(*p);}
        let edit2=footprints[1].at+IVec3::new(1,1,1);
        opened.world.set_block(edit2,crate::block::STONE);
        let updated=game_to_bytes_dimensions(base,&opened.world,None,&extras,&[]);
        session.save(&updated).unwrap();
        let second=std::fs::read(&path).unwrap();assert_ne!(first,second);
        assert!(stale.save(&saved).is_err());assert_eq!(std::fs::read(&path).unwrap(),second);
        let wrong=World::new_dimension(base+1,Dimension::Final);
        let wrong_save=game_to_bytes_dimensions(base+1,&wrong,None,&extras,&[]);
        assert!(session.save(&wrong_save).is_err());assert_eq!(std::fs::read(&path).unwrap(),second);
        let (_,mut final_game)=Session::open(&dir).unwrap();
        for p in &positions{final_game.world.ensure_chunk(*p);}
        for at in [fa.at,fb.at]{assert!(!final_game.world.take_frame_elytra(at));}
        assert_eq!(final_game.world.get_block(edit),crate::block::STONE);
        assert_eq!(final_game.world.get_block(edit2),crate::block::STONE);
        let mut broken=second.clone();broken[17]^=1;std::fs::write(&path,&broken).unwrap();
        assert!(Session::open(&dir).is_err());assert!(session.save(&updated).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),broken);
        assert!(!dir.join("archipelago.eaw.tmp").exists());
        println!("END_CITY_ARCHIPELAGO_EAW1_OK file=1 two_reopens=1 native_old_refused=1 existing_refused=1 stale_refused=1 wrong_seed_refused=1 corrupt_refused=1 prior_preserved=1 collected_preserved=2 edits_preserved=2 no_tmp=1");

    }
}

#[cfg(feature="qa-end-java-runtime")]
#[doc(hidden)]
pub fn prepare_authenticated_java_end_room()->Result<(),String>{
    session_java_qa::scope::prepare()
}
