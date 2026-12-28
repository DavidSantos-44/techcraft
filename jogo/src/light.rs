//! Iluminação por bloco: luz do céu + luz de blocos emissivos (0–15).
//!
//! Modelo igual ao do Minecraft, contido por chunk:
//! - **Céu:** coluna sem bloco opaco acima recebe 15 até o primeiro teto;
//!   daí a luz se espalha perdendo 1 por bloco (mais em água/folhas).
//!   Descer com 15 não perde (regra do Minecraft: luz do céu "cai" reta).
//! - **Bloco:** tocha emite 14, lava 15; espalha perdendo 1 por bloco.
//! - Bloco opaco não recebe nem transmite (fica 0).
//!
//! O cálculo é uma BFS sobre as células do chunk — barato o bastante
//! para refazer o chunk inteiro a cada edição, em vez de manter um
//! sistema incremental frágil. A atualização é **localizada**: editar
//! um bloco recalcula só o chunk dele e os vizinhos de borda (a luz anda
//! no máximo 15 blocos, então nunca passa disso). Vizinhos entram como
//! semente na borda, para a luz atravessar a fronteira entre chunks sem
//! costura visível. Limite conhecido: chunk vizinho ainda não carregado
//! não semeia luz — quando ele carrega, os dois lados são recalculados.
//!
//! Com a altura em 256, varrer as 65 mil células para achar emissivos
//! e sementes custaria o dobro à toa: os resumos por seção do chunk
//! (`chunk::SectionSummary`) permitem pular seção sem emissivo, seção
//! toda opaca na borda, e preencher o céu acima do terreno por seção
//! inteira (`fill`), descendo coluna a coluna só nas seções mistas.
//! O resultado é bit a bit o mesmo do cálculo célula a célula: a
//! propagação é um ponto fixo monótono, então a ordem das sementes
//! não muda os valores finais.

use crate::block::{BlockId, BlockRegistry};
use crate::chunk::{
    class_table, classify, Chunk, SectionSummary, CHUNK_SIZE, SECTION_HEIGHT,
    SECTION_VOLUME, SECTIONS_PER_CHUNK, WORLD_HEIGHT,
};
use crate::math::IVec3;

pub const MAX_LIGHT: u8 = 15;

const DIRS: [(i32, i32, i32); 6] =
    [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];

/// Recalcula a luz de um chunk do zero.
///
/// `border` responde (bloco, luz_céu, luz_bloco) para coordenadas de
/// **mundo** fora do chunk; é usado só na casca de 1 bloco ao redor,
/// como semente de propagação vinda dos chunks vizinhos já calculados.
/// Vizinho inexistente deve responder `(AIR, 0, 0)` para não inventar luz.
pub fn compute_chunk_light<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: &mut Chunk,
    registry: &BlockRegistry,
    border: F,
) {
    compute_chunk_light_ambient(chunk, registry, border, None)
}

/// Igual a `compute_chunk_light`, mas com luz ambiente fixa no canal
/// "céu" (dimensão infernal: sem céu, lusco-fusco constante em toda
/// célula não-opaca, em vez de coluna de céu aberto).
pub fn compute_chunk_light_ambient<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: &mut Chunk,
    registry: &BlockRegistry,
    border: F,
    ambient_sky: Option<u8>,
) {
    let _ = registry; // classificação vem da tabela estática (ver chunk.rs)
    let pos = chunk.pos.origin();
    let summaries = *chunk.section_summaries();
    let (blocks, sky, block) = chunk.light_parts_mut();
    compute_light_into(LightTarget { blocks, sky, block }, &summaries, pos, border, ambient_sky, true);
}

/// Rascunho não altera os vetores visíveis, nem durante o cálculo.
/// A fase futura recebe o mesmo par de canais do caminho síncrono.
pub(crate) fn draft_chunk_light<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: &Chunk, border: F, ambient_sky: Option<u8>,
) -> (Vec<u8>, Vec<u8>) {
    let blocks = chunk.blocks();
    let mut sky = vec![0; blocks.len()];
    let mut block = vec![0; blocks.len()];
    compute_light_into(
        LightTarget { blocks, sky: &mut sky, block: &mut block },
        chunk.section_summaries(), chunk.pos.origin(), border, ambient_sky, false,
    );
    (sky, block)
}

