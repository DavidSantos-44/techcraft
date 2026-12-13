//! Prévias headless da ambience v11 (PPM, sem janela/GPU), cores
//! próprias: chuva sob beiral vs céu aberto, vale com neblina e pico
//! limpo, entardecer quente e noite com lua/vaga-lumes. Os números
//! vêm do campo ambiental real (`ambience`), não de desenho solto.
//! Uso: `cargo run --release --bin preview_ambience -- [pasta]`

use std::path::PathBuf;

use jogo_voxel::ambience::{
    mistura_abrigo, neblina_vale, particulas, BiomaClima, Campo, ContextoParticulas, Exposicao,
    Particula, SondasAbrigo, Terreno, TipoParticula, DIA_MS, MAX_PARTICULAS,
};
use jogo_voxel::sky::DayCycle;

struct Img {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}
impl Img {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        Self { w, h, px: vec![bg; w * h] }
    }
    fn set(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
    fn blend(&mut self, x: i32, y: i32, c: [u8; 3], a: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            for k in 0..3 {
                self.px[i][k] = (self.px[i][k] as f32 * (1.0 - a) + c[k] as f32 * a) as u8;
            }
        }
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3]) {
        for y in y0..y1 {
            for x in x0..x1 {
                self.set(x, y, c);
            }
        }
    }
    fn save(&self, path: &PathBuf) {
        let mut out = format!("P6\n{} {}\n255\n", self.w, self.h).into_bytes();
        for p in &self.px {
            out.extend_from_slice(p);
        }
        std::fs::write(path, out).expect("gravar ppm");
        println!("previa: {}", path.display());
    }
}

fn srgb(c: [f32; 3]) -> [u8; 3] {
    let f = |v: f32| (v.max(0.0).powf(1.0 / 2.2) * 255.0).min(255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2])]
}

fn terreno(altitude: f32, bioma: BiomaClima, vale: f32) -> Terreno {
    Terreno {
        altitude,
        bioma,
        inclinacao: [0.0, 0.0],
        cristas: [0.0; 4],
        dossel: 0.4,
        agua: 0.3,
        vale,
        exposicao: Exposicao::default(),
    }
}

/// Instante com chuva forte perto da origem (procura no campo real).
fn instante_chuva(campo: &Campo) -> (u64, f32) {
    let mut melhor = (0u64, 0.0f32);
    for passo in 0..400u64 {
        let ms = passo * 30_000;
        let env = campo.amostrar(0.0, 0.0, ms, terreno(132.0, BiomaClima::Forest, 0.3));
        if env.chuva > melhor.1 {
            melhor = (ms, env.chuva);
        }
    }
    melhor
}

