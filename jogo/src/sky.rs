//! Céu e ciclo dia/noite (lógica pura, sem GPU).
//!
//! `time_of_day` vai de 0.0 a 1.0: 0.0 = nascer do sol, 0.25 = meio-dia,
//! 0.5 = pôr do sol, 0.75 = meia-noite. Todas as cores são **lineares**
//! (o atlas e a superfície são sRGB; o shader trabalha em linear e a
//! conversão para sRGB acontece na escrita). Por isso os valores parecem
//! escuros no papel: um azul de zênite `[0.11, 0.33, 0.71]` linear vira
//! aproximadamente `[0.37, 0.61, 0.86]` na tela — azul de verdade. O
//! horizonte de meio-dia `[0.50, 0.64, 0.82]` é a cor da névoa: azul
//! o bastante para troncos distantes não virarem cinza lavado (foto
//! real de 2026-12-12), claro o bastante para casar com o céu.
//!
//! Quem desenha usa:
//! - `horizon_color()` para a névoa (`fog_color.rgb`) e a base do
//!   gradiente do `SKY_SHADER` — é o que faz o horizonte sumir no céu;
//! - `zenith_color()` para o topo do gradiente;
//! - `sun_color()`, `cloud_color()`, `cloud_alpha(overcast)` e
//!   `star_amount()` para preencher o `SkyUniforms` (ver shaders.rs);
//! - `light_color()` como multiplicador de luz do mundo (quase neutro
//!   de dia; o calor vem do amanhecer/entardecer, não de saturação).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayCycle {
    /// 0.0..1.0 (ver módulo).
    pub time_of_day: f32,
    /// Viradas completas do mesmo ciclo solar (sono também avança).
    pub day_index: u64,
    /// Duração de um dia completo, em segundos.
    pub day_length_secs: f32,
    pub paused: bool,
}

impl Default for DayCycle {
    fn default() -> Self {
        // Começa de manhã, dia de 10 minutos (configurável).
        Self { time_of_day: 0.08, day_index:0, day_length_secs: 600.0, paused: false }
    }
}