/// Arrival-only reconciliation of emissive light. Reuses the existing
/// source seeding and propagation exactly; the sky channel is a scratch
/// zero field (never published). No change to the main light solver.
pub(crate) fn draft_block_light<F:Fn(IVec3)->(BlockId,u8,u8)>(chunk:&Chunk,border:F)->Vec<u8>{
    let blocks=chunk.blocks();let mut sky=vec![0;blocks.len()];let mut block=vec![0;blocks.len()];
    let mut target=LightTarget{blocks,sky:&mut sky,block:&mut block};
    let mut sky_queue=Vec::<(i32,i32,i32)>::new();let mut block_queue=Vec::<(i32,i32,i32)>::new();
    let (ox,oz)=chunk.pos.origin();
    #[cfg(feature="qa-live-stream-telemetry")]
    {use crate::live_stream_telemetry as met;met::light_volume(0,1);let summaries=chunk.section_summaries();
    met::light_volume(1,summaries.iter().filter(|s|!s.all_opaque()&&!s.all_non_opaque()).count()as u64);
    let non=summaries.iter().filter(|s|!s.all_opaque()).count()as u64;
    met::light_volume(2,non);met::light_volume(3,summaries.iter().filter(|s|s.emissive>0).count()as u64);
    met::light_volume(13,non*16*60);}
    #[cfg(feature="qa-live-stream-telemetry")]
    let emit_timer=crate::live_stream_telemetry::light_mark(2);
    seed_emissives(&mut target,chunk.section_summaries(),&mut block_queue);
    #[cfg(feature="qa-live-stream-telemetry")]
    drop(emit_timer);
    #[cfg(feature="qa-live-stream-telemetry")]
    let block_initial=block_queue.len();
    #[cfg(feature="qa-live-stream-telemetry")]
    let border_timer=crate::live_stream_telemetry::light_mark(3);
    seed_border(&mut target,chunk.section_summaries(),ox,oz,&|p|{
        let(id,_,b)=border(p);(id,0,b)
    },&mut sky_queue,&mut block_queue);
    #[cfg(feature="qa-live-stream-telemetry")]
    {drop(border_timer);crate::live_stream_telemetry::light_volume(5,block_initial as u64);crate::live_stream_telemetry::light_volume(7,block_queue.len().saturating_sub(block_initial)as u64);}
    #[cfg(feature="qa-live-stream-telemetry")]
    let _block_bfs=crate::live_stream_telemetry::light_mark(5);
    block_queue.relax(&mut target,false);
    block
}

/// Reusa dois canais já reservados no próprio lote de relight.
pub(crate) fn recompute_draft<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: &Chunk, target: &mut (Vec<u8>, Vec<u8>), border: F, ambient_sky: Option<u8>,
) {
    let blocks = chunk.blocks();
    let reset = !target.0.is_empty();
    if !reset {
        target.0.resize(blocks.len(), 0);
        target.1.resize(blocks.len(), 0);
    }
    compute_light_into(
        LightTarget { blocks, sky: &mut target.0, block: &mut target.1 },
        chunk.section_summaries(), chunk.pos.origin(), border, ambient_sky, reset,
    );
}

/// Entrada imutável de blocos e duas saídas de luz. A propagação é
/// única para o chunk visível e o rascunho.
struct LightTarget<'a> {
    blocks: &'a [BlockId],
    sky: &'a mut [u8],
    block: &'a mut [u8],
}

impl LightTarget<'_> {
    fn blocks_and_light_mut(&mut self, sky: bool) -> (&[BlockId], &mut [u8]) {
        (self.blocks, if sky { self.sky } else { self.block })
    }
    fn sky_light_mut(&mut self) -> &mut [u8] { self.sky }
    fn block_light_mut(&mut self) -> &mut [u8] { self.block }
}

