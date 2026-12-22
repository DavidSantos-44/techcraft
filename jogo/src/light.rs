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

fn compute_light_into<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    (ox, oz): (i32, i32),
    border: F,
    ambient_sky: Option<u8>,
    reset: bool,
) {
    #[cfg(all(test,feature="qa-light-bound"))]
    if let Some(mode)=APP_LIGHT_MODE.with(|c|c.get()){
        return match mode {
            0=>compute_light_queued::<_,Vec<(i32,i32,i32)>>(chunk,summaries,(ox,oz),border,ambient_sky,reset),
            3=>compute_light_queued::<_,LinearBoundQueue>(chunk,summaries,(ox,oz),border,ambient_sky,reset),
            _=>unreachable!("modo QA luz"),
        };
    }
    #[cfg(feature="qa-light-bound")]
    if bound_enabled() {
        if linear_enabled(){return compute_light_queued::<_,LinearBoundQueue>(chunk,summaries,(ox,oz),border,ambient_sky,reset);}
        return compute_light_queued::<_,BoundQueue>(chunk,summaries,(ox,oz),border,ambient_sky,reset);
    }
    #[cfg(feature="qa-light-linear")]
    if linear_enabled() {
        return compute_light_queued::<_,LinearQueue>(chunk,summaries,(ox,oz),border,ambient_sky,reset);
    }
    compute_light_queued::<_,Vec<(i32,i32,i32)>>(chunk,summaries,(ox,oz),border,ambient_sky,reset);
}

#[cfg(all(test,feature="qa-light-bound"))]
thread_local!{static APP_LIGHT_MODE:std::cell::Cell<Option<u8>>=const{std::cell::Cell::new(None)};}
#[cfg(all(test,feature="qa-light-bound"))]
pub(crate) fn qa_replace_light_mode(mode:Option<u8>)->Option<u8>{APP_LIGHT_MODE.with(|c|c.replace(mode))}
#[cfg(feature="qa-light-linear")]
fn linear_enabled()->bool {
    static FLAG:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *FLAG.get_or_init(||std::env::var_os("TECHCRAFT_PERF_LIGHT_LINEAR").as_deref()==Some(std::ffi::OsStr::new("1")))
}

