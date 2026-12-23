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

#[cfg(all(test,feature="experimental-natural-springs"))]
thread_local!{
    static QA_LIGHT_PROFILE:std::cell::Cell<Option<(usize,[f64;6])>>=const{std::cell::Cell::new(None)};
    static QA_BORDER_FAST:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}
#[cfg(all(test,feature="experimental-natural-springs"))]
pub(crate) fn qa_border_fast(value:bool){QA_BORDER_FAST.with(|p|p.set(value));}
#[cfg(all(test,feature="experimental-natural-springs"))]
pub(crate) fn qa_light_profile_values()->Option<(usize,[f64;6])>{QA_LIGHT_PROFILE.with(|p|p.get())}
#[cfg(all(test,feature="experimental-natural-springs"))]
pub(crate) fn qa_light_profile_start(){QA_LIGHT_PROFILE.with(|p|p.set(Some((0,[0.;6]))));}
#[cfg(all(test,feature="experimental-natural-springs"))]
pub(crate) fn qa_light_profile_finish()->(usize,[f64;6]){QA_LIGHT_PROFILE.with(|p|p.take().unwrap())}
#[cfg(all(test,feature="experimental-natural-springs"))]
fn qa_stamp(profile:bool)->Option<std::time::Instant>{profile.then(std::time::Instant::now)}
#[cfg(all(test,feature="experimental-natural-springs"))]
fn qa_ms(t:Option<std::time::Instant>)->f64{t.map_or(0.,|t|t.elapsed().as_secs_f64()*1000.)}

