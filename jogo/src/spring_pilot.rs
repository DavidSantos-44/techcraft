//! Piloto de nascente natural para criação de **um mundo descartável novo**.
//! Não altera o gerador padrão, não acorda um aquífero existente e não
//! modifica chunks vivos. A região 5×5 é a mesma do prime normal do spawn.
//! A distribuição regional da bancada não é uma reprodução da raridade Java.
//! Somente um worker pode construir o resultado; a sessão recebe os chunks
//! iniciais completos depois de todas as provas, ou não cria o mundo.
#![allow(dead_code)] // Os mesmos arquivos também servem à CLI histórica de QA.
use crate::{
    block::{is_water, BlockId, AIR, DEEPSLATE, DIRT, SNOW_BLOCK, STONE, WATER},
    chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    fluid::{water_flow_direction, FluidSystem},
    generation::{generate_chunk, terrain_height, find_dry_spawn},
    math::IVec3,
    world::World,
    save::{world_from_bytes, world_to_bytes},
};
use std::{borrow::Borrow, collections::{HashMap, HashSet}, sync::Arc};

include!("spring_proof_shared.rs");
include!("spring_region_shared.rs");

#[derive(Debug, PartialEq, Eq)]
pub enum SpringPilotError {
    NoDrySpawn,
    NoContainedSpring,
    InvalidHalo,
    SurroundingVeto,
    ArrivalVeto { reopened: bool, cold: bool, reverse: bool, reason: ArrivalFailure },
}

