//! Presets gráficos e medição de frame (lógica pura, sem GPU).
//!
//! Três presets pensados para o PC do David (Ryzen 5 5600H, GTX 1650
//! 4 GB): **Leve** corta raio/sombra para máxima folga, **Bonito** é o
//! alvo (visual Bedrock/Dungeons, meta >120 FPS: raio 6 e sombra
//! 1280/64 — a combinação raio 7 + sombra 1536/80 derrubou o FPS real
//! dele de 147-180 para ~100 em 2026-12-12) e **Ultra** exagera raio e
//! sombra para print/teste. Trocar de preset em
//! jogo (tecla P) ajusta raio de streaming, névoa, saturação, sombra
//! e os orçamentos de meshing/upload por frame — nenhum
//! preset exige remesh, só o raio maior carrega chunks novos pelo
//! streaming normal.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsPreset {
    Leve,
    Bonito,
    Ultra,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphicsSettings {
    /// Raio de chunks ativos (quadrado 2*raio+1).
    pub radius: i32,
    /// Névoa começa nesta fração do raio (em blocos).
    pub fog_start_frac: f32,
    /// Névoa fecha nesta fração do raio (antes da borda = sem pop).
    pub fog_end_frac: f32,
    /// Saturação da cor no shader (1.0 = neutro).
    pub saturation: f32,
    /// Resolução do shadow map do sol; 0 = sombra desligada.
    pub shadow_resolution: u32,
    /// Raio (blocos) ao redor do jogador coberto pela sombra.
    pub shadow_distance: f32,
    /// Força da sombra sobre a luz do céu (0..1).
    pub shadow_strength: f32,
    /// Amplitude do balanço de vento em folhas/plantas no vertex
    /// shader (0 = desligado; 1 = amplitude de referência do Bonito).
    /// Vai para `anim_params.x` do Uniforms do mundo.
    pub wind_sway: f32,
    /// Teto de partículas vivas simultâneas (chuva, quebra de bloco,
    /// etc.); quem emite descarta as mais antigas ao passar do teto.
    pub particle_cap: usize,
    /// Cobertura de nuvens do shader de céu (0 = céu limpo, 1 =
    /// totalmente nublado). Vai para `sun_dir.w` do SkyUniforms.
    pub cloud_amount: f32,
    /// Occlusion culling por seção ligado.
    pub occlusion_culling: bool,
    /// Teto de trabalhos de meshing em voo nas threads.
    pub mesh_in_flight: usize,
    /// Chunks de mesh enviados à GPU por frame (orçamento de upload).
    pub upload_budget: usize,
}


/// Filtro de amostragem, espelho puro do `wgpu::FilterMode` para a
/// configuracao poder ser testada sem GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamplerFilter {
    Nearest,
    Linear,
}

/// Configuracao pura de um sampler. A regra do wgpu que derrubou o
/// jogo no Windows do David em 2026-12-12: com `anisotropy_clamp`
/// diferente de 1, TODOS os filtros (mag, min e mipmap) precisam ser
/// `Linear`. O atlas usa `Nearest` para a textura pixelada ficar
/// nitida, entao a anisotropia dele e sempre 1, em qualquer preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SamplerConfig {
    pub mag_filter: SamplerFilter,
    pub min_filter: SamplerFilter,
    pub mipmap_filter: SamplerFilter,
    pub anisotropy_clamp: u16,
}

impl SamplerConfig {
    /// Combinacao aceita pela validacao do wgpu.
    pub fn is_valid_wgpu(&self) -> bool {
        if self.anisotropy_clamp == 0 || self.anisotropy_clamp > 16 {
            return false;
        }
        self.anisotropy_clamp == 1
            || (self.mag_filter == SamplerFilter::Linear
                && self.min_filter == SamplerFilter::Linear
                && self.mipmap_filter == SamplerFilter::Linear)
    }
}

impl GraphicsSettings {
    /// Sampler do atlas pixelado: Nearest para nao borrar, anisotropia
    /// 1 (obrigatorio com Nearest). Igual nos tres presets de proposito.
    pub fn atlas_sampler(&self) -> SamplerConfig {
        SamplerConfig {
            mag_filter: SamplerFilter::Nearest,
            min_filter: SamplerFilter::Nearest,
            mipmap_filter: SamplerFilter::Linear,
            anisotropy_clamp: 1,
        }
    }

