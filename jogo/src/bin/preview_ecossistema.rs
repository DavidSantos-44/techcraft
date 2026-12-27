//! Prévias headless do ecossistema v10 (PPM, sem janela/GPU):
//!
//! - `previa-ecossistema-mapa.ppm`: 3×3 regiões reais ao redor do
//!   spawn (seed fixa), terreno por bioma/altura, grade de células
//!   64×64 tingida pela biomassa, fronteiras de região, corredores
//!   abertos/fechados e âncoras das manadas com contagens depois de
//!   96 dias ecológicos (2 anos) simulados no núcleo do jogo.
//! - `previa-ecossistema-manada.ppm`: projeção visível vista de cima
//!   numa planície de grama de teste — ovelhas/porcos/coelhos
//!   materializados a partir dos registros, teto e raios de
//!   entrada/saída desenhados.
//!
//! Cores próprias (procedural): nenhum arquivo do David entra aqui.
//! Uso: `cargo run --release --bin preview_ecossistema -- [pasta]`

use std::path::PathBuf;

use jogo_voxel::biome::{biome_from, climate_at_height, Biome};
use jogo_voxel::block::GRASS;
use jogo_voxel::ecossistema::{
    ancora_em_terra, EcoWorld, Evento, Instantaneo, Projecao, ResumoAnimal, ResumoRegiao,
    CELULAS_LADO,
    COELHO, ESPECIES, NOMES, OVELHA, PORCO, RAIO_ENTRADA, RAIO_RETORNO, RAIO_SAIDA,
    REGIAO_BLOCOS,
};
use jogo_voxel::geography::{terrain_height, water_body_at, SEA_LEVEL};
use jogo_voxel::generation::find_spawn;
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{Mob, MobKind};
use jogo_voxel::world::World;

const SEED: u64 = 20261212;
const DIAS: u32 = 96;

struct Img {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}
impl Img {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        Self {
            w,
            h,
            px: vec![bg; w * h],
        }
    }
    fn set(&mut self, x: i32, y: i32, color: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = color;
        }
    }
    fn blend(&mut self, x: i32, y: i32, color: [u8; 3], alpha: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            for c in 0..3 {
                self.px[i][c] =
                    (self.px[i][c] as f32 * (1.0 - alpha) + color[c] as f32 * alpha) as u8;
            }
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, color);
            }
        }
    }
    fn disc(&mut self, cx: i32, cy: i32, r: i32, color: [u8; 3]) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    self.set(cx + dx, cy + dy, color);
                }
            }
        }
    }
    fn ring(&mut self, cx: i32, cy: i32, r: i32, color: [u8; 3]) {
        for passo in 0..720 {
            let angulo = passo as f32 * std::f32::consts::TAU / 720.0;
            self.set(
                cx + (angulo.cos() * r as f32) as i32,
                cy + (angulo.sin() * r as f32) as i32,
                color,
            );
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

/// Fonte 3×5 mínima para rótulos da prévia (maiúsculas/dígitos).
fn glyph(c: char) -> [u8; 5] {
    match c {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b110, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b011, 0b100, 0b110, 0b101, 0b010],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b010, 0b101, 0b010, 0b101, 0b010],
        '9' => [0b010, 0b101, 0b011, 0b001, 0b110],
        '%' => [0b101, 0b001, 0b010, 0b100, 0b101],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '.' => [0, 0, 0, 0, 0b010],
        ',' => [0, 0, 0, 0b010, 0b100],
        ':' => [0, 0b010, 0, 0b010, 0],
        '+' => [0, 0b010, 0b111, 0b010, 0],
        '-' => [0, 0, 0b111, 0, 0],
        '(' => [0b001, 0b010, 0b010, 0b010, 0b001],
        ')' => [0b100, 0b010, 0b010, 0b010, 0b100],
        _ => [0; 5],
    }
}

fn text(img: &mut Img, x: i32, y: i32, escala: i32, color: [u8; 3], texto: &str) {
    let mut cx = x;
    for c in texto.chars() {
        let g = glyph(c.to_ascii_uppercase());
        for (linha, bits) in g.iter().enumerate() {
            for coluna in 0..3 {
                if bits & (0b100 >> coluna) != 0 {
                    img.rect(
                        cx + coluna * escala,
                        y + linha as i32 * escala,
                        escala,
                        escala,
                        color,
                    );
                }
            }
        }
        cx += 4 * escala;
    }
}

