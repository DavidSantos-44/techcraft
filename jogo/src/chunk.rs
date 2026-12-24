//! Chunk: coluna de 16×16 blocos com altura fixa.
//!
//! Armazenamento: `Vec<BlockId>` denso (u16 por bloco), índice
//! `x + z*16 + y*256` para varredura por camada ser sequencial na memória.
//! Com altura 256 são 128 KB de blocos + 128 KB de luz por chunk
//! (256 KB no total) — 13×13 chunks usam ~43 MB, bem abaixo do
//! orçamento. Compressão por paleta entra se um dia precisar; no save
//! já gravamos com RLE, então o arquivo fica pequeno.
//!
//! Coordenadas: o Y **interno** vai de 0 a 255; o Y **exibido** ao
//! jogador é `interno + WORLD_MIN_Y` (-64..192, como no Minecraft
//! moderno). Todo o motor trabalha no Y interno; só HUD/debug somam
//! o deslocamento.
//!
//! Cada seção de 16 de altura mantém um [`SectionSummary`] atualizado
//! em `set`/`from_blocks` (contagens exatas + máscara de IDs): é o que
//! permite meshing, luz e occlusion pularem seções vazias/opacas sem
//! varrer as 65 mil células do chunk — essencial agora que a altura
//! dobrou e metade do volume típico é céu vazio ou subsolo selado.

use std::sync::OnceLock;

use crate::block::{is_full_cube, BlockId, BlockRegistry, AIR};

pub const CHUNK_SIZE: i32 = 16;
/// Altura do mundo em blocos (Y interno 0..256).
pub const WORLD_HEIGHT: i32 = 256;
/// Y exibido correspondente ao Y interno 0: exibido = interno - 64.
pub const WORLD_MIN_Y: i32 = -64;
/// Altura dos mundos/saves antigos (antes da v8).
pub const LEGACY_WORLD_HEIGHT: i32 = 128;
/// Deslocamento aplicado ao Y interno de um save legado na migração:
/// bloco antigo em `y` (0..128) entra no mundo novo em `y + 96`
/// (exibido `y + 32`), deixando 96 blocos de subsolo novo embaixo e
/// 32 de céu novo em cima.
pub const MIGRATION_Y_OFFSET: i32 = 96;
/// Altura de uma seção (unidade de meshing/occlusion/resumo).
pub const SECTION_HEIGHT: i32 = 16;
/// Seções por chunk (256 / 16 = 16).
pub const SECTIONS_PER_CHUNK: usize = (WORLD_HEIGHT / SECTION_HEIGHT) as usize;
/// Células por seção (16×16×16).
pub const SECTION_VOLUME: usize =
    (CHUNK_SIZE * CHUNK_SIZE * SECTION_HEIGHT) as usize;
const VOLUME: usize = (CHUNK_SIZE * CHUNK_SIZE * WORLD_HEIGHT) as usize;

/// Classificação de um bloco para os resumos e para os caminhos
/// quentes (luz/meshing/conectividade): derivada uma única vez do
/// `BlockRegistry` canônico — o registry não tem API de mutação,
/// então toda instância é idêntica e a tabela estática é exata,
/// sem drift quando bloco novo entra na tabela de dados. ID
/// desconhecido (save de versão futura) classifica como ar, igual
/// a `BlockRegistry::get`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockClass {
    pub opaque: bool,
    pub emission: u8,
    pub light_attenuation: u8,
}

static CLASS_TABLE: OnceLock<Box<[BlockClass]>> = OnceLock::new();

/// Tabela estática de classificação, indexada por `BlockId.0`.
pub(crate) fn class_table() -> &'static [BlockClass] {
    CLASS_TABLE.get_or_init(|| {
        let registry = BlockRegistry::new();
        (0..registry.len())
            .map(|i| {
                let def = registry.get(BlockId(i as u16));
                BlockClass {
                    opaque: def.opaque,
                    emission: def.emission,
                    light_attenuation: def.light_attenuation,
                }
            })
            .collect::<Vec<_>>()
            .into_boxed_slice()
    })
}

/// Classificação de um ID (desconhecido = ar).
#[inline]
pub(crate) fn classify(table: &[BlockClass], id: BlockId) -> BlockClass {
    table.get(id.0 as usize).copied().unwrap_or_default()
}