    /// Sampler de comparacao do shadow map: tudo Linear, anisotropia 1.
    pub fn shadow_sampler(&self) -> SamplerConfig {
        SamplerConfig {
            mag_filter: SamplerFilter::Linear,
            min_filter: SamplerFilter::Linear,
            mipmap_filter: SamplerFilter::Linear,
            anisotropy_clamp: 1,
        }
    }
}


impl GraphicsSettings {
    /// Chunks ativos no quadrado do raio: (2r+1)^2. É o multiplicador
    /// de draws/quads/streaming — raio 7 são 225, raio 6 são 169.
    pub fn chunk_count(&self) -> usize {
        let side = (2 * self.radius + 1).max(0) as usize;
        side * side
    }

    /// Teto de draws de seção por frame (opaco + translúcido + sombra,
    /// 16 seções por chunk na altura 256) antes de frustum/occlusion.
    pub fn section_draw_upper_bound(&self) -> usize {
        let passes = if self.shadow_resolution > 0 { 3 } else { 2 };
        self.chunk_count() * 16 * passes
    }

    /// Texels do shadow map (0 = desligada): custo de rasterização do
    /// passe de sombra escala com isto.
    pub fn shadow_texels(&self) -> u64 {
        self.shadow_resolution as u64 * self.shadow_resolution as u64
    }

    /// Tamanho de um texel da sombra em blocos (menor = sombra mais
    /// nítida). Bonito 1280/64 = 0,10; o antigo 1024/64 era 0,125.
    pub fn shadow_texel_world(&self) -> f32 {
        if self.shadow_resolution == 0 {
            0.0
        } else {
            self.shadow_distance * 2.0 / self.shadow_resolution as f32
        }
    }

    pub fn fog_start_blocks(&self) -> f32 {
        self.radius as f32 * 16.0 * self.fog_start_frac
    }

    pub fn fog_end_blocks(&self) -> f32 {
        self.radius as f32 * 16.0 * self.fog_end_frac
    }

    /// Fator de névoa (0..1) a `dist` blocos, espelho puro da curva do
    /// shader (`pow(smoothstep(início, fim, dist), 1.35)`): o expoente
    /// atrasa a lavagem no meio-termo sem abrir a borda do raio.
    pub fn fog_factor_at(&self, dist: f32) -> f32 {
        let (start, end) = (self.fog_start_blocks(), self.fog_end_blocks());
        if end <= start {
            return if dist >= end { 1.0 } else { 0.0 };
        }
        let t = ((dist - start) / (end - start)).clamp(0.0, 1.0);
        (t * t * (3.0 - 2.0 * t)).powf(1.35)
    }
}

/// Clear End terrestrial fog, audited against Java 1.21.1. Only the
/// signed procedural End opts into this; ordinary visuals remain unchanged.
#[cfg(any(test,feature="qa-end-small-islands"))]
pub(crate) fn end_clear_fog(radius:i32)->(f32,f32){
    let end=16.*radius.max(1) as f32;
    (end-(end/10.).clamp(4.,64.),end)
}
#[cfg(test)]
fn end_clear_fog_factor(radius:i32,dx:f32,dy:f32,dz:f32)->f32{
    let (start,end)=end_clear_fog(radius);
    let d=dx.hypot(dz).max(dy.abs());
    let t=((d-start)/(end-start)).clamp(0.,1.);
    t*t*(3.-2.*t)
}
#[cfg(test)]
#[test]
fn end_clear_fog_java_radius_and_cylinder(){
    for (r,start,end) in [(2,28.,32.),(6,86.4,96.),(10,144.,160.),(16,230.4,256.),(48,704.,768.)]{
        assert_eq!(end_clear_fog(r),(start,end));
    }
    assert_eq!(end_clear_fog_factor(6,80.,60.,0.),0.);
    assert!((end_clear_fog_factor(6,91.2,0.,0.)-0.5).abs()<1.0e-5);
    assert_eq!(end_clear_fog_factor(6,0.,97.,0.),1.);
    assert_eq!(end_clear_fog_factor(6,0.,0.,96.),1.);
    assert_eq!(end_clear_fog_factor(6,80.,80.,0.),0.);
    println!("END_CLEAR_FOG_RADIUS6_OK start=86.4 end=96 cylinder=1 unchanged_radius=1");
}