// Both stacks use identical seed order and LIFO semantics. The
// baseline retains its tuple propagator verbatim.
trait LightStack: Default {
    #[cfg(feature="qa-live-stream-telemetry")] fn qa_len(&self)->usize;
    fn push_cell(&mut self, cell: (i32,i32,i32));
    fn relax(&mut self, chunk: &mut LightTarget<'_>, sky: bool);
}
impl LightStack for Vec<(i32,i32,i32)> {
    #[cfg(feature="qa-live-stream-telemetry")] fn qa_len(&self)->usize{self.len()}
    #[inline] fn push_cell(&mut self, cell: (i32,i32,i32)){self.push(cell);}
    #[inline] fn relax(&mut self, chunk: &mut LightTarget<'_>, sky: bool){
        #[cfg(feature="qa-live-stream-telemetry")]
        if crate::live_stream_telemetry::light_observed(){return propagate_counted(chunk,self,sky);}
        propagate(chunk,self,sky);}
}
#[cfg(any(test,feature="qa-light-hybrid-stack"))]
const _: () = assert!(CHUNK_SIZE==16 && WORLD_HEIGHT==256);
#[cfg(any(test,feature="qa-light-hybrid-stack"))]
#[derive(Default)]
struct PackedLightStack(Vec<u16>);

/// Same direction indices as DIRS: +X,-X,+Y,-Y,+Z,-Z. Check each
/// boundary before adding/subtracting its linear offset.
#[cfg(any(test,feature="qa-light-hybrid-stack"))]
#[inline]
fn packed_neighbor(i:usize,dir:usize)->Option<usize>{
    let x=i&15;let z=(i>>4)&15;
    match dir{
        0 if x<15=>Some(i+1),1 if x>0=>Some(i-1),
        2 if i<65280=>Some(i+256),3 if i>=256=>Some(i-256),
        4 if z<15=>Some(i+16),5 if z>0=>Some(i-16),
        _=>None,
    }
}
#[cfg(any(test,feature="qa-light-hybrid-stack"))]
impl LightStack for PackedLightStack {
    #[cfg(feature="qa-live-stream-telemetry")] fn qa_len(&self)->usize{self.0.len()}
    #[inline] fn push_cell(&mut self,(x,y,z):(i32,i32,i32)){
        debug_assert!(Chunk::in_bounds(x,y,z));
        self.0.push(Chunk::cell_index(x,y,z) as u16);
    }
    fn relax(&mut self,chunk:&mut LightTarget<'_>,sky:bool){
        let table=class_table();let (blocks,light)=chunk.blocks_and_light_mut(sky);
        while let Some(raw)=self.0.pop(){
            let i=raw as usize;let level=light[i];
            if level<=1{continue;}
            for dir in 0..6{
                let Some(ni)=packed_neighbor(i,dir) else{continue;};
                let nclass=classify(table,blocks[ni]);
                if nclass.opaque{continue;}
                let next=if sky&&dir==3&&level==MAX_LIGHT{MAX_LIGHT}else{level.saturating_sub(nclass.light_attenuation.max(1))};
                if next>light[ni]{light[ni]=next;self.0.push(ni as u16);}
            }
        }
    }
}
#[cfg(test)]
#[path="light_packed_stack_qa.rs"]
mod packed_stack_qa;

// Test-only process-wide selection, used in one serialized App gate.
// Generation workers must inherit the same route as main-thread insertion.
#[cfg(all(test,feature="qa-light-hybrid-stack"))]
pub(crate) static QA_APP_HYBRID_STACK: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

/// Runtime selector reads only the immutable, validated process binding.
/// No inherited flag or compile feature alone can activate normal worlds.
pub fn hybrid_runtime_enabled()->bool{
    #[cfg(feature="qa-light-hybrid-runtime")]
    {crate::launch_root::authenticated_light_hybrid_enabled()}
    #[cfg(not(feature="qa-light-hybrid-runtime"))]
    {false}
}