/// Resumo de uma seção de 16×16×16, mantido pelo chunk.
///
/// As **contagens são exatas** (atualizadas a cada `set`). A
/// `id_mask` é um superconjunto dos IDs presentes: bit liga quando
/// um bloco entra e nunca desliga num `set` (desligar exigiria
/// contar por ID); ela só é recalculada do zero em `from_blocks`.
/// Quem usa a máscara para pular trabalho (ex.: "nenhum bloco com
/// modelo nesta seção") fica conservador com bit velho: no pior
/// caso não pula, nunca pula errado. IDs ≥ 1024 não cabem na
/// máscara e ligam `has_unknown_id`, que também bloqueia o skip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SectionSummary {
    /// Células não-ar.
    pub non_air: u16,
    /// Células opacas (bloqueiam luz e escondem face do vizinho).
    pub opaque: u16,
    /// Células emissivas (emission > 0).
    pub emissive: u16,
    /// Células de cubo cheio (`is_full_cube`), opacas ou não.
    pub full_cube: u16,
    /// Células opacas de cubo cheio: as únicas que o greedy desenha
    /// e que, cercadas de opaco, não geram face nenhuma.
    pub opaque_full_cube: u16,
    /// Superconjunto dos IDs que já estiveram na seção (ver acima).
    pub id_mask: [u64; 16],
    /// Maior palavra que já recebeu algum ID; evita percorrer cauda vazia.
    max_id_word:u8,
    /// Algum ID ≥ 1024 já passou pela seção (fora da máscara).
    pub has_unknown_id: bool,
}

impl SectionSummary {
    /// Seção só de ar: meshing vazio, conectividade total.
    pub fn is_empty(&self) -> bool {
        self.non_air == 0
    }
    /// Toda célula opaca: conectividade zero, sem luz direta.
    pub fn all_opaque(&self) -> bool {
        self.opaque as usize == SECTION_VOLUME
    }
    /// Nenhuma célula opaca: conectividade total, luz ambiente
    /// preenche a seção inteira de uma vez.
    pub fn all_non_opaque(&self) -> bool {
        self.opaque == 0
    }
    /// Algum ID da máscara satisfaz o predicado (conservador:
    /// pode incluir ID que já saiu da seção; ID fora da máscara
    /// conta como "talvez", ou seja, retorna `true`).
    pub fn any_id(&self, mut pred: impl FnMut(BlockId) -> bool) -> bool {
        if self.has_unknown_id {
            return true;
        }
        #[cfg(test)]
        let legacy=LEGACY_ID_MASK.with(std::cell::Cell::get);
        #[cfg(not(test))]
        let legacy=false;
        if legacy && self.id_mask[8..].iter().any(|&v|v!=0) {return true;}
        let end=if legacy {8}else{usize::from(self.max_id_word)+1};
        for (word, bits) in self.id_mask[..end].iter().enumerate() {
            let mut bits = *bits;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                if pred(BlockId((word * 64 + bit) as u16)) {
                    return true;
                }
                bits &= bits - 1;
            }
        }
        false
    }

    fn add(&mut self, table: &[BlockClass], id: BlockId, delta: i32) {
        let class = classify(table, id);
        let full = is_full_cube(id);
        let bump = |count: &mut u16, on: bool| {
            if on {
                *count = (*count as i32 + delta) as u16;
            }
        };
        bump(&mut self.non_air, !id.is_air());
        bump(&mut self.opaque, class.opaque);
        bump(&mut self.emissive, class.emission > 0);
        bump(&mut self.full_cube, full && !id.is_air());
        bump(&mut self.opaque_full_cube, class.opaque && full);
        if delta > 0 {
            let word=id.0 as usize/64;
            if word<self.id_mask.len() {
                self.id_mask[word] |= 1u64 << (id.0 % 64);
                self.max_id_word=self.max_id_word.max(word as u8);
            } else {
                self.has_unknown_id = true;
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    static LEGACY_ID_MASK:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}

/// Test-only: exact conservative behavior of the old 512-ID summary.
#[cfg(test)]
pub(crate) fn with_legacy_id_mask<R>(legacy:bool,f:impl FnOnce()->R)->R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self){LEGACY_ID_MASK.with(|x|x.set(self.0));}
    }
    let _restore=Restore(LEGACY_ID_MASK.with(|x|x.replace(legacy)));
    f()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }
    /// Chunk que contém a coordenada de mundo dada (divisão com piso,
    /// para coordenadas negativas caírem no chunk certo).
    pub fn from_world(x: i32, z: i32) -> Self {
        Self {
            x: x.div_euclid(CHUNK_SIZE),
            z: z.div_euclid(CHUNK_SIZE),
        }
    }
    pub fn origin(self) -> (i32, i32) {
        (self.x * CHUNK_SIZE, self.z * CHUNK_SIZE)
    }
    pub fn offset(self, dx: i32, dz: i32) -> Self {
        Self::new(self.x + dx, self.z + dz)
    }
    /// Distância de Chebyshev (em chunks): é a métrica do raio quadrado
    /// de carregamento, igual à render distance do Minecraft.
    pub fn chebyshev(self, o: Self) -> i32 {
        (self.x - o.x).abs().max((self.z - o.z).abs())
    }
    pub fn dist2(self, o: Self) -> i32 {
        let (dx, dz) = (self.x - o.x, self.z - o.z);
        dx * dx + dz * dz
    }
}