impl GraphicsPreset {
    pub fn name(self) -> &'static str {
        match self {
            GraphicsPreset::Leve => "LEVE",
            GraphicsPreset::Bonito => "BONITO",
            GraphicsPreset::Ultra => "ULTRA",
        }
    }

    pub fn next(self) -> Self {
        match self {
            GraphicsPreset::Leve => GraphicsPreset::Bonito,
            GraphicsPreset::Bonito => GraphicsPreset::Ultra,
            GraphicsPreset::Ultra => GraphicsPreset::Leve,
        }
    }

    /// Preset anterior no ciclo (inverso de `next`), para a tela de
    /// configurações navegar nos dois sentidos.
    pub fn prev(self) -> Self {
        match self {
            GraphicsPreset::Leve => GraphicsPreset::Ultra,
            GraphicsPreset::Bonito => GraphicsPreset::Leve,
            GraphicsPreset::Ultra => GraphicsPreset::Bonito,
        }
    }

    /// Lê o preset de um texto de configuração (`leve`/`bonito`/`ultra`,
    /// caixa-insensível, espaços nas pontas tolerados). Qualquer outra
    /// coisa devolve `None` para quem chamou decidir o padrão.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "leve" => Some(GraphicsPreset::Leve),
            "bonito" => Some(GraphicsPreset::Bonito),
            "ultra" => Some(GraphicsPreset::Ultra),
            _ => None,
        }
    }

    pub fn settings(self) -> GraphicsSettings {
        match self {
            GraphicsPreset::Leve => GraphicsSettings {
                radius: 4,
                fog_start_frac: 0.58,
                fog_end_frac: 0.97,
                saturation: 1.0,
                shadow_resolution: 0,
                shadow_distance: 0.0,
                shadow_strength: 0.0,
                wind_sway: 0.0,
                particle_cap: 200,
                cloud_amount: 0.0,
                occlusion_culling: true,
                mesh_in_flight: 6,
                upload_budget: 2,
            },
            GraphicsPreset::Bonito => GraphicsSettings {
                // Recalibrado pela foto/FPS real de 2026-12-12: raio 7
                // + sombra 1536/80 + céu fullscreen custaram 147-180 ->
                // ~100 FPS. Raio 6 volta aos 169 chunks medidos no
                // bench (180.575 quads vs 234.982 no raio 7, -23%) e a
                // sombra 1280/64 tem texel de 0,10 bloco — mais nítida
                // que a antiga 1024/64 (0,125) com 31% menos texels que
                // 1536 e 36% menos área de casters que distância 80.
                // O céu agora desenha depois dos opacos (só onde há céu
                // visível) e o PCF caiu de 9 para 4 taps: o custo cai,
                // não a qualidade. Meta: >120 FPS na GTX 1650.
                radius: 6,
                // Névoa tarde e íngreme: a antiga (começava a 61 blocos
                // no raio 7, fator 0,33 a 80 blocos) lavava troncos
                // distantes de cinza-azulado nas fotos. Começando a 69
                // e fechando a 95 (borda do raio a 96) com a curva
                // pow(smoothstep, 1.35) do shader, a 80 blocos o fator
                // cai para ~0,29 e a borda continua fechada, sem pop.
                fog_start_frac: 0.72,
                fog_end_frac: 0.99,
                // Saturação quase neutra: a cor vem da paleta/tint
                // recalibrados, não de empurrar o shader para neon.
                saturation: 1.03,
                shadow_resolution: 1280,
                shadow_distance: 64.0,
                // 0.75 + piso antigo do shader = sombra quase invisível
                // sob árvore; 0.85 com piso menor aparece sem ficar preta.
                shadow_strength: 0.85,
                wind_sway: 1.0,
                particle_cap: 600,
                cloud_amount: 0.55,
                occlusion_culling: true,
                mesh_in_flight: 8,
                upload_budget: 4,
            },
            GraphicsPreset::Ultra => GraphicsSettings {
                radius: 8,
                fog_start_frac: 0.72,
                fog_end_frac: 1.00,
                saturation: 1.06,
                shadow_resolution: 2048,
                shadow_distance: 96.0,
                shadow_strength: 0.90,
                wind_sway: 1.15,
                particle_cap: 1200,
                cloud_amount: 0.70,
                occlusion_culling: true,
                mesh_in_flight: 12,
                upload_budget: 6,
            },
        }
    }
}

impl Default for GraphicsPreset {
    fn default() -> Self {
        GraphicsPreset::Bonito
    }
}

/// Medidor de FPS/tempo de frame com média móvel exponencial: reage a
/// engasgo sem o número ficar pulando a cada frame (é o que a tela de
/// debug F3 mostra).
#[derive(Clone, Copy, Debug)]
pub struct FpsMeter {
    ema_frame_secs: f32,
    worst_frame_secs: f32,
    frames: u64,
}

