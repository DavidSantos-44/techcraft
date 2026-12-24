//! Animação procedural pura (sem GPU, sem dependências): viewmodel de
//! primeira pessoa, rachadura de quebra, partículas, gait de mob, item
//! dropado e vento.
//!
//! Tudo aqui é função determinística de tempo/distância/seed — a casca
//! (`render`) só lê os valores e monta os vértices. Nada aloca por frame:
//! partículas vivem num pool pré-alocado com teto configurável (o teto e a
//! densidade vêm do preset gráfico, decididos fora daqui).
//!
//! Convenções:
//! - Ângulos em radianos. Em [`MobPose`], ângulo positivo = membro balança
//!   para a **frente** do mob; se o modelo de caixas da casca girar no
//!   sentido contrário, negue uma vez na ligação (não por mob).
//! - [`ViewmodelAnim::transform`] devolve offset/rotação no espaço da
//!   câmera: `+x` direita, `+y` cima, `+z` em direção ao olho (positivo =
//!   item recua para perto da câmera). Rotação é `[pitch, yaw, roll]`.
//! - Velocidades em blocos/segundo, distâncias em blocos, tempos em
//!   segundos. Entradas NaN/infinitas são tratadas como 0 (nunca propagam).

use crate::math::{IVec3, Vec3};
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

/// `x` se finito, senão 0. Animação nunca pode envenenar a matriz com NaN.
fn sane(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

fn clamp01(x: f32) -> f32 {
    sane(x).clamp(0.0, 1.0)
}

/// Fase pseudo-aleatória estável `0..TAU` a partir de uma seed (id do mob,
/// do drop etc.): dois mobs lado a lado não respiram em sincronia.
pub fn seed_phase(seed: u64) -> f32 {
    // SplitMix64 finalizer: barato e bem espalhado para seeds sequenciais.
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32 * TAU
}

/// Ease-out cúbico em `0..1` (rápido no começo, assenta no fim).
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(3)
}

/// Ease-in-out cúbico em `0..1`.
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Envelope de um golpe: 0 em `t=0`, pico 1 em `t=0.5`, 0 em `t=1`.
/// Serve para swing do viewmodel, ataque de mob, dip de pouso etc.
pub fn swing_envelope(t: f32) -> f32 {
    (clamp01(t) * std::f32::consts::PI).sin()
}

// ---------------------------------------------------------------------------
// Viewmodel (mão/item em primeira pessoa)
// ---------------------------------------------------------------------------

/// Duração de um swing (ataque/quebrar/colocar), em segundos.
pub const SWING_DURATION: f32 = 0.25;
/// Velocidade de andar de referência para o bob chegar à amplitude cheia.
pub const BOB_FULL_SPEED: f32 = 4.3;

/// Estado de animação do item na mão. A casca guarda um, chama
/// [`update`](Self::update) por frame, [`trigger_swing`](Self::trigger_swing)
/// ao atacar/quebrar/colocar e lê [`transform`](Self::transform) ao desenhar.
#[derive(Clone, Copy, Debug)]
pub struct ViewmodelAnim {
    time: f32,
    /// Segundos desde o início do swing; `>= SWING_DURATION` = parado.
    swing_elapsed: f32,
    /// Fase do bob, avança com a distância percorrida no chão.
    bob_phase: f32,
    /// Amplitude atual do bob `0..1`, suavizada (não pula ao parar/andar).
    bob_amount: f32,
    /// Dip (pouso/troca de item): tempo decorrido, duração e profundidade.
    dip_elapsed: f32,
    dip_duration: f32,
    dip_depth: f32,
}

impl Default for ViewmodelAnim {
    fn default() -> Self {
        Self::new()
    }
}