impl std::fmt::Display for SpringPilotError {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        let reason=match self {
            Self::NoDrySpawn=>"Não foi encontrado um ponto de início seco e seguro.",
            Self::NoContainedSpring=>"Não foi encontrada uma nascente subterrânea confinada no trecho inicial.",
            Self::InvalidHalo=>"A região de dependências do terreno é inválida.",
            Self::SurroundingVeto=>"A água da região vizinha não permaneceu estável na prova.",
            Self::ArrivalVeto {..}=>"A prova de carregamento ou reabertura detectou diferença no terreno, luz ou escoamento.",
        };
        f.write_str(reason)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArrivalFailure {
    MissingChunk(ChunkPos),
    SaveCodec,
    FootprintMoved { tick: usize, at: IVec3 },
    History { tick: usize, baseline: usize, candidate: usize, first: Option<(i32,i32,i32,u16)> },
    Pending {ticks:usize, late_chunks:usize, baseline_fluid:usize, candidate_fluid:usize,
        baseline_light:usize, candidate_light:usize, baseline_quiescent:bool, candidate_quiescent:bool},
    SurfaceLight { at: IVec3 },
    WaterMetadata { chunk: ChunkPos },
    Current { at: IVec3 },
    FinalBlock { at: IVec3 },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SpringPilotTiming {
    pub spawn_ms: f64,
    pub base_generation_ms: f64,
    pub outer_generation_ms: f64,
    pub solver_ms: f64,
    pub admission_ms: f64,
    pub cold_generation_ms: f64,
    pub cold_admission_ms: f64,
}

pub struct PreparedSpringWorld {
    seed: u64,
    spawn: (i32, i32, i32),
    chunks: Vec<Chunk>,
    writes: Vec<(i32, i32, i32, BlockId, BlockId)>,
    sites: usize,
    total_ticks: usize,
    arrival_checks: usize,
    timing: SpringPilotTiming,
}

impl PreparedSpringWorld {
    pub fn seed(&self) -> u64 { self.seed }
    pub fn spawn(&self) -> (i32, i32, i32) { self.spawn }
    pub fn written_blocks(&self) -> &[(i32, i32, i32, BlockId, BlockId)] { &self.writes }
    pub fn source_count(&self) -> usize { self.sites }
    pub fn arrival_checks(&self) -> usize { self.arrival_checks }
    pub fn initial_chunks(&self) -> &[Chunk] { &self.chunks }
    pub fn timing(&self) -> SpringPilotTiming { self.timing }
    /// Consome o resultado: não é uma proposta que possa ser reaplicada.
    pub(crate) fn into_initial(self) -> ((i32, i32, i32), Vec<Chunk>) {
        (self.spawn, self.chunks)
    }
}

/// Chamar fora da thread interativa. Não grava nenhum arquivo.
pub fn prepare_new_world(seed: u64) -> Result<PreparedSpringWorld, SpringPilotError> {
    prepare_mode(seed,ReadMode::Indexed)
}

#[derive(Clone,Copy)]
enum ReadMode {Reference,Indexed}

fn prepare_mode(seed:u64,mode:ReadMode)->Result<PreparedSpringWorld,SpringPilotError> {
    let start=std::time::Instant::now();
    let spawn = find_dry_spawn(seed).ok_or(SpringPilotError::NoDrySpawn)?;
    let spawn_ms=start.elapsed().as_secs_f64()*1000.;
    let mut prepared=prepare_for_spawn(seed,spawn,mode)?;
    prepared.timing.spawn_ms=spawn_ms;
    Ok(prepared)
}

fn prepare_for_spawn(seed: u64, spawn: (i32, i32, i32), mode:ReadMode) -> Result<PreparedSpringWorld, SpringPilotError> {
    let center = ChunkPos::from_world(spawn.0, spawn.2);
    let start=std::time::Instant::now();
    let base: Vec<_> = chunks_at(seed, center).into_iter().map(Arc::new).collect();
    let mut timing=SpringPilotTiming {base_generation_ms:start.elapsed().as_secs_f64()*1000.,..Default::default()};
    let start=std::time::Instant::now();
    let plan = region_plan(seed, center, base.clone())
        .map_err(|_| SpringPilotError::InvalidHalo)?
        .ok_or(SpringPilotError::NoContainedSpring)?;
    timing.solver_ms=start.elapsed().as_secs_f64()*1000.;
    let start=std::time::Instant::now();
    let mut original: HashMap<_, _> = base.into_iter().map(|c| (c.pos, c)).collect();
    // Anel real de vizinhos, inclusive diagonais. Só o miolo de 3×3
    // pode mudar, e a presença tardia do anel não escolhe outra nascente.
    for dz in -3..=3 { for dx in -3..=3 {
        let pos=center.offset(dx,dz);
        original.entry(pos).or_insert_with(|| Arc::new(generate_chunk(seed,pos)));
    }}
    timing.outer_generation_ms=start.elapsed().as_secs_f64()*1000.;
    let start=std::time::Instant::now();
    let mut ready = stage_single(seed, &original, &plan)
        .map_err(|_| SpringPilotError::SurroundingVeto)?;
    let footprint: HashMap<_, _> = plan.proof.writes.iter()
        .map(|&(x,y,z,_,id)| (IVec3::new(x,y,z), id)).collect();
    // Cache indexado exclusivamente dos índices da prova imutável. Não
    // guarda resultado de validação nem muda simulação entre ordens.
    let indexed=ProofReadCache::new(&footprint);
    let mut count = 0;
    for reopened in [false,true] {
        for reverse in [false,true] {
            compare_real_arrivals(seed, center, 3, center, &original, &ready, &footprint, &indexed, reopened, reverse, mode)
                .map_err(|reason|SpringPilotError::ArrivalVeto { reopened, cold:false, reverse, reason })?;
            count += 1;
        }
    }
    timing.admission_ms=start.elapsed().as_secs_f64()*1000.;

    // Um save fora da nascente mantém os chunks editados frios. O
    // primeiro prime deslocado 4 chunks deixa todo o miolo 3×3 fora da
    // região ativa. O halo maior é descartado depois desta prova, nunca
    // carregado nem salvo pelo piloto. Exigimos a prova em cada seed
    // admitida, não apenas no teste de uma seed conhecida.
    let start=std::time::Instant::now();
    for dz in -6..=6 {for dx in -6..=6 {
        let pos=center.offset(dx,dz);
        if !original.contains_key(&pos) {
            let natural=Arc::new(generate_chunk(seed,pos));
            original.insert(pos,Arc::clone(&natural));
            ready.insert(pos,natural);
        }
    }}
    timing.cold_generation_ms=start.elapsed().as_secs_f64()*1000.;
    let start=std::time::Instant::now();
    for reverse in [false,true] {
        compare_real_arrivals(seed,center,6,center.offset(4,0),&original,&ready,&footprint,&indexed,true,reverse,mode)
            .map_err(|reason|SpringPilotError::ArrivalVeto {reopened:true,cold:true,reverse,reason})?;
        count+=1;
    }
    timing.cold_admission_ms=start.elapsed().as_secs_f64()*1000.;
    // A interface recebe apenas os 25 chunks iniciais. O anel de prova
    // não se torna residente sem o streamer e não entra no save.
    let chunks=(-2..=2).flat_map(|dz|(-2..=2).map(move |dx| center.offset(dx,dz)))
        .map(|pos|ready[&pos].as_ref().clone()).collect();
    Ok(PreparedSpringWorld {
        seed, spawn, chunks, writes:plan.proof.writes,
        sites:plan.proof.sites.len(), total_ticks:plan.proof.ticks, arrival_checks: count,timing
    })
}

fn compare_real_arrivals(
    seed:u64, origin:ChunkPos, radius:i32, prime:ChunkPos,
    original:&HashMap<ChunkPos, Arc<Chunk>>,
    prepared:&HashMap<ChunkPos, Arc<Chunk>>,
    footprint:&HashMap<IVec3,BlockId>, indexed:&ProofReadCache, reopened:bool, reverse:bool, mode:ReadMode,
)->Result<(),ArrivalFailure> {
    let initial:Vec<_>=(-2..=2).flat_map(|dz|(-2..=2).map(move |dx|prime.offset(dx,dz))).collect();
    if let Some(&pos)=initial.iter().find(|p|!original.contains_key(p) || !prepared.contains_key(p)) {
        return Err(ArrivalFailure::MissingChunk(pos));
    }
    let mut late:Vec<_>=(-radius..=radius).flat_map(|dz|(-radius..=radius)
        .map(move |dx|origin.offset(dx,dz))).filter(|p|!initial.contains(p)).collect();
    late.sort_unstable_by_key(|p| (p.chebyshev(prime),p.dist2(prime),p.x,p.z));
    if reverse {late.reverse();}
    // Reabrir pelo codec real conserva a máscara de derivados e a
    // proveniência dos aquíferos. Não usamos Chunk::from_blocks como
    // substituto do save aqui.
    let make = |chunks:&HashMap<ChunkPos, Arc<Chunk>>, candidate:bool| {
        let mut w=World::new(seed);
        let mut fluid=FluidSystem::new();
        if reopened {
            if candidate {
                let edited:Vec<_>=chunks.values().filter(|c|c.edited).map(|c|c.as_ref().clone()).collect();
                if edited.is_empty() {return None;}
                w=World::spring_probe_from_chunks(seed,edited);
                w=world_from_bytes(&world_to_bytes(&w)).ok()?;
            } else {
                w=world_from_bytes(&world_to_bytes(&w)).ok()?;
            }
            for &pos in &initial {
                if !w.contains_chunk(pos) {w.insert_chunk(chunks[&pos].as_ref().clone());}
            }
            for &pos in &initial {
                fluid.notify_primed_chunk_border(&w,pos);
                fluid.notify_reopened_chunk_interior(&w,pos);
            }
        } else {
            for &pos in &initial {w.insert_chunk(chunks[&pos].as_ref().clone());}
        }
        Some((w,fluid))
    };
    let (mut a,mut fa)=make(original,false).ok_or(ArrivalFailure::SaveCodec)?;
    let (mut b,mut fb)=make(prepared,true).ok_or(ArrivalFailure::SaveCodec)?;
    let arrive=|world:&mut World,fluid:&mut FluidSystem,cache:&HashMap<ChunkPos,Arc<Chunk>>,pos:ChunkPos|{
        if world.insert_generated_chunk(cache[&pos].as_ref().clone()) {
            fluid.notify_chunk_border(world,pos);
        } else if fluid.notify_reopened_chunk_interior(world,pos) {
            fluid.notify_primed_chunk_border(world,pos);
        }
    };
    let updates=|points:Vec<IVec3>,w:&World| {
        let mut v:Vec<_>=points.into_iter().map(|p|(p.x,p.y,p.z,w.get_block(p).0)).collect();
        v.sort_unstable(); v.dedup(); v
    };
    let mut settled=false;
    let mut count=0;
    // O limite da prova original (1.200 ticks) começa depois da
    // última chegada. No recorte frio, 144 regiões entram em ~720
    // ticks; usar 1.200 totais encurtava a janela de estabilização
    // para <500, tanto no terreno original quanto no candidato.
    let horizon=late.len()*5+STEPS;
    for tick in 0..horizon {
        if tick%5==0 {
            if let Some(&pos)=late.get(tick/5) {
                arrive(&mut a,&mut fa,original,pos);
                arrive(&mut b,&mut fb,prepared,pos);
            }
        }
        let left=fa.tick(&mut a,0.05);
        let right=fb.tick(&mut b,0.05);
        // O histórico de cada bloco por tick precisa ser igual, não
        // basta a contagem de água. Não é permitido reativar a nascente.
        if let Some(&at)=right.iter().find(|p|footprint.contains_key(p)) {
            return Err(ArrivalFailure::FootprintMoved {tick,at});
        }
        let expected=updates(left,&a);let actual=updates(right,&b);
        if expected!=actual {
            let first=expected.iter().zip(&actual).find(|(a,b)|a!=b).map(|(a,b)|*a.min(b))
                .or_else(||expected.get(actual.len()).or_else(||actual.get(expected.len())).copied());
            return Err(ArrivalFailure::History {tick,baseline:expected.len(),candidate:actual.len(),first});
        }
        fa.process_light(&mut a,Some(prime));
        fb.process_light(&mut b,Some(prime));
        count+=1;
        if tick>=late.len()*5 && fa.spring_probe_quiescent() && fb.spring_probe_quiescent()
            && fa.light_backlog()==0 && fb.light_backlog()==0 {
            settled=true; break;
        }
    }
    if !settled || count==0 {
        return Err(ArrivalFailure::Pending {
            ticks:count,late_chunks:late.len(),baseline_fluid:fa.pending(),candidate_fluid:fb.pending(),
            baseline_light:fa.light_backlog(),candidate_light:fb.light_backlog(),
            baseline_quiescent:fa.spring_probe_quiescent(),candidate_quiescent:fb.spring_probe_quiescent(),
        });
    }
    let mut positions:Vec<_>=original.keys().copied().collect();positions.sort_unstable();
    for pos in positions {
        let ca=a.chunk(pos).ok_or(ArrivalFailure::MissingChunk(pos))?;
        let cb=b.chunk(pos).ok_or(ArrivalFailure::MissingChunk(pos))?;
        // Preserva as duas identidades de água antes de comparar blocos.
        if ca.river_columns().unwrap_or(&[0;256])!=cb.river_columns().unwrap_or(&[0;256])
            || ca.aquifer_perimeter().unwrap_or(&[0;60])!=cb.aquifer_perimeter().unwrap_or(&[0;60]) {
            return Err(ArrivalFailure::WaterMetadata {chunk:pos});
        }
        match mode {
            ReadMode::Reference=>compare_chunk_reference(ca,cb,&original[&pos],footprint)?,
            ReadMode::Indexed=>compare_chunk_indexed(ca,cb,&original[&pos],indexed.by_chunk.get(&pos).map(Vec::as_slice).unwrap_or(&[]))?,
        }
    }
    // Ordem total também no testemunho de veto; a decisão e todos os
    // vetores observados não dependem da iteração aleatória de HashSet.
    for &at in &indexed.neighborhood {
        if is_water(a.get_block(at)) && water_flow_direction(&a,at)!=water_flow_direction(&b,at) {
            return Err(ArrivalFailure::Current {at});
        }
    }
    Ok(())
}

struct ProofReadCache {
    by_chunk: HashMap<ChunkPos,Vec<(usize,IVec3,BlockId)>>,
    neighborhood: Vec<IVec3>,
}
impl ProofReadCache {
    fn new(footprint:&HashMap<IVec3,BlockId>)->Self {
        let mut by_chunk:HashMap<_,Vec<_>>=HashMap::new();
        let mut neighbors=HashSet::new();
        for (&p,&expected) in footprint {
            let cp=ChunkPos::from_world(p.x,p.z);
            by_chunk.entry(cp).or_default().push((Chunk::cell_index(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE)),p,expected));
            for dy in -1..=1 {for dz in -1..=1 {for dx in -1..=1 {
                let q=p+IVec3::new(dx,dy,dz);if !footprint.contains_key(&q) {neighbors.insert(q);}
            }}}
        }
        for edits in by_chunk.values_mut() {edits.sort_unstable_by_key(|e|e.0);}
        let mut neighborhood:Vec<_>=neighbors.into_iter().collect();neighborhood.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        Self {by_chunk,neighborhood}
    }
}
fn world_index(pos:ChunkPos,i:usize)->IVec3 {
    let n=CHUNK_SIZE as usize;let (ox,oz)=pos.origin();
    IVec3::new(ox+(i%n) as i32,(i/(n*n)) as i32,oz+(i/n%n) as i32)
}
fn compare_chunk_reference(ca:&Chunk,cb:&Chunk,original:&Chunk,footprint:&HashMap<IVec3,BlockId>)->Result<(),ArrivalFailure> {
    let (ox,oz)=ca.pos.origin();
    for y in 112..WORLD_HEIGHT {for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE {
        if ca.light(x,y,z)!=cb.light(x,y,z) {return Err(ArrivalFailure::SurfaceLight {at:IVec3::new(ox+x,y,oz+z)});}
    }}}
    for (i,(&x,&y)) in ca.blocks().iter().zip(cb.blocks()).enumerate() {
        let p=world_index(ca.pos,i);
        if let Some(&expected)=footprint.get(&p) {
            if y!=expected || x!=original.get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE)) {return Err(ArrivalFailure::FinalBlock {at:p});}
        } else if x!=y {return Err(ArrivalFailure::FinalBlock {at:p});}
    }
    Ok(())
}
fn compare_chunk_indexed(ca:&Chunk,cb:&Chunk,original:&Chunk,edits:&[(usize,IVec3,BlockId)])->Result<(),ArrivalFailure> {
    let start=Chunk::cell_index(0,112,0);
    let (asky,bsky)=(ca.sky_light(),cb.sky_light());let (ablock,bblock)=(ca.block_light(),cb.block_light());
    if asky[start..]!=bsky[start..] || ablock[start..]!=bblock[start..] {
        let i=(start..asky.len()).find(|&i|asky[i]!=bsky[i] || ablock[i]!=bblock[i]).expect("diferença nas fatias");
        return Err(ArrivalFailure::SurfaceLight {at:world_index(ca.pos,i)});
    }
    let (a,b)=(ca.blocks(),cb.blocks());
    let mut begin=0;
    // Fatias iguais são comparação exata de IDs; sem digest, resumo ou
    // tolerância. Nos 3 chunks editados, separar cada write conhecido.
    for &(index,p,expected) in edits {
        if a[begin..index]!=b[begin..index] {
            let i=(begin..index).find(|&i|a[i]!=b[i]).expect("diferença nas fatias");
            return Err(ArrivalFailure::FinalBlock {at:world_index(ca.pos,i)});
        }
        if b[index]!=expected || a[index]!=original.blocks()[index] {return Err(ArrivalFailure::FinalBlock {at:p});}
        begin=index+1;
    }
    if a[begin..]!=b[begin..] {
        let i=(begin..a.len()).find(|&i|a[i]!=b[i]).expect("diferença nas fatias");
        return Err(ArrivalFailure::FinalBlock {at:world_index(ca.pos,i)});
    }
    Ok(())
}