impl Default for FpsMeter {
    fn default() -> Self {
        Self { ema_frame_secs: 1.0 / 60.0, worst_frame_secs: 0.0, frames: 0 }
    }
}

impl FpsMeter {
    pub fn update(&mut self, dt_secs: f32) {
        if dt_secs <= 0.0 || !dt_secs.is_finite() {
            return;
        }
        // dt absurdo (janela arrastada, breakpoint) não envenena a média.
        let dt = dt_secs.min(0.5);
        let alpha = 0.08;
        self.ema_frame_secs += (dt - self.ema_frame_secs) * alpha;
        // Pior frame com decaimento (~2 s): o PIOR do F3 mostra o pior
        // engasgo RECENTE, não o stall do carregamento inicial para
        // sempre (foto real de 2026-12-12: PIOR 500.0MS era o teto do
        // clamp, de algum frame velho, e não dizia nada do regime).
        let decayed = self.worst_frame_secs * (-dt / 2.0).exp();
        self.worst_frame_secs = decayed.max(dt);
        self.frames += 1;
    }

    pub fn fps(&self) -> f32 {
        if self.ema_frame_secs > 0.0 {
            1.0 / self.ema_frame_secs
        } else {
            0.0
        }
    }

    pub fn frame_ms(&self) -> f32 {
        self.ema_frame_secs * 1000.0
    }

    pub fn worst_frame_ms(&self) -> f32 {
        self.worst_frame_secs * 1000.0
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }
}

/// Cache do shadow map do sol (lógica pura, sem GPU).
///
/// O passe de sombra redesenhava TODOS os opacos dentro do frustum da
/// luz (raio 8 + sombra 2048/96 = praticamente o mundo inteiro, folhas
/// sólidas incluídas) a cada frame, mesmo com o jogador parado olhando
/// a floresta — foto real de 2026-12-12: 80 FPS no Ultra com só 85.650
/// quads na tela. O sol anda devagar (dia de 600 s) e os casters só
/// mudam quando um chunk sobe/sai da GPU, então o mapa pode ser
/// reaproveitado entre frames.
///
/// Regra de ouro: quem amostra o mapa usa a MESMA matriz com que ele
/// foi desenhado (`matrix_to_use`), nunca a matriz "atual" — senão a
/// sombra desloca o tanto que o centro andou desde o último desenho.
/// O centro pode atrasar até `MAX_MATRIX_DELTA` (fração de NDC da luz,
/// ~2-4 texels) antes de redesenhar; a borda do mapa já tem fade, e a
/// cobertura é `shadow_distance` ao redor do jogador, então atrasar
/// ~0,3 bloco não muda o visual. Refresh forçado a cada
/// `MAX_AGE_SECS` mantém o balanço do vento na sombra da copa e o
/// movimento do sol vivos (10 Hz, imperceptível, 8-18× menos passes).
#[derive(Clone, Copy, Debug, Default)]
pub struct ShadowCache {
    matrix: Option<[[f32; 4]; 4]>,
    resolution: u32,
    drawn_at_secs: f32,
    dirty: bool,
    /// Passes de sombra desenhados / pulados (diagnóstico F3/log).
    pub redraws: u64,
    pub skips: u64,
}

impl ShadowCache {
    /// Idade máxima do mapa antes de redesenhar mesmo sem mudança.
    pub const MAX_AGE_SECS: f32 = 0.1;
    /// Maior diferença aceita entre a matriz atual e a do mapa
    /// (elementos em NDC da luz; 0,0035 ≈ 0,34 bloco no Ultra
    /// 2048/96, ≈0,22 bloco no Bonito 1280/64).
    pub const MAX_MATRIX_DELTA: f32 = 0.0035;