fn compute_light_into<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    pos: (i32,i32),
    border:F,
    ambient_sky:Option<u8>,
    reset:bool,
){
    #[cfg(all(test,feature="qa-light-hybrid-stack"))]
    if !QA_APP_HYBRID_STACK.load(std::sync::atomic::Ordering::Relaxed) {
        return compute_light_into_with::<F,Vec<(i32,i32,i32)>>(chunk,summaries,pos,border,ambient_sky,reset);
    }
    #[cfg(all(not(test),feature="qa-light-hybrid-stack"))]
    if !hybrid_runtime_enabled(){
        return compute_light_into_with::<F,Vec<(i32,i32,i32)>>(chunk,summaries,pos,border,ambient_sky,reset);
    }
    #[cfg(feature="qa-light-hybrid-stack")]
    compute_light_into_hybrid(chunk,summaries,pos,border,ambient_sky,reset);
    #[cfg(not(feature="qa-light-hybrid-stack"))]
    compute_light_into_with::<F,Vec<(i32,i32,i32)>>(chunk,summaries,pos,border,ambient_sky,reset);
}
// Structural dispatch, not timing-driven: homogeneous sections and a
// single non-emissive mixed section retain the original tuple path. A
// transmissive emissive section or multiple mixed opacity sections can
// have a much larger propagation frontier. Conservative fallback loses
// only optimization opportunities, never light values or order.
#[cfg(any(test,feature="qa-light-hybrid-stack"))]
#[inline]
fn packed_stack_eligible(summaries:&[SectionSummary;SECTIONS_PER_CHUNK])->bool{
    let mut mixed=false;
    for s in summaries{
        if s.emissive>0&&!s.all_opaque(){return true;}
        if !s.all_non_opaque()&&!s.all_opaque(){
            if mixed{return true;}
            mixed=true;
        }
    }
    false
}
#[cfg(any(test,feature="qa-light-hybrid-stack"))]
#[inline]
fn compute_light_into_hybrid<F:Fn(IVec3)->(BlockId,u8,u8)>(
    chunk:LightTarget<'_>,summaries:&[SectionSummary;SECTIONS_PER_CHUNK],
    pos:(i32,i32),border:F,ambient_sky:Option<u8>,reset:bool,
){
    if packed_stack_eligible(summaries){
        compute_light_into_with::<F,PackedLightStack>(chunk,summaries,pos,border,ambient_sky,reset);
    }else{
        compute_light_into_with::<F,Vec<(i32,i32,i32)>>(chunk,summaries,pos,border,ambient_sky,reset);
    }
}
fn compute_light_into_with<F: Fn(IVec3) -> (BlockId, u8, u8),Q:LightStack>(
    mut chunk: LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    (ox, oz): (i32, i32),
    border: F,
    ambient_sky: Option<u8>,
    reset: bool,
) {
    #[cfg(feature="qa-live-stream-telemetry")]
    {if crate::live_stream_telemetry::light_observed(){
        use crate::live_stream_telemetry as met;
        met::light_volume(0,1);
        met::light_volume(1,summaries.iter().filter(|s|!s.all_opaque()&&!s.all_non_opaque()).count()as u64);
        let non=summaries.iter().filter(|s|!s.all_opaque()).count()as u64;
        met::light_volume(2,non);met::light_volume(3,summaries.iter().filter(|s|s.emissive>0).count()as u64);
        met::light_volume(13,non*16*60);
        if reset{met::light_volume(12,(chunk.blocks.len()*2)as u64);}
    }}
    #[cfg(feature="qa-live-stream-telemetry")]
    let reset_timer=crate::live_stream_telemetry::light_mark(0);
    if reset {
        chunk.sky_light_mut().fill(0);
        chunk.block_light_mut().fill(0);
    }

    // --- sementes ---
    // Pilha em vez de fila: o ponto fixo da propagação não depende
    // da ordem, e Vec como pilha é o caminho mais barato.
    let mut sky_queue=Q::default();
    let mut block_queue=Q::default();
    #[cfg(feature="qa-live-stream-telemetry")]
    drop(reset_timer);
    #[cfg(feature="qa-live-stream-telemetry")]
    let sky_timer=crate::live_stream_telemetry::light_mark(1);
    if let Some(ambient) = ambient_sky {
        seed_ambient(&mut chunk, summaries, ambient);
    } else {
        #[cfg(feature="qa-light-boundary-closure")]
        if direct_sky_enabled() {
            seed_sky_impl::<true>(&mut chunk, summaries, &mut sky_queue);
        } else {
            seed_sky(&mut chunk, summaries, &mut sky_queue);
        }
        #[cfg(not(feature="qa-light-boundary-closure"))]
        seed_sky(&mut chunk, summaries, &mut sky_queue);
    }

    #[cfg(feature="qa-live-stream-telemetry")]
    drop(sky_timer);
    #[cfg(feature="qa-live-stream-telemetry")]
    let sky_initial=sky_queue.qa_len();
    #[cfg(feature="qa-live-stream-telemetry")]
    let emit_timer=crate::live_stream_telemetry::light_mark(2);
    seed_emissives(&mut chunk, summaries, &mut block_queue);
    #[cfg(feature="qa-live-stream-telemetry")]
    drop(emit_timer);
    #[cfg(feature="qa-live-stream-telemetry")]
    let block_initial=block_queue.qa_len();
    #[cfg(feature="qa-live-stream-telemetry")]
    let border_timer=crate::live_stream_telemetry::light_mark(3);
    seed_border(&mut chunk, summaries, ox, oz, &border, &mut sky_queue, &mut block_queue);
    #[cfg(feature="qa-live-stream-telemetry")]
    {drop(border_timer);use crate::live_stream_telemetry as met;met::light_volume(4,sky_initial as u64);met::light_volume(5,block_initial as u64);met::light_volume(6,sky_queue.qa_len().saturating_sub(sky_initial)as u64);met::light_volume(7,block_queue.qa_len().saturating_sub(block_initial)as u64);}
    #[cfg(feature="qa-live-stream-telemetry")]
    let sky_bfs=crate::live_stream_telemetry::light_mark(4);
    sky_queue.relax(&mut chunk,true);
    #[cfg(feature="qa-live-stream-telemetry")]
    drop(sky_bfs);
    #[cfg(feature="qa-live-stream-telemetry")]
    let _block_bfs=crate::live_stream_telemetry::light_mark(5);
    block_queue.relax(&mut chunk,false);
}