#[cfg(test)]
mod pilot_tests {
    use super::*;
    use std::time::Instant;

    fn expected_cold(p:&PreparedSpringWorld)->bool {
        let center=ChunkPos::from_world(p.spawn.0,p.spawn.2);
        p.chunks.iter().filter(|c|c.edited).all(|c|c.pos.chebyshev(center.offset(4,0))>2)
            && p.arrival_checks==6
    }

    /// Não é fixture de câmera. Procura uma seed do mundo comum e exige
    /// resultado; nenhuma seed sem nascente autoriza publicar alteração.
    #[test]
    fn piloto_prepara_regiao_do_spawn_normal() {
        let mut chosen=None;
        for seed in 0..12 {
            let t=Instant::now();
            let result=prepare_new_world(seed);
            println!("SPRING_PILOT_CASE seed={seed} worker_ms={:.3} result={:?}",t.elapsed().as_secs_f64()*1000.,
                result.as_ref().map(|p|(p.spawn,p.sites,p.writes.len(),p.total_ticks,p.arrival_checks)).map_err(|e|e));
            if let Ok(p)=result {chosen=Some(p);break;}
        }
        let p=chosen.expect("nenhum spawn natural na amostra limitada");
        assert_eq!(p.chunks.len(),25);
        assert_eq!(p.arrival_checks,6);
        assert!(p.chunks.iter().filter(|c|c.edited).count()>0);
        assert!(p.writes.len()>2);
        let control=World::new(p.seed);
        let mut w=World::new(p.seed);
        w.insert_chunks_batch(p.chunks.clone());
        assert_eq!(control.chunk_count(),0);
        let at=IVec3::new(p.spawn.0,p.spawn.1,p.spawn.2);
        let baseline=generate_chunk(p.seed,ChunkPos::from_world(at.x,at.z));
        let block=w.get_block(at);
        assert_eq!(block,baseline.get(at.x.rem_euclid(CHUNK_SIZE),at.y,at.z.rem_euclid(CHUNK_SIZE)));
        assert!(!w.registry.get(block).solid && !crate::block::is_fluid(block));
        let bytes=world_to_bytes(&w);
        let restored=world_from_bytes(&bytes).unwrap();
        assert_eq!(restored.chunk_count(),p.chunks.iter().filter(|c|c.edited).count());
        for &(x,y,z,_,id) in &p.writes {assert_eq!(restored.get_block(IVec3::new(x,y,z)),id);}
        let timing=p.timing();
        println!("SPRING_PILOT_TIMING seed={} spawn_ms={:.3} base_25_ms={:.3} outer_24_ms={:.3} solver_ms={:.3} admission_ms={:.3} cold_gen_120_ms={:.3} cold_admission_ms={:.3}",
            p.seed,timing.spawn_ms,timing.base_generation_ms,timing.outer_generation_ms,timing.solver_ms,timing.admission_ms,timing.cold_generation_ms,timing.cold_admission_ms);
        println!("SPRING_PILOT_NORMAL_OK seed={} sources={} writes={} checks={} chunks=25 edited={}",p.seed,p.sites,p.writes.len(),p.arrival_checks,restored.chunk_count());

        assert!(expected_cold(&p));
        println!("SPRING_PILOT_COLD_AB_OK seed={} chunks=169 writes={} reopens=1 orders=2",p.seed,p.writes.len());
    }
}