fn compute_light_into<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    mut chunk: LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    (ox, oz): (i32, i32),
    border: F,
    ambient_sky: Option<u8>,
    reset: bool,
) {
    #[cfg(all(test,feature="experimental-natural-springs"))]
    let (profile,mut phases)=(QA_LIGHT_PROFILE.with(|p|p.get().is_some()),[0.;6]);
    #[cfg(all(test,feature="experimental-natural-springs"))] let t=qa_stamp(profile);
    if reset {
        chunk.sky_light_mut().fill(0);
        chunk.block_light_mut().fill(0);
    }

    #[cfg(all(test,feature="experimental-natural-springs"))] {phases[0]=qa_ms(t);}
    #[cfg(all(test,feature="experimental-natural-springs"))] let t=qa_stamp(profile);
    // --- sementes ---
    // Pilha em vez de fila: o ponto fixo da propagação não depende
    // da ordem, e Vec como pilha é o caminho mais barato.
    let mut sky_queue: Vec<(i32, i32, i32)> = Vec::new();
    let mut block_queue: Vec<(i32, i32, i32)> = Vec::new();

    if let Some(ambient) = ambient_sky {
        seed_ambient(&mut chunk, summaries, ambient);
    } else {
        seed_sky(&mut chunk, summaries, &mut sky_queue);
    }

    #[cfg(all(test,feature="experimental-natural-springs"))] {phases[1]=qa_ms(t);}
    #[cfg(all(test,feature="experimental-natural-springs"))] let t=qa_stamp(profile);
    seed_emissives(&mut chunk, summaries, &mut block_queue);
    #[cfg(all(test,feature="experimental-natural-springs"))] {phases[2]=qa_ms(t);}
    #[cfg(all(test,feature="experimental-natural-springs"))] let t=qa_stamp(profile);
    seed_border(&mut chunk, summaries, ox, oz, &border, &mut sky_queue, &mut block_queue);
    #[cfg(all(test,feature="experimental-natural-springs"))] {phases[3]=qa_ms(t);}
    #[cfg(all(test,feature="experimental-natural-springs"))] let t=qa_stamp(profile);
    propagate(&mut chunk, &mut sky_queue, true);
    #[cfg(all(test,feature="experimental-natural-springs"))] {phases[4]=qa_ms(t);}
    #[cfg(all(test,feature="experimental-natural-springs"))] let t=qa_stamp(profile);
    propagate(&mut chunk, &mut block_queue, false);
    #[cfg(all(test,feature="experimental-natural-springs"))] {
        phases[5]=qa_ms(t);
        if profile{QA_LIGHT_PROFILE.with(|p|{let (count,mut totals)=p.get().unwrap();for i in 0..6{totals[i]+=phases[i];}p.set(Some((count+1,totals)));});}
    }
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
    queue: &mut Vec<(i32, i32, i32)>,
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
fn seed_emissives(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    queue: &mut Vec<(i32, i32, i32)>,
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
fn seed_border<F: Fn(IVec3) -> (BlockId, u8, u8)>(
    chunk: &mut LightTarget<'_>,
    summaries: &[SectionSummary; SECTIONS_PER_CHUNK],
    ox: i32,
    oz: i32,
    border: &F,
    sky_queue: &mut Vec<(i32, i32, i32)>,
    block_queue: &mut Vec<(i32, i32, i32)>,
) {
    #[cfg(all(test,feature="experimental-natural-springs"))]
    if QA_BORDER_FAST.with(|p|p.get()){
        return seed_border_fast(chunk,summaries,ox,oz,border,sky_queue,block_queue);
    }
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
    sky_queue: &mut Vec<(i32, i32, i32)>,
    block_queue: &mut Vec<(i32, i32, i32)>,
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

// Somente bancada A/B. Mesma iteração de perímetro, mesmas chamadas
// e ordem de sementes; elimina array temporário de 3 direções por voxel.
#[cfg(all(test,feature="experimental-natural-springs"))]
fn seed_border_fast<F:Fn(IVec3)->(BlockId,u8,u8)>(
    chunk:&mut LightTarget<'_>,summaries:&[SectionSummary;SECTIONS_PER_CHUNK],
    ox:i32,oz:i32,border:&F,sky_queue:&mut Vec<(i32,i32,i32)>,block_queue:&mut Vec<(i32,i32,i32)>
){
    let table=class_table();
    let mut cell=|lx:i32,y:i32,lz:i32|{
        let i=Chunk::cell_index(lx,y,lz);
        let class=classify(table,chunk.blocks[i]);if class.opaque{return;}
        let att=class.light_attenuation.max(1);
        let mut sky=chunk.sky[i];let mut block=chunk.block[i];
        let at=(lx,y,lz);
        let mut apply=|nx:i32,ny:i32,nz:i32|{
            let (_,ns,nb)=border(IVec3::new(ox+nx,ny,oz+nz));
            let ns=ns.saturating_sub(att);
            if ns>sky{sky=ns;sky_queue.push(at);}
            let nb=nb.saturating_sub(att);
            if nb>block{block=nb;block_queue.push(at);}
        };
        if lx==0{apply(-1,y,lz);}
        if lx==CHUNK_SIZE-1{apply(CHUNK_SIZE,y,lz);}
        if lz==0{apply(lx,y,-1);}
        if lz==CHUNK_SIZE-1{apply(lx,y,CHUNK_SIZE);}
        if y==0{apply(lx,-1,lz);}
        if y==WORLD_HEIGHT-1{apply(lx,WORLD_HEIGHT,lz);}
        chunk.sky[i]=sky;chunk.block[i]=block;
    };
    for (section,summary) in summaries.iter().enumerate(){
        if summary.all_opaque(){continue;}
        let y0=section as i32*SECTION_HEIGHT;
        for lx in [0,CHUNK_SIZE-1]{for y in y0..y0+SECTION_HEIGHT{for lz in 0..CHUNK_SIZE{cell(lx,y,lz);}}}
        for lz in [0,CHUNK_SIZE-1]{for y in y0..y0+SECTION_HEIGHT{for lx in 1..CHUNK_SIZE-1{cell(lx,y,lz);}}}
    }
}

#[cfg(all(test,feature="experimental-natural-springs"))]
#[test]
fn provider_border_seed_exact_calls_queues_and_buffers(){
    let mut queried=0usize;
    for pos in [crate::chunk::ChunkPos::new(-2,3),crate::chunk::ChunkPos::new(0,0),crate::chunk::ChunkPos::new(10,8)]{
        let terrain=crate::generation::generate_chunk(0,pos);let (ox,oz)=pos.origin();
        let block=terrain.blocks();
        let summary=terrain.section_summaries();
        let run=|fast:bool|{
            let mut sky=vec![0;block.len()];let mut blocklight=vec![0;block.len()];
            // Céu parcial não-zero e sementes de bloco variadas.
            for i in (0..sky.len()).step_by(19){sky[i]=7;blocklight[i]=3;}
            let mut sq=vec![(0,0,0)];let mut bq=vec![(1,1,1)];
            let calls=std::cell::RefCell::new(Vec::new());
            let border=|p:IVec3|{
                calls.borrow_mut().push(p);
                (crate::block::AIR,((p.x*7+p.y*3+p.z*11).rem_euclid(16))as u8,((p.x*3+p.y*11+p.z*5).rem_euclid(16))as u8)
            };
            let mut target=LightTarget{blocks:block,sky:&mut sky,block:&mut blocklight};
            if fast{seed_border_fast(&mut target,summary,ox,oz,&border,&mut sq,&mut bq);}
            else{seed_border(&mut target,summary,ox,oz,&border,&mut sq,&mut bq);}
            (sky,blocklight,sq,bq,calls.into_inner())
        };
        let a=run(false);let b=run(true);assert_eq!(a,b);queried+=a.4.len();
    }
    assert!(queried>0);
    println!("SPRING_BORDER_EXACT_OK chunks=3 queries={queried} buffers=6 queues=6 identical=1");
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