/// Fatia de luz de uma seção: as 16 camadas da seção são contíguas
/// no índice linear (y é o eixo mais externo).
fn section_range(section: usize) -> std::ops::Range<usize> {
    section * SECTION_VOLUME..(section + 1) * SECTION_VOLUME
}

/// Luz ambiente: seção toda opaca fica 0, seção sem opaco preenche
/// de uma vez, seção mista varre célula a célula.
fn seed_ambient(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    ambient: u8,
) {
    let table = class_table();
    for (section, summary) in summaries.iter().enumerate() {
        if summary.all_opaque() {
            continue;
        }
        if summary.all_non_opaque() {
            chunk.sky_light_mut()[section_range(section)].fill(ambient);
            continue;
        }
        let (blocks, sky) = chunk.blocks_and_light_mut(true);
        for i in section_range(section) {
            if !classify(table, blocks[i]).opaque {
                sky[i] = ambient;
            }
        }
    }
}

/// Céu direto, seção a seção de cima para baixo, mantendo quais
/// colunas ainda estão abertas (sem opaco acima). Seção sem opaco
/// com todas as colunas abertas vira um `fill(15)`; seção toda
/// opaca fecha todas as colunas de uma vez; só seção mista desce
/// coluna a coluna. A semente de propagação continua sendo a
/// célula aberta mais funda de cada coluna, como no cálculo
/// célula a célula.
fn seed_sky(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    queue: &mut impl LightStack,
) {
    seed_sky_impl::<false>(chunk,summaries,queue);
}

#[cfg(feature="qa-light-boundary-closure")]
pub(crate) fn direct_sky_enabled()->bool {
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| crate::launch_root::permits_light_qa_in_process() && std::env::var("TECHCRAFT_QA_DIRECT_SKY").as_deref()==Ok("1"))
}