pub(crate) type RiverColumns = [u16; (CHUNK_SIZE * CHUNK_SIZE) as usize];

/// Cache por coluna apenas da altura sólida (não opacidade), com
/// -2 como "ainda não consultada"; -1 significa coluna sem sólido.
/// AtomicI16 preserva Send+Sync do Chunk; mutações exigem &mut Chunk.
/// Dois leitores podem calcular o mesmo resultado sem disputa de estado.
struct SurfaceCache([std::sync::atomic::AtomicI16;256]);
impl Default for SurfaceCache {
    fn default()->Self { Self(std::array::from_fn(|_|std::sync::atomic::AtomicI16::new(-2))) }
}
impl Clone for SurfaceCache {
    fn clone(&self)->Self { Self(std::array::from_fn(|i|std::sync::atomic::AtomicI16::new(
        self.0[i].load(std::sync::atomic::Ordering::Relaxed)))) }
}

#[cfg(test)]
struct QaEmissionStamp(std::sync::atomic::AtomicU64);
#[cfg(test)]
static QA_EMISSION_STAMP_NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
#[cfg(test)]
fn next_qa_emission_stamp()->Option<u64>{
    use std::sync::atomic::Ordering::Relaxed;
    let mut n=QA_EMISSION_STAMP_NEXT.load(Relaxed);
    loop{
        if n>=u64::MAX-1{return None;}
        match QA_EMISSION_STAMP_NEXT.compare_exchange_weak(n,n+1,Relaxed,Relaxed){
            Ok(_)=>return Some(n),Err(actual)=>n=actual,
        }
    }
}
#[cfg(test)]
impl Default for QaEmissionStamp{fn default()->Self{Self(std::sync::atomic::AtomicU64::new(0))}}
#[cfg(test)]
impl Clone for QaEmissionStamp{fn clone(&self)->Self{Self(std::sync::atomic::AtomicU64::new(self.0.load(std::sync::atomic::Ordering::Relaxed)))}}
#[cfg(test)]
impl QaEmissionStamp {
    fn get(&self)->Option<u64>{
        let n=self.0.load(std::sync::atomic::Ordering::Relaxed);(n!=0&&n!=u64::MAX).then_some(n)
    }
    fn pin(&self)->Option<u64>{
        use std::sync::atomic::Ordering::Relaxed;
        let current=self.0.load(Relaxed);
        if current==u64::MAX{return None;}
        if current!=0{return Some(current);}
        let next=next_qa_emission_stamp().unwrap_or(u64::MAX);
        let actual=match self.0.compare_exchange(0,next,Relaxed,Relaxed){Ok(_)=>next,Err(v)=>v};
        (actual!=0&&actual!=u64::MAX).then_some(actual)
    }
    // Untracked pure generation paga somente load QA. A partir do pin
    // cada mutação raw recebe revisão GLOBAL única, inclusive clones
    // que divergiram em paralelo; overflow envenena token para fail closed.
    fn changed(&self){
        use std::sync::atomic::Ordering::Relaxed;
        let n=self.0.load(Relaxed);
        if n!=0&&n!=u64::MAX{self.0.store(next_qa_emission_stamp().unwrap_or(u64::MAX),Relaxed);}
    }
}