/// Quadro-chave: (hora, horizonte, zênite, luz do mundo), tudo linear.
/// O horizonte é sempre mais claro e menos saturado que o zênite (é a
/// cor da névoa); de dia a luz fica perto de 1.0 para a textura mandar
/// na cor, em vez de estourar para neon.
const KEYS: [(f32, [f32; 3], [f32; 3], [f32; 3]); 7] = [
    // nascer do sol: horizonte quente, zênite ainda azul-acinzentado
    (0.00, [0.82, 0.46, 0.28], [0.20, 0.32, 0.55], [0.88, 0.70, 0.60]),
    // manhã
    (0.10, [0.48, 0.62, 0.80], [0.13, 0.34, 0.70], [1.00, 0.99, 0.95]),
    // meio-dia: azul natural, luz quase neutra
    (0.25, [0.50, 0.64, 0.82], [0.11, 0.33, 0.71], [1.02, 1.01, 0.97]),
    // tarde
    (0.42, [0.48, 0.61, 0.79], [0.12, 0.34, 0.68], [0.99, 0.97, 0.92]),
    // pôr do sol
    (0.50, [0.80, 0.40, 0.24], [0.18, 0.27, 0.50], [0.84, 0.62, 0.52]),
    // noite: azul bem escuro, luz fria e fraca (lua)
    (0.62, [0.030, 0.045, 0.085], [0.006, 0.012, 0.038], [0.22, 0.26, 0.38]),
    // meia-noite igual à noite: sem esta chave a interpolação para o
    // amanhecer começava já às 0.62 e clareava o meio da noite.
    (0.75, [0.030, 0.045, 0.085], [0.006, 0.012, 0.038], [0.22, 0.26, 0.38]),
];

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl DayCycle {
    pub fn advance(&mut self, dt_secs: f32) {
        if self.paused || self.day_length_secs <= 0.0 {
            return;
        }
        let next=self.time_of_day + dt_secs/self.day_length_secs;
        if next>=1.0 {self.day_index=self.day_index.saturating_add(next.floor() as u64);}
        self.time_of_day=next.rem_euclid(1.0);
    }

    /// (horizonte, zênite, luz) interpolados com suavização entre chaves.
    fn sample(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let t = self.time_of_day.rem_euclid(1.0);
        // Último quadro-chave liga de volta no primeiro (noite -> amanhecer).
        for i in 0..KEYS.len() {
            let (t0, hor0, zen0, light0) = KEYS[i];
            let (t1, hor1, zen1, light1) = KEYS[(i + 1) % KEYS.len()];
            let span = if t1 > t0 { t1 - t0 } else { t1 + 1.0 - t0 };
            let rel = if t >= t0 { t - t0 } else { t + 1.0 - t0 };
            if rel <= span {
                let f = if span > 0.0 { rel / span } else { 0.0 };
                // Suaviza a transição para não ter "degrau" de cor.
                let f = f * f * (3.0 - 2.0 * f);
                return (lerp3(hor0, hor1, f), lerp3(zen0, zen1, f), lerp3(light0, light1, f));
            }
        }
        (KEYS[0].1, KEYS[0].2, KEYS[0].3)
    }

    /// Cor do céu no horizonte — também é a cor da névoa, para casar
    /// onde o mundo acaba. (API antiga mantida: era a cor única do céu.)
    pub fn sky_color(&self) -> [f32; 3] {
        self.horizon_color()
    }

    /// Cor do horizonte (base do gradiente e névoa), linear.
    pub fn horizon_color(&self) -> [f32; 3] {
        self.sample().0
    }

    /// Cor do zênite (topo do gradiente, olhando para cima), linear.
    pub fn zenith_color(&self) -> [f32; 3] {
        self.sample().1
    }

    /// Cor da névoa: sinônimo explícito do horizonte.
    pub fn fog_color(&self) -> [f32; 3] {
        self.horizon_color()
    }

    /// Multiplicador RGB aplicado à cor dos blocos no shader.
    pub fn light_color(&self) -> [f32; 3] {
        self.sample().2
    }

    /// Elevação do sol: -1 (meia-noite) .. 1 (meio-dia).
    pub fn sun_elevation(&self) -> f32 {
        (self.time_of_day * std::f32::consts::TAU).sin()
    }

    pub fn is_day(&self) -> bool {
        self.sun_elevation() > 0.0
    }

    /// Quanto é "dia cheio": 0 à noite, 1 com o sol bem acima do
    /// horizonte. Base para nuvem/estrela/brilho do sol no shader.
    pub fn day_factor(&self) -> f32 {
        smoothstep(-0.05, 0.35, self.sun_elevation())
    }

    /// Cor do disco/halo do sol: laranja no horizonte, quase branca
    /// (levemente quente) ao meio-dia. Valores > 1 no disco são de
    /// propósito — o tonemap suave do shader segura o estouro.
    pub fn sun_color(&self) -> [f32; 3] {
        let alto = smoothstep(0.0, 0.55, self.sun_elevation());
        lerp3([1.35, 0.55, 0.22], [1.25, 1.12, 0.92], alto)
    }

    /// Cor da lua (disco oposto ao sol no shader de céu): branco-azulado
    /// pálido, sem brilho exagerado.
    pub fn moon_color(&self) -> [f32; 3] {
        [0.55, 0.62, 0.75]
    }

    /// Cor base das nuvens: branca quente de dia (um pouco abaixo de 1
    /// para não estourar), tingida pelo horizonte ao amanhecer/
    /// entardecer e azul-escura à noite. O shader escurece a base da
    /// nuvem a partir desta cor.
    pub fn cloud_color(&self) -> [f32; 3] {
        let horizonte = self.horizon_color();
        let dia = self.day_factor();
        // De dia: quase branca, levemente tingida pelo horizonte.
        let clara = lerp3(horizonte, [0.92, 0.93, 0.95], 0.72);
        // À noite/no crepúsculo: segue o horizonte escuro.
        lerp3(horizonte, clara, dia)
    }

    /// Opacidade das nuvens dado o fechamento do tempo (`overcast`
    /// 0 = limpo, 1 = tempestade; ex.: `weather.darkness()`). Mesmo
    /// com céu limpo sobra nuvem decorativa translúcida; com tempo
    /// fechado ela vira camada quase opaca. A cobertura (quanto do céu
    /// tem nuvem) é o `cloud_amount` do preset somado ao clima — quem
    /// desenha combina os dois e passa em `SkyUniforms.sun_dir.w`.
    pub fn cloud_alpha(&self, overcast: f32) -> f32 {
        let overcast = overcast.clamp(0.0, 1.0);
        // À noite a nuvem aparece menos (só recorta as estrelas).
        let noite = 1.0 - 0.35 * (1.0 - self.day_factor());
        (0.55 + 0.40 * overcast) * noite
    }

    /// Força das estrelas (e da lua): 0 de dia, 1 na noite fechada,
    /// subindo no crepúsculo. Vai em `SkyUniforms.zenith_color.w`.
    pub fn star_amount(&self) -> f32 {
        smoothstep(0.06, -0.18, self.sun_elevation())
    }
}

impl DayCycle {
    /// Direção **para** o sol (normalizada), para o shadow map e o
    /// difuso do shader. Nasce no leste (+X), meio-dia quase a pino
    /// (inclinado para o sul, para a sombra cair de lado e aparecer),
    /// põe-se no oeste. De noite aponta para baixo do horizonte —
    /// quem desenha desliga a sombra quando a elevação é <= 0.
    pub fn sun_direction(&self) -> crate::math::Vec3 {
        let angle = self.time_of_day * std::f32::consts::TAU;
        crate::math::Vec3::new(angle.cos(), angle.sin(), 0.35).normalized()
    }
}