fn seed_sky_impl<const SIDE_SEEDS:bool>(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    queue: &mut impl LightStack,
) {
    let table = class_table();
    // Coluna (x + z*16) ainda sem teto opaco acima.
    let mut open = [true; (CHUNK_SIZE * CHUNK_SIZE) as usize];
    let mut open_count = open.len();
    let mut direct_bottom=[0i32;(CHUNK_SIZE*CHUNK_SIZE) as usize];
    for section in (0..SECTIONS_PER_CHUNK).rev() {
        if open_count == 0 {
            break;
        }
        let summary = &summaries[section];
        let y0 = section as i32 * SECTION_HEIGHT;
        let y_top = y0 + SECTION_HEIGHT; // exclusivo
        if summary.all_non_opaque() {
            if open_count == open.len() {
                chunk.sky_light_mut()[section_range(section)].fill(MAX_LIGHT);
            } else {
                // Só as colunas abertas recebem céu direto aqui;
                // as fechadas esperam a propagação lateral.
                let sky = chunk.sky_light_mut();
                for (col, &is_open) in open.iter().enumerate() {
                    if is_open {
                        for y in y0..y_top {
                            sky[(y * CHUNK_SIZE * CHUNK_SIZE) as usize + col] = MAX_LIGHT;
                        }
                    }
                }
            }
            if section == 0 {
                // Coluna aberta até o fundo: semente no y=0.
                for (col, &is_open) in open.iter().enumerate() {
                    if is_open {
                        queue.push_cell((col as i32 % CHUNK_SIZE, 0, col as i32 / CHUNK_SIZE));
                    }
                }
            }
            continue;
        }
        if summary.all_opaque() {
            if SIDE_SEEDS {
                for (col,&is_open) in open.iter().enumerate(){if is_open{direct_bottom[col]=y_top;}}
            }
            // A célula aberta mais funda de cada coluna é a logo
            // acima desta seção (se existir dentro do mundo).
            if y_top < WORLD_HEIGHT {
                for (col, &is_open) in open.iter().enumerate() {
                    if is_open {
                        queue.push_cell((
                            col as i32 % CHUNK_SIZE,
                            y_top,
                            col as i32 / CHUNK_SIZE,
                        ));
                    }
                }
            }
            break;
        }
        // Seção mista: desce cada coluna aberta dentro dela.
        let (blocks, sky) = chunk.blocks_and_light_mut(true);
        for (col, is_open) in open.iter_mut().enumerate() {
            if !*is_open {
                continue;
            }
            let (lx, lz) = (col as i32 % CHUNK_SIZE, col as i32 / CHUNK_SIZE);
            for y in (y0..y_top).rev() {
                let i = Chunk::cell_index(lx, y, lz);
                if classify(table, blocks[i]).opaque {
                    if SIDE_SEEDS {direct_bottom[col]=y+1;}
                    // Semente: a célula aberta logo acima do teto
                    // (pode estar na seção de cima, já preenchida).
                    if y + 1 < WORLD_HEIGHT {
                        queue.push_cell((lx, y + 1, lz));
                    }
                    *is_open = false;
                    open_count -= 1;
                    break;
                }
                sky[i] = MAX_LIGHT;
                if y == 0 {
                    queue.push_cell((lx, 0, lz));
                }
            }
        }
    }
    if SIDE_SEEDS {
        // Uma coluna de 15 preenchida não é atravessada pela fila, pois
        // propagate só visita aumentos. Semeie apenas o intervalo de
        // diferença entre colunas vizinhas (não os 256*256 voxels).
        let (blocks,sky)=chunk.blocks_and_light_mut(true);
        for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE {
            let a=(x+z*CHUNK_SIZE) as usize;
            for (nx,nz) in [(x+1,z),(x,z+1)] {
                if nx>=CHUNK_SIZE||nz>=CHUNK_SIZE{continue;}
                let b=(nx+nz*CHUNK_SIZE) as usize;
                let (bottom,top,dx,dz)=match direct_bottom[a].cmp(&direct_bottom[b]){
                    std::cmp::Ordering::Less=>(direct_bottom[a],direct_bottom[b],nx,nz),
                    std::cmp::Ordering::Greater=>(direct_bottom[b],direct_bottom[a],x,z),
                    std::cmp::Ordering::Equal=>continue,
                };
                for y in bottom..top {
                    let i=Chunk::cell_index(dx,y,dz);
                    let class=classify(table,blocks[i]);
                    if class.opaque{continue;}
                    let incoming=MAX_LIGHT.saturating_sub(class.light_attenuation.max(1));
                    if incoming>sky[i] {sky[i]=incoming;queue.push_cell((dx,y,dz));}
                }
            }
        }}
    }
}