#[derive(Clone)]
pub struct Chunk {
    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) ecos: Vec<u32>,
    // Proveniência positiva QA. Só ruínas geradas ou o rodapé CTS1
    // validado podem preencher; Chunk::set nunca concede invocação.
    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) gritadores_naturais: Vec<u32>,
    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) cidade_qa: bool,

    // Volatile proof: only a generated minor-structure stamp grants a
    // pending dispenser. A changed voxel loses the grant; from_blocks
    // never manufactures it. The ordinary DPR1 rows persist on save.
    natural_dispensers: Option<Box<Vec<crate::math::IVec3>>>,
    pub pos: ChunkPos,
    blocks: Vec<BlockId>,
    #[cfg(test)]
    qa_emission_raw_stamp:QaEmissionStamp,
    #[cfg(test)]
    qa_emission_light_stamp:QaEmissionStamp,
    surface: SurfaceCache,
    /// Proveniência de topo gerado: (Y << 4) | código, 0 = sem marca.
    /// Só ocupa 512 B no heap em chunks com canal corrente.
    river_columns: Option<Box<RiverColumns>>,
    /// Proveniência apenas de fontes criadas ao escavar o lençol na
    /// geração. Um bit por Y das 60 colunas do perímetro. Estado
    /// volátil para o aviso de vizinho; não entra no save nem malha.
    aquifer_perimeter: Option<Box<[u128; 60]>>,
    /// Luz do céu e luz de bloco por célula (0–15), calculadas em
    /// `light.rs`. Não vão para o save: são derivadas dos blocos.
    sky_light: Vec<u8>,
    block_light: Vec<u8>,
    /// Resumo por seção (ver [`SectionSummary`]), sempre em dia com
    /// `blocks`: `set` atualiza em O(1), `from_blocks` recalcula.
    sections: [SectionSummary; SECTIONS_PER_CHUNK],
    /// Tabela de classificação guardada no chunk para `set` não
    /// pagar o `OnceLock` a cada célula (geração chama `set` dezenas
    /// de milhares de vezes por chunk).
    class_table: &'static [BlockClass],
    /// Mudou desde o último meshing/save.
    pub dirty: bool,
    /// Foi editado pelo jogador (ou veio de um save). Chunk editado nunca é
    /// descartado pelo streaming nem regenerado por cima: ele fica guardado
    /// no mundo mesmo fora do raio ativo, e é o único tipo gravado no save
    /// (o resto a geração determinística recria igual).
    pub edited: bool,
    // Estado volátil de reabertura: só o decodificador de chunks
    // persistidos o popula. Não entra no arquivo nem no snapshot.
    pub(crate) reopened_flow_mask: u16,
    pub(crate) reopened_flow_cursor: u16,
}

impl Chunk {
    pub fn new(pos: ChunkPos) -> Self {
        // Seção de ar puro: máscara só com o bit do ar, igual ao que
        // `from_blocks` calcularia para o mesmo conteúdo.
        let mut empty = SectionSummary::default();
        empty.id_mask[0] = 1;
        Self {
            pos,
            natural_dispensers: None,
            #[cfg(feature="qa-cidade-ancestral")]
            ecos: Vec::new(),
            #[cfg(feature="qa-cidade-ancestral")]
            gritadores_naturais: Vec::new(),
            #[cfg(feature="qa-cidade-ancestral")]
            cidade_qa: false,
            blocks: vec![AIR; VOLUME],
            #[cfg(test)]
            qa_emission_raw_stamp:QaEmissionStamp::default(),
            #[cfg(test)]
            qa_emission_light_stamp:QaEmissionStamp::default(),
            surface: SurfaceCache::default(),
            river_columns: None,
            aquifer_perimeter: None,
            sky_light: vec![0; VOLUME],
            block_light: vec![0; VOLUME],
            sections: [empty; SECTIONS_PER_CHUNK],
            class_table: class_table(),
            dirty: true,
            edited: false,
            reopened_flow_mask: 0,
            reopened_flow_cursor: 0,
        }
    }