// Matriz diagnóstica opcional: sem modificar terreno, rotina de jogo ou
// seleção da nascente. Uma escada de mineração é só um plano de percurso.
#[cfg(test)]
mod pilot_matrix {
    use super::*;
    use crate::{block::{is_full_cube, GRAVEL, SAND}, chunk::WORLD_MIN_Y, math::Vec3, raycast::raycast_solid};
    use std::{cmp::Reverse, collections::BinaryHeap, time::Instant};
    type Pos=(i32,i32,i32);
    fn pt(p:Pos)->IVec3 {IVec3::new(p.0,p.1,p.2)}
    fn key(p:IVec3)->Pos {(p.x,p.y,p.z)}
    fn shown(p:IVec3)->Pos {(p.x,p.y+WORLD_MIN_Y,p.z)}
    fn distance(a:IVec3,b:IVec3)->i32 {(a.x-b.x).abs()+(a.y-b.y).abs()+(a.z-b.z).abs()}
    fn dry_stance(w:&World,p:IVec3)->bool {
        [p,p+UP,p+DOWN].into_iter().all(|q|w.is_resident(q))
            && w.get_block(p)==AIR && w.get_block(p+UP)==AIR
            && w.is_solid(p+DOWN) && is_full_cube(w.get_block(p+DOWN)) && !crate::block::is_fluid(w.get_block(p+DOWN))
    }
    fn visible(w:&World,p:IVec3,water:IVec3)->bool {
        let eye=Vec3::new(p.x as f32+0.5,p.y as f32+1.62,p.z as f32+0.5);
        let center=Vec3::new(water.x as f32+0.5,water.y as f32+0.5,water.z as f32+0.5);
        let delta=center-eye;
        delta.length()<=5. && raycast_solid(w,eye,delta.normalized(),delta.length()).is_none()
    }
    fn excavable(w:&World,q:IVec3)->bool {
        if !w.is_resident(q) {return false;}
        let b=w.get_block(q);
        if b==AIR {return true;}
        let def=w.registry.get(b);
        // Não cortar água nem abrir faces de bloco diretamente adjacentes a
        // fluido. Evitar queda de areia/cascalho por cima da escada.
        def.breakable && def.solid && is_full_cube(b) && !crate::block::is_fluid(b)
            && !matches!(b,SAND|GRAVEL) && !matches!(w.get_block(q+UP),SAND|GRAVEL)
            && SIDES.into_iter().chain([UP,DOWN]).all(|d|w.is_resident(q+d) && !crate::block::is_fluid(w.get_block(q+d)))
    }
    // Uma etapa muda exatamente uma coluna, +/-1 Y. Para subir tem de
    // liberar a cabeça na coluna anterior; para descer, a cabeça na nova
    // coluna no nível anterior. Pisos permanecem sólidos, não há voo/pulo
    // de mais de um bloco nem remoção de bedrock. Busca limitada e explícita.
    fn transition(w:&World,p:IVec3,q:IVec3)->Option<Vec<IVec3>> {
        if !w.is_resident(q+DOWN) || !w.is_solid(q+DOWN) || !is_full_cube(w.get_block(q+DOWN))
            || crate::block::is_fluid(w.get_block(q+DOWN)) {return None;}
        let mut cells=vec![q,q+UP];
        if q.y>p.y {cells.push(p+UP+UP);}
        if q.y<p.y {cells.push(q+UP+UP);}
        if !cells.iter().all(|&c|excavable(w,c)) {return None;}
        Some(cells.into_iter().filter(|&c|w.get_block(c)!=AIR).collect())
    }
    fn path(w:&World,spawn:IVec3,goal:IVec3)->Option<(Vec<IVec3>,HashSet<IVec3>)> {
        let mut open=BinaryHeap::new();let mut costs=HashMap::new();let mut prev=HashMap::new();
        // Não procuramos custo ótimo; precisamos de uma rota geométrica
        // que passe na prova. A heurística ponderada prioriza aproximar Y
        // (mais de 90 degraus de profundidade na seed de referência).
        let heuristic=|p:IVec3|5*((p.x-goal.x).abs()+(p.z-goal.z).abs()).max((p.y-goal.y).abs()) as u32;
        costs.insert(key(spawn),0u32);open.push(Reverse((heuristic(spawn),0,key(spawn))));
        let mut visits=0;
        while let Some(Reverse((_,g,pk)))=open.pop() {
            if costs.get(&pk)!=Some(&g) {continue;}
            let p=pt(pk); if p==goal {break;}
            visits+=1;if visits>180_000 {println!("SPRING_MATRIX_ROUTE_SEARCH limit={visits} goal={:?}",shown(goal));return None;}
            for side in SIDES {for dy in [0,-1,1] {
                let q=p+side+IVec3::new(0,dy,0);if q.y<3 || q.y>spawn.y+12 {continue;}
                let Some(cuts)=transition(w,p,q) else{continue;};
                let next=g+1+cuts.len() as u32*2;
                if costs.get(&key(q)).is_some_and(|&c|c<=next) {continue;}
                // O predecessor faz parte da viabilidade: não escavar
                // nenhum degrau anterior nem apoiar o próximo passo numa
                // célula já escavada. Verificador final ainda confirma a
                // rota inteira caso um predecessor tenha sido relaxado.
                let mut ancestor=p;let mut compatible=true;
                loop {
                    if cuts.contains(&(ancestor+DOWN)) {compatible=false;break;}
                    let Some(&before)=prev.get(&key(ancestor)) else {break;};
                    let parent=pt(before);
                    if distance(ancestor,q)<=4 && transition(w,parent,ancestor)
                        .is_some_and(|prior|prior.contains(&(q+DOWN))) {compatible=false;break;}
                    ancestor=parent;
                }
                if !compatible {continue;}
                costs.insert(key(q),next);prev.insert(key(q),pk);open.push(Reverse((next+heuristic(q),next,key(q))));
            }}
        }
        if !costs.contains_key(&key(goal)) {println!("SPRING_MATRIX_ROUTE_SEARCH exhausted={visits} goal={:?}",shown(goal));return None;}
        let mut route=vec![goal];let mut at=key(goal);
        while at!=key(spawn) {at=*prev.get(&at)?;route.push(pt(at));}route.reverse();
        let mut removed=HashSet::new();
        for edge in route.windows(2) {removed.extend(transition(w,edge[0],edge[1])?);}
        // Nenhum piso pode ter sido cortado em outra volta da mesma rota.
        if route.iter().any(|&p|removed.contains(&(p+DOWN))) {println!("SPRING_MATRIX_ROUTE_SEARCH floor_conflict={visits} goal={:?}",shown(goal));return None;}
        Some((route,removed))
    }
    fn report_seed0(p:&PreparedSpringWorld) {
        let mut w=World::new(p.seed);w.insert_chunks_batch(p.chunks.clone());
        let spawn=IVec3::new(p.spawn.0,p.spawn.1,p.spawn.2);
        let sources:Vec<_>=p.writes.iter().filter_map(|&(x,y,z,b,a)|(matches!(b,STONE|DEEPSLATE)&&a==WATER).then_some(IVec3::new(x,y,z))).collect();
        assert_eq!(sources.len(),p.source_count());
        println!("SPRING_MATRIX_SEED0 spawn={:?} sources={:?}",shown(spawn),sources.iter().map(|&s|shown(s)).collect::<Vec<_>>());
        let falling:Vec<_>=p.writes.iter().filter_map(|&(x,y,z,_,_)|{let q=IVec3::new(x,y,z);(water_flow_direction(&w,q).y < -1e-6).then_some(q)}).collect();
        let mut viewpoints=Vec::new();
        for &water in &falling {for dy in -4..=3 {for dz in -4..=4 {for dx in -4..=4 {
            let q=water+IVec3::new(dx,dy,dz);
            if dry_stance(&w,q)&&visible(&w,q,water) {viewpoints.push((q,water));}
        }}}}
        viewpoints.sort_by_key(|(q,water)|(distance(*q,spawn),distance(*q,*water),key(*q),key(*water)));
        let mut unique=HashSet::new();viewpoints.retain(|(q,_)|unique.insert(*q));
        println!("SPRING_MATRIX_SEED0_VIEWPOINTS dry_visible={} nearest={:?}",viewpoints.len(),viewpoints.iter().take(4).map(|(q,w)|(shown(*q),shown(*w))).collect::<Vec<_>>());
        for (look,water) in viewpoints.into_iter().take(8) {
            if let Some((route,cut))=path(&w,spawn,look) {
                // Confirma a escavação em cópia descartável do mundo, não
                // salva e não altera a proposta. Cada passo fica seco e
                // com piso; nem uma boca/derivado pode ser removido.
                assert!(cut.iter().all(|q|!is_water(w.get_block(*q))));
                let mut w2=World::new(p.seed);w2.insert_chunks_batch(p.chunks.clone());
                let mut fluid=FluidSystem::new();
                let mut sorted:Vec<_>=cut.iter().copied().collect();sorted.sort_by_key(|q|key(*q));
                for q in sorted {w2.set_block_quiet(q,AIR);fluid.notify(q);}
                for _ in 0..STEPS {fluid.tick(&mut w2,0.05);if fluid.spring_probe_quiescent(){break;}}
                if !fluid.spring_probe_quiescent() || !route.iter().all(|&q|dry_stance(&w2,q))
                    || !visible(&w2,look,water) || !is_water(w2.get_block(water)) {continue;}
                if p.writes.iter().any(|&(x,y,z,_,id)|w2.get_block(IVec3::new(x,y,z))!=id) {continue;}
                let waypoints:Vec<_>=route.iter().enumerate().filter(|(i,_)|*i==0||*i==route.len()-1||*i%16==0).map(|(_,q)|shown(*q)).collect();
                println!("SPRING_MATRIX_SEED0_ROUTE_OK viewpoint={:?} water={:?} steps={} excavate={} waypoints={:?}",shown(look),shown(water),route.len()-1,cut.len(),waypoints);
                println!("SPRING_MATRIX_SEED0_ROUTE_FULL {:?}",route.iter().map(|&q|shown(q)).collect::<Vec<_>>());
                return;
            }
        }
        println!("SPRING_MATRIX_SEED0_ROUTE_UNPROVEN");
    }
    #[test]
    #[ignore="diagnóstico explícito da rota seca; nenhuma alteração do mapa"]
    fn rota_seca_nascente_seed0() {
        let p=prepare_new_world(0).expect("seed de referência");report_seed0(&p);
    }
    #[test]
    #[ignore="matriz diagnóstica explícita: mede 9 seeds, não roda nas suites comuns"]
    fn matriz_fixa_nascentes_spawn_normal() {
        let seeds=[0,1,5,23,123456789,(-1i64) as u64,(-7i64) as u64,i64::MIN as u64,10972397103727567392];
        let mut admitted=0;let mut rejected=0;
        for seed in seeds {
            let start=Instant::now();let result=prepare_new_world(seed);let ms=start.elapsed().as_secs_f64()*1000.;
            match result {
                Ok(p)=>{
                    admitted+=1;assert_eq!(p.arrival_checks(),6);
                    let t=p.timing();
                    println!("SPRING_MATRIX_CASE seed_signed={} seed_bits={} admitted=1 sources={} writes={} worker_ms={ms:.3} spawn_ms={:.3} base_ms={:.3} solver_ms={:.3} halo_ms={:.3} proof_ms={:.3}",seed as i64,seed,p.source_count(),p.written_blocks().len(),t.spawn_ms,t.base_generation_ms,t.solver_ms,t.outer_generation_ms+t.cold_generation_ms,t.admission_ms+t.cold_admission_ms);
                    if seed==0 {report_seed0(&p);}
                }
                Err(e)=>{rejected+=1;println!("SPRING_MATRIX_CASE seed_signed={} seed_bits={} admitted=0 worker_ms={ms:.3} reason={e:?}",seed as i64,seed);}
            }
        }
        assert_eq!(admitted+rejected,seeds.len());
        println!("SPRING_MATRIX_OK seeds={} admitted={admitted} rejected={rejected}",seeds.len());
    }
}