#[cfg(feature="qa-light-bound")]
fn bound_enabled()->bool {
    static FLAG:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *FLAG.get_or_init(||std::env::var_os("TECHCRAFT_PERF_LIGHT_BOUND").as_deref()==Some(std::ffi::OsStr::new("1")))
}
#[cfg(feature="qa-light-bound")]
#[derive(Default)]
struct BoundQueue(Vec<(i32,i32,i32)>);
#[cfg(feature="qa-light-bound")]
impl LightQueue for BoundQueue {
    #[inline] fn push(&mut self,cell:(i32,i32,i32)){self.0.push(cell);}
    fn propagate(&mut self,chunk:&mut LightTarget<'_>,sky:bool){propagate_bound(chunk,&mut self.0,sky);}
}
trait LightQueue:Default {
    fn push(&mut self,cell:(i32,i32,i32));
    fn propagate(&mut self,chunk:&mut LightTarget<'_>,sky:bool);
}
impl LightQueue for Vec<(i32,i32,i32)> {
    #[inline] fn push(&mut self,cell:(i32,i32,i32)){Vec::push(self,cell)}
    fn propagate(&mut self,chunk:&mut LightTarget<'_>,sky:bool){propagate(chunk,self,sky)}
}
#[cfg(feature="qa-light-linear")]
#[derive(Default)]
struct LinearQueueImpl<const EARLY:bool>(Vec<u32>);
#[cfg(feature="qa-light-linear")]
type LinearQueue=LinearQueueImpl<false>;
#[cfg(feature="qa-light-bound")]
type LinearBoundQueue=LinearQueueImpl<true>;
#[cfg(feature="qa-light-linear")]
impl<const EARLY:bool> LightQueue for LinearQueueImpl<EARLY> {
    #[inline] fn push(&mut self,(x,y,z):(i32,i32,i32)){self.0.push(Chunk::cell_index(x,y,z) as u32)}
    fn propagate(&mut self,chunk:&mut LightTarget<'_>,sky:bool){
        const SIDE:usize=CHUNK_SIZE as usize;
        const LAYER:usize=SIDE*SIDE;
        let table=class_table();
        let (blocks,light)=chunk.blocks_and_light_mut(sky);
        while let Some(index)=self.0.pop(){
            let i=index as usize;
            let level=light[i];
            if level<=1{continue;}
            let x=i%SIDE;let z=i/SIDE%SIDE;let y=i/LAYER;
            // Mesmo sentido e ordem da pilha antiga: +X,-X,+Y,-Y,+Z,-Z.
            // Não criar índice fora da dimensão, incluindo os quatro cantos.
            let mut visit=|ni:usize,down:bool|{
                if EARLY {
                    let upper=if sky&&down&&level==MAX_LIGHT{MAX_LIGHT}else{level-1};
                    if light[ni]>=upper{return;}
                }
                let nclass=classify(table,blocks[ni]);
                if nclass.opaque{return;}
                let next=if sky&&down&&level==MAX_LIGHT{MAX_LIGHT}else{level.saturating_sub(nclass.light_attenuation.max(1))};
                if next>light[ni]{light[ni]=next;self.0.push(ni as u32);}
            };
            if x+1<SIDE{visit(i+1,false);}
            if x>0{visit(i-1,false);}
            if y+1<WORLD_HEIGHT as usize{visit(i+LAYER,false);}
            if y>0{visit(i-LAYER,true);}
            if z+1<SIDE{visit(i+SIDE,false);}
            if z>0{visit(i-SIDE,false);}
        }
    }
}

fn compute_light_queued<F: Fn(IVec3) -> (BlockId, u8, u8), Q:LightQueue>(
    mut chunk: LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    (ox, oz): (i32, i32),
    border: F,
    ambient_sky: Option<u8>,
    reset: bool,
) {
    if reset {
        chunk.sky_light_mut().fill(0);
        chunk.block_light_mut().fill(0);
    }

    // --- sementes ---
    // Pilha em vez de fila: o ponto fixo da propagação não depende
    // da ordem, e Vec como pilha é o caminho mais barato.
    let mut sky_queue=Q::default();
    let mut block_queue=Q::default();

    if let Some(ambient) = ambient_sky {
        seed_ambient(&mut chunk, summaries, ambient);
    } else {
        seed_sky(&mut chunk, summaries, &mut sky_queue);
    }

    seed_emissives(&mut chunk, summaries, &mut block_queue);
    seed_border(&mut chunk, summaries, ox, oz, &border, &mut sky_queue, &mut block_queue);

    sky_queue.propagate(&mut chunk,true);
    block_queue.propagate(&mut chunk,false);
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
fn seed_sky<Q:LightQueue>(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    queue: &mut Q,
) {
    let table = class_table();
    // Coluna (x + z*16) ainda sem teto opaco acima.
    let mut open = [true; (CHUNK_SIZE * CHUNK_SIZE) as usize];
    let mut open_count = open.len();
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
                        queue.push((col as i32 % CHUNK_SIZE, 0, col as i32 / CHUNK_SIZE));
                    }
                }
            }
            continue;
        }
        if summary.all_opaque() {
            // A célula aberta mais funda de cada coluna é a logo
            // acima desta seção (se existir dentro do mundo).
            if y_top < WORLD_HEIGHT {
                for (col, &is_open) in open.iter().enumerate() {
                    if is_open {
                        queue.push((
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
                    // Semente: a célula aberta logo acima do teto
                    // (pode estar na seção de cima, já preenchida).
                    if y + 1 < WORLD_HEIGHT {
                        queue.push((lx, y + 1, lz));
                    }
                    *is_open = false;
                    open_count -= 1;
                    break;
                }
                sky[i] = MAX_LIGHT;
                if y == 0 {
                    queue.push((lx, 0, lz));
                }
            }
        }
    }
}

/// Emissivos: só varre seção que tem algum (resumo exato). Num
/// chunk típico é 0 ou 1 seção, não as 16.
fn seed_emissives<Q:LightQueue>(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    queue: &mut Q,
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
                queue.push((col as i32 % CHUNK_SIZE, y, col as i32 / CHUNK_SIZE));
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
fn seed_border<F: Fn(IVec3) -> (BlockId, u8, u8), Q:LightQueue>(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    ox: i32,
    oz: i32,
    border: &F,
    sky_queue: &mut Q,
    block_queue: &mut Q,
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
fn seed_border_cell<F: Fn(IVec3) -> (BlockId, u8, u8), Q:LightQueue>(
    chunk: &mut LightTarget<'_>,
    table: &[crate::chunk::BlockClass],
    ox: i32,
    oz: i32,
    border: &F,
    sky_queue: &mut Q,
    block_queue: &mut Q,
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
            sky_queue.push((lx, y, lz));
        }
        let block_in = nblock.saturating_sub(att);
        if block_in > chunk.block_light_mut()[i] {
            chunk.block_light_mut()[i] = block_in;
            block_queue.push((lx, y, lz));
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

#[cfg(feature="qa-light-bound")]
fn propagate_bound(chunk: &mut LightTarget<'_>, queue: &mut Vec<(i32, i32, i32)>, sky: bool) {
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
            let ni=Chunk::cell_index(nx,ny,nz);
            // Se nem a melhor atenuação possível melhora a luz existente,
            // classificação/atenuação não pode causar push ou escrita.
            let upper=if sky&&dy==-1&&level==MAX_LIGHT{MAX_LIGHT}else{level-1};
            if light[ni]>=upper{continue;}
            let nclass = classify(table, blocks[ni]);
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
            if next > light[ni] {
                light[ni] = next;
                queue.push((nx, ny, nz));
            }
        }
    }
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

#[cfg(all(test,feature="qa-light-linear"))]
mod linear_tests {
    use super::*;
    use crate::{block::{AIR,GLOWSTONE,STONE,WATER,TORCH},chunk::ChunkPos,dimension::Dimension,generation::generate_chunk_for};
    use std::{cell::RefCell,time::Instant,hint::black_box};

    type Pair=(Vec<u8>,Vec<u8>);
    struct Case {chunk:Chunk, neighbors:[Chunk;4],ambient:Option<u8>}
    impl Case{
        fn new(dimension:Dimension,seed:u64,pos:ChunkPos)->Self{
            let chunk=generate_chunk_for(dimension,seed,pos);
            let neighbors=[(1,0),(-1,0),(0,1),(0,-1)].map(|(dx,dz)|{
                let mut c=generate_chunk_for(dimension,seed,pos.offset(dx,dz));
                compute_chunk_light_ambient(&mut c,&BlockRegistry::new(),|_|(AIR,0,0),dimension.ambient_sky_light());
                c
            });
            Self{chunk,neighbors,ambient:dimension.ambient_sky_light()}
        }
        fn border(&self,p:IVec3)->(BlockId,u8,u8){
            let cp=ChunkPos::from_world(p.x,p.z);let pos=self.chunk.pos;
            let n=match(cp.x-pos.x,cp.z-pos.z){(1,0)=>0,(-1,0)=>1,(0,1)=>2,(0,-1)=>3,_=>return(AIR,self.ambient.unwrap_or(0),0)};
            if !(0..WORLD_HEIGHT).contains(&p.y){return (AIR,0,0)}
            let lx=p.x.rem_euclid(CHUNK_SIZE);let lz=p.z.rem_euclid(CHUNK_SIZE);
            let (sky,block)=self.neighbors[n].light(lx,p.y,lz);
            (self.neighbors[n].get(lx,p.y,lz),sky,block)
        }
        fn run<Q:LightQueue>(&self,d:&mut Pair,trace:Option<&RefCell<Vec<IVec3>>>){
            let (sky,block)=d;
            compute_light_queued::<_,Q>(LightTarget{blocks:self.chunk.blocks(),sky,block},
                self.chunk.section_summaries(),self.chunk.pos.origin(),
                |p|{if let Some(t)=trace{t.borrow_mut().push(p);}self.border(p)},self.ambient,true);
        }
        fn pair(&self)->Pair{(vec![0;self.chunk.blocks().len()],vec![0;self.chunk.blocks().len()])}
    }
    fn cases()->Vec<Case>{
        let mut cases=Vec::new();
        for dim in [Dimension::Overworld,Dimension::Infernal,Dimension::Final]{
            for (seed,pos) in [(7,ChunkPos::new(0,0)),(10972397103727567392,ChunkPos::new(23,-15)),(23,ChunkPos::new(-1,1))]{
                cases.push(Case::new(dim,seed,pos));
            }
        }
        // Vão de caverna artificial cruza costura, água e emissivos.
        let mut c=Case::new(Dimension::Overworld,23,ChunkPos::new(-1,-1));
        c.neighbors=[(1,0),(-1,0),(0,1),(0,-1)].map(|(dx,dz)|Chunk::new(c.chunk.pos.offset(dx,dz)));
        for y in 30..45{for z in 0..16{for x in 0..16{
            c.chunk.set(x,y,z,if y==30||y==44{STONE}else if y<36&&x<8{WATER}else{AIR});
        }}}
        for (x,y,z,block) in [(15,38,8,GLOWSTONE),(0,40,0,TORCH),(15,WORLD_HEIGHT-1,15,GLOWSTONE)]{c.chunk.set(x,y,z,block);}
        cases.push(c);
        cases
    }
    #[test]
    fn linear_light_bytes_border_order_and_removal(){
        let mut cases=cases();let mut matched=0;let mut calls=0;
        for c in &cases{
            let (mut a,mut b)=(c.pair(),c.pair());
            let (ta,tb)=(RefCell::new(Vec::new()),RefCell::new(Vec::new()));
            c.run::<Vec<(i32,i32,i32)>>(&mut a,Some(&ta));c.run::<LinearQueue>(&mut b,Some(&tb));
            assert_eq!(a,b);assert_eq!(ta,tb);calls+=ta.borrow().len();matched+=a.0.len()*2;
            // Recompute over old channels, no stale light from reused buffers.
            b.0.fill(7);b.1.fill(15);c.run::<LinearQueue>(&mut b,None);assert_eq!(a,b);
        }
        let c=cases.last_mut().unwrap();let mut a=c.pair();let mut b=c.pair();
        c.run::<LinearQueue>(&mut b,None);let near=Chunk::cell_index(14,38,8);
        assert_eq!(b.1[near],14);
        c.chunk.set(15,38,8,AIR);
        c.run::<Vec<(i32,i32,i32)>>(&mut a,None);c.run::<LinearQueue>(&mut b,None);
        assert_eq!(a,b);assert_eq!(b.1[near],0);
        println!("LIGHT_LINEAR_EXACT_OK cases=10 removal=1 water=1 dimensions=3 border_calls={calls} matched_bytes={matched}");
    }
    #[cfg(feature="qa-light-bound")]
    #[test]
    fn bound_light_exact_four_modes(){
        let mut cases=cases();let mut bytes=0;let mut count=0;
        for pass in 0..2{
            if pass==1{cases.last_mut().unwrap().chunk.set(15,38,8,AIR);}
            for c in &cases{
                let (mut a,mut b,mut d,mut e)=(c.pair(),c.pair(),c.pair(),c.pair());
                c.run::<Vec<(i32,i32,i32)>>(&mut a,None);
                c.run::<LinearQueue>(&mut b,None);
                c.run::<BoundQueue>(&mut d,None);
                c.run::<LinearBoundQueue>(&mut e,None);
                assert_eq!(a,b);assert_eq!(a,d);assert_eq!(a,e);
                bytes+=a.0.len()*2;count+=1;
                if pass==1&&count==20{assert_eq!(e.1[Chunk::cell_index(14,38,8)],0);}
            }
        }
        println!("LIGHT_BOUND_FOUR_EXACT_OK cases={count} modes=4 bytes={bytes} removal=1");
    }
    #[cfg(feature="qa-light-bound")]
    #[test]
    #[ignore="release CPU benchmark"]
    fn bound_light_bench_real_four(){
        let cases=cases();
        fn time<Q:LightQueue>(c:&Case,b:&mut Pair)->f64 {
            let t=Instant::now();c.run::<Q>(b,None);black_box(b);t.elapsed().as_secs_f64()*1000.
        }
        for (i,c) in cases.iter().enumerate(){
            let mut pairs=std::array::from_fn::<_,4,_>(|_|c.pair());
            let mut samples=std::array::from_fn::<_,4,_>(|_|Vec::new());
            for j in 0..44{
                for k in 0..4{
                    let n=(j+k)%4;
                    let ms=match n{0=>time::<Vec<(i32,i32,i32)>>(c,&mut pairs[n]),1=>time::<LinearQueue>(c,&mut pairs[n]),2=>time::<BoundQueue>(c,&mut pairs[n]),_=>time::<LinearBoundQueue>(c,&mut pairs[n])};
                    if j>=4{samples[n].push(ms);}
                }
                for n in 1..4{assert_eq!(pairs[0],pairs[n]);}
            }
            for (n,v) in samples.iter_mut().enumerate(){
                v.sort_by(f64::total_cmp);
                println!("LIGHT_BOUND_CPU case={i} mode={n} p50={:.4} p95={:.4}",v[19],v[37]);
            }
        }
    }
    #[test]
    #[ignore="release CPU benchmark"]
    fn linear_light_bench_real(){
        let cases=cases();
        for (i,c) in cases.iter().enumerate(){
            let mut a=c.pair();let mut b=c.pair();let(mut ta,mut tb)=(Vec::new(),Vec::new());
            for j in 0..44 {
                let mut old=||{let t=Instant::now();c.run::<Vec<(i32,i32,i32)>>(&mut a,None);black_box(&a);t.elapsed().as_secs_f64()*1000.};
                let mut new=||{let t=Instant::now();c.run::<LinearQueue>(&mut b,None);black_box(&b);t.elapsed().as_secs_f64()*1000.};
                let (x,y)=if j%2==0{(old(),new())}else{let y=new();(old(),y)};
                if j>=4{ta.push(x);tb.push(y);}
                assert_eq!(a,b);
            }
            let p=|v:&mut Vec<f64>|{v.sort_by(f64::total_cmp);(v[19],v[37])};
            let (a50,a95)=p(&mut ta);let(b50,b95)=p(&mut tb);
            println!("LIGHT_LINEAR_CPU case={i} p50_old={a50:.4} p50_new={b50:.4} p95_old={a95:.4} p95_new={b95:.4}");
        }
    }
}