    /// Marca o mapa como velho: chunk subiu/saiu da GPU, preset ou
    /// resolução mudou, dimensão trocou. Próximo frame redesenha.
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    /// Decide o frame: devolve `(matriz_para_usar_nos_uniforms,
    /// redesenhar_o_passe)`. Com `enabled=false` invalida o cache
    /// (religar a sombra sempre redesenha) e devolve a matriz atual.
    pub fn decide(
        &mut self,
        enabled: bool,
        resolution: u32,
        current: [[f32; 4]; 4],
        now_secs: f32,
    ) -> ([[f32; 4]; 4], bool) {
        if !enabled || resolution == 0 {
            self.matrix = None;
            self.dirty = true;
            return (current, false);
        }
        let stale = self.dirty
            || self.resolution != resolution
            || self.matrix.is_none()
            || now_secs - self.drawn_at_secs >= Self::MAX_AGE_SECS
            || self
                .matrix
                .map(|m| matrix_max_delta(m, current) > Self::MAX_MATRIX_DELTA)
                .unwrap_or(true);
        if stale {
            self.matrix = Some(current);
            self.resolution = resolution;
            self.drawn_at_secs = now_secs;
            self.dirty = false;
            self.redraws += 1;
            (current, true)
        } else {
            self.skips += 1;
            (self.matrix.expect("cache válido quando não está velho"), false)
        }
    }
}

/// Maior diferença absoluta entre duas matrizes 4×4 (coluna-major).
pub fn matrix_max_delta(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> f32 {
    let mut max = 0.0f32;
    for col in 0..4 {
        for row in 0..4 {
            max = max.max((a[col][row] - b[col][row]).abs());
        }
    }
    max
}

/// Tempos de CPU por etapa do frame (ms, média móvel exponencial).
/// Sem isto, uma foto de F3 a 80 FPS não diz se quem segura o frame é
/// o preparo de CPU (update/stream/HUD/entidades/cena) ou a
/// chamada de desenho. Não mede tempo de execução da GPU.
#[derive(Clone, Copy, Debug, Default)]
pub struct CpuStages {
    pub update_ms: f32,
    pub stream_ms: f32,
    pub hud_ms: f32,
    pub entities_ms: f32,
    pub scene_ms: f32,
    pub draw_ms: f32,
}

impl CpuStages {
    fn ema(slot: &mut f32, sample_ms: f32) {
        if sample_ms.is_finite() && sample_ms >= 0.0 {
            *slot += (sample_ms.min(100.0) - *slot) * 0.08;
        }
    }

    pub fn record(&mut self, sample: Self) {
        let Self {
            update_ms,
            stream_ms,
            hud_ms,
            entities_ms,
            scene_ms,
            draw_ms,
        } = sample;
        Self::ema(&mut self.update_ms, update_ms);
        Self::ema(&mut self.stream_ms, stream_ms);
        Self::ema(&mut self.hud_ms, hud_ms);
        Self::ema(&mut self.entities_ms, entities_ms);
        Self::ema(&mut self.scene_ms, scene_ms);
        Self::ema(&mut self.draw_ms, draw_ms);
    }

    pub fn total_ms(&self) -> f32 {
        self.update_ms
            + self.stream_ms
            + self.hud_ms
            + self.entities_ms
            + self.scene_ms
            + self.draw_ms
    }
}

// Only the separate authenticated diagnostic profile compiles these timings.
// No timer, field, branch or sampling allocation in the normal build.
#[cfg(feature="qa-dense-draw-profile")]
#[derive(Clone,Copy,Debug,Default)]
pub struct DenseDrawCpu{
    pub ms:[f32;5], // upload, acquire, encode, submit, present
    pub presented:bool,
}
#[cfg(feature="qa-dense-draw-profile")]
pub struct DenseDrawClock{
    last:std::time::Instant,
    pub result:DenseDrawCpu,
}
#[cfg(feature="qa-dense-draw-profile")]
impl DenseDrawClock{
    pub fn new()->Self{Self{last:std::time::Instant::now(),result:DenseDrawCpu::default()}}
    pub fn mark(&mut self,stage:usize){
        let now=std::time::Instant::now();self.result.ms[stage]=now.duration_since(self.last).as_secs_f32()*1000.;self.last=now;
    }
}

/// Números de um frame para a tela de debug (F3). Quem desenha preenche
/// os contadores de desenho; o resto vem do estado do jogo.
#[derive(Clone, Debug, Default)]
pub struct DebugInfo {
    pub fps: f32,
    pub frame_ms: f32,
    pub worst_frame_ms: f32,
    pub chunks_loaded: usize,
    pub chunks_pending: usize,
    pub chunks_drawn: usize,
    pub sections_drawn: usize,
    pub sections_total: usize,
    pub quads_drawn: usize,
    pub mesh_queue: usize,
    pub mesh_in_flight: usize,
    /// Backlog do relight orçado do fluido (unidades chunk-fase).
    pub fluid_light_backlog: usize,
    pub position: [f32; 3],
    pub chunk: [i32; 2],
    pub biome: String,
    pub seed: u64,
    pub preset: GraphicsPreset,
    pub radius: i32,
    pub shadow_resolution: u32,
    pub time_of_day: f32,
    /// Seções/quads desenhados no passe de sombra do último frame
    /// (0 quando o cache reaproveitou o mapa — ver `ShadowCache`).
    pub shadow_sections: usize,
    pub shadow_quads: usize,
    /// Vértices de HUD/entidades montados no último frame.
    pub hud_vertices: usize,
    pub entity_vertices: usize,
    /// Tempos de CPU por etapa do último frame (ms, média móvel):
    /// HUD e entidades têm tempos próprios. Cena cobre câmera,
    /// visibilidade, céu, mão e preparo da ambiência. Draw é tempo de
    /// parede da chamada de desenho, não tempo de execução da GPU.
    pub cpu_update_ms: f32,
    pub cpu_stream_ms: f32,
    pub cpu_hud_ms: f32,
    pub cpu_entities_ms: f32,
    pub cpu_scene_ms: f32,
    pub cpu_draw_ms: f32,
    /// Resumo da rede digital (vazio sem rede/dispositivo).
    pub digital: String,
    /// Vila mais perto (vazio na dimensão infernal/sem vila no raio).
    pub village: String,
    /// Localizador da progressão final (fortaleza/fortaleza infernal/
    /// chefe), conforme a dimensão atual.
    pub endgame: String,
    /// Clima atual (vazio fora da dimensão principal).
    pub weather: String,
    /// Estrutura de bioma mais perto (templo/navio; vazio fora do principal).
    pub structure: String,
    /// Ecossistema (chave de desenvolvimento): populações da região
    /// do jogador ou o estado desligado da chave.
    pub ecossistema: String,
}

/// Parâmetros visuais ao submergir. Reusa o passe de névoa do
/// mundo: sem textura, sobreposição, geometria ou buffer adicional.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterViewFog {
    pub color: [f32; 3],
    pub start: f32,
    pub end: f32,
}