impl ViewmodelAnim {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            swing_elapsed: SWING_DURATION,
            bob_phase: 0.0,
            bob_amount: 0.0,
            dip_elapsed: 1.0,
            dip_duration: 1.0,
            dip_depth: 0.0,
        }
    }

    /// Começa (ou reinicia) o swing. Reiniciar no meio é o comportamento
    /// certo para quebrar bloco segurando o botão: cada golpe recomeça.
    pub fn trigger_swing(&mut self) {
        self.swing_elapsed = 0.0;
    }

    pub fn is_swinging(&self) -> bool {
        self.swing_elapsed < SWING_DURATION
    }

    /// Progresso do swing `0..1`, ou `None` se não está golpeando.
    pub fn swing_progress(&self) -> Option<f32> {
        if self.is_swinging() {
            Some((self.swing_elapsed / SWING_DURATION).clamp(0.0, 1.0))
        } else {
            None
        }
    }

    /// Mergulho ao pousar: `intensity` `0..1` (queda maior = dip maior).
    pub fn trigger_land(&mut self, intensity: f32) {
        self.dip_elapsed = 0.0;
        self.dip_duration = 0.28;
        self.dip_depth = 0.05 + 0.13 * clamp01(intensity);
    }

    /// Mergulho curto ao trocar de item na hotbar (item desce e volta).
    pub fn trigger_equip(&mut self) {
        self.dip_elapsed = 0.0;
        self.dip_duration = 0.22;
        self.dip_depth = 0.16;
    }

    /// Amplitude atual do bob `0..1` (0 parado/no ar, ~1 andando rápido).
    pub fn bob_amount(&self) -> f32 {
        self.bob_amount
    }

    /// Avança a animação. `speed` = velocidade horizontal (blocos/s),
    /// `on_ground` = pés no chão (sem bob no ar).
    pub fn update(&mut self, dt: f32, speed: f32, on_ground: bool) {
        let dt = sane(dt).clamp(0.0, 0.1);
        if dt <= 0.0 {
            return;
        }
        let speed = sane(speed).abs();
        self.time += dt;
        self.swing_elapsed += dt;
        self.dip_elapsed += dt;
        if on_ground {
            // Fase por distância: andar devagar balança devagar, correr
            // balança rápido, e parar congela a fase (a amplitude é que
            // decai, então o item assenta sem pulo).
            self.bob_phase = (self.bob_phase + speed * dt * 1.85) % TAU;
        }
        let target = if on_ground {
            (speed / BOB_FULL_SPEED).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Suavização exponencial independente de framerate.
        let k = 1.0 - (-10.0 * dt).exp();
        self.bob_amount += (target - self.bob_amount) * k;
        if self.bob_amount < 0.001 {
            self.bob_amount = 0.0;
        }
    }

    /// `(offset, rot)` para somar à pose base do item na mão.
    /// Offset em blocos no espaço da câmera (`+x` direita, `+y` cima,
    /// `+z` para o olho); rot `[pitch, yaw, roll]` em radianos.
    /// Parado e sem swing sobra só o idle sway sutil (±4 mm).
    pub fn transform(&self) -> ([f32; 3], [f32; 3]) {
        self.transform_impl(self.swing_progress())
    }

    /// Gesto de uso da mão, separado do relógio de ataque. O chamador
    /// aplica apenas enquanto o item que iniciou a animação está ativo.
    pub(crate) fn transform_item_use(&self, progress: f32) -> ([f32; 3], [f32; 3]) {
        self.transform_impl(Some(progress.clamp(0.0, 1.0)))
    }

    /// Movimento de repouso/passo/pouso sem reaplicar o golpe genérico.
    pub fn transform_without_swing(&self) -> ([f32; 3], [f32; 3]) {
        self.transform_impl(None)
    }

    fn transform_impl(&self, swing: Option<f32>) -> ([f32; 3], [f32; 3]) {
        // Idle sway: respiração quase imperceptível, sempre presente.
        let mut ox = (self.time * 0.9).sin() * 0.004;
        let mut oy = (self.time * 1.3 + 1.7).sin() * 0.003;
        let mut oz = 0.0f32;
        let mut pitch = (self.time * 0.7).sin() * 0.006;
        let mut yaw = 0.0f32;
        let mut roll = (self.time * 0.9 + 0.6).sin() * 0.008;

        // Bob de andar: arco lateral + mergulho a cada passo.
        let a = self.bob_amount;
        if a > 0.0 {
            ox += self.bob_phase.sin() * 0.035 * a;
            oy += -0.04 * a * (0.5 - 0.5 * (2.0 * self.bob_phase).cos());
            roll += self.bob_phase.sin() * 0.02 * a;
        }

        // Swing: arco para baixo/esquerda/frente com envelope senoidal
        // (começa e termina exatamente na pose base).
        if let Some(t) = swing {
            let e = swing_envelope(t);
            // Leve assimetria: o golpe "cai" rápido e volta mais devagar.
            let fall = ease_out_cubic((t * 2.0).min(1.0));
            ox += -0.16 * e;
            oy += -0.20 * e;
            oz += -0.10 * e; // para longe do olho (para a frente)
            pitch += -1.15 * e + 0.25 * fall * (1.0 - t);
            yaw += 0.55 * e;
            roll += -0.35 * e;
        }

        // Dip de pouso/equip.
        if self.dip_elapsed < self.dip_duration && self.dip_depth > 0.0 {
            let e = swing_envelope(self.dip_elapsed / self.dip_duration);
            oy += -self.dip_depth * e;
            pitch += 0.30 * e * (self.dip_depth / 0.18).min(1.0);
        }

        ([ox, oy, oz], [pitch, yaw, roll])
    }
}

// ---------------------------------------------------------------------------
// Rachadura de quebra de bloco
// ---------------------------------------------------------------------------

/// Número de estágios visuais da rachadura (tiles de overlay `0..6`).
pub const CRACK_STAGES: usize = 6;

/// Estágio da rachadura para um progresso de quebra `0..1`:
/// `None` sem progresso (não desenha overlay), senão `0..CRACK_STAGES-1`,
/// monotônico crescente. Progresso `>= 1` fica no último estágio (o bloco
/// quebra nesse frame; o overlay some junto).
pub fn crack_stage(progress: f32) -> Option<usize> {
    if progress == f32::INFINITY {
        return Some(CRACK_STAGES - 1);
    }
    let p = sane(progress);
    if p <= 0.0 {
        None
    } else if p >= 1.0 {
        Some(CRACK_STAGES - 1)
    } else {
        Some(((p * CRACK_STAGES as f32) as usize).min(CRACK_STAGES - 1))
    }
}