#[cfg(test)]
mod proof_read_cache_tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn cache_indice_compara_fatias_exatas_e_detecta_negativos() {
        let pos=ChunkPos::new(-3,-7);let (ox,oz)=pos.origin();
        let mut original=Chunk::new(pos);
        original.set(0,23,0,STONE);
        let mut a=original.clone();let mut b=original.clone();
        let p=IVec3::new(ox,23,oz);let p2=IVec3::new(ox+15,24,oz+15);
        let footprint=HashMap::from([(p,WATER),(p2,WATER)]);
        b.set(0,23,0,WATER);b.set(15,24,15,WATER);
        let cache=ProofReadCache::new(&footprint);let edits=&cache.by_chunk[&pos];
        let check=|a:&Chunk,b:&Chunk| {
            let old=compare_chunk_reference(a,b,&original,&footprint);
            let new=compare_chunk_indexed(a,b,&original,edits);
            assert_eq!(old,new);new
        };
        assert_eq!(check(&a,&b),Ok(()));
        b.set(7,10,8,STONE);assert_eq!(check(&a,&b),Err(ArrivalFailure::FinalBlock{at:IVec3::new(ox+7,10,oz+8)}));
        b.set(7,10,8,AIR);b.set(0,23,0,AIR);assert_eq!(check(&a,&b),Err(ArrivalFailure::FinalBlock{at:p}));
        b.set(0,23,0,WATER);a.set(0,23,0,AIR);assert_eq!(check(&a,&b),Err(ArrivalFailure::FinalBlock{at:p}));
        a.set(0,23,0,STONE);let at=Chunk::cell_index(5,112,7);
        b.block_light_mut()[at]=14;assert_eq!(check(&a,&b),Err(ArrivalFailure::SurfaceLight{at:IVec3::new(ox+5,112,oz+7)}));
        b.block_light_mut()[at]=0;b.sky_light_mut()[at]=15;assert_eq!(check(&a,&b),Err(ArrivalFailure::SurfaceLight{at:IVec3::new(ox+5,112,oz+7)}));
        b.sky_light_mut()[at]=0;
        // Água anterior na vizinhança, inclusive diagonais e cruzando
        // bordas negativas, exatamente como a enumeração anterior.
        let mut ref_neighbors=HashSet::new();
        for &p in footprint.keys() {for dy in -1..=1 {for dz in -1..=1 {for dx in -1..=1 {
            ref_neighbors.insert(p+IVec3::new(dx,dy,dz));
        }}}}
        ref_neighbors.retain(|p|!footprint.contains_key(p));
        assert_eq!(ref_neighbors,cache.neighborhood.iter().copied().collect());
        assert_eq!(check(&a,&b),Ok(()));
        println!("SPRING_CACHE_NEGATIVE_OK clauses=5 neighborhood={} chunks=1",cache.neighborhood.len());
    }
    fn equal_results(a:&Result<PreparedSpringWorld,SpringPilotError>,b:&Result<PreparedSpringWorld,SpringPilotError>) {
        match (a,b) {
            (Err(x),Err(y))=>assert_eq!(x,y,"mesma decisão e testemunho canônico"),
            (Ok(x),Ok(y))=>{
                assert_eq!((x.seed,x.spawn,x.sites,x.total_ticks,x.arrival_checks),(y.seed,y.spawn,y.sites,y.total_ticks,y.arrival_checks));
                assert_eq!(x.writes,y.writes);
                assert_eq!(x.chunks.len(),y.chunks.len());
                for (a,b) in x.chunks.iter().zip(&y.chunks) {
                    assert_eq!((a.pos,a.edited,a.dirty,a.reopened_flow_mask,a.reopened_flow_cursor),(b.pos,b.edited,b.dirty,b.reopened_flow_mask,b.reopened_flow_cursor));
                    assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
                    assert_eq!(a.river_columns(),b.river_columns());assert_eq!(a.aquifer_perimeter(),b.aquifer_perimeter());
                }
                let wa=World::spring_probe_from_chunks(x.seed,x.chunks.clone());
                let wb=World::spring_probe_from_chunks(y.seed,y.chunks.clone());
                let footprint:HashMap<_,_>=x.writes.iter().map(|&(x,y,z,_,id)|(IVec3::new(x,y,z),id)).collect();
                let cache=ProofReadCache::new(&footprint);
                for p in footprint.keys().copied().chain(cache.neighborhood.iter().copied()) {
                    let a=water_flow_direction(&wa,p);let b=water_flow_direction(&wb,p);
                    assert_eq!([a.x.to_bits(),a.y.to_bits(),a.z.to_bits()],[b.x.to_bits(),b.y.to_bits(),b.z.to_bits()]);
                }
            }
            _=>panic!("modificou a decisão do piloto"),
        }
    }
    fn timed(seed:u64,mode:ReadMode)->(Result<PreparedSpringWorld,SpringPilotError>,f64) {
        let start=Instant::now();let p=prepare_mode(seed,mode);(p,start.elapsed().as_secs_f64()*1000.)
    }
    fn proof_ms(p:&PreparedSpringWorld)->f64 {p.timing.admission_ms+p.timing.cold_admission_ms}
    #[test]
    #[ignore="bancada de desempenho release A/B: 9 seeds e 3 pares aceitos"]
    fn matriz_cache_leitura_prova_ab() {
        let seeds=[0,1,5,23,123456789,(-1i64) as u64,(-7i64) as u64,i64::MIN as u64,10972397103727567392];
        let mut accepted=0;let mut proof_old=Vec::new();let mut proof_new=Vec::new();let mut worker_old=Vec::new();let mut worker_new=Vec::new();
        for (i,seed) in seeds.into_iter().chain([0,0]).enumerate() {
            // Alterna qual modo roda primeiro para evitar favorecer o último.
            let ((old,om),(new,nm))=if i%2==0 {(timed(seed,ReadMode::Reference),timed(seed,ReadMode::Indexed))}
                else {let new=timed(seed,ReadMode::Indexed);let old=timed(seed,ReadMode::Reference);(old,new)};
            equal_results(&old,&new);
            match (&old,&new) {
                (Ok(a),Ok(b))=>{
                    if i<9 {accepted+=1;}
                    let o=proof_ms(a);let n=proof_ms(b);proof_old.push(o);proof_new.push(n);worker_old.push(om);worker_new.push(nm);
                    let cells=(49*4+169*2)*Chunk::volume();
                    let indexed=a.writes.len()*a.arrival_checks;
                    println!("SPRING_CACHE_CASE pair={i} seed_signed={} admit=1 writes={} checks={} worker_old_ms={om:.3} worker_new_ms={nm:.3} proof_old_ms={o:.3} proof_new_ms={n:.3} hash_lookups_old={cells} indexed_writes={indexed}",seed as i64,a.writes.len(),a.arrival_checks);
                }
                (Err(e),Err(_))=>println!("SPRING_CACHE_CASE pair={i} seed_signed={} admit=0 worker_old_ms={om:.3} worker_new_ms={nm:.3} reason={e:?}",seed as i64),
                _=>unreachable!(),
            }
        }
        assert_eq!(accepted,1);assert_eq!(proof_old.len(),3);
        fn median(v:&mut [f64])->f64 {v.sort_by(f64::total_cmp);v[v.len()/2]}
        let op=median(&mut proof_old);let np=median(&mut proof_new);let ow=median(&mut worker_old);let nw=median(&mut worker_new);
        println!("SPRING_CACHE_BENCH seeds=9 accepted={accepted} rejected={} repeats=3 proof_old_p50_ms={op:.3} proof_new_p50_ms={np:.3} worker_old_p50_ms={ow:.3} worker_new_p50_ms={nw:.3} proof_gain_percent={:.2} worker_gain_percent={:.2}",9-accepted,100.*(1.-np/op),100.*(1.-nw/ow));
        println!("SPRING_CACHE_EQUIVALENT_OK seeds=9 repeats=3 accepted=1 rejected=8");
    }
}