fn text_width(texto: &str, escala: i32) -> i32 {
    texto.chars().count() as i32 * 4 * escala
}

const CORES_ESPECIE: [[u8; 3]; ESPECIES] = [
    [245, 245, 240], // ovelha: branco
    [240, 150, 170], // porco: rosa
    [200, 170, 130], // coelho: marrom claro
    [250, 220, 80],  // galinha: amarelo
    [140, 90, 60],   // vaca: marrom
    [90, 90, 100],   // lobo: cinza escuro
    [235, 120, 40],  // raposa: laranja
];

fn cor_terreno(x: i32, z: i32) -> [u8; 3] {
    let h = terrain_height(SEED, x, z);
    if water_body_at(SEED, x, z).is_some() {
        return [52, 130, 205];
    }
    if h < SEA_LEVEL {
        let t = ((SEA_LEVEL - h) as f32 / 42.0).clamp(0.0, 1.0);
        return [
            (70.0 - 40.0 * t) as u8,
            (130.0 - 60.0 * t) as u8,
            (200.0 - 40.0 * t) as u8,
        ];
    }
    let clima = climate_at_height(SEED, x, z, h);
    let base = match biome_from(clima, h) {
        Biome::Plains => [110, 175, 80],
        Biome::Forest | Biome::DarkForest => [70, 140, 70],
        #[cfg(feature="qa-swamp-native")]
        Biome::Swamp => [64, 94, 62],
        Biome::Jungle => [45, 130, 60],
        Biome::Savanna => [185, 175, 95],
        Biome::Desert => [225, 200, 140],
        Biome::SnowyTaiga => [220, 230, 235],
        Biome::Mountains => [150, 150, 155],
        Biome::Beach => [230, 215, 165],
        _ => [110, 175, 80],
    };
    let relevo = 1.0 + ((h - SEA_LEVEL) as f32 / 160.0).clamp(-0.1, 0.35);
    base.map(|c| (c as f32 * relevo).clamp(0.0, 255.0) as u8)
}