// ---------------------------------------------------------------------------
// Partículas (pool com teto, determinístico)
// ---------------------------------------------------------------------------

/// Tetos sugeridos por preset gráfico (a casca passa o valor ao criar o
/// sistema; aqui é só referência para não espalhar números mágicos).
pub const PARTICLE_CAP_LEVE: usize = 256;
pub const PARTICLE_CAP_BONITO: usize = 1024;
pub const PARTICLE_CAP_ULTRA: usize = 2048;
pub const HEART_PARTICLE_CAP: usize = 32;
pub const HEART_MAX_LIFE: f32 = 1.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeartBurst {
    Fed,
    Birth,
}

#[derive(Clone, Copy, Debug)]
pub struct ParticleQuad {
    pub corners: [Vec3; 4],
    pub normal: Vec3,
    pub uv: [[f32; 2]; 4],
}

/// Uma partícula: quadradinho com textura de tile (fragmento de bloco) ou
/// cor tingida. A casca desenha como billboard ou cubinho de `size` blocos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Tile do atlas (mesma numeração de `texture.rs`).
    pub tile: u16,
    /// Tingimento RGB multiplicativo (`[1,1,1]` = cor do tile).
    pub tint: [f32; 3],
    pub age: f32,
    pub life: f32,
    /// Lado do quadradinho em blocos.
    pub size: f32,
    /// Aceleração para baixo (blocos/s²); 0 = flutua.
    pub gravity: f32,
    /// Arrasto: velocidade decai com `exp(-drag*dt)`.
    pub drag: f32,
}

impl Particle {
    pub fn is_heart(&self) -> bool {
        self.tile == crate::texture::TILE_HEART_PARTICLE
    }

    pub fn is_note(&self)->bool{self.tile==crate::texture::TILE_NOTE_PARTICLE}

    /// O sprite permanece de frente para a câmera; UV de textura recortada
    /// e triângulos CCW [0,1,2] / [0,2,3]. Fragmentos usam o cubo legado.
    pub fn is_lingering_effect(&self)->bool{
        self.tile==crate::texture::TILE_LINGERING_PARTICLE_FIRST
    }
    pub fn particle_frame_tile(&self)->u16{
        if self.is_lingering_effect(){crate::texture::TILE_LINGERING_PARTICLE_FIRST+(self.life_frac()*7.).floor().min(7.) as u16}else{self.tile}
    }
    pub fn heart_quad(&self, eye: Vec3) -> Option<ParticleQuad> {
        if !self.is_heart() && !self.is_note() && !self.is_lingering_effect() {
            return None;
        }
        let view = eye - self.pos;
        let normal = if view.dot(view) > 0.001 { view.normalized() } else { Vec3::new(0.0, 0.0, 1.0) };
        let right = Vec3::new(normal.z, 0.0, -normal.x).normalized();
        let right = if right == Vec3::ZERO { Vec3::new(1.0, 0.0, 0.0) } else { right };
        let scale=if self.is_note(){(self.life_frac()*32.0).clamp(0.0,1.0)}else if self.is_lingering_effect(){1.}else{self.alpha()};
        let half = (self.size * scale * 0.5).max(0.004);
        let up = normal.cross(right) * half;
        let right = right * half;
        Some(ParticleQuad {
            corners: [
                self.pos - right - up, self.pos + right - up,
                self.pos + right + up, self.pos - right + up,
            ],
            normal,
            uv: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        })
    }