impl WaterViewFog {
    pub fn from_light(sky: u8, block: u8, daylight: f32, night_vision: bool) -> Self {
        let sun = (sky.min(15) as f32 / 15.0) * daylight.clamp(0.0, 1.0);
        let lamp = (block.min(15) as f32 / 15.0) * 0.55;
        let mut visibility = sun.max(lamp);
        if night_vision {
            visibility = visibility.max(0.8);
        }
        let brightness = 0.32 + visibility * 0.68;
        Self {
            // A cor só é aplicada com os olhos sob a água. Mantém o
            // primeiro plano legível, mas fecha rápido à distância.
            color: [0.025 * brightness, 0.13 * brightness, 0.245 * brightness],
            start: 0.25,
            end: if night_vision { 12.0 + 7.0 * visibility } else { 6.5 + 6.5 * visibility },
        }
    }
}


// Um único opt-in de runtime para a bancada futura M. A build padrão
// não lê variável nem cria buffers/cache. A/B são processos separados;
// aceitar somente "1"; nunca ligar por herança de uma feature compilada.
#[inline]
pub(crate) fn hud_exact_runtime_enabled()->bool{
    #[cfg(any(feature="qa-f3-region-cache",feature="qa-hud-scratch"))]
    {
        static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
        *ENABLED.get_or_init(||std::env::var_os("TECHCRAFT_PERF_HUD_EXATO").as_deref()==Some(std::ffi::OsStr::new("1")))
    }
    #[cfg(not(any(feature="qa-f3-region-cache",feature="qa-hud-scratch")))]
    { false }
}

/// A lista de candidatos é determinística por seed e região, enquanto
/// a distância continua sendo recalculada em cada bloco da câmera.
#[derive(Default)]
pub struct F3SpatialCache {
    structures_key: Option<(u64, (i32, i32))>,
    structures: Vec<(crate::structures::StructureKind, crate::math::IVec3)>,
    villages_key: Option<(u64, (i32, i32))>,
    villages: Vec<crate::math::IVec3>,
    #[cfg(feature="qa-f3-region-cache")]
    structure_entries: F3RegionEntries<[Option<crate::math::IVec3>;2]>,
    #[cfg(feature="qa-f3-region-cache")]
    village_entries: F3RegionEntries<Option<crate::math::IVec3>>,
    #[cfg(all(test,feature="qa-f3-region-cache"))]
    pub(crate) work_calls:[u64;2],
}