fn main() {
    let pasta = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let campo = Campo::novo(20261212);
    let (ms_chuva, chuva) = instante_chuva(&campo);
    println!("chuva maxima amostrada: {chuva:.2} em ms={ms_chuva}");

    // 1) Chuva sob beiral vs céu aberto.
    {
        let aberto = mistura_abrigo(SondasAbrigo { acima: 1.0, redor: &[1.0; 8] });
        let beiral = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[0.55; 8] });
        println!(
            "abrigo aberto direta={:.2} teto={:.2} | beiral direta={:.2} teto={:.2}",
            aberto.chuva_direta, aberto.chuva_teto, beiral.chuva_direta, beiral.chuva_teto
        );
        let mut img = Img::new(640, 360, [96, 110, 128]);
        img.rect(0, 300, 640, 360, [70, 92, 58]);
        // Casa com beiral à direita.
        img.rect(400, 190, 600, 300, [128, 96, 70]);
        img.rect(370, 160, 630, 192, [96, 64, 48]);
        img.rect(460, 230, 510, 300, [60, 44, 34]);
        // Gotas: fora do beiral caem até o chão; sob o beiral, param no telhado.
        for i in 0..900u64 {
            let h = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let x = (h % 640) as i32;
            let y = ((h >> 16) % 300) as i32;
            let sob_beiral = (370..630).contains(&x) && y > 160;
            if sob_beiral {
                continue;
            }
            for d in 0..7 {
                img.blend(x + d / 3, y + d, [170, 195, 230], 0.75);
            }
        }
        // Respingos no chão exposto.
        let ctx = ContextoParticulas { chuva: 1.0, altura_solo: 300.0, ..Default::default() };
        let mut buf = vec![Particula::default(); MAX_PARTICULAS];
        let n = particulas(20261212, ms_chuva, [0.0, 300.0, 0.0], &ctx, &mut buf);
        for p in &buf[..n] {
            if p.tipo == TipoParticula::Respingo {
                let x = ((p.pos[0] + 26.0) / 52.0 * 640.0) as i32;
                if x < 370 {
                    img.blend(x, 302, [200, 220, 245], p.alfa);
                }
            }
        }
        img.save(&pasta.join("previa-ambience-chuva-beiral.ppm"));
    }

    // 2) Vale com neblina, pico limpo.
    {
        let forca = 1.0;
        let vale = neblina_vale(135.0, 133.0, 160.0, forca);
        let pico = neblina_vale(205.0, 200.0, 160.0, forca);
        println!("neblina vale={vale:.2} pico={pico:.2}");
        let mut img = Img::new(640, 360, [150, 180, 215]);
        for x in 0..640 {
            // Perfil: vale à esquerda, pico à direita.
            let t = x as f32 / 640.0;
            let alt = 132.0 + (t * t) * 78.0 + (x as f32 * 0.05).sin() * 3.0;
            let y_topo = (360.0 - (alt - 120.0) * 3.2) as i32;
            for y in y_topo..360 {
                let verde = if alt > 185.0 { [210, 215, 220] } else { [74, 110, 62] };
                img.set(x, y, verde);
            }
            // Neblina: alfa analítico da câmera (vale) até o ponto,
            // só no terreno e numa faixa acima dele (horizonte).
            let dist = 120.0 + t * 200.0;
            let a = neblina_vale(136.0, alt, dist, forca);
            for y in (y_topo - 26).max(0)..360 {
                let fade = if y < y_topo { (y - (y_topo - 26)) as f32 / 26.0 } else { 1.0 };
                img.blend(x, y, [225, 232, 238], a * 0.85 * fade);
            }
        }
        img.save(&pasta.join("previa-ambience-vale-neblina.ppm"));
    }

    // 3) Entardecer e 4) noite, cores reais do DayCycle.
    for (nome, hora) in [("entardecer", 0.50f32), ("noite", 0.75f32)] {
        let day = DayCycle { time_of_day: hora, ..DayCycle::default() };
        let mut img = Img::new(640, 360, [0, 0, 0]);
        let hor = srgb(day.horizon_color());
        let zen = srgb(day.zenith_color());
        for y in 0..360 {
            let t = y as f32 / 360.0;
            let c = [
                (zen[0] as f32 * (1.0 - t) + hor[0] as f32 * t) as u8,
                (zen[1] as f32 * (1.0 - t) + hor[1] as f32 * t) as u8,
                (zen[2] as f32 * (1.0 - t) + hor[2] as f32 * t) as u8,
            ];
            img.rect(0, y, 640, y + 1, c);
        }
        img.rect(0, 300, 640, 360, srgb(day.light_color()));
        if nome == "entardecer" {
            // Sol baixo no horizonte.
            for dy in -26..26 {
                for dx in -26..26 {
                    if dx * dx + dy * dy < 26 * 26 {
                        img.blend(320 + dx, 292 + dy, srgb(day.sun_color()), 0.9);
                    }
                }
            }
        } else {
            // Lua + estrelas fixas + vaga-lumes do pool real.
            for dy in -18..18 {
                for dx in -18..18 {
                    if dx * dx + dy * dy < 18 * 18 && dx > -6 {
                        img.blend(500 + dx, 70 + dy, [215, 225, 240], 0.95);
                    }
                }
            }
            for i in 0..260u64 {
                let h = i.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                img.blend((h % 640) as i32, ((h >> 20) % 260) as i32, [235, 240, 255], 0.8);
            }
            let ctx = ContextoParticulas {
                solar: 0.0,
                umidade: 0.8,
                vegetacao: 0.9,
                altura_solo: 300.0,
                copas: &[[2.0, 305.0, 1.0], [-6.0, 306.0, 3.0], [8.0, 304.0, -4.0]],
                ..Default::default()
            };
            let mut buf = vec![Particula::default(); MAX_PARTICULAS];
            let ms = DIA_MS * 3 / 4;
            let n = particulas(20261212, ms, [0.0, 300.0, 0.0], &ctx, &mut buf);
            let mut vagalumes = 0;
            for p in &buf[..n] {
                if p.tipo == TipoParticula::VagaLume {
                    vagalumes += 1;
                    let x = ((p.pos[0] + 26.0) / 52.0 * 640.0) as i32;
                    let y = 300 - ((p.pos[1] - 298.0) * 6.0) as i32;
                    img.blend(x, y, [240, 235, 140], p.alfa.max(0.35));
                    img.blend(x + 1, y, [240, 235, 140], p.alfa.max(0.2));
                }
            }
            println!("vaga-lumes na previa: {vagalumes}");
        }
        img.save(&pasta.join(format!("previa-ambience-{nome}.ppm")));
    }
}