    /// Fração da vida já vivida `0..1`.
    pub fn life_frac(&self) -> f32 {
        if self.life > 0.0 {
            (self.age / self.life).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Opacidade: cheia até 70% da vida, some suavemente no fim.
    pub fn alpha(&self) -> f32 {
        let f = self.life_frac();
        if f < 0.7 {
            1.0
        } else {
            1.0 - (f - 0.7) / 0.3
        }
    }
}

/// Sistema de partículas com pool pré-alocado: `update` não aloca nada e
/// `spawn` nunca passa do teto (excesso é simplesmente descartado — o teto
/// é o orçamento do preset, não uma sugestão).
#[derive(Clone, Debug)]
pub struct ParticleSystem {
    particles: Vec<Particle>,
    cap: usize,
    /// Multiplicador de contagem das receitas (`burst_*`): preset Leve
    /// pode usar 0.5, Ultra 1.5. `spawn_burst` explícito ignora.
    density: f32,
    live_hearts: usize,
    rng: u64,
}

impl ParticleSystem {
    /// `cap` = teto de partículas vivas; `seed` torna as explosões
    /// reproduzíveis (mesma seed + mesma sequência = mesmo resultado).
    pub fn new(cap: usize, seed: u64) -> Self {
        Self {
            particles: Vec::with_capacity(cap),
            cap,
            density: 1.0,
            live_hearts: 0,
            rng: seed | 1,
        }
    }

    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    /// Troca o teto (troca de preset em jogo). Encolher descarta as mais
    /// antigas na hora; crescer só reserva espaço, sem efeito visual.
    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
        if self.particles.len() > cap {
            let excess = self.particles.len() - cap;
            self.live_hearts -= self.particles.drain(..excess).filter(|p| p.is_heart()).count();
        }
        if self.particles.capacity() < cap {
            self.particles.reserve(cap - self.particles.len());
        }
    }

    /// Densidade das receitas `burst_*` (`0` desliga, `1` padrão).
    pub fn set_density(&mut self, density: f32) {
        self.density = sane(density).clamp(0.0, 2.0);
    }

    pub fn density(&self) -> f32 {
        self.density
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.live_hearts = 0;
    }

    /// Partículas vivas para a casca montar os vértices (sem cópia).
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    fn next_u64(&mut self) -> u64 {
        // xorshift64*: determinístico, sem dependência externa.
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniforme em `0..1`.
    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniforme em `-1..1`.
    fn next_signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    /// Direção aleatória aproximadamente uniforme na esfera.
    fn next_dir(&mut self) -> Vec3 {
        // Rejeição dentro da esfera unitária (poucas tentativas em média).
        loop {
            let v = Vec3::new(self.next_signed(), self.next_signed(), self.next_signed());
            let l2 = v.dot(v);
            if l2 > 0.01 && l2 <= 1.0 {
                return v.normalized();
            }
        }
    }

    fn push(&mut self, p: Particle) -> bool {
        if self.particles.len() >= self.cap {
            return false;
        }
        if p.is_heart() {
            if self.live_hearts >= HEART_PARTICLE_CAP {
                return false;
            }
            self.live_hearts += 1;
        }
        self.particles.push(p);
        true
    }

    /// Insere uma partícula pronta (efeitos especiais da casca).
    /// Devolve `false` se o pool está cheio.
    /// Original entity_effect sprite family; Java AreaEffectCloud samples
    /// uniformly inside a disk, ceil(pi*r²), two waiting samples on half
    /// of the ticks. Existing pool/culling remains the quality budget.
    pub fn emit_lingering_cloud(&mut self,pos:Vec3,radius:f32,waiting:bool,color:[f32;3]){
        if waiting&&self.next_f32()<0.5{return;}
        let count=if waiting{2}else{(std::f32::consts::PI*radius*radius).ceil()as usize};
        let r=if waiting{0.2}else{radius};
        for _ in 0..count{
            if self.particles.len()>=self.cap{break;}
            let angle=self.next_f32()*std::f32::consts::TAU;let distance=r*self.next_f32().sqrt();
            let tint=if waiting&&self.next_f32()<0.5{[1.;3]}else{color};
            // SpellParticle's ctor: perturbed initial vector, normalize,
            // random amplitude, vertical +.1, then .1 horizontal/.2
            // vertical multipliers for zero supplied velocity.
            let base=Vec3::new(0.5-self.next_f32()+self.next_signed()*0.4,self.next_signed()*0.4,
                0.5-self.next_f32()+self.next_signed()*0.4).normalized();
            let speed=(self.next_f32()+self.next_f32()+1.)*0.15*0.4;
            let vel=Vec3::new(base.x*speed*0.1,(base.y*speed+0.1)*0.2,base.z*speed*0.1)*20.;
            let life=(8./(0.2+0.8*self.next_f32())).floor()/20.;
            let size=0.15*(1.+self.next_f32());
            // Original .96 friction per tick and negative gravity .1,
            // converted to the existing frame-based pool units.
            self.spawn_particle(Particle{pos:pos+Vec3::new(angle.cos()*distance,0.,angle.sin()*distance),
                vel,tile:crate::texture::TILE_LINGERING_PARTICLE_FIRST,tint,age:0.,life,size,gravity:-1.6,drag:0.8164399});
        }
    }
    pub fn spawn_particle(&mut self, p: Particle) -> bool {
        self.push(p)
    }

    /// Explosão genérica: `count` partículas a partir de `pos`, velocidades
    /// aleatórias até `speed` blocos/s com viés para cima, gravidade e vida
    /// base dadas (vida/tamanho variam ±40% por partícula).
    /// Devolve quantas realmente nasceram (teto do pool pode cortar).
    pub fn spawn_burst(
        &mut self,
        pos: Vec3,
        tile: u16,
        count: usize,
        speed: f32,
        gravity: f32,
        life: f32,
    ) -> usize {
        self.spawn_burst_tinted(pos, tile, [1.0, 1.0, 1.0], count, speed, gravity, life)
    }

    /// Igual a [`spawn_burst`](Self::spawn_burst), com tingimento RGB.
    pub fn spawn_burst_tinted(
        &mut self,
        pos: Vec3,
        tile: u16,
        tint: [f32; 3],
        count: usize,
        speed: f32,
        gravity: f32,
        life: f32,
    ) -> usize {
        let speed = sane(speed).abs();
        let life = sane(life).max(0.01);
        let mut spawned = 0;
        for _ in 0..count {
            let dir = self.next_dir();
            let vel = dir * (speed * (0.35 + 0.65 * self.next_f32()))
                + Vec3::new(0.0, speed * 0.35, 0.0);
            let p = Particle {
                pos,
                vel,
                tile,
                tint,
                age: 0.0,
                life: life * (0.6 + 0.8 * self.next_f32()),
                size: 0.04 + 0.06 * self.next_f32(),
                gravity: sane(gravity),
                drag: 0.6,
            };
            if !self.push(p) {
                break;
            }
            spawned += 1;
        }
        spawned
    }

    fn scaled(&self, base: usize) -> usize {
        (base as f32 * self.density).round() as usize
    }

    /// Receita: bloco quebrado. Fragmentos nascem espalhados dentro do
    /// cubo do bloco, voam para fora e caem. `block` é a coordenada do
    /// bloco; `tile` é o tile da face típica do bloco quebrado.
    pub fn burst_break(&mut self, block: IVec3, tile: u16) -> usize {
        let center = Vec3::new(block.x as f32 + 0.5, block.y as f32 + 0.5, block.z as f32 + 0.5);
        self.burst_break_at(center, tile)
    }

    /// Igual a [`burst_break`](Self::burst_break), a partir de um centro
    /// qualquer (ex.: morte de mob, explosão pequena).
    pub fn burst_break_at(&mut self, center: Vec3, tile: u16) -> usize {
        let count = self.scaled(28);
        let mut spawned = 0;
        for _ in 0..count {
            let pos = center
                + Vec3::new(
                    self.next_signed() * 0.4,
                    self.next_signed() * 0.4,
                    self.next_signed() * 0.4,
                );
            let vel = self.next_dir() * (1.2 + 1.6 * self.next_f32())
                + Vec3::new(0.0, 1.4, 0.0);
            let p = Particle {
                pos,
                vel,
                tile,
                tint: [1.0, 1.0, 1.0],
                age: 0.0,
                life: 0.5 + 0.45 * self.next_f32(),
                size: 0.05 + 0.07 * self.next_f32(),
                gravity: 13.0,
                drag: 0.4,
            };
            if !self.push(p) {
                break;
            }
            spawned += 1;
        }
        spawned
    }

    /// Receita: bloco colocado — soprinho curto e discreto ao redor do cubo.
    pub fn burst_place(&mut self, block: IVec3, tile: u16) -> usize {
        let center = Vec3::new(block.x as f32 + 0.5, block.y as f32 + 0.5, block.z as f32 + 0.5);
        let count = self.scaled(10);
        let mut spawned = 0;
        for _ in 0..count {
            let pos = center
                + Vec3::new(
                    self.next_signed() * 0.5,
                    self.next_signed() * 0.5,
                    self.next_signed() * 0.5,
                );
            let vel = self.next_dir() * (0.5 + 0.7 * self.next_f32())
                + Vec3::new(0.0, 0.5, 0.0);
            let p = Particle {
                pos,
                vel,
                tile,
                tint: [1.0, 1.0, 1.0],
                age: 0.0,
                life: 0.3 + 0.25 * self.next_f32(),
                size: 0.04 + 0.05 * self.next_f32(),
                gravity: 7.0,
                drag: 1.2,
            };
            if !self.push(p) {
                break;
            }
            spawned += 1;
        }
        spawned
    }

    /// Receita: pouso no chão — anel de poeira rente ao solo.
    /// `pos` = posição dos pés, `tile` = tile do bloco pisado,
    /// `intensity` `0..1` conforme a altura da queda.
    pub fn burst_land(&mut self, pos: Vec3, tile: u16, intensity: f32) -> usize {
        let intensity = clamp01(intensity);
        let count = self.scaled(6 + (18.0 * intensity) as usize);
        let mut spawned = 0;
        for _ in 0..count {
            let angle = self.next_f32() * TAU;
            let radial = 0.8 + 1.8 * intensity * (0.4 + 0.6 * self.next_f32());
            let vel = Vec3::new(
                angle.cos() * radial,
                0.5 + 1.1 * intensity * self.next_f32(),
                angle.sin() * radial,
            );
            let p = Particle {
                pos: pos + Vec3::new(angle.cos() * 0.25, 0.05, angle.sin() * 0.25),
                vel,
                tile,
                tint: [1.0, 1.0, 1.0],
                age: 0.0,
                life: 0.35 + 0.3 * self.next_f32(),
                size: 0.05 + 0.06 * self.next_f32(),
                gravity: 9.0,
                drag: 1.8,
            };
            if !self.push(p) {
                break;
            }
            spawned += 1;
        }
        spawned
    }

    /// Receita: passo correndo — 3 grãozinhos jogados para trás.
    /// `dir` = direção do movimento (pode ser `Vec3::ZERO`).
    pub fn burst_step(&mut self, pos: Vec3, tile: u16, dir: Vec3) -> usize {
        let count = self.scaled(3);
        let back = dir.normalized() * -1.2;
        let mut spawned = 0;
        for _ in 0..count {
            let vel = back
                + Vec3::new(
                    self.next_signed() * 0.5,
                    0.8 + 0.8 * self.next_f32(),
                    self.next_signed() * 0.5,
                );
            let p = Particle {
                pos: pos + Vec3::new(0.0, 0.05, 0.0),
                vel,
                tile,
                tint: [1.0, 1.0, 1.0],
                age: 0.0,
                life: 0.25 + 0.2 * self.next_f32(),
                size: 0.04 + 0.04 * self.next_f32(),
                gravity: 10.0,
                drag: 1.0,
            };
            if !self.push(p) {
                break;
            }
            spawned += 1;
        }
        spawned
    }

    /// Receita: golpe acertou (mob/jogador) — respingo curto e rápido.
    pub fn burst_hit(&mut self, pos: Vec3, tile: u16) -> usize {
        let count = self.scaled(8);
        let mut spawned = 0;
        for _ in 0..count {
            let vel = self.next_dir() * (1.4 + 1.4 * self.next_f32())
                + Vec3::new(0.0, 0.8, 0.0);
            let p = Particle {
                pos,
                vel,
                tile,
                tint: [1.0, 1.0, 1.0],
                age: 0.0,
                life: 0.3 + 0.25 * self.next_f32(),
                size: 0.04 + 0.05 * self.next_f32(),
                gravity: 11.0,
                drag: 0.8,
            };
            if !self.push(p) {
                break;
            }
            spawned += 1;
        }
        spawned
    }

    /// Curto feixe de corações ascendentes no mesmo pool; reserva orçamento
    /// para poeira e outros efeitos quando vários casais se reproduzem.
    pub fn burst_hearts(&mut self, center: Vec3, event: HeartBurst) -> usize {
        if ![center.x, center.y, center.z].iter().all(|v| v.is_finite()) {
            return 0;
        }
        let base = match event {
            HeartBurst::Fed => 4,
            HeartBurst::Birth => 7,
        };
        let count = self.scaled(base)
            .min(base + 2)
            .min(HEART_PARTICLE_CAP.saturating_sub(self.live_hearts))
            .min(self.cap.saturating_sub(self.particles.len()));
        for _ in 0..count {
            let p = Particle {
                pos: center + Vec3::new(self.next_signed() * 0.28, self.next_f32() * 0.18, self.next_signed() * 0.28),
                vel: Vec3::new(self.next_signed() * 0.18, 0.48 + self.next_f32() * 0.28, self.next_signed() * 0.18),
                tile: crate::texture::TILE_HEART_PARTICLE,
                tint: [1.0, 1.0, 1.0],
                age: 0.0,
                life: 0.8 + self.next_f32() * (HEART_MAX_LIFE - 0.8),
                size: 0.24 + self.next_f32() * 0.11,
                gravity: 0.0,
                drag: 0.35,
            };
            self.push(p);
        }
        count
    }

    /// Nota local Java 1.21.1: uma partícula por evento musical, 6 ticks,
    /// fase cromática note/24, sem som adicional/duplicação de estado.
    pub fn spawn_note(&mut self, at:crate::math::IVec3, note:u8)->bool {
        if note>=crate::note_block::NOTES{return false;}
        let phase=note as f32/24.;
        let tint=[0.,1./3.,2./3.].map(|offset|((phase+offset)*std::f32::consts::TAU).sin().mul_add(0.65,0.35).max(0.));
        // O tamanho visual e deslocamento sub-tick adaptam-se ao pool
        // contínuo existente; nenhum sprite sintetizado.
        self.push(Particle{pos:Vec3::new(at.x as f32+0.5,at.y as f32+1.2,at.z as f32+0.5),
            vel:Vec3::new(0.,4.,0.),tile:crate::texture::TILE_NOTE_PARTICLE,tint,age:0.,life:0.3,
            size:0.36,gravity:0.,drag:-0.66f32.ln()*20.})
    }

    /// Avança todas as partículas (gravidade + arrasto + morte por idade).
    /// Sem colisão: para poeira/fragmento curto, basta.
    pub fn update(&mut self, dt: f32) {
        self.update_inner(dt, None::<fn(Vec3) -> Option<f32>>);
    }

    /// Igual a [`update`](Self::update), mas com chão: `ground_height(pos)`
    /// devolve a altura do topo sólido sob a partícula (ou `None` para sem
    /// chão). Ao tocar, quica uma vez com 35% da velocidade vertical (se
    /// vinha rápido) e perde velocidade horizontal — fragmento assenta no
    /// bloco em vez de atravessar.
    pub fn update_with_ground(
        &mut self,
        dt: f32,
        ground_height: impl Fn(Vec3) -> Option<f32>,
    ) {
        self.update_inner(dt, Some(ground_height));
    }

    fn update_inner<F: Fn(Vec3) -> Option<f32>>(&mut self, dt: f32, ground: Option<F>) {
        let dt = sane(dt).clamp(0.0, 0.1);
        if dt <= 0.0 {
            return;
        }
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.age += dt;
            if p.age >= p.life {
                // swap_remove: O(1), sem alocação; a ordem das vivas muda,
                // mas de forma determinística para a mesma sequência.
                let removed = self.particles.swap_remove(i);
                self.live_hearts -= usize::from(removed.is_heart());
                continue;
            }
            p.vel.y -= p.gravity * dt;
            if p.drag > 0.0 {
                let k = (-p.drag * dt).exp();
                p.vel = p.vel * k;
            }
            p.pos = p.pos + p.vel * dt;
            if let Some(ground) = ground.as_ref().filter(|_| !p.is_heart()) {
                if let Some(floor) = ground(p.pos) {
                    let rest = floor + p.size * 0.5;
                    if p.pos.y < rest && p.vel.y < 0.0 {
                        p.pos.y = rest;
                        p.vel.y = if p.vel.y < -1.2 { -p.vel.y * 0.35 } else { 0.0 };
                        p.vel.x *= 0.7;
                        p.vel.z *= 0.7;
                    }
                }
            }
            i += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Gait de mob (pernas/braços/cabeça/corpo)
// ---------------------------------------------------------------------------

/// Radiano de fase por bloco percorrido. Mesmo fator que `mobs.rs` já usa
/// para avançar `Mob::walk_phase`, então os dois caminhos batem.
pub const GAIT_PHASE_PER_BLOCK: f32 = 2.2;
/// Velocidade em que a amplitude da passada satura (mobs andam 1,5–3,4).
pub const GAIT_FULL_SPEED: f32 = 3.2;
/// Amplitude máxima da perna, em radianos (~43°).
pub const LEG_MAX_SWING: f32 = 0.75;

/// Fase da passada a partir da distância acumulada percorrida.
pub fn gait_phase(dist: f32) -> f32 {
    sane(dist) * GAIT_PHASE_PER_BLOCK
}

/// Amplitude da passada `0..LEG_MAX_SWING` conforme a velocidade
/// (0 parado, satura em [`GAIT_FULL_SPEED`]).
pub fn leg_amplitude(speed: f32) -> f32 {
    (sane(speed).abs() / GAIT_FULL_SPEED).clamp(0.0, 1.0) * LEG_MAX_SWING
}

/// `(perna_esquerda, perna_direita)` em radianos: sempre em antifase.
/// Para quadrúpede (porco/ovelha), use esquerda = dianteira-esq +
/// traseira-dir (diagonal) e direita = as outras duas.
pub fn leg_swing(phase: f32, speed: f32) -> (f32, f32) {
    let s = sane(phase).sin() * leg_amplitude(speed);
    (s, -s)
}

/// Pose completa de um mob num instante. Ângulos em radianos, positivo =
/// para a frente; `body_y` é offset vertical em blocos somado à posição.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MobPose {
    pub leg_l: f32,
    pub leg_r: f32,
    pub arm_l: f32,
    pub arm_r: f32,
    /// Inclinação da cabeça (positivo = olhar para baixo/para a frente).
    pub head_pitch: f32,
    /// Virada da cabeça no idle (olhando ao redor); ~0 andando.
    pub head_yaw: f32,
    /// Sobe/desce do corpo: bob da passada + respiração no idle.
    pub body_y: f32,
    /// Inclinação do tronco para a frente ao andar rápido.
    pub body_pitch: f32,
    /// Orelhas (coelho/porco): tremidinha ocasional no idle.
    pub ear_l: f32,
    pub ear_r: f32,
}

/// Pose a partir de tempo, distância acumulada, velocidade e seed do mob.
/// É a forma simples; para braços levantados (zumbi) ou golpe, use
/// [`mob_pose_phase`].
pub fn mob_pose(time: f32, dist: f32, speed: f32, seed: u64) -> MobPose {
    mob_pose_phase(time, gait_phase(dist), speed, seed, 0.0, None)
}

/// Pose a partir da fase já acumulada — é o caminho natural da casca, que
/// já tem `mob.walk_phase` pronto (não precisa guardar distância à parte).
///
/// - `arm_raise` `0..1`: 1 = braços esticados para a frente (zumbi,
///   esqueleto wither); 0 = balanço normal oposto às pernas.
/// - `attack`: progresso `0..1` de um golpe em andamento; os braços
///   descem em arco (pico no meio) sobre a pose base.
pub fn mob_pose_phase(
    time: f32,
    phase: f32,
    speed: f32,
    seed: u64,
    arm_raise: f32,
    attack: Option<f32>,
) -> MobPose {
    let time = sane(time);
    let phase = sane(phase);
    let speed = sane(speed).abs();
    let sp = seed_phase(seed);
    let blend = (speed / GAIT_FULL_SPEED).clamp(0.0, 1.0); // 0 parado, 1 rápido
    let idle = 1.0 - blend;

    let (leg_l, leg_r) = leg_swing(phase, speed);

    // Braços: opostos às pernas (0,8×), ou levantados para a frente.
    let raise = clamp01(arm_raise);
    let swing_arm_l = -leg_l * 0.8;
    let swing_arm_r = -leg_r * 0.8;
    // Braço levantado não fica estátua: balança de leve com a passada.
    let raised = 1.45 + phase.sin() * 0.08 * blend;
    let mut arm_l = swing_arm_l * (1.0 - raise) + raised * raise;
    let mut arm_r = swing_arm_r * (1.0 - raise) + raised * raise;
    if let Some(t) = attack {
        // Golpe: braços sobem um pouco e descem cortando (envelope).
        let chop = swing_envelope(t);
        arm_l += 0.9 * chop;
        arm_r += 0.9 * chop;
    }

    // Corpo: bob duas vezes por ciclo + respiração no idle.
    let body_y = (0.5 - 0.5 * (2.0 * phase).cos()) * 0.045 * blend
        + (time * 1.6 + sp).sin() * 0.008 * idle;
    let body_pitch = 0.10 * blend * blend;

    // Cabeça: bob leve andando; no idle olha ao redor devagar.
    let head_pitch = (2.0 * phase).sin() * 0.04 * blend
        + (time * 0.37 + sp * 1.3).sin() * 0.07 * idle;
    let head_yaw = (time * 0.23 + sp).sin() * 0.28 * idle;

    // Orelha: tremida curta a cada ~4 s, dessincronizada pela seed.
    let twitch = |offset: f32| {
        let cycle = (time * 0.25 + sp + offset).fract();
        if cycle < 0.06 {
            swing_envelope(cycle / 0.06) * 0.35 * idle
        } else {
            0.0
        }
    };

    MobPose {
        leg_l,
        leg_r,
        arm_l,
        arm_r,
        head_pitch,
        head_yaw,
        body_y,
        body_pitch,
        ear_l: twitch(0.0),
        ear_r: twitch(0.37),
    }
}

// ---------------------------------------------------------------------------
// Item dropado (e orbe de XP)
// ---------------------------------------------------------------------------

/// Pose do drop: `(y_offset, yaw)` — flutua `0..0.10` blocos acima do
/// repouso (nunca afunda no chão) e gira sem parar. `seed` dessincroniza
/// drops vizinhos (use um hash da posição/idade de nascimento).
pub fn drop_pose(time: f32, seed: u64) -> (f32, f32) {
    let time = sane(time);
    let sp = seed_phase(seed);
    let y = 0.05 + 0.05 * (time * 2.2 + sp).sin();
    let yaw = (time * 1.4 + sp) % TAU;
    (y, yaw)
}

// ---------------------------------------------------------------------------
// Vento (folhas/plantas; espelho puro da ideia do vertex shader)
// ---------------------------------------------------------------------------

/// Deslocamento do vento num vértice do mundo. A casca/shader multiplica
/// pelo peso da altura dentro do bloco (0 na base, 1 no topo — ver
/// [`foliage_sway_weight`]) para a planta entortar sem descolar do chão.
/// `strength` `0..1` típico (clima); rajadas lentas modulam a força.
pub fn sway_offset(pos: Vec3, time: f32, strength: f32) -> Vec3 {
    let time = sane(time);
    let strength = sane(strength).clamp(0.0, 2.0);
    if strength <= 0.0 {
        return Vec3::ZERO;
    }
    // Rajada: envelope lento variando pelo espaço, para não pulsar o
    // mundo inteiro junto.
    let gust = 0.65 + 0.35 * (time * 0.23 + pos.x * 0.021 + pos.z * 0.017).sin();
    let phase = time * 1.7 + pos.x * 0.35 + pos.z * 0.53 + pos.y * 0.21;
    let amp = 0.06 * strength * gust;
    Vec3::new(
        phase.sin() * amp,
        (phase * 0.7 + 1.3).sin() * amp * 0.25,
        (phase * 0.83 + 0.9).cos() * amp * 0.8,
    )
}

/// Peso do vento conforme a altura fracionária dentro do bloco (`0` base,
/// `1` topo): quadrático, a base fica presa e a ponta balança.
pub fn foliage_sway_weight(height_frac: f32) -> f32 {
    let h = clamp01(height_frac);
    h * h
}
#[cfg(test)]
#[test]
fn lingering_particles_use_original_frame_range_and_pool(){
    let mut ps=ParticleSystem::new(16,908);
    ps.emit_lingering_cloud(Vec3::new(0.,10.,0.),3.,false,[139./255.,175./255.,224./255.]);
    assert_eq!(ps.len(),16,"potential 29 original samples constrained by existing pool");
    for p in ps.particles(){
        assert!(p.is_lingering_effect());
        assert_eq!(p.particle_frame_tile(),crate::texture::TILE_LINGERING_PARTICLE_FIRST);
        assert!((0.4..=2.0).contains(&p.life));
        assert!((0.15..=0.30).contains(&p.size));
        assert!(p.heart_quad(Vec3::new(3.,12.,4.)).is_some());
        assert!((p.pos-Vec3::new(0.,10.,0.)).length()<=3.00001);
    }
    println!("LINGERING_PARTICLE_OK pool16=1 radius=3 lifetime=8..40ticks billboard=1");
}