    #[inline]
    fn index(x: i32, y: i32, z: i32) -> usize {
        (x + z * CHUNK_SIZE + y * CHUNK_SIZE * CHUNK_SIZE) as usize
    }

    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) fn marcar_gritador_natural(&mut self,x:i32,y:i32,z:i32)->bool {
        if !Self::in_bounds(x,y,z)||self.get(x,y,z)!=crate::cidade_ancestral::GRITADOR{return false;}
        let i=Self::index(x,y,z) as u32;
        if let Err(j)=self.gritadores_naturais.binary_search(&i){self.gritadores_naturais.insert(j,i);}
        true
    }

    #[cfg(feature="qa-cidade-ancestral")]
    pub(crate) fn gritador_natural(&self,x:i32,y:i32,z:i32)->bool {
        Self::in_bounds(x,y,z)&&self.get(x,y,z)==crate::cidade_ancestral::GRITADOR
            && self.gritadores_naturais.binary_search(&(Self::index(x,y,z) as u32)).is_ok()
    }

    pub(crate) fn mark_natural_dispenser(&mut self, p: crate::math::IVec3) {
        let (ox,oz)=self.pos.origin();
        if !Self::in_bounds(p.x-ox,p.y,p.z-oz)
            || crate::dispenser::state(self.get(p.x-ox,p.y,p.z-oz)).is_none(){return;}
        let rows=self.natural_dispensers.get_or_insert_with(||Box::new(Vec::new()));
        if !rows.contains(&p){rows.push(p);}
    }
    pub(crate) fn natural_dispensers(&self)->impl Iterator<Item=crate::math::IVec3>+'_ {
        self.natural_dispensers.iter().flat_map(|rows|rows.iter().copied())
    }

    pub fn in_bounds(x: i32, y: i32, z: i32) -> bool {
        (0..CHUNK_SIZE).contains(&x)
            && (0..WORLD_HEIGHT).contains(&y)
            && (0..CHUNK_SIZE).contains(&z)
    }

    /// Coordenadas locais (0..16, 0..256, 0..16). Fora da faixa = ar.
    pub fn get(&self, x: i32, y: i32, z: i32) -> BlockId {
        if Self::in_bounds(x, y, z) {
            self.blocks[Self::index(x, y, z)]
        } else {
            AIR
        }
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, id: BlockId) {
        if Self::in_bounds(x, y, z) {
            let i = Self::index(x, y, z);
            let old = self.blocks[i];
            if old != id {
                if let Some(rows)=&mut self.natural_dispensers {
                    let (ox,oz)=self.pos.origin();
                    rows.retain(|p|*p!=crate::math::IVec3::new(ox+x,y,oz+z));
                    if rows.is_empty(){self.natural_dispensers=None;}
                }
                #[cfg(feature="qa-cidade-ancestral")]
                if old == crate::cidade_ancestral::GRITADOR {
                    if let Ok(j)=self.gritadores_naturais.binary_search(&(i as u32)) {
                        self.gritadores_naturais.remove(j);
                    }
                }
                #[cfg(feature="qa-cidade-ancestral")]
                if crate::cidade_ancestral::indexado(old) != crate::cidade_ancestral::indexado(id) {
                    match self.ecos.binary_search(&(i as u32)) {
                        Ok(j) => { self.ecos.remove(j); }
                        Err(j) => self.ecos.insert(j,i as u32),
                    }
                }
                let section = (y / SECTION_HEIGHT) as usize;
                let table = self.class_table;
                self.sections[section].add(table, old, -1);
                self.sections[section].add(table, id, 1);
                if let Some(cols) = self.river_columns.as_mut() {
                    let column = &mut cols[(x + z * CHUNK_SIZE) as usize];
                    if *column != 0 && (*column >> 4) as i32 == y {
                        *column = 0;
                        if cols.iter().all(|&code| code == 0) {
                            self.river_columns = None;
                        }
                    }
                }
                if old == crate::block::WATER && y < 128 {
                    if let Some(edge) = self.aquifer_perimeter.as_mut() {
                        if let Some(column) = Self::perimeter_index(x,z) {
                            edge[column] &= !(1 << y);
                        }
                    }
                }
                let cached=self.surface.0[(x+z*CHUNK_SIZE)as usize].get_mut();
                // Acima ou na superfície pode mudar o primeiro sólido;
                // abaixo não pode. Geração nova continua sem pré-calcular.
                if *cached != -2 && y >= i32::from(*cached) {*cached=-2;}
                self.blocks[i] = id;
                #[cfg(test)]
                self.qa_emission_raw_stamp.changed();
                self.dirty = true;
            }
        }
    }

    /// Mesmo resultado da busca descendente anterior e exato após edição.
    pub(crate) fn surface_height(&self,x:i32,z:i32,registry:&BlockRegistry)->i32{
        debug_assert!((0..CHUNK_SIZE).contains(&x)&&(0..CHUNK_SIZE).contains(&z));
        let cached=&self.surface.0[(x+z*CHUNK_SIZE)as usize];
        let value=cached.load(std::sync::atomic::Ordering::Relaxed);
        if value != -2 {return i32::from(value);}
        let mut top=-1;
        'sections: for (section,summary) in self.sections.iter().enumerate().rev(){
            if summary.non_air==0{continue;}
            let bottom=section as i32*SECTION_HEIGHT;
            for y in (bottom..bottom+SECTION_HEIGHT).rev(){
                if registry.get(self.get(x,y,z)).solid {top=y;break 'sections;}
            }
        }
        cached.store(top as i16,std::sync::atomic::Ordering::Relaxed);
        top
    }

    fn perimeter_index(x: i32, z: i32) -> Option<usize> {
        let index = match (x,z) {
            (x,0) => x,
            (x,15) => 16 + x,
            (0,z) => 31 + z,
            (15,z) => 45 + z,
            _ => return None,
        };
        Some(index as usize)
    }

    #[inline]
    pub(crate) fn mark_generated_aquifer(&mut self, x: i32, y: i32, z: i32) {
        // O lençol do Overworld fica abaixo de 128 (SEA_LEVEL=127).
        debug_assert!((0..128).contains(&y));
        if let Some(idx) = Self::perimeter_index(x,z) {
            self.aquifer_perimeter.get_or_insert_with(|| Box::new([0;60]))[idx] |= 1 << y;
        }
    }

    #[inline]
    pub(crate) fn generated_aquifer_border(&self, x: i32, y: i32, z: i32) -> bool {
        (0..128).contains(&y) && self.aquifer_perimeter.as_ref().is_some_and(|edge| {
            Self::perimeter_index(x,z).is_some_and(|idx| (edge[idx] & (1 << y)) != 0)
        })
    }

    pub(crate) fn aquifer_perimeter(&self) -> Option<&[u128; 60]> {
        self.aquifer_perimeter.as_deref()
    }

    pub(crate) fn restore_aquifer_column(&mut self, index: u8, mut mask: u128) -> bool {
        let (x,z) = match index as i32 {
            i @ 0..=15 => (i,0),
            i @ 16..=31 => (i-16,15),
            i @ 32..=45 => (0,i-31),
            i @ 46..=59 => (15,i-45),
            _ => return false,
        };
        if mask == 0 { return false; }
        let initial = mask;
        while mask != 0 {
            let y = mask.trailing_zeros() as i32;
            if self.get(x,y,z) != crate::block::WATER { return false; }
            mask &= mask-1;
        }
        self.aquifer_perimeter.get_or_insert_with(|| Box::new([0;60]))[usize::from(index)] = initial;
        true
    }

    pub(crate) fn mark_river_surface(&mut self, x: i32, y: i32, z: i32, code: u8) {
        if (1..=8).contains(&code)
            && crate::block::is_water(self.get(x, y, z))
        {
            let cols = self.river_columns.get_or_insert_with(|| Box::new([0; 256]));
            cols[(x + z * CHUNK_SIZE) as usize] = (y as u16) << 4 | code as u16;
        }
    }

    pub(crate) fn river_columns(&self) -> Option<&RiverColumns> {
        self.river_columns.as_deref()
    }

    pub fn river_surface_current(&self, x: i32, y: i32, z: i32) -> u8 {
        if Self::in_bounds(x, y, z) { river_code(self.river_columns(), [x, y, z]) } else { 0 }
    }

    #[cfg(test)]
    pub(crate) fn qa_pin_emission_stamp(&self)->Option<(u64,u64)>{Some((self.qa_emission_raw_stamp.pin()?,self.qa_emission_light_stamp.pin()?))}
    #[cfg(test)]
    pub(crate) fn qa_get_emission_stamp(&self)->Option<(u64,u64)>{Some((self.qa_emission_raw_stamp.get()?,self.qa_emission_light_stamp.get()?))}
    pub fn blocks(&self) -> &[BlockId] {
        &self.blocks
    }

    /// Resumos das 16 seções, em dia com os blocos.
    pub fn section_summaries(&self) -> &[SectionSummary; SECTIONS_PER_CHUNK] {
        &self.sections
    }

    /// Resumo de uma seção (0..16).
    pub fn section_summary(&self, section: usize) -> SectionSummary {
        self.sections[section]
    }

    /// Luz (céu, bloco) na célula local; fora da faixa = (15, 0), como
    /// céu aberto acima do mundo.
    pub fn light(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        if Self::in_bounds(x, y, z) {
            let i = Self::index(x, y, z);
            (self.sky_light[i], self.block_light[i])
        } else {
            (15, 0)
        }
    }

    pub fn sky_light_mut(&mut self) -> &mut [u8] {
        &mut self.sky_light
    }
    pub fn block_light_mut(&mut self) -> &mut [u8] {
        #[cfg(test)]
        self.qa_emission_light_stamp.changed();
        &mut self.block_light
    }
    /// Fatias de luz para leitura (snapshot copia por `copy_from_slice`).
    pub(crate) fn sky_light(&self) -> &[u8] {
        &self.sky_light
    }
    pub(crate) fn block_light(&self) -> &[u8] {
        &self.block_light
    }
    #[cfg(test)]
    pub(crate) fn qa_exchange_emitted(&mut self,next:&mut Vec<u8>){
        assert_eq!(next.len(),self.block_light.len());
        self.qa_emission_light_stamp.changed();
        std::mem::swap(&mut self.block_light,next);
    }
    pub(crate) fn exchange_light(&mut self, next: &mut (Vec<u8>, Vec<u8>)) {
        #[cfg(test)]
        self.qa_emission_light_stamp.changed();
        std::mem::swap(&mut self.sky_light, &mut next.0);
        std::mem::swap(&mut self.block_light, &mut next.1);
    }
    pub(crate) fn light_parts_mut(&mut self) -> (&[BlockId], &mut [u8], &mut [u8]) {
        #[cfg(test)]
        self.qa_emission_light_stamp.changed();
        (&self.blocks, &mut self.sky_light, &mut self.block_light)
    }
    /// Índice linear de uma célula local (mesma ordem de `blocks`).
    pub fn cell_index(x: i32, y: i32, z: i32) -> usize {
        Self::index(x, y, z)
    }

    pub fn from_blocks(pos: ChunkPos, blocks: Vec<BlockId>) -> Option<Self> {
        if blocks.len() == VOLUME {
            let table = class_table();
            let mut sections = [SectionSummary::default(); SECTIONS_PER_CHUNK];
            #[cfg(feature="qa-cidade-ancestral")]
            let mut ecos = Vec::new();
            let mut reopened_flow_mask = 0u16;
            for (i, &id) in blocks.iter().enumerate() {
                #[cfg(feature="qa-cidade-ancestral")]
                if crate::cidade_ancestral::indexado(id) { ecos.push(i as u32); }
                let section = i / SECTION_VOLUME;
                sections[section].add(table, id, 1);
                if reopened_flow_mask & (1 << section) == 0
                    && crate::block::fluid_info(id).is_some_and(|(_, level, _)| level > 0)
                {
                    reopened_flow_mask |= 1 << section;
                }
            }
            Some(Self {
                pos,
                natural_dispensers: None,
                #[cfg(feature="qa-cidade-ancestral")]
                ecos,
                #[cfg(feature="qa-cidade-ancestral")]
                gritadores_naturais: Vec::new(),
                #[cfg(feature="qa-cidade-ancestral")]
                cidade_qa: false,
                blocks,
                #[cfg(test)]
            qa_emission_raw_stamp:QaEmissionStamp::default(),
            #[cfg(test)]
            qa_emission_light_stamp:QaEmissionStamp::default(),
            surface: SurfaceCache::default(),
                river_columns: None,
                aquifer_perimeter: None,
                sky_light: vec![0; VOLUME],
                block_light: vec![0; VOLUME],
                sections,
                class_table: table,
                dirty: true,
                edited: true,
                reopened_flow_mask,
                reopened_flow_cursor: 0,
            })
        } else {
            None
        }
    }

    pub fn volume() -> usize {
        VOLUME
    }
}