fn previa_mapa(dir: &PathBuf) {
    let (sx, sz) = find_spawn(SEED);
    let centro = jogo_voxel::ecossistema::regiao_de(sx as f32, sz as f32);
    let mut mundo = EcoWorld::new(SEED);
    for dz in -1..=1 {
        for dx in -1..=1 {
            mundo.garantir_regiao((centro.0 + dx, centro.1 + dz));
        }
    }
    for _ in 0..DIAS {
        mundo.step(&[]);
    }
    assert!(mundo.conserved());
    println!(
        "mapa: seed {SEED} spawn {sx},{sz} regiao central {centro:?} dia {}",
        mundo.day()
    );
    for region in mundo.regions() {
        println!(
            "  regiao {:?} contagens {:?} biomassa {:.0}% corredores {:?}",
            region.chave,
            region.counts,
            mundo.biomass_fraction(
                mundo.region_index(region.chave).unwrap()
            ) * 100.0,
            region.corredores
        );
        println!(
            "    qualidade {:.2} clima {:.2} agua {:.2} K ovelha {:.1} K lobo {:.1}",
            region.habitat.qualidade,
            region.habitat.climate,
            region.habitat.water,
            mundo.reference()[mundo.region_index(region.chave).unwrap()][OVELHA],
            mundo.reference()[mundo.region_index(region.chave).unwrap()][jogo_voxel::ecossistema::LOBO],
        );
    }

    // 3 regiões por eixo, 4 px por célula de 64 blocos amostrada a
    // cada 8 blocos: 3*512/8 = 192 amostras, escala 4 => 768 px.
    let amostras = 3 * REGIAO_BLOCOS / 8;
    let escala = 4;
    let mapa = amostras * escala;
    let painel = 190;
    let mut img = Img::new(mapa as usize, (mapa + painel) as usize, [18, 22, 26]);
    let origem_x = (centro.0 - 1) * REGIAO_BLOCOS;
    let origem_z = (centro.1 - 1) * REGIAO_BLOCOS;
    for az in 0..amostras {
        for ax in 0..amostras {
            let x = origem_x + ax * 8 + 4;
            let z = origem_z + az * 8 + 4;
            let cor = cor_terreno(x, z);
            img.rect(ax * escala, az * escala, escala, escala, cor);
        }
    }
    // Tingimento de biomassa por célula + grade.
    let celula_px = 64 / 8 * escala;
    for region in mundo.regions() {
        let rx = (region.chave.0 - (centro.0 - 1)) * REGIAO_BLOCOS / 8 * escala;
        let rz = (region.chave.1 - (centro.1 - 1)) * REGIAO_BLOCOS / 8 * escala;
        for cz in 0..CELULAS_LADO {
            for cx in 0..CELULAS_LADO {
                let cell = region.habitat.cells[cz * CELULAS_LADO + cx];
                let teto = 36.0 * cell.cover;
                let frac = if teto > 0.0 { cell.green / teto } else { 0.0 };
                // Verde vivo = biomassa alta; marrom = célula raspada.
                let cor = [
                    (120.0 * (1.0 - frac)) as u8,
                    (200.0 * frac) as u8,
                    40,
                ];
                for yy in 0..celula_px {
                    for xx in 0..celula_px {
                        img.blend(
                            rx + cx as i32 * celula_px + xx,
                            rz + cz as i32 * celula_px + yy,
                            cor,
                            0.28,
                        );
                    }
                }
                // Grade da célula.
                for i in 0..celula_px {
                    img.blend(rx + cx as i32 * celula_px + i, rz + cz as i32 * celula_px, [0, 0, 0], 0.35);
                    img.blend(rx + cx as i32 * celula_px, rz + cz as i32 * celula_px + i, [0, 0, 0], 0.35);
                }
            }
        }
        // Fronteira da região.
        let lado = REGIAO_BLOCOS / 8 * escala;
        for i in 0..lado {
            for g in 0..2 {
                img.set(rx + i, rz + g, [255, 255, 255]);
                img.set(rx + i, rz + lado - 1 - g, [255, 255, 255]);
                img.set(rx + g, rz + i, [255, 255, 255]);
                img.set(rx + lado - 1 - g, rz + i, [255, 255, 255]);
            }
        }
        // Corredores: verde aberto, vermelho fechado, no meio da borda.
        let meio = lado / 2;
        let marcas = [
            (rx + meio, rz),
            (rx + meio, rz + lado),
            (rx + lado, rz + meio),
            (rx, rz + meio),
        ];
        for (dir, (mx, my)) in marcas.iter().enumerate() {
            let cor = if region.corredores[dir] {
                [60, 255, 90]
            } else {
                [255, 60, 60]
            };
            img.disc(*mx, *my, 7, [0, 0, 0]);
            img.disc(*mx, *my, 5, cor);
        }
        // Âncoras das manadas com contagem.
        for especie in 0..ESPECIES {
            let n = region.counts[especie];
            if n == 0 {
                continue;
            }
            let (ax, az) = ancora_em_terra(SEED, region.chave, especie, mundo.day());
            let px = (ax - origem_x as f32) / 8.0 * escala as f32;
            let py = (az - origem_z as f32) / 8.0 * escala as f32;
            img.disc(px as i32, py as i32, 8, [0, 0, 0]);
            img.disc(px as i32, py as i32, 6, CORES_ESPECIE[especie]);
            let rotulo = format!("{n}");
            text(
                &mut img,
                px as i32 + 10,
                py as i32 - 5,
                2,
                [255, 255, 255],
                &rotulo,
            );
        }
        // Chave da região no canto.
        let rotulo = format!("{},{}", region.chave.0, region.chave.1);
        img.rect(rx + 4, rz + 4, text_width(&rotulo, 2) + 4, 14, [0, 0, 0]);
        text(&mut img, rx + 6, rz + 6, 2, [255, 255, 120], &rotulo);
    }
    // Spawn.
    let spx = (sx - origem_x) / 8 * escala;
    let spy = (sz - origem_z) / 8 * escala;
    img.disc(spx, spy, 6, [255, 255, 0]);
    img.ring(spx, spy, 10, [255, 255, 0]);

    // Painel: título, legenda de espécies com total/K e biomassa.
    let py = mapa + 14;
    text(
        &mut img,
        16,
        py,
        3,
        [255, 255, 255],
        &format!("ECOSSISTEMA DIA {} (2 ANOS) 3X3 REGIOES 512", mundo.day()),
    );
    let referencia = mundo.reference();
    for especie in 0..ESPECIES {
        let x = 16 + (especie % 4) as i32 * 190;
        let y = py + 34 + (especie / 4) as i32 * 34;
        img.disc(x + 8, y + 8, 8, CORES_ESPECIE[especie]);
        let total: u32 = mundo.regions().iter().map(|r| r.counts[especie]).sum();
        let k: f32 = referencia.iter().map(|row| row[especie]).sum();
        text(
            &mut img,
            x + 24,
            y,
            2,
            [255, 255, 255],
            &format!("{} {}/K{:.0}", NOMES[especie], total, k),
        );
        // Barra N/K.
        img.rect(x + 24, y + 16, 120, 6, [60, 60, 60]);
        let frac = if k > 0.0 { total as f32 / k } else { 0.0 };
        img.rect(
            x + 24,
            y + 16,
            (120.0 * frac.clamp(0.0, 1.0)) as i32,
            6,
            CORES_ESPECIE[especie],
        );
    }
    let biomassa: f32 = (0..mundo.regions().len())
        .map(|r| mundo.biomass_fraction(r))
        .sum::<f32>()
        / mundo.regions().len() as f32;
    text(
        &mut img,
        16,
        py + 34 + 2 * 34 + 6,
        2,
        [180, 255, 180],
        &format!(
            "BIOMASSA MEDIA {:.0}%  CELULA 64 TINGIDA  CORREDOR VERDE ABERTO VERMELHO FECHADO",
            biomassa * 100.0
        ),
    );
    text(
        &mut img,
        16,
        py + 34 + 2 * 34 + 26,
        2,
        [200, 200, 200],
        "NUMERO NA ANCORA DA MANADA. AMARELO: SPAWN.",
    );
    img.save(&dir.join("previa-ecossistema-mapa.ppm"));
}