/// Emissivos: só varre seção que tem algum (resumo exato). Num
/// chunk típico é 0 ou 1 seção, não as 16.
fn seed_emissives(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    queue: &mut impl LightStack,
) {
    let table = class_table();
    for (section, summary) in summaries.iter().enumerate() {
        if summary.emissive == 0 {
            continue;
        }
        let (blocks, light) = chunk.blocks_and_light_mut(false);
        for i in section_range(section) {
            let emission = classify(table, blocks[i]).emission;
            if emission > 0 {
                light[i] = emission;
                let col = i % (CHUNK_SIZE * CHUNK_SIZE) as usize;
                let y = (i / (CHUNK_SIZE * CHUNK_SIZE) as usize) as i32;
                queue.push_cell((col as i32 % CHUNK_SIZE, y, col as i32 / CHUNK_SIZE));
            }
        }
    }
}

/// Sementes de borda: só o perímetro x/z do chunk pode receber luz
/// de fora (60 células por camada, não 256), e seção toda opaca
/// tem perímetro opaco — pula sem chamar o vizinho. As chamadas a
/// `border` são exatamente as mesmas células/direções do cálculo
/// célula a célula, incluindo y fora da faixa nas camadas extremas.
#[allow(clippy::too_many_arguments)]
fn seed_border<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    ox: i32,
    oz: i32,
    border: &F,
    sky_queue: &mut impl LightStack,
    block_queue: &mut impl LightStack,
) {
    let table = class_table();
    for (section, summary) in summaries.iter().enumerate() {
        if summary.all_opaque() {
            continue;
        }
        let y0 = section as i32 * SECTION_HEIGHT;
        // Agrupado por lado: todas as consultas de um lado caem no
        // mesmo chunk vizinho (a closure de `world.rs` faz lookup
        // por chamada; agrupar mantém o vizinho quente no cache).
        // Cantos entram no passe do eixo x, com as duas direções.
        for lx in [0, CHUNK_SIZE - 1] {
            for y in y0..y0 + SECTION_HEIGHT {
                for lz in 0..CHUNK_SIZE {
                    seed_border_cell(chunk, table, ox, oz, border, sky_queue, block_queue, lx, y, lz);
                }
            }
        }
        for lz in [0, CHUNK_SIZE - 1] {
            for y in y0..y0 + SECTION_HEIGHT {
                for lx in 1..CHUNK_SIZE - 1 {
                    seed_border_cell(chunk, table, ox, oz, border, sky_queue, block_queue, lx, y, lz);
                }
            }
        }
    }
}

/// Uma célula de perímetro recebendo luz de fora do chunk.
#[allow(clippy::too_many_arguments)]
fn seed_border_cell<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: &mut LightTarget<'_>,
    table: &[crate::chunk::BlockClass],
    ox: i32,
    oz: i32,
    border: &F,
    sky_queue: &mut impl LightStack,
    block_queue: &mut impl LightStack,
    lx: i32,
    y: i32,
    lz: i32,
) {
    let class = classify(table, chunk.blocks[Chunk::cell_index(lx, y, lz)]);
    if class.opaque {
        return;
    }
    let att = class.light_attenuation.max(1);
    // Só as direções que saem do chunk (1 no meio da face, 2 no
    // canto, +1 nas camadas extremas) — sem testar as 6 por célula.
    let mut dirs = [(0i32, 0i32, 0i32); 3];
    let mut n_dirs = 0;
    if lx == 0 {
        dirs[n_dirs] = (-1, 0, 0);
        n_dirs += 1;
    }
    if lx == CHUNK_SIZE - 1 {
        dirs[n_dirs] = (1, 0, 0);
        n_dirs += 1;
    }
    if lz == 0 {
        dirs[n_dirs] = (0, 0, -1);
        n_dirs += 1;
    }
    if lz == CHUNK_SIZE - 1 {
        dirs[n_dirs] = (0, 0, 1);
        n_dirs += 1;
    }
    if y == 0 {
        dirs[n_dirs] = (0, -1, 0);
        n_dirs += 1;
    }
    if y == WORLD_HEIGHT - 1 {
        dirs[n_dirs] = (0, 1, 0);
        n_dirs += 1;
    }
    for &(dx, dy, dz) in &dirs[..n_dirs] {
        let (nx, ny, nz) = (lx + dx, y + dy, lz + dz);
        let (_, nsky, nblock) = border(IVec3::new(ox + nx, ny, oz + nz));
        let i = Chunk::cell_index(lx, y, lz);
        let sky_in = nsky.saturating_sub(att);
        if sky_in > chunk.sky_light_mut()[i] {
            chunk.sky_light_mut()[i] = sky_in;
            sky_queue.push_cell((lx, y, lz));
        }
        let block_in = nblock.saturating_sub(att);
        if block_in > chunk.block_light_mut()[i] {
            chunk.block_light_mut()[i] = block_in;
            block_queue.push_cell((lx, y, lz));
        }
    }
}