#[inline]
pub(crate) fn river_code(cols: Option<&RiverColumns>, [x,y,z]: [i32; 3]) -> u8 {
    cols.map_or(0, |cols| {
        let packed = cols[(x + z * CHUNK_SIZE) as usize];
        if (packed >> 4) as i32 == y { (packed & 15) as u8 } else { 0 }
    })
}

#[cfg(test)]
mod dot_aquifero_perimetro {
    use super::*;
    use crate::block::{AIR, STONE, WATER};

    #[test]
    fn marca_apenas_fonte_gerada_na_costura_e_perde_ao_trocar_voxel() {
        let mut c = Chunk::new(ChunkPos::new(0,0));
        let mut count = 0;
        for z in 0..16 {for x in 0..16 {
            if let Some(i) = Chunk::perimeter_index(x,z) {
                assert!(i < 60);
                c.set(x,23,z,WATER);
                c.mark_generated_aquifer(x,23,z);
                count += 1;
            }
        }}
        assert_eq!(count,60);
        assert!(c.generated_aquifer_border(0,23,1));
        assert!(c.generated_aquifer_border(15,23,14));
        assert!(!c.generated_aquifer_border(5,23,7));
        c.set(7,245,7,STONE);
        c.edited = true;
        assert!(c.generated_aquifer_border(15,23,14));
        c.set(15,23,14,AIR);
        c.set(15,23,14,WATER);
        assert!(!c.generated_aquifer_border(15,23,14));
        assert!(c.generated_aquifer_border(0,23,1));
        assert!(!Chunk::from_blocks(c.pos,c.blocks().to_vec()).unwrap()
            .generated_aquifer_border(0,23,1));
    }
}