fn previa_manada(dir: &PathBuf) {
    // Registros abstratos de uma região boa; projeção materializa
    // ovelha/porco/coelho ao redor das âncoras (planície de teste).
    let seed = 1357u64;
    let mut animais: Vec<ResumoAnimal> = Vec::new();
    let mut id = 1u64;
    for (especie, n) in [(OVELHA, 22), (PORCO, 16), (COELHO, 30)] {
        for _ in 0..n {
            animais.push(ResumoAnimal {
                id,
                especie: especie as u8,
                regiao: (0, 0),
                alcateia: 0,
                idade: 40,
                saude: 1.0,
            });
            id += 1;
        }
    }
    let mut contagens = [0u32; ESPECIES];
    for a in &animais {
        contagens[a.especie as usize] += 1;
    }
    // Dia em que as três âncoras ficam mais perto uma da outra, para
    // a prévia mostrar a manada mista materializada de uma vez.
    let dia = (0..48)
        .min_by_key(|dia| {
            let pontos: Vec<(f32, f32)> = [OVELHA, PORCO, COELHO]
                .iter()
                .map(|e| ancora_em_terra(seed, (0, 0), *e, *dia))
                .collect();
            let mut pior = 0.0f32;
            for a in &pontos {
                for b in &pontos {
                    pior = pior.max(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt());
                }
            }
            pior as i32
        })
        .unwrap();
    let snap = Instantaneo {
        dia,
        regioes: vec![ResumoRegiao {
            chave: (0, 0),
            contagens,
            referencia: [20.0; ESPECIES],
            biomassa_frac: 0.71,
            corredores: [false; 4],
        }],
        animais,
        eventos: Vec::<Evento>::new(),
        texto_save: String::new(),
    };
    let ancoras: Vec<(f32, f32)> = [OVELHA, PORCO, COELHO]
        .iter()
        .map(|e| ancora_em_terra(seed, (0, 0), *e, snap.dia))
        .collect();
    let ax = ancoras.iter().map(|p| p.0).sum::<f32>() / 3.0;
    let az = ancoras.iter().map(|p| p.1).sum::<f32>() / 3.0;
    let mut world = World::new(seed);
    for x in ax as i32 - 110..ax as i32 + 110 {
        for z in az as i32 - 110..az as i32 + 110 {
            world.set_block_quiet(IVec3::new(x, 127, z), GRASS);
        }
    }
    let player = Vec3::new(ax, 128.0, az);
    let mut projecao = Projecao::new();
    let mut mobs: Vec<Mob> = Vec::new();
    let rel = projecao.sincronizar(&snap, seed, &world, &mut mobs, player, &[]);
    println!(
        "manada: materializou {} de {} registros (teto {})",
        rel.ativos,
        snap.animais.len(),
        jogo_voxel::ecossistema::TETO_MATERIALIZADOS
    );

    // Vista de cima: 160×160 blocos, 5 px/bloco.
    let escala = 5.0f32;
    let lado = 160;
    let painel = 120;
    let mut img = Img::new(
        (lado as f32 * escala) as usize,
        (lado as f32 * escala) as usize + painel as usize,
        [90, 150, 70],
    );
    // Xadrez leve de grama para dar escala.
    for by in 0..lado {
        for bx in 0..lado {
            if (bx + by) % 2 == 0 {
                img.rect(
                    (bx as f32 * escala) as i32,
                    (by as f32 * escala) as i32,
                    escala as i32,
                    escala as i32,
                    [98, 160, 76],
                );
            }
        }
    }
    let para_px = |pos: Vec3| -> (i32, i32) {
        (
            ((pos.x - (ax - 80.0)) * escala) as i32,
            ((pos.z - (az - 80.0)) * escala) as i32,
        )
    };
    let (ppx, ppy) = para_px(player);
    img.ring(ppx, ppy, (RAIO_RETORNO * escala) as i32, [255, 255, 255]);
    img.ring(ppx, ppy, (RAIO_ENTRADA * escala) as i32, [255, 220, 80]);
    img.ring(ppx, ppy, (RAIO_SAIDA * escala) as i32, [255, 90, 90]);
    // Âncoras.
    for especie in [OVELHA, PORCO, COELHO] {
        let (hx, hz) = ancora_em_terra(seed, (0, 0), especie, snap.dia);
        let (px, py) = para_px(Vec3::new(hx, 128.0, hz));
        img.ring(px, py, 14, CORES_ESPECIE[especie]);
        text(
            &mut img,
            px + 16,
            py - 5,
            2,
            [255, 255, 255],
            NOMES[especie],
        );
    }
    // Animais materializados: corpo + cabeça na direção do olhar.
    for mob in &mobs {
        let (px, py) = para_px(mob.pos);
        let especie = match mob.kind {
            MobKind::Sheep => OVELHA,
            MobKind::Pig => PORCO,
            _ => COELHO,
        };
        img.disc(px + 2, py + 3, 7, [60, 90, 50]); // sombra
        img.disc(px, py, 7, CORES_ESPECIE[especie]);
        let hx = px + (-mob.yaw.sin() * 8.0) as i32;
        let hy = py + (-mob.yaw.cos() * 8.0) as i32;
        img.disc(hx, hy, 4, CORES_ESPECIE[especie]);
        img.disc(hx, hy, 2, [40, 40, 40]);
    }
    // Jogador.
    img.disc(ppx, ppy, 8, [40, 90, 255]);
    img.ring(ppx, ppy, 11, [255, 255, 255]);

    let py = (lado as f32 * escala) as i32 + 14;
    img.rect(0, (lado as f32 * escala) as i32, img.w as i32, painel, [18, 22, 26]);
    text(
        &mut img,
        16,
        py,
        3,
        [255, 255, 255],
        &format!(
            "PROJECAO VISIVEL: {} MATERIALIZADOS DE {} REGISTROS",
            rel.ativos,
            snap.animais.len()
        ),
    );
    text(
        &mut img,
        16,
        py + 32,
        2,
        [255, 255, 255],
        "BRANCO RETORNO 48  AMARELO ENTRADA 56  VERMELHO SAIDA 60",
    );
    text(
        &mut img,
        16,
        py + 54,
        2,
        [200, 200, 200],
        "OVELHA/PORCO/COELHO TEM MODELO. GALINHA/VACA/LOBO/RAPOSA ABSTRATOS NESTA ETAPA.",
    );
    img.save(&dir.join("previa-ecossistema-manada.ppm"));
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    previa_mapa(&dir);
    previa_manada(&dir);
}