// Inclui ausências: não vale regenerar uma região reprovada. A
// janela com uma região extra mantém a borda anterior ao cruzar.
// Não há cache de distâncias, estado do mundo ou texto de F3.
#[cfg(feature="qa-f3-region-cache")]
#[derive(Default)]
struct F3RegionEntries<T> {
    seed:Option<u64>,
    values:std::collections::HashMap<(i32,i32),T>,
}
#[cfg(feature="qa-f3-region-cache")]
impl<T:Copy> F3RegionEntries<T>{
    fn prepare(&mut self,seed:u64,rx:i32,rz:i32,halo:u32){
        if self.seed!=Some(seed){self.values.clear();self.seed=Some(seed);}
        self.values.retain(|&(x,z),_|x.abs_diff(rx)<=halo&&z.abs_diff(rz)<=halo);
    }
    fn get(&mut self,key:(i32,i32),make:impl FnOnce()->T)->(T,bool){
        if let Some(&value)=self.values.get(&key){return (value,false);}
        let value=make();self.values.insert(key,value);(value,true)
    }
}

impl F3SpatialCache {
    pub fn structure(&mut self, seed: u64, x: i32, z: i32)
        -> Option<(crate::structures::StructureKind, crate::math::IVec3, f32)> {
        self.structure_mode(seed,x,z,cfg!(feature="qa-f3-region-cache")&&hud_exact_runtime_enabled())
    }
    pub(crate) fn structure_mode(&mut self, seed: u64,x:i32,z:i32,_reuse:bool)
        -> Option<(crate::structures::StructureKind,crate::math::IVec3,f32)> {
        use crate::structures::{region_of,structure_center,StructureKind};
        const KINDS:[StructureKind;2]=[StructureKind::DesertTemple,StructureKind::Shipwreck];
        let (rx,rz)=region_of(x,z);
        let key=Some((seed,(rx,rz)));
        if self.structures_key!=key{
            self.structures_key=key;
            self.structures.clear();
            #[cfg(feature="qa-f3-region-cache")]
            if _reuse {self.structure_entries.prepare(seed,rx,rz,4);}
            for dz in -3..=3 {
                for dx in -3..=3 {
                    let region=(rx+dx,rz+dz);
                    #[cfg(feature="qa-f3-region-cache")]
                    if _reuse {
                        let (centers,_miss)=self.structure_entries.get(region,||KINDS.map(|k|structure_center(seed,region,k)));
                        #[cfg(test)]
                        if _miss {self.work_calls[0]+=2;}
                        for (kind,center) in KINDS.into_iter().zip(centers){
                            if let Some(center)=center{self.structures.push((kind,center));}
                        }
                        continue;
                    }
                    for kind in KINDS {
                        #[cfg(all(test,feature="qa-f3-region-cache"))]
                        { self.work_calls[0]+=1; }
                        if let Some(center)=structure_center(seed,region,kind){
                            self.structures.push((kind,center));
                        }
                    }
                }
            }
        }
        let mut best=None;
        for &(kind,center) in &self.structures{
            let dx=(center.x-x) as f32;
            let dz=(center.z-z) as f32;
            let dist=(dx*dx+dz*dz).sqrt();
            if best.is_none_or(|(_,_,d)|dist<d){best=Some((kind,center,dist));}
        }
        best
    }

    pub fn village(&mut self,seed:u64,x:i32,z:i32)->Option<(crate::math::IVec3,f32)>{
        self.village_mode(seed,x,z,cfg!(feature="qa-f3-region-cache")&&hud_exact_runtime_enabled())
    }
    pub(crate) fn village_mode(&mut self,seed:u64,x:i32,z:i32,_reuse:bool)
        ->Option<(crate::math::IVec3,f32)>{
        use crate::village::{region_of,village_center};
        let (rx,rz)=region_of(x,z);
        let key=Some((seed,(rx,rz)));
        if self.villages_key!=key{
            self.villages_key=key;
            self.villages.clear();
            #[cfg(feature="qa-f3-region-cache")]
            if _reuse {self.village_entries.prepare(seed,rx,rz,5);}
            for dz in -4..=4{
                for dx in -4..=4{
                    let region=(rx+dx,rz+dz);
                    #[cfg(feature="qa-f3-region-cache")]
                    if _reuse{
                        let (center,_miss)=self.village_entries.get(region,||village_center(seed,region));
                        #[cfg(test)]
                        if _miss{self.work_calls[1]+=1;}
                        if let Some(center)=center{self.villages.push(center);}
                        continue;
                    }
                    #[cfg(all(test,feature="qa-f3-region-cache"))]
                    {self.work_calls[1]+=1;}
                    if let Some(center)=village_center(seed,region){self.villages.push(center);}
                }
            }
        }
        let mut best=None;
        for &center in &self.villages{
            let dx=(center.x-x) as f32;
            let dz=(center.z-z) as f32;
            let dist=(dx*dx+dz*dz).sqrt();
            if best.is_none_or(|(_,d)|dist<d){best=Some((center,dist));}
        }
        best
    }
    #[cfg(all(test,feature="qa-f3-region-cache"))]
    pub(crate) fn entry_counts(&self)->(usize,usize){
        (self.structure_entries.values.len(),self.village_entries.values.len())
    }
}