#[cfg(test)]
mod high_id_summary_tests {
    use super::*;
    use crate::block::{MAGENTA_GLASS,STONE,WATER,BlockId};
    #[test]
    fn high_ids_known_until_1024_without_false_negative() {
        let mut c=Chunk::new(ChunkPos::new(0,0));
        c.set(1,32,1,MAGENTA_GLASS);
        let summary=c.section_summary(2);
        assert!(!summary.has_unknown_id);
        assert!(summary.any_id(|id|id==MAGENTA_GLASS));
        assert!(!summary.any_id(|id|id==WATER));
        assert!(with_legacy_id_mask(true,||summary.any_id(|id|id==WATER)));
        c.set(2,32,1,WATER);
        c.set(2,32,1,STONE);
        assert!(c.section_summary(2).any_id(|id|id==WATER)); // super-set until rebuild
        let rebuilt=Chunk::from_blocks(c.pos,c.blocks().to_vec()).unwrap();
        assert!(!rebuilt.section_summary(2).any_id(|id|id==WATER));
        c.set(1,33,1,BlockId(1024));
        let unknown=c.section_summary(2);
        assert!(unknown.has_unknown_id);
        assert!(unknown.any_id(|_|false)); // fail-conservative outside mask.
        println!("SECTION_ID_MASK_OK known=1024 stale=1 rebuilt=1 unknown=1 bytes={}",std::mem::size_of::<SectionSummary>());
    }
}