fn propagate(chunk: &mut LightTarget<'_>, queue: &mut Vec<(i32, i32, i32)>, sky: bool) {
    let table = class_table();
    let (blocks, light) = chunk.blocks_and_light_mut(sky);
    while let Some((x, y, z)) = queue.pop() {
        let i = Chunk::cell_index(x, y, z);
        let level = light[i];
        if level <= 1 {
            continue;
        }
        for (dx, dy, dz) in DIRS {
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            if !Chunk::in_bounds(nx, ny, nz) {
                continue;
            }
            let nclass = classify(table, blocks[Chunk::cell_index(nx, ny, nz)]);
            if nclass.opaque {
                continue;
            }
            // Luz do céu descendo com 15 não perde nível (regra clássica);
            // todo o resto perde a atenuação do bloco de destino.
            let next = if sky && dy == -1 && level == MAX_LIGHT {
                MAX_LIGHT
            } else {
                level.saturating_sub(nclass.light_attenuation.max(1))
            };
            let ni = Chunk::cell_index(nx, ny, nz);
            if next > light[ni] {
                light[ni] = next;
                queue.push((nx, ny, nz));
            }
        }
    }
}

#[cfg(feature="qa-live-stream-telemetry")]
fn propagate_counted(chunk: &mut LightTarget<'_>, queue: &mut Vec<(i32, i32, i32)>, sky: bool) {
    let mut pops=0u64;let mut raises=0u64;
    let table = class_table();
    let (blocks, light) = chunk.blocks_and_light_mut(sky);
    while let Some((x, y, z)) = queue.pop() {
        pops+=1;
        let i = Chunk::cell_index(x, y, z);
        let level = light[i];
        if level <= 1 {
            continue;
        }
        for (dx, dy, dz) in DIRS {
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            if !Chunk::in_bounds(nx, ny, nz) {
                continue;
            }
            let nclass = classify(table, blocks[Chunk::cell_index(nx, ny, nz)]);
            if nclass.opaque {
                continue;
            }
            // Luz do céu descendo com 15 não perde nível (regra clássica);
            // todo o resto perde a atenuação do bloco de destino.
            let next = if sky && dy == -1 && level == MAX_LIGHT {
                MAX_LIGHT
            } else {
                level.saturating_sub(nclass.light_attenuation.max(1))
            };
            let ni = Chunk::cell_index(nx, ny, nz);
            if next > light[ni] {
                raises+=1;
                light[ni] = next;
                queue.push((nx, ny, nz));
            }
        }
    }
    crate::live_stream_telemetry::light_volume(if sky{8}else{10},pops);
    crate::live_stream_telemetry::light_volume(if sky{9}else{11},raises);
}

/// Brilho final de uma face a partir dos níveis de luz da célula em frente
/// a ela. `daylight` (0–1) é o quanto o céu está aceso na hora do dia:
/// de noite a luz do céu some, mas a de tocha/lava continua — é isso que
/// faz caverna e noite pedirem tocha, igual ao Minecraft.
/// Retorna multiplicador RGB (luz de bloco é quente, céu é neutro/frio).
pub fn face_brightness(sky: u8, block: u8, daylight: f32) -> [f32; 3] {
    // Curva não-linear: nível baixo ainda enxerga um pouco, nível alto
    // satura — evita caverna 100% preta e superfície estourada.
    let curve = |level: u8| -> f32 {
        let t = level as f32 / MAX_LIGHT as f32;
        0.06 + 0.94 * t.powf(1.6)
    };
    let sky_b = curve(sky) * daylight.clamp(0.0, 1.0);
    let block_b = curve(block);
    // Combina pegando o dominante por canal, com o calor da luz de bloco.
    [
        sky_b.max(block_b),
        sky_b.max(block_b * 0.82),
        sky_b.max(block_b * 0.58),
    ]
}