impl DebugInfo {
    /// Linhas de texto da tela F3 (maiúsculas, fonte bitmap 3x5 do HUD).
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![
            format!("FPS {:.0}  FRAME {:.1}MS  PIOR {:.1}MS", self.fps, self.frame_ms, self.worst_frame_ms),
            format!(
                "CHUNKS {} CARREGADOS {} PENDENTES {} DESENHADOS",
                self.chunks_loaded, self.chunks_pending, self.chunks_drawn
            ),
            format!(
                "SECOES {}/{}  QUADS {}",
                self.sections_drawn, self.sections_total, self.quads_drawn
            ),
            format!(
                "MESH FILA {}  EM VOO {}  LUZ FLUIDO FILA {}",
                self.mesh_queue, self.mesh_in_flight, self.fluid_light_backlog
            ),
            format!(
                "SOMBRA {} SECOES {} QUADS  HUD {} ENT {}",
                self.shadow_sections, self.shadow_quads, self.hud_vertices, self.entity_vertices
            ),
            format!(
                "CPU UPD {:.2} STR {:.2} HUD {:.2} DRW {:.2} MS",
                self.cpu_update_ms, self.cpu_stream_ms, self.cpu_hud_ms, self.cpu_draw_ms
            ),
            format!(
                "CPU ENT {:.2} CENA {:.2} MS",
                self.cpu_entities_ms, self.cpu_scene_ms
            ),
            format!(
                "POS X {:.1} Y {:.1} Z {:.1}  CHUNK {} {}",
                self.position[0], self.position[1] - 64.0, self.position[2], self.chunk[0], self.chunk[1]
            ),
            format!("BIOMA {}  SEED {}", self.biome, self.seed),
            format!(
                "PRESET {} RAIO {} SOMBRA {} HORA {:.2}",
                self.preset.name(),
                self.radius,
                if self.shadow_resolution == 0 {
                    "OFF".to_string()
                } else {
                    self.shadow_resolution.to_string()
                },
                self.time_of_day
            ),
        ];
        if !self.digital.is_empty() {
            lines.push(self.digital.clone());
        }
        if !self.village.is_empty() {
            lines.push(self.village.clone());
        }
        if !self.endgame.is_empty() {
            lines.push(self.endgame.clone());
        }
        if !self.weather.is_empty() {
            lines.push(self.weather.clone());
        }
        if !self.structure.is_empty() {
            lines.push(self.structure.clone());
        }
        if !self.ecossistema.is_empty() {
            lines.push(self.ecossistema.clone());
        }
        lines
    }
}

/// Procedural End only: six additional chunks, without raising the
/// stored Overworld setting. Bounded to the existing 2..10 input range.
#[cfg(feature="qa-end-long-view")]
pub fn end_view_radius(base:i32)->i32{base.clamp(2,10)+6}
#[cfg(all(test,feature="qa-end-long-view"))]
#[test]
fn end_long_view_scope_budget(){
    for base in 2..=10{let r=end_view_radius(base);assert_eq!(r,base+6);let(start,end)=end_clear_fog(r);assert_eq!(end,r as f32*16.);assert!(start<end);}
    let old=(2*6+1_i32).pow(2);let wide=(2*end_view_radius(6)+1).pow(2);
    assert_eq!((old,wide),(169,625));
    let(far_start,far_end)=end_clear_fog(12);assert_eq!((far_start,far_end),(172.8,192.));
    println!("END_LONG_VIEW_BUDGET_OK bonito=6->12 prior_chunks={old} wide_chunks={wide} fog_start={far_start} fog_end={far_end} quality_unchanged=1 acer_fps_unknown=1");
}