#[cfg(test)]
#[test]
fn qa_emission_stamp_all_relevant_mutators(){
    let mut c=Chunk::new(ChunkPos::new(0,0));assert!(c.qa_get_emission_stamp().is_none());
    let a=c.qa_pin_emission_stamp().unwrap();assert_eq!(c.qa_pin_emission_stamp(),Some(a));
    let mut left=c.clone();let mut right=c.clone();assert_eq!(left.qa_get_emission_stamp(),Some(a));
    left.set(0,40,0,crate::block::STONE);right.set(0,40,0,crate::block::GLOWSTONE);
    assert_ne!(left.qa_get_emission_stamp(),right.qa_get_emission_stamp());assert_eq!(c.qa_get_emission_stamp(),Some(a));
    let before=left.qa_get_emission_stamp();left.set(0,40,0,crate::block::STONE);assert_eq!(left.qa_get_emission_stamp(),before);
    let before=c.qa_get_emission_stamp().unwrap();c.block_light_mut()[0]=1;let next=c.qa_get_emission_stamp().unwrap();assert_eq!(next.0,before.0);assert_ne!(next.1,before.1);
    let before=c.qa_get_emission_stamp();c.light_parts_mut().2[0]=2;assert_ne!(c.qa_get_emission_stamp(),before);
    let before=c.qa_get_emission_stamp();let mut draft=(vec![0;c.sky_light.len()],vec![0;c.block_light.len()]);c.exchange_light(&mut draft);assert_ne!(c.qa_get_emission_stamp(),before);
    let before=c.qa_get_emission_stamp();c.qa_exchange_emitted(&mut draft.1);assert_ne!(c.qa_get_emission_stamp(),before);
    let replaced=Chunk::from_blocks(c.pos,c.blocks().to_vec()).unwrap();assert!(replaced.qa_get_emission_stamp().is_none());
    let exhausted=QaEmissionStamp(std::sync::atomic::AtomicU64::new(u64::MAX));assert!(exhausted.get().is_none()&&exhausted.pin().is_none());
    println!("EMITTED_STAMP_MUTATORS_OK set=1 fork=1 noop=1 light_mut=1 parts=1 exchange=2 replaced=1 overflow=1");
}
